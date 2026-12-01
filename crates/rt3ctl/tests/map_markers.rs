use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use rt3_kit::cities;
use serde_json::{json, Value};

fn inspect(path: &Path, flags: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["map", "markers"])
        .arg(path)
        .args(flags)
        .output()
        .expect("run map markers")
}

struct ScratchMap(PathBuf);

impl Drop for ScratchMap {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn map_markers_reports_the_city_trailer() {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping map markers CLI check");
        return;
    };
    let path = PathBuf::from(home).join("maps/British Isles.gmp");
    let mut bytes = std::fs::read(&path).expect("map");
    let cities = cities::read(&bytes).expect("cities");
    let markers = cities::read_markers(&bytes, &cities).expect("markers");
    let output = inspect(&path, &["--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON report");
    assert_eq!(report["version"], 9701);
    let groups = report["city_markers"].as_array().expect("groups");
    assert_eq!(groups.len(), 68);
    assert_eq!(groups.len(), markers.len());
    for (group, marker) in groups.iter().zip(&markers) {
        assert_eq!(group["city_slot"], marker.city_slot);
        for (field, expected) in [
            ("position", marker.position),
            ("secondary", marker.secondary),
        ] {
            let values = group[field].as_array().expect("marker coordinates");
            assert_eq!(values.len(), expected.len());
            for (value, expected) in values.iter().zip(expected) {
                assert_eq!(value.as_f64().unwrap() as f32, expected);
            }
        }
        let fields = marker.fields.map(String::from_utf8_lossy);
        assert_eq!(group["fields"], json!(fields));
        let behaviors = group["behaviors"].as_array().expect("behavior records");
        assert_eq!(behaviors.len(), marker.behaviors.len());
        for (row, behavior) in behaviors.iter().zip(&marker.behaviors) {
            assert_eq!(row["slot"], behavior.slot);
            assert_eq!(
                row["name"],
                String::from_utf8_lossy(behavior.name_bytes).as_ref()
            );
            assert_eq!(row["value"].as_f64().unwrap() as f32, behavior.value);
        }
    }

    let text = inspect(&path, &[]);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).expect("text report");
    assert!(text.starts_with("city markers 68\n"));
    assert!(text.contains(&format!("  city slot {} position ", markers[0].city_slot)));

    let mut tag = cities.end_offset + 8;
    for _ in 0..3 {
        tag += 1 + usize::from(bytes[tag]);
    }
    assert_eq!(&bytes[tag..tag + 4], &0x55f2u32.to_le_bytes());
    let tail = tag + 4 + 24;
    assert_eq!(&bytes[tail..tail + 2], &1u16.to_le_bytes());
    bytes[tail..tail + 2].copy_from_slice(&2u16.to_le_bytes());
    let copy = std::env::temp_dir().join(format!("rt3-bad-map-marker-{}.gmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&copy)
        .expect("create scratch map");
    let copy = ScratchMap(copy);
    file.write_all(&bytes).expect("write scratch map");
    drop(file);
    let refused = inspect(&copy.0, &["--json"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("invalid city marker trailer"));
}
