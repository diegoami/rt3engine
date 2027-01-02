//! The names of a map's towns are read letter by letter (#780): the one beyond ASCII,
//! *L'eau Profondement* of *Dutchlantis* with an accent, lost its letter.
//! Needs `RT3_HOME`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use engine::session::{Session, SessionOrder};
use rt3ctl::session_cmd::{new_map_session, new_map_session_but_for};
use serde_json::{json, Value};

const MAP: &str = "Dutchlantis";
/// As the map has it, with the space at its end.
const TOWN: &str = "L'eau Profond\u{e9}ment ";
const LOST: &str = "L'eau Profond\u{fffd}ment ";

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the names of towns");
    }
    home
}

fn places(session: &Session) -> BTreeSet<String> {
    let places = session.places().iter();
    places.map(|place| place.name.clone()).collect()
}

/// The towns whose size is found by their name, as an offer of a bonus looks for them.
fn found(session: &Session) -> usize {
    let freight = session.freight().expect("freight");
    let towns: BTreeSet<&str> = freight.towns().map(|(name, _)| name).collect();
    let places = session.places().iter();
    places.filter(|one| towns.contains(&*one.name)).count()
}

/// A month on, with whatever the map asks answered.
fn a_month(session: &mut Session) {
    session.step_ticks(30);
    if let Some(event) = session.asked().map(|asked| asked.event.id) {
        let answer = SessionOrder::AnswerChoice { event, answer: 1 };
        session.apply(answer).expect("answered");
    }
}

#[test]
fn a_town_is_found_by_a_name_with_a_letter_of_its_own() {
    let Some(home) = home() else { return };
    let mut new = new_map_session(&home, MAP, 1_200, 7, true).expect("a game");
    let begun = new_map_session_but_for(&home, MAP, (1_200, 7), "town_names");
    let mut old = begun.expect("a game as before");
    assert!(places(&new).contains(TOWN) && !places(&new).contains(LOST));
    assert!(places(&old).contains(LOST) && !places(&old).contains(TOWN));
    assert_eq!(found(&new), new.places().len());
    assert_eq!(found(&old), old.places().len() - 1);
    // Where nobody plays, the world is the same but for the name: whoever looked for the town
    // in vain is the offer of a bonus alone, and after 1909 no city makes one.
    for _ in 0..120 {
        a_month(&mut new);
        a_month(&mut old);
        assert_eq!(new.city_offers().count(), 0);
    }
    let without_boot = |session: &Session| -> Vec<String> {
        let line = session.state_line().replace('\u{fffd}', "\u{e9}");
        let lines = line.lines().filter(|line| !line.starts_with("boot "));
        lines.map(str::to_string).collect()
    };
    assert_eq!(without_boot(&new), without_boot(&old));
}

/// A game that was begun before goes on as it did: the digest is that of the program before
/// (7ca3a2b9) after the same order and as many ticks.
#[test]
fn an_older_game_keeps_the_name_it_had() {
    let Some(home) = home() else { return };
    let begun = new_map_session_but_for(&home, MAP, (60, 7), "town_names");
    let mut session = begun.expect("a game as before");
    let answer = SessionOrder::AnswerChoice {
        event: 15,
        answer: 1,
    };
    session.apply(answer).expect("answered");
    session.step_ticks(600);
    let digest: String = (session.state_digest().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        digest,
        "f4986e67dfdb0852b0e79400111efb34f374d25526876408ee9fb6a2b754eb67"
    );
}

/// No name of any map loses a letter, and no map but the one begins by the new number.
#[test]
fn no_text_of_a_map_loses_a_letter() {
    let Some(home) = home() else { return };
    let mut maps = 0;
    for file in std::fs::read_dir(home.join("maps")).expect("the maps") {
        let name = file
            .expect("a map")
            .file_name()
            .into_string()
            .expect("a name");
        let Some(map) = name.strip_suffix(".gmp") else {
            continue;
        };
        maps += 1;
        let session = new_map_session(&home, map, 1_200, 7, true).expect(map);
        assert!(!session.state_line().contains('\u{fffd}'), "{map}");
        let rules = session.scenario_rules().expect("rules");
        let mut names: Vec<&str> = rules.cities.values().map(String::as_str).collect();
        names.extend(session.places().iter().map(|place| &*place.name));
        let lands = session.territories().into_iter();
        names.extend(lands.flat_map(|map| (0..64).filter_map(|id| Some(&*map.get(id)?.name))));
        assert!(names.iter().all(|name| !name.contains('\u{fffd}')), "{map}");
        let beyond = names.iter().any(|name| !name.is_ascii());
        assert_eq!(beyond, map == MAP, "{map}");
        let named = session.state_line().contains(TOWN.trim());
        assert!(!named || map == MAP, "{map}");
    }
    assert_eq!(maps, 41);
}

fn run(dir: &Path, home: &Path, action: &str, args: &[&str]) -> Result<Value, String> {
    let output = Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["sim", "session", action, "--checkpoint"])
        .arg(dir.join("session.json"))
        .arg("--log")
        .arg(dir.join("orders.jsonl"))
        .arg("--path")
        .arg(home)
        .args(args)
        .output()
        .expect("it runs");
    match output.status.success() {
        true => Ok(serde_json::from_slice(&output.stdout).expect("an answer")),
        false => Err(String::from_utf8_lossy(&output.stderr).into_owned()),
    }
}

#[test]
fn the_record_says_how_the_names_were_read() {
    let Some(home) = home() else { return };
    let dir = std::env::temp_dir().join(format!("rt3ctl-town-names-{}", std::process::id()));
    for (map, version) in [(MAP, 3), ("Germantown", 2)] {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory");
        let begun = ["--map", map, "--costs", "--months", "60"];
        run(&dir, &home, "init", &begun).expect("a game");
        let on = run(&dir, &home, "step", &["--ticks", "300"]).expect("on");
        let again = run(&dir, &home, "resume", &["--json"]).expect("again");
        assert_eq!(again["state_sha256"], on["state_sha256"]);
        let bytes = std::fs::read(dir.join("session.json")).expect("the record");
        let mut record: Value = serde_json::from_slice(&bytes).expect("it reads");
        assert_eq!(record["boot"]["towns"], json!(version), "{map}");
        // By the other number it is another game, or a map that needs none.
        record["boot"]["towns"] = json!(5 - version);
        let text = serde_json::to_string_pretty(&record).unwrap() + "\n";
        std::fs::write(dir.join("session.json"), text).expect("written");
        let refused = run(&dir, &home, "resume", &["--json"]).expect_err("another game");
        assert!(refused.contains("CheckpointCorrupt"), "{map}: {refused}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
