//! Who else is there as a new game begins, and when they found a company, held against the
//! original's own new games of *British Isles* (`docs/evidence/rivals-building-v1.md`, *How a
//! new game seats its players*). Needs `RT3_HOME`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use engine::services::{along_a_line, places_along, Serves};
use engine::session::{Refusal, Session, SessionOrder};
use engine::standing::Service;
use engine::track::Refusal as TrackRefusal;
use rt3ctl::session_cmd::{
    new_map_session, new_map_session_of_rivals, new_map_session_opened, route_order, SessionStore,
};
use serde_json::Value;

fn british_isles(seed: u64) -> Option<Session> {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the start of British Isles");
        return None;
    };
    Some(new_map_session(Path::new(&home), "British Isles", 1_200, seed, true).expect("a start"))
}

/// The wait of 45 days at the least is a chairman's own (`+0x1e5`), and the end of a company
/// does not shorten it. Two of the map's are wound up as the game begins; in the original's saves
/// the chairman of one keeps his 62 days.
#[test]
fn nobody_founds_a_company_in_the_first_45_days() {
    for seed in [7, 8, 9] {
        let Some(mut session) = british_isles(seed) else {
            return;
        };
        // The map's month has 28 days and a month of this session takes 30 ticks.
        for _ in 0..45 * 30 / 28 {
            session.step();
            let names: Vec<_> = session.rivals().into_iter().map(|one| one.name).collect();
            assert!(
                names.is_empty(),
                "seed {seed}: {names:?} at tick {}",
                session.tick()
            );
        }
    }
}

/// A seat that the map calls optional is empty unless the player fills it (`0x004374ba`): in the
/// original's new games of the map its third chairman is not in use.
#[test]
fn an_optional_chairman_is_not_there() {
    let Some(mut session) = british_isles(7) else {
        return;
    };
    while session.month() < 24 {
        session.step();
        let all = session.rivals();
        let there = all
            .iter()
            .any(|one| one.chairman == Some("Sir John Forrest"));
        assert!(!there, "month {}", session.month());
    }
}

#[test]
fn a_game_kept_before_seating_replays_with_its_original_chairmen() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the kept British Isles game");
        return;
    };
    let pair = Pair::new("kept");
    let checkpoint = include_bytes!("../../../tools/fixtures/session-rivals-3/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-rivals-3/orders.jsonl");
    fs::write(&pair.checkpoint, checkpoint).unwrap();
    fs::write(&pair.log, log).unwrap();
    let Pair {
        checkpoint, log, ..
    } = &pair;
    let opened = SessionStore::open(checkpoint.clone(), log.clone(), Some(home))
        .expect("the kept pair opens");
    assert_eq!(opened.session.tick(), 60);
    assert_eq!(opened.session.horizon_months(), Some(36));
    assert!(opened
        .session
        .rivals()
        .iter()
        .any(|one| one.name == "Cardiff & Newton Railway"));
}

#[test]
fn a_game_kept_before_town_loads_replays_with_its_original_builders() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the kept Germantown game");
        return;
    };
    let pair = Pair::new("kept-town-loads");
    let checkpoint = include_bytes!("../../../tools/fixtures/session-rivals-4/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-rivals-4/orders.jsonl");
    fs::write(&pair.checkpoint, checkpoint).unwrap();
    fs::write(&pair.log, log).unwrap();
    let saved: Value = serde_json::from_slice(checkpoint).unwrap();
    assert_eq!(saved["boot"]["rivals"], 4);
    let opened = SessionStore::open(
        pair.checkpoint.clone(),
        pair.log.clone(),
        Some(home.clone()),
    )
    .expect("the kept pair opens at its saved digest");
    assert_eq!(opened.session.tick(), 420);
    assert_eq!(opened.session.rivals().len(), 4);
    let new = new_map_session(&home, "Germantown", 30, 100, true).expect("a new game");
    assert!(new
        .freight()
        .unwrap()
        .state()
        .lines()
        .any(|line| line.starts_with("town-loads ")));
    drop(opened);
    SessionStore::open(pair.checkpoint.clone(), pair.log.clone(), Some(home))
        .expect("a kept pair can still use the old warm-up after a new boot");
}

/// Games begun when a rival paid for a line once, when the engine looked for its way, and
/// when it saw no river above sea level, and when its trains were served at its stations,
/// go on so: four first lines each, over a year's end.
#[test]
fn games_kept_with_older_rules_of_lines_replay() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the kept Germantown games");
        return;
    };
    let kept: [(u64, &[u8], &[u8]); 5] = [
        (
            6,
            include_bytes!("../../../tools/fixtures/session-rivals-6/checkpoint.json"),
            include_bytes!("../../../tools/fixtures/session-rivals-6/orders.jsonl"),
        ),
        (
            7,
            include_bytes!("../../../tools/fixtures/session-rivals-7/checkpoint.json"),
            include_bytes!("../../../tools/fixtures/session-rivals-7/orders.jsonl"),
        ),
        (
            8,
            include_bytes!("../../../tools/fixtures/session-rivals-8/checkpoint.json"),
            include_bytes!("../../../tools/fixtures/session-rivals-8/orders.jsonl"),
        ),
        (
            9,
            include_bytes!("../../../tools/fixtures/session-rivals-9/checkpoint.json"),
            include_bytes!("../../../tools/fixtures/session-rivals-9/orders.jsonl"),
        ),
        (
            10,
            include_bytes!("../../../tools/fixtures/session-rivals-10/checkpoint.json"),
            include_bytes!("../../../tools/fixtures/session-rivals-10/orders.jsonl"),
        ),
    ];
    for (version, checkpoint, log) in kept {
        let pair = Pair::new(&format!("kept-rivals-{version}"));
        fs::write(&pair.checkpoint, checkpoint).unwrap();
        fs::write(&pair.log, log).unwrap();
        let saved: Value = serde_json::from_slice(checkpoint).unwrap();
        assert_eq!(saved["boot"]["rivals"], version);
        let opened = SessionStore::open(
            pair.checkpoint.clone(),
            pair.log.clone(),
            Some(home.clone()),
        )
        .expect("the kept pair opens at its saved digest");
        assert_eq!(opened.session.tick(), 600);
        assert_eq!(opened.session.rivals().len(), 4);
    }
}

/// Along the first lines of *Germantown* stand a shed and a tower, or two on a long one, by
/// the share of the way where the original's stand, and the trains are served there.
#[test]
fn rivals_build_their_towers_where_the_originals_do_and_stop_at_them() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the rivals' towers");
        return;
    };
    let mut game = new_map_session(&home, "Germantown", 1_200, 100, true).expect("a new game");
    let mut least = 1.0_f64;
    let mut stops = 0;
    while game.month() < 30 {
        if let Some(asked) = game.asked() {
            let event = asked.event.id;
            let answer = SessionOrder::AnswerChoice { event, answer: 1 };
            game.apply(answer).expect("answered");
        }
        game.step();
        for train in game.rivals().iter().flat_map(|one| &one.trains) {
            let haul = train.haul.expect("a haul");
            least = least.min(haul.water).min(haul.oil);
            stops += usize::from(haul.is_served());
        }
    }
    assert!(least > 0.35 && stops > 100, "{least} {stops}");
    assert_eq!(game.others().len(), 4);
    for one in game.others() {
        let count = |service| {
            one.buildings
                .iter()
                .filter(|b| b.service == service)
                .count()
        };
        // Each line has its own: the first came with two stations, a later one with one.
        let lines = count(Service::Station(0)) + count(Service::Station(1));
        let lines = lines + count(Service::Station(2)) - 1;
        let (towers, sheds) = (count(Service::Tower), count(Service::Shed));
        assert!(
            towers >= lines && sheds >= lines,
            "{}: {lines} {towers} {sheds}",
            one.name
        );
        let pieces = one.count().pieces;
        if lines == 1 {
            assert_eq!(
                towers,
                along_a_line(Serves::Tower, pieces, 1850),
                "{pieces}"
            );
            assert_eq!(sheds, along_a_line(Serves::Shed, pieces, 1850), "{pieces}");
        }
    }
    // The pieces of the four lines of g1 and one of h1, and where theirs stand.
    for (pieces, shed, towers) in [
        (120, 51, vec![63]),
        (172, 73, vec![90]),
        (126, 53, vec![66]),
        (113, 47, vec![58]),
        (212, 106, vec![70, 140]),
    ] {
        let near = |ours: Vec<usize>, theirs: &[usize]| {
            assert_eq!(ours.len(), theirs.len());
            let apart = ours.iter().zip(theirs).map(|(a, b)| a.abs_diff(*b));
            assert!(apart.max() <= Some(2), "{pieces}: {ours:?} {theirs:?}");
        };
        let count = |serves| along_a_line(serves, pieces, 1850);
        let (sheds, all) = (count(Serves::Shed), count(Serves::Tower));
        near(places_along(Serves::Shed, sheds, all, pieces), &[shed]);
        near(places_along(Serves::Tower, all, sheds, pieces), &towers);
    }
}

/// A later line leaves the railway in the open country and goes to a town that no other
/// company serves (`rivals` 11), as in the original's three games of ten years.
#[test]
fn a_later_line_leaves_from_the_country_for_a_town_of_its_own() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the rivals' later lines");
        return;
    };
    const CELL: f64 = 92.0;
    let mut later = 0;
    // With houses in the way fewer lay one so soon; in these two starts somebody does. In ten
    // years 29 of 256 companies do, on the openings 314 and 1620 with the starts 7 to 38, and
    // 21 did before `opening` 2, when these starts were 8 and 10. In the original 2 of 12 did.
    for seed in [16, 17] {
        let game = new_map_session_opened(&home, "Germantown", 1_200, seed, true, 314);
        let mut game = game.expect("a new game");
        while game.month() < 60 {
            if let Some(asked) = game.asked() {
                let event = asked.event.id;
                let answer = SessionOrder::AnswerChoice { event, answer: 1 };
                game.apply(answer).expect("answered");
            }
            game.step();
        }
        let away = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) / CELL;
        let stations: Vec<(u32, [f64; 2])> = (game.others().iter())
            .flat_map(|one| {
                one.buildings
                    .iter()
                    .map(move |building| (one.company, building))
            })
            .filter(|(_, building)| matches!(building.service, Service::Station(_)))
            .map(|(company, building)| (company, building.at))
            .collect();
        for (index, (company, at)) in stations.iter().enumerate() {
            let others = stations[index + 1..].iter().filter(|one| one.0 != *company);
            assert!(others.clone().all(|one| away(one.1, *at) > 5.0), "{seed}");
        }
        // The first line has two stations of its own at its ends, and a later one has one.
        for one in game.others() {
            let ends = |line: &engine::standing::Line| {
                let points = line.points();
                [points[0], points[points.len() - 1]]
            };
            let all = one.lines.iter().map(ends);
            // Not the track that a station brings along.
            for ends in all.filter(|ends| away(ends[0], ends[1]) > 10.0).skip(1) {
                let near = |end: [f64; 2]| {
                    let towns = game.places().iter().map(|town| away(town.at, end));
                    towns.fold(f64::INFINITY, f64::min)
                };
                let apart = ends.map(near);
                assert!(
                    apart[0].max(apart[1]) >= 6.4,
                    "{seed} {}: {apart:?}",
                    one.name
                );
            }
        }
        let own = |company: u32| stations.iter().filter(|one| one.0 == company).count();
        later += (game.others().iter())
            .filter(|one| own(one.company) > 2)
            .count();
    }
    assert!(later > 0, "nobody laid a later line");
}

/// A game begun when only water at sea level was water keeps the player's line straight over
/// Lake Winnebago, and its digest (#613). In a new game of 1850 no bridge crosses that lake:
/// the order is refused, and the search goes round.
#[test]
fn a_game_kept_with_a_line_over_a_lake_replays_and_a_new_one_goes_round() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game kept with a line over a lake");
        return;
    };
    let pair = Pair::new("kept-bridges-1");
    let checkpoint = include_bytes!("../../../tools/fixtures/session-bridges-1/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-bridges-1/orders.jsonl");
    fs::write(&pair.checkpoint, checkpoint).unwrap();
    fs::write(&pair.log, log).unwrap();
    let saved: Value = serde_json::from_slice(checkpoint).unwrap();
    assert_eq!(saved["boot"]["bridges"], 1);
    let kept = SessionStore::open(
        pair.checkpoint.clone(),
        pair.log.clone(),
        Some(home.clone()),
    )
    .expect("the kept pair opens at its saved digest")
    .session;
    assert_eq!(kept.tick(), 60);
    let orders: Vec<_> = kept.orders().iter().map(|one| one.order.clone()).collect();
    let [before @ .., line] = &orders[..] else {
        panic!("no order");
    };

    let mut new = new_map_session(&home, "Germantown", 36, 100, true).expect("a new game");
    for order in before {
        new.apply(order.clone()).expect("the same");
    }
    let refused = new.apply(line.clone());
    let Err(Refusal::Track(TrackRefusal::OpenWater { year, .. })) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(year, 1850);
    let SessionOrder::BuildTrackPath(round) = route_order(&new, 1, 2).expect("round the lake")
    else {
        panic!("another order");
    };
    let straight = kept.network().paths().last().expect("a line");
    let length = |points: &[[f64; 2]]| engine::track::path_length(points);
    assert!(length(&round.points) > 1.3 * length(straight));
}

/// *Germantown* as the program of before kept it after fourteen months, with the trains of four
/// companies on their lines: they brake over five pieces of track as they did, and new games'
/// over three (#567). Both digests are that program's.
#[test]
fn a_game_kept_with_the_third_rules_of_trains_goes_on_as_it_was() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the game kept with the third rules of trains");
        return;
    };
    let pair = Pair::new("kept-trains-3");
    let checkpoint = include_bytes!("../../../tools/fixtures/session-trains-3/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-trains-3/orders.jsonl");
    fs::write(&pair.checkpoint, checkpoint).unwrap();
    fs::write(&pair.log, log).unwrap();
    let saved: Value = serde_json::from_slice(checkpoint).unwrap();
    assert_eq!(saved["boot"]["trains"], 3);
    let mut game = SessionStore::open(pair.checkpoint.clone(), pair.log.clone(), Some(home))
        .expect("the kept pair opens at its saved digest")
        .session;
    assert_eq!(game.tick(), 420);
    assert!(game.rivals().iter().any(|one| !one.trains.is_empty()));
    for _ in 0..60 {
        game.step();
    }
    let digest: String = (game.state_digest().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        digest,
        "38d38421b1165dffffa5fe053fcc90e875bc2facc3683fd453778f51a985129f"
    );
}

#[test]
fn the_cli_keeps_the_number_of_added_computer_players_in_both_files() {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping computer player setup");
        return;
    };
    let pair = Pair::new("added");
    let run = |operation: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
            .args(["sim", "session", operation, "--checkpoint"])
            .arg(&pair.checkpoint)
            .arg("--log")
            .arg(&pair.log)
            .arg("--path")
            .arg(&home)
            .args(args)
            .output()
            .unwrap()
    };
    let init = |count, costs| {
        let mut args = vec![
            "--map",
            "Eastern China",
            "--months",
            "24",
            "--computer-players",
            count,
        ];
        if costs {
            args.push("--costs");
        }
        run("init", &args)
    };
    for (count, costs, error) in [
        ("4", true, "at most 3"),
        ("1", false, "require a game with costs"),
    ] {
        let result = init(count, costs);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains(error));
        assert!(!pair.checkpoint.exists() && !pair.log.exists());
    }
    let started = init("1", true);
    assert!(
        started.status.success(),
        "{}",
        String::from_utf8_lossy(&started.stderr)
    );
    let checkpoint =
        || serde_json::from_slice::<Value>(&fs::read(&pair.checkpoint).unwrap()).unwrap();
    assert_eq!(checkpoint()["boot"]["computer_players"], 1);
    assert_eq!(
        checkpoint()["boot"]["rivals"],
        engine::rivals::RIVALS_VERSION
    );
    let log = fs::read_to_string(&pair.log).unwrap();
    let header: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(header["computer_players"], 1);
    assert!(run("set-horizon", &["--months", "36"]).status.success());
    assert_eq!(checkpoint()["boot"]["computer_players"], 1);
    assert!(run("resume", &["--json"]).status.success());
    let log = fs::read_to_string(&pair.log).unwrap();
    fs::write(
        &pair.log,
        log.replacen("\"computer_players\":1", "\"computer_players\":2", 1),
    )
    .unwrap();
    let mismatched = run("resume", &["--json"]);
    assert!(!mismatched.status.success());
    assert!(String::from_utf8_lossy(&mismatched.stderr).contains("header line"));
}

struct Pair {
    dir: PathBuf,
    checkpoint: PathBuf,
    log: PathBuf,
}

impl Pair {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("rt3-rivals-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self {
            checkpoint: dir.join("checkpoint.json"),
            log: dir.join("orders.jsonl"),
            dir,
        }
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// *Mississippi Valley* leaves the seats of its two chairmen open. By `rivals` 12 each has a
/// character of those the map's maker checked, by the game's seed; before, none.
#[test]
fn open_seats_get_a_character_that_the_map_allows() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the open seats");
        return;
    };
    let map = fs::read(home.join("maps/Mississippi Valley.gmp")).expect("the map");
    let pool = rt3_kit::rivals::pool(&map);
    // Those of a second and of a first game of the original are among them.
    assert!([25, 20, 17, 4, 27, 26, 7, 5, 18, 16, 11]
        .iter()
        .all(|one| pool.contains(one)));
    let founders = |seed, version| {
        let map = "Mississippi Valley";
        let game = new_map_session_of_rivals(&home, map, seed, version);
        let mut session = game.expect("a new game");
        while session.month() < 12 && session.rivals().len() < 2 {
            session.step();
        }
        let all: Vec<_> = (session.rivals().iter())
            .map(|one| (one.player, one.character))
            .collect();
        assert!(!all.is_empty(), "nobody founded a company");
        all
    };
    for (_, character) in founders(7, engine::rivals::SEARCH_VERSION) {
        assert_eq!(character, Some(0));
    }
    let mut seen = std::collections::BTreeSet::new();
    for seed in [7, 8, 9] {
        let all = founders(seed, engine::rivals::DRAWN_VERSION);
        let drawn: Vec<u8> = all.iter().filter_map(|(_, character)| *character).collect();
        assert!(drawn.iter().all(|one| pool.contains(one)), "{drawn:?}");
        assert!(drawn.windows(2).all(|two| two[0] != two[1]), "{drawn:?}");
        seen.extend(drawn);
    }
    assert!(seen.len() > 2, "the seed draws them: {seen:?}");
}
