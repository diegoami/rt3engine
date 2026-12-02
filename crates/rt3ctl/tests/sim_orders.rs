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

/// Makes `directory` read-only and reports whether writes there now fail.
/// A process that can still write (for example as root) cannot inject the
/// fault, and the caller skips.
#[cfg(unix)]
fn deny_writes(directory: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o555)).expect("chmod");
    let probe = directory.join("probe");
    if fs::write(&probe, b"").is_ok() {
        fs::remove_file(&probe).ok();
        allow_writes(directory);
        eprintln!("writes to a read-only directory succeed here; skipping fault injection");
        return false;
    }
    true
}

#[cfg(unix)]
fn allow_writes(directory: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o755)).expect("chmod");
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// #112: a checkpoint write that fails after the log committed an order is
/// recovered by `sim recover`, which applies the order exactly once, and
/// the next order then succeeds.
#[cfg(unix)]
#[test]
fn a_failed_checkpoint_write_is_recovered_without_reapplying() {
    let root = dir("checkpoint-fault");
    let checkpoints = root.join("checkpoints");
    fs::create_dir_all(&checkpoints).expect("checkpoint dir");
    let checkpoint = checkpoints.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let initial = root.join("cp0.json");

    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    fs::copy(&checkpoint, &initial).expect("copy checkpoint");
    let build = order(
        &checkpoint,
        &log,
        &["build-track", "--from", "0", "--to", "1", "--length", "120"],
    );
    assert!(build.status.success(), "{}", stderr(&build));
    let before = fs::read(&checkpoint).expect("checkpoint");

    if !deny_writes(&checkpoints) {
        fs::remove_dir_all(&root).ok();
        return;
    }
    let buy = order(&checkpoint, &log, &["buy-train", "--locomotive", "PlanetL"]);
    allow_writes(&checkpoints);
    assert!(!buy.status.success(), "the checkpoint write must fail");
    assert!(
        stderr(&buy).contains("order seq 2 is committed to the log")
            && stderr(&buy).contains("sim recover"),
        "unexpected error: {}",
        stderr(&buy)
    );
    assert_eq!(
        fs::read(&checkpoint).expect("checkpoint"),
        before,
        "checkpoint untouched"
    );
    let committed = fs::read_to_string(&log).expect("log");
    assert_eq!(committed.lines().count(), 2, "the order is in the log");
    let last: Value = serde_json::from_str(committed.lines().last().unwrap()).expect("line");
    assert!(
        fs::read_dir(&checkpoints).expect("dir").count() == 1,
        "no temporary file is left behind"
    );

    // With the fault gone, a new order names the committed one and the
    // recovery command instead of reporting an unrelated log.
    let assign = order(&checkpoint, &log, &["assign-schedule"]);
    assert!(!assign.status.success());
    assert!(
        stderr(&assign).contains("1 order(s) ahead of the checkpoint")
            && stderr(&assign).contains("sim recover"),
        "unexpected error: {}",
        stderr(&assign)
    );
    assert_eq!(
        fs::read_to_string(&log).expect("log"),
        committed,
        "nothing appended"
    );

    let recover = ctl(&[
        "sim",
        "recover",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
    ]);
    assert!(recover.status.success(), "{}", stderr(&recover));
    let recovered = stdout_json(&recover);
    assert_eq!(recovered["seq"], 2);
    assert_eq!(recovered["recovered"], 1);
    assert_eq!(recovered["state_sha256"], last["state_sha256"]);

    // Recovering again changes nothing: the order is applied at most once.
    let again = ctl(&[
        "sim",
        "recover",
        "--checkpoint",
        &path_string(&checkpoint),
        "--log",
        &path_string(&log),
    ]);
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
        "one consist after one buy: {}",
        replayed["state"]
    );
    let checkpoint_json: Value =
        serde_json::from_slice(&fs::read(&checkpoint).expect("checkpoint")).expect("json");
    assert_eq!(checkpoint_json["seq"], 2);
    assert_eq!(checkpoint_json["state_sha256"], recovered["state_sha256"]);

    let assign = order(&checkpoint, &log, &["assign-schedule"]);
    assert!(assign.status.success(), "{}", stderr(&assign));
    assert_eq!(stdout_json(&assign)["seq"], 3);

    fs::remove_dir_all(&root).ok();
}

/// #112: a log write that fails leaves both files as they were, so the order
/// was not committed and can simply be repeated.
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

    if !deny_writes(&logs) {
        fs::remove_dir_all(&root).ok();
        return;
    }
    let build = order(
        &checkpoint,
        &log,
        &["build-track", "--from", "0", "--to", "1", "--length", "120"],
    );
    allow_writes(&logs);
    assert!(!build.status.success(), "the log write must fail");
    assert!(
        stderr(&build).contains("the order was not committed"),
        "unexpected error: {}",
        stderr(&build)
    );
    assert_eq!(
        fs::read(&checkpoint).expect("checkpoint"),
        checkpoint_before
    );
    assert_eq!(fs::read(&log).expect("log"), log_before);
    assert_eq!(
        fs::read_dir(&logs).expect("dir").count(),
        1,
        "no temporary file"
    );

    let retry = order(
        &checkpoint,
        &log,
        &["build-track", "--from", "0", "--to", "1", "--length", "120"],
    );
    assert!(retry.status.success(), "{}", stderr(&retry));
    assert_eq!(stdout_json(&retry)["seq"], 1);

    fs::remove_dir_all(&root).ok();
}

/// #112: recovery still rejects a damaged log; it rolls forward only over
/// lines whose recorded state hashes replay exactly.
#[test]
fn recover_rejects_a_damaged_log_and_leaves_the_checkpoint() {
    let root = dir("recover-damaged");
    let checkpoint = root.join("checkpoint.json");
    let log = root.join("orders.jsonl");
    let behind = root.join("cp1.json");

    init(&checkpoint, &log, &["0:Bath", "1:Gloucester"]);
    let build = order(
        &checkpoint,
        &log,
        &["build-track", "--from", "0", "--to", "1", "--length", "120"],
    );
    assert!(build.status.success(), "{}", stderr(&build));
    fs::copy(&checkpoint, &behind).expect("copy checkpoint");
    let buy = order(&checkpoint, &log, &["buy-train", "--locomotive", "PlanetL"]);
    assert!(buy.status.success(), "{}", stderr(&buy));
    let before = fs::read(&behind).expect("checkpoint");

    let recover = |log: &Path| {
        ctl(&[
            "sim",
            "recover",
            "--checkpoint",
            &path_string(&behind),
            "--log",
            &path_string(log),
        ])
    };

    // A trailing line whose recorded hash does not replay.
    let text = fs::read_to_string(&log).expect("log");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut last: Value = serde_json::from_str(&lines[1]).expect("line");
    last["state_sha256"] = Value::String("0".repeat(64));
    lines[1] = serde_json::to_string(&last).unwrap();
    let damaged = root.join("damaged.jsonl");
    fs::write(&damaged, lines.join("\n") + "\n").expect("damaged log");
    let output = recover(&damaged);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("does not match the log"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read(&behind).expect("checkpoint"), before);

    // A changed prefix, that is, an unrelated log.
    let unrelated = root.join("unrelated.jsonl");
    fs::write(&unrelated, text.replacen("120", "121", 1)).expect("unrelated log");
    let output = recover(&unrelated);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("prefix does not match"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read(&behind).expect("checkpoint"), before);

    // An order command against the damaged log still reports a mismatch.
    let assign = order(&behind, &damaged, &["assign-schedule"]);
    assert!(!assign.status.success());
    assert!(
        stderr(&assign).contains("does not match the checkpoint"),
        "{}",
        stderr(&assign)
    );

    fs::remove_dir_all(&root).ok();
}
