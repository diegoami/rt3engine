//! The C1 check of milestone 9 (#135): the heading-fit logic over synthetic
//! observations (always run), the committed observations of the editor
//! session (run once `docs/evidence/c1-heading-observations-v1.json`
//! exists), and their binding to the saved files (run with `RT3_C1_SAVES`
//! and, for the drafting test, `RT3_TRACK_SAVE`). Protocol:
//! `docs/evidence/c1-heading-protocol.md`.
//!
//! The synthetic tests prove the discriminator: it recovers each of the
//! eight hypotheses from a camera it has to calibrate itself, and refuses an
//! observation set that cannot tell them apart. They are **not** evidence for
//! C1. C1 is met only by the committed manifest of a real editor session.

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
use std::path::{Path, PathBuf};

use rt3ctl::heading_cmd::{
    check, check_saves, draft, fit_series, parse_manifest, step_error, Claim, FitError, Front,
    Hypothesis, Manifest, Placement, SavedFile, Sense, Series, TOLERANCE_DEGREES,
};
use serde_json::{json, Value};

const MANIFEST: &str = "../../docs/evidence/c1-heading-observations-v1.json";

/// A tilted, foreshortened, sheared camera: world `(x, z)` to pixels.
fn camera(world: [f64; 2]) -> [f64; 2] {
    [
        0.11 * world[0] - 0.04 * world[1] + 310.0,
        0.035 * world[0] + 0.055 * world[1] + 120.0,
    ]
}

fn placement(
    index: usize,
    heading: f64,
    presses: i64,
    hypothesis: Hypothesis,
    turn_error: f64,
) -> Placement {
    let position = [
        1000.0 + (index % 3) as f64 * 420.0,
        12.0,
        2000.0 + (index / 3) as f64 * 380.0,
    ];
    let front = hypothesis.front_world(heading);
    let (sin, cos) = turn_error.sin_cos();
    let front = [
        front[0] * cos - front[1] * sin,
        front[0] * sin + front[1] * cos,
    ];
    let base = camera([position[0], position[2]]);
    let tip = camera([position[0] + 80.0 * front[0], position[2] + 80.0 * front[1]]);
    Placement {
        slot: 700 + index,
        presses,
        heading,
        position,
        base_px: base,
        front_px: tip,
        capture: "synthetic.png".to_string(),
    }
}

/// Eight placements a press apart, a step of `step` radians each.
fn series(id: &str, kind: &str, hypothesis: Hypothesis, step: f64, noise_degrees: f64) -> Series {
    Series {
        id: id.to_string(),
        save: "synthetic.gmp".to_string(),
        building_type: kind.to_string(),
        placements: (0..8)
            .map(|k| {
                let heading = (k as f64 * step).rem_euclid(2.0 * PI);
                // Alternate the sign so the errors are not all one way.
                let noise = noise_degrees.to_radians() * if k % 2 == 0 { 1.0 } else { -1.0 };
                placement(k, heading, k as i64, hypothesis, noise)
            })
            .collect(),
    }
}

fn manifest(station: Hypothesis, house: Hypothesis, step: f64) -> Manifest {
    Manifest {
        saves: vec![SavedFile {
            file: "synthetic.gmp".to_string(),
            sha256: "0".repeat(64),
        }],
        claim: Claim {
            sense: station.sense,
            step_radians: step,
            fronts: BTreeMap::from([
                ("station".to_string(), station.front),
                ("house".to_string(), house.front),
            ]),
        },
        series: vec![
            series("station", "VictorianStationSml", station, step, 0.0),
            series("house", "VictorianHouse02", house, step, 0.0),
        ],
    }
}

fn plus(front: Front) -> Hypothesis {
    Hypothesis {
        front,
        sense: Sense::Positive,
    }
}

#[test]
fn every_hypothesis_is_recovered_alone_from_a_camera_it_must_calibrate() {
    for hypothesis in Hypothesis::all() {
        let fit = fit_series(
            &series("s", "VictorianStationSml", hypothesis, FRAC_PI_4, 0.0),
            TOLERANCE_DEGREES,
        )
        .expect("a calibrated series");
        assert_eq!(fit.fitting, vec![hypothesis], "{}", hypothesis.label());
        assert!(fit.residual_px < 1e-6, "an exact affine camera: {fit:?}");
    }
}

#[test]
fn eye_reading_error_within_the_tolerance_still_recovers_it() {
    for hypothesis in Hypothesis::all() {
        let fit = fit_series(
            &series("s", "VictorianStationSml", hypothesis, FRAC_PI_4, 20.0),
            TOLERANCE_DEGREES,
        )
        .expect("a calibrated series");
        assert_eq!(fit.fitting, vec![hypothesis], "{}", hypothesis.label());
    }
}

#[test]
fn a_front_read_the_wrong_way_fits_nothing() {
    let mut wrong = series(
        "s",
        "VictorianStationSml",
        plus(Front::PlusZ),
        FRAC_PI_2,
        0.0,
    );
    // One capture read half a turn out: no reading predicts all eight.
    let p = &mut wrong.placements[3];
    p.front_px = [
        2.0 * p.base_px[0] - p.front_px[0],
        2.0 * p.base_px[1] - p.front_px[1],
    ];
    let fit = fit_series(&wrong, TOLERANCE_DEGREES).unwrap();
    assert!(fit.fitting.is_empty(), "{fit:?}");
}

/// Placements that never turn cannot tell the sense apart, and two
/// opposite headings cannot tell a front from its opposite: the series is
/// refused as ambiguous, not read as a result.
#[test]
fn headings_that_do_not_discriminate_leave_several_hypotheses() {
    let truth = plus(Front::PlusZ);
    let mut flat = series("s", "VictorianStationSml", truth, 0.0, 0.0);
    flat.placements.iter_mut().for_each(|p| p.presses = 0);
    let fit = fit_series(&flat, TOLERANCE_DEGREES).unwrap();
    assert!(
        fit.fitting.len() > 1 && fit.fitting.contains(&truth),
        "{:?}",
        fit.fitting
    );
    let mut m = manifest(truth, plus(Front::MinusX), 0.0);
    m.series[0] = flat;
    let verdict = check(&m);
    assert!(
        verdict.problems.iter().any(|p| p.contains("ambiguous")),
        "{:?}",
        verdict.problems
    );
}

#[test]
fn a_capture_that_cannot_calibrate_is_refused_by_name() {
    let truth = plus(Front::PlusZ);
    let base = series("s", "VictorianStationSml", truth, FRAC_PI_2, 0.0);

    let mut few = base.clone();
    few.placements.truncate(3);
    assert_eq!(
        fit_series(&few, TOLERANCE_DEGREES),
        Err(FitError::TooFewPlacements { found: 3 })
    );

    let mut line = base.clone();
    for (i, p) in line.placements.iter_mut().enumerate() {
        p.position = [1000.0 + i as f64 * 400.0, 12.0, 2000.0];
        p.base_px = camera([p.position[0], p.position[2]]);
    }
    assert_eq!(
        fit_series(&line, TOLERANCE_DEGREES),
        Err(FitError::CollinearPositions)
    );

    let mut moved = base.clone();
    moved.placements[4].base_px[0] += 400.0;
    assert!(matches!(
        fit_series(&moved, TOLERANCE_DEGREES),
        Err(FitError::PoorCalibration { .. })
    ));

    let mut broken = base;
    broken.placements[0].front_px[1] = f64::NAN;
    assert_eq!(
        fit_series(&broken, TOLERANCE_DEGREES),
        Err(FitError::DegenerateCalibration)
    );
}

#[test]
fn a_consistent_manifest_holds_and_each_wrong_claim_is_named() {
    let station = plus(Front::PlusZ);
    let house = plus(Front::MinusX);
    let step = FRAC_PI_4;
    let good = manifest(station, house, step);
    let verdict = check(&good);
    assert!(verdict.holds(), "{:?}", verdict.problems);

    // The claim names the wrong front for a series.
    let mut wrong_front = good.clone();
    wrong_front
        .claim
        .fronts
        .insert("house".to_string(), Front::PlusX);
    assert!(check(&wrong_front)
        .problems
        .iter()
        .any(|p| p.contains("series house") && p.contains("the claim says front +x")));

    // The claim leaves a series out.
    let mut missing = good.clone();
    missing.claim.fronts.remove("station");
    assert!(check(&missing)
        .problems
        .iter()
        .any(|p| p.contains("names no front")));

    // The rotate step the claim states does not follow the saved headings.
    let mut wrong_step = good.clone();
    wrong_step.claim.step_radians = FRAC_PI_2;
    assert!(check(&wrong_step)
        .problems
        .iter()
        .any(|p| p.contains("do not follow")));
    assert!(step_error(&good.series[0], step) < 1e-9);
    assert!(
        step_error(&good.series[0], -step) > 0.1,
        "the key's sign matters"
    );

    // Series that fit different senses.
    let mut mixed = good.clone();
    mixed.series[1] = series(
        "house",
        "VictorianHouse02",
        Hypothesis {
            front: Front::MinusX,
            sense: Sense::Negative,
        },
        step,
        0.0,
    );
    assert!(check(&mixed)
        .problems
        .iter()
        .any(|p| p.contains("different turning senses")));

    // The evidence says the sense is the other one: the claim follows it,
    // and the check still refuses, because the client draws the traced one.
    let negative = |front| Hypothesis {
        front,
        sense: Sense::Negative,
    };
    let opposite = manifest(negative(Front::PlusZ), negative(Front::MinusX), step);
    let problems = check(&opposite).problems;
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("not the one the client draws"));

    // A claim that disagrees with the observed sense.
    let mut lying = good.clone();
    lying.claim.sense = Sense::Negative;
    assert!(check(&lying)
        .problems
        .iter()
        .any(|p| p.contains("the claim says sense -")));

    // The series must cover a station and a non-station building.
    let mut only_houses = good.clone();
    only_houses.series[0].building_type = "VictorianHouse01".to_string();
    assert!(check(&only_houses)
        .problems
        .iter()
        .any(|p| p.contains("no series is a station")));
    let mut only_stations = good;
    only_stations.series[1].building_type = "VictorianStationMed".to_string();
    assert!(check(&only_stations)
        .problems
        .iter()
        .any(|p| p.contains("no series is a non-station")));
}

fn manifest_json(m: &Manifest) -> Value {
    json!({
        "version": 1,
        "saves": m.saves.iter().map(|s| json!({"file": s.file, "sha256": s.sha256})).collect::<Vec<_>>(),
        "claim": {
            "sense": m.claim.sense.name(),
            "step_radians": m.claim.step_radians,
            "fronts": m.claim.fronts.iter().map(|(id, f)| (id.clone(), json!(f.name()))).collect::<serde_json::Map<_, _>>(),
        },
        "series": m.series.iter().map(|s| json!({
            "id": s.id, "save": s.save, "type": s.building_type,
            "placements": s.placements.iter().map(|p| json!({
                "slot": p.slot, "presses": p.presses, "heading": p.heading,
                "position": p.position, "base_px": p.base_px, "front_px": p.front_px,
                "capture": p.capture,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

#[test]
fn a_manifest_round_trips_and_malformed_ones_are_refused() {
    let good = manifest(plus(Front::PlusZ), plus(Front::MinusX), FRAC_PI_4);
    let text = manifest_json(&good).to_string();
    let parsed = parse_manifest(&text).expect("parses");
    assert!(check(&parsed).holds());
    assert_eq!(parsed.series.len(), 2);

    let refuse = |edit: &dyn Fn(&mut Value), needle: &str| {
        let mut value = manifest_json(&good);
        edit(&mut value);
        let error = parse_manifest(&value.to_string()).expect_err(needle);
        assert!(error.contains(needle), "{error}");
    };
    refuse(&|v| v["version"] = json!(2), "version");
    refuse(&|v| v["saves"][0]["sha256"] = json!("abc"), "64 hex");
    refuse(&|v| v["claim"]["sense"] = json!("up"), "sense");
    refuse(
        &|v| v["claim"]["fronts"]["house"] = json!("north"),
        "not +x",
    );
    refuse(
        &|v| v["series"][0]["placements"][0]["base_px"] = Value::Null,
        "capture point",
    );
    refuse(&|v| v["series"][1]["id"] = json!("station"), "share an id");
    refuse(
        &|v| v["series"][0]["placements"][2]["slot"] = Value::Null,
        "slot",
    );
}

fn env_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    if path.is_absolute() {
        return Some(path);
    }
    Some(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
}

fn committed() -> Option<Manifest> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(MANIFEST);
    let text = std::fs::read_to_string(path).ok()?;
    Some(parse_manifest(&text).expect("the committed observations parse"))
}

/// **C1's claim test, public half.** Once the editor session's observations
/// are committed, they must fit exactly one reading of the heading per
/// series, as the operator's claim says, with the sense the client draws.
/// Without the file the test reports that C1 is not corroborated and passes:
/// it is not a claim until the file exists.
#[test]
fn the_committed_editor_observations_corroborate_the_heading() {
    let Some(manifest) = committed() else {
        eprintln!(
            "C1 NOT CORROBORATED: {MANIFEST} is absent (the editor session of \
             docs/evidence/c1-heading-protocol.md has not been committed)"
        );
        return;
    };
    let verdict = check(&manifest);
    assert!(verdict.holds(), "{:#?}", verdict.problems);
    for fit in verdict.fits.iter().flatten() {
        assert_eq!(fit.fitting.len(), 1, "{fit:?}");
    }
}

/// **C1's claim test, private half.** Every placement in the committed
/// observations is the marker the private saved file holds: same hash, type,
/// position and heading. Needs `RT3_C1_SAVES`, the directory with the saved
/// files the session made, and the committed manifest.
#[test]
fn the_committed_observations_are_the_private_saves_markers() {
    let (Some(dir), Some(manifest)) = (env_path("RT3_C1_SAVES"), committed()) else {
        eprintln!("RT3_C1_SAVES unset or no committed observations; skipping the save binding");
        return;
    };
    if !dir.is_dir() {
        eprintln!("RT3_C1_SAVES names no directory; skipping the save binding");
        return;
    }
    let mismatches = check_saves(&manifest, &dir);
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

/// The binding layer over real bytes, with no editor session: a draft made
/// from the fixture save names its markers, and `check_saves` accepts the
/// draft's numbers and refuses a changed hash, heading, position, type, slot
/// or an unlisted save.
#[test]
fn the_save_binding_accepts_a_drafted_series_and_refuses_each_change() {
    let Some(save) = env_path("RT3_TRACK_SAVE") else {
        eprintln!("RT3_TRACK_SAVE unset; skipping the save binding over real bytes");
        return;
    };
    let bytes = std::fs::read(&save).expect("the fixture save");
    let file = save.file_name().unwrap().to_string_lossy().into_owned();
    let dir = save.parent().unwrap().to_path_buf();
    let drafted = draft(&bytes, &file, "house", "VictorianHouse12", 0).expect("a draft");
    let placements = drafted["series"][0]["placements"].as_array().unwrap().len();
    assert!(
        placements > 5,
        "the fixture has many of the type: {placements}"
    );

    // Fill in capture points (any numbers: the binding does not read them).
    let mut filled = drafted.clone();
    for p in filled["series"][0]["placements"].as_array_mut().unwrap() {
        p["base_px"] = json!([0.0, 0.0]);
        p["front_px"] = json!([1.0, 1.0]);
    }
    filled["claim"] = json!({"sense": "+", "step_radians": 0.0, "fronts": {"house": "+z"}});
    assert!(
        parse_manifest(&drafted.to_string()).is_err(),
        "a draft is not yet a manifest"
    );
    let manifest = parse_manifest(&filled.to_string()).expect("filled in");
    assert_eq!(check_saves(&manifest, &dir), Vec::<String>::new());

    let changed = |edit: &dyn Fn(&mut Value)| {
        let mut value = filled.clone();
        edit(&mut value);
        check_saves(&parse_manifest(&value.to_string()).unwrap(), &dir)
    };
    assert!(changed(&|v| v["saves"][0]["sha256"] = json!("1".repeat(64)))[0].contains("SHA-256"));
    assert!(
        changed(&|v| v["series"][0]["placements"][1]["heading"] = json!(0.5))
            .iter()
            .any(|m| m.contains("heading"))
    );
    assert!(
        changed(&|v| v["series"][0]["placements"][1]["position"][0] = json!(1.0))
            .iter()
            .any(|m| m.contains("position"))
    );
    assert!(changed(&|v| v["series"][0]["type"] = json!("Church"))
        .iter()
        .any(|m| m.contains("the save has VictorianHouse12")));
    assert!(
        changed(&|v| v["series"][0]["placements"][1]["slot"] = json!(99999))
            .iter()
            .any(|m| m.contains("is not in"))
    );
    assert!(changed(&|v| v["series"][0]["save"] = json!("other.gms"))
        .iter()
        .any(|m| m.contains("is not listed")));
    assert!(changed(&|v| v["saves"][0]["file"] = json!("missing.gms"))
        .iter()
        .any(|m| m.contains("cannot read")));
}

/// The readings mean what the docs say, independently of the code that
/// generates and fits the synthetic series above: sense `+` is the city
/// trace's (a positive quarter turn takes local `+Z` to world `+X`), and
/// the axes are those `engine::site::rectangle` (and so the scene) draws.
#[test]
fn the_readings_have_the_traced_meaning_and_the_drawn_axes() {
    let close = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    let at = |front, sense, heading| Hypothesis { front, sense }.front_world(heading);
    // Heading 0: the local axes are the world's.
    assert!(close(at(Front::PlusX, Sense::Positive, 0.0), [1.0, 0.0]));
    assert!(close(at(Front::PlusZ, Sense::Positive, 0.0), [0.0, 1.0]));
    assert!(close(at(Front::MinusX, Sense::Negative, 0.0), [-1.0, 0.0]));
    // A positive quarter turn takes +Z to +X (gmp-cities-v1.md), and +X to -Z.
    assert!(close(
        at(Front::PlusZ, Sense::Positive, FRAC_PI_2),
        [1.0, 0.0]
    ));
    assert!(close(
        at(Front::PlusX, Sense::Positive, FRAC_PI_2),
        [0.0, -1.0]
    ));
    // The other sense turns the other way.
    assert!(close(
        at(Front::PlusZ, Sense::Negative, FRAC_PI_2),
        [-1.0, 0.0]
    ));
    assert!(close(
        at(Front::PlusX, Sense::Negative, FRAC_PI_2),
        [0.0, 1.0]
    ));
    // The rectangle the engine's site and the scene draw has these axes: its
    // first corner is the centre less two half extents along local X and one
    // along local Z.
    for heading in [0.0, 0.6, 2.0, 4.1] {
        let corner = engine::site::rectangle([10.0, 20.0], heading, [2.0, 1.0])[0];
        let x = at(Front::PlusX, Sense::Positive, heading);
        let z = at(Front::PlusZ, Sense::Positive, heading);
        let want = [10.0 - 2.0 * x[0] - z[0], 20.0 - 2.0 * x[1] - z[1]];
        assert!(close(corner, want), "{heading}: {corner:?} vs {want:?}");
    }
}
