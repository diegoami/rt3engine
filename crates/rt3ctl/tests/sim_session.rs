//! CLI checks for milestone 9 claim C3 (#160): `sim session` keeps a joined
//! checkpoint and a timed order log, resumes them in later processes to the
//! uninterrupted run's tick, month and digest, survives interrupted writes
//! (#112) and names each refusal.
//!
//! The runs need the installation (`RT3_HOME`) and the fixture save
//! (`RT3_TRACK_SAVE`) and skip without them; the refusals that happen before
//! a boot run everywhere.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use rt3_kit::save::sha256;
use serde_json::{json, Value};

fn env_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

fn fixture() -> Option<(PathBuf, PathBuf)> {
    Some((env_path("RT3_HOME")?, env_path("RT3_TRACK_SAVE")?))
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
            "rt3-session-{}-{}-{tag}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir");
        Temp { path }
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        #[cfg(unix)]
        restore_all(&self.path);
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A checkpoint and log pair, and the installation the commands use.
struct Pair {
    checkpoint: PathBuf,
    log: PathBuf,
    home: Option<PathBuf>,
}

impl Pair {
    fn in_dir(directory: &Path, home: Option<&Path>) -> Pair {
        Pair {
            checkpoint: directory.join("session.json"),
            log: directory.join("orders.jsonl"),
            home: home.map(Path::to_path_buf),
        }
    }

    /// Runs `sim session <action>` on the pair with `args`.
    fn run(&self, action: &str, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
        command
            .args(["sim", "session", action, "--checkpoint"])
            .arg(&self.checkpoint)
            .arg("--log")
            .arg(&self.log)
            .args(args);
        match &self.home {
            Some(home) => {
                command.arg("--path").arg(home);
            }
            None => {
                command.env_remove("RT3_HOME");
            }
        }
        command.output().expect("run rt3ctl sim session")
    }

    /// Runs a command that must succeed and returns its JSON report.
    fn ok(&self, action: &str, args: &[&str]) -> Value {
        let output = self.run(action, args);
        assert!(
            output.status.success(),
            "sim session {action} {args:?} failed: {}",
            stderr(&output)
        );
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
            panic!(
                "bad JSON ({error}): {}",
                String::from_utf8_lossy(&output.stdout)
            )
        })
    }

    fn init(&self, save: &Path, months: &str) -> Value {
        self.ok(
            "init",
            &[
                "--save",
                save.to_str().expect("UTF-8 path"),
                "--months",
                months,
                "--seed",
                "7",
            ],
        )
    }

    fn step(&self, ticks: u64) -> Value {
        self.ok("step", &["--ticks", &ticks.to_string()])
    }

    fn resume(&self) -> Value {
        self.ok("resume", &["--json"])
    }

    fn files(&self) -> (Vec<u8>, Vec<u8>) {
        (
            fs::read(&self.checkpoint).expect("checkpoint"),
            fs::read(&self.log).expect("log"),
        )
    }

    /// Runs `action`, which must be refused with `name`, and checks that
    /// neither file changed.
    fn refused(&self, action: &str, args: &[&str], name: &str) -> String {
        let before = self.files();
        let output = self.run(action, args);
        let message = stderr(&output);
        assert!(
            !output.status.success() && message.contains(&format!("rt3ctl: {name}: ")),
            "sim session {action} must be refused with {name}: {message}"
        );
        assert_eq!(self.files(), before, "a refused {action} changed a file");
        message
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// `sim boot --months <months> --seed 7 --json` on the fixture: one
/// uninterrupted process.
fn boot_report(home: &Path, save: &Path, months: u32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["sim", "boot", "--save"])
        .arg(save)
        .args(["--months", &months.to_string(), "--seed", "7", "--json"])
        .arg("--path")
        .arg(home)
        .output()
        .expect("run rt3ctl sim boot");
    assert!(output.status.success(), "{}", stderr(&output));
    serde_json::from_slice(&output.stdout).expect("boot JSON")
}

fn month_digest(report: &Value, month: u64) -> Value {
    report["monthly"]
        .as_array()
        .expect("monthly")
        .iter()
        .find(|entry| entry["month"] == month)
        .map(|entry| entry["state_sha256"].clone())
        .expect("month")
}

/// C3: a session checkpointed at several points and resumed by later
/// processes reaches the uninterrupted run's tick, month and digest; an
/// extended horizon is replayed at its tick; the digest records time and the
/// tick of each order.
#[test]
fn a_resumed_session_matches_the_uninterrupted_run() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the session run");
        return;
    };
    let temp = Temp::new("resume");

    // No orders: the resumed session equals `sim boot`'s single process.
    let plain = Pair::in_dir(&temp.path.join("plain"), Some(&home));
    fs::create_dir_all(temp.path.join("plain")).unwrap();
    let start = plain.init(&save, "4");
    assert_eq!(
        (start["tick"].clone(), start["orders"].clone()),
        (json!(0), json!(0))
    );
    let uninterrupted = boot_report(&home, &save, 4);
    assert_eq!(
        start["state_sha256"],
        uninterrupted["start"]["state_sha256"]
    );
    plain.step(45);
    let at_90 = plain.step(45);
    assert_eq!(
        (at_90["tick"].clone(), at_90["month"].clone()),
        (json!(90), json!(3))
    );
    assert_eq!(at_90["state_sha256"], month_digest(&uninterrupted, 3));
    assert_eq!(plain.resume(), at_90);
    let end = plain.step(1000);
    assert_eq!(end["tick"], uninterrupted["end"]["tick"]);
    assert_eq!(end["month"], uninterrupted["end"]["month"]);
    assert_eq!(end["state_sha256"], uninterrupted["end"]["state_sha256"]);
    assert_eq!(end["finished"], true);

    // A two-month session reaches its horizon at tick 60, as `sim boot
    // --months 2` does, and an extension at that tick carries it on.
    let short = boot_report(&home, &save, 2);
    let chunked = Pair::in_dir(&temp.path.join("chunked"), Some(&home));
    fs::create_dir_all(temp.path.join("chunked")).unwrap();
    chunked.init(&save, "2");
    chunked.step(45);
    let stopped = chunked.step(45);
    assert_eq!(stopped["tick"], 60, "the horizon stops the clock");
    assert_eq!(stopped["finished"], true);
    assert_eq!(stopped["state_sha256"], short["end"]["state_sha256"]);
    let message = chunked.refused("set-horizon", &["--months", "2"], "HorizonNotRaised");
    assert!(message.contains("the horizon is 2 months"), "{message}");
    let extended = chunked.ok("set-horizon", &["--months", "4"]);
    assert_eq!(
        (extended["tick"].clone(), extended["orders"].clone()),
        (json!(60), json!(1))
    );
    assert_eq!(extended["finished"], false);
    let line: Value =
        serde_json::from_str(fs::read_to_string(&chunked.log).unwrap().trim_end()).unwrap();
    assert_eq!(
        line,
        json!({
            "seq": 1,
            "at_tick": 60,
            "order": {"set-horizon": {"months": 4}},
            "state_sha256": extended["state_sha256"],
        })
    );
    chunked.step(10);
    let chunked_90 = chunked.step(20);
    assert_eq!(chunked.resume(), chunked_90);

    // The same orders at the same ticks in larger steps reach the same state.
    let whole = Pair::in_dir(&temp.path.join("whole"), Some(&home));
    fs::create_dir_all(temp.path.join("whole")).unwrap();
    whole.init(&save, "2");
    whole.step(60);
    whole.ok("set-horizon", &["--months", "4"]);
    let whole_90 = whole.step(30);
    assert_eq!(whole_90, chunked_90);
    assert_eq!(
        (whole_90["tick"].clone(), whole_90["month"].clone()),
        (json!(90), json!(3))
    );
    assert_ne!(
        whole_90["state_sha256"], at_90["state_sha256"],
        "the boot horizon and the order are part of the state"
    );

    // One more tick is another state.
    let later = whole.step(1);
    assert_eq!(later["tick"], 91);
    assert_ne!(later["state_sha256"], chunked_90["state_sha256"]);

    // The same order at another tick is another state at tick 90.
    let early = Pair::in_dir(&temp.path.join("early"), Some(&home));
    fs::create_dir_all(temp.path.join("early")).unwrap();
    early.init(&save, "2");
    early.step(30);
    early.ok("set-horizon", &["--months", "4"]);
    let early_90 = early.step(60);
    assert_eq!(early_90["tick"], 90);
    assert_ne!(early_90["state_sha256"], chunked_90["state_sha256"]);

    // An unbounded horizon raises a bounded one.
    let unbounded = whole.ok("set-horizon", &["--months", "none"]);
    assert_eq!(unbounded["horizon_months"], Value::Null);
    assert_eq!(unbounded["orders"], 2);
    let message = whole.refused("set-horizon", &["--months", "none"], "HorizonNotRaised");
    assert!(message.contains("the horizon is unbounded"), "{message}");
    assert_eq!(whole.resume(), unbounded);
}

/// Sets `directory`'s mode and reports whether that removed write access. A
/// process that keeps the access (for example as root) cannot inject the
/// fault; the mode is restored and the caller skips.
#[cfg(unix)]
fn restrict(directory: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o555)).expect("chmod");
    let probe = directory.join("probe");
    let blocked = fs::write(&probe, b"").is_err();
    fs::remove_file(&probe).ok();
    if !blocked {
        restore(directory);
        eprintln!("mode 555 does not restrict this process; skipping fault injection");
    }
    blocked
}

#[cfg(unix)]
fn restore(directory: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o755)).expect("chmod");
}

#[cfg(unix)]
fn restore_all(root: &Path) {
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                restore(&entry.path());
            }
        }
    }
}

/// Files in `directory` other than lock files.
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

/// #112 through C3: a checkpoint write that fails after the log committed
/// `SetHorizon` is reported, the other commands refuse until `recover` rolls
/// the checkpoint forward, and the order is applied exactly once.
#[cfg(unix)]
#[test]
fn a_failed_checkpoint_write_is_recovered_without_reapplying() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the checkpoint fault");
        return;
    };
    let temp = Temp::new("checkpoint-fault");
    let checkpoints = temp.path.join("checkpoints");
    fs::create_dir_all(&checkpoints).unwrap();
    let pair = Pair {
        checkpoint: checkpoints.join("session.json"),
        log: temp.path.join("orders.jsonl"),
        home: Some(home),
    };
    pair.init(&save, "2");
    pair.step(60);
    let before = fs::read(&pair.checkpoint).unwrap();

    if !restrict(&checkpoints) {
        return;
    }
    let output = pair.run("set-horizon", &["--months", "4"]);
    restore(&checkpoints);
    let message = stderr(&output);
    assert!(!output.status.success(), "the checkpoint write must fail");
    assert!(
        message.contains("order seq 1 is committed to the log")
            && message.contains("Do not repeat the order")
            && message.contains("sim session recover"),
        "unexpected error: {message}"
    );
    assert_eq!(
        fs::read(&pair.checkpoint).unwrap(),
        before,
        "checkpoint untouched"
    );
    assert_eq!(entries(&checkpoints), ["session.json"], "no temporary file");
    let committed = fs::read_to_string(&pair.log).unwrap();
    assert_eq!(committed.lines().count(), 1, "the order is in the log");
    let line: Value = serde_json::from_str(committed.trim_end()).unwrap();

    // Every other command names the committed order and changes nothing.
    for (action, args) in [
        ("step", &["--ticks", "1"][..]),
        ("set-horizon", &["--months", "5"][..]),
        ("resume", &[][..]),
    ] {
        let message = pair.refused(action, args, "LogMismatch");
        assert!(
            message.contains("1 committed order(s) after the checkpoint (log seq 1 to 1)")
                && message.contains("sim session recover"),
            "{action}: {message}"
        );
    }

    // A committed line that does not replay to its digest is not rolled
    // forward.
    fs::write(
        &pair.log,
        committed.replacen("\"state_sha256\":\"", "\"state_sha256\":\"0", 1),
    )
    .unwrap();
    let message = pair.refused("recover", &[], "LogMismatch");
    assert!(message.contains("log line 1: replayed state"), "{message}");
    fs::write(&pair.log, &committed).unwrap();

    let recovered = pair.ok("recover", &[]);
    assert_eq!(recovered["recovered"], 1);
    assert_eq!(recovered["orders"], 1);
    assert_eq!(recovered["tick"], 60);
    assert_eq!(recovered["state_sha256"], line["state_sha256"]);
    let again = pair.ok("recover", &[]);
    assert_eq!(again["recovered"], 0);
    assert_eq!(again["state_sha256"], line["state_sha256"]);

    // The order was applied once: repeating it raises nothing.
    pair.refused("set-horizon", &["--months", "4"], "HorizonNotRaised");
    let resumed = pair.step(30);
    assert_eq!(
        (resumed["tick"].clone(), resumed["orders"].clone()),
        (json!(90), json!(1))
    );
    assert_eq!(fs::read_to_string(&pair.log).unwrap(), committed);
}

/// #112 through C3: a log write that fails before the rename commits nothing,
/// so the order can be repeated.
#[cfg(unix)]
#[test]
fn a_failed_log_write_commits_nothing() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the log fault");
        return;
    };
    let temp = Temp::new("log-fault");
    let logs = temp.path.join("logs");
    fs::create_dir_all(&logs).unwrap();
    let pair = Pair {
        checkpoint: temp.path.join("session.json"),
        log: logs.join("orders.jsonl"),
        home: Some(home),
    };
    pair.init(&save, "2");
    pair.step(60);
    let before = pair.files();

    if !restrict(&logs) {
        return;
    }
    let output = pair.run("set-horizon", &["--months", "4"]);
    restore(&logs);
    assert!(!output.status.success(), "the log write must fail");
    assert!(
        stderr(&output).contains("the order was not committed and both files are unchanged"),
        "unexpected error: {}",
        stderr(&output)
    );
    assert_eq!(pair.files(), before);
    assert_eq!(entries(&logs), ["orders.jsonl"], "no temporary file");

    let retry = pair.ok("set-horizon", &["--months", "4"]);
    assert_eq!(retry["orders"], 1);
}

/// A changed checkpoint field, log line or save is refused by name, and the
/// refused command overwrites nothing.
#[test]
fn tampered_records_are_refused_by_name() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping tampering refusals");
        return;
    };
    let temp = Temp::new("tamper");
    let own_save = temp.path.join("copy.gms");
    fs::copy(&save, &own_save).unwrap();
    let pair = Pair::in_dir(&temp.path, Some(&home));
    pair.init(&own_save, "2");
    pair.step(60);
    pair.ok("set-horizon", &["--months", "4"]);
    pair.step(15);
    let (checkpoint, log) = pair.files();
    let original: Value = serde_json::from_slice(&checkpoint).unwrap();

    // CheckpointCorrupt: a field that disagrees with the replayed session.
    for (field, value) in [
        ("tick", json!(74)),
        ("month", json!(3)),
        ("horizon_months", json!(5)),
        ("finished", json!(true)),
        ("state_sha256", json!("0".repeat(64))),
    ] {
        let mut edited = original.clone();
        edited[field] = value;
        fs::write(
            &pair.checkpoint,
            serde_json::to_vec_pretty(&edited).unwrap(),
        )
        .unwrap();
        pair.refused("step", &["--ticks", "1"], "CheckpointCorrupt");
    }
    let mut edited = original.clone();
    edited["boot"]["seed"] = json!(8);
    fs::write(
        &pair.checkpoint,
        serde_json::to_vec_pretty(&edited).unwrap(),
    )
    .unwrap();
    pair.refused("resume", &[], "CheckpointCorrupt");
    fs::write(&pair.checkpoint, &checkpoint).unwrap();

    // LogMismatch: a line whose digest, order or tick differs, a cut line, or
    // a log that lost its order.
    let text = String::from_utf8(log.clone()).unwrap();
    for bad in [
        text.replace("\"at_tick\":60", "\"at_tick\":61"),
        text.replace("\"months\":4", "\"months\":5"),
        text.replacen("\"state_sha256\":\"", "\"state_sha256\":\"0", 1),
        text.trim_end().to_string(),
        String::new(),
    ] {
        fs::write(&pair.log, &bad).unwrap();
        pair.refused("step", &["--ticks", "1"], "LogMismatch");
    }
    fs::write(&pair.log, &log).unwrap();

    // MapMismatch: the save changed or is gone.
    let save_bytes = fs::read(&own_save).unwrap();
    let mut changed = save_bytes.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    fs::write(&own_save, &changed).unwrap();
    pair.refused("step", &["--ticks", "1"], "MapMismatch");
    fs::remove_file(&own_save).unwrap();
    pair.refused("resume", &[], "MapMismatch");
    fs::write(&own_save, &save_bytes).unwrap();

    // InstallMissing: an installation without the save's map.
    let empty = temp.path.join("empty-install");
    fs::create_dir_all(&empty).unwrap();
    let elsewhere = Pair {
        checkpoint: pair.checkpoint.clone(),
        log: pair.log.clone(),
        home: Some(empty),
    };
    let message = elsewhere.refused("step", &["--ticks", "1"], "InstallMissing");
    assert!(message.contains("is not in the installation"), "{message}");

    // Untouched, the pair still resumes.
    assert_eq!(pair.resume()["tick"], 75);
}

/// A checkpoint for `save` with no order at tick 0, written by hand; the
/// state digest is a placeholder, because these refusals come before a boot.
fn handmade_checkpoint(save: &Path, save_sha256: &str) -> Value {
    json!({
        "format": "rt3ctl-session-checkpoint",
        "version": 1,
        "session_version": 3,
        "boot": {
            "save": save.to_str().unwrap(),
            "save_sha256": save_sha256,
            "months": 2,
            "seed": 7,
            "stations": [],
            "saved_consist": false,
            "saved_route": false,
        },
        "tick": 0,
        "month": 0,
        "horizon_months": 2,
        "finished": false,
        "orders": 0,
        "log_sha256": hex(&sha256(b"")),
        "state_sha256": "0".repeat(64),
    })
}

/// The refusals that come before any boot, without an installation.
#[test]
fn malformed_pairs_are_refused_before_booting() {
    let temp = Temp::new("malformed");
    let save = temp.path.join("not-a-save.gms");
    fs::write(&save, b"not a save").unwrap();
    let empty = temp.path.join("empty-install");
    fs::create_dir_all(&empty).unwrap();
    let pair = Pair::in_dir(&temp.path, Some(&empty));
    fs::write(&pair.log, b"").unwrap();

    let write = |value: &Value| {
        fs::write(&pair.checkpoint, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    };
    let good = handmade_checkpoint(&save, &hex(&sha256(b"not a save")));

    // CheckpointCorrupt: not JSON, not a checkpoint, a missing or extra
    // field, or a malformed digest.
    fs::write(&pair.checkpoint, b"{ truncated").unwrap();
    pair.refused("step", &["--ticks", "1"], "CheckpointCorrupt");
    let edits: [fn(&mut Value); 6] = [
        |v: &mut Value| v["format"] = json!("rt3ctl-order-checkpoint"),
        |v: &mut Value| {
            v.as_object_mut().unwrap().remove("tick");
        },
        |v: &mut Value| v["extra"] = json!(1),
        |v: &mut Value| v["boot"]["stations"] = json!([[0]]),
        |v: &mut Value| v["log_sha256"] = json!("ABC"),
        |v: &mut Value| v["boot"]["months"] = json!(0),
    ];
    for edit in edits {
        let mut value = good.clone();
        edit(&mut value);
        write(&value);
        pair.refused("resume", &[], "CheckpointCorrupt");
    }

    // CheckpointVersion: another format version or session version, named
    // before any other field is read.
    let mut value = good.clone();
    value["version"] = json!(2);
    value["future"] = json!("field");
    write(&value);
    pair.refused("step", &["--ticks", "1"], "CheckpointVersion");
    let mut value = good.clone();
    value["session_version"] = json!(2);
    write(&value);
    pair.refused("resume", &[], "CheckpointVersion");

    // LogMismatch: the log holds a line the checkpoint does not cover, but
    // not a valid one.
    write(&good);
    fs::write(&pair.log, b"{\"seq\":1}\n").unwrap();
    pair.refused("resume", &[], "LogMismatch");
    fs::write(&pair.log, b"").unwrap();

    // MapMismatch: the save is not the recorded one.
    write(&handmade_checkpoint(&save, &"0".repeat(64)));
    pair.refused("resume", &[], "MapMismatch");

    // InstallMissing: no installation root at all.
    write(&good);
    let rootless = Pair {
        checkpoint: pair.checkpoint.clone(),
        log: pair.log.clone(),
        home: None,
    };
    let message = rootless.refused("step", &["--ticks", "1"], "InstallMissing");
    assert!(message.contains("pass --path or set RT3_HOME"), "{message}");
}

/// `init` never replaces an existing checkpoint or log.
#[test]
fn init_protects_an_existing_session() {
    let temp = Temp::new("init-exists");
    let save = temp.path.join("save.gms");
    fs::write(&save, b"x").unwrap();
    for existing in ["session.json", "orders.jsonl"] {
        let pair = Pair::in_dir(&temp.path, Some(&temp.path));
        fs::write(temp.path.join(existing), b"kept").unwrap();
        let output = pair.run("init", &["--save", save.to_str().unwrap(), "--months", "2"]);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("refusing to replace a session"),
            "{}",
            stderr(&output)
        );
        assert_eq!(fs::read(temp.path.join(existing)).unwrap(), b"kept");
        fs::remove_file(temp.path.join(existing)).unwrap();
        assert_eq!(entries(&temp.path), ["save.gms"]);
    }
}
