//! The synthetic scenario format, version 1 (milestone 9 claim C4, #186): a
//! declared text format holding a view, a small heightfield, saved and
//! player track, footprints and trains, so a frame can be drawn and hashed
//! with no private fixture. The format is specified in
//! `docs/evidence/raster2d-v1.md`.
//!
//! The parser takes text, not a path: the core does no I/O of its own. It
//! enforces the format's limits, so whatever it accepts can be built and
//! drawn.

use crate::scene::{
    BuildingKind, Extent, FootprintInput, Orientation, PlayerPathInput, SavedPieceInput,
    SceneInput, TerrainInput, TrainInput, HEIGHT_LIMIT, WORLD_LIMIT,
};
use crate::WorldPoint;

/// The first line of every version 1 scenario, exactly.
pub const HEADER: &str = "rt3-scenario 1";

/// The zooms a view may use: the design's levels in pixels per terrain cell
/// (Z0 at 1 or 2, Z1, Z2, Z3), and the two closer levels the 3D view adds
/// for models (milestone 10): Z4 at 128 and Z5 at 256.
pub const ZOOMS: [u32; 7] = [1, 2, 8, 32, 64, 128, 256];

/// The largest frame side, in pixels (declared).
pub const MAX_FRAME_SIDE: u32 = 4096;

/// The most rows or columns of terrain vertices (declared).
pub const MAX_TERRAIN_SIDE: usize = 1024;

/// The largest heading magnitude, in radians: about ten turns (declared).
pub const MAX_HEADING: f64 = 64.0;

/// The most vehicles in a train (declared).
pub const MAX_VEHICLES: usize = 64;

/// The view a scenario is drawn with: its centre in world units, the zoom in
/// pixels per terrain cell, and the frame's size in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScenarioView {
    pub centre: WorldPoint,
    pub px_per_cell: u32,
    pub width: u32,
    pub height: u32,
}

/// A parsed scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    pub view: ScenarioView,
    pub input: SceneInput,
}

/// A named reason a scenario is refused. `line` counts from 1;
/// `NotAScenario` is always about line 1, and `NoView` about the whole file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScenarioError {
    /// The first line is not exactly [`HEADER`].
    NotAScenario,
    /// A line starts with a word the format does not know.
    UnknownLine { line: usize, keyword: String },
    /// A line has the wrong number of values.
    WrongCount {
        line: usize,
        keyword: &'static str,
        found: usize,
    },
    /// A value cannot be read as what its field needs, or is outside the
    /// field's limits.
    BadValue {
        line: usize,
        field: &'static str,
        value: String,
    },
    /// A line that may appear once appears again.
    Repeated { line: usize, keyword: &'static str },
    /// A slot, path or train id given twice for its kind.
    DuplicateId {
        line: usize,
        keyword: &'static str,
        id: usize,
    },
    /// The terrain's `heights` rows: `found` rows where `terrain` declared
    /// `expected`, detected at `line` (the line that interrupts them, an
    /// extra row, or one past the last line).
    TerrainRows {
        line: usize,
        expected: usize,
        found: usize,
    },
    /// A saved piece's corners are not a convex quadrilateral in order
    /// around it: a concave, crossed or degenerate quad (three corners on a
    /// line, or two equal).
    NotConvex { line: usize, slot: usize },
    /// No `view` line (a refusal of the whole file, with no line).
    NoView,
}

impl std::fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScenarioError::NotAScenario => {
                write!(f, "NotAScenario: the first line is not {HEADER:?}")
            }
            ScenarioError::UnknownLine { line, keyword } => {
                write!(f, "UnknownLine: line {line}: unknown keyword {keyword:?}")
            }
            ScenarioError::WrongCount {
                line,
                keyword,
                found,
            } => write!(f, "WrongCount: line {line}: {keyword} with {found} values"),
            ScenarioError::BadValue { line, field, value } => {
                write!(f, "BadValue: line {line}: {field} {value:?}")
            }
            ScenarioError::Repeated { line, keyword } => {
                write!(f, "Repeated: line {line}: a second {keyword}")
            }
            ScenarioError::DuplicateId { line, keyword, id } => {
                write!(f, "DuplicateId: line {line}: {keyword} {id} given twice")
            }
            ScenarioError::TerrainRows {
                line,
                expected,
                found,
            } => write!(
                f,
                "TerrainRows: line {line}: terrain declares {expected} rows of heights, {found} \
                 follow it"
            ),
            ScenarioError::NotConvex { line, slot } => write!(
                f,
                "NotConvex: line {line}: saved piece {slot} is not a convex quad in order"
            ),
            ScenarioError::NoView => write!(f, "NoView: no view line"),
        }
    }
}

impl std::error::Error for ScenarioError {}

struct Line<'t> {
    number: usize,
    keyword: &'static str,
    values: Vec<&'t str>,
}

impl Line<'_> {
    fn bad(&self, field: &'static str, index: usize) -> ScenarioError {
        ScenarioError::BadValue {
            line: self.number,
            field,
            value: self.values[index].to_string(),
        }
    }

    fn count(&self, ok: bool) -> Result<(), ScenarioError> {
        if ok {
            Ok(())
        } else {
            Err(ScenarioError::WrongCount {
                line: self.number,
                keyword: self.keyword,
                found: self.values.len(),
            })
        }
    }

    /// A finite number with `|value| <= limit`.
    fn number(&self, index: usize, field: &'static str, limit: f64) -> Result<f64, ScenarioError> {
        self.values[index]
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && value.abs() <= limit)
            .ok_or_else(|| self.bad(field, index))
    }

    /// A whole number accepted by `ok`.
    fn whole<T: std::str::FromStr>(
        &self,
        index: usize,
        field: &'static str,
        ok: impl Fn(&T) -> bool,
    ) -> Result<T, ScenarioError> {
        self.values[index]
            .parse::<T>()
            .ok()
            .filter(|value| ok(value))
            .ok_or_else(|| self.bad(field, index))
    }

    fn id(&self, index: usize, field: &'static str) -> Result<usize, ScenarioError> {
        self.whole(index, field, |_: &usize| true)
    }

    fn points(&self, from: usize, field: &'static str) -> Result<Vec<WorldPoint>, ScenarioError> {
        (from..self.values.len())
            .step_by(2)
            .map(|at| {
                Ok([
                    self.number(at, field, WORLD_LIMIT)?,
                    self.number(at + 1, field, WORLD_LIMIT)?,
                ])
            })
            .collect()
    }
}

const KEYWORDS: [&str; 7] = [
    "view",
    "terrain",
    "heights",
    "saved-piece",
    "player-path",
    "footprint",
    "train",
];

/// The terrain being read: the line that declared it, its size and the
/// heights so far.
struct OpenTerrain {
    rows: usize,
    cols: usize,
    heights: Vec<f64>,
}

/// Records `id` for `keyword`, refusing a second use.
fn unique(
    seen: &mut Vec<(&'static str, usize)>,
    line: &Line<'_>,
    id: usize,
) -> Result<usize, ScenarioError> {
    if seen.contains(&(line.keyword, id)) {
        return Err(ScenarioError::DuplicateId {
            line: line.number,
            keyword: line.keyword,
            id,
        });
    }
    seen.push((line.keyword, id));
    Ok(id)
}

/// Whether four corners, in order, turn the same way strictly at every
/// corner: for a quadrilateral, exactly a convex, non-degenerate one listed
/// around its boundary (either way). A crossed quad turns both ways.
fn convex(corners: &[WorldPoint; 4]) -> bool {
    let turn = |k: usize| {
        let [a, b, c] = [corners[k], corners[(k + 1) % 4], corners[(k + 2) % 4]];
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    let turns = [turn(0), turn(1), turn(2), turn(3)];
    turns.iter().all(|t| *t > 0.0) || turns.iter().all(|t| *t < 0.0)
}

/// Parses a version 1 scenario. The first line is exactly [`HEADER`].
/// Blank lines and lines starting with `#` are ignored; every other line is a
/// keyword and its values, separated by ASCII spaces or tabs.
pub fn parse(text: &str) -> Result<Scenario, ScenarioError> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, first)) if first == HEADER => {}
        _ => return Err(ScenarioError::NotAScenario),
    }
    let mut view = None;
    let mut input = SceneInput::default();
    let mut open: Option<OpenTerrain> = None;
    let mut seen: Vec<(&'static str, usize)> = Vec::new();
    let mut last_line = 1;
    for (index, raw) in lines {
        let number = index + 1;
        last_line = number;
        let mut words = raw.split([' ', '\t']).filter(|word| !word.is_empty());
        let Some(first) = words.next() else {
            continue;
        };
        if first.starts_with('#') {
            continue;
        }
        let Some(keyword) = KEYWORDS.iter().copied().find(|known| *known == first) else {
            return Err(ScenarioError::UnknownLine {
                line: number,
                keyword: first.to_string(),
            });
        };
        let line = Line {
            number,
            keyword,
            values: words.collect(),
        };
        if keyword != "heights" {
            if let Some(terrain) = &open {
                return Err(ScenarioError::TerrainRows {
                    line: number,
                    expected: terrain.rows,
                    found: terrain.heights.len() / terrain.cols,
                });
            }
        }
        match keyword {
            "view" => {
                line.count(line.values.len() == 5)?;
                if view.is_some() {
                    return Err(ScenarioError::Repeated {
                        line: number,
                        keyword,
                    });
                }
                let side = |value: &u32| (1..=MAX_FRAME_SIDE).contains(value);
                view = Some(ScenarioView {
                    centre: [
                        line.number(0, "centre x", WORLD_LIMIT)?,
                        line.number(1, "centre z", WORLD_LIMIT)?,
                    ],
                    px_per_cell: line.whole(2, "px_per_cell", |value| ZOOMS.contains(value))?,
                    width: line.whole(3, "width", side)?,
                    height: line.whole(4, "height", side)?,
                });
            }
            "terrain" => {
                line.count(line.values.len() == 2)?;
                if input.terrain.is_some() {
                    return Err(ScenarioError::Repeated {
                        line: number,
                        keyword,
                    });
                }
                let side = |value: &usize| (2..=MAX_TERRAIN_SIDE).contains(value);
                let rows = line.whole(0, "rows", side)?;
                let cols = line.whole(1, "cols", side)?;
                open = Some(OpenTerrain {
                    rows,
                    cols,
                    heights: Vec::with_capacity(rows * cols),
                });
            }
            "heights" => {
                let Some(terrain) = open.as_mut() else {
                    // After a complete terrain, an extra row; before any, a
                    // row with no terrain.
                    let (expected, found) = input
                        .terrain
                        .as_ref()
                        .map_or((0, 1), |terrain| (terrain.rows, terrain.rows + 1));
                    return Err(ScenarioError::TerrainRows {
                        line: number,
                        expected,
                        found,
                    });
                };
                line.count(line.values.len() == terrain.cols)?;
                for column in 0..terrain.cols {
                    terrain
                        .heights
                        .push(line.number(column, "height", HEIGHT_LIMIT)?);
                }
                if terrain.heights.len() == terrain.rows * terrain.cols {
                    let done = open.take().expect("terrain being read");
                    input.terrain = Some(TerrainInput {
                        rows: done.rows,
                        cols: done.cols,
                        heights: done.heights,
                        water: None,
                    });
                }
            }
            "saved-piece" => {
                line.count(line.values.len() == 9)?;
                let slot = unique(&mut seen, &line, line.id(0, "slot")?)?;
                let points = line.points(1, "corner")?;
                let corners = [points[0], points[1], points[2], points[3]];
                if !convex(&corners) {
                    return Err(ScenarioError::NotConvex { line: number, slot });
                }
                input.saved_track.push(SavedPieceInput { slot, corners });
            }
            "player-path" => {
                line.count(line.values.len() >= 5 && line.values.len() % 2 == 1)?;
                let path = unique(&mut seen, &line, line.id(0, "path")?)?;
                input.player_track.push(PlayerPathInput {
                    double: Vec::new(),
                    path,
                    points: line.points(1, "point")?,
                    grades: Vec::new(),
                    raised: Vec::new(),
                });
            }
            "footprint" => {
                line.count(line.values.len() == 9)?;
                let slot = unique(&mut seen, &line, line.id(0, "slot")?)?;
                let kind = match line.values[1] {
                    "station" => BuildingKind::Station,
                    "building" => BuildingKind::Building,
                    _ => return Err(line.bad("kind", 1)),
                };
                let orientation = match line.values[7] {
                    "declared" => Orientation::Declared,
                    "corroborated" => Orientation::Corroborated,
                    _ => return Err(line.bad("orientation", 7)),
                };
                let extent = match line.values[8] {
                    "declared" => Extent::Declared,
                    "decoded" => Extent::Decoded,
                    _ => return Err(line.bad("extent", 8)),
                };
                let half = |index, field| -> Result<f64, ScenarioError> {
                    let value = line.number(index, field, WORLD_LIMIT)?;
                    if value > 0.0 {
                        Ok(value)
                    } else {
                        Err(line.bad(field, index))
                    }
                };
                input.footprints.push(FootprintInput {
                    slot,
                    kind,
                    heading: line.number(2, "heading", MAX_HEADING)?,
                    centre: [
                        line.number(3, "centre x", WORLD_LIMIT)?,
                        line.number(4, "centre z", WORLD_LIMIT)?,
                    ],
                    half_extent: [half(5, "half x")?, half(6, "half z")?],
                    orientation,
                    extent,
                });
            }
            "train" => {
                line.count(line.values.len() >= 7 && line.values.len() % 2 == 1)?;
                let id = unique(&mut seen, &line, line.id(0, "id")?)?;
                let fraction = line.number(2, "fraction", 1.0)?;
                if fraction < 0.0 {
                    return Err(line.bad("fraction", 2));
                }
                input.trains.push(TrainInput {
                    id,
                    vehicles: line.whole(1, "vehicles", |value: &usize| *value <= MAX_VEHICLES)?,
                    fraction,
                    head_distance: None,
                    centre_line: line.points(3, "point")?,
                    lengths: Vec::new(),
                    fallback: None,
                });
            }
            _ => unreachable!("every keyword is handled"),
        }
    }
    if let Some(terrain) = open {
        return Err(ScenarioError::TerrainRows {
            line: last_line + 1,
            expected: terrain.rows,
            found: terrain.heights.len() / terrain.cols,
        });
    }
    Ok(Scenario {
        view: view.ok_or(ScenarioError::NoView)?,
        input,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "rt3-scenario 1
# a comment
view 92 92 32 64 64
terrain 3 2
heights 10 10
heights 10 0
heights 12 14
saved-piece 4 0 0 10 0 10 10 0 10
player-path 0 0 0 50 0
footprint 7 station 0.5 40 40 10 6 declared decoded
train 1 3 0.25 0 0 100 0
";

    #[test]
    fn a_small_scenario_is_read() {
        let scenario = parse(SMALL).expect("valid");
        assert_eq!(
            scenario.view,
            ScenarioView {
                centre: [92.0, 92.0],
                px_per_cell: 32,
                width: 64,
                height: 64,
            }
        );
        let terrain = scenario.input.terrain.as_ref().expect("terrain");
        assert_eq!((terrain.rows, terrain.cols), (3, 2));
        assert_eq!(terrain.heights, [10.0, 10.0, 10.0, 0.0, 12.0, 14.0]);
        assert_eq!(scenario.input.saved_track[0].corners[2], [10.0, 10.0]);
        assert_eq!(
            scenario.input.player_track[0].points,
            [[0.0, 0.0], [50.0, 0.0]]
        );
        let footprint = &scenario.input.footprints[0];
        assert_eq!((footprint.slot, footprint.heading), (7, 0.5));
        assert_eq!(footprint.kind, BuildingKind::Station);
        assert_eq!(footprint.extent, Extent::Decoded);
        assert_eq!(scenario.input.trains[0].vehicles, 3);
        // Tabs separate values as spaces do.
        let tabbed = SMALL.replace("view 92 92 32 64 64", "view\t92 92\t32 64 64");
        assert_eq!(parse(&tabbed), Ok(scenario));
    }

    fn bad(line: usize, field: &'static str, value: &str) -> ScenarioError {
        ScenarioError::BadValue {
            line,
            field,
            value: value.to_string(),
        }
    }

    #[test]
    fn malformed_scenarios_are_refused_by_name() {
        let with = |from: &str, to: &str| {
            assert!(SMALL.contains(from), "{from}");
            SMALL.replacen(from, to, 1)
        };
        for (text, expected) in [
            ("rt3-scenario 2\n".to_string(), ScenarioError::NotAScenario),
            (
                with("rt3-scenario 1", "rt3-scenario 1 "),
                ScenarioError::NotAScenario,
            ),
            (with("view 92 92 32 64 64\n", ""), ScenarioError::NoView),
            (
                with("# a comment", "camera 1"),
                ScenarioError::UnknownLine {
                    line: 2,
                    keyword: "camera".to_string(),
                },
            ),
            (
                with("view 92 92 32 64 64", "view 92 92 32 64"),
                ScenarioError::WrongCount {
                    line: 3,
                    keyword: "view",
                    found: 4,
                },
            ),
            (
                with("view 92 92 32", "view 92 92 0"),
                bad(3, "px_per_cell", "0"),
            ),
            (
                with("view 92 92 32", "view 92 92 16"),
                bad(3, "px_per_cell", "16"),
            ),
            (with("32 64 64", "32 4097 64"), bad(3, "width", "4097")),
            (
                with("32 64 64", "32 4294967295 4294967295"),
                bad(3, "width", "4294967295"),
            ),
            (with("view 92", "view 1e8"), bad(3, "centre x", "1e8")),
            (
                with("terrain 3 2", "terrain 9223372036854775808 2"),
                bad(4, "rows", "9223372036854775808"),
            ),
            (
                with("terrain 3 2", "terrain 3 1025"),
                bad(4, "cols", "1025"),
            ),
            (
                with("heights 10 0", "heights 10 inf"),
                bad(6, "height", "inf"),
            ),
            (
                with("heights 10 0", "heights -1e20 1e20"),
                bad(6, "height", "-1e20"),
            ),
            (
                with("heights 12 14\n", ""),
                ScenarioError::TerrainRows {
                    line: 7,
                    expected: 3,
                    found: 2,
                },
            ),
            (
                with("heights 12 14\n", "heights 12 14\nheights 1 1\n"),
                ScenarioError::TerrainRows {
                    line: 8,
                    expected: 3,
                    found: 4,
                },
            ),
            (
                with("terrain 3 2\n", "heights 1 1\nterrain 3 2\n"),
                ScenarioError::TerrainRows {
                    line: 4,
                    expected: 0,
                    found: 1,
                },
            ),
            (
                "rt3-scenario 1\nview 0 0 8 10 10\nterrain 2 2\nheights 1 1\n".to_string(),
                ScenarioError::TerrainRows {
                    line: 5,
                    expected: 2,
                    found: 1,
                },
            ),
            (
                with(
                    "player-path 0 0 0 50 0",
                    "player-path 0 0 0 10000000000000000 0",
                ),
                bad(9, "point", "10000000000000000"),
            ),
            (with("0.25", "1.5"), bad(11, "fraction", "1.5")),
            (with("0.25", "-0.5"), bad(11, "fraction", "-0.5")),
            (with("train 1 3", "train 1 65"), bad(11, "vehicles", "65")),
            (
                with("station 0.5", "station 1e20"),
                bad(10, "heading", "1e20"),
            ),
            (with("station 0.5", "depot 0.5"), bad(10, "kind", "depot")),
            (
                with("declared decoded", "declared measured"),
                bad(10, "extent", "measured"),
            ),
            (
                with("10 6 declared", "10 0 declared"),
                bad(10, "half z", "0"),
            ),
            (
                with("player-path 0 0 0 50 0", "player-path 0 0 0 50"),
                ScenarioError::WrongCount {
                    line: 9,
                    keyword: "player-path",
                    found: 4,
                },
            ),
            (
                format!("{SMALL}view 0 0 8 10 10\n"),
                ScenarioError::Repeated {
                    line: 12,
                    keyword: "view",
                },
            ),
            (
                format!("{SMALL}footprint 7 building 0 0 0 1 1 declared declared\n"),
                ScenarioError::DuplicateId {
                    line: 12,
                    keyword: "footprint",
                    id: 7,
                },
            ),
            (
                format!("{SMALL}train 1 1 0.5 0 0 10 0\n"),
                ScenarioError::DuplicateId {
                    line: 12,
                    keyword: "train",
                    id: 1,
                },
            ),
        ] {
            assert_eq!(parse(&text), Err(expected), "{text}");
        }
        // Round 2 of PR 187: a concave quad, a crossed one and a degenerate
        // one are refused; the same corners listed the other way round are
        // accepted.
        for corners in [
            "-20 -20 20 -20 20 20 10 0",
            "0 0 10 10 10 0 0 10",
            "0 0 5 0 10 0 0 10",
            "0 0 10 0 10 0 0 10",
        ] {
            assert_eq!(
                parse(&with("4 0 0 10 0 10 10 0 10", &format!("4 {corners}"))),
                Err(ScenarioError::NotConvex { line: 8, slot: 4 }),
                "{corners}"
            );
        }
        assert!(parse(&with("4 0 0 10 0 10 10 0 10", "4 0 10 10 10 10 0 0 0")).is_ok());
        // Only spaces and tabs separate values: a form feed is part of a
        // word.
        assert_eq!(
            parse(&with("view 92", "view\u{c}92")),
            Err(ScenarioError::UnknownLine {
                line: 3,
                keyword: "view\u{c}92".to_string(),
            })
        );
        // Ids are unique per kind, not across kinds.
        assert!(parse(&format!("{SMALL}saved-piece 7 0 0 1 0 1 1 0 1\n")).is_ok());
    }
}
