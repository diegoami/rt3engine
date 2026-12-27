//! Opening a game with the map's freight (#391): it ends as the game that never stopped,
//! and every line of its log is checked, also where many orders are at one tick.
//!
//! It needs the installation (`RT3_HOME`) and skips without it.

use std::fs;
use std::path::{Path, PathBuf};

use engine::session::SessionOrder;
use rt3_kit::save::sha256;
use rt3ctl::session_cmd::{
    new_map_session, run, Action, Choice, Opened, Progress, Refusal, SessionCommand, SessionStore,
    WorkedOut,
};
use serde_json::Value;

const MAP: &str = "Germantown";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Orders with their ticks: a choice, stations built and taken back, and some that do not
/// touch the freight.
fn orders() -> Vec<(u64, SessionOrder)> {
    let station = |x: f64, z: f64| SessionOrder::BuildTracksideStation {
        at: [x, z],
        heading: 0.0,
        size: Default::default(),
    };
    let horizon = |months| SessionOrder::SetHorizon {
        months: Some(months),
    };
    let first = SessionOrder::AnswerChoice {
        event: 10,
        answer: 1,
    };
    vec![
        (0, first),
        (0, station(27_399.0, 35_003.0)),
        (0, SessionOrder::RemoveLastBuild),
        (0, horizon(1_201)),
        (0, station(26_745.0, 40_604.0)),
        (40, horizon(1_202)),
        (40, horizon(1_203)),
        (40, SessionOrder::RemoveLastBuild),
        (75, horizon(1_204)),
    ]
}

struct Files {
    dir: PathBuf,
    checkpoint: PathBuf,
    log: PathBuf,
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The tick and the digest the pair opens to.
fn open(files: &Files, home: &Path) -> Result<(u64, [u8; 32]), String> {
    let root = || Some(home.to_path_buf());
    let pair = || (files.checkpoint.clone(), files.log.clone());
    let (checkpoint, log) = pair();
    let at_once = told(SessionStore::open(checkpoint, log, root()));
    // Worked out first and kept then, as the window does it: on one core and on all.
    for one_core in [true, false] {
        let progress = Progress::default();
        progress.keep_to_one_core(one_core);
        let (checkpoint, log) = pair();
        let worked = WorkedOut::of(checkpoint, log, root(), Choice::default(), &progress);
        assert_eq!(told(worked.and_then(WorkedOut::keep)), at_once);
    }
    at_once
}

fn told(opened: Result<Opened, Refusal>) -> Result<(u64, [u8; 32]), String> {
    let opened = opened.map_err(|refusal| refusal.to_string())?;
    Ok((opened.session.tick(), opened.session.state_digest()))
}

/// A game nobody waits for any more is given up, and the pair is as it was.
fn is_let_go(files: &Files, home: &Path) {
    let progress = Progress::default();
    progress.stop();
    let (checkpoint, log) = (files.checkpoint.clone(), files.log.clone());
    let (root, run) = (Some(home.to_path_buf()), Choice::default());
    let worked = WorkedOut::of(checkpoint, log, root, run, &progress);
    assert!(worked.is_err_and(|why| why.to_string().contains("nobody waits")));
}

#[test]
fn every_line_of_a_game_with_freight_is_checked() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game with freight");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3-open-freight-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let files = Files {
        checkpoint: dir.join("game.json"),
        log: dir.join("game.orders.jsonl"),
        dir,
    };
    let _ = run(SessionCommand {
        checkpoint: files.checkpoint.clone(),
        log: files.log.clone(),
        path: Some(home.clone()),
        json: false,
        action: Action::InitMap {
            map: MAP.to_string(),
            months: 1_200,
            seed: 8,
            costs: true,
            computer_players: 0,
        },
    });
    let opened = SessionStore::open(
        files.checkpoint.clone(),
        files.log.clone(),
        Some(home.clone()),
    );
    let mut opened = opened.unwrap_or_else(|refusal| panic!("{refusal}"));
    let (session, store) = (&mut opened.session, &mut opened.store);
    // The same game, which is not kept.
    let mut alone = new_map_session(&home, MAP, 1_200, 8, true).expect("the game");
    for (tick, order) in orders() {
        session.step_ticks(tick - session.tick());
        store.save(session).expect("saved");
        session.apply(order.clone()).expect("applied");
        store.commit(session, &order).expect("kept");
        alone.step_ticks(tick - alone.tick());
        alone.apply(order).expect("applied");
        assert_eq!(
            session.state_digest(),
            alone.state_digest(),
            "at tick {tick}"
        );
    }
    session.step_ticks(25);
    store.save(session).expect("saved");
    alone.step_ticks(25);
    let digest = alone.state_digest();
    assert_eq!(session.state_digest(), digest);
    drop(opened);
    is_let_go(&files, &home);

    // Opened, it ends as the game that never stopped.
    assert_eq!(open(&files, &home), Ok((100, digest)));

    let checkpoint = fs::read_to_string(&files.checkpoint).expect("the checkpoint");
    let log = fs::read_to_string(&files.log).expect("the log");
    let recorded: Value = serde_json::from_str(&checkpoint).expect("JSON");
    let hash = |log: &str| hex(&sha256(log.as_bytes()));
    let refused = |log: &str, checkpoint: &str, reason: &str| {
        fs::write(&files.log, log).expect("the log");
        fs::write(&files.checkpoint, checkpoint).expect("the checkpoint");
        let refusal = open(&files, &home).expect_err("refused");
        assert!(refusal.contains(reason), "{refusal}\nnot: {reason}");
    };
    // A changed line, by its bytes; then with the checkpoint's hash of the log set right,
    // so that only the replay can tell: each line in turn.
    let lines: Vec<&str> = log.lines().collect();
    for (number, line) in lines.iter().enumerate().skip(1) {
        let value: Value = serde_json::from_str(line).expect("JSON");
        let own = value["state_sha256"].as_str().expect("a digest");
        let changed = log.replace(own, &"0".repeat(64));
        assert_ne!(changed, log);
        if number == 1 {
            let reason = "do not match the checkpoint's log_sha256";
            refused(&changed, &checkpoint, reason);
        }
        let bound = checkpoint.replace(&hash(&log), &hash(&changed));
        let reason = format!(
            "its boot inputs do not reproduce the log it covers: log line {number}: \
             replayed state {own} does not match the recorded {}",
            "0".repeat(64)
        );
        refused(&changed, &bound, &reason);
    }
    // A changed order.
    let changed = log.replace("\"months\":1203", "\"months\":1209");
    assert_ne!(changed, log);
    let bound = checkpoint.replace(&hash(&log), &hash(&changed));
    refused(&changed, &bound, "log line 7: replayed state");
    // A changed checkpoint.
    let own = recorded["state_sha256"].as_str().expect("a digest");
    let reason = format!("has state_sha256 {own}, not the recorded");
    refused(&log, &checkpoint.replace(own, &"0".repeat(64)), &reason);
    // As it was, it opens.
    fs::write(&files.log, &log).expect("the log");
    fs::write(&files.checkpoint, &checkpoint).expect("the checkpoint");
    assert_eq!(open(&files, &home), Ok((100, digest)));
}
