//! The railways the installation's maps start with (#420,
//! `docs/evidence/standing-railways-v1.md`): what is taken over is what the map's records
//! say, and a game on one is saved, resumed, built on, and never undone past its start.
//! Every test skips itself without `RT3_HOME`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use engine::session::{Session, SessionOrder};
use engine::standing::{Count, LeftOut};
use rt3_kit::events::kind::Period;
use rt3ctl::session_cmd::new_map_session;
use rt3ctl::session_cmd::SessionStore;
use serde_json::{json, Value};

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the maps' own railways");
    }
    home
}

fn game(home: &Path, map: &str) -> Session {
    new_map_session(home, map, 1_200, 7, true).expect(map)
}

/// Pieces, double, electric, on bridges, in tunnels; then stations and trains.
fn sizes(count: &Count) -> [usize; 5] {
    let Count {
        pieces,
        double,
        electric,
        bridge,
        tunnel,
        ..
    } = *count;
    [pieces, double, electric, bridge, tunnel]
}

#[test]
fn the_players_railway_is_what_the_map_has() {
    let Some(home) = home() else { return };
    // The name, the sizes, stations and trains, and by how much a place may be off.
    let maps = [
        (
            "Japan Trembles",
            "Honshu Fire",
            [1296, 138, 1296, 158, 155],
            7,
            2,
            0.05,
        ),
        (
            "Poland",
            "Polish National Railway",
            [1666, 204, 0, 69, 0],
            6,
            3,
            0.0,
        ),
        (
            "War Effort",
            "Gateway Eastern",
            [6269, 965, 6269, 210, 394],
            26,
            2,
            0.5,
        ),
        (
            "Rhodes Unfinished",
            "Trans-African Railway",
            [75, 0, 0, 0, 0],
            1,
            0,
            0.0,
        ),
        (
            "Eastern Canada",
            "Northernlights Railroad",
            [36, 36, 0, 0, 0],
            1,
            0,
            0.0,
        ),
    ];
    for (map, name, of, stations, trains, off) in maps {
        let session = game(&home, map);
        let railways = session.railways().expect(map);
        let own = railways.own.as_ref().expect(map);
        assert_eq!(own.name, name);
        assert_eq!(sizes(&own.count()), of, "{map}");
        assert!(railways.moved <= off, "{map}: {}", railways.moved);
        assert_eq!(session.built_stations().len(), stations, "{map}");
        assert_eq!(session.trains().len(), trains, "{map}");
        assert_eq!(session.standing_count(None), own.count(), "{map}");
        // The value of its trains is what each cost.
        let paid: f64 = own.trains.iter().map(|train| train.paid).sum();
        assert_eq!(session.assets().trains, paid, "{map}");
        let mut left = session.not_taken_over();
        left.remove(&LeftOut::LaidOver);
        match map {
            "War Effort" => assert_eq!(left, [(LeftOut::TrainWithoutStops, 2)].into()),
            _ => assert!(left.is_empty(), "{map}: {left:?}"),
        }
    }
}

#[test]
fn the_railways_of_others_are_kept_apart() {
    let Some(home) = home() else { return };
    let session = game(&home, "East Coast, USA");
    let railways = session.railways().expect("two stand");
    assert!(railways.own.is_none() && session.network().paths().is_empty());
    let names: Vec<(&str, usize)> = (railways.others.iter())
        .map(|one| (one.name.as_str(), one.count().pieces))
        .collect();
    assert_eq!(
        names,
        [("Atlantic & Southern", 312), ("Roanoke Railroad", 243)]
    );
    // A map where nothing stands says nothing.
    assert!(game(&home, "Italy").railways().is_none());
}

#[test]
fn a_standing_railway_runs_from_the_first_day() {
    let Some(home) = home() else { return };
    let mut session = game(&home, "Poland");
    for _ in 0..720 {
        while let Some(event) = session.asked().map(|asked| asked.event.id) {
            let order = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(order).expect("an answer");
        }
        session.step();
    }
    assert!(session.hauled(None, Period::LifeToDate) > Some(0.0));
    assert!(session.player().revenue > 0.0);
}

/// A pair in a directory of its own, driven by the command.
struct Pair {
    home: PathBuf,
    dir: PathBuf,
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Pair {
    fn output(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
            .args(["sim", "session"])
            .args(args)
            .arg("--checkpoint")
            .arg(self.dir.join("session.json"))
            .arg("--log")
            .arg(self.dir.join("orders.jsonl"))
            .arg("--path")
            .arg(&self.home)
            .output()
            .expect("run rt3ctl")
    }

    fn run(&self, args: &[&str]) -> Value {
        let output = self.output(args);
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "{args:?}: {said}");
        let text = String::from_utf8(output.stdout).expect("text");
        serde_json::from_str(text.lines().last().expect("a report")).expect("JSON")
    }

    fn order(&self, order: Value) {
        self.run(&["order", "--order", &order.to_string()]);
    }

    fn open(&self) -> Session {
        let files = ["session.json", "orders.jsonl"].map(|name| self.dir.join(name));
        let [checkpoint, log] = files;
        SessionStore::open(checkpoint, log, Some(self.home.clone()))
            .map_err(|refusal| refusal.to_string())
            .expect("the pair opens")
            .session
    }
}

#[test]
fn a_game_on_one_is_kept_rerouted_and_never_undone_past_its_start() {
    let Some(home) = home() else { return };
    let dir = std::env::temp_dir().join(format!("rt3ctl-standing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let pair = Pair { home, dir };
    let began = pair.run(&[
        "init",
        "--map",
        "Japan Trembles",
        "--months",
        "500",
        "--seed",
        "7",
        "--costs",
    ]);
    // The report names what is taken over, whose the rest is, and what differs.
    let railway = &began["railway"];
    assert_eq!(railway["taken_over"]["pieces"], 1296);
    assert_eq!(railway["of_others"][0]["company"], "Niigata Blue");
    assert_eq!(
        railway["not_as_on_the_map"]["places-laid-over-each-other"],
        10
    );
    let checkpoint = fs::read_to_string(pair.dir.join("session.json")).expect("a checkpoint");
    let checkpoint: Value = serde_json::from_str(&checkpoint).expect("JSON");
    assert_eq!(checkpoint["boot"]["standing"], 1);

    let undo = json!("remove-last-build").to_string();
    assert!(!pair.output(&["order", "--order", &undo]).status.success());
    assert!(pair.open().orders().is_empty());
    let while_asked = |pair: &Pair| {
        while let Some(event) = pair.open().asked().map(|asked| asked.event.id) {
            pair.order(json!({"answer-choice": {"answer": 1, "event": event}}));
        }
    };
    while_asked(&pair);
    let ids: Vec<usize> = pair
        .open()
        .built_stations()
        .iter()
        .map(|one| one.id)
        .collect();
    let stops = [ids[0], ids[5]];
    pair.order(json!({"assign-schedule": {"train": 1, "stops": stops, "dwell_ticks": 5}}));
    pair.run(&["step", "--ticks", "60"]);
    while_asked(&pair);
    pair.order(json!({"retire-train": {"train": 2}}));
    let session = pair.open();
    assert_eq!(session.trains().len(), 1);
    assert_eq!(session.network().paths().len(), 5);
    let resumed = pair.run(&["resume", "--json"]);
    let digest: String = (session.state_digest().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(resumed["state_sha256"], digest);
}
