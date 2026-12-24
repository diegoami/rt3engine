//! Opening a game with the map's freight (#391): several orders at one tick share the
//! hash of the freight where it is the same, and every line is still checked.
//!
//! It needs the installation (`RT3_HOME`) and skips without it.

use std::fs;
use std::path::{Path, PathBuf};

use engine::session::{Session, SessionOrder};
use rt3_kit::save::sha256;
use rt3ctl::session_cmd::{new_map_session, run, Action, SessionCommand, SessionStore};
use serde_json::Value;

const MAP: &str = "Germantown";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The freight's hash in the session's text, and as it is worked out from nothing.
fn hashes(session: &Session) -> [String; 2] {
    let line = session.state_line();
    let at = line.find(" model ").expect("a game with freight") + " model ".len();
    let fresh = session.freight().expect("freight").digest();
    [line[at..at + 64].to_string(), hex(&fresh)]
}

/// Orders with their ticks: a choice, stations built and taken back, and some that do not
/// touch the freight.
fn orders() -> Vec<(u64, SessionOrder)> {
    let station = |x: f64, z: f64| SessionOrder::BuildTracksideStation {
        at: [x, z],
        heading: 0.0,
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

fn open(files: &Files, home: &Path) -> Result<Session, String> {
    let (checkpoint, log) = (files.checkpoint.clone(), files.log.clone());
    SessionStore::open(checkpoint, log, Some(home.to_path_buf()))
        .map(|opened| opened.session)
        .map_err(|refusal| refusal.to_string())
}

#[test]
fn every_line_is_checked_where_the_freight_is_hashed_once() {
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
        },
    });
    let opened = SessionStore::open(
        files.checkpoint.clone(),
        files.log.clone(),
        Some(home.clone()),
    );
    let mut opened = opened.unwrap_or_else(|refusal| panic!("{refusal}"));
    let (session, store) = (&mut opened.session, &mut opened.store);
    // The same game, whose freight is hashed from nothing at every order.
    let mut alone = new_map_session(&home, MAP, 1_200, 8, true).expect("the game");
    let mut seen = Vec::new();
    for (tick, order) in orders() {
        session.step_ticks(tick - session.tick());
        store.save(session).expect("saved");
        session.apply(order.clone()).expect("applied");
        store.commit(session, &order).expect("kept");
        alone.step_ticks(tick - alone.tick());
        alone.apply(order).expect("applied");
        let [kept, fresh] = hashes(session);
        assert_eq!(kept, fresh, "at tick {tick}");
        assert_eq!(fresh, hashes(&alone)[1], "at tick {tick}");
        seen.push(fresh);
    }
    // The horizon leaves the freight as it was, and a station does not.
    assert_eq!(seen[3], seen[2]);
    assert_ne!(seen[4], seen[3]);
    assert_eq!(seen[6], seen[5]);
    session.step_ticks(25);
    store.save(session).expect("saved");
    alone.step_ticks(25);
    let digest = alone.state_digest();
    assert_eq!(session.state_digest(), digest);
    drop(opened);

    // Opened, it ends as the game that never stopped.
    let again = open(&files, &home).expect("opened");
    assert_eq!((again.tick(), again.state_digest()), (100, digest));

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
    // so that only the replay can tell: each line in turn, those among them whose freight
    // was hashed for another.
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
    assert_eq!(open(&files, &home).expect("opened").state_digest(), digest);
}
