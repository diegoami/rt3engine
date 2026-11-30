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
    let output = inspect(&path, &["--consist", "--json"]);
    assert!(output.status.success());
    let json: Value = serde_json::from_slice(&output.stdout).expect("empty consist inventory");
    assert_eq!(json.get("consists"), Some(&json!([])));
}
