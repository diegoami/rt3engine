//! Fixture-backed check for opt-in calendar output through the CLI.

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
fn calendar_inspection_is_opt_in() {
    use std::io::Write;

    let Some(path) = std::env::var_os("RT3_TRACK_SAVE") else {
        eprintln!("RT3_TRACK_SAVE unset; skipping CLI calendar check");
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let ordinary = inspect(&path, &["--json"]);
    let extended = inspect(&path, &["--calendar", "--json"]);
    assert!(ordinary.status.success());
    assert!(extended.status.success());
    let ordinary: Value = serde_json::from_slice(&ordinary.stdout).expect("ordinary inventory");
    let mut extended: Value = serde_json::from_slice(&extended.stdout).expect("calendar inventory");
    let calendar = extended
        .as_object_mut()
        .unwrap()
        .remove("calendar")
        .expect("opt-in calendar field");
    let minutes = (1829 * 336 + 40) * 1440 + 180;
    assert_eq!(
        calendar,
        json!({
            "start": "1829-01-01 00:00",
            "current": "1829-02-13 03:00",
            "minutes": minutes,
        })
    );
    assert_eq!(extended, ordinary);

    let text = inspect(&path, &["--calendar"]);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains(&format!(
        "calendar: start 1829-01-01 00:00, current 1829-02-13 03:00, stored minutes {minutes}"
    )));

    let mut bytes = std::fs::read(&path).expect("save fixture");
    bytes[974 + 0x15] ^= 1;
    let copy = std::env::temp_dir().join(format!("rt3-bad-calendar-{}.gms", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&copy)
        .expect("create scratch save");
    let copy = ScratchSave(copy);
    file.write_all(&bytes).expect("write scratch save");
    drop(file);

    let invalid = inspect(&copy.0, &["--calendar", "--json"]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid scenario calendar"));
    assert!(inspect(&copy.0, &["--json"]).status.success());
}
