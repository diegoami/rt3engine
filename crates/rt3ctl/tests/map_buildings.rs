use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use rt3_kit::buildings;
use serde_json::Value;

fn run(path: &Path, flags: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["map", "buildings"])
        .arg(path)
        .args(flags)
        .output()
        .expect("run map buildings")
}

#[test]
fn map_buildings_reports_type_position_and_heading() {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping map buildings CLI check");
        return;
    };
    let path = PathBuf::from(home).join("maps/Dutchlantis.gmp");
    let bytes = std::fs::read(&path).expect("map");
    let collection = buildings::read(&bytes).expect("buildings");
    let markers = buildings::read_markers(&bytes, &collection).expect("markers");
    assert_eq!(markers.len(), 32);
    let output = run(&path, &["--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON report");
    assert_eq!(report["version"], 9701);
    let rows = report["building_markers"].as_array().expect("rows");
    assert_eq!(rows.len(), markers.len());
    for (row, marker) in rows.iter().zip(&markers) {
        assert_eq!(row["slot"], marker.slot);
        let name = String::from_utf8_lossy(marker.fields[0]);
        assert_eq!(row["type"], name.trim_end_matches('\0'));
        let position = row["position"].as_array().unwrap();
        for (value, expected) in position.iter().zip(marker.position) {
            assert_eq!(value.as_f64().unwrap() as f32, expected);
        }
        let heading = row["heading"].as_f64().unwrap();
        assert!((0.0..std::f64::consts::TAU).contains(&heading));
    }
    let text = run(&path, &[]);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.starts_with("building markers 32\n"));
}

#[test]
fn map_buildings_refuses_bad_input() {
    let missing = run(Path::new("no-such-map.gmp"), &[]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    let dir = std::env::temp_dir().join(format!("rt3-buildings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let junk = dir.join("junk.gmp");
    std::fs::write(&junk, b"not a map").unwrap();
    let output = run(&junk, &["--json"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported map version"));
}
