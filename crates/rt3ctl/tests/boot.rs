//! Install-backed CLI checks for `sim boot` (milestone 8, claims C1–C4):
//! the bounded run from an original save, its deterministic replay and the
//! named refusals.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use rt3_kit::save::sha256;
use serde_json::Value;

fn env_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_rt3ctl")
}

fn boot(args: &[&std::ffi::OsStr]) -> Output {
    let mut command = Command::new(exe());
    command.arg("sim").arg("boot");
    for arg in args {
        command.arg(arg);
    }
    command.output().expect("run rt3ctl sim boot")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Temp {
    path: PathBuf,
}

impl Temp {
    fn new(tag: &str) -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3-boot-{}-{}-{tag}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir");
        Temp { path }
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn copy_with(bytes: &[u8], temp: &Temp, name: &str) -> PathBuf {
    let path = temp.path.join(name);
    std::fs::write(&path, bytes).expect("write copy");
    path
}

const SOURCE_MAP_OFFSET: usize = 0x73d0;
const SOURCE_MAP_REGION_LEN: usize = 0x7403 - SOURCE_MAP_OFFSET;

fn with_source_map(mut bytes: Vec<u8>, name: &str) -> Vec<u8> {
    let field = &mut bytes[SOURCE_MAP_OFFSET..SOURCE_MAP_OFFSET + SOURCE_MAP_REGION_LEN];
    field.fill(0);
    field[..name.len()].copy_from_slice(name.as_bytes());
    bytes
}

fn fixture() -> Option<(PathBuf, PathBuf)> {
    let home = env_path("RT3_HOME")?;
    let save = env_path("RT3_TRACK_SAVE")?;
    Some((home, save))
}

#[test]
fn boot_runs_the_fixture_save_deterministically() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping save-entry run");
        return;
    };
    let bytes = std::fs::read(&save).expect("fixture save");
    let before = hex(&sha256(&bytes));
    let run = |seed: &str| {
        boot(&[
            "--save".as_ref(),
            save.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "24".as_ref(),
            "--seed".as_ref(),
            seed.as_ref(),
            "--station".as_ref(),
            "0:Bath".as_ref(),
            "--station".as_ref(),
            "1:Gloucester".as_ref(),
            "--json".as_ref(),
        ])
    };

    let first = run("0");
    assert!(
        first.status.success(),
        "sim boot failed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let second = run("0");
    assert_eq!(
        first.stdout, second.stdout,
        "the same save and seed must reproduce the report byte for byte"
    );

    let report: Value = serde_json::from_slice(&first.stdout).expect("report json");
    assert_eq!(report["command"], "sim boot");
    assert_eq!(report["save"]["source_map"], "British Isles.gmp");
    assert_eq!(report["save"]["sha256"], before);
    assert_eq!(report["used"]["terrain_rows"], 513);
    assert_eq!(report["used"]["terrain_cols"], 321);
    assert_eq!(report["used"]["cities"], 68);
    assert_eq!(report["used"]["buildings"], 515);
    assert_eq!(report["used"]["companies"], 3);
    assert_eq!(report["used"]["players"], 3);
    assert_eq!(report["used"]["stations"], 3);
    assert_eq!(report["used"]["cars"], 4);
    assert_eq!(report["used"]["trains"], 1);
    assert_eq!(report["used"]["track_pieces"], 61);
    assert_eq!(report["used"]["track_edges"], 60);
    assert_eq!(report["declared"]["seed"], 0);
    assert_eq!(report["declared"]["months"], 24);
    assert_eq!(report["declared"]["ticks_per_month"], 30);
    assert_eq!(report["declared"]["initial_cash"], 0.0);
    assert_eq!(
        report["declared"]["station_slots"],
        serde_json::json!([0, 1])
    );
    assert_eq!(
        report["declared"]["station_labels"],
        serde_json::json!(["Bath", "Gloucester"])
    );
    assert_eq!(report["declared"]["locomotive"], "PlanetL");
    assert_eq!(
        report["declared"]["cars"],
        serde_json::json!(["242 A1", "242 A1", "2-D-2", "E-88"])
    );
    assert_eq!(report["declared"]["competitor"]["start_tick"], 300);
    assert_eq!(report["declared"]["competitor"]["interval_ticks"], 300);
    assert_eq!(report["start"]["tick"], 0);
    assert_eq!(report["start"]["month"], 0);
    assert_eq!(report["end"]["tick"], 720);
    assert_eq!(report["end"]["month"], 24);
    assert_eq!(report["end"]["finished"], true);
    assert_eq!(
        report["end"]["state_sha256"],
        "a7d7dbbc4c9284954f11ff63a4dd276bec743e56c7b09fccb08cfd2f9269ab99"
    );
    let monthly = report["monthly"].as_array().expect("monthly array");
    assert_eq!(monthly.len(), 24);
    assert_eq!(monthly[0]["month"], 1);
    assert_eq!(monthly[0]["tick"], 30);
    assert_eq!(monthly[23]["tick"], 720);
    assert_eq!(monthly[23]["state_sha256"], report["end"]["state_sha256"]);

    let missing = report["missing"].as_array().expect("missing array");
    let mut fields: Vec<&str> = missing
        .iter()
        .map(|entry| entry["field"].as_str().expect("field"))
        .collect();
    fields.sort_unstable();
    let promised = [
        "ai_state",
        "calendar_date",
        "campaign_state",
        "cargo_state",
        "company_binding",
        "company_finance",
        "consist_types",
        "player_state",
        "rail_fields",
        "station_identity",
    ];
    assert_eq!(
        fields, promised,
        "the report must name exactly the ten promised gaps"
    );
    for entry in missing {
        let field = entry["field"].as_str().expect("field");
        let cause = entry["cause"].as_str().unwrap_or_default();
        assert!(
            !cause.trim().is_empty(),
            "gap {field} needs a nonblank cause"
        );
        if matches!(field, "consist_types" | "station_identity" | "rail_fields") {
            assert_eq!(
                entry.get("issue"),
                Some(&serde_json::json!(62)),
                "gap {field} must point at issue 62"
            );
        } else {
            assert!(
                matches!(entry.get("issue"), Some(Value::Null)),
                "gap {field} must carry an explicit null issue, got {:?}",
                entry.get("issue")
            );
        }
    }

    let after = std::fs::read(&save).expect("fixture save again");
    assert_eq!(
        hex(&sha256(&after)),
        before,
        "the run must not touch the save"
    );

    let seeded = run("1");
    assert!(seeded.status.success(), "seeded run failed");
    let other: Value = serde_json::from_slice(&seeded.stdout).expect("seeded json");
    assert_ne!(
        other["end"]["state_sha256"], report["end"]["state_sha256"],
        "a changed seed must change the economy"
    );
}

#[test]
fn boot_reports_the_saved_calendar_on_request() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping save-entry calendar");
        return;
    };
    let run = |file: &Path, options: &[&str], months: &str| {
        let mut args = vec![
            "--save".as_ref(),
            file.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            months.as_ref(),
            "--station".as_ref(),
            "0:Bath".as_ref(),
            "--station".as_ref(),
            "1:Gloucester".as_ref(),
        ];
        args.extend(options.iter().map(std::ffi::OsStr::new));
        boot(&args)
    };

    let output = run(&save, &["--calendar", "--json"], "12");
    assert!(
        output.status.success(),
        "calendar boot failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut report: Value = serde_json::from_slice(&output.stdout).expect("report JSON");
    assert_eq!(
        report.as_object_mut().unwrap().remove("calendar").unwrap(),
        serde_json::json!({
            "scenario_start": "1829-01-01 00:00",
            "saved_current": "1829-02-13 03:00",
            "stored_minutes": 885_001_140,
        })
    );
    let start = report["start"].as_object_mut().unwrap();
    assert_eq!(start.remove("date").unwrap(), "1829-02-13 03:00");
    let months = report["monthly"].as_array_mut().unwrap();
    for (month, date) in months.iter_mut().zip([
        "1829-03-13 03:00",
        "1829-04-13 03:00",
        "1829-05-13 03:00",
        "1829-06-13 03:00",
        "1829-07-13 03:00",
        "1829-08-13 03:00",
        "1829-09-13 03:00",
        "1829-10-13 03:00",
        "1829-11-13 03:00",
        "1829-12-13 03:00",
        "1830-01-13 03:00",
        "1830-02-13 03:00",
    ]) {
        assert_eq!(month.as_object_mut().unwrap().remove("date").unwrap(), date);
    }
    let end = report["end"].as_object_mut().unwrap();
    assert_eq!(end.remove("date").unwrap(), "1830-02-13 03:00");

    let default = run(&save, &["--json"], "12");
    assert!(default.status.success());
    let default: Value = serde_json::from_slice(&default.stdout).expect("default JSON");
    let gap = report["missing"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|gap| gap["field"] == "calendar_date")
        .expect("calendar simulation gap");
    assert_eq!(
        gap["cause"],
        "the saved date anchors the report; the simulation still starts at elapsed month 0"
    );
    let default_gap = default["missing"]
        .as_array()
        .unwrap()
        .iter()
        .find(|gap| gap["field"] == "calendar_date")
        .unwrap();
    gap["cause"] = default_gap["cause"].clone();
    assert_eq!(report, default, "calendar only changes report metadata");

    let text = run(&save, &["--calendar"], "12");
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).expect("calendar text");
    assert!(text.contains("start tick 0 date 1829-02-13 03:00 state_sha256 "));
    assert!(text.contains("month 11 tick 330 date 1830-01-13 03:00 state_sha256 "));

    let temp = Temp::new("calendar");
    let mut bytes = std::fs::read(&save).expect("fixture save");
    // Flip a byte of the scenario's stored current minute counter.
    bytes[978 + 17] ^= 1;
    let damaged = copy_with(&bytes, &temp, "bad-calendar.gms");
    let refused = run(&damaged, &["--calendar", "--json"], "1");
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("invalid scenario calendar"));
    assert!(run(&damaged, &["--json"], "1").status.success());

    let refused = run(&save, &["--calendar", "--json"], "1000000");
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("calendar horizon exceeds year 65535")
    );
}

#[test]
fn boot_uses_the_saved_consist_on_request() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping saved consist boot");
        return;
    };
    let run = |path: &Path, flags: &[&str]| {
        let mut args = vec![
            "--save".as_ref(),
            path.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "24".as_ref(),
            "--station".as_ref(),
            "0:Bath".as_ref(),
            "--station".as_ref(),
            "1:Gloucester".as_ref(),
        ];
        args.extend(flags.iter().map(std::ffi::OsStr::new));
        boot(&args)
    };
    let opts = ["--saved-consist", "--calendar", "--json"];
    let result = run(&save, &opts);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout, run(&save, &opts).stdout);
    let report: Value = serde_json::from_slice(&result.stdout).expect("saved consist report");
    assert_eq!(
        report["consist"],
        serde_json::json!({
            "source": "save",
            "locomotive": "PlanetL",
            "cars": ["Flatbed", "Boxcar"],
            "tender_type_id": "PlanetT",
            "vehicle_type_ids": ["PlanetL", "PlanetT", "FlatA", "BoxA"],
        })
    );
    assert!(report["declared"].get("locomotive").is_none());
    assert!(report["declared"].get("cars").is_none());
    assert_eq!(report["calendar"]["saved_current"], "1829-02-13 03:00");

    let declared = run(&save, &["--calendar", "--json"]);
    assert!(declared.status.success());
    let declared: Value = serde_json::from_slice(&declared.stdout).expect("declared report");
    let mut gaps = declared["missing"].as_array().unwrap().clone();
    gaps.retain(|gap| gap["field"] != "consist_types");
    assert_eq!(report["missing"], Value::Array(gaps));
    assert_eq!(report["used"], declared["used"]);
    assert_eq!(report["end"]["finished"], true);
    assert_eq!(
        report["end"]["state_sha256"],
        "3c3a160542bc5cb00a18d4d2fdbd3d8f0d8b9970238740b5eacdbec6dc63a2c4"
    );
    assert_ne!(
        report["end"]["state_sha256"],
        declared["end"]["state_sha256"]
    );

    let result = run(&save, &["--saved-consist"]);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).expect("saved consist text");
    assert!(text.contains(
        "saved consist PlanetL [Flatbed, Boxcar] vehicles [PlanetL, PlanetT, FlatA, BoxA]"
    ));

    let temp = Temp::new("saved-consist");
    let mut bytes = std::fs::read(&save).expect("fixture save");
    let parsed = rt3_kit::save::from_bytes(&bytes).expect("parsed fixture");
    assert_eq!(parsed.trains.records.len(), 1);
    let head = parsed.trains.end_offset - parsed.trains.records[0].data.len() + 0x41;
    assert_eq!(&bytes[head..head + 4], &1u32.to_le_bytes());
    bytes[head..head + 4].fill(0);
    let copy = copy_with(&bytes, &temp, "bad-consist.gms");
    let invalid = run(&copy, &["--saved-consist", "--json"]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid saved train consist"));
    assert!(run(&copy, &["--json"]).status.success());

    // Restore the link so the type-key refusal is reached.
    bytes[head..head + 4].copy_from_slice(&1u32.to_le_bytes());
    let car_bytes: usize = parsed
        .cars
        .records
        .iter()
        .map(|record| 8 + record.data.len())
        .sum();
    let first_car_key = parsed.cars.end_offset - car_bytes + 8 + 0x36a;
    assert_eq!(&bytes[first_car_key..first_car_key + 8], b"PlanetL\0");
    bytes[first_car_key..first_car_key + 8].copy_from_slice(b"Unknown\0");
    let copy = copy_with(&bytes, &temp, "bad-consist-key.gms");
    let invalid = run(&copy, &["--saved-consist", "--json"]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr)
        .contains("unknown or ambiguous saved vehicle type"));
}

/// A save whose car count differs from the declared consist (the owner's
/// five-car `1.gms`, #225) runs its own consist without `--saved-consist`.
#[test]
fn boot_runs_the_saved_consist_when_the_declared_one_does_not_match() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_MISMATCH_SAVE")) else {
        eprintln!("RT3_HOME or RT3_MISMATCH_SAVE unset; skipping saved consist default");
        return;
    };
    let run = |extra: &[&str]| {
        let mut args = vec![
            "--save".as_ref(),
            save.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "1".as_ref(),
            "--json".as_ref(),
        ];
        args.extend(extra.iter().map(std::ffi::OsStr::new));
        boot(&args)
    };
    let plain = run(&[]);
    assert!(
        plain.status.success(),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
    let flagged = run(&["--saved-consist"]);
    assert_eq!(plain.stdout, flagged.stdout);
    let report: Value = serde_json::from_slice(&plain.stdout).expect("boot report");
    assert_eq!(report["consist"]["source"], "save");
}

/// `--saved-position` starts the boot trip where the save's train stands
/// (#140): on a track piece, part-way along the declared path, and the run
/// differs from the default one that starts at the path's first station.
#[test]
fn boot_starts_at_the_saved_train_position_on_request() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping saved position boot");
        return;
    };
    let run = |save: &Path, extra: &[&str]| {
        let mut args = vec![
            "--save".as_ref(),
            save.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "2".as_ref(),
            "--json".as_ref(),
        ];
        args.extend(extra.iter().map(std::ffi::OsStr::new));
        boot(&args)
    };
    let default = run(&save, &[]);
    assert!(default.status.success());
    let default: Value = serde_json::from_slice(&default.stdout).expect("default report");
    assert!(default.get("start_position").is_none());

    let placed = run(&save, &["--saved-position"]);
    assert!(
        placed.status.success(),
        "{}",
        String::from_utf8_lossy(&placed.stderr)
    );
    assert_eq!(placed.stdout, run(&save, &["--saved-position"]).stdout);
    let placed: Value = serde_json::from_slice(&placed.stdout).expect("placed report");
    let position = &placed["start_position"];
    assert_eq!(position["source"], "save");
    assert_eq!(position["basis"], "lead_car");
    assert!(position["gap_cells"].as_f64().unwrap() < 0.01, "{position}");
    assert!(position["distance"].as_f64().unwrap() > 0.0, "{position}");
    assert_ne!(
        placed["start"]["state_sha256"], default["start"]["state_sha256"],
        "the placed run starts elsewhere"
    );
    assert_ne!(
        placed["end"]["state_sha256"],
        default["end"]["state_sha256"]
    );

    // A train that stands off the path is refused, naming the distance.
    let temp = Temp::new("saved-position");
    let mut bytes = std::fs::read(&save).expect("fixture save");
    let parsed = rt3_kit::save::from_bytes(&bytes).expect("parsed fixture");
    let [train] = parsed.trains.records.as_slice() else {
        panic!("one train");
    };
    let slot = u32::from_le_bytes(train.data[0x41..0x45].try_into().unwrap()) as usize;
    let lead = parsed
        .cars
        .records
        .iter()
        .find(|car| car.slot == slot)
        .unwrap();
    let lead_start = parsed.cars.section_offset
        + bytes[parsed.cars.section_offset..parsed.cars.end_offset]
            .windows(lead.data.len())
            .position(|record| record == lead.data)
            .expect("lead car bytes");
    let x_range = lead_start + 0x362..lead_start + 0x366;
    let saved_x = f32::from_le_bytes(lead.data[0x362..0x366].try_into().unwrap());
    let saved_z = f32::from_le_bytes(lead.data[0x366..0x36a].try_into().unwrap());
    assert!((position["x"].as_f64().unwrap() - f64::from(saved_x)).abs() < 0.0001);
    assert!((position["z"].as_f64().unwrap() - f64::from(saved_z)).abs() < 0.0001);
    bytes[x_range.clone()].copy_from_slice(&f32::NAN.to_le_bytes());
    let missing = copy_with(&bytes, &temp, "missing-position.gms");
    let fallback = run(&missing, &["--saved-position"]);
    assert!(
        fallback.status.success(),
        "{}",
        String::from_utf8_lossy(&fallback.stderr)
    );
    let fallback: Value = serde_json::from_slice(&fallback.stdout).unwrap();
    assert_eq!(fallback["start_position"]["basis"], "train_anchor");
    assert!(
        position["distance"].as_f64().unwrap()
            > fallback["start_position"]["distance"].as_f64().unwrap()
    );
    bytes[x_range].copy_from_slice(&5.0f32.to_le_bytes());
    let copy = copy_with(&bytes, &temp, "off-path.gms");
    let refused = run(&copy, &["--saved-position"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(
        message.contains("cells from the nearest piece of the run's path"),
        "{message}"
    );
    assert!(
        run(&copy, &[]).status.success(),
        "without the flag it boots"
    );
}

#[test]
fn boot_runs_between_saved_route_attachments() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping saved route boot");
        return;
    };
    let run = |path: &Path, flags: &[&str]| {
        let mut args = vec![
            "--save".as_ref(),
            path.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "24".as_ref(),
        ];
        args.extend(flags.iter().map(std::ffi::OsStr::new));
        boot(&args)
    };
    let flags = ["--saved-route", "--saved-consist", "--calendar", "--json"];
    let result = run(&save, &flags);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: Value = serde_json::from_slice(&result.stdout).expect("route report");
    assert_eq!(report["route"]["station_slots"], serde_json::json!([1, 2]));
    assert_eq!(
        report["route"]["station_labels"],
        serde_json::json!(["Bath", "Gloucester"])
    );
    assert_eq!(report["route"]["track_slots"], serde_json::json!([3, 8]));
    assert_eq!(report["route"]["saved_current_destination"], 1);
    assert_eq!(report["route"]["path_pieces"], 57);
    assert!(report["route"]["path_length"].as_f64().unwrap() > 0.0);
    assert!(report["declared"].get("station_slots").is_none());
    assert!(report["declared"].get("station_labels").is_none());
    assert_eq!(report["consist"]["source"], "save");
    assert_eq!(report["calendar"]["saved_current"], "1829-02-13 03:00");
    assert_eq!(report["end"]["finished"], true);
    assert_eq!(
        report["start"]["state_sha256"],
        "1ac87cd91a211e82dfd21eb9cfb5bb12ad7cad5433ce340439d381fa260a135b"
    );
    assert_eq!(
        report["end"]["state_sha256"],
        "c078f0fcc690874e79f23e6cea8dfa924c80587116fbf325e1f6680d785ba489"
    );
    assert!(report["missing"].as_array().unwrap().iter().any(|gap| {
        gap["field"] == "station_identity"
            && gap["cause"] == "saved names and track attachments place stops at declared piece origins. Native station positions remain open"
    }));

    let result = run(&save, &["--saved-route"]);
    assert!(result.status.success());
    assert!(String::from_utf8(result.stdout).unwrap().contains(
        "saved route station 1:\"Bath\" track 3 station 2:\"Gloucester\" track 8 path_pieces 57"
    ));
    let conflict = run(&save, &["--saved-route", "--station", "0:Bath", "--json"]);
    assert_eq!(conflict.status.code(), Some(2));
    assert!(conflict.stdout.is_empty());

    let temp = Temp::new("saved-route");
    let mut bytes = std::fs::read(&save).expect("fixture save");
    let parsed = rt3_kit::save::from_bytes(&bytes).expect("parse fixture");
    let first_station_slot = parsed.trains.end_offset + 8 + 0x29;
    assert_eq!(
        &bytes[first_station_slot..first_station_slot + 2],
        &1u16.to_le_bytes()
    );
    bytes[first_station_slot..first_station_slot + 2].fill(0xff);
    let broken = copy_with(&bytes, &temp, "bad-route.gms");
    let refused = run(&broken, &["--saved-route", "--json"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("cannot start session from saved route")
    );
    assert!(run(&broken, &["--json"]).status.success());
}

fn insert_saved_intermediate(bytes: &mut Vec<u8>, edit: impl FnOnce(&mut [u8])) -> usize {
    let parsed = rt3_kit::save::from_bytes(bytes).expect("parse fixture");
    assert_eq!(parsed.trains.records.len(), 1);
    let count = parsed.trains.end_offset - parsed.trains.records[0].data.len() + 4;
    assert_eq!(&bytes[count..count + 4], &2u32.to_le_bytes());
    bytes[count..count + 4].copy_from_slice(&3u32.to_le_bytes());
    let first = parsed.trains.end_offset + 8;
    let second = first + 51;
    let mut waypoint = bytes[first..second].to_vec();
    edit(&mut waypoint);
    bytes.splice(second..second, waypoint);
    second
}

#[test]
fn boot_runs_and_dwells_at_an_intermediate_saved_station() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping intermediate stop check");
        return;
    };
    let temp = Temp::new("intermediate-stop");
    let mut bytes = std::fs::read(&save).expect("fixture save");
    let second = insert_saved_intermediate(&mut bytes, |entry| {
        entry[0x29..0x2b].copy_from_slice(&3u16.to_le_bytes());
    });
    let first = second - 51;

    let run = |path: &Path| {
        boot(&[
            "--save".as_ref(),
            path.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "24".as_ref(),
            "--saved-route".as_ref(),
            "--saved-consist".as_ref(),
            "--json".as_ref(),
        ])
    };
    let copy = copy_with(&bytes, &temp, "intermediate.gms");
    let output = run(&copy);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("route report");
    assert_eq!(
        report["route"]["station_slots"],
        serde_json::json!([1, 3, 2])
    );
    assert_eq!(
        report["route"]["station_labels"],
        serde_json::json!(["Bath", "Bath Service Tower", "Gloucester"])
    );
    assert_eq!(
        report["route"]["track_slots"],
        serde_json::json!([3, 23, 8])
    );
    assert_eq!(report["route"]["path_pieces"], 57);
    assert_eq!(report["end"]["finished"], true);

    use engine::schedule::{Consist, DEFAULT_DWELL_TICKS};
    use engine::session::{SaveConsistMode, Session, SessionRules};
    let parsed = rt3_kit::save::from_bytes(&bytes).expect("parse three-stop save");
    let cargo = engine::world::load_cargo(&home).expect("cargo");
    let (session, _) = Session::from_save_with_saved_route(
        &parsed,
        cargo,
        Consist {
            locomotive: "PlanetL".to_string(),
            cars: vec!["Flatbed".to_string(), "Boxcar".to_string()],
        },
        SaveConsistMode::Resolved { has_tender: true },
        SessionRules {
            ticks_per_month: 30,
            months: 24,
            seed: 0,
            company: engine::company::CompanyRules::default(),
            policy: engine::company::CompetitorPolicy::default(),
        },
    )
    .expect("three-stop session");
    let site = engine::site::site_from_save(&bytes, &engine::site::Extents::load(&home)).unwrap();
    let mut session = session.with_track_site(site).unwrap();
    let middle = loop {
        session.step();
        assert!(
            !session.finished(),
            "the train must leave the middle stop before the horizon"
        );
        if let Some(record) = session
            .player_train()
            .as_ref()
            .and_then(|train| train.stops.get(1))
        {
            if record.departure.is_some() {
                break record.clone();
            }
        }
    };
    assert_eq!(middle.slot, 3);
    assert_eq!(
        middle.departure.unwrap() - middle.arrival,
        DEFAULT_DWELL_TICKS
    );
    assert!(middle.distance > 0.0 && middle.distance < session.path().unwrap().length());
    session.step_ticks(session.horizon_ticks().unwrap() - session.tick());
    assert_eq!(report["end"]["state_sha256"], hex(&session.state_digest()));

    let last = second + 51;
    let mut reversed = bytes.clone();
    reversed[first + 0x29..first + 0x2b].copy_from_slice(&2u16.to_le_bytes());
    reversed[last + 0x29..last + 0x2b].copy_from_slice(&1u16.to_le_bytes());
    let reverse = copy_with(&reversed, &temp, "reverse-route.gms");
    let output = run(&reverse);
    assert!(output.status.success());
    let reverse: Value = serde_json::from_slice(&output.stdout).expect("reverse route report");
    assert_eq!(
        reverse["route"]["track_slots"],
        serde_json::json!([8, 23, 3])
    );
    assert_eq!(reverse["route"]["path_pieces"], 57);

    assert_eq!(
        reverse["route"]["station_slots"],
        serde_json::json!([2, 3, 1])
    );
}

#[test]
fn boot_runs_a_saved_return_leg() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping return leg check");
        return;
    };
    let temp = Temp::new("return-leg");
    let mut bytes = std::fs::read(&save).expect("fixture save");
    let middle = insert_saved_intermediate(&mut bytes, |entry| {
        entry[0x29..0x2b].copy_from_slice(&2u16.to_le_bytes());
    });
    let parsed = rt3_kit::save::from_bytes(&bytes).expect("parse three-target route");
    let count = parsed.trains.end_offset - parsed.trains.records[0].data.len() + 4;
    assert_eq!(&bytes[count..count + 4], &3u32.to_le_bytes());
    bytes[count..count + 4].copy_from_slice(&4u32.to_le_bytes());
    let waypoint = middle + 51;
    let last = waypoint + 51;
    let mut entry = bytes[middle..waypoint].to_vec();
    entry[0x28] |= 0x80;
    entry[0x2b..0x2f].copy_from_slice(&23u32.to_le_bytes());
    bytes.splice(waypoint..waypoint, entry);
    bytes[last + 0x29..last + 0x2b].copy_from_slice(&1u16.to_le_bytes());
    let copy = copy_with(&bytes, &temp, "return-leg.gms");
    let run = |path: &Path| {
        boot(&[
            "--save".as_ref(),
            path.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "24".as_ref(),
            "--saved-route".as_ref(),
            "--saved-consist".as_ref(),
            "--json".as_ref(),
        ])
    };

    let output = run(&copy);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("return report");
    assert_eq!(
        report["route"]["station_slots"],
        serde_json::json!([1, 2, 1])
    );
    assert_eq!(report["route"]["track_slots"], serde_json::json!([3, 8, 3]));
    assert_eq!(report["route"]["path_pieces"], 113);
    assert_eq!(
        report["route"]["track_waypoints"],
        serde_json::json!([
            {"destination_index": 2, "track_slot": 23}
        ])
    );
    assert_eq!(report["end"]["finished"], true);

    use engine::schedule::{Consist, DEFAULT_DWELL_TICKS};
    use engine::session::{SaveConsistMode, Session, SessionRules};
    let parsed = rt3_kit::save::from_bytes(&bytes).expect("parse return route");
    let cargo = engine::world::load_cargo(&home).expect("cargo");
    let (session, _) = Session::from_save_with_saved_route(
        &parsed,
        cargo,
        Consist {
            locomotive: "PlanetL".to_string(),
            cars: vec!["Flatbed".to_string(), "Boxcar".to_string()],
        },
        SaveConsistMode::Resolved { has_tender: true },
        SessionRules {
            ticks_per_month: 30,
            months: 24,
            seed: 0,
            company: engine::company::CompanyRules::default(),
            policy: engine::company::CompetitorPolicy::default(),
        },
    )
    .expect("return session");
    let site = engine::site::site_from_save(&bytes, &engine::site::Extents::load(&home)).unwrap();
    let mut session = session.with_track_site(site).unwrap();
    assert_eq!(
        session.path().unwrap().points.first(),
        session.path().unwrap().points.last()
    );
    let outbound = session.schedule().unwrap().stops[1].distance;
    assert!((session.path().unwrap().length() - 2.0 * outbound).abs() < 1e-8);
    assert_eq!(
        report["route"]["path_length"],
        session.path().unwrap().length()
    );
    let mut saw_turn = false;
    while session.player().trips == 0 && !session.finished() {
        session.step();
        if let Some(record) = session
            .player_train()
            .as_ref()
            .and_then(|train| train.stops.get(1))
        {
            if let Some(departure) = record.departure {
                assert_eq!(record.slot, 2);
                assert_eq!(departure - record.arrival, DEFAULT_DWELL_TICKS);
                saw_turn = true;
            }
        }
    }
    assert!(saw_turn);
    assert_eq!(session.player().trips, 1, "the return trip must finish");
    session.step_ticks(session.horizon_ticks().unwrap() - session.tick());
    assert_eq!(report["end"]["state_sha256"], hex(&session.state_digest()));

    // Two consecutive station destinations on the same piece have no leg.
    bytes[last + 0x29..last + 0x2b].copy_from_slice(&2u16.to_le_bytes());
    let broken = copy_with(&bytes, &temp, "zero-leg.gms");
    let refused = run(&broken);
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());
}

#[test]
fn boot_runs_through_saved_track_waypoints_without_dwelling() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping track waypoint check");
        return;
    };
    let temp = Temp::new("track-waypoint");
    let mut bytes = std::fs::read(&save).expect("fixture save");
    let waypoint = insert_saved_intermediate(&mut bytes, |entry| {
        entry[0x28] |= 0x80;
        entry[0x2b..0x2f].copy_from_slice(&23u32.to_le_bytes());
    });
    let run = |path: &Path, flags: &[&str]| {
        let mut args = vec![
            "--save".as_ref(),
            path.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "24".as_ref(),
            "--saved-route".as_ref(),
            "--saved-consist".as_ref(),
        ];
        args.extend(flags.iter().map(std::ffi::OsStr::new));
        boot(&args)
    };
    let copy = copy_with(&bytes, &temp, "waypoint.gms");
    let output = run(&copy, &["--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("route report");
    assert_eq!(report["route"]["station_slots"], serde_json::json!([1, 2]));
    assert_eq!(report["route"]["track_slots"], serde_json::json!([3, 8]));
    assert_eq!(report["route"]["path_pieces"], 57);
    assert_eq!(report["route"]["saved_current_destination"], 1);
    assert_eq!(
        report["route"]["track_waypoints"],
        serde_json::json!([{"destination_index": 1, "track_slot": 23}])
    );
    let station_only = run(&save, &["--json"]);
    assert!(station_only.status.success());
    let station_only: Value =
        serde_json::from_slice(&station_only.stdout).expect("station-only report");
    assert_eq!(report["start"], station_only["start"]);
    assert_eq!(report["monthly"], station_only["monthly"]);
    assert_eq!(report["end"], station_only["end"]);
    assert!(station_only["route"].get("track_waypoints").is_none());

    let text = run(&copy, &[]);
    assert!(text.status.success());
    assert!(String::from_utf8(text.stdout).unwrap().contains(
        "saved route station 1:\"Bath\" track 3 station 2:\"Gloucester\" track 8 path_pieces 57 track_waypoints [1:23]"
    ));

    // The slot exists, but using it after Bath would require backtracking.
    let mut invalid = bytes.clone();
    invalid[waypoint + 0x2b..waypoint + 0x2f].copy_from_slice(&1u32.to_le_bytes());
    let invalid = copy_with(&invalid, &temp, "backtracking-waypoint.gms");
    let refused = run(&invalid, &["--json"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());

    // A track target cannot stand in for the origin station.
    let first = waypoint - 51;
    bytes[first + 0x28] |= 0x80;
    bytes[first + 0x2b..first + 0x2f].copy_from_slice(&3u32.to_le_bytes());
    let invalid = copy_with(&bytes, &temp, "waypoint-origin.gms");
    let refused = run(&invalid, &["--json"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());
}

#[test]
fn boot_refuses_a_zero_month_horizon() {
    let run = boot(&[
        "--save".as_ref(),
        "unused.gms".as_ref(),
        "--months".as_ref(),
        "0".as_ref(),
    ]);
    assert_eq!(run.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&run.stderr).contains("--months must be at least 1"),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn boot_refuses_a_wrong_version_save() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping refusal check");
        return;
    };
    let temp = Temp::new("version");
    let mut bytes = std::fs::read(&save).expect("fixture save");
    bytes[..4].copy_from_slice(&9609u32.to_le_bytes());
    let copy = copy_with(&bytes, &temp, "wrong-version.gms");
    let run = boot(&[
        "--save".as_ref(),
        copy.as_os_str(),
        "--path".as_ref(),
        home.as_os_str(),
        "--months".as_ref(),
        "1".as_ref(),
    ]);
    assert_eq!(run.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&run.stderr)
            .contains("not a supported version-9701 save with all proven sections"),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn boot_refuses_a_truncated_save() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping refusal check");
        return;
    };
    let temp = Temp::new("truncated");
    let bytes = std::fs::read(&save).expect("fixture save");
    let copy = copy_with(&bytes[..4096], &temp, "truncated.gms");
    let run = boot(&[
        "--save".as_ref(),
        copy.as_os_str(),
        "--path".as_ref(),
        home.as_os_str(),
        "--months".as_ref(),
        "1".as_ref(),
    ]);
    assert_eq!(run.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&run.stderr)
            .contains("not a supported version-9701 save with all proven sections"),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn boot_refuses_a_missing_source_map() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping refusal check");
        return;
    };
    let temp = Temp::new("missing-map");
    std::fs::create_dir_all(temp.path.join("maps")).expect("maps dir");
    let bytes = with_source_map(
        std::fs::read(&save).expect("fixture save"),
        "Absent Map.gmp",
    );
    let copy = copy_with(&bytes, &temp, "absent-map.gms");
    let run = boot(&[
        "--save".as_ref(),
        copy.as_os_str(),
        "--path".as_ref(),
        temp.path.as_os_str(),
        "--months".as_ref(),
        "1".as_ref(),
    ]);
    assert_eq!(run.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        stderr.contains("source map Absent Map.gmp is not in the installation"),
        "stderr: {stderr}"
    );
    // The installation still resolves the fixture; this refusal is the copy's.
    assert!(home.join("maps/British Isles.gmp").is_file());
}

#[test]
fn boot_refuses_an_unreadable_source_map() {
    let Some((_home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping refusal check");
        return;
    };
    let temp = Temp::new("unreadable-map");
    std::fs::create_dir_all(temp.path.join("maps")).expect("maps dir");
    std::fs::write(temp.path.join("maps/Broken.gmp"), b"not a map").expect("broken map");
    let bytes = with_source_map(std::fs::read(&save).expect("fixture save"), "Broken.gmp");
    let copy = copy_with(&bytes, &temp, "broken-map.gms");
    let run = boot(&[
        "--save".as_ref(),
        copy.as_os_str(),
        "--path".as_ref(),
        temp.path.as_os_str(),
        "--months".as_ref(),
        "1".as_ref(),
    ]);
    assert_eq!(run.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        stderr.contains("source map Broken.gmp is not a readable version-9701 map"),
        "stderr: {stderr}"
    );
}

#[test]
fn boot_refuses_a_save_without_a_track() {
    let Some(home) = env_path("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping refusal check");
        return;
    };
    let Some(control) = env_path("RT3_CONTROL_SAVE") else {
        eprintln!("RT3_CONTROL_SAVE unset; skipping refusal check");
        return;
    };
    assert!(Path::new(&control).is_file());
    let run = boot(&[
        "--save".as_ref(),
        control.as_os_str(),
        "--path".as_ref(),
        home.as_os_str(),
        "--months".as_ref(),
        "1".as_ref(),
    ]);
    assert_eq!(run.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        stderr.contains("the save's track section yields no path"),
        "stderr: {stderr}"
    );
}

/// C1's check names the two control saves; this exercises both under `--json`
/// (#89): each is refused with the named reason and prints no report, so
/// stdout stays empty — a control save never reaches the report schema.
#[test]
fn boot_refuses_each_control_save_under_json() {
    let Some(home) = env_path("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping refusal check");
        return;
    };
    for name in ["RT3_CONTROL_SAVE", "RT3_CONTROL_SAVE_2"] {
        let Some(control) = env_path(name) else {
            eprintln!("{name} unset; skipping refusal check");
            continue;
        };
        assert!(Path::new(&control).is_file(), "{name} must name a save");
        let run = boot(&[
            "--save".as_ref(),
            control.as_os_str(),
            "--path".as_ref(),
            home.as_os_str(),
            "--months".as_ref(),
            "1".as_ref(),
            "--json".as_ref(),
        ]);
        assert_eq!(
            run.status.code(),
            Some(1),
            "{name} must be refused, stderr: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(
            stderr.contains("the save's track section yields no path"),
            "{name} stderr: {stderr}"
        );
        assert!(
            run.stdout.is_empty(),
            "{name} refused under --json must print no report, stdout: {}",
            String::from_utf8_lossy(&run.stdout)
        );
    }
}
