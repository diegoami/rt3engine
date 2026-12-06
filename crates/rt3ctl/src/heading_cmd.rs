//! The C1 check of milestone 9 (#135): is a building marker's saved heading
//! corroborated by what the original's editor shows?
//!
//! The evidence is a **manifest** of observations from an editor session
//! (`docs/evidence/c1-heading-protocol.md`): buildings placed at known
//! rotation steps, saved, and photographed. For each placement the manifest
//! holds the heading and position the save stores (derived numbers, no
//! original bytes) and two screen points read from the capture: the
//! building's centre and the middle of its front face.
//!
//! The check is independent of the heading's decoder. It fits the screen
//! points to the world with an affine map from the placements' own saved
//! positions, turns each front vector into a world direction, and asks which
//! of the eight hypotheses (the model's front along local `+X`, `-X`, `+Z` or
//! `-Z`; positive or negative turning sense) predicts every observed
//! direction within [`TOLERANCE_DEGREES`]. C1 needs exactly one, for every
//! series, with one sense shared by all, and the rotate key's step to fit the
//! saved headings.
//!
//! **Model.** For a heading `h` and sense `s` (±1) let `t = s·h`. Local `+X`
//! is the world vector `(cos t, −sin t)` and local `+Z` is `(sin t, cos t)`,
//! in world `(x, z)`: sense `+` is the convention traced for city markers
//! ([`SENSE_IN_USE`], `docs/evidence/gmp-cities-v1.md`), which the client
//! draws.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rt3_kit::buildings;
use rt3_kit::save::sha256;
use serde_json::{json, Value};

/// How far an observed front may be from a hypothesis's prediction. The
/// observations are points read by eye from a perspective capture, so the
/// tolerance is wide; a series whose observations cannot tell the eight
/// hypotheses apart is refused as ambiguous.
pub const TOLERANCE_DEGREES: f64 = 30.0;

/// The worst distance, in pixels, between a placement's captured centre and
/// the affine map's prediction from its saved position. Beyond it the capture
/// is not an undisturbed view of one camera over level ground.
pub const MAX_CALIBRATION_RESIDUAL_PX: f64 = 30.0;

/// The turning sense the client draws with (`client_core::scene::local_x_axis`).
/// A manifest whose claim differs means the client's convention is wrong and
/// is to be changed with the evidence, not the claim.
pub const SENSE_IN_USE: Sense = Sense::Positive;

/// The saved heading's tolerance against `h0 + presses · step`, in radians
/// (the saved values are f32).
pub const STEP_TOLERANCE_RADIANS: f64 = 1e-3;

/// The local axis the building's front faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Front {
    PlusX,
    MinusX,
    PlusZ,
    MinusZ,
}

impl Front {
    pub const ALL: [Front; 4] = [Front::PlusX, Front::MinusX, Front::PlusZ, Front::MinusZ];

    pub fn name(self) -> &'static str {
        match self {
            Front::PlusX => "+x",
            Front::MinusX => "-x",
            Front::PlusZ => "+z",
            Front::MinusZ => "-z",
        }
    }

    fn parse(text: &str) -> Option<Front> {
        Front::ALL.into_iter().find(|front| front.name() == text)
    }

    fn local(self) -> [f64; 2] {
        match self {
            Front::PlusX => [1.0, 0.0],
            Front::MinusX => [-1.0, 0.0],
            Front::PlusZ => [0.0, 1.0],
            Front::MinusZ => [0.0, -1.0],
        }
    }
}

/// Whether a positive heading turns as the city trace says (`Positive`: a
/// quarter turn takes local `+Z` to world `+X`) or the other way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sense {
    Positive,
    Negative,
}

impl Sense {
    pub fn name(self) -> &'static str {
        match self {
            Sense::Positive => "+",
            Sense::Negative => "-",
        }
    }

    fn parse(text: &str) -> Option<Sense> {
        match text {
            "+" => Some(Sense::Positive),
            "-" => Some(Sense::Negative),
            _ => None,
        }
    }

    fn sign(self) -> f64 {
        match self {
            Sense::Positive => 1.0,
            Sense::Negative => -1.0,
        }
    }
}

/// One of the eight readings of a heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hypothesis {
    pub front: Front,
    pub sense: Sense,
}

impl Hypothesis {
    /// Every reading, front-major.
    pub fn all() -> Vec<Hypothesis> {
        Front::ALL
            .into_iter()
            .flat_map(|front| {
                [Sense::Positive, Sense::Negative]
                    .into_iter()
                    .map(move |sense| Hypothesis { front, sense })
            })
            .collect()
    }

    /// The world direction `(x, z)` the front faces at saved heading `h`.
    pub fn front_world(self, heading: f64) -> [f64; 2] {
        let t = self.sense.sign() * heading;
        let (sin, cos) = t.sin_cos();
        let [a, b] = self.front.local();
        [a * cos + b * sin, -a * sin + b * cos]
    }

    pub fn label(self) -> String {
        format!("front {} sense {}", self.front.name(), self.sense.name())
    }
}

/// One placed building: what its save stores and what its capture shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub slot: usize,
    /// How many rotate presses it took, counted as the series defines.
    pub presses: i64,
    /// The saved heading, radians modulo a turn.
    pub heading: f64,
    /// The saved position anchor `[x, y, z]`.
    pub position: [f64; 3],
    /// The capture's pixel at the building's centre.
    pub base_px: [f64; 2],
    /// The capture's pixel at the middle of the front face.
    pub front_px: [f64; 2],
    /// The capture file the points were read from (named, never committed).
    pub capture: String,
}

/// A run of placements of one building type in one save and one camera.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub id: String,
    pub save: String,
    pub building_type: String,
    pub placements: Vec<Placement>,
}

/// A saved file the observations were made on, bound by its hash.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedFile {
    pub file: String,
    pub sha256: String,
}

/// What the operator concluded; the check confirms it.
#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    pub sense: Sense,
    /// The heading added by one rotate press, radians (signed).
    pub step_radians: f64,
    pub fronts: BTreeMap<String, Front>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub saves: Vec<SavedFile>,
    pub claim: Claim,
    pub series: Vec<Series>,
}

/// Why a series cannot be judged.
#[derive(Debug, Clone, PartialEq)]
pub enum FitError {
    TooFewPlacements {
        found: usize,
    },
    /// The placements' saved positions lie on a line (or one point), so the
    /// capture cannot fix the map from world to screen.
    CollinearPositions,
    /// The affine map is singular, or a number is not finite.
    DegenerateCalibration,
    /// A placement's captured centre is farther than
    /// [`MAX_CALIBRATION_RESIDUAL_PX`] from where the map puts it.
    PoorCalibration {
        residual_px: f64,
    },
}

impl std::fmt::Display for FitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FitError::TooFewPlacements { found } => {
                write!(f, "{found} placements; at least 4 are needed")
            }
            FitError::CollinearPositions => write!(f, "the placements' positions are collinear"),
            FitError::DegenerateCalibration => write!(f, "the world-to-screen map is degenerate"),
            FitError::PoorCalibration { residual_px } => write!(
                f,
                "calibration residual {residual_px:.1} px exceeds {MAX_CALIBRATION_RESIDUAL_PX} px"
            ),
        }
    }
}

/// The verdict on one series.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesFit {
    pub id: String,
    /// The hypotheses every placement agrees with, within the tolerance.
    pub fitting: Vec<Hypothesis>,
    /// The worst calibration residual, in pixels.
    pub residual_px: f64,
    /// Each placement's observed front as a world angle in degrees.
    pub observed_degrees: Vec<f64>,
}

fn wrap(angle: f64) -> f64 {
    let mut a = angle.rem_euclid(TAU);
    if a > PI {
        a -= TAU;
    }
    a
}

fn angle_of(vector: [f64; 2]) -> f64 {
    vector[1].atan2(vector[0])
}

/// A placement's saved world `(x, z)` and its captured pixel.
type WorldPixel = ([f64; 2], [f64; 2]);

type Affine = ([[f64; 2]; 2], [f64; 2]);

/// The affine map from world `(x, z)` to pixels, least squares over the
/// points `(world, pixel)`: `px = m · w + t`. Also the worst residual.
fn calibrate(points: &[WorldPixel]) -> Result<(Affine, f64), FitError> {
    let n = points.len() as f64;
    let mean = |pick: fn(&WorldPixel) -> [f64; 2]| {
        let sum = points.iter().fold([0.0, 0.0], |acc, point| {
            let v = pick(point);
            [acc[0] + v[0], acc[1] + v[1]]
        });
        [sum[0] / n, sum[1] / n]
    };
    let wc = mean(|point| point.0);
    let pc = mean(|point| point.1);
    let (mut sww, mut swp) = ([[0.0f64; 2]; 2], [[0.0f64; 2]; 2]);
    for (w, p) in points {
        let dw = [w[0] - wc[0], w[1] - wc[1]];
        let dp = [p[0] - pc[0], p[1] - pc[1]];
        for i in 0..2 {
            for j in 0..2 {
                sww[i][j] += dw[i] * dw[j];
                swp[i][j] += dp[i] * dw[j];
            }
        }
    }
    let det = sww[0][0] * sww[1][1] - sww[0][1] * sww[1][0];
    let trace = sww[0][0] + sww[1][1];
    // det / trace² is zero for a line and at most 1/4 for a round scatter.
    if det.is_nan() || det <= 1e-6 * trace * trace {
        return Err(FitError::CollinearPositions);
    }
    let inverse = [
        [sww[1][1] / det, -sww[0][1] / det],
        [-sww[1][0] / det, sww[0][0] / det],
    ];
    let mut m = [[0.0f64; 2]; 2];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = swp[i][0] * inverse[0][j] + swp[i][1] * inverse[1][j];
        }
    }
    let t = [
        pc[0] - (m[0][0] * wc[0] + m[0][1] * wc[1]),
        pc[1] - (m[1][0] * wc[0] + m[1][1] * wc[1]),
    ];
    let residual = points
        .iter()
        .map(|(w, p)| {
            let q = [
                m[0][0] * w[0] + m[0][1] * w[1] + t[0],
                m[1][0] * w[0] + m[1][1] * w[1] + t[1],
            ];
            (q[0] - p[0]).hypot(q[1] - p[1])
        })
        .fold(0.0, f64::max);
    Ok(((m, t), residual))
}

/// Judges one series: calibrates the camera from the placements' saved
/// positions, reads each front as a world direction and keeps the
/// hypotheses that predict all of them.
pub fn fit_series(series: &Series, tolerance_degrees: f64) -> Result<SeriesFit, FitError> {
    if series.placements.len() < 4 {
        return Err(FitError::TooFewPlacements {
            found: series.placements.len(),
        });
    }
    let finite = series.placements.iter().all(|p| {
        p.heading.is_finite()
            && p.position.iter().all(|v| v.is_finite())
            && p.base_px.iter().all(|v| v.is_finite())
            && p.front_px.iter().all(|v| v.is_finite())
    });
    if !finite {
        return Err(FitError::DegenerateCalibration);
    }
    let points: Vec<WorldPixel> = series
        .placements
        .iter()
        .map(|p| ([p.position[0], p.position[2]], p.base_px))
        .collect();
    let ((m, _), residual_px) = calibrate(&points)?;
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    if det.is_nan() || det.abs() <= 1e-12 {
        return Err(FitError::DegenerateCalibration);
    }
    if residual_px > MAX_CALIBRATION_RESIDUAL_PX {
        return Err(FitError::PoorCalibration { residual_px });
    }
    let inverse = [
        [m[1][1] / det, -m[0][1] / det],
        [-m[1][0] / det, m[0][0] / det],
    ];
    let observed: Vec<f64> = series
        .placements
        .iter()
        .map(|p| {
            let screen = [p.front_px[0] - p.base_px[0], p.front_px[1] - p.base_px[1]];
            angle_of([
                inverse[0][0] * screen[0] + inverse[0][1] * screen[1],
                inverse[1][0] * screen[0] + inverse[1][1] * screen[1],
            ])
        })
        .collect();
    let tolerance = tolerance_degrees.to_radians();
    let fitting = Hypothesis::all()
        .into_iter()
        .filter(|hypothesis| {
            series.placements.iter().zip(&observed).all(|(p, seen)| {
                wrap(angle_of(hypothesis.front_world(p.heading)) - seen).abs() <= tolerance
            })
        })
        .collect();
    Ok(SeriesFit {
        id: series.id.clone(),
        fitting,
        residual_px,
        observed_degrees: observed.iter().map(|a| a.to_degrees()).collect(),
    })
}

/// The worst disagreement, in radians, between each placement's saved
/// heading and `h0 + (presses - presses0) · step`, taken from the first
/// placement.
pub fn step_error(series: &Series, step_radians: f64) -> f64 {
    let Some(first) = series.placements.first() else {
        return 0.0;
    };
    series
        .placements
        .iter()
        .map(|p| {
            wrap(p.heading - first.heading - (p.presses - first.presses) as f64 * step_radians)
                .abs()
        })
        .fold(0.0, f64::max)
}

/// What the check found over a whole manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub fits: Vec<Result<SeriesFit, (String, FitError)>>,
    /// Problems; empty when C1's public half holds.
    pub problems: Vec<String>,
}

impl Verdict {
    pub fn holds(&self) -> bool {
        self.problems.is_empty()
    }
}

/// Checks the manifest: every series has exactly one fitting hypothesis, the
/// operator's claim names it, the sense is one for all and is the one the
/// client draws, the rotate step fits the saved headings, and the series
/// cover a station and a non-station building.
pub fn check(manifest: &Manifest) -> Verdict {
    let mut problems = Vec::new();
    let mut fits = Vec::new();
    let mut senses = Vec::new();
    for series in &manifest.series {
        match fit_series(series, TOLERANCE_DEGREES) {
            Err(error) => {
                problems.push(format!("series {}: {error}", series.id));
                fits.push(Err((series.id.clone(), error)));
            }
            Ok(fit) => {
                match fit.fitting.as_slice() {
                    [] => problems.push(format!(
                        "series {}: no hypothesis predicts every observed front",
                        series.id
                    )),
                    [one] => {
                        senses.push(one.sense);
                        match manifest.claim.fronts.get(&series.id) {
                            Some(claimed) if *claimed == one.front => {}
                            Some(claimed) => problems.push(format!(
                                "series {}: the claim says front {}, the observations fit {}",
                                series.id,
                                claimed.name(),
                                one.label()
                            )),
                            None => problems.push(format!(
                                "series {}: the claim names no front for it",
                                series.id
                            )),
                        }
                    }
                    many => problems.push(format!(
                        "series {}: ambiguous, {} hypotheses fit ({})",
                        series.id,
                        many.len(),
                        many.iter()
                            .map(|h| h.label())
                            .collect::<Vec<_>>()
                            .join("; ")
                    )),
                }
                fits.push(Ok(fit));
            }
        }
        let error = step_error(series, manifest.claim.step_radians);
        if error > STEP_TOLERANCE_RADIANS {
            problems.push(format!(
                "series {}: saved headings do not follow {} rad per press (worst {error:.4} rad)",
                series.id, manifest.claim.step_radians
            ));
        }
    }
    if senses.windows(2).any(|pair| pair[0] != pair[1]) {
        problems.push("the series fit different turning senses".to_string());
    }
    if let Some(sense) = senses.first() {
        if *sense != manifest.claim.sense {
            problems.push(format!(
                "the claim says sense {}, the observations fit {}",
                manifest.claim.sense.name(),
                sense.name()
            ));
        }
    }
    if manifest.claim.sense != SENSE_IN_USE {
        problems.push(format!(
            "the claim's sense {} is not the one the client draws ({}): change \
             client_core::scene::local_x_axis and engine::site::rectangle with this evidence",
            manifest.claim.sense.name(),
            SENSE_IN_USE.name()
        ));
    }
    let station = |series: &Series| series.building_type.contains("Station");
    if !manifest.series.iter().any(station) {
        problems.push("no series is a station building".to_string());
    }
    if manifest.series.iter().all(station) {
        problems.push("no series is a non-station building".to_string());
    }
    Verdict { fits, problems }
}

/// One discrepancy between the manifest and the saved files it names.
pub type Mismatch = String;

type MarkerRow = (usize, String, [f32; 3], f64);

/// Checks the manifest against the saved files in `dir`: each file's hash,
/// and each placement's marker (type, position and heading).
pub fn check_saves(manifest: &Manifest, dir: &Path) -> Vec<Mismatch> {
    let mut mismatches = Vec::new();
    let mut loaded: BTreeMap<&str, Vec<MarkerRow>> = BTreeMap::new();
    for saved in &manifest.saves {
        let bytes = match fs::read(dir.join(&saved.file)) {
            Ok(bytes) => bytes,
            Err(error) => {
                mismatches.push(format!("{}: cannot read ({error})", saved.file));
                continue;
            }
        };
        let digest: String = sha256(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if digest != saved.sha256 {
            mismatches.push(format!(
                "{}: SHA-256 is {digest}, the manifest has {}",
                saved.file, saved.sha256
            ));
            continue;
        }
        let markers = buildings::read(&bytes)
            .and_then(|collection| buildings::read_markers(&bytes, &collection));
        let Some(markers) = markers else {
            mismatches.push(format!("{}: building markers do not read", saved.file));
            continue;
        };
        loaded.insert(
            &saved.file,
            markers
                .iter()
                .map(|marker| {
                    (
                        marker.slot,
                        String::from_utf8_lossy(marker.fields[0])
                            .trim_end_matches('\0')
                            .to_owned(),
                        marker.position,
                        f64::from(marker.rotation[1]).rem_euclid(TAU),
                    )
                })
                .collect(),
        );
    }
    for series in &manifest.series {
        if !manifest.saves.iter().any(|saved| saved.file == series.save) {
            mismatches.push(format!(
                "series {}: save {} is not listed in the manifest",
                series.id, series.save
            ));
            continue;
        }
        let Some(markers) = loaded.get(series.save.as_str()) else {
            continue; // already reported above
        };
        for placement in &series.placements {
            let Some((_, name, position, heading)) =
                markers.iter().find(|marker| marker.0 == placement.slot)
            else {
                mismatches.push(format!(
                    "series {}: slot {} is not in {}",
                    series.id, placement.slot, series.save
                ));
                continue;
            };
            if *name != series.building_type {
                mismatches.push(format!(
                    "series {} slot {}: the save has {name}, the manifest {}",
                    series.id, placement.slot, series.building_type
                ));
            }
            let moved = position
                .iter()
                .zip(placement.position)
                .any(|(saved, noted)| (f64::from(*saved) - noted).abs() > 0.01);
            if moved {
                mismatches.push(format!(
                    "series {} slot {}: the save has position {position:?}, the manifest {:?}",
                    series.id, placement.slot, placement.position
                ));
            }
            if wrap(heading - placement.heading).abs() > 1e-4 {
                mismatches.push(format!(
                    "series {} slot {}: the save has heading {heading:.6}, the manifest {:.6}",
                    series.id, placement.slot, placement.heading
                ));
            }
        }
    }
    mismatches
}

fn number(value: &Value, what: &str) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{what}: not a finite number"))
}

fn pair(value: &Value, what: &str) -> Result<[f64; 2], String> {
    let items = value
        .as_array()
        .filter(|items| items.len() == 2)
        .ok_or_else(|| format!("{what}: a capture point is not a pair of numbers"))?;
    Ok([number(&items[0], what)?, number(&items[1], what)?])
}

fn text<'a>(value: &'a Value, key: &str, what: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("{what}: `{key}` is missing or not a string"))
}

fn parse_placement(p: &Value, what: &str) -> Result<Placement, String> {
    let position = p
        .get("position")
        .and_then(Value::as_array)
        .filter(|items| items.len() == 3)
        .ok_or_else(|| format!("{what}: `position` is not three numbers"))?;
    Ok(Placement {
        slot: p
            .get("slot")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("{what}: `slot` is missing"))? as usize,
        presses: p
            .get("presses")
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("{what}: `presses` is missing"))?,
        heading: number(p.get("heading").unwrap_or(&Value::Null), what)?,
        position: [
            number(&position[0], what)?,
            number(&position[1], what)?,
            number(&position[2], what)?,
        ],
        base_px: pair(p.get("base_px").unwrap_or(&Value::Null), what)?,
        front_px: pair(p.get("front_px").unwrap_or(&Value::Null), what)?,
        capture: text(p, "capture", what)?.to_owned(),
    })
}

/// Parses a manifest (`version` 1).
pub fn parse_manifest(source: &str) -> Result<Manifest, String> {
    let root: Value = serde_json::from_str(source).map_err(|error| error.to_string())?;
    if root.get("version").and_then(Value::as_u64) != Some(1) {
        return Err("`version` must be 1".to_string());
    }
    let saves = root
        .get("saves")
        .and_then(Value::as_array)
        .ok_or("`saves` is missing")?
        .iter()
        .map(|saved| {
            let digest = text(saved, "sha256", "a save")?;
            if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("a save's `sha256` is not 64 hex digits".to_string());
            }
            Ok(SavedFile {
                file: text(saved, "file", "a save")?.to_owned(),
                sha256: digest.to_ascii_lowercase(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let claim = root.get("claim").ok_or("`claim` is missing")?;
    let sense = Sense::parse(text(claim, "sense", "claim")?).ok_or("claim: `sense` is + or -")?;
    let fronts = claim
        .get("fronts")
        .and_then(Value::as_object)
        .ok_or("claim: `fronts` is missing")?
        .iter()
        .map(|(id, front)| {
            front
                .as_str()
                .and_then(Front::parse)
                .map(|front| (id.clone(), front))
                .ok_or_else(|| format!("claim: the front of {id} is not +x, -x, +z or -z"))
        })
        .collect::<Result<BTreeMap<_, _>, String>>()?;
    let claim = Claim {
        sense,
        step_radians: number(
            claim.get("step_radians").unwrap_or(&Value::Null),
            "claim: `step_radians`",
        )?,
        fronts,
    };
    let series = root
        .get("series")
        .and_then(Value::as_array)
        .ok_or("`series` is missing")?
        .iter()
        .map(|series| {
            let id = text(series, "id", "a series")?.to_owned();
            let what = format!("series {id}");
            let placements = series
                .get("placements")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{what}: `placements` is missing"))?
                .iter()
                .map(|p| parse_placement(p, &what))
                .collect::<Result<Vec<_>, String>>()?;
            Ok(Series {
                save: text(series, "save", &what)?.to_owned(),
                building_type: text(series, "type", &what)?.to_owned(),
                id,
                placements,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut ids: Vec<&str> = series.iter().map(|s| s.id.as_str()).collect();
    ids.sort_unstable();
    if ids.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("two series share an id".to_string());
    }
    Ok(Manifest {
        saves,
        claim,
        series,
    })
}

/// Arguments of `rt3ctl map heading-fit`.
pub struct HeadingFit {
    pub manifest: PathBuf,
    pub saves: Option<PathBuf>,
    pub json: bool,
}

/// Arguments of `rt3ctl map heading-draft`.
pub struct HeadingDraft {
    pub save: PathBuf,
    pub series: String,
    pub building_type: String,
    pub first_press: i64,
}

/// Parses the arguments after `map heading-fit`.
pub fn parse_fit<'a, I>(mut args: I) -> Result<HeadingFit, String>
where
    I: Iterator<Item = &'a String>,
{
    let manifest = args
        .next()
        .filter(|value| !value.starts_with("--") && !value.is_empty())
        .ok_or("map heading-fit needs a manifest file")?;
    let (mut saves, mut json) = (None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--saves" => {
                saves = Some(PathBuf::from(
                    args.next()
                        .ok_or("map heading-fit: --saves needs a directory")?,
                ))
            }
            other => return Err(format!("map heading-fit: unexpected argument {other}")),
        }
    }
    Ok(HeadingFit {
        manifest: PathBuf::from(manifest),
        saves,
        json,
    })
}

/// Parses the arguments after `map heading-draft`.
pub fn parse_draft<'a, I>(mut args: I) -> Result<HeadingDraft, String>
where
    I: Iterator<Item = &'a String>,
{
    let save = args
        .next()
        .filter(|value| !value.starts_with("--") && !value.is_empty())
        .ok_or("map heading-draft needs a save or map file")?;
    let (mut series, mut building_type, mut first_press) = (None, None, 0i64);
    while let Some(arg) = args.next() {
        let name = arg.as_str();
        match name {
            "--series" | "--type" | "--first-press" => {
                let value = args
                    .next()
                    .ok_or_else(|| format!("map heading-draft: {name} needs a value"))?;
                match name {
                    "--series" => series = Some(value.clone()),
                    "--type" => building_type = Some(value.clone()),
                    _ => {
                        first_press = value
                            .parse()
                            .map_err(|_| "map heading-draft: --first-press is a whole number")?
                    }
                }
            }
            other => return Err(format!("map heading-draft: unexpected argument {other}")),
        }
    }
    Ok(HeadingDraft {
        save: PathBuf::from(save),
        series: series.ok_or("map heading-draft needs --series <id>")?,
        building_type: building_type.ok_or("map heading-draft needs --type <building type>")?,
        first_press,
    })
}

/// Prints the verdict of a manifest; exit status 0 only when it holds (and
/// the saves match, when `--saves` is given).
pub fn run_fit(command: HeadingFit) -> ExitCode {
    let source = match fs::read_to_string(&command.manifest) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("rt3ctl: cannot read the manifest: {error}");
            return ExitCode::from(1);
        }
    };
    let manifest = match parse_manifest(&source) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("rt3ctl: the manifest is malformed: {error}");
            return ExitCode::from(1);
        }
    };
    let verdict = check(&manifest);
    let mismatches = command
        .saves
        .as_deref()
        .map(|dir| check_saves(&manifest, dir));
    let held = verdict.holds() && mismatches.as_ref().is_none_or(Vec::is_empty);
    let labels = |fit: &SeriesFit| fit.fitting.iter().map(|h| h.label()).collect::<Vec<_>>();
    if command.json {
        let series: Vec<Value> = verdict
            .fits
            .iter()
            .map(|fit| match fit {
                Ok(fit) => json!({
                    "series": fit.id,
                    "fitting": labels(fit),
                    "residual_px": fit.residual_px,
                    "observed_degrees": fit.observed_degrees,
                }),
                Err((id, error)) => json!({"series": id, "error": error.to_string()}),
            })
            .collect();
        println!(
            "{}",
            json!({
                "held": held,
                "series": series,
                "problems": verdict.problems,
                "saves_checked": mismatches.is_some(),
                "save_mismatches": mismatches.clone().unwrap_or_default(),
            })
        );
    } else {
        for fit in &verdict.fits {
            match fit {
                Ok(fit) => println!(
                    "series {}: {} fitting ({}), calibration residual {:.1} px",
                    fit.id,
                    fit.fitting.len(),
                    labels(fit).join("; "),
                    fit.residual_px
                ),
                Err((id, error)) => println!("series {id}: {error}"),
            }
        }
        for problem in &verdict.problems {
            println!("problem: {problem}");
        }
        match &mismatches {
            Some(list) if list.is_empty() => println!("saves: every placement matches its save"),
            Some(list) => list.iter().for_each(|m| println!("save mismatch: {m}")),
            None => println!("saves: not checked (no --saves)"),
        }
        println!(
            "{}",
            if held {
                "C1 evidence holds"
            } else {
                "C1 evidence does not hold"
            }
        );
    }
    if held {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// A manifest skeleton for one series from a save: the markers of the given
/// type in slot order, with their saved heading and position, and the
/// presses counted up from `first_press`. The capture points are for the
/// operator to read from the capture; they are `null`, which
/// [`parse_manifest`] refuses until they are filled in. The claim is the
/// operator's to write.
pub fn draft(
    bytes: &[u8],
    file: &str,
    series: &str,
    building_type: &str,
    first_press: i64,
) -> Result<Value, String> {
    let markers = buildings::read(bytes)
        .and_then(|collection| buildings::read_markers(bytes, &collection))
        .ok_or("the building markers do not read")?;
    let digest: String = sha256(bytes).iter().map(|b| format!("{b:02x}")).collect();
    let placements: Vec<Value> = markers
        .iter()
        .filter(|marker| {
            String::from_utf8_lossy(marker.fields[0]).trim_end_matches('\0') == building_type
        })
        .enumerate()
        .map(|(index, marker)| {
            json!({
                "slot": marker.slot,
                "presses": first_press + index as i64,
                "heading": f64::from(marker.rotation[1]).rem_euclid(TAU),
                "position": marker.position,
                "base_px": null,
                "front_px": null,
                "capture": "FILL-IN.png",
            })
        })
        .collect();
    if placements.is_empty() {
        return Err(format!("no marker of type {building_type} in the save"));
    }
    Ok(json!({
        "version": 1,
        "saves": [{"file": file, "sha256": digest}],
        "series": [{
            "id": series,
            "save": file,
            "type": building_type,
            "placements": placements,
        }],
    }))
}

/// Prints [`draft`] for a save file.
pub fn run_draft(command: HeadingDraft) -> ExitCode {
    let bytes = match fs::read(&command.save) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("rt3ctl: cannot read the save: {error}");
            return ExitCode::from(1);
        }
    };
    let file = command
        .save
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match draft(
        &bytes,
        &file,
        &command.series,
        &command.building_type,
        command.first_press,
    ) {
        Ok(value) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&value).expect("a JSON value serialises")
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("rt3ctl: {error}");
            ExitCode::from(1)
        }
    }
}
