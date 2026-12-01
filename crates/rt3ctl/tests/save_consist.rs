use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{json, Value};

fn inspect(path: &Path, flags: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["save", "inspect", "--path"])
        .arg(path)
        .args(flags)
        .output()
        .expect("run save inspect")
}

struct ScratchSave(PathBuf);

impl Drop for ScratchSave {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn consist_inspection_is_opt_in() {
    let Some(path) = std::env::var_os("RT3_TRACK_SAVE") else {
        eprintln!("RT3_TRACK_SAVE unset; skipping CLI consist check");
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let ordinary = inspect(&path, &["--calendar", "--json"]);
    let extended = inspect(&path, &["--consist", "--calendar", "--json"]);
    assert!(ordinary.status.success());
    assert!(
        extended.status.success(),
        "{}",
        String::from_utf8_lossy(&extended.stderr)
    );
    let ordinary: Value = serde_json::from_slice(&ordinary.stdout).expect("ordinary inventory");
    let mut extended: Value = serde_json::from_slice(&extended.stdout).expect("consist inventory");
    assert_eq!(
        extended.as_object_mut().unwrap().remove("consists"),
        Some(json!([[
            {"car_slot": 1, "type_id": "PlanetL", "stored_type_slot": 107},
            {"car_slot": 2, "type_id": "PlanetT", "stored_type_slot": 108},
            {"car_slot": 3, "type_id": "FlatA", "stored_type_slot": 71},
            {"car_slot": 4, "type_id": "BoxA", "stored_type_slot": 20}
        ]]))
    );
    assert_eq!(extended, ordinary);

    let text = inspect(&path, &["--consist"]);
    assert!(text.status.success());
    assert!(String::from_utf8(text.stdout).unwrap().ends_with(concat!(
        "  consist 0\n",
        "    car slot 1 type \"PlanetL\" stored type slot 107\n",
        "    car slot 2 type \"PlanetT\" stored type slot 108\n",
        "    car slot 3 type \"FlatA\" stored type slot 71\n",
        "    car slot 4 type \"BoxA\" stored type slot 20\n",
    )));

    let mut bytes = std::fs::read(&path).expect("save fixture");
    let save = rt3_kit::save::from_bytes(&bytes).expect("parse fixture");
    assert_eq!(save.trains.records.len(), 1);
    let head = save.trains.end_offset - save.trains.records[0].data.len() + 0x41;
    assert_eq!(&bytes[head..head + 4], &1u32.to_le_bytes());
    bytes[head..head + 4].fill(0);
    let copy = std::env::temp_dir().join(format!("rt3-bad-consist-{}.gms", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&copy)
        .expect("create scratch save");
    let copy = ScratchSave(copy);
    file.write_all(&bytes).expect("write scratch save");
    drop(file);
    for flags in [&["--consist"][..], &["--consist", "--json"]] {
        let invalid = inspect(&copy.0, flags);
        assert_eq!(invalid.status.code(), Some(1));
        assert!(invalid.stdout.is_empty());
        assert!(String::from_utf8_lossy(&invalid.stderr)
            .contains("invalid train consist links or type key"));
    }
    assert!(inspect(&copy.0, &["--json"]).status.success());
}

#[test]
fn consist_inspection_handles_a_save_without_trains() {
    let Some(path) = std::env::var_os("RT3_CONTROL_SAVE") else {
        eprintln!("RT3_CONTROL_SAVE unset; skipping empty consist check");
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let output = inspect(
        &path,
        &["--consist", "--station-names", "--routes", "--json"],
    );
    assert!(output.status.success());
    let json: Value = serde_json::from_slice(&output.stdout).expect("empty consist inventory");
    assert_eq!(json.get("consists"), Some(&json!([])));
    assert_eq!(json.get("station_names"), Some(&json!([])));
    assert_eq!(json.get("routes"), Some(&json!([])));
}

#[test]
fn station_names_combine_with_consist_output() {
    let Some(path) = std::env::var_os("RT3_TRACK_SAVE") else {
        eprintln!("RT3_TRACK_SAVE unset; skipping station names check");
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let ordinary = inspect(&path, &["--consist", "--calendar", "--json"]);
    let extended = inspect(
        &path,
        &["--station-names", "--consist", "--calendar", "--json"],
    );
    assert!(ordinary.status.success());
    assert!(
        extended.status.success(),
        "{}",
        String::from_utf8_lossy(&extended.stderr)
    );
    let ordinary: Value = serde_json::from_slice(&ordinary.stdout).expect("consist inventory");
    let mut extended: Value =
        serde_json::from_slice(&extended.stdout).expect("station names inventory");
    assert_eq!(
        extended.as_object_mut().unwrap().remove("station_names"),
        Some(json!([
            {"station_slot": 1, "name": "Bath"},
            {"station_slot": 2, "name": "Gloucester"},
            {"station_slot": 3, "name": "Bath Service Tower"}
        ]))
    );
    assert_eq!(extended, ordinary);

    let text = inspect(&path, &["--station-names"]);
    assert!(text.status.success());
    assert!(String::from_utf8(text.stdout).unwrap().ends_with(concat!(
        "  station slot 1 name \"Bath\"\n",
        "  station slot 2 name \"Gloucester\"\n",
        "  station slot 3 name \"Bath Service Tower\"\n",
    )));

    let mut bytes = std::fs::read(&path).expect("save fixture");
    let save = rt3_kit::save::from_bytes(&bytes).expect("parse fixture");
    let first = save.stations.end_offset
        - save.stations.records.len() * rt3_kit::rail::STATION_RECORD_BYTES;
    assert_eq!(&bytes[first + 0x46b..first + 0x470], b"Bath\0");
    bytes[first + 0x46b..first + 0x4a8].fill(b'x');
    let copy =
        std::env::temp_dir().join(format!("rt3-bad-station-name-{}.gms", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&copy)
        .expect("create scratch save");
    let copy = ScratchSave(copy);
    file.write_all(&bytes).expect("write scratch save");
    drop(file);
    let invalid = inspect(&copy.0, &["--station-names", "--json"]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid station name or slot"));
    assert!(inspect(&copy.0, &["--json"]).status.success());
}

#[test]
fn route_inspection_resolves_saved_destinations() {
    let Some(path) = std::env::var_os("RT3_TRACK_SAVE") else {
        eprintln!("RT3_TRACK_SAVE unset; skipping route inspection check");
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let ordinary = inspect(&path, &["--station-names", "--json"]);
    let extended = inspect(&path, &["--routes", "--station-names", "--json"]);
    assert!(ordinary.status.success());
    assert!(
        extended.status.success(),
        "{}",
        String::from_utf8_lossy(&extended.stderr)
    );
    let ordinary: Value = serde_json::from_slice(&ordinary.stdout).expect("station names report");
    let mut extended: Value = serde_json::from_slice(&extended.stdout).expect("route report");
    assert_eq!(
        extended.as_object_mut().unwrap().remove("routes"),
        Some(json!([{
            "current_destination": 1,
            "destinations": [
                {"kind": "station", "station_slot": 1, "name": "Bath", "track_slot": 3},
                {"kind": "station", "station_slot": 2, "name": "Gloucester", "track_slot": 8}
            ]
        }]))
    );
    assert_eq!(extended, ordinary);

    let text = inspect(&path, &["--routes"]);
    assert!(text.status.success());
    assert!(String::from_utf8(text.stdout).unwrap().ends_with(concat!(
        "  route 0 current destination 1\n",
        "    station slot 1 name \"Bath\" track slot 3\n",
        "    station slot 2 name \"Gloucester\" track slot 8\n",
    )));

    let mut bytes = std::fs::read(&path).expect("save fixture");
    let save = rt3_kit::save::from_bytes(&bytes).expect("parse fixture");
    let first_station_slot = save.trains.end_offset + 8 + 0x29;
    assert_eq!(
        &bytes[first_station_slot..first_station_slot + 2],
        &1u16.to_le_bytes()
    );
    bytes[first_station_slot..first_station_slot + 2].fill(0xff);
    let copy = std::env::temp_dir().join(format!("rt3-bad-route-{}.gms", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&copy)
        .expect("create scratch save");
    let copy = ScratchSave(copy);
    file.write_all(&bytes).expect("write scratch save");
    drop(file);
    let invalid = inspect(&copy.0, &["--routes", "--json"]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid train route or destination"));
    assert!(inspect(&copy.0, &["--json"]).status.success());
}
