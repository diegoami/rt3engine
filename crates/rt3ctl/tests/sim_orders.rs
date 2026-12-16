//! CLI checks for milestone 6 claim C4: declared order commands, the order log,
//! checkpoints and byte-identical replay from a checkpoint or from the start.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

use engine::orders::{DeclaredTrack, OrderState};
use engine::schedule::Station;
use rt3_kit::save::sha256;

const FINAL_HASH: &str = "9c526411bf691fbedc5f756d9d302ff271489f6593c57caf2c7fb56f0829a23c";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_rt3ctl")
}

fn dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("rt3engine-orders-{name}-{}", std::process::id()));
    fs::remove_dir_all(&path).ok();
    fs::create_dir_all(&path).expect("temp dir");
    path
}

fn ctl(args: &[&str]) -> Output {
    Command::new(exe()).args(args).output().expect("run rt3ctl")
}

fn path_string(path: &Path) -> String {
    path.to_str().expect("UTF-8 path").to_string()
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "bad JSON ({error}): {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn init(checkpoint: &Path, log: &Path, stations: &[&str]) -> Output {
    let mut args = vec![
        "sim".to_string(),
        "init".to_string(),
        "--checkpoint".to_string(),
        path_string(checkpoint),
        "--log".to_string(),
        path_string(log),
    ];
    for station in stations {
        args.push("--station".to_string());
        args.push((*station).to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = ctl(&refs);
    assert!(
        output.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn orders_log_checkpoints_and_replay_match() {
    let root = dir("flow");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let start = root.join("cp0.json");
    let after_build = root.join("cp1.json");

    let output = init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    let value = stdout_json(&output);
    assert_eq!(value["seq"], 0);
    assert_eq!(value["stations"], 2);
    fs::copy(&checkpoint, &start).expect("copy start checkpoint");

    let build = ctl(&[
        "sim",
        "build-track",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--from",
        "0",
        "--to",
        "1",
        "--length",
        "120",
    ]);
    assert!(
        build.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert_eq!(stdout_json(&build)["seq"], 1);
    fs::copy(&checkpoint, &after_build).expect("copy build checkpoint");

    let buy = ctl(&[
        "sim",
        "buy-train",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--locomotive",
        "PlanetL",
        "--car",
        "242 A1",
        "--car",
        "2D2",
    ]);
    assert!(
        buy.status.success(),
        "buy failed: {}",
        String::from_utf8_lossy(&buy.stderr)
    );
    assert_eq!(stdout_json(&buy)["seq"], 2);

    let assign = ctl(&[
        "sim",
        "assign-schedule",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--dwell",
        "2",
    ]);
    assert!(
        assign.status.success(),
        "assign failed: {}",
        String::from_utf8_lossy(&assign.stderr)
    );
    assert_eq!(stdout_json(&assign)["seq"], 3);

    let checkpoint_value: Value =
        serde_json::from_str(&fs::read_to_string(&checkpoint).expect("checkpoint"))
            .expect("checkpoint JSON");
    assert_eq!(checkpoint_value["version"], 1);
    assert_eq!(checkpoint_value["seq"], 3);
    assert_eq!(checkpoint_value["state"]["track"]["from"], 0);
    assert_eq!(checkpoint_value["state"]["track"]["to"], 1);
    assert_eq!(
        checkpoint_value["state"]["consist"]["locomotive"],
        "PlanetL"
    );
    assert_eq!(checkpoint_value["state"]["schedule"]["stops"][1][0], 1);

    let full = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&start),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(
        full.status.success(),
        "full replay failed: {}",
        String::from_utf8_lossy(&full.stderr)
    );
    let full_value = stdout_json(&full);
    assert_eq!(full_value["seq"], 3);
    assert_eq!(full_value["state_sha256"], FINAL_HASH);
    assert_eq!(
        full_value["state_sha256"], checkpoint_value["state_sha256"],
        "replay must reproduce the checkpoint state"
    );
    assert_eq!(full_value["state"]["schedule"]["stops"][0][3], 2);

    let resumed = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&after_build),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(
        resumed.status.success(),
        "resumed replay failed: {}",
        String::from_utf8_lossy(&resumed.stderr)
    );
    assert_eq!(
        resumed.stdout, full.stdout,
        "a resumed replay must end byte-identically to a full replay"
    );

    let log_text = fs::read_to_string(&log).expect("log");
    let lines: Vec<&str> = log_text.lines().collect();
    assert_eq!(lines.len(), 3);
    for (index, line) in lines.iter().enumerate() {
        let value: Value = serde_json::from_str(line).expect("log line JSON");
        assert_eq!(value["seq"], index as u64 + 1);
    }

    fs::remove_dir_all(&root).ok();
}

#[test]
fn invalid_orders_do_not_advance_the_log() {
    let root = dir("invalid");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let start = root.join("cp0.json");

    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    fs::copy(&checkpoint, &start).expect("copy start checkpoint");
    assert_eq!(fs::read(&log).expect("log").len(), 0);

    let assign = ctl(&[
        "sim",
        "assign-schedule",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
    ]);
    assert!(!assign.status.success(), "assign without a track must fail");
    assert_eq!(fs::read(&log).expect("log").len(), 0);

    let same_slot = ctl(&[
        "sim",
        "build-track",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--from",
        "0",
        "--to",
        "0",
        "--length",
        "120",
    ]);
    assert!(!same_slot.status.success(), "same-slot track must fail");

    let short = ctl(&[
        "sim",
        "build-track",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--from",
        "0",
        "--to",
        "1",
        "--length",
        "1",
    ]);
    assert!(!short.status.success(), "below-minimum track must fail");
    assert_eq!(fs::read(&log).expect("log").len(), 0);

    let empty_locomotive = ctl(&[
        "sim",
        "buy-train",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--locomotive",
        "",
    ]);
    assert!(
        !empty_locomotive.status.success(),
        "empty locomotive must fail"
    );

    let empty_replay = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&start),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(empty_replay.status.success());
    assert_eq!(stdout_json(&empty_replay)["seq"], 0);

    // A valid order, then a tampered state hash: replay must reject the log.
    let build = ctl(&[
        "sim",
        "build-track",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--from",
        "0",
        "--to",
        "1",
        "--length",
        "120",
    ]);
    assert!(build.status.success());
    let log_text = fs::read_to_string(&log).expect("log");
    let first: Value = serde_json::from_str(log_text.lines().next().expect("first log line"))
        .expect("log line JSON");
    let recorded = first["state_sha256"]
        .as_str()
        .expect("recorded state hash")
        .to_string();
    let tampered = log_text.replacen(&recorded, &"0".repeat(64), 1);
    fs::write(&log, tampered).expect("tamper log");
    let replay = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&start),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(!replay.status.success(), "tampered log must be rejected");
    assert!(
        String::from_utf8_lossy(&replay.stderr).contains("does not match the log"),
        "unexpected error: {}",
        String::from_utf8_lossy(&replay.stderr)
    );

    fs::remove_dir_all(&root).ok();
}

#[test]
fn init_rejects_duplicate_station_slots() {
    let root = dir("duplicate");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let output = ctl(&[
        "sim",
        "init",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--station",
        "0:Bath",
        "--station",
        "0:Other",
    ]);
    assert!(!output.status.success());
    assert!(!checkpoint.exists());
    fs::remove_dir_all(&root).ok();
}

#[test]
fn a_log_checkpoint_mismatch_is_rejected_without_appending() {
    let root = dir("mismatch");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let after_build = root.join("cp1.json");

    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    let build = ctl(&[
        "sim",
        "build-track",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--from",
        "0",
        "--to",
        "1",
        "--length",
        "120",
    ]);
    assert!(build.status.success());
    fs::copy(&checkpoint, &after_build).expect("copy checkpoint");
    let buy = ctl(&[
        "sim",
        "buy-train",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--locomotive",
        "PlanetL",
    ]);
    assert!(buy.status.success());

    let original = fs::read_to_string(&log).expect("log");
    let tampered = original.replacen("\"build-track\"", "\"buy-train\"", 1);
    assert_ne!(tampered, original);
    fs::write(&log, &tampered).expect("tamper log");
    let size = fs::metadata(&log).expect("log metadata").len();

    let assign = ctl(&[
        "sim",
        "assign-schedule",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
    ]);
    assert!(
        !assign.status.success(),
        "a log/checkpoint mismatch must reject a new order"
    );
    assert!(
        String::from_utf8_lossy(&assign.stderr).contains("does not match the checkpoint"),
        "unexpected error: {}",
        String::from_utf8_lossy(&assign.stderr)
    );
    assert_eq!(
        fs::metadata(&log).expect("log metadata").len(),
        size,
        "a rejected order must not append to the log"
    );

    let replay = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&after_build),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(
        !replay.status.success(),
        "a changed log prefix must fail replay"
    );
    assert!(
        String::from_utf8_lossy(&replay.stderr).contains("prefix does not match"),
        "unexpected error: {}",
        String::from_utf8_lossy(&replay.stderr)
    );

    fs::remove_dir_all(&root).ok();
}

#[test]
fn replay_rejects_a_checkpoint_with_an_impossible_track() {
    let root = dir("bad-checkpoint");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    fs::write(&log, b"").expect("empty log");

    let state = OrderState {
        stations: vec![
            Station {
                slot: 0,
                label: "Bath".to_string(),
            },
            Station {
                slot: 1,
                label: "Gloucester".to_string(),
            },
        ],
        track: Some(DeclaredTrack::new(0, 99, 120.0).expect("declared track")),
        consist: None,
        schedule: None,
    };
    let value = serde_json::json!({
        "version": 1,
        "seq": 0,
        "log_sha256": hex(&sha256(b"")),
        "state_sha256": hex(&state.state_digest()),
        "state": {
            "stations": [[0, "Bath"], [1, "Gloucester"]],
            "track": {"from": 0, "to": 99, "length": 120.0},
            "consist": null,
            "schedule": null,
        },
    });
    fs::write(&checkpoint, format!("{value}\n")).expect("checkpoint");

    let replay = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(
        !replay.status.success(),
        "a checkpoint with a missing track endpoint must be rejected"
    );
    assert!(
        String::from_utf8_lossy(&replay.stderr).contains("missing station slot 99"),
        "unexpected error: {}",
        String::from_utf8_lossy(&replay.stderr)
    );

    fs::remove_dir_all(&root).ok();
}

#[test]
fn replay_rejects_a_checkpoint_with_an_order_impossible_consist() {
    let root = dir("bad-consist");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    fs::write(&log, b"").expect("empty log");

    let state = OrderState {
        stations: vec![Station {
            slot: 0,
            label: "Bath".to_string(),
        }],
        track: None,
        consist: Some(engine::schedule::Consist {
            locomotive: String::new(),
            cars: Vec::new(),
        }),
        schedule: None,
    };
    let value = serde_json::json!({
        "version": 1,
        "seq": 0,
        "log_sha256": hex(&sha256(b"")),
        "state_sha256": hex(&state.state_digest()),
        "state": {
            "stations": [[0, "Bath"]],
            "track": null,
            "consist": {"locomotive": "", "cars": []},
            "schedule": null,
        },
    });
    fs::write(&checkpoint, format!("{value}\n")).expect("checkpoint");

    let replay = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(
        !replay.status.success(),
        "a checkpoint with an empty locomotive must be rejected"
    );
    assert!(
        String::from_utf8_lossy(&replay.stderr).contains("locomotive name"),
        "unexpected error: {}",
        String::from_utf8_lossy(&replay.stderr)
    );

    fs::remove_dir_all(&root).ok();
}

#[test]
fn stations_come_from_the_populated_fixture_when_supplied() {
    let Some(path) = std::env::var_os("RT3_TRACK_SAVE").map(PathBuf::from) else {
        eprintln!("RT3_TRACK_SAVE unset; skipping fixture-backed order check");
        return;
    };
    let path = if path.is_absolute() {
        path
    } else {
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let candidate = repo.join(&path);
        if candidate.exists() {
            candidate
        } else {
            path
        }
    };

    let root = dir("fixture");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let output = ctl(&[
        "sim",
        "init",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--stations-from",
        &path_string(&path),
        "--station",
        "0:Bath",
        "--station",
        "1:Gloucester",
        "--station",
        "2:Tower",
    ]);
    assert!(
        output.status.success(),
        "fixture init failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout_json(&output)["stations"], 3);

    let build = ctl(&[
        "sim",
        "build-track",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--from",
        "0",
        "--to",
        "1",
        "--length",
        "2054.776",
    ]);
    assert!(
        build.status.success(),
        "fixture build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let replay = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(
        replay.status.success(),
        "fixture replay failed: {}",
        String::from_utf8_lossy(&replay.stderr)
    );
    let value = stdout_json(&replay);
    assert_eq!(value["state"]["stations"][0][1], "Bath");
    assert_eq!(value["state"]["stations"][2][1], "Tower");
    assert_eq!(value["state"]["track"]["length"], 2054.776);

    fs::remove_dir_all(&root).ok();
}

/// Runs one order command against a checkpoint and log.
fn order(checkpoint: &Path, log: &Path, args: &[&str]) -> Output {
    let checkpoint = path_string(checkpoint);
    let log = path_string(log);
    let mut all = vec!["sim", args[0], "--checkpoint", &checkpoint, "--log", &log];
    all.extend_from_slice(&args[1..]);
    ctl(&all)
}

fn recover(checkpoint: &Path, log: &Path) -> Output {
    ctl(&[
        "sim",
        "recover",
        "--checkpoint",
        &path_string(checkpoint),
        "--log",
        &path_string(log),
    ])
}

const BUILD: [&str; 7] = ["build-track", "--from", "0", "--to", "1", "--length", "120"];
const BUY: [&str; 3] = ["buy-train", "--locomotive", "PlanetL"];

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Sets `directory`'s mode and reports whether that removed the access the
/// fault needs: writing (`0o555`) or listing (`0o300`). A process that keeps
/// the access (for example as root) cannot inject the fault; the mode is
/// restored and the caller skips.
#[cfg(unix)]
fn restrict(directory: &Path, mode: u32) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(mode)).expect("chmod");
    let blocked = if mode & 0o200 == 0 {
        let probe = directory.join("probe");
        let denied = fs::write(&probe, b"").is_err();
        fs::remove_file(&probe).ok();
        denied
    } else {
        fs::File::open(directory)
            .and_then(|dir| dir.sync_all())
            .is_err()
    };
    if !blocked {
        restore(directory);
        eprintln!("mode {mode:o} does not restrict this process; skipping fault injection");
    }
    blocked
}

#[cfg(unix)]
fn restore(directory: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o755)).expect("chmod");
}

/// The lock file the CLI keeps beside `path` (see `durable::lock_path`).
fn lock_file_for(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
    path.parent().unwrap().join(format!(
        ".rt3ctl-{}.lock",
        &hex(&sha256(name.as_bytes()))[..16]
    ))
}

/// Files in `directory` other than the pair's lock files. Its callers are
/// the fault tests, which inject their failures with POSIX permission modes.
#[cfg(unix)]
fn entries(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .expect("dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| !(name.starts_with(".rt3ctl-") && name.ends_with(".lock")))
        .collect();
    names.sort_unstable();
    names
}

/// #112: a checkpoint write that fails after the log committed an order is
/// recovered by `sim recover`, which applies the order exactly once, and
/// the next order then succeeds. Paths with spaces are quoted in the advice.
#[cfg(unix)]
#[test]
fn a_failed_checkpoint_write_is_recovered_without_reapplying() {
    let root = dir("checkpoint-fault").join("with space");
    let checkpoints = root.join("checkpoints");
    fs::create_dir_all(&checkpoints).expect("checkpoint dir");
    let checkpoint = checkpoints.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let initial = root.join("cp0.json");

    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    fs::copy(&checkpoint, &initial).expect("copy checkpoint");
    let build = order(&checkpoint, &log, &BUILD);
    assert!(build.status.success(), "{}", stderr(&build));
    let before = fs::read(&checkpoint).expect("checkpoint");

    if !restrict(&checkpoints, 0o555) {
        return;
    }
    let buy = order(&checkpoint, &log, &BUY);
    restore(&checkpoints);
    assert!(!buy.status.success(), "the checkpoint write must fail");
    let message = stderr(&buy);
    assert!(
        message.contains("order seq 2 is committed to the log")
            && message.contains("Do not repeat the order")
            && message.contains(&format!("--checkpoint '{}'", checkpoint.display())),
        "unexpected error: {message}"
    );
    assert_eq!(
        fs::read(&checkpoint).expect("checkpoint"),
        before,
        "checkpoint untouched"
    );
    let committed = fs::read_to_string(&log).expect("log");
    assert_eq!(committed.lines().count(), 2, "the order is in the log");
    let last: Value = serde_json::from_str(committed.lines().last().unwrap()).expect("line");
    assert_eq!(
        entries(&checkpoints),
        ["checkpoint.json"],
        "no temporary file"
    );

    // A new order says that it appended nothing and names the committed
    // order and the recovery command.
    let assign = order(&checkpoint, &log, &["assign-schedule"]);
    assert!(!assign.status.success());
    let message = stderr(&assign);
    assert!(
        message.contains("this command appended nothing")
            && message.contains("1 committed order(s) after the checkpoint (log seq 2 to 2)")
            && message.contains("sim recover"),
        "unexpected error: {message}"
    );
    assert_eq!(
        fs::read_to_string(&log).expect("log"),
        committed,
        "nothing appended"
    );

    let recovered = recover(&checkpoint, &log);
    assert!(recovered.status.success(), "{}", stderr(&recovered));
    let recovered = stdout_json(&recovered);
    assert_eq!(recovered["seq"], 2);
    assert_eq!(recovered["recovered"], 1);
    assert_eq!(recovered["state_sha256"], last["state_sha256"]);

    // Recovering again changes nothing: the order is applied at most once.
    let again = recover(&checkpoint, &log);
    assert!(again.status.success(), "{}", stderr(&again));
    assert_eq!(stdout_json(&again)["recovered"], 0);
    assert_eq!(stdout_json(&again)["seq"], 2);

    // The checkpoint and a replay from the start agree on one bought train.
    let replay = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&initial),
        "--log",
        &path_string(&log),
        "--json",
    ]);
    assert!(replay.status.success(), "{}", stderr(&replay));
    let replayed = stdout_json(&replay);
    assert_eq!(replayed["seq"], 2);
    assert_eq!(replayed["state_sha256"], recovered["state_sha256"]);
    assert!(
        replayed["state"]["consist"].is_object(),
        "{}",
        replayed["state"]
    );
    let checkpoint_json: Value =
        serde_json::from_slice(&fs::read(&checkpoint).expect("checkpoint")).expect("json");
    assert_eq!(checkpoint_json["seq"], 2);

    let assign = order(&checkpoint, &log, &["assign-schedule"]);
    assert!(assign.status.success(), "{}", stderr(&assign));
    assert_eq!(stdout_json(&assign)["seq"], 3);
}

/// #112: a log write that fails before the rename leaves both files as they
/// were, so the order was not committed and can simply be repeated.
#[cfg(unix)]
#[test]
fn a_failed_log_write_commits_nothing() {
    let root = dir("log-fault");
    let logs = root.join("logs");
    fs::create_dir_all(&logs).expect("log dir");
    let checkpoint = root.join("checkpoint.json");
    let log = logs.join("orders.jsonl");

    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    let checkpoint_before = fs::read(&checkpoint).expect("checkpoint");
    let log_before = fs::read(&log).expect("log");

    if !restrict(&logs, 0o555) {
        return;
    }
    let build = order(&checkpoint, &log, &BUILD);
    restore(&logs);
    assert!(!build.status.success(), "the log write must fail");
    assert!(
        stderr(&build).contains("the order was not committed and both files are unchanged"),
        "unexpected error: {}",
        stderr(&build)
    );
    assert_eq!(
        fs::read(&checkpoint).expect("checkpoint"),
        checkpoint_before
    );
    assert_eq!(fs::read(&log).expect("log"), log_before);
    assert_eq!(entries(&logs), ["orders.jsonl"], "no temporary file");

    let retry = order(&checkpoint, &log, &BUILD);
    assert!(retry.status.success(), "{}", stderr(&retry));
    assert_eq!(stdout_json(&retry)["seq"], 1);
}

/// #112: when the log is replaced but its directory cannot be synced, the
/// command says the order is in the log, does not advance the checkpoint,
/// and recovery then makes the log durable and rolls forward.
#[cfg(unix)]
#[test]
fn an_unsynced_log_rename_is_reported_and_recovered() {
    let root = dir("log-sync-fault");
    let logs = root.join("logs");
    fs::create_dir_all(&logs).expect("log dir");
    let checkpoint = root.join("checkpoint.json");
    let log = logs.join("orders.jsonl");
    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    let before = fs::read(&checkpoint).expect("checkpoint");

    if !restrict(&logs, 0o300) {
        return;
    }
    let build = order(&checkpoint, &log, &BUILD);
    let written = fs::read_to_string(&log).expect("log");
    restore(&logs);
    assert!(!build.status.success());
    assert!(
        stderr(&build).contains("order seq 1 was written to the log")
            && stderr(&build).contains("Do not repeat the order"),
        "unexpected error: {}",
        stderr(&build)
    );
    assert_eq!(written.lines().count(), 1, "the rename happened");
    assert_eq!(
        fs::read(&checkpoint).expect("checkpoint"),
        before,
        "not advanced"
    );

    let recovered = recover(&checkpoint, &log);
    assert!(recovered.status.success(), "{}", stderr(&recovered));
    assert_eq!(stdout_json(&recovered)["recovered"], 1);
}

/// #112: when the checkpoint is replaced but its directory cannot be synced,
/// the command says the checkpoint was updated, and a recovery with nothing
/// to roll forward still syncs it and succeeds.
#[cfg(unix)]
#[test]
fn an_unsynced_checkpoint_rename_is_reported_and_recovered() {
    let root = dir("checkpoint-sync-fault");
    let checkpoints = root.join("checkpoints");
    fs::create_dir_all(&checkpoints).expect("checkpoint dir");
    let checkpoint = checkpoints.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);

    if !restrict(&checkpoints, 0o300) {
        return;
    }
    let build = order(&checkpoint, &log, &BUILD);
    restore(&checkpoints);
    assert!(!build.status.success());
    assert!(
        stderr(&build).contains("the checkpoint was updated")
            && stderr(&build).contains("sim recover"),
        "unexpected error: {}",
        stderr(&build)
    );
    let checkpoint_json: Value =
        serde_json::from_slice(&fs::read(&checkpoint).expect("checkpoint")).expect("json");
    assert_eq!(checkpoint_json["seq"], 1, "the rename happened");

    let recovered = recover(&checkpoint, &log);
    assert!(recovered.status.success(), "{}", stderr(&recovered));
    assert_eq!(stdout_json(&recovered)["recovered"], 0);
    assert_eq!(stdout_json(&recovered)["seq"], 1);
}

/// #112: recovery and replay verify the raw bytes. A damaged line, a changed
/// prefix, CRLF terminators and an incomplete last line are refused, and the
/// order commands give the same verdict as recovery.
#[test]
fn recover_rejects_a_damaged_log_and_leaves_the_checkpoint() {
    let root = dir("recover-damaged");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let behind = root.join("cp1.json");

    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    let build = order(&checkpoint, &log, &BUILD);
    assert!(build.status.success(), "{}", stderr(&build));
    fs::copy(&checkpoint, &behind).expect("copy checkpoint");
    let buy = order(&checkpoint, &log, &BUY);
    assert!(buy.status.success(), "{}", stderr(&buy));
    let before = fs::read(&behind).expect("checkpoint");
    let text = fs::read_to_string(&log).expect("log");
    let lines: Vec<&str> = text.lines().collect();

    let mut last: Value = serde_json::from_str(lines[1]).expect("line");
    last["state_sha256"] = Value::String("0".repeat(64));
    let cases = [
        (
            "bad-hash",
            format!("{}\n{}\n", lines[0], serde_json::to_string(&last).unwrap()),
            "does not match the log",
        ),
        (
            "unrelated",
            text.replacen("120", "121", 1),
            "prefix does not match",
        ),
        (
            "crlf-prefix",
            format!("{}\r\n{}\n", lines[0], lines[1]),
            "prefix does not match",
        ),
        (
            "crlf-suffix",
            format!("{}\n{}\r\n", lines[0], lines[1]),
            "has a carriage return",
        ),
        (
            "extra-field",
            format!(
                "{}\n{}\n",
                lines[0],
                lines[1].replacen('{', "{\"extra\":1,", 1)
            ),
            "unexpected field",
        ),
        (
            "no-final-newline",
            format!("{}\n{}", lines[0], lines[1]),
            "does not end with a complete line",
        ),
    ];
    for (name, content, reason) in cases {
        let damaged = root.join(format!("{name}.jsonl"));
        fs::write(&damaged, content).expect("damaged log");
        let output = recover(&behind, &damaged);
        assert!(!output.status.success(), "{name}: recovery must fail");
        assert!(
            stderr(&output).contains(reason),
            "{name}: {}",
            stderr(&output)
        );
        assert_eq!(fs::read(&behind).expect("checkpoint"), before, "{name}");
        let assign = order(&behind, &damaged, &["assign-schedule"]);
        assert!(
            !assign.status.success(),
            "{name}: the order must be refused"
        );
        assert!(
            stderr(&assign).contains("does not match the checkpoint")
                && stderr(&assign).contains(reason),
            "{name}: {}",
            stderr(&assign)
        );
        let replay = ctl(&[
            "sim",
            "replay",
            "--checkpoint",
            &path_string(&behind),
            "--log",
            &path_string(&damaged),
        ]);
        assert!(!replay.status.success(), "{name}: replay must fail");
    }
}

/// #112: init never replaces an existing order history, refuses one path for
/// both files, and a partial init leaves a usable pair.
#[cfg(unix)]
#[test]
fn init_protects_an_existing_history() {
    let root = dir("init-protect");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    let build = order(&checkpoint, &log, &BUILD);
    assert!(build.status.success(), "{}", stderr(&build));
    let (checkpoint_before, log_before) = (fs::read(&checkpoint).unwrap(), fs::read(&log).unwrap());

    let init_args = |checkpoint: &Path, log: &Path| {
        ctl(&[
            "sim",
            "init",
            "--checkpoint",
            &path_string(checkpoint),
            "--log",
            &path_string(log),
            "--station",
            "0:Bath",
            "--station",
            "1:Gloucester",
        ])
    };
    let again = init_args(&checkpoint, &log);
    assert!(!again.status.success());
    assert!(
        stderr(&again).contains("refusing to replace an order history"),
        "{}",
        stderr(&again)
    );
    assert_eq!(fs::read(&checkpoint).unwrap(), checkpoint_before);
    assert_eq!(fs::read(&log).unwrap(), log_before);

    let same = root.join("same.json");
    let output = init_args(&same, &same);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("must be different files"),
        "{}",
        stderr(&output)
    );
    assert!(!same.exists());

    // Without write access to the log's directory, init cannot take the
    // log's lock and creates nothing.
    let partial = root.join("partial");
    let logs = partial.join("logs");
    fs::create_dir_all(&logs).expect("log dir");
    let partial_checkpoint = partial.join("checkpoint.json");
    let partial_log = logs.join("orders.jsonl");
    if !restrict(&logs, 0o555) {
        return;
    }
    let output = init_args(&partial_checkpoint, &partial_log);
    restore(&logs);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("cannot create the lock file"),
        "{}",
        stderr(&output)
    );
    assert!(!partial_checkpoint.exists(), "nothing created");

    // With the lock file present, a log that cannot be created leaves a
    // seq-0 checkpoint that replay, recovery and orders all accept.
    fs::write(lock_file_for(&partial_log), b"").expect("lock file");
    assert!(restrict(&logs, 0o555));
    let output = init_args(&partial_checkpoint, &partial_log);
    restore(&logs);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("usable as it is"),
        "{}",
        stderr(&output)
    );
    assert!(!partial_log.exists());
    let replay = ctl(&[
        "sim",
        "replay",
        "--checkpoint",
        &path_string(&partial_checkpoint),
        "--log",
        &path_string(&partial_log),
    ]);
    assert!(replay.status.success(), "{}", stderr(&replay));
    let recovered = recover(&partial_checkpoint, &partial_log);
    assert!(recovered.status.success(), "{}", stderr(&recovered));
    assert_eq!(stdout_json(&recovered)["seq"], 0);
    let build = order(&partial_checkpoint, &partial_log, &BUILD);
    assert!(build.status.success(), "{}", stderr(&build));
    assert_eq!(stdout_json(&build)["seq"], 1);
}

/// #112: replacing a file keeps its permissions, and long file names work
/// because the temporary and lock names have a fixed short length.
#[cfg(unix)]
#[test]
fn replacements_keep_permissions_and_long_names() {
    use std::os::unix::fs::PermissionsExt;
    let root = dir("permissions");
    let checkpoint = root.join(format!("{}.json", "c".repeat(250)));
    let log = root.join(format!("{}.jsonl", "l".repeat(249)));
    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    // New files get the mode an ordinary new file gets here, not the
    // private mode of the temporary file they were written through.
    let ordinary = root.join("ordinary");
    fs::write(&ordinary, b"").expect("ordinary file");
    let default = fs::metadata(&ordinary).unwrap().permissions().mode() & 0o777;
    for path in [&checkpoint, &log] {
        let mode = fs::metadata(path).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode, default, "{}", path.display());
    }
    for path in [&checkpoint, &log] {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).expect("chmod");
    }
    let build = order(&checkpoint, &log, &BUILD);
    assert!(build.status.success(), "{}", stderr(&build));
    for path in [&checkpoint, &log] {
        let mode = fs::metadata(path).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{}", path.display());
    }
}

/// #112: a second writer is refused while one holds the pair's lock.
#[test]
fn a_held_lock_refuses_a_second_writer() {
    let root = dir("lock");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    let lock = lock_file_for(&checkpoint);
    let holder = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock)
        .expect("the lock file exists after init");
    holder.try_lock().expect("take the lock");
    for args in [&BUILD[..], &["recover"][..]] {
        let output = order(&checkpoint, &log, args);
        assert!(!output.status.success(), "{args:?}");
        assert!(
            stderr(&output).contains("another rt3ctl command"),
            "{}",
            stderr(&output)
        );
    }
    // Unlock explicitly: a CLI child that another test forks while this
    // handle is open can share its open file description until it execs,
    // and closing the handle alone would leave the lock held through it.
    holder.unlock().expect("release the lock");
    drop(holder);
    let build = order(&checkpoint, &log, &BUILD);
    assert!(build.status.success(), "{}", stderr(&build));
}

/// #112: a committed order whose length has many decimal digits is
/// recovered and replayed. Verification never re-serializes a line, and
/// a length is read back to the same `f64` the command parsed, so its
/// geometry and state hash replay exactly: 2.0118345022201534 moved one
/// `f64` step under the default JSON parser, across an `f32` rounding
/// boundary, and its committed order could not be recovered.
#[cfg(unix)]
#[test]
fn a_committed_order_with_a_long_decimal_is_recovered() {
    for (name, length) in [
        ("long-decimal", "902.3603313679029"),
        ("rounding-boundary", "2.0118345022201534"),
    ] {
        let root = dir(name);
        let checkpoints = root.join("checkpoints");
        fs::create_dir_all(&checkpoints).expect("checkpoint dir");
        let checkpoint = checkpoints.join("checkpoint.json");
        let log = root.join("orders.jsonl");
        let initial = root.join("cp0.json");
        init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
        fs::copy(&checkpoint, &initial).expect("copy checkpoint");

        if !restrict(&checkpoints, 0o555) {
            return;
        }
        let build = order(
            &checkpoint,
            &log,
            &[
                "build-track",
                "--from",
                "0",
                "--to",
                "1",
                "--length",
                length,
            ],
        );
        restore(&checkpoints);
        assert!(!build.status.success(), "{length}");
        assert!(fs::read_to_string(&log).unwrap().contains(length));

        let recovered = recover(&checkpoint, &log);
        assert!(
            recovered.status.success(),
            "{length}: {}",
            stderr(&recovered)
        );
        assert_eq!(stdout_json(&recovered)["recovered"], 1);
        let again = recover(&checkpoint, &log);
        assert!(again.status.success(), "{length}: {}", stderr(&again));
        assert_eq!(stdout_json(&again)["recovered"], 0);
        let replay = ctl(&[
            "sim",
            "replay",
            "--checkpoint",
            &path_string(&initial),
            "--log",
            &path_string(&log),
            "--json",
        ]);
        assert!(replay.status.success(), "{length}: {}", stderr(&replay));
        assert_eq!(stdout_json(&replay)["seq"], 1);
        let buy = order(&checkpoint, &log, &BUY);
        assert!(buy.status.success(), "{length}: {}", stderr(&buy));
        assert_eq!(stdout_json(&buy)["seq"], 2);
    }
}

/// #112: two pairs sharing one log are serialized through the log's lock,
/// and init never replaces a log that another pair created.
#[test]
fn pairs_sharing_a_log_are_serialized() {
    let root = dir("shared-log");
    let (first, second) = (root.join("a.json"), root.join("b.json"));
    let log = root.join("orders.jsonl");
    init(&first, &log, &["0:Bath", "1:Gloucester"]);
    let build = order(&first, &log, &BUILD);
    assert!(build.status.success(), "{}", stderr(&build));

    // A second init on the same log is refused, so it cannot empty it.
    let output = ctl(&[
        "sim",
        "init",
        "--checkpoint",
        &path_string(&second),
        "--log",
        &path_string(&log),
        "--station",
        "0:Bath",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("refusing to replace"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 1);
    assert!(!second.exists());

    // While the log's lock is held, a command on another checkpoint that
    // names the same log is refused.
    let holder = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(lock_file_for(&log))
        .expect("the log's lock file exists");
    holder.try_lock().expect("take the log's lock");
    let output = order(&second, &log, &["recover"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("another rt3ctl command"),
        "{}",
        stderr(&output)
    );
}
