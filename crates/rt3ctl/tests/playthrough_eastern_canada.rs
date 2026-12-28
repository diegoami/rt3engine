//! *Eastern Canada*, judged by its own rules (#374): Montreal joined by track
//! to five cities, order by order through the session pair. The run needs the
//! installation (`RT3_HOME`) and skips without it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use engine::laying::{BridgeChoice, Laying};
use engine::rules::Verdict;
use engine::session::Session;
use rt3_kit::events::kind::Medal;
use rt3ctl::session_cmd::{route_order_for, SessionStore};
use serde_json::{json, Value};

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
    fn new(home: &Path, tag: &str) -> Pair {
        let dir = std::env::temp_dir().join(format!("rt3ctl-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        Pair {
            home: home.to_path_buf(),
            dir,
        }
    }

    fn files(&self) -> [PathBuf; 2] {
        ["session.json", "orders.jsonl"].map(|name| self.dir.join(name))
    }

    fn output(&self, args: &[&str]) -> Output {
        let [checkpoint, log] = self.files();
        Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
            .args(["sim", "session"])
            .args(args)
            .arg("--checkpoint")
            .arg(checkpoint)
            .arg("--log")
            .arg(log)
            .arg("--path")
            .arg(&self.home)
            .output()
            .expect("run rt3ctl")
    }

    /// The command's report.
    fn run(&self, args: &[&str]) -> Value {
        let output = self.output(args);
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "{args:?}: {said}");
        let text = String::from_utf8(output.stdout).expect("text");
        serde_json::from_str(text.lines().last().expect("a report")).expect("JSON")
    }

    /// Gives the first answer to all that is asked.
    fn settle(&self) {
        while let Some(event) = self.open().asked().map(|asked| asked.event.id) {
            let answer = json!({"answer-choice": {"answer": 1, "event": event}});
            self.run(&["order", "--order", &answer.to_string()]);
        }
    }

    /// Steps so many ticks, with the first answer to whatever the map asks on the
    /// way: a step stops there, and says so.
    fn step(&self, ticks: u64) -> Value {
        let end = self.open().tick() + ticks;
        loop {
            let left = end - self.open().tick();
            let stood = self.run(&["step", "--ticks", &left.to_string()]);
            let Some(asked) = stood.get("asked") else {
                assert_eq!(stood["tick"], end);
                return stood;
            };
            let answer = json!({"answer-choice": {"answer": 1, "event": asked["event"]}});
            self.run(&["order", "--order", &answer.to_string()]);
        }
    }

    fn open(&self) -> Session {
        let [checkpoint, log] = self.files();
        SessionStore::open(checkpoint, log, Some(self.home.clone()))
            .map_err(|refusal| refusal.to_string())
            .expect("the pair opens")
            .session
    }
}

/// Takes the rules out of a new game's boot that came together with shared track (#711).
fn before_shared_track(boot: &mut serde_json::Map<String, Value>) {
    for rule in ["shared_track", "city_bonus", "weather"] {
        boot.remove(rule);
    }
}

/// Makes a new game's boot one of the version before the towns changed (#494). It had the
/// trains' second rules: their upkeep came with the month (#567). It had no level of
/// difficulty (#577).
fn before_towns(boot: &mut serde_json::Map<String, Value>) -> Option<Value> {
    if let Some(trains) = boot.get_mut("trains") {
        if *trains == json!(engine::session::TRAINS_VERSION) {
            *trains = json!(2);
        }
    }
    boot.remove("level");
    // It let the player begin anywhere, whatever the map bars.
    boot.remove("build_bars");
    // Its track ran through the buildings it drew.
    boot.remove("obstacles");
    before_shared_track(boot);
    // And what stood upgraded on its map did not.
    boot.remove("map_upgrades");
    // Its towns were drawn by the engine's own generator (#616).
    boot.remove("opening");
    // Its map's rules looked at once at what was placed (#576).
    if let Some(rules) = boot.get_mut("rules") {
        if *rules == json!(engine::session::RULES_VERSION) {
            *rules = json!(9);
        }
    }
    // Its events destroyed what was a rival's alone (#585).
    if let Some(events) = boot.get_mut("events") {
        if *events == json!(engine::effects::EVENTS_VERSION) {
            *events = json!(1);
        }
    }
    // Water was a height of 0 to it (#613).
    if let Some(bridges) = boot.get_mut("bridges") {
        *bridges = json!(1);
    }
    // Stations served its trains.
    boot.remove("services");
    // Its prices were held until somebody looked.
    if let Some(freight) = boot.get_mut("freight") {
        *freight = json!(1);
    }
    boot.remove("towns")
}

/// Gives a game the first rules of money, as it was made with if it has any: by them the
/// player's own company went on however badly it did.
fn with_the_first_money(boot: &mut serde_json::Map<String, Value>) {
    if boot.contains_key("money") {
        boot.insert("money".to_string(), json!(1));
    }
}

/// The nearest point to a city, on a grid of 23 units, where a station with its
/// own track may stand.
fn site(session: &Session, city: &str) -> [f64; 2] {
    let places = session.places();
    let centre = places.iter().find(|p| p.name == city).expect("a city").at;
    let mut points: Vec<[f64; 2]> = (-20_i32..=20)
        .flat_map(|dx| (-20_i32..=20).map(move |dz| (dx, dz)))
        .map(|(dx, dz)| {
            [
                centre[0] + 23.0 * f64::from(dx),
                centre[1] + 23.0 * f64::from(dz),
            ]
        })
        .collect();
    points.sort_by(|a, b| {
        let away = |point: &[f64; 2]| engine::track::distance(*point, centre);
        away(a).total_cmp(&away(b))
    });
    points
        .into_iter()
        .find(|at| session.check_trackside_station(*at, 0.0).is_ok())
        .unwrap_or_else(|| panic!("a site near {city}"))
}

#[test]
fn eastern_canada_is_won_by_track_between_its_cities() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the Eastern Canada playthrough");
        return;
    };
    let pair = Pair::new(&home, "eastern-canada");
    let started = pair.run(&["init", "--map", "Eastern Canada", "--months", "400"]);
    assert_eq!(started["date"], "January 1893");
    assert_eq!(started["outcome"], "pending");
    assert_eq!(started["not_judged"], json!([]), "all of it can be judged");
    let checkpoint = fs::read_to_string(&pair.files()[0]).expect("the checkpoint");
    let boot: Value = serde_json::from_str(&checkpoint).expect("JSON");
    assert_eq!(boot["boot"]["rules"], engine::session::RULES_VERSION);
    assert_eq!(boot["boot"]["events"], engine::effects::EVENTS_VERSION);
    assert_eq!(boot["boot"]["industry"], 1);
    assert_eq!(boot["boot"]["territories"], 1);
    assert_eq!(boot["boot"]["freight"], engine::carriage::FREIGHT_VERSION);
    assert_eq!(boot["boot"]["bridges"], engine::bridge::BRIDGES_VERSION);
    assert_eq!(boot["boot"]["market"], 1);
    assert_eq!(boot["boot"]["trains"], engine::session::TRAINS_VERSION);
    assert_eq!(boot["boot"]["standing"], 1);
    // The company starts with its station in Montreal and 36 pieces of track.
    assert_eq!(started["railway"]["taken_over"]["pieces"], 36);
    assert_eq!(pair.open().built_stations()[0].serves, ["Montreal"]);

    // Each other city with the number of the station it is joined to.
    let cities = [
        ("Ottawa", 1),
        ("Toronto", 2),
        ("Detroit", 3),
        ("Quebec", 1),
        ("Boston", 1),
    ];
    for (index, (city, onto)) in cities.into_iter().enumerate() {
        let session = pair.open();
        let gold = session.standing(Verdict::Won(Medal::Gold));
        let joined = gold.iter().filter(|s| s.holds == Some(true)).count();
        assert_eq!(joined, index + 1, "the date, and a city a line");
        let at = site(&session, city);
        let order = json!({"build-trackside-station": {"at": at, "heading": 0.0}});
        let built = pair.run(&["order", "--order", &order.to_string()]);
        assert_eq!(built["outcome"], "pending");
        let (from, to) = (onto.to_string(), (index + 2).to_string());
        let laid = pair.run(&["route", "--from", &from, "--to", &to]);
        // The last line too, until time goes on.
        assert_eq!(laid["outcome"], "pending", "{city}");
    }
    let next = pair.run(&["step", "--ticks", "1"]);
    assert_eq!(next["outcome"], "gold in January 1893");
    let ended = pair.run(&["step", "--ticks", "400"]);
    let resumed = pair.run(&["resume", "--json"]);
    assert_eq!(resumed["state_sha256"], ended["state_sha256"]);
    assert_eq!(resumed["outcome"], "gold in January 1893");
}

#[test]
fn eastern_canada_is_lost_as_1918_ends_without_its_lines() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the Eastern Canada loss");
        return;
    };
    let pair = Pair::new(&home, "eastern-canada-lost");
    pair.run(&["init", "--map", "Eastern Canada", "--months", "400"]);
    // 26 years of 12 months of 30 ticks, the last one pending.
    let before = pair.step(26 * 12 * 30 - 1);
    assert_eq!(before["outcome"], "pending");
    let after = pair.step(1);
    assert_eq!(after["outcome"], "lost in December 1918");
}

#[test]
fn a_medal_that_cannot_be_judged_is_named_and_an_older_game_has_no_rules() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the medals that cannot be judged");
        return;
    };
    let pair = Pair::new(&home, "rules-named");
    let started = pair.run(&["init", "--map", "Germantown", "--months", "400"]);
    assert_eq!(started["not_judged"], json!(["gold"]));
    // Italy as versions before made it: 500 months with costs and no rules, and
    // Eastern Canada for a century as a sandbox with the first facts. Each
    // resumes to the digest its version gave it.
    let older = [
        (
            "Italy",
            500,
            true,
            None,
            "28594272745cd8aeacb2eeb702913de233d2aed4738e744f6814030f1740e0c1",
        ),
        (
            "Eastern Canada",
            1_200,
            false,
            Some(1),
            "3cf4bec0871eb87850a14a23af3ebf2afb98a643e7e1c07bb41efbe0642dc759",
        ),
    ];
    for (map, months, costs, rules, digest) in older {
        let pair = Pair::new(&home, "rules-older");
        let for_months = months.to_string();
        let mut args = vec!["init", "--map", map, "--months", &for_months, "--seed", "7"];
        if costs {
            args.push("--costs");
        }
        pair.run(&args);
        let path = &pair.files()[0];
        let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
        let boot = old["boot"].as_object_mut().expect("boot");
        before_towns(boot);
        // Neither version had bridges, freight, several trains, territories,
        // industry, a market or the map's news.
        assert_eq!(boot.remove("bridges"), Some(json!(1)));
        assert_eq!(boot.remove("freight"), Some(json!(1)));
        assert_eq!(boot.remove("trains"), Some(json!(2)));
        assert_eq!(boot.remove("territories"), Some(json!(1)));
        assert_eq!(boot.remove("industry"), Some(json!(1)));
        assert_eq!(boot.remove("market"), Some(json!(1)));
        assert_eq!(boot.remove("events"), Some(json!(1)));
        assert_eq!(boot.remove("express"), Some(json!(1)));
        assert_eq!(boot.remove("money").is_some(), costs);
        assert_eq!(boot.remove("pull"), Some(json!(1)));
        assert_eq!(boot.remove("standing"), Some(json!(1)));
        assert_eq!(
            boot.remove("track_limit").is_some(),
            costs && map == "Italy"
        );
        match rules {
            Some(version) => boot.insert("rules".to_string(), json!(version)),
            None => boot.remove("rules"),
        };
        old["state_sha256"] = json!(digest);
        let mut text = serde_json::to_string_pretty(&old).expect("JSON");
        text.push('\n');
        fs::write(path, text).expect("write");
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], digest, "{map}");
        assert_eq!(resumed.get("outcome").is_some(), rules.is_some(), "{map}");
    }
}

/// Makes a new pair one of the version before freight: judged by the second
/// version's facts, over bridges, with the declared fares.
fn before_freight(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    boot.remove("freight");
    boot.remove("trains");
    boot.remove("territories");
    boot.remove("industry");
    boot.remove("market");
    boot.remove("events");
    boot.remove("express");
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    boot.insert("rules".to_string(), json!(2));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// *Italy* with costs as the version before freight made it. The digests are
/// that version's own.
#[test]
fn a_game_made_before_freight_keeps_its_fares_and_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before freight");
        return;
    };
    let pair = Pair::new(&home, "before-freight");
    pair.run(&[
        "init", "--map", "Italy", "--months", "500", "--seed", "7", "--costs",
    ]);
    before_freight(
        &pair,
        "0abf63262c29ae45014053728ea2530ef7362765096d7647d9c88f209d029ec1",
    );
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in ["Rome", "Naples"] {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    pair.run(&["route", "--from", "1", "--to", "2"]);
    order(json!({"buy-train": {"locomotive": "Planet Loco", "cars": ["BoxCar", "BoxCar"]}}));
    let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
    order(
        json!({"assign-schedule": {"train": 1, "stops": [ids[0], ids[1], ids[0]], "dwell_ticks": 5}}),
    );
    let stepped = pair.run(&["step", "--ticks", "3000"]);
    let session = pair.open();
    let trip = session.trip_receipts().last().expect("a trip");
    // $20 a unit and car, whatever there is to carry.
    assert_eq!(trip.fare, 2.0 * 20.0 * trip.distance);
    assert_eq!(
        stepped["state_sha256"],
        "66ced54d14cd391aeac348e5b0ffc482e3e4ad9826c179fc0f81ff125f69b60f"
    );
}

/// Makes a new pair one of the version before several trains (#383).
fn before_trains(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    boot.remove("trains");
    boot.remove("territories");
    boot.remove("industry");
    boot.remove("market");
    boot.remove("events");
    boot.remove("express");
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    boot.insert("rules".to_string(), json!(3));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// *Italy* with the third version of the rules, bridges and freight, and one
/// train that a second purchase replaces. The digests are that version's own.
#[test]
fn a_game_made_before_several_trains_keeps_its_one_and_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before several trains");
        return;
    };
    let pair = Pair::new(&home, "before-trains");
    pair.run(&[
        "init", "--map", "Italy", "--months", "500", "--seed", "7", "--costs",
    ]);
    before_trains(
        &pair,
        "117ce60b75d888572a85bdde8dbf09b756969b93951e84b323b29ae977a0d8f3",
    );
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in ["Rome", "Naples"] {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    pair.run(&["route", "--from", "1", "--to", "2"]);
    let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
    for train in 1..=2 {
        order(json!({"buy-train": {"locomotive": "Planet Loco", "cars": ["BoxCar", "BoxCar"]}}));
        order(
            json!({"assign-schedule": {"train": train, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        pair.run(&["step", "--ticks", "700"]);
    }
    let resumed = pair.run(&["resume", "--json"]);
    assert_eq!(
        resumed["state_sha256"],
        "a760603432c927571c40e6e1283a12bbbe95b7d0d92d21b7108a4d09e357c5a3"
    );
}

/// *Italy* with two trains on one line, by the orders of the command line, each
/// in a process of its own: a station is built on the line while both run, one is
/// retired, and the pair opens to the digest of a session that never stopped.
#[test]
fn several_trains_are_kept_in_the_pair_and_go_on_where_they_were() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the pair with several trains");
        return;
    };
    let pair = Pair::new(&home, "several-trains");
    pair.run(&[
        "init", "--map", "Italy", "--months", "500", "--seed", "7", "--costs",
    ]);
    let mut live = pair.open();
    pair.settle();
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in ["Rome", "Naples"] {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    pair.run(&["route", "--from", "1", "--to", "2"]);
    let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
    let cars = ["Boxcar", "Boxcar", "Boxcar"];
    // A *Planet* is long gone in 1946, and an electric one finds no wire.
    for (engine, reason) in [("Planet Loco", "NotOnSale"), ("E 18", "NoElectricTrack")] {
        let buy = json!({"buy-train": {"locomotive": engine, "cars": cars}});
        let refused = pair.output(&["order", "--order", &buy.to_string()]);
        assert!(!refused.status.success());
        let said = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(said.contains(reason), "{said}");
    }
    for (train, stops) in [(1, [ids[0], ids[1]]), (2, [ids[1], ids[0]])] {
        order(json!({"buy-train": {"locomotive": "Kriegslok Loco", "cars": cars}}));
        order(json!({"assign-schedule": {"train": train, "stops": stops, "dwell_ticks": 5}}));
        pair.run(&["step", "--ticks", "40"]);
    }
    // On the way, and kept in the very tick in which one waits for the other.
    let mut ahead = pair.open();
    let from = ahead.tick();
    while ahead.trains().iter().all(|train| !train.waiting) {
        assert!(ahead.tick() < from + 1_000, "they meet on the one line");
        ahead.step();
    }
    pair.run(&["step", "--ticks", &(ahead.tick() - from).to_string()]);
    assert!(pair.open().trains().iter().any(|train| train.waiting));
    let session = pair.open();
    let line = &session.network().paths()[2];
    let spot = (1..line.len()).find_map(|index| {
        let spot = session.network().spot_on(2, line[index])?;
        session.check_station_on_track(2, spot.at, false).ok()?;
        Some(spot.at)
    });
    let at = spot.expect("a place on the line");
    order(json!({"build-station-on-track": {"at": at, "flipped": false, "path": 2}}));
    pair.run(&["step", "--ticks", "60"]);
    order(json!({"remove-last-build": {}}));
    pair.run(&["step", "--ticks", "300"]);
    let refused = pair.output(&["order", "--order", r#"{"retire-train":{"train":7}}"#]);
    assert!(!refused.status.success());
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(said.contains("RetireRefused: UnknownTrain"), "{said}");
    order(json!({"retire-train": {"train": 2}}));
    let ended = pair.run(&["step", "--ticks", "400"]);
    let resumed = pair.open();
    assert_eq!(resumed.trains().len(), 1);
    assert!(resumed.trip_receipts().iter().any(|trip| trip.train == 2));
    live = Session::replay(live, resumed.orders(), resumed.tick()).expect("replayed");
    let digest: String = live
        .state_digest()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(ended["state_sha256"], digest);
}

/// Makes a new pair one of the version before territories (#385).
fn before_territories(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    boot.remove("territories");
    boot.remove("industry");
    boot.remove("market");
    boot.remove("events");
    boot.remove("express");
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    boot.insert("trains".to_string(), json!(1));
    boot.insert("rules".to_string(), json!(3));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// *Texas Tea* as the version before territories made it: Mexico is open to
/// everybody, two trains run there, and its medals for coffee are not judged.
/// The digests are that version's own.
#[test]
fn a_game_made_before_territories_builds_anywhere_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before territories");
        return;
    };
    let pair = Pair::new(&home, "before-territories");
    pair.run(&[
        "init",
        "--map",
        "Texas Tea",
        "--months",
        "500",
        "--seed",
        "7",
        "--costs",
    ]);
    before_territories(
        &pair,
        "b4c8ca364de0200c9e4d1a2377469a769b89a0877070b53a1d1db46c36a1543b",
    );
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in ["Laredo", "Monterrey"] {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    pair.run(&["route", "--from", "1", "--to", "2"]);
    let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
    for train in 1..=2 {
        order(json!({"buy-train": {"locomotive": "Planet Loco", "cars": ["BoxCar", "BoxCar"]}}));
        order(
            json!({"assign-schedule": {"train": train, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        pair.run(&["step", "--ticks", "700"]);
    }
    let resumed = pair.run(&["resume", "--json"]);
    assert_eq!(resumed["not_judged"], json!(["gold", "silver"]));
    assert_eq!(
        resumed["state_sha256"],
        "a19b64165b10a8aa2aded763dd73b396b46893245f0bcb36e0461fe90f8eab75"
    );
}

/// *Italy* with the first version of several trains (#387): two on one line, and
/// track built while they run. The digests are that version's own.
#[test]
fn a_game_made_with_the_first_several_trains_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game with the first several trains");
        return;
    };
    let pair = Pair::new(&home, "first-several-trains");
    pair.run(&[
        "init", "--map", "Italy", "--months", "500", "--seed", "7", "--costs",
    ]);
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    assert_eq!(
        old["boot"]["trains"],
        json!(engine::session::TRAINS_VERSION)
    );
    old["boot"]["trains"] = json!(1);
    old["boot"]["rules"] = json!(4);
    old["boot"]
        .as_object_mut()
        .expect("boot")
        .remove("industry");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    boot.remove("market");
    boot.remove("events");
    boot.remove("express");
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    old["state_sha256"] = json!("797ebcc4f821b1f87e644202b120932a7f26eaeb991e22bc9abfa84446929f6d");
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in ["Rome", "Naples"] {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    pair.run(&["route", "--from", "1", "--to", "2"]);
    let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
    for train in 1..=2 {
        order(json!({"buy-train": {"locomotive": "Planet Loco", "cars": ["Boxcar", "Boxcar"]}}));
        order(
            json!({"assign-schedule": {"train": train, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        pair.run(&["step", "--ticks", "350"]);
    }
    let at = site(&pair.open(), "Florence");
    order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    pair.run(&["route", "--from", "1", "--to", "3"]);
    pair.run(&["step", "--ticks", "350"]);
    let resumed = pair.run(&["resume", "--json"]);
    assert_eq!(
        resumed["state_sha256"],
        "48e7558e52a7573d8cd5a97186835f048584af99aa88e38b6925ed9072953c76"
    );
}

/// Makes a new pair one of the version before industry (#393) and before the
/// original's prices (#394).
fn before_industry(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    boot.remove("industry");
    boot.remove("market");
    boot.remove("events");
    boot.remove("express");
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    boot.insert("rules".to_string(), json!(4));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// *Germantown* as the version before industry made it: two trains between two
/// towns, over a year's end. Nobody owns a works there and nobody is asked for
/// an industry's profit. The digests are that version's own.
#[test]
fn a_game_made_before_industry_has_none_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before industry");
        return;
    };
    let pair = Pair::new(&home, "before-industry");
    pair.run(&[
        "init",
        "--map",
        "Germantown",
        "--months",
        "500",
        "--seed",
        "7",
        "--costs",
    ]);
    before_industry(
        &pair,
        "cb7e57a60d90ee0cc2079e6ec4b39ca4a1f3d42a62d510a52c359ee82f5f2030",
    );
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in ["Columbus", "Cincinnati"] {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    pair.run(&["route", "--from", "1", "--to", "2"]);
    let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
    for train in 1..=2 {
        order(json!({"buy-train": {"locomotive": "Planet Loco", "cars": ["BoxCar", "BoxCar"]}}));
        order(
            json!({"assign-schedule": {"train": train, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        pair.run(&["step", "--ticks", "400"]);
    }
    let resumed = pair.run(&["resume", "--json"]);
    assert_eq!(resumed["not_judged"], json!(["gold", "silver"]));
    assert_eq!(
        resumed["state_sha256"],
        "5870e06aba46dd3f6ac89fcd16bd13ccdeb346d15594eef0e9b6ea3cae41e493"
    );
}

/// *Ireland* by the command line: a brewery that stands is bought, a mill is
/// built and sold, and the pair opens to the digest of a session that never
/// stopped. *War Effort* forbids both.
#[test]
fn industry_is_kept_in_the_pair_and_a_map_can_forbid_it() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the pair with industry");
        return;
    };
    let pair = Pair::new(&home, "industry");
    pair.run(&[
        "init", "--map", "Ireland", "--months", "500", "--seed", "7", "--costs",
    ]);
    let boot = pair.open();
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    let price = |one: &engine::session::IndustryView| one.price.unwrap_or(i64::MAX);
    let cheap = boot
        .industries()
        .into_iter()
        .filter(|one| one.last_year() > 0.0)
        .min_by_key(price)
        .expect("one that earns");
    order(json!({"buy-industry": {"works": cheap.works}}));
    let refused = pair.output(&[
        "order",
        "--order",
        &json!({"buy-industry": {"works": cheap.works}}).to_string(),
    ]);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        said.contains("IndustryRefused: IndustryAlreadyOwned"),
        "{said}"
    );
    let town = boot.places()[0].at;
    let free = (0..40).map(|step| [town[0] + 92.0 * f64::from(step), town[1]]);
    let mut free = free.filter(|at| boot.check_build_industry("Textile Mill", *at, 0.0).is_ok());
    let at = free.next().expect("a free place");
    order(json!({"build-industry": {"at": at, "heading": 0.0, "kind": "Textile Mill"}}));
    pair.run(&["step", "--ticks", "400"]);
    let mill = pair.open().built_industries()[0].works;
    order(json!({"sell-industry": {"works": mill}}));
    let ended = pair.run(&["step", "--ticks", "100"]);
    let resumed = pair.open();
    assert_eq!(resumed.industries_owned(), 1);
    assert_ne!(resumed.industry_profit(false), Some(0.0));
    let live = Session::replay(boot, resumed.orders(), resumed.tick()).expect("replayed");
    let digest = live.state_digest().map(|b| format!("{b:02x}")).concat();
    assert_eq!(ended["state_sha256"], digest);

    let pair = Pair::new(&home, "no-industry");
    pair.run(&["init", "--map", "War Effort", "--months", "100", "--costs"]);
    pair.settle();
    let refused = pair.output(&["order", "--order", r#"{"buy-industry":{"works":300}}"#]);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(said.contains("IndustryBuyingBarred"), "{said}");
}

/// *Italy* as the version before the original's prices made it, with costs and as
/// a sandbox: $70 a unit of track, a bridge on the way, an undo, and a *Planet* in
/// 1946. The digests are that version's own.
#[test]
fn a_game_made_before_the_market_keeps_its_prices_and_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before the market");
        return;
    };
    let games = [
        (
            true,
            "e9d2ec50357471a21999b96190276a47f11f4a3e906cc9de802a6825793e44a2",
            "54b15458cd405bbf4d16b6a577b7ce63d699360fd773882fee54cbb7465ddd5b",
        ),
        (
            false,
            "9aa8102ed11d1c06a4cab65fae234e3666ca8936a6ddade5f72233c09f9d99e2",
            "a573867202f9767610ac2534e491ee8096263add8747c06f78d120678518fa30",
        ),
    ];
    for (costs, start, end) in games {
        let pair = Pair::new(
            &home,
            if costs {
                "before-market"
            } else {
                "market-free"
            },
        );
        let mut args = vec!["init", "--map", "Italy", "--months", "500", "--seed", "7"];
        if costs {
            args.push("--costs");
        }
        pair.run(&args);
        before_industry(&pair, start);
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in ["Rome", "Venice", "Florence"] {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let session = pair.open();
        let line = session.network().paths().last().expect("a line").clone();
        assert!(!engine::bridge::bridges(&line, &session.track_world()).is_empty());
        pair.run(&["route", "--from", "1", "--to", "3"]);
        order(json!({"remove-last-build": {}}));
        let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
        order(json!({"buy-train": {"locomotive": "Planet Loco", "cars": ["Boxcar", "Boxcar"]}}));
        order(
            json!({"assign-schedule": {"train": 1, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        pair.run(&["step", "--ticks", "700"]);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "costs {costs}");
    }
}

/// Makes a new pair one of the version with industry and before the original's
/// prices (#394).
fn before_the_market(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    assert_eq!(boot.remove("market"), Some(json!(1)));
    assert_eq!(boot.remove("events"), Some(json!(1)));
    assert_eq!(boot.remove("express"), Some(json!(1)));
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    assert_eq!(boot.get("industry"), Some(&json!(1)));
    boot.insert("rules".to_string(), json!(5));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// *Ireland* as the version with industry and without the market made it: track at
/// $70 a unit, a *Planet* in 1865, an industry bought, a mill built and sold, over a
/// year's end. The digests are that version's own.
#[test]
fn a_game_with_industry_and_no_market_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game with industry and no market");
        return;
    };
    let pair = Pair::new(&home, "industry-no-market");
    pair.run(&[
        "init", "--map", "Ireland", "--months", "500", "--seed", "7", "--costs",
    ]);
    before_the_market(
        &pair,
        "552a7fe36a8b186b8ec20d0c061b53904a41cda89fe34d9521f576052489bb1a",
    );
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in ["Lifford", "Coleraine"] {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    pair.run(&["route", "--from", "1", "--to", "2"]);
    let session = pair.open();
    let ids: Vec<usize> = session.built_stations().iter().map(|s| s.id).collect();
    order(json!({"buy-train": {"locomotive": "Planet Loco", "cars": ["Boxcar", "Boxcar"]}}));
    order(json!({"assign-schedule": {"train": 1, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}));
    let price = |one: &engine::session::IndustryView| one.price.unwrap_or(i64::MAX);
    let industries = session.industries().into_iter();
    let cheap = industries
        .filter(|one| one.last_year() > 0.0)
        .min_by_key(price)
        .expect("one that earns");
    order(json!({"buy-industry": {"works": cheap.works}}));
    let town = session.places()[0].at;
    let mut free = (0..40)
        .map(|step| [town[0] + 92.0 * f64::from(step), town[1]])
        .filter(|at| {
            session
                .check_build_industry("Textile Mill", *at, 0.0)
                .is_ok()
        });
    let at = free.next().expect("a free place");
    order(json!({"build-industry": {"at": at, "heading": 0.0, "kind": "Textile Mill"}}));
    pair.run(&["step", "--ticks", "400"]);
    let mill = pair.open().built_industries()[0].works;
    order(json!({"sell-industry": {"works": mill}}));
    pair.run(&["step", "--ticks", "100"]);
    let resumed = pair.run(&["resume", "--json"]);
    assert_eq!(
        resumed["state_sha256"],
        "9751879ec9740d57c14f2a01b1e4e1cc740a0489a6c0b8a25d5a112b2d361c05"
    );
}

/// Makes a new pair one of the version with industry and the original's prices,
/// before the maps' news, choices and effects (#397).
fn before_events(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    boot.remove("events");
    boot.remove("express");
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    boot.insert("rules".to_string(), json!(5));
    assert_eq!(boot.get("market"), Some(&json!(1)));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// Two games as the version before the maps' news made them: *Germantown* with
/// costs, whose choice at the founding nobody is asked, and *South East Australia*
/// as a sandbox, where no locomotive comes on sale; both over two years' ends. The
/// digests are that version's own.
#[test]
fn a_game_made_before_the_maps_news_is_asked_nothing_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before the maps' news");
        return;
    };
    let games = [
        (
            "Germantown",
            true,
            ["Columbus", "Cincinnati"],
            "Norris Loco",
            "7e774c328e75a3c9235447e80efb4d1231de87d958d2a12ec120390fc30281f3",
            "21793d166d4469f1a39054d6b493111ba75bfeada15db4cae8af15176acaf3c0",
        ),
        (
            "South East Australia",
            false,
            ["Sydney", "Canberra"],
            "GP7",
            "4038ee828f157837026f5f4a9e010e16a41a6af005d6c4eacb9fce7963b482b8",
            "6b9b1afccd9781f58bd44e1a823d08b19c46fe052e08ce5c3dabacd20958abb2",
        ),
    ];
    for (map, costs, cities, engine, start, end) in games {
        let pair = Pair::new(
            &home,
            if costs {
                "before-news"
            } else {
                "before-news-free"
            },
        );
        let mut args = vec!["init", "--map", map, "--months", "500", "--seed", "7"];
        if costs {
            args.push("--costs");
        }
        pair.run(&args);
        before_events(&pair, start);
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in cities {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
        order(json!({"buy-train": {"locomotive": engine, "cars": ["Boxcar", "Boxcar"]}}));
        order(
            json!({"assign-schedule": {"train": 1, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        pair.run(&["step", "--ticks", "800"]);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// *South East Australia* asks for diesel or steam at its founding (#397). The pair is
/// kept while it is asked: a step stands still, another order and a wrong answer are
/// refused, and the answer is an order that a replay repeats.
#[test]
fn a_question_is_kept_in_the_pair_until_it_is_answered() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the question in a pair");
        return;
    };
    let pair = Pair::new(&home, "question");
    let started = pair.run(&[
        "init",
        "--map",
        "South East Australia",
        "--months",
        "400",
        "--seed",
        "7",
        "--costs",
    ]);
    let event = started["asked"]["event"].clone();
    let answers = started["asked"]["answers"].as_array().expect("answers");
    assert_eq!(answers.len(), 2);
    let boot = pair.open();
    let stood = pair.output(&["step", "--ticks", "100"]);
    assert!(stood.status.success());
    let said = String::from_utf8_lossy(&stood.stderr).into_owned();
    assert!(said.contains("answer-choice"), "it says what to do: {said}");
    let resumed = pair.run(&["resume", "--json"]);
    assert_eq!(resumed["tick"], 0);
    assert_eq!(resumed["asked"], started["asked"]);
    assert_eq!(resumed["state_sha256"], started["state_sha256"]);

    let answer = |event: &Value, answer: usize| {
        json!({"answer-choice": {"answer": answer, "event": event}}).to_string()
    };
    let first = json!({"build-trackside-station": {"at": [0.0, 0.0], "heading": 0.0}});
    for (order, reason) in [
        (first.to_string(), "ChoiceOpen"),
        (answer(&event, 3), "NoSuchAnswer"),
        (answer(&json!(1), 1), "AnotherEvent"),
    ] {
        let refused = pair.output(&["order", "--order", &order]);
        assert!(!refused.status.success(), "{order}");
        let said = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(said.contains(reason), "{order}: {said}");
    }
    let answered = pair.run(&["order", "--order", &answer(&event, 2)]);
    assert_eq!(answered.get("asked"), None);
    let again = pair.output(&["order", "--order", &answer(&event, 2)]);
    assert!(!again.status.success(), "it is answered once");
    let ended = pair.step(400);
    let kept = pair.open();
    let live = Session::replay(boot, kept.orders(), kept.tick()).expect("replayed");
    let digest = live.state_digest().map(|b| format!("{b:02x}")).concat();
    assert_eq!(ended["state_sha256"], digest);
    let steam = |offer: &engine::market::Offer| offer.power == rt3_kit::typed::Power::Steam;
    assert!(kept.on_sale().expect("a market").iter().all(steam));
}

/// Makes a new pair one of the version with the maps' news, before passengers and
/// mail (#399).
fn before_express(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    boot.remove("express");
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    boot.insert("rules".to_string(), json!(6));
    assert_eq!(boot.get("events"), Some(&json!(1)));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// Three games as the version before passengers and mail made them, over two years'
/// ends and their maps' choices: two with goods and costs, and a new *Go West!*, which
/// has neither. The digests are that version's own.
#[test]
fn a_game_made_before_express_carries_goods_alone_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before express");
        return;
    };
    let games = [
        (
            "Germantown",
            ["Columbus", "Cincinnati"],
            "Norris Loco",
            "48a0775467bb9831f91165b28118f6c6682521331140755fb331c8f060f75808",
            "0d420188beb72a37129c3fc746205c076343aee865610dc6ae55230eee82a3a1",
        ),
        (
            "Pacific NW",
            ["Portland", "Salem"],
            "H10 282",
            "a85f622e6099c4f6e3388c233caf66dfb8e0f197af1a76c4bed937f9dc738523",
            "af394a22fe45fa450ab09ce8ff5c84b2f0be6152265f26fda14ec3711ede4afb",
        ),
        (
            "Go West!",
            ["Boston", "Albany"],
            "Planet Loco",
            "cc7c6a97b90d41afedcc8dba5a5a1af73c7aa7be444ee3dc0f0dade17172fc5f",
            "02168d1d80a715e8ac6da6e268fcd2510fe60ec2c4aff86ab2343f5f43a680fd",
        ),
    ];
    for (map, cities, engine, start, end) in games {
        let pair = Pair::new(&home, &format!("before-express-{}", &map[..2]));
        pair.run(&[
            "init", "--map", map, "--months", "500", "--seed", "7", "--costs",
        ]);
        if map != "Go West!" {
            before_express(&pair, start);
        }
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        pair.settle();
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in cities {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let ids: Vec<usize> = pair.open().built_stations().iter().map(|s| s.id).collect();
        order(json!({"buy-train": {"locomotive": engine, "cars": ["Boxcar", "Boxcar"]}}));
        order(
            json!({"assign-schedule": {"train": 1, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        pair.step(800);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// Makes a new pair one of the version with passengers and mail, before bonds, shares
/// and the player's own money (#403).
fn before_money(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    boot.remove("money");
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    boot.insert("rules".to_string(), json!(7));
    assert_eq!(boot.get("express"), Some(&json!(1)));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// Two games as the version before bonds and shares made them, over two years' ends:
/// *Texas Tea* with costs, an industry and passengers, whose gold is not judged, and
/// *Germantown* as a sandbox. The digests are that version's own.
#[test]
fn a_game_made_before_money_borrows_nothing_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before bonds and shares");
        return;
    };
    let games = [
        (
            "Texas Tea",
            true,
            ["Dallas", "Waco"],
            "Consolidation Loco",
            "d2ebf2859ef82a496b9c379cc0c9144157ae79083547c999beec347180171ca4",
            "e7ff28c7327dd8d88674256888fa0c38e1a2af999324e3939ee0dde5842d2b22",
        ),
        (
            "Germantown",
            false,
            ["Columbus", "Cincinnati"],
            "Norris Loco",
            "bc028cbfdd85975ebede18d8379f0eb8ab2618c4ce5a206de50ca82d6469e527",
            "01e9c5253217bae392a1e32ac618ebff6177b281a0a276b53ce82de05952e344",
        ),
    ];
    for (map, costs, cities, engine, start, end) in games {
        let pair = Pair::new(&home, &format!("before-money-{costs}"));
        let mut args = vec!["init", "--map", map, "--months", "500", "--seed", "7"];
        if costs {
            args.push("--costs");
        }
        pair.run(&args);
        before_money(&pair, start);
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        pair.settle();
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in cities {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let session = pair.open();
        let ids: Vec<usize> = session.built_stations().iter().map(|s| s.id).collect();
        order(json!({"buy-train": {"locomotive": engine, "cars": ["Boxcar", "Boxcar"]}}));
        order(
            json!({"assign-schedule": {"train": 1, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        if costs {
            let price = |one: &engine::session::IndustryView| one.price.unwrap_or(i64::MAX);
            let industries = session.industries().into_iter();
            let cheap = industries.min_by_key(price).expect("an industry");
            order(json!({"buy-industry": {"works": cheap.works}}));
        }
        pair.step(800);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// *Texas Tea* with a bond open, new shares out and a share deal made, over two years'
/// ends: what is refused leaves the pair as it was, and a pair opened again and replayed
/// goes on as the one that was never closed.
#[test]
fn open_bonds_and_shares_are_kept_in_the_pair_and_replayed() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the bonds and shares of a pair");
        return;
    };
    let pair = Pair::new(&home, "money");
    let map = "Texas Tea";
    let started = pair.run(&[
        "init", "--map", map, "--months", "500", "--seed", "7", "--costs",
    ]);
    assert_eq!(
        started["not_judged"],
        json!([]),
        "its gold asks for net worth"
    );
    pair.settle();
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    order(json!({"issue-bond": {}}));
    order(json!({"issue-shares": {}}));
    order(json!({"set-dividend": {"cents": 60}}));
    order(json!({"sell-shares": {"shares": 1_000}}));
    let files = pair.files().map(|file| fs::read(file).expect("read"));
    // The credit of a company with one bond and no year behind it is too low for another.
    let bond = json!({"issue-bond": {}}).to_string();
    let refused = pair.output(&["order", "--order", &bond]);
    assert!(!refused.status.success());
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(said.contains("MoneyRefused"), "{said}");
    assert_eq!(
        pair.files().map(|file| fs::read(file).expect("read")),
        files
    );

    let mut whole = pair.open();
    pair.step(300);
    order(json!({"repay-bond": {"bond": 0}}));
    pair.step(500);
    let resumed = pair.run(&["resume", "--json"]);
    let money = resumed["money"].as_object().expect("its money");
    assert!(!money.is_empty());
    let kept = pair.open();
    assert_eq!(kept.books().expect("books").bonds.len(), 0);
    assert_eq!(kept.purse().expect("a purse").shares, 1_000);
    // The same orders in one go, answers to the map's questions among them.
    let made = whole.orders().len();
    for timed in &kept.orders()[made..] {
        whole.step_ticks(timed.at_tick - whole.tick());
        whole.apply(timed.order.clone()).expect("as before");
    }
    whole.step_ticks(kept.tick() - whole.tick());
    assert_eq!(whole.state_digest(), kept.state_digest());
    assert_eq!(whole.purse(), kept.purse());
}

/// Makes a new pair one of the version with bonds and shares, before average speed,
/// miles of track and joined territories were judged (#411).
fn before_speeds(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    with_the_first_money(boot);
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    boot.insert("rules".to_string(), json!(8));
    assert_eq!(boot.get("express"), Some(&json!(1)));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// Two games as the version before average speeds made them, over three years' ends:
/// *Germany* with costs and a bond, whose gold asks for a speed, and
/// *South East USA* as a sandbox, whose gold asks for miles of track. The digests are
/// that version's own.
#[test]
fn a_game_made_before_speeds_does_not_judge_them_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before average speeds");
        return;
    };
    let games = [
        (
            "Germany",
            true,
            ["Berlin", "Magdeburg"],
            "Fairlie Loco",
            "467cb4d5ad4dc22af343bd3cea4ac99e93345e9a4a9940b2847ed69d7f69449d",
            "84140f4c1992c46d627bb5de68521aa65868d70ccdab8a58c8731d8b0b57fdec",
        ),
        (
            "South East USA",
            false,
            ["Atlanta", "Macon"],
            "Planet Loco",
            "9998b149e04dad99581b22b97a75455b8bbe4e086d60607b09ffa6e9ba6d9da0",
            "b4a888e85eb2c9cfa39aa13853177d73ab885e8a7b526b0cfa3e646c0340b08c",
        ),
    ];
    for (map, costs, cities, engine, start, end) in games {
        let pair = Pair::new(&home, &format!("before-speeds-{costs}"));
        let mut args = vec!["init", "--map", map, "--months", "500", "--seed", "7"];
        if costs {
            args.push("--costs");
        }
        pair.run(&args);
        before_speeds(&pair, start);
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        assert_ne!(begun["not_judged"], json!([]), "{map}");
        pair.settle();
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in cities {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        if costs {
            order(json!({"issue-bond": {}}));
        }
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let session = pair.open();
        let ids: Vec<usize> = session.built_stations().iter().map(|s| s.id).collect();
        order(json!({"buy-train": {"locomotive": engine, "cars": ["Boxcar", "Boxcar"]}}));
        order(
            json!({"assign-schedule": {"train": 1, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
        );
        pair.step(1_100);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// Makes a new pair one of the version before trains had a pull (#413).
fn before_pull(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    with_the_first_money(boot);
    boot.remove("pull");
    boot.remove("standing");
    boot.remove("track_limit");
    boot.remove("rivals");
    assert_eq!(old["boot"]["rules"], json!(9));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// Two games as the version before pull and slopes made them, over two years' ends:
/// *Italy* with costs, two trains and a line that is added to while they run, and
/// *Third Republic* as a sandbox. The digests are that version's own.
#[test]
fn a_game_made_before_pull_runs_as_it_did_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before pull");
        return;
    };
    let games = [
        (
            "Italy",
            true,
            ["Rome", "Naples", "Florence"],
            "Mallard Loco",
            "f968f0545b3a91885b0b8e5aeaab4121e546a429da765e45a4b8265a25650968",
            "63c5ed3a1b604d5ca7eeb5438573f7f93d2196d558e4470adcbb01ece00ce9f3",
        ),
        (
            "Third Republic",
            false,
            ["Paris", "Orleans", "Rouen"],
            "Crampton 4-2-0 Locomotive",
            "2b12178f21b7e970c5e0781c7103b3f974f0e01cba1b7983f577f0a2084b0bbb",
            "08c84ccdc1849aaa1731a076712bd673f3d152e1645446ad45c00fae256dfc57",
        ),
    ];
    for (map, costs, cities, engine, start, end) in games {
        let pair = Pair::new(&home, &format!("before-pull-{costs}"));
        let mut args = vec!["init", "--map", map, "--months", "500", "--seed", "7"];
        if costs {
            args.push("--costs");
        }
        pair.run(&args);
        before_pull(&pair, start);
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        pair.settle();
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in &cities[..2] {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let session = pair.open();
        let ids: Vec<usize> = session.built_stations().iter().map(|s| s.id).collect();
        for train in 1..=2 {
            order(json!({"buy-train": {"locomotive": engine, "cars": ["Boxcar", "Boxcar"]}}));
            order(
                json!({"assign-schedule": {"train": train, "stops": [ids[0], ids[1]], "dwell_ticks": 5}}),
            );
            pair.step(250);
            pair.settle();
        }
        let at = site(&pair.open(), cities[2]);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        pair.run(&["route", "--from", "1", "--to", "3"]);
        pair.step(400);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// Makes a new pair one of the version before the railways that maps start with (#420).
fn before_standing(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    with_the_first_money(boot);
    // Its companies came after their railways did.
    boot.remove("rivals");
    boot.remove("standing");
    boot.remove("track_limit");
    assert_eq!(boot.get("pull"), Some(&json!(1)));
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// Two games as the version before the maps' own railways made them, over a year's end:
/// *Japan Trembles* with costs, whose company got its money alone, and *Poland* as a
/// sandbox. The digests are that version's own.
#[test]
fn a_game_made_before_standing_railways_has_none_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game made before standing railways");
        return;
    };
    let games = [
        (
            "Japan Trembles",
            true,
            ["Osaka", "Kyoto"],
            "799d4bac916ccf4de72ed2b8ee7169ca5ec4f83c3e8a54acf9c3db0920e12ff6",
            "0780eae21415ca310a0133f3719df10308f8d66501fedda4e0ab2eb0b284d814",
        ),
        (
            "Poland",
            false,
            ["Warsaw", "Lodz"],
            "ff60794c07a757e5bb7e6ace6a0688a14b489f78fbd23be28f19b6ac39d551c8",
            "75ee00fdaf57621834050b1dff949a7b6482b760c50985eb7ec39f8c3683557f",
        ),
    ];
    for (map, costs, cities, start, end) in games {
        let pair = Pair::new(&home, &format!("before-standing-{costs}"));
        let mut args = vec!["init", "--map", map, "--months", "500", "--seed", "7"];
        if costs {
            args.push("--costs");
        }
        pair.run(&args);
        before_standing(&pair, start);
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        pair.settle();
        assert!(pair.open().network().paths().is_empty(), "{map}");
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in cities {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let session = pair.open();
        let ids: Vec<usize> = session.built_stations().iter().map(|s| s.id).collect();
        let offers = session.on_sale().expect("a market");
        let cars = vec!["Boxcar".to_string(); 2];
        let mut able = offers.iter().map(|offer| &offer.name);
        let engine = able.find(|name| session.check_buy(name, &cars).is_ok());
        order(json!({"buy-train": {"locomotive": engine.expect("one on sale"), "cars": cars}}));
        order(json!({"assign-schedule": {"train": 1, "stops": ids, "dwell_ticks": 5}}));
        pair.step(400);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// Makes a new pair one of a version without rivals; a sandbox has none in any.
fn before_rivals(pair: &Pair, digest: &str) {
    let path = &pair.files()[0];
    let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
    let boot = old["boot"].as_object_mut().expect("boot");
    before_towns(boot);
    with_the_first_money(boot);
    boot.remove("rivals");
    old["state_sha256"] = json!(digest);
    let mut text = serde_json::to_string_pretty(&old).expect("JSON");
    text.push('\n');
    fs::write(path, text).expect("write");
}

/// Two games with the railway their map starts with, as the version before anything could be
/// taken down played them (#425), over a year's end: *Poland* with costs, where a train is
/// given up and a line is built on and taken back, and *Eastern Canada* as a sandbox, where
/// a line is laid. An order those logs do not have changes nothing in them. The digests are
/// that version's own.
#[test]
fn a_game_with_a_standing_railway_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the games with a standing railway");
        return;
    };
    let games = [
        (
            "Poland",
            true,
            "6f00a686241ac1c04a59328fc6b3aa63907de63c376dc72575d2ba02c43d6bce",
            "9bc1d446f871456f618ac8c0c16c5181ec217fa190a3df14b9207c1b280ee1ad",
        ),
        (
            "Eastern Canada",
            false,
            "731857be7b0b131d0e9a7944d6810d31fdbec3c08d6e54854d527959af6de3ea",
            "50b8c209ad4b20a69ce596541ee0ba82f01e75418a5ba1a2d765b41a0c8c91b1",
        ),
    ];
    for (map, costs, start, end) in games {
        let pair = Pair::new(&home, &format!("standing-{costs}"));
        let mut args = vec!["init", "--map", map, "--months", "500", "--seed", "7"];
        if costs {
            args.push("--costs");
        }
        pair.run(&args);
        before_rivals(&pair, start);
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        pair.step(100);
        let session = pair.open();
        let own = session.built_stations().len();
        let city = if costs { "Lodz" } else { "Toronto" };
        order(json!({"build-trackside-station": {"at": site(&session, city), "heading": 0.0}}));
        if costs {
            order(json!({"remove-last-build": {}}));
            order(json!({"retire-train": {"train": 1}}));
        } else {
            let to = (own + 1).to_string();
            pair.run(&["route", "--from", "1", "--to", &to]);
        }
        pair.step(400);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// Two games of maps that limit track, as the version before that was heeded (#427) played
/// them, over a year's end: *Italy* and *Central Pacific* with costs, where a line is laid
/// and a train runs. The digests are that version's own.
#[test]
fn a_game_made_before_the_limit_to_track_lays_what_it_likes_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the games made before the limit to track");
        return;
    };
    let games = [
        (
            "Italy",
            ["Rome", "Naples"],
            "b9c5b0e7c5de28c6b36cae26a34420ed012e723735af8c995521dea467c5351c",
            "b0ba0a5e07b3856226812e92fc6ede1313a4c2080432f8b01b1bea164ccbec57",
        ),
        (
            "Central Pacific",
            ["Sacramento", "Yuba City"],
            "97a2f90b68675b069eecc7ef63fcd673e30523b3a80805c421511a20f5ffc754",
            "5e6c8d9666644809cba1141b9a2f367e66d167dde872e4639536811b41185e05",
        ),
    ];
    for (map, cities, start, end) in games {
        let tag = map.replace(' ', "-");
        let pair = Pair::new(&home, &format!("before-track-limit-{tag}"));
        let args = ["init", "--map", map, "--months", "500", "--seed", "7"];
        let started = pair.run(&[&args[..], &["--costs"]].concat());
        assert!(started["track_left"].as_u64().is_some_and(|left| left > 0));
        let path = &pair.files()[0];
        let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
        let boot = old["boot"].as_object_mut().expect("boot");
        before_towns(boot);
        with_the_first_money(boot);
        assert_eq!(boot.remove("track_limit"), Some(json!(1)));
        old["state_sha256"] = json!(start);
        let mut text = serde_json::to_string_pretty(&old).expect("JSON");
        text.push('\n');
        fs::write(path, text).expect("write");
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        assert_eq!(begun.get("track_left"), None);
        pair.settle();
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in cities {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let session = pair.open();
        let ids: Vec<usize> = session.built_stations().iter().map(|s| s.id).collect();
        let offers = session.on_sale().expect("a market");
        let cars = vec!["Boxcar".to_string(); 2];
        let mut able = offers.iter().map(|offer| &offer.name);
        let engine = able.find(|name| session.check_buy(name, &cars).is_ok());
        order(json!({"buy-train": {"locomotive": engine.expect("one on sale"), "cars": cars}}));
        order(json!({"assign-schedule": {"train": 1, "stops": ids, "dwell_ticks": 5}}));
        pair.step(400);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// Double track and bridges of the player's choice are ordered, saved and taken up again
/// (#427): each order counts against the map's limit, and what it is told back is what a
/// resumed game says.
#[test]
fn double_track_and_bridges_are_saved_and_resumed() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the saved double track");
        return;
    };
    let pair = Pair::new(&home, "saved-structures");
    let args = ["init", "--map", "Italy", "--months", "500", "--seed", "7"];
    let begun = pair.run(&[&args[..], &["--costs"]].concat());
    pair.settle();
    let left = |report: &Value| report["track_left"].as_u64().expect("a limit");
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in ["Salerno", "Naples"] {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    let before = pair.run(&["resume", "--json"]);
    assert!(left(&before) < left(&begun), "a station brings track along");
    // A line of single track, taken back, and one of two in its place.
    let single = pair.run(&["route", "--from", "1", "--to", "2"]);
    let pieces = left(&before) - left(&single);
    order(json!({"remove-last-build": {}}));
    let laying = Laying {
        double: true,
        bridge: BridgeChoice::Stone,
        ..Laying::default()
    };
    let [checkpoint, log] = pair.files();
    let mut opened = SessionStore::open(checkpoint, log, Some(home.clone()))
        .map_err(|refusal| refusal.to_string())
        .expect("the pair opens");
    // The way is another where the prices are: as many again, more or less.
    let line = route_order_for(&opened.session, 1, 2, laying).expect("a way");
    let cash = opened.session.player().cash;
    opened.session.apply(line.clone()).expect("it is laid");
    assert!(opened.session.player().cash < cash);
    opened.store.commit(&opened.session, &line).expect("saved");
    drop(opened);
    let double = pair.run(&["resume", "--json"]);
    let of_two = left(&before) - left(&double);
    assert!(
        of_two.is_multiple_of(2) && of_two * 2 > pieces * 3,
        "{of_two} for {pieces}"
    );
    // The first station's own track gets a second one too.
    let doubled = order(json!({"double-track": {"stretches": [[0, 0, 0]]}}));
    assert!(left(&doubled) < left(&double));
    pair.step(60);
    let stood = pair.run(&["resume", "--json"]);
    assert_eq!(left(&stood), left(&doubled));
    // All of it comes back, one after the other.
    order(json!({"remove-last-build": {}}));
    let undone = order(json!({"remove-last-build": {}}));
    assert_eq!(left(&undone), left(&before));
}

/// Two games as the version before other companies did business (#429) played them, over a
/// year's end, with a line and a train: *East Coast, USA*, where two others have railways,
/// and *Louisiana*, where nobody has. The digests are that version's own.
#[test]
fn a_game_made_before_others_did_business_has_idle_ones_and_keeps_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the games made before rivals");
        return;
    };
    let games = [
        (
            "East Coast, USA",
            ["Richmond", "Petersburg"],
            "746550356e7830a5f237b2268a5301563acd697727a1834570214de6436d2442",
            "8dffcf91d59d22676098860dc5261ab99b02232e6cdccc8b64920735b1c623f6",
        ),
        (
            "Louisiana",
            ["New Orleans", "Baton Rouge"],
            "92adddc7ade0073d015a6a5dae21aa9c0fcad0c301ae6cd04d5e5dc389769ffa",
            "28170ff1ab6aa461ef376cd504c894b0f3de3bc598fd6eee05596904cc3ec13c",
        ),
    ];
    for (map, cities, start, end) in games {
        let pair = Pair::new(&home, &format!("before-rivals-{}", cities[0]));
        let args = ["init", "--map", map, "--months", "500", "--seed", "7"];
        pair.run(&[&args[..], &["--costs"]].concat());
        let path = &pair.files()[0];
        let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
        let boot = old["boot"].as_object_mut().expect("boot");
        before_towns(boot);
        with_the_first_money(boot);
        assert!(boot.remove("rivals").is_some(), "{map}");
        old["state_sha256"] = json!(start);
        let mut text = serde_json::to_string_pretty(&old).expect("JSON");
        text.push('\n');
        fs::write(path, text).expect("write");
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        pair.settle();
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in cities {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        let ids: Vec<usize> = (pair.open().built_stations().iter())
            .map(|station| station.id)
            .collect();
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let session = pair.open();
        let offers = session.on_sale().expect("a market");
        let cars = vec!["Boxcar".to_string(); 4];
        let mut able = offers.iter().map(|offer| &offer.name);
        let engine = able.find(|name| session.check_buy(name, &cars).is_ok());
        order(json!({"buy-train": {"locomotive": engine.expect("one on sale"), "cars": cars}}));
        order(json!({"assign-schedule": {"train": 1, "stops": ids, "dwell_ticks": 5}}));
        pair.step(400);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// Two games as the version before rivals founded companies and laid lines (#431) played
/// them, over two year ends, with a line and a train: *East Coast, USA*, whose two other
/// companies run their trains alone (`rivals` 1), and *Louisiana*, whose three chairmen did
/// nothing. The digests are that version's own.
#[test]
fn a_game_made_before_rivals_built_keeps_those_it_had_and_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the games made before rivals built");
        return;
    };
    let games = [
        (
            "East Coast, USA",
            ["Richmond", "Petersburg"],
            "c576a357599e061e074bca07696e63d6b7d07f6d770ecc758e675ce95ce59920",
            "47a2dcdac085a84fa6648d3dcb8d9e6b692c17fa656b82de7daed70bf2058948",
        ),
        (
            "Louisiana",
            ["New Orleans", "Baton Rouge"],
            "92adddc7ade0073d015a6a5dae21aa9c0fcad0c301ae6cd04d5e5dc389769ffa",
            "63f4f4bb528134fba64f4e31f1e014b61057c12937a05b3ee64cc903a503738d",
        ),
    ];
    for (map, cities, start, end) in games {
        let pair = Pair::new(&home, &format!("before-building-{}", cities[0]));
        let args = ["init", "--map", map, "--months", "500", "--seed", "7"];
        pair.run(&[&args[..], &["--costs"]].concat());
        let path = &pair.files()[0];
        let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
        let boot = old["boot"].as_object_mut().expect("boot");
        before_towns(boot);
        with_the_first_money(boot);
        boot.remove("rivals");
        if map != "Louisiana" {
            boot.insert("rivals".to_string(), json!(1));
        }
        old["state_sha256"] = json!(start);
        let mut text = serde_json::to_string_pretty(&old).expect("JSON");
        text.push('\n');
        fs::write(path, text).expect("write");
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        pair.settle();
        let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
        for city in cities {
            let at = site(&pair.open(), city);
            order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
        }
        let ids: Vec<usize> = (pair.open().built_stations().iter())
            .map(|station| station.id)
            .collect();
        pair.run(&["route", "--from", "1", "--to", "2"]);
        let session = pair.open();
        let offers = session.on_sale().expect("a market");
        let cars = vec!["Boxcar".to_string(); 4];
        let mut able = offers.iter().map(|offer| &offer.name);
        let engine = able.find(|name| session.check_buy(name, &cars).is_ok());
        order(json!({"buy-train": {"locomotive": engine.expect("one on sale"), "cars": cars}}));
        order(json!({"assign-schedule": {"train": 1, "stops": ids, "dwell_ticks": 5}}));
        pair.step(800);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// A line between two cities, a train, a bond and shares of the player's own, over three
/// year ends.
fn over_three_years(pair: &Pair, cities: &[&str]) {
    pair.settle();
    let order = |order: Value| pair.run(&["order", "--order", &order.to_string()]);
    for city in cities {
        let at = site(&pair.open(), city);
        order(json!({"build-trackside-station": {"at": at, "heading": 0.0}}));
    }
    let ids: Vec<usize> = (pair.open().built_stations().iter())
        .map(|station| station.id)
        .collect();
    pair.run(&["route", "--from", "1", "--to", "2"]);
    let session = pair.open();
    let offers = session.on_sale().expect("a market");
    let cars = vec!["Boxcar".to_string(); 4];
    let mut able = offers.iter().map(|offer| &offer.name);
    let engine = able.find(|name| session.check_buy(name, &cars).is_ok());
    order(json!({"buy-train": {"locomotive": engine.expect("one on sale"), "cars": cars}}));
    order(json!({"assign-schedule": {"train": 1, "stops": ids, "dwell_ticks": 5}}));
    order(json!({"issue-bond": {}}));
    order(json!({"sell-shares": {"shares": 1000}}));
    pair.step(1_150);
}

/// Three games as the version before companies could be bought (#433) played them, over
/// three year ends, with a line, a train, a bond and shares of the player's own: *East Coast,
/// USA*, whose two other companies lay lines, *Britain*, whose chairmen found two, and
/// *Pacific NW*, where nobody else ever comes. The digests are that version's own.
#[test]
fn a_game_made_before_mergers_keeps_its_companies_and_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the games made before mergers");
        return;
    };
    let games = [
        (
            "East Coast, USA",
            ["Richmond", "Petersburg"],
            Some(2),
            "519f5608dc56223dfd1dcb56e0412f84599905805619487920ac3ae92e2254e9",
            "f1eee9136ae91da6542d331f7140e9271f5478dcc692eb75d21a2de424bee2e3",
        ),
        (
            "Britain",
            ["London", "Brighton"],
            Some(2),
            "0cd92f467a04570376edf72afcef68d01a7b6b43ae69a2fc300b08528671c9cf",
            "fc37ec31678d91a15762c10a722731c58ede4c54039f4e90ab93017aafee1da7",
        ),
        (
            "Pacific NW",
            ["Seattle", "Tacoma"],
            None,
            "436db3df032734a9dca76936eb30cbba1c9bff4f871336c9db84afae753a0990",
            "446b8679ed4ae1a7d98e069c5f34c749ed40a625fe88a8521c2d5d494507b12d",
        ),
    ];
    for (map, cities, rivals, start, end) in games {
        let pair = Pair::new(&home, &format!("before-mergers-{}", cities[0]));
        let args = ["init", "--map", map, "--months", "500", "--seed", "7"];
        pair.run(&[&args[..], &["--costs"]].concat());
        let path = &pair.files()[0];
        let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
        let boot = old["boot"].as_object_mut().expect("boot");
        before_towns(boot);
        assert_eq!(boot.remove("rivals").is_some(), rivals.is_some(), "{map}");
        if let Some(version) = rivals {
            boot.insert("rivals".to_string(), json!(version));
        }
        with_the_first_money(boot);
        old["state_sha256"] = json!(start);
        let mut text = serde_json::to_string_pretty(&old).expect("JSON");
        text.push('\n');
        fs::write(path, text).expect("write");
        let begun = pair.run(&["resume", "--json"]);
        assert_eq!(begun["state_sha256"], start, "{map}");
        over_three_years(&pair, &cities);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
    }
}

/// The same three games as the version before towns gained and lost buildings (#494) played
/// them: theirs keep what they open with, and their digests are that version's own.
#[test]
fn a_game_made_before_towns_changed_keeps_its_buildings_and_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the games made before towns changed");
        return;
    };
    let games = [
        (
            "East Coast, USA",
            ["Richmond", "Petersburg"],
            "2c24bec0c33c78be7a5cd2dffb9f2879e55cb1b7371695b101a0c95a63b34108",
            "f53101b0735a9080dae32d347f4218c68fdbb74a12996362dda90dfb791b1d92",
        ),
        (
            "Britain",
            ["London", "Brighton"],
            "897fe617281a80ddc7576bdd077c9d1043f92d5f0052be4a96a827f53dddef78",
            "8179ddafdf0714a35864df7dff8cc4692217019c644fda34c32914df31a2f292",
        ),
        (
            "Pacific NW",
            ["Seattle", "Tacoma"],
            "a84fd7f4926ea1a0dfcd17b311ded81b4f54f842864946611c7c66e9e4ef8021",
            "056ebae34c713990bff09792fa9561fb5ebed6981be38e7ce5a2d4971f70c700",
        ),
    ];
    for (map, cities, start, end) in games {
        let pair = Pair::new(&home, &format!("before-towns-{}", cities[0]));
        let args = ["init", "--map", map, "--months", "500", "--seed", "7"];
        pair.run(&[&args[..], &["--costs"]].concat());
        let path = &pair.files()[0];
        let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
        assert_ne!(old["state_sha256"], start, "a new game is another");
        let boot = old["boot"].as_object_mut().expect("boot");
        assert_eq!(
            before_towns(boot),
            Some(json!(engine::freight::TOWNS_VERSION))
        );
        boot.insert("money".to_string(), json!(2));
        if let Some(rivals) = boot.get_mut("rivals") {
            *rivals = json!(3);
        }
        old["state_sha256"] = json!(start);
        let mut text = serde_json::to_string_pretty(&old).expect("JSON");
        text.push('\n');
        fs::write(path, text).expect("write");
        let buildings = pair
            .open()
            .freight()
            .expect("freight")
            .map()
            .buildings
            .len();
        over_three_years(&pair, &cities);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
        let session = pair.open();
        assert!(!session.towns_change());
        let freight = session.freight().expect("freight");
        assert_eq!(freight.standing().count(), buildings, "{map}");
    }
}

/// The same three games as the version before towns' sizes changed (#494) began and played
/// them, whose towns gain and lose buildings by the first version of the rules. The digests
/// are that version's own.
#[test]
fn a_game_made_before_sizes_changed_keeps_them_and_its_digests() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the games made before sizes changed");
        return;
    };
    let games = [
        (
            "East Coast, USA",
            ["Richmond", "Petersburg"],
            "737bc787bc166356064d2af678b59cc247777d77b1f74c7a595d730598d75d9f",
            "c5ff49f0212f3e24c13906e11abc5d3a59d395c8f066785257f860f0d661b85e",
        ),
        (
            "Britain",
            ["London", "Brighton"],
            "8cf4e180ede5340db76e041da2262bcb8d07595b91ac3536c629d079a308c34e",
            "fb0a460d2ebe642a6476db4a1cf8edb78585006170f3f1d4509b924b481f830f",
        ),
        (
            "Pacific NW",
            ["Seattle", "Tacoma"],
            "8910a54ada2b9922fb474302e47a6a859315c1ac7e96c1ba1bf57c488799ac80",
            "f422ae903d78ddda6b04f189af92114e5413dac08256b96c406855cfc1059ce7",
        ),
    ];
    for (map, cities, start, end) in games {
        let pair = Pair::new(&home, &format!("before-sizes-{}", cities[0]));
        let args = ["init", "--map", map, "--months", "500", "--seed", "7"];
        pair.run(&[&args[..], &["--costs"]].concat());
        let path = &pair.files()[0];
        let mut old: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("JSON");
        assert_ne!(old["state_sha256"], start, "a new game is another");
        (old["boot"]["towns"], old["boot"]["trains"]) = (json!(1), json!(2));
        let members = old["boot"].as_object_mut().expect("a boot");
        members.remove("level");
        members.remove("opening");
        members.remove("obstacles");
        before_shared_track(members);
        members.insert("rules".to_string(), json!(9));
        members.insert("events".to_string(), json!(1));
        members.insert("money".to_string(), json!(2));
        members.insert("bridges".to_string(), json!(1));
        members.remove("services");
        members.insert("freight".to_string(), json!(1));
        if let Some(rivals) = old["boot"].get_mut("rivals") {
            *rivals = json!(3);
        }
        old["state_sha256"] = json!(start);
        let mut text = serde_json::to_string_pretty(&old).expect("JSON");
        text.push('\n');
        fs::write(path, text).expect("write");
        over_three_years(&pair, &cities);
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], end, "{map}");
        let session = pair.open();
        let freight = session.freight().expect("freight");
        assert!(freight.towns_change() && freight.town_sizes().is_none());
    }
}

/// *East Coast, USA* over two year ends: the companies it starts with keep running while
/// chairmen can found their own. The report covers the companies in the resumed session.
#[test]
fn a_game_with_other_companies_is_saved_replayed_and_resumed() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game with other companies");
        return;
    };
    let pair = Pair::new(&home, "rivals");
    let map = "East Coast, USA";
    let begun = pair.run(&[
        "init", "--map", map, "--months", "500", "--seed", "7", "--costs",
    ]);
    let original = begun["rivals"].as_array().expect("the starting companies");
    assert_eq!(original.len(), 2);
    pair.settle();
    let mut whole = pair.open();
    for _ in 0..3 {
        pair.step(337);
    }
    let kept = pair.open();
    let resumed = pair.run(&["resume", "--json"]);
    let rivals = resumed["rivals"].as_array().expect("the companies");
    assert_eq!(rivals.len(), kept.rivals().len());
    for company in original {
        let one = rivals
            .iter()
            .find(|one| one["id"] == company["id"])
            .expect("the starting company is reported");
        assert_eq!(one["wound_up"], Value::Null, "{one}");
        assert!(one["trains"].as_u64().expect("trains") > 0, "{one}");
        assert!(one["loads"].as_f64().expect("loads") > 0.0, "{one}");
    }
    let made = whole.orders().len();
    for timed in &kept.orders()[made..] {
        whole.step_ticks(timed.at_tick - whole.tick());
        whole.apply(timed.order.clone()).expect("as before");
    }
    whole.step_ticks(kept.tick() - whole.tick());
    assert_eq!(whole.state_digest(), kept.state_digest());
    let digest = kept.state_digest();
    let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(resumed["state_sha256"], json!(digest));
}

/// *Dutchlantis* starts with what is left of two companies that were wound up: tunnels that
/// can be bought for two thirds of what they cost.
#[test]
fn what_stands_of_a_company_that_is_no_more_is_for_sale() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping what is left of companies");
        return;
    };
    let pair = Pair::new(&home, "remains");
    let map = "Dutchlantis";
    pair.run(&[
        "init", "--map", map, "--months", "500", "--seed", "7", "--costs",
    ]);
    pair.settle();
    let session = pair.open();
    let all = session.rivals();
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|one| one.ended.is_some() && one.miles > 0));
    let prices: Vec<Option<i64>> = (all.iter())
        .map(|one| session.price_of_what_is_left(one.id))
        .collect();
    let id = all[0].id;
    let price = prices[0].expect("a price");
    let pieces = session.track_count(None).pieces;
    let cash = session.player().cash;
    let buy = json!({"buy-railway": {"company": id}});
    pair.run(&["order", "--order", &buy.to_string()]);
    let session = pair.open();
    assert_eq!(session.player().cash, cash - price as f64);
    assert!(session.track_count(None).pieces > pieces);
    assert_eq!(session.others().len(), 1);
    pair.step(100);
    pair.run(&["resume", "--json"]);
}
