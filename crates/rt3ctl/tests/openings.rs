//! The towns of a new game, drawn from a number as the original draws them
//! (`docs/evidence/new-game-openings-v1.md`, #616). Needs `RT3_HOME`; the comparison with the
//! original's own start saves also `RT3_RIVALS_RUNS`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use engine::freight::{load, load_corrected, OpeningDraws, Placed, OPENING_VERSION};
use engine::money::Loss;
use engine::session::Outcome;
use engine::session::Session;
use rt3ctl::session_cmd::{
    new_imported_save_session, new_map_session, new_map_session_opened, SessionStore,
};
use serde_json::Value;

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the openings of new games");
    }
    home
}

/// A save of the original among the private runs, if this machine has it.
fn there(runs: &Path, save: &str) -> Option<PathBuf> {
    let path = runs.join(save);
    if !path.is_file() {
        eprintln!("no {save} there; skipping its comparison");
        return None;
    }
    Some(path)
}

/// A map of the installation, or a copy without the campaign's mark.
fn map_of(home: &Path, map: &str, single: bool) -> PathBuf {
    let path = home.join(format!("maps/{map}.gmp"));
    if !single {
        return path;
    }
    let mut bytes = fs::read(path).expect("a map");
    bytes[0x28] = 0;
    let folder = std::env::temp_dir().join(format!("rt3-single-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    let copy = folder.join(format!("{map}.gmp"));
    fs::write(&copy, bytes).expect("a copy");
    copy
}

/// The sizes of the towns that are no regions, by the list of a map or a save.
fn sizes(path: &Path) -> Vec<(bool, f32)> {
    let bytes = fs::read(path).expect("a map or save");
    let cities = rt3_kit::cities::read(&bytes).expect("its cities");
    let places = cities.records.iter().filter_map(|one| one.place());
    places.map(|place| (place.region, place.size)).collect()
}

fn of_session(session: &Session) -> Vec<f32> {
    let freight = session.freight().expect("freight");
    let sizes = freight.town_sizes().expect("towns that change");
    sizes.iter().map(|size| *size as f32).collect()
}

/// Every town of the original's new games has the size that its number gives, to the bit.
#[test]
fn towns_open_with_the_sizes_of_the_originals() {
    let Some(home) = home() else {
        return;
    };
    let Some(runs) = std::env::var_os("RT3_RIVALS_RUNS").map(PathBuf::from) else {
        eprintln!("RT3_RIVALS_RUNS unset; skipping the sizes of the original's towns");
        return;
    };
    for (map, save, number, towns) in [
        ("Germantown", "start-saves/st-Germantown-1.gms", 4485, 69),
        ("British Isles", "new-games/n1/start.gms", 314, 44),
        ("British Isles", "new-games/n2/start.gms", 1620, 44),
    ] {
        let Some(path) = there(&runs, save) else {
            continue;
        };
        let theirs = sizes(&path);
        let ours = new_map_session_opened(&home, map, 12, 7, true, number).expect("a game");
        let ours = of_session(&ours);
        assert_eq!(ours.len(), theirs.len(), "{save}");
        let pairs = ours.iter().zip(&theirs);
        let equal = pairs.filter(|(ours, (region, size))| !region && *ours == size);
        assert_eq!(equal.count(), towns, "{save}: towns of one size");
        assert_eq!(theirs.iter().filter(|(region, _)| !region).count(), towns);
    }
}

/// The buildings of the original's new games stand in the engine's, in the same order, each
/// of the same kind and size at the same place (`new-game-openings-v1.md`, *The buildings*).
#[test]
fn towns_open_with_the_buildings_of_the_originals() {
    let Some(home) = home() else {
        return;
    };
    let Some(runs) = std::env::var_os("RT3_RIVALS_RUNS").map(PathBuf::from) else {
        eprintln!("RT3_RIVALS_RUNS unset; skipping the buildings of the original's towns");
        return;
    };
    // How many of the original's, and how many are equal before the first that is not.
    for (map, save, number, theirs, equal) in [
        ("British Isles", "new-games/n2/start.gms", 1620, 520, 520),
        ("Germantown", "germantown/g1/start.gms", 314, 999, 999),
        ("France", "seats/seat-france-start.gms", 1620, 991, 991),
        ("Louisiana", "seats/seat-louisiana-start.gms", 314, 674, 674),
        (
            "Mississippi Valley",
            "seats/seat-mississippi-start.gms",
            1620,
            1222,
            1222,
        ),
        (
            "Coast to Coast",
            "seats/seat-coast-start.gms",
            1620,
            2763,
            2763,
        ),
        (
            "Alternate USA",
            "seats/seat-alternate-a-start.gms",
            314,
            2494,
            2494,
        ),
        (
            "Alternate USA",
            "seats/seat-alternate-b-start.gms",
            1620,
            2810,
            2810,
        ),
        // Kept back until the rules were done.
        ("Germany", "heldout/ht2.gms", 314, 1830, 1830),
        ("Mexico", "heldout/ht3.gms", 1620, 1589, 1589),
        ("Tex-Mex", "heldout/ht4.gms", 314, 894, 894),
        // Corrected by the program itself (`named-maps-v1.md`). After those it draws stand
        // four barracks more.
        ("Chicago to New York", "heldout/ht1.gms", 1620, 1075, 1071),
        // Drawn otherwise by the first version: at a port.
        ("British Isles", "new-games/n1/start.gms", 314, 513, 513),
        ("Italy", "start-saves/st-Italy-10.gms", 1199, 636, 636),
        ("Italy", "start-saves/st-Italy-12.gms", 1963, 666, 666),
        ("Italy", "start-saves/st-Italy-15.gms", 3109, 640, 640),
        ("Italy", "start-saves/st-Italy-19.gms", 1275, 643, 643),
        ("Italy", "start-saves/st-Italy-20.gms", 1657, 637, 637),
        ("Italy", "start-saves/st-Italy-6.gms", 3033, 650, 650),
        ("Germany", "start-saves/st-Germany-1.gms", 4485, 1877, 1877),
        ("Germany", "start-saves/st-Germany-2.gms", 4867, 1889, 1889),
        ("Germany", "start-saves/st-Germany-3.gms", 1887, 1850, 1850),
        (
            "South East USA",
            "start-saves/st-South_East_USA-1.gms",
            4485,
            1016,
            1016,
        ),
        // By a warehouse that stands on the map turned the other way round.
        (
            "Pacific Coastal",
            "start-saves/st-Pacific_Coastal-1.gms",
            314,
            677,
            677,
        ),
        // Maps of the campaign, whose towns vary less.
        ("Britain", "start-saves/st-Britain-1.gms", 4485, 566, 566),
        (
            "Crossing the Alps",
            "start-saves/st-Crossing_the_Alps-2.gms",
            4867,
            382,
            382,
        ),
        (
            "Germantown",
            "start-saves/st-Germantown-3.gms",
            1887,
            1047,
            1047,
        ),
        (
            "Orient Express",
            "start-saves/st-Orient_Express-1.gms",
            4485,
            956,
            956,
        ),
        (
            "Britain",
            "start-saves/campaign/person_Britain_2005.gmc",
            1620,
            548,
            548,
        ),
        (
            "Crossing the Alps",
            "start-saves/campaign/person_Alps_1.gmc",
            1620,
            356,
            356,
        ),
        // One that parts, with standing track.
        (
            "East Coast, USA",
            "seats/seat-east-start.gms",
            207,
            403,
            319,
        ),
    ] {
        let Some(path) = there(&runs, save) else {
            continue;
        };
        let original = load(&path, &home).expect("a save").map.buildings;
        let drawn = OpeningDraws::of(OPENING_VERSION, Some(number), 0);
        // This one was begun as a single scenario, with the campaign's mark cleared.
        let single = save.starts_with("germantown/");
        let ours = load_corrected(&map_of(&home, map, single), &home, true);
        let ours = ours.expect("a map").settled(0, drawn);
        let same = |(ours, theirs): &(&Placed, &Placed)| {
            let near = |a: f64, b: f64| (a - b).abs() < 0.01;
            (ours.kind, ours.size, ours.town) == (theirs.kind, theirs.size, theirs.town)
                && near(ours.x, theirs.x)
                && near(ours.z, theirs.z)
        };
        let first = ours.buildings.iter().zip(&original).take_while(same);
        assert_eq!((original.len(), first.count()), (theirs, equal), "{save}");
        if theirs == equal {
            assert_eq!(ours.buildings.len(), theirs, "{save}");
        }
    }
}

/// The seed gives the number, and a named one stands in its place: towns are the same by the
/// number, whatever the seed.
#[test]
fn a_seed_gives_the_number_the_towns_are_drawn_from() {
    let Some(home) = home() else {
        return;
    };
    let number = |seed| {
        let drawn = OpeningDraws::of(OPENING_VERSION, None, seed);
        drawn.expect("a number").number
    };
    assert_ne!(number(7), number(8));
    let by_seed = |seed| {
        of_session(&new_map_session(&home, "British Isles", 12, seed, true).expect("a game"))
    };
    let named = |seed, number| {
        let game = new_map_session_opened(&home, "British Isles", 12, seed, true, number);
        of_session(&game.expect("a game"))
    };
    let seven = by_seed(7);
    assert_ne!(seven, by_seed(8));
    assert_eq!(seven, named(7, number(7)));
    assert_eq!(seven, named(8, number(7)));
    // 22 percent at the most for a town of 50 to 200, and none is as on the map by rule.
    let map = sizes(&home.join("maps/British Isles.gmp"));
    for (size, (region, before)) in seven.iter().zip(&map) {
        let part = f64::from(*size) / f64::from(*before);
        let most = if *before < 50.0 { 0.281 } else { 0.221 };
        assert!((part - 1.0).abs() < if *region { 1e-9 } else { most });
    }
}

/// A kept game names the rules and the number where one was chosen, and opens again to the
/// same digest. A map that builds no towns takes no number.
#[test]
fn a_kept_game_names_its_opening() {
    let Some(home) = home() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3ctl-openings-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let init = |name: &str, map: &str, more: &[&str]| {
        let [checkpoint, log] = ["json", "jsonl"].map(|end| dir.join(format!("{name}.{end}")));
        let mut run = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
        run.args(["sim", "session", "init", "--checkpoint"])
            .arg(&checkpoint)
            .arg("--log")
            .arg(&log);
        run.args(["--map", map, "--months", "12", "--seed", "7", "--costs"]);
        let done = run.args(more).arg("--path").arg(&home).output().unwrap();
        (checkpoint, log, done)
    };
    for (name, more, number) in [
        ("seed", &[][..], None),
        ("named", &["--opening", "314"][..], Some(314)),
    ] {
        let (checkpoint, log, done) = init(name, "British Isles", more);
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "{said}");
        let kept: Value = serde_json::from_slice(&fs::read(&checkpoint).unwrap()).unwrap();
        assert_eq!(kept["boot"]["opening"], OPENING_VERSION);
        assert_eq!(kept["boot"]["opening_number"].as_u64(), number);
        SessionStore::open(checkpoint, log, Some(home.clone())).expect("it opens as it was kept");
    }
    for (name, map, number, why) in [
        ("low", "British Isles", "99", "from 100 to 5000"),
        ("west", "Go West!", "314", "draws no towns from a number"),
    ] {
        let (checkpoint, _, done) = init(name, map, &["--opening", number]);
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(!done.status.success() && said.contains(why), "{said}");
        assert!(!checkpoint.exists());
    }
    fs::remove_dir_all(&dir).unwrap();
}

/// The saves of *Italy* read: its list of building types is shorter, and the map is named with
/// its folder. A chairman who was warned in a save is dismissed at the end of its first year, as
/// the original's were on the same days.
#[test]
fn saves_of_the_first_lines_go_on_as_in_the_original() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the saves of the first lines");
        return;
    };
    let Some(runs) = std::env::var_os("RT3_RIVALS_RUNS").map(PathBuf::from) else {
        eprintln!("RT3_RIVALS_RUNS unset; skipping the saves of the first lines");
        return;
    };
    let go_on = |save: &str| {
        let path = there(&runs, save)?;
        Some(new_imported_save_session(&home, &path, 240, 7).expect(save))
    };
    if let Some(session) = go_on("first-line/it003-7.gms") {
        assert!(session.world().map_name.starts_with("Italy"));
        assert_eq!(session.player().cash.round(), 422_107.0);
    }
    for (save, lost) in [
        ("first-line/p4-1880.gms", 1880),
        ("first-line/p5-1880.gms", 1880),
        ("first-line/p5-1879.gms", 1880),
        ("first-line/b5-1854.gms", 1854),
    ] {
        let Some(mut session) = go_on(save) else {
            continue;
        };
        while session.company_lost().is_none() {
            session.step();
            assert!(session.date().expect("a date").year <= lost + 1, "{save}");
        }
        assert_eq!(session.company_lost(), Some(Loss::Dismissed), "{save}");
        let date = session.company_lost_on().expect("a day");
        // The scenario goes on without it (`money` 6), as in the original.
        assert_eq!(session.outcome(), Outcome::Pending, "{save}");
        assert_eq!((date.year, date.month), (lost, 12), "{save}");
    }
}
