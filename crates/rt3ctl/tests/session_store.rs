//! `SessionStore` (#197): a session pair open for play, as the window host
//! holds it. The pair it writes is the CLI's: `sim session resume` reads it
//! back to the same tick, orders and digest, and the refusals are the CLI's.
//!
//! The runs need the installation (`RT3_HOME`) and the fixture save
//! (`RT3_TRACK_SAVE`) and skip without them, as `sim_session.rs` does.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::session::SessionOrder;
use rt3_kit::save::sha256;
use rt3ctl::session_cmd::SessionStore;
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
            "rt3-store-{}-{}-{tag}",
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
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn session_cli(home: &Path, checkpoint: &Path, log: &Path, action: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["sim", "session", action, "--checkpoint"])
        .arg(checkpoint)
        .arg("--log")
        .arg(log)
        .args(args)
        .arg("--path")
        .arg(home)
        .env_remove("RT3_HOME")
        .output()
        .expect("run rt3ctl sim session")
}

fn report(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("JSON report")
}

/// A pair booted from the fixture save by the CLI, under a temp directory
/// that is not inside the installation.
fn booted(home: &Path, save: &Path, temp: &Temp) -> (PathBuf, PathBuf) {
    let checkpoint = temp.path.join("session.json");
    let log = temp.path.join("orders.jsonl");
    report(session_cli(
        home,
        &checkpoint,
        &log,
        "init",
        &[
            "--save",
            save.to_str().expect("UTF-8"),
            "--months",
            "4",
            "--seed",
            "7",
        ],
    ));
    (checkpoint, log)
}

/// What a store writes is a pair the CLI resumes: the same tick, order count
/// and digest the live session has, and a store reopened over it starts
/// there.
#[test]
fn what_the_store_writes_the_cli_resumes() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the store run");
        return;
    };
    let temp = Temp::new("roundtrip");
    let (checkpoint, log) = booted(&home, &save, &temp);

    let opened =
        SessionStore::open(checkpoint.clone(), log.clone(), Some(home.clone())).expect("open");
    let (mut store, mut session) = (opened.store, opened.session);
    assert_eq!((session.tick(), session.orders().len()), (0, 0));
    assert!(!opened.track.records.is_empty(), "the save's track");

    // Time, then an order at that time: save before applying it.
    session.step_ticks(12);
    store.save(&session).expect("save at tick 12");
    let order = SessionOrder::SetHorizon { months: Some(6) };
    session.apply(order.clone()).expect("raises the horizon");
    store.commit(&session, &order).expect("commit");
    // A second order at the same tick is appended against the checkpoint the
    // first commit wrote, not the one before it.
    let written = hex(&sha256(&fs::read(&checkpoint).unwrap()));
    let order = SessionOrder::SetHorizon { months: Some(8) };
    session.apply(order.clone()).expect("raises it again");
    store.commit(&session, &order).expect("second commit");
    let log_text = fs::read_to_string(&log).unwrap();
    let last: Value = serde_json::from_str(log_text.lines().last().unwrap()).unwrap();
    assert_eq!(last["checkpoint_sha256"], written);
    assert_eq!(
        (last["seq"].clone(), last["at_tick"].clone()),
        (2.into(), 12.into())
    );
    session.step_ticks(5);
    store.save(&session).expect("save at tick 17");
    drop(store);

    let resumed = report(session_cli(&home, &checkpoint, &log, "resume", &["--json"]));
    assert_eq!(resumed["tick"], 17);
    assert_eq!(resumed["orders"], 2);
    assert_eq!(resumed["state_sha256"], hex(&session.state_digest()));

    let again = SessionStore::open(checkpoint, log, Some(home)).expect("reopen");
    assert_eq!(again.session.state_digest(), session.state_digest());
    assert_eq!(again.session.orders(), session.orders());
}

/// An order applied at a tick the checkpoint does not record is refused and
/// nothing is written: its line would not be appended against a checkpoint at
/// its own tick, and `recover` could not roll it forward.
#[test]
fn an_order_without_a_saved_tick_writes_nothing() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the store run");
        return;
    };
    let temp = Temp::new("unsaved");
    let (checkpoint, log) = booted(&home, &save, &temp);
    let before = (fs::read(&checkpoint).unwrap(), fs::read(&log).unwrap());

    let opened = SessionStore::open(checkpoint.clone(), log.clone(), Some(home)).expect("open");
    let (mut store, mut session) = (opened.store, opened.session);
    session.step_ticks(3);
    let order = SessionOrder::SetHorizon { months: Some(6) };
    session.apply(order.clone()).expect("applies");
    let refusal = store.commit(&session, &order).expect_err("tick not saved");
    assert!(
        refusal.to_string().contains("save the session"),
        "{refusal}"
    );
    assert_eq!(
        (fs::read(&checkpoint).unwrap(), fs::read(&log).unwrap()),
        before
    );
}

/// A pair is open once: while a store holds it, another open, and the CLI,
/// are refused by the lock.
#[test]
fn an_open_store_holds_the_pair() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the store run");
        return;
    };
    let temp = Temp::new("locked");
    let (checkpoint, log) = booted(&home, &save, &temp);
    let opened =
        SessionStore::open(checkpoint.clone(), log.clone(), Some(home.clone())).expect("open");

    let second = SessionStore::open(checkpoint.clone(), log.clone(), Some(home.clone()));
    assert!(
        second.is_err(),
        "a second open is refused while one holds the pair"
    );
    let cli = session_cli(&home, &checkpoint, &log, "step", &["--ticks", "1"]);
    assert!(!cli.status.success(), "the CLI is refused too");

    drop(opened);
    SessionStore::open(checkpoint, log, Some(home)).expect("free again after the drop");
}

/// The pair the store refuses to open is the CLI's refusal: inside the
/// installation. Needs no install-backed boot.
#[test]
fn a_pair_inside_the_installation_is_refused() {
    let temp = Temp::new("inside");
    let home = temp.path.join("installation");
    fs::create_dir_all(&home).unwrap();
    let refusal = SessionStore::open(
        home.join("session.json"),
        home.join("orders.jsonl"),
        Some(home),
    )
    .err()
    .expect("refused");
    assert!(
        refusal.to_string().contains("inside the installation root"),
        "{refusal}"
    );
}

/// A write that fails stops the store: the files may no longer be what it
/// last wrote, and a later checkpoint over a log it does not know would
/// disagree with it. The failure is the CLI's, and the session is untouched
/// by the caller's choice (the host applies to a copy first).
#[test]
fn a_failed_write_stops_the_store() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the store run");
        return;
    };
    let temp = Temp::new("stopped");
    let (checkpoint, log) = booted(&home, &save, &temp);
    let opened = SessionStore::open(checkpoint.clone(), log.clone(), Some(home)).expect("open");
    let (mut store, mut session) = (opened.store, opened.session);

    // The log's place becomes a directory: replacing it fails.
    fs::remove_file(&log).unwrap();
    fs::create_dir(&log).unwrap();
    let order = SessionOrder::SetHorizon { months: Some(6) };
    session.apply(order.clone()).expect("applies");
    let refusal = store
        .commit(&session, &order)
        .expect_err("the log cannot be replaced");
    assert!(refusal.to_string().contains("not committed"), "{refusal}");

    session.step_ticks(2);
    let stopped = store.save(&session).expect_err("stopped");
    assert!(
        stopped.to_string().contains("nothing more is written"),
        "{stopped}"
    );
    let again = store.commit(&session, &order).expect_err("stopped");
    assert!(
        again.to_string().contains("nothing more is written"),
        "{again}"
    );
}
