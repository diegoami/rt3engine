//! The railways the installation's maps start with (#420,
//! `docs/evidence/standing-railways-v1.md`): what is taken over is what the map's records
//! say, and a game on one is saved, resumed, built on, and never undone past its start.
//! Every test skips itself without `RT3_HOME`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use engine::session::{Session, SessionOrder};
use engine::standing::{Count, LeftOut};
use rt3_kit::companies::Line;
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

/// What was paid for each piece of the maps' own railways adds up to what their ledgers
/// have of track, and of stations likewise: what is taken down leaves with its own price.
#[test]
fn the_pieces_were_paid_what_the_ledger_has() {
    let Some(home) = home() else { return };
    for (map, track, stations) in [
        ("Poland", 4_909_187, 1_100_000),
        ("Japan Trembles", 11_035_386, 1_980_000),
    ] {
        let bytes = fs::read(home.join("maps").join(format!("{map}.gmp"))).expect("the map");
        let stands = rt3_kit::standing::read(&bytes).expect("it reads");
        let own = |owner: u32| Some(owner) == stands.player;
        let pieces = stands.pieces.iter();
        let pieces = pieces.filter(|one| own(one.state.owner.into()));
        assert_eq!(pieces.map(|one| one.state.paid).sum::<i32>(), track);
        let buildings = stands.stations.iter().filter(|one| own(one.owner));
        assert_eq!(buildings.map(|one| one.paid).sum::<f64>() as i32, stations);
        let assets = game(&home, map).assets();
        assert_eq!(
            (assets.track as i32, assets.stations as i32),
            (track, stations)
        );
    }
}

/// The maps' railways are taken down line by line and station by station, in an order drawn
/// at random, while the trains run: what is left hangs together, the books follow, and the
/// orders replay to the same.
#[test]
fn a_railway_goes_line_by_line_until_nothing_is_left() {
    use engine::session::{SessionOrder, TakeDown};
    let Some(home) = home() else { return };
    for (map, rounds) in [
        ("Poland", 40),
        ("Japan Trembles", 30),
        ("Greenland Growing", 12),
    ] {
        let boot = game(&home, map);
        let mut session = boot.clone();
        let mut last: u64 = 425;
        let mut draw = |count: usize| {
            last = last.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (last >> 33) as usize % count
        };
        let trains = session.trains().len();
        let mut taken = 0;
        for _ in 0..rounds {
            while let Some(event) = session.asked().map(|asked| asked.event.id) {
                let answer = SessionOrder::AnswerChoice { event, answer: 1 };
                session.apply(answer).expect("an answer");
            }
            session.step_ticks(3);
            let pieces = session.pieces();
            let held = session.pieces_held(&pieces);
            let what = if draw(4) == 0 || pieces.count() == 0 {
                let services = session.services().into_iter().map(TakeDown::Service);
                let stations = session.built_stations().iter();
                let all: Vec<TakeDown> = stations
                    .map(|one| TakeDown::Station(one.id))
                    .chain(services)
                    .collect();
                if all.is_empty() {
                    break;
                }
                all[draw(all.len())].clone()
            } else {
                let first = draw(pieces.count());
                let line = pieces.line_through(first, |piece| held.contains_key(&piece));
                TakeDown::Track(pieces.stretches(&line))
            };
            let before = (session.assets(), session.standing_count(None).pieces);
            let Ok(said) = session.check_take_down(&what) else {
                continue;
            };
            session.apply(what.order()).expect("as it was checked");
            taken += said.pieces;
            let after = session.assets();
            assert_eq!(session.standing_count(None).pieces, before.1 - said.pieces);
            assert_eq!(session.pieces().count(), before.1 - said.pieces);
            let gone = before.0.track + before.0.stations - after.track - after.stations;
            assert!((gone - said.written_off).abs() < 0.01, "{map}");
            assert!(gone > 0.0 && after.track >= 0.0 && after.stations > -1e-6);
            assert_eq!(session.trains().len(), trains, "{map}: no train is lost");
            // Every free end is an end of one line, and nothing is without a line.
            let ends = session.network().all_free_ends();
            assert!(!ends.is_empty() || session.pieces().count() == 0);
            for train in session.trains() {
                assert_eq!(train.trip.is_some(), train.route.is_some());
            }
        }
        assert!(taken > 300, "{map}: {taken} pieces");
        let again = Session::replay(boot, session.orders(), session.tick()).expect("it replays");
        assert_eq!(again.state_digest(), session.state_digest(), "{map}");
        assert_eq!(again.network(), session.network());
    }
}

/// One map of all forbids the bulldozer (`+0x4adf` of its scenario record).
#[test]
fn war_effort_alone_forbids_to_take_anything_down() {
    use engine::session::{TakeDown, TakeDownRefusal};
    let Some(home) = home() else { return };
    let maps = fs::read_dir(home.join("maps")).expect("the maps");
    let maps = maps.map(|entry| entry.expect("an entry").path());
    let maps = maps.filter(|path| path.extension().is_some_and(|end| end == "gmp"));
    let barred: Vec<String> = maps
        .filter(|path| {
            let start = rt3_kit::money::read(&fs::read(path).expect("a map"));
            start.is_some_and(|start| start.bars.bulldozer)
        })
        .map(|path| {
            path.file_stem()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(barred, ["War Effort"]);
    let session = game(&home, "War Effort");
    let station = TakeDown::Station(session.built_stations()[0].id);
    let refused = session.check_take_down(&station);
    assert_eq!(refused, Err(TakeDownRefusal::Barred));
}

/// A pair with orders that take something down is kept and opened again, and what the
/// command refuses it names.
#[test]
fn what_was_taken_down_stays_down_in_the_pair() {
    let Some(home) = home() else { return };
    let dir = std::env::temp_dir().join(format!("rt3ctl-takedown-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let pair = Pair { home, dir };
    let began = [
        "init", "--map", "Poland", "--months", "500", "--seed", "7", "--costs",
    ];
    pair.run(&began);
    pair.run(&["step", "--ticks", "20"]);
    let order = |order: Value| pair.output(&["order", "--order", &order.to_string()]);
    // The end of a line that no train needs.
    pair.order(json!({"take-down-track": {"stretches": [[0, 0, 11]]}}));
    pair.order(json!({"take-down-service": {"building": pair.open().services()[0]}}));
    let far = order(json!({"take-down-track": {"stretches": [[0, 0, 100_000]]}}));
    let said = String::from_utf8_lossy(&far.stderr).into_owned();
    assert!(
        !far.status.success() && said.contains("TakeDownRefused"),
        "{said}"
    );
    let undo = order(json!({"remove-last-build": {}}));
    assert!(!undo.status.success());
    pair.run(&["step", "--ticks", "400"]);
    let session = pair.open();
    assert_eq!(session.standing_count(None).pieces, 1_666 - 12);
    assert_eq!(session.services().len(), 7);
    let digest: String = (session.state_digest().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let resumed = pair.run(&["resume", "--json"]);
    assert_eq!(resumed["state_sha256"], digest);
}

/// The map's first event names the player's company by its number, which is 2: it gives
/// 300 pieces of track that may be laid, where a company begins with 50 (#429).
#[test]
fn an_event_for_the_players_company_by_its_number_reaches_it() {
    let Some(home) = home() else { return };
    let mut session = game(&home, "Japan Trembles");
    while session.month() < 1 {
        session.step();
    }
    assert_eq!(session.track_left(), Some(300));
}

/// *Poland*'s company has seven years of books on the map. The original turns them over
/// three times before the game, so its second year's overhead is of 1993 alone: $1,000 as
/// there, and not of the $6,000,000 it once was given.
#[test]
fn polands_past_does_not_raise_its_overhead() {
    let Some(home) = home() else { return };
    let mut game = game(&home, "Poland");
    let books = game.books().expect("books");
    let years = [1, 2, 3, 4, 5].map(|ago| books.line(Line::MiscRevenue, ago));
    let was = [0.0, 0.0, 400_000.0, 0.0, 6_000_000.0];
    assert_eq!(years, was.map(Some));
    assert_eq!((books.founded_year, books.yearly_overhead), (1993, 208_065));
    while game.month() < 12 {
        game.step();
        if let Some(event) = game.asked().map(|asked| asked.event.id) {
            let answer = SessionOrder::AnswerChoice { event, answer: 1 };
            game.apply(answer).expect("answered");
        }
    }
    let books = game.books().expect("books");
    assert_eq!(books.yearly_overhead, 1_000);
    // To the dollar what the original's company paid in 1993.
    let paid = [
        (Line::TrackMaintenance, -225_004.0),
        (Line::StationMaintenance, -50_417.0),
        (Line::Overhead, -190_726.0),
    ];
    for (line, theirs) in paid {
        let ours = books.line(line, 1).expect("a year");
        assert!((ours - theirs).abs() < 1.0, "{ours} for {theirs}");
    }
}
