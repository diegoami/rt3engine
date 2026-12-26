//! What the original corrects of its own maps as it opens them for a new game
//! (`docs/evidence/named-maps-v1.md`, #604). Needs `RT3_HOME`; the comparison with the
//! original's own start save also `RT3_RIVALS_RUNS`.

use std::fs;
use std::path::PathBuf;

use engine::freight::load;
use rt3_kit::corrections::{correct_events, corrected};
use rt3_kit::events::read_scenario;
use rt3_kit::events::scenario::{Scenario, Tested};
use rt3_kit::{cities, territories};
use rt3ctl::session_cmd::{new_map_session, SessionStore};

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the corrections of named maps");
    }
    home
}

fn map(home: &std::path::Path, name: &str) -> Vec<u8> {
    fs::read(home.join(format!("maps/{name}.gmp"))).expect("a shipped map")
}

/// The events of a map before and after, and that no other event was touched.
fn events(bytes: &[u8], name: &str, touched: &[usize]) -> [Scenario; 2] {
    let before = read_scenario(bytes).expect("events");
    let mut after = before.clone();
    assert_eq!(
        correct_events(name, bytes, &mut after),
        touched.len(),
        "{name}"
    );
    for (before, after) in before.events.iter().zip(&after.events) {
        assert_eq!(before != after, touched.contains(&before.id), "{name}");
    }
    // A corrected map holds nothing to correct any more.
    assert_eq!(correct_events(name, bytes, &mut after.clone()), 0, "{name}");
    [before, after]
}

#[test]
fn events_are_corrected_as_the_original_corrects_them() {
    let Some(home) = home() else {
        return;
    };
    let bytes = map(&home, "New Beginnings");
    let [before, after] = events(&bytes, "New Beginnings", &[1, 2, 3]);
    let tested = |all: &Scenario, id| all.events.iter().find(|one| one.id == id).unwrap().players;
    for id in [1, 2, 3] {
        assert_eq!(tested(&before, id), Tested::All);
        assert_eq!(tested(&after, id), Tested::Human);
    }

    let bytes = map(&home, "Germany");
    let [_, after] = events(&bytes, "Germany", &[7]);
    let one = after.events.iter().find(|one| one.id == 7).unwrap();
    assert_eq!(one.companies, Tested::Human);

    let bytes = map(&home, "Germantown");
    let [_, after] = events(&bytes, "Germantown", &[10]);
    let one = after.events.iter().find(|one| one.id == 10).unwrap();
    assert_eq!(one.effects[1].effects[0].value, 170_000);
    // As the answer says.
    assert!(one.answers[1].starts_with(b"$170k"));

    let bytes = map(&home, "South East Australia");
    let [_, after] = events(&bytes, "South East Australia", &[8]);
    let one = after.events.iter().find(|one| one.id == 8).unwrap();
    assert_eq!(one.effects[0].effects[1].value, 3);

    // By its name alone, and by its own events alone.
    let mut other = read_scenario(&bytes).unwrap();
    assert_eq!(correct_events("Germantown", &bytes, &mut other), 0);
    assert_eq!(correct_events("Britain", &bytes, &mut other), 0);
}

/// *New Beginnings* began to give the person gold when a rival was worth $25 million. A new
/// game has the correction, and says so by the version of its rules.
#[test]
fn a_new_game_is_judged_by_the_corrected_events() {
    let Some(home) = home() else {
        return;
    };
    let session = new_map_session(&home, "New Beginnings", 12, 8, true).expect("a game");
    let rules = session.scenario_rules().expect("rules");
    assert_eq!(rules.version, engine::session::RULES_VERSION);
    let mut scenario = read_scenario(&map(&home, "New Beginnings")).unwrap();
    assert_ne!(rules.rules, engine::rules::Rules::new(scenario.clone()));
    let bytes = map(&home, "New Beginnings");
    correct_events("New Beginnings", &bytes, &mut scenario);
    assert_eq!(rules.rules, engine::rules::Rules::new(scenario));
}

#[test]
fn a_border_in_france_goes_to_france() {
    let Some(home) = home() else {
        return;
    };
    let bytes = map(&home, "France");
    let after = corrected("France", &bytes).expect("a correction");
    assert_eq!(after.len(), bytes.len());
    let [old, new] = [&bytes, &after].map(|bytes| territories::read_map(bytes).unwrap());
    let mut moved = 0;
    for row in 0..old.rows {
        for col in 0..old.cols {
            let [old, new] = [&old, &new].map(|map| map.cell(col, row).unwrap());
            if old != new {
                moved += 1;
                assert_eq!((old >> 3, new >> 3, old & 7), (5, 1, new & 7));
                assert!((350..=430).contains(&col) && (277..375).contains(&row));
            }
        }
    }
    println!("{moved} cells");
    let bytes_changed = bytes.iter().zip(&after).filter(|(a, b)| a != b).count();
    assert_eq!(bytes_changed, moved);
    assert!(moved > 0);
    assert!(corrected("France", &after).is_none());
}

/// Louisville and the cells of all towns are as in a new game of the original.
#[test]
fn louisville_stands_where_the_original_puts_it() {
    let Some(home) = home() else {
        return;
    };
    let name = "Chicago to New York";
    let bytes = map(&home, name);
    let after = corrected(name, &bytes).expect("a correction");
    assert!(corrected(name, &after).is_none());
    let towns = cities::read(&after).unwrap();
    let markers = cities::read_markers(&after, &towns).unwrap();
    let louisville = markers.iter().find(|one| one.city_slot == 75).unwrap();
    assert_eq!(louisville.position[2] / 92.0, 197.0);
    let session = new_map_session(&home, name, 12, 7, true).expect("a game");
    let place = session.places().iter().find(|one| one.name == "Louisville");
    assert_eq!(place.unwrap().at[1], 18_124.0);

    let Some(runs) = std::env::var_os("RT3_RIVALS_RUNS").map(PathBuf::from) else {
        eprintln!("RT3_RIVALS_RUNS unset; skipping the original's Chicago to New York");
        return;
    };
    let save = runs.join("heldout/ht1.gms");
    if !save.is_file() {
        eprintln!("no heldout/ht1.gms there; skipping the original's Chicago to New York");
        return;
    }
    let theirs = load(&save, &home).expect("a save").settlement;
    let ours = engine::freight::load_corrected(&home.join(format!("maps/{name}.gmp")), &home, true);
    let ours = ours.expect("a map").settlement;
    assert_eq!(ours.owners, theirs.owners);
    let places = |all: &[engine::freight::Town]| -> Vec<[f64; 2]> {
        all.iter().map(|town| [town.x, town.z]).collect()
    };
    assert_eq!(places(&ours.towns), places(&theirs.towns));
}

/// A game begun before the maps were corrected (`rules` 10) keeps Louisville where the file
/// has it, and its digest.
#[test]
fn a_game_kept_from_before_has_the_map_as_it_was() {
    let Some(home) = home() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3ctl-named-maps-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let checkpoint = include_bytes!("../../../tools/fixtures/session-rules-10/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-rules-10/orders.jsonl");
    let [saved, orders] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    fs::write(&saved, checkpoint).unwrap();
    fs::write(&orders, log).unwrap();
    let boot: serde_json::Value = serde_json::from_slice(checkpoint).unwrap();
    assert_eq!(boot["boot"]["rules"], 10);
    let kept = SessionStore::open(saved, orders, Some(home))
        .map_err(|refusal| refusal.to_string())
        .expect("the kept pair opens at its saved digest");
    let place = kept
        .session
        .places()
        .iter()
        .find(|one| one.name == "Louisville");
    assert!((place.unwrap().at[1] / 92.0 - 214.69).abs() < 0.01);
    assert_eq!(kept.session.tick(), 120);
    drop(kept);
    let _ = fs::remove_dir_all(&dir);
}
