//! Milestone 10 claim C7 (#284) on the installation's *Go West!*: the
//! objective read from the map's own events, and a scripted playthrough
//! through the session pair's log: two stations, the C6 route, a train
//! bought by catalogue names and a schedule between the stations, which
//! ends with a medal; the scenario then runs to its end with the medal kept.
//! The run needs the installation (`RT3_HOME`) and skips without it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::session::{Session, BUILT_STATION_BASE};
use engine::track::WorldPoint;
use rt3ctl::session_cmd::SessionStore;
use serde_json::Value;

fn home() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("RT3_HOME")?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3ctl-gowest-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir");
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn session_command(home: &Path, temp: &Temp, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["sim", "session"])
        .args(args)
        .arg("--checkpoint")
        .arg(temp.0.join("session.json"))
        .arg("--log")
        .arg(temp.0.join("orders.jsonl"))
        .arg("--path")
        .arg(home)
        .output()
        .expect("run rt3ctl")
}

fn summary(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    serde_json::from_str(text.lines().last().unwrap()).expect("a JSON summary")
}

/// The order's log form, as `serde_json` writes it: the argument must be
/// the canonical text.
fn build_order(at: WorldPoint) -> String {
    serde_json::to_string(&serde_json::json!({
        "build-station": {"at": [at[0], at[1]], "heading": 0.0}
    }))
    .unwrap()
}

fn open(home: &Path, temp: &Temp) -> Session {
    SessionStore::open(
        temp.0.join("session.json"),
        temp.0.join("orders.jsonl"),
        Some(home.to_path_buf()),
    )
    .map_err(|refusal| refusal.to_string())
    .expect("the pair opens")
    .session
}

/// The first legal point on a square spiral about `centre`, 23 units apart.
fn legal_point(session: &Session, centre: WorldPoint) -> WorldPoint {
    let mut candidates: Vec<WorldPoint> = Vec::new();
    for dx in -20_i32..=20 {
        for dz in -20_i32..=20 {
            candidates.push([
                centre[0] + 23.0 * f64::from(dx),
                centre[1] + 23.0 * f64::from(dz),
            ]);
        }
    }
    candidates.sort_by(|a, b| {
        engine::track::distance(*a, centre)
            .total_cmp(&engine::track::distance(*b, centre))
            .then(a[0].total_cmp(&b[0]))
            .then(a[1].total_cmp(&b[1]))
    });
    candidates
        .into_iter()
        .find(|at| session.check_station(*at, 0.0).is_ok())
        .expect("a legal point within 460 units of the city's marker")
}

/// The names of a map's events.
fn event_names(bytes: &[u8]) -> Vec<String> {
    let events = rt3_kit::events::read(bytes).expect("event collection");
    events
        .records
        .iter()
        .filter_map(|record| {
            let field = rt3_kit::events::name_bytes(record)?;
            let used = field.split(|byte| *byte == 0).next()?;
            Some(String::from_utf8_lossy(used).into_owned())
        })
        .collect()
}

#[test]
fn the_events_of_go_west_carry_its_objective() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the event structure check");
        return;
    };
    let mut with_medals = Vec::new();
    for entry in fs::read_dir(home.join("maps")).expect("maps") {
        let path = entry.expect("entry").path();
        if path
            .extension()
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("gmp"))
        {
            continue;
        }
        let bytes = fs::read(&path).expect("map");
        if rt3_kit::map::GmpMap::from_bytes(&path, &bytes).is_err() {
            continue;
        }
        let names = event_names(&bytes);
        if ["SP - Gold", "SP - Silver", "SP - Bronze", "SP - Lose"]
            .iter()
            .all(|needed| names.iter().any(|name| name == needed))
        {
            with_medals.push(path.file_stem().unwrap().to_string_lossy().into_owned());
        }
    }
    // Three maps carry the four medal events; only *Go West!* also names a
    // connection of two of its cities and a bronze year, so only it has an
    // objective here (the others need mechanics this release does not build).
    assert_eq!(with_medals.len(), 3, "{with_medals:?}");
    assert!(with_medals.contains(&"Go West!".to_string()));

    let bytes = fs::read(home.join("maps/Go West!.gmp")).unwrap();
    let names = event_names(&bytes);
    for expected in [
        "SP - Gold",
        "SP - Silver",
        "SP - Bronze",
        "SP - Lose",
        "Boston/Buffalo",
        "Ny & Boston",
        "No Gold for J00",
        "No Silver for J00",
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "{expected}: {names:?}"
        );
    }
}

#[test]
fn a_scripted_playthrough_of_go_west_ends_with_a_medal_that_the_scenario_keeps() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the Go West! playthrough");
        return;
    };
    let temp = Temp::new();
    let started = summary(session_command(
        &home,
        &temp,
        &["init", "--map", "Go West!", "--months", "400"],
    ));
    assert_eq!(started["date"], "January 1840");
    assert_eq!(started["outcome"], "pending");
    let session = open(&home, &temp);
    // By its own rules since the owner's decision of 2026-12-23 (#388).
    assert!(session.objective().is_none() && session.scenario_rules().is_some());
    assert_eq!(started["not_judged"], serde_json::json!([]));
    let city = |name: &str| {
        session
            .places()
            .iter()
            .find(|place| place.name == name)
            .expect("a city")
            .at
    };

    // Two stations, one serving each city.
    for name in ["Boston", "Buffalo"] {
        let at = legal_point(&open(&home, &temp), city(name));
        summary(session_command(
            &home,
            &temp,
            &["order", "--order", &build_order(at)],
        ));
    }
    let session = open(&home, &temp);
    let stations = session.built_stations();
    assert_eq!(stations[0].serves, ["Boston"]);
    assert_eq!(stations[1].serves, ["Buffalo"]);

    // The C6 route between the stations, laid by the route command: one
    // `BuildTrackPath` order from a connection point to the other's.
    summary(session_command(
        &home,
        &temp,
        &["route", "--from", "1", "--to", "2"],
    ));
    let session = open(&home, &temp);
    let stations = session.built_stations();
    let [path] = session.network().paths() else {
        panic!("one path was laid");
    };
    assert!(path.len() > 50, "{} vertices", path.len());
    let joins = session.network().joins()[0];
    assert!(matches!(
        joins,
        [
            Some(engine::track::Join::Station { station: a, .. }),
            Some(engine::track::Join::Station { station: b, .. }),
        ] if a == stations[0].id && b == stations[1].id
    ));
    let last = session.orders().last().expect("the route order");
    assert!(matches!(
        last.order,
        engine::session::SessionOrder::BuildTrackPath(_)
    ));
    for args in [
        ["route", "--from", "1", "--to", "2"],
        ["route", "--from", "1", "--to", "3"],
    ] {
        let refused = session_command(&home, &temp, &args);
        assert!(!refused.status.success(), "{args:?}");
    }
    let laid = summary(session_command(&home, &temp, &["resume", "--json"]));
    assert_eq!(laid["outcome"], "pending", "it is judged as the month ends");

    // A train by catalogue names, and a schedule between the stations.
    let buy = serde_json::to_string(&serde_json::json!({
        "buy-train": {"cars": ["Boxcar", "Boxcar"], "locomotive": "Planet Loco"}
    }))
    .unwrap();
    summary(session_command(&home, &temp, &["order", "--order", &buy]));
    let schedule = serde_json::to_string(&serde_json::json!({
        "assign-schedule": {
            "dwell_ticks": 5,
            "stops": [BUILT_STATION_BASE, BUILT_STATION_BASE + 1],
            "train": 1,
        }
    }))
    .unwrap();
    let connected = summary(session_command(
        &home,
        &temp,
        &["order", "--order", &schedule],
    ));
    assert_eq!(connected["outcome"], "pending");
    let judged = summary(session_command(&home, &temp, &["step", "--ticks", "30"]));
    assert_eq!(judged["outcome"], "gold in January 1840");
    assert_eq!(judged["date"], "February 1840");

    // Past every date of the scenario the medal is kept, and the game goes on.
    let ended = summary(session_command(&home, &temp, &["step", "--ticks", "9770"]));
    assert_eq!(ended["finished"], false);
    assert_eq!(ended["date"], "March 1867");
    assert_eq!(ended["outcome"], "gold in January 1840");

    // The pair resumes to the same digest, outcome and all.
    let resumed = summary(session_command(&home, &temp, &["resume", "--json"]));
    assert_eq!(resumed["state_sha256"], ended["state_sha256"]);
    assert_eq!(resumed["outcome"], "gold in January 1840");
    let session = open(&home, &temp);
    assert!(session.player().trips >= 1, "the train ran");
    let (_, schedule) = session.player_route().expect("the route");
    assert_eq!(schedule.stops[0].station.label, "Boston Station");
    assert_eq!(schedule.stops[1].station.label, "Buffalo Station");
}

/// The original's dates, by track alone: bronze still in December 1865, lost as
/// January 1866 begins. A game started before the decision keeps its rule and the
/// digest its version gave it.
#[test]
fn go_west_is_judged_before_1866_and_an_older_game_as_it_was() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the dates of Go West!");
        return;
    };
    // 26 years of 12 months of 30 ticks: the end of December 1865.
    const END: u64 = 26 * 12 * 30;
    let temp = Temp::new();
    summary(session_command(
        &home,
        &temp,
        &["init", "--map", "Go West!", "--months", "400"],
    ));
    let to = |ticks: u64| {
        let ticks = ticks.to_string();
        summary(session_command(&home, &temp, &["step", "--ticks", &ticks]))
    };
    for name in ["Boston", "Buffalo"] {
        let session = open(&home, &temp);
        let places = session.places();
        let city = places.iter().find(|p| p.name == name).expect("a city").at;
        let order = build_order(legal_point(&session, city));
        summary(session_command(&home, &temp, &["order", "--order", &order]));
    }
    assert_eq!(to(END - 1)["outcome"], "pending");
    summary(session_command(
        &home,
        &temp,
        &["route", "--from", "1", "--to", "2"],
    ));
    assert_eq!(to(1)["outcome"], "bronze in December 1865");

    let late = Temp::new();
    summary(session_command(
        &home,
        &late,
        &["init", "--map", "Go West!", "--months", "400"],
    ));
    let ticks = END.to_string();
    let lost = summary(session_command(&home, &late, &["step", "--ticks", &ticks]));
    assert_eq!(lost["outcome"], "lost in January 1866");

    let old = Temp::new();
    let args = [
        "init", "--map", "Go West!", "--months", "400", "--seed", "7",
    ];
    summary(session_command(&home, &old, &args));
    let path = old.0.join("session.json");
    let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["boot"].as_object_mut().unwrap().remove("rules");
    let digest = "7b172af5fb4318f1a09be5e761ac94663b6c5f43ecf688a30422d2b15acbf257";
    value["state_sha256"] = digest.into();
    let text = serde_json::to_string_pretty(&value).unwrap() + "\n";
    fs::write(&path, text).unwrap();
    let resumed = summary(session_command(&home, &old, &["resume", "--json"]));
    assert_eq!(resumed["state_sha256"], digest);
    let session = open(&home, &old);
    let objective = session
        .objective()
        .expect("the objective it was started with");
    assert_eq!(objective.bronze, 1866);
}

/// The digests of a log are taken beside the replay (#391); each is still
/// checked, and the fault that is named is the first in the log.
#[test]
fn a_changed_log_line_is_refused_and_the_first_is_named() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the changed log lines");
        return;
    };
    let temp = Temp::new();
    let args = ["init", "--map", "Go West!", "--months", "400"];
    summary(session_command(&home, &temp, &args));
    for months in 401..421 {
        let order = format!("{{\"set-horizon\":{{\"months\":{months}}}}}");
        summary(session_command(&home, &temp, &["order", "--order", &order]));
    }
    let files = ["session.json", "orders.jsonl"].map(|name| temp.0.join(name));
    let [checkpoint, log] = files.each_ref().map(|path| fs::read(path).unwrap());
    // Changes lines and binds the checkpoint to the changed log.
    let change = |changes: &[(usize, &str, Value)]| {
        let text = String::from_utf8(log.clone()).unwrap();
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        for (seq, field, value) in changes {
            let mut line: Value = serde_json::from_str(&lines[*seq]).unwrap();
            assert_eq!(line["seq"], *seq);
            line[*field] = value.clone();
            lines[*seq] = line.to_string();
        }
        let text = lines.join("\n") + "\n";
        let mut bound: Value = serde_json::from_slice(&checkpoint).unwrap();
        let digest = rt3_kit::save::sha256(text.as_bytes());
        let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        bound["log_sha256"] = digest.into();
        fs::write(&files[1], text).unwrap();
        fs::write(
            &files[0],
            serde_json::to_string_pretty(&bound).unwrap() + "\n",
        )
        .unwrap();
        let output = session_command(&home, &temp, &["resume", "--json"]);
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };
    assert!(change(&[]).0, "as it was, it opens");
    let wrong = || Value::from("0".repeat(64));
    let refused = serde_json::json!({"set-horizon": {"months": 2}});
    for (changes, line, words) in [
        (vec![(3, "state_sha256", wrong())], 3, "does not match"),
        (vec![(20, "state_sha256", wrong())], 20, "does not match"),
        (vec![(5, "order", refused.clone())], 5, "was refused"),
        (
            vec![(3, "state_sha256", wrong()), (5, "order", refused)],
            3,
            "does not match",
        ),
        (
            vec![(9, "state_sha256", wrong()), (4, "state_sha256", wrong())],
            4,
            "does not match",
        ),
    ] {
        let (opened, said) = change(&changes);
        assert!(!opened, "{changes:?}");
        assert!(
            said.contains(&format!("log line {line}: ")) && said.contains(words),
            "{said}"
        );
    }
}
