//! The synthetic scenario format, version 1 (milestone 9 claim C4, #186): a
//! declared text format holding a view, a small heightfield, saved and
//! player track, footprints and trains, so a frame can be drawn and hashed
//! with no private fixture. The format is specified in
//! `docs/evidence/raster2d-v1.md`.
//!
//! The parser takes text, not a path: the core does no I/O of its own.

use crate::scene::{
    Extent, FootprintInput, Orientation, PlayerPathInput, SavedPieceInput, SceneInput,
    TerrainInput, TrainInput,
};
use crate::WorldPoint;

/// The first line of every version 1 scenario.
pub const HEADER: &str = "rt3-scenario 1";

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

/// A named reason a scenario is refused. `line` counts from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScenarioError {
    /// The first line is not [`HEADER`].
    NotAScenario,
    /// A line starts with a word the format does not know.
    UnknownLine { line: usize, keyword: String },
    /// A line has the wrong number of values.
    WrongCount {
        line: usize,
        keyword: &'static str,
        found: usize,
    },
    /// A value cannot be read as what its field needs.
    BadValue {
        line: usize,
        field: &'static str,
        value: String,
    },
    /// A line that may appear once appears again.
    Repeated { line: usize, keyword: &'static str },
    /// `heights` rows do not follow `terrain`, or not as many as it says.
    TerrainRows { expected: usize, found: usize },
    /// No `view` line.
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
            ScenarioError::TerrainRows { expected, found } => write!(
                f,
                "TerrainRows: terrain declares {expected} rows of heights, {found} follow it"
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

impl<'t> Line<'t> {
    fn bad(&self, field: &'static str, value: &str) -> ScenarioError {
        ScenarioError::BadValue {
            line: self.number,
            field,
            value: value.to_string(),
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

    fn number(&self, index: usize, field: &'static str) -> Result<f64, ScenarioError> {
        let text = self.values[index];
        text.parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or_else(|| self.bad(field, text))
    }

    fn whole<T: std::str::FromStr>(
        &self,
        index: usize,
        field: &'static str,
    ) -> Result<T, ScenarioError> {
        let text = self.values[index];
        text.parse::<T>().map_err(|_| self.bad(field, text))
    }

    fn points(&self, from: usize, field: &'static str) -> Result<Vec<WorldPoint>, ScenarioError> {
        self.values[from..]
            .chunks(2)
            .enumerate()
            .map(|(pair, _)| {
                let at = from + 2 * pair;
                Ok([self.number(at, field)?, self.number(at + 1, field)?])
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

/// Parses a version 1 scenario. Blank lines and lines starting with `#` are
/// ignored; every other line is a keyword and its values, separated by
/// spaces.
pub fn parse(text: &str) -> Result<Scenario, ScenarioError> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, first)) if first.trim_end() == HEADER => {}
        _ => return Err(ScenarioError::NotAScenario),
    }
    let mut view = None;
    let mut input = SceneInput::default();
    // The terrain being read: its rows and columns, and the heights so far.
    let mut terrain: Option<(usize, usize, Vec<f64>)> = None;
    let mut rows_read = 0;
    for (index, raw) in lines {
        let number = index + 1;
        let raw = raw.trim();
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let mut words = raw.split_whitespace();
        let first = words.next().expect("a non-empty line has a word");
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
        let expected_rows = terrain.as_ref().map_or(0, |(rows, _, _)| *rows);
        if keyword != "heights" && terrain.is_some() && rows_read < expected_rows {
            return Err(ScenarioError::TerrainRows {
                expected: expected_rows,
                found: rows_read,
            });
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
                let positive = |index, field| -> Result<u32, ScenarioError> {
                    line.whole::<u32>(index, field).and_then(|value| {
                        if value > 0 {
                            Ok(value)
                        } else {
                            Err(line.bad(field, line.values[index]))
                        }
                    })
                };
                view = Some(ScenarioView {
                    centre: [line.number(0, "centre x")?, line.number(1, "centre z")?],
                    px_per_cell: positive(2, "px_per_cell")?,
                    width: positive(3, "width")?,
                    height: positive(4, "height")?,
                });
            }
            "terrain" => {
                line.count(line.values.len() == 2)?;
                if terrain.is_some() || input.terrain.is_some() {
                    return Err(ScenarioError::Repeated {
                        line: number,
                        keyword,
                    });
                }
                let rows: usize = line.whole(0, "rows")?;
                let cols: usize = line.whole(1, "cols")?;
                if rows < 2 {
                    return Err(line.bad("rows", line.values[0]));
                }
                if cols < 2 {
                    return Err(line.bad("cols", line.values[1]));
                }
                terrain = Some((rows, cols, Vec::with_capacity(rows * cols)));
                rows_read = 0;
            }
            "heights" => {
                let Some((rows, cols, heights)) = terrain.as_mut() else {
                    return Err(ScenarioError::TerrainRows {
                        expected: 0,
                        found: 1,
                    });
                };
                if rows_read == *rows {
                    return Err(ScenarioError::TerrainRows {
                        expected: *rows,
                        found: rows_read + 1,
                    });
                }
                line.count(line.values.len() == *cols)?;
                for column in 0..*cols {
                    heights.push(line.number(column, "height")?);
                }
                rows_read += 1;
                if rows_read == *rows {
                    let (rows, cols, heights) = terrain.take().expect("terrain being read");
                    input.terrain = Some(TerrainInput {
                        rows,
                        cols,
                        heights,
                    });
                }
            }
            "saved-piece" => {
                line.count(line.values.len() == 9)?;
                let points = line.points(1, "corner")?;
                input.saved_track.push(SavedPieceInput {
                    slot: line.whole(0, "slot")?,
                    corners: [points[0], points[1], points[2], points[3]],
                });
            }
            "player-path" => {
                line.count(line.values.len() >= 5 && line.values.len() % 2 == 1)?;
                input.player_track.push(PlayerPathInput {
                    path: line.whole(0, "path")?,
                    points: line.points(1, "point")?,
                });
            }
            "footprint" => {
                line.count(line.values.len() == 8)?;
                let orientation = match line.values[6] {
                    "declared" => Orientation::Declared,
                    "corroborated" => Orientation::Corroborated,
                    other => return Err(line.bad("orientation", other)),
                };
                let extent = match line.values[7] {
                    "declared" => Extent::Declared,
                    "decoded" => Extent::Decoded,
                    other => return Err(line.bad("extent", other)),
                };
                let half = |index, field| -> Result<f64, ScenarioError> {
                    line.number(index, field).and_then(|value| {
                        if value > 0.0 {
                            Ok(value)
                        } else {
                            Err(line.bad(field, line.values[index]))
                        }
                    })
                };
                input.footprints.push(FootprintInput {
                    slot: line.whole(0, "slot")?,
                    heading: line.number(1, "heading")?,
                    centre: [line.number(2, "centre x")?, line.number(3, "centre z")?],
                    half_extent: [half(4, "half x")?, half(5, "half z")?],
                    orientation,
                    extent,
                });
            }
            "train" => {
                line.count(line.values.len() >= 7 && line.values.len() % 2 == 1)?;
                let fraction = line.number(2, "fraction")?;
                if !(0.0..=1.0).contains(&fraction) {
                    return Err(line.bad("fraction", line.values[2]));
                }
                input.trains.push(TrainInput {
                    id: line.whole(0, "id")?,
                    vehicles: line.whole(1, "vehicles")?,
                    fraction,
                    centre_line: line.points(3, "point")?,
                });
            }
            _ => unreachable!("every keyword is handled"),
        }
    }
    if let Some((rows, _, _)) = terrain {
        return Err(ScenarioError::TerrainRows {
            expected: rows,
            found: rows_read,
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
footprint 7 0.5 40 40 10 6 declared decoded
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
        assert_eq!(footprint.extent, Extent::Decoded);
        assert_eq!(scenario.input.trains[0].vehicles, 3);
    }

    #[test]
    fn malformed_scenarios_are_refused_by_name() {
        let with = |from: &str, to: &str| SMALL.replacen(from, to, 1);
        for (text, expected) in [
            ("rt3-scenario 2\n".to_string(), ScenarioError::NotAScenario),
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
                ScenarioError::BadValue {
                    line: 3,
                    field: "px_per_cell",
                    value: "0".to_string(),
                },
            ),
            (
                with("heights 10 0", "heights 10 inf"),
                ScenarioError::BadValue {
                    line: 6,
                    field: "height",
                    value: "inf".to_string(),
                },
            ),
            (
                with("heights 12 14\n", ""),
                ScenarioError::TerrainRows {
                    expected: 3,
                    found: 2,
                },
            ),
            (
                with("heights 12 14\n", "heights 12 14\nheights 1 1\n"),
                ScenarioError::TerrainRows {
                    expected: 0,
                    found: 1,
                },
            ),
            (
                with("0.25", "1.5"),
                ScenarioError::BadValue {
                    line: 11,
                    field: "fraction",
                    value: "1.5".to_string(),
                },
            ),
            (
                with("declared decoded", "declared measured"),
                ScenarioError::BadValue {
                    line: 10,
                    field: "extent",
                    value: "measured".to_string(),
                },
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
        ] {
            assert_eq!(parse(&text), Err(expected), "{text}");
        }
    }
}
