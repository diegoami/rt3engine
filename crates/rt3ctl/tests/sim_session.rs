//! CLI checks for milestone 9 claim C3 (#160): `sim session` keeps a joined
//! checkpoint and a timed order log, resumes them in later processes to the
//! uninterrupted run's tick, month and digest, survives interrupted writes
//! (#112) and names each refusal.
//!
//! The runs need the installation (`RT3_HOME`) and the fixture save
//! (`RT3_TRACK_SAVE`) and skip without them; the refusals that happen before
//! a boot run everywhere.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::schedule::Consist;
use engine::session::{Refusal, SaveConsistMode, Session, SessionOrder, SessionRules};
use engine::track::{BuildTrackPath, Join, TargetKind, TrackWorld, WorldPoint};
use engine::world;
use rt3_kit::save::{self, sha256};
use rt3_kit::typed::{scan_family, CarType, Locomotive};
use serde_json::{json, Value};

fn env_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

fn fixture() -> Option<(PathBuf, PathBuf)> {
    Some((env_path("RT3_HOME")?, env_path("RT3_TRACK_SAVE")?))
}

#[test]
fn save_state_starts_and_resumes_a_company_without_track() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_CONTROL_SAVE_105")) else {
        eprintln!("RT3_HOME or RT3_CONTROL_SAVE_105 unset; skipping the original-state start");
        return;
    };
    let temp = Temp::new("original-state");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let start = pair.ok(
        "init",
        &[
            "--save",
            save.to_str().expect("UTF-8 path"),
            "--import-state",
            "--months",
            "2",
        ],
    );
    assert_eq!(start["tick"], 0);
    assert_eq!(start["save_import"]["calendar_minute"], 884_943_360);
    assert_eq!(start["save_import"]["player_cash"], -10_000);
    assert_eq!(start["rivals"].as_array().unwrap().len(), 2);
    assert!(start["rivals"]
        .as_array()
        .unwrap()
        .iter()
        .all(|company| { company["inactive_at_import"] == true && company["wound_up"].is_null() }));
    assert!(start["railway"].is_null());
    let checkpoint: Value = serde_json::from_slice(&fs::read(&pair.checkpoint).unwrap()).unwrap();
    assert_eq!(checkpoint["boot"]["save_state"], 11);
    assert_eq!(
        checkpoint["boot"]["trains"],
        engine::session::TRAINS_VERSION
    );
    // The save's own level, which is *Normal*.
    assert_eq!(checkpoint["boot"]["level"], 1);
    assert_eq!(pair.resume(), start);

    let imported = rt3ctl::session_cmd::new_imported_save_session(&home, &save, 2, 0).unwrap();
    assert_eq!(imported.books().unwrap().cash(), 1_100_000.0);
    assert_eq!(imported.freight().unwrap().standing().count(), 530);
    // The map's 0.9, and 1.4 % more for each of the three years before it opens.
    let dense = f64::from(imported.freight().unwrap().density().expect("towns change"));
    assert!((dense - 0.9 * 1.014_f64.powi(3)).abs() < 1e-6, "{dense}");
    assert_eq!(imported.track_pieces(None), 0);
    assert_eq!(start["state_sha256"], hex(&imported.state_digest()));
}

/// Towns go on as dense as the save has them. A game kept before that began again from the
/// map's density, and goes on so.
#[test]
fn a_save_states_towns_go_on_as_dense_as_they_were() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_CONTROL_SAVE_105")) else {
        eprintln!("RT3_HOME or RT3_CONTROL_SAVE_105 unset; skipping how dense a save's towns are");
        return;
    };
    let temp = Temp::new("density-of-a-save");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let save = save.to_str().expect("UTF-8 path");
    pair.ok("init", &["--save", save, "--import-state", "--months", "2"]);
    let kept = |state: u32, digest: &str| {
        let bytes = fs::read(&pair.checkpoint).unwrap();
        let mut kept: Value = serde_json::from_slice(&bytes).unwrap();
        let rules = json!({"save_state": state, "bridges": 2, "counts": 2, "events": 3,
            "freight": 2, "money": 3, "rivals": 9, "rules": 11, "services": 1, "towns": 2,
            "trains": 4});
        for (name, version) in rules.as_object().unwrap() {
            kept["boot"][name] = version.clone();
        }
        kept["state_sha256"] = json!(digest);
        fs::write(
            &pair.checkpoint,
            serde_json::to_string_pretty(&kept).unwrap() + "\n",
        )
        .unwrap();
    };
    // The digest is of the program before the second version.
    let first = "56c4464a13b470c5a988209d51bc54cce2913bba90708e3ab9c731e054cd1f3c";
    kept(1, first);
    assert_eq!(pair.resume()["state_sha256"], first);
    kept(8, first);
    let refused = pair.run("resume", &[]);
    assert!(!refused.status.success());
}

/// A save's upgraded industries are so since the sixth version. A game kept with the fifth,
/// which has what the scenario bars from being built, goes on without them.
#[test]
fn a_save_state_kept_without_upgrades_goes_on_as_it_was() {
    let runs = env_path("RT3_RIVALS_RUNS").unwrap_or_else(|| {
        let saves = "../../.cache/research/original-rivals-2026-12-25/saves";
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(saves)
    });
    let save = runs.join("germantown/g1/month-120.gms");
    let (Some(home), true) = (env_path("RT3_HOME"), save.is_file()) else {
        eprintln!("RT3_HOME or the original's own runs are not there; skipping");
        return;
    };
    let temp = Temp::new("upgrades-of-a-save");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let save = save.to_str().expect("UTF-8 path");
    let new = pair.ok("init", &["--save", save, "--import-state", "--months", "4"]);
    // The digests are of the program before the sixth version.
    let first = "5336e52498507e35a5ef7f638bf183f1f7dda42ccac4b398b95e0411f99de038";
    let later = "434f304854e2ba9bbd1c56b55cd25736ccbb511e3950ed9b6952912d637bba38";
    assert_ne!(new["state_sha256"], first, "it has its upgrades now");
    let bytes = fs::read(&pair.checkpoint).unwrap();
    let mut kept: Value = serde_json::from_slice(&bytes).unwrap();
    let rules = json!({"save_state": 5, "bridges": 3, "counts": 2, "events": 3, "freight": 5,
        "money": 4, "rivals": 11, "rules": 11, "services": 1, "towns": 2, "trains": 9});
    for (name, version) in rules.as_object().unwrap() {
        kept["boot"][name] = version.clone();
    }
    kept["state_sha256"] = json!(first);
    let kept = serde_json::to_string_pretty(&kept).unwrap() + "\n";
    fs::write(&pair.checkpoint, kept).unwrap();
    assert_eq!(pair.resume()["state_sha256"], first);
    assert_eq!(pair.ok("step", &["--ticks", "60"])["state_sha256"], later);
}

/// A save's buildings stop track since the seventh version. A game kept with the sixth goes
/// on to its own states, and no building of it can be cleared away.
#[test]
fn a_save_state_kept_without_buildings_in_the_way_goes_on_as_it_was() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_CONTROL_SAVE_105")) else {
        eprintln!("RT3_HOME or RT3_CONTROL_SAVE_105 unset; skipping a save's buildings");
        return;
    };
    let temp = Temp::new("buildings-of-a-save");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let save = save.to_str().expect("UTF-8 path");
    pair.ok("init", &["--save", save, "--import-state", "--months", "4"]);
    // The digests are of the program before the seventh version.
    let first = "7ef205534d9f722c116029df4e77917719fae61d09f10d3068764817fd97439b";
    let later = "24d6f92b6419459be2afe9d48f84876a2e56cc3041b35e1f8c4a4deb0e42879d";
    let bytes = fs::read(&pair.checkpoint).unwrap();
    let new: Value = serde_json::from_slice(&bytes).unwrap();
    let log = fs::read(&pair.log).unwrap();
    // Nobody owns the first building of the save, but it may be a railway's.
    let clears = |pair: &Pair| {
        (0..40).any(|building| {
            let order = format!("{{\"take-down-building\":{{\"building\":{building}}}}}");
            pair.run("order", &["--order", &order]).status.success()
        })
    };
    let mut kept = new.clone();
    kept["boot"]["save_state"] = json!(6);
    // Its companies and its money were those of the version before too.
    assert_eq!(kept["boot"]["rivals"], 12);
    kept["boot"]["rivals"] = json!(11);
    assert_eq!(kept["boot"]["money"], 5);
    kept["boot"]["money"] = json!(4);
    assert_eq!(kept["boot"]["trains"], 10);
    kept["boot"]["trains"] = json!(9);
    kept["state_sha256"] = json!(first);
    let kept = serde_json::to_string_pretty(&kept).unwrap() + "\n";
    assert!(clears(&pair), "a new one has them in the way");
    fs::write(&pair.checkpoint, kept).unwrap();
    fs::write(&pair.log, log).unwrap();
    assert_eq!(pair.resume()["state_sha256"], first);
    assert!(!clears(&pair));
    assert_eq!(pair.ok("step", &["--ticks", "60"])["state_sha256"], later);
}

/// Ten industries stand upgraded on the map of *War Effort*, and in a new game of it as in the
/// original's own. A game that was kept without goes on without, and no other map has any.
#[test]
fn a_new_game_has_the_upgrades_that_stand_on_its_map() {
    let Some(home) = env_path("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the upgrades of the maps");
        return;
    };
    let mut found = Vec::new();
    for map in fs::read_dir(home.join("maps")).expect("the maps") {
        let path = map.expect("a map").path();
        let is_map = path.extension().is_some_and(|kind| kind == "gmp");
        if is_map && rt3_kit::buildings::any_upgraded(&fs::read(&path).expect("it reads")) {
            found.push(path.file_stem().unwrap().to_string_lossy().into_owned());
        }
    }
    assert_eq!(found, ["War Effort"]);
    let game = rt3ctl::session_cmd::new_map_session(&home, "War Effort", 4, 1, true);
    let game = game.expect("a new game");
    let all = game.industries();
    let mut upgraded: Vec<&str> = all
        .iter()
        .filter(|one| one.upgraded)
        .map(|one| one.kind.as_str())
        .collect();
    upgraded.sort_unstable();
    // By a game of the original 1.05, saved on its first day.
    assert_eq!(
        upgraded,
        [
            "DairyProcessor",
            "Meat Packing Plant",
            "Munitions Factory",
            "Oil Refinery",
            "Port02",
            "Port07",
            "Steel Mill",
            "Textile Mill",
            "Warehouse01",
            "Weapons Factory",
        ]
    );

    let temp = Temp::new("upgrades-of-a-map");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let map = |name| ["--map", name, "--costs", "--months", "4"];
    pair.ok("init", &map("War Effort"));
    let bytes = fs::read(&pair.checkpoint).unwrap();
    let mut kept: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(kept["boot"]["map_upgrades"], 1);
    // The digests are of the program before.
    let first = "bf50349bf6ed638dd676845b13c6e1d902c87c42c7dedeecad927463e4701774";
    let later = "2ee3440710afd339e3d9339c947ae416ca5eaa01631baf3386e25234c44d4752";
    assert_ne!(kept["state_sha256"], first);
    let boot = kept["boot"].as_object_mut().unwrap();
    boot.remove("map_upgrades");
    // Nor had it any of the rules since.
    for since in ["first_loads", "shared_track", "city_bonus", "weather"] {
        assert_eq!(boot.remove(since), Some(json!(1)), "{since}");
    }
    assert_eq!(
        boot.insert("rivals".to_string(), json!(11)),
        Some(json!(12))
    );
    // It let the player replace locomotives and retire trains, whatever the map bars.
    let bars = boot.insert("build_bars".to_string(), json!(1));
    assert_eq!(bars, Some(json!(2)));
    boot.remove("obstacles");
    let rules = json!({"bridges": 3, "events": 3, "freight": 5, "money": 4, "opening": 1,
        "rules": 11, "services": 1, "towns": 2, "trains": 9});
    for (name, version) in rules.as_object().unwrap() {
        boot[name] = version.clone();
    }
    kept["state_sha256"] = json!(first);
    let kept = serde_json::to_string_pretty(&kept).unwrap() + "\n";
    fs::write(&pair.checkpoint, kept).unwrap();
    assert_eq!(pair.resume()["state_sha256"], first);
    // The clock waits for an answer on the first day.
    let answer = r#"{"answer-choice":{"answer":1,"event":2}}"#;
    pair.ok("order", &["--order", answer]);
    let on = pair.ok("step", &["--ticks", "60"]);
    assert_eq!(
        (&on["tick"], &on["state_sha256"]),
        (&json!(60), &json!(later))
    );

    let other = Temp::new("a-map-without-upgrades");
    let pair = Pair::in_dir(&other.path, Some(&home));
    pair.ok("init", &map("Britain"));
    let bytes = fs::read(&pair.checkpoint).unwrap();
    let other: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(other["boot"].get("map_upgrades").is_none());
}

/// The industries of a save keep what they earned and the year they were put up, and so
/// their price. Each began as new, with no year behind it, until the third version.
#[test]
fn a_save_states_industries_keep_their_books() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_CONTROL_SAVE_105")) else {
        eprintln!(
            "RT3_HOME or RT3_CONTROL_SAVE_105 unset; skipping the books of a save's industries"
        );
        return;
    };
    let mut game = rt3ctl::session_cmd::new_imported_save_session(&home, &save, 13, 0).unwrap();
    let mill = |game: &engine::session::Session| {
        let industries = game.industries();
        let mills = industries.iter().filter(|one| one.label == "Textile Mill");
        let mills: Vec<_> = mills.map(|one| (one.books, one.price)).collect();
        let mean =
            |ago| mills.iter().map(|one| one.0.profit(ago)).sum::<f64>() / mills.len() as f64;
        ([mean(1), mean(2)], mills)
    };
    // By the example `freight_against_save`, which reads the records itself, the save's mean
    // mill took in $260,272 in 1828, and paid $96,800 for material and $95,172 to its people.
    let ([last, _], mills) = mill(&game);
    assert!((last - 68_300.0).abs() < 1.5, "{last}");
    let built = mills.iter().map(|one| one.0.built);
    assert!(
        built.clone().all(|year| (1_800..1_830).contains(&year)),
        "{mills:?}"
    );
    // What a mill costs new is $1,100,000, and 70 % of that if it earns nothing.
    assert!(mills.iter().any(|one| one.1 > Some(900_000)), "{mills:?}");
    // A year on it is the year before last.
    game.step_ticks(30 * 12);
    let ([_, before], _) = mill(&game);
    assert!((before - last).abs() < 1.0, "{before}");
}

/// A game begun from a save's state is on the level that the save has.
#[test]
fn a_save_state_takes_the_saves_own_level() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_CONTROL_SAVE_105")) else {
        eprintln!("RT3_HOME or RT3_CONTROL_SAVE_105 unset; skipping the level of a save");
        return;
    };
    let mut bytes = fs::read(&save).expect("the save");
    assert_eq!(save::level(&bytes), Some(1));
    // The settings' tag stands at 0x73bb of a save of this version.
    let at = 0x73bb + 4 + 0x7d;
    for (number, level) in [(0, Some(0)), (3, Some(3)), (4, None)] {
        bytes[at] = number;
        assert_eq!(save::level(&bytes), level);
        let temp = Temp::new("level-of-a-save");
        let changed = temp.path.join("changed.gms");
        fs::write(&changed, &bytes).expect("written");
        let session = rt3ctl::session_cmd::new_imported_save_session(&home, &changed, 2, 0);
        let told = session.map(|session| session.level().map(|level| level.number()));
        assert_eq!(told.ok().flatten(), level.map(u32::from));
    }
}

/// A game begun from a save's state before its checkpoint named the trains' rules (#566) goes
/// on by those of then. The digests are of the program of that time, at its first tick and
/// its fortieth.
#[test]
fn a_save_state_kept_without_trains_goes_on_as_it_was() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_CONTROL_SAVE_105")) else {
        eprintln!("RT3_HOME or RT3_CONTROL_SAVE_105 unset; skipping the older state start");
        return;
    };
    let temp = Temp::new("older-original-state");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let save = save.to_str().expect("UTF-8 path");
    pair.ok("init", &["--save", save, "--import-state", "--months", "2"]);
    let mut kept: Value = serde_json::from_slice(&fs::read(&pair.checkpoint).unwrap()).unwrap();
    let boot = kept["boot"].as_object_mut().unwrap();
    assert!(boot.remove("trains").is_some());
    assert!(boot.remove("events").is_some());
    assert!(boot.remove("rivals").is_some());
    assert!(boot.remove("level").is_some());
    assert!(boot.remove("counts").is_some());
    boot.insert("money".to_string(), json!(2));
    assert!(boot.remove("rules").is_some());
    // Nor did it name the rules of bridges (#613).
    assert!(boot.remove("bridges").is_some());
    assert!(boot.remove("services").is_some());
    boot.insert("save_state".to_string(), json!(1));
    boot.insert("freight".to_string(), json!(1));
    let first = "a9a7d9258bed781368e15c30adb645d772cfaed0f71ad37b673d524c11328df9";
    kept["state_sha256"] = json!(first);
    let text = serde_json::to_string_pretty(&kept).unwrap() + "\n";
    fs::write(&pair.checkpoint, text).unwrap();
    assert_eq!(pair.resume()["state_sha256"], first);
    let later = pair.ok("step", &["--ticks", "40"]);
    assert_eq!(
        later["state_sha256"],
        "51c5944a24b7e5741bbae6978b98da4f9fd4ecbb67ad8cd158834b9287cb4bd7"
    );
    let kept: Value = serde_json::from_slice(&fs::read(&pair.checkpoint).unwrap()).unwrap();
    assert_eq!(kept["boot"]["trains"], 2);
    assert_eq!(kept["boot"]["events"], 1);
    assert_eq!(kept["boot"]["rivals"], engine::rivals::INDUSTRY_VERSION);
}

/// The same for one kept before its checkpoint named the rules of the others (#538): a
/// chairman founds a company by the older ones. The digests are of the program of that time.
#[test]
fn a_save_state_kept_without_rivals_goes_on_as_it_was() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_CONTROL_SAVE_105")) else {
        eprintln!("RT3_HOME or RT3_CONTROL_SAVE_105 unset; skipping the older state start");
        return;
    };
    let temp = Temp::new("older-rivals-state");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let save = save.to_str().expect("UTF-8 path");
    let start = pair.ok(
        "init",
        &["--save", save, "--import-state", "--months", "24"],
    );
    let mut kept: Value = serde_json::from_slice(&fs::read(&pair.checkpoint).unwrap()).unwrap();
    let boot = kept["boot"].as_object_mut().unwrap();
    assert_eq!(
        boot.remove("rivals"),
        Some(json!(engine::rivals::RIVALS_VERSION))
    );
    assert!(boot.remove("events").is_some());
    assert!(boot.remove("level").is_some());
    assert!(boot.remove("counts").is_some());
    boot.insert("money".to_string(), json!(2));
    assert!(boot.remove("rules").is_some());
    // Nor did it name the rules of bridges (#613).
    assert!(boot.remove("bridges").is_some());
    assert!(boot.remove("services").is_some());
    boot.insert("save_state".to_string(), json!(1));
    boot.insert("freight".to_string(), json!(1));
    boot.insert("trains".to_string(), json!(3));
    let first = "3cd4f923c8fe5c1cde4516ec1cacc3bc772e62c07651af092df9b7191a300d9c";
    assert_ne!(start["state_sha256"], first);
    kept["state_sha256"] = json!(first);
    let text = serde_json::to_string_pretty(&kept).unwrap() + "\n";
    fs::write(&pair.checkpoint, text).unwrap();
    assert_eq!(pair.resume()["state_sha256"], first);
    let later = pair.ok("step", &["--ticks", "400"]);
    let founded = &later["rivals"][2];
    assert_eq!(founded["company"], "Northampton & Birmingham Railway");
    assert_eq!(
        later["state_sha256"],
        "55b73a933a285143ea520fd33f9b5bb36ae5515e360975adbffb171c2a1cd7b1"
    );
    let kept: Value = serde_json::from_slice(&fs::read(&pair.checkpoint).unwrap()).unwrap();
    assert_eq!(kept["boot"]["rivals"], engine::rivals::INDUSTRY_VERSION);
    assert_eq!(pair.resume(), later);
}

/// A game begun from a populated save's state with the third rules of trains goes on by them:
/// both digests are of the program of that time.
#[test]
fn a_save_state_kept_with_the_third_rules_of_trains_goes_on_as_it_was() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the state start with trains 3");
        return;
    };
    let temp = Temp::new("original-state-trains-3");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let save = save.to_str().expect("UTF-8 path");
    pair.ok("init", &["--save", save, "--import-state", "--months", "2"]);
    let mut kept: Value = serde_json::from_slice(&fs::read(&pair.checkpoint).unwrap()).unwrap();
    let first = "5b5353552cd8462c6f19e856eb3a8e60db229b39189a5dd20c815add301d612e";
    assert_ne!(
        kept["state_sha256"], first,
        "a new one has the newest rules"
    );
    kept["boot"]["trains"] = json!(3);
    // Nor had it a level of difficulty (#577), nor did it name the rules of events (#585) or
    // of the others (#538).
    let boot = kept["boot"].as_object_mut().unwrap();
    assert!(boot.remove("events").is_some());
    assert!(boot.remove("rivals").is_some());
    assert!(boot.remove("level").is_some());
    assert!(boot.remove("counts").is_some());
    boot.insert("money".to_string(), json!(2));
    assert!(boot.remove("rules").is_some());
    // Nor did it name the rules of bridges (#613).
    assert!(boot.remove("bridges").is_some());
    assert!(boot.remove("services").is_some());
    boot.insert("save_state".to_string(), json!(1));
    boot.insert("freight".to_string(), json!(1));
    kept["state_sha256"] = json!(first);
    let text = serde_json::to_string_pretty(&kept).unwrap() + "\n";
    fs::write(&pair.checkpoint, text).unwrap();
    assert_eq!(pair.resume()["state_sha256"], first);
    let later = pair.ok("step", &["--ticks", "40"]);
    assert_eq!(
        later["state_sha256"],
        "afc0360495c1c0dc675c074c5f84456d9c6def0be34001e1a2840d6b0db5613a"
    );
}

#[test]
fn save_state_keeps_the_minute_and_standing_railway_of_a_populated_save() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the mid-month state import");
        return;
    };
    let temp = Temp::new("original-state-mid-month");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let start = pair.ok(
        "init",
        &[
            "--save",
            save.to_str().expect("UTF-8 path"),
            "--import-state",
            "--months",
            "2",
        ],
    );
    assert_eq!(start["save_import"]["calendar_minute"], 885_001_140);
    assert_eq!(start["save_import"]["player_cash"], -9_220);
    assert_eq!(start["railway"]["taken_over"]["pieces"], 61);
    assert_eq!(start["railway"]["taken_over"]["trains"], 1);
    let imported = rt3ctl::session_cmd::new_imported_save_session(&home, &save, 2, 0).unwrap();
    assert_eq!(imported.books().unwrap().cash(), 776_427.25);
    assert_eq!(imported.freight().unwrap().standing().count(), 515);
    assert_eq!(pair.step(17)["date"], "February 1829");
    let marched = pair.step(1);
    assert_eq!(marched["date"], "March 1829");
    assert_eq!(marched["save_import"]["calendar_minute"], 885_025_332);
    assert_eq!(pair.resume(), marched);
}

#[test]
fn save_state_refuses_an_unproven_save_without_publishing_a_pair() {
    let temp = Temp::new("original-state-refusal");
    let save = temp.path.join("partial.gms");
    fs::write(&save, 9701_u32.to_le_bytes()).unwrap();
    let home = stand_in_home(&temp);
    let pair = Pair::in_dir(&temp.path, Some(&home));
    let refusal = pair.run(
        "init",
        &[
            "--save",
            save.to_str().expect("UTF-8 path"),
            "--import-state",
            "--months",
            "2",
        ],
    );
    assert!(!refusal.status.success());
    assert!(String::from_utf8_lossy(&refusal.stderr).contains("partial.gms"));
    assert!(!pair.checkpoint.exists());
    assert!(!pair.log.exists());
}

#[test]
fn resume_rejects_an_installation_with_a_different_cargo_factor() {
    let Some((home, save_path)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the cargo factor resume check");
        return;
    };
    let temp = Temp::new("cargo-factor");
    let alternate = copy_boot_installation(&temp, &home, &save_path);
    let original = Pair::in_dir(&temp.path, Some(&home));
    let start = original.init(&save_path, "2");
    let twin = Pair::in_dir(&temp.path, Some(&alternate));
    assert_eq!(twin.resume()["state_sha256"], start["state_sha256"]);

    let cargo = fs::read_dir(alternate.join("Data/CargoTypes"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("cty"))
        })
        .expect("cargo descriptor");
    let mut bytes = fs::read(&cargo).unwrap();
    let factor = rt3_kit::typed::CargoType::parse(&cargo, &bytes)
        .unwrap()
        .factor;
    let changed = if factor < 0.5 { 0.8_f32 } else { 0.2_f32 };
    bytes[28..32].copy_from_slice(&changed.to_le_bytes());
    fs::write(cargo, bytes).unwrap();

    let refusal = twin.refused("resume", &[], "CheckpointCorrupt");
    assert!(refusal.contains("state_sha256"), "{refusal}");
    assert_eq!(original.resume()["state_sha256"], start["state_sha256"]);
}

fn copy_boot_installation(temp: &Temp, home: &Path, save_path: &Path) -> PathBuf {
    let alternate = stand_in_home(temp);
    for family in ["CargoTypes", "EngineTypes", "BuildingTypes"] {
        let relative = Path::new("Data").join(family);
        let target = alternate.join(&relative);
        fs::create_dir_all(&target).unwrap();
        for entry in fs::read_dir(home.join(relative)).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                fs::copy(entry.path(), target.join(entry.file_name())).unwrap();
            }
        }
    }
    let save = save::from_bytes(&fs::read(save_path).unwrap()).unwrap();
    fs::create_dir(alternate.join("maps")).unwrap();
    let relative_map = Path::new("maps").join(save.source_map);
    fs::copy(home.join(&relative_map), alternate.join(&relative_map)).unwrap();

    alternate
}

#[test]
fn resume_rejects_changed_footprint_and_consist_inputs() {
    use engine::site::{declared_half_extent, grid_half_extent, site_from_save, Extents};
    use rt3_kit::typed::BuildingType;

    let Some((home, save_path)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the boot input resume check");
        return;
    };
    let temp = Temp::new("site-consist");
    let alternate = copy_boot_installation(&temp, &home, &save_path);
    let original = Pair::in_dir(&temp.path, Some(&home));
    let start = original.ok(
        "init",
        &[
            "--save",
            save_path.to_str().unwrap(),
            "--months",
            "2",
            "--saved-consist",
        ],
    );
    let twin = Pair::in_dir(&temp.path, Some(&alternate));
    assert_eq!(twin.resume()["state_sha256"], start["state_sha256"]);

    let save_bytes = fs::read(&save_path).unwrap();
    let original_site = site_from_save(&save_bytes, &Extents::load(&alternate)).unwrap();
    let buildings = alternate.join("Data/BuildingTypes");
    let (file, record) = scan_family(&buildings, "bty", BuildingType::parse)
        .records
        .into_iter()
        .find(|(_, record)| {
            let name = &record.names[2];
            original_site
                .footprints
                .iter()
                .any(|f| f.building_type == *name)
                && record
                    .grid
                    .as_ref()
                    .and_then(grid_half_extent)
                    .is_some_and(|half| half != declared_half_extent(name))
        })
        .expect("a used building type with a non-default grid extent");
    let descriptor = buildings.join(file);
    let original_bytes = fs::read(&descriptor).unwrap();
    let mut changed = original_bytes.clone();
    changed[0xcf..][..record.blob_len].fill(0);
    fs::write(&descriptor, changed).unwrap();
    assert_ne!(
        site_from_save(&save_bytes, &Extents::load(&alternate)).unwrap(),
        original_site
    );
    let refusal = twin.refused("resume", &[], "CheckpointCorrupt");
    assert!(refusal.contains("state_sha256"), "{refusal}");
    fs::write(descriptor, original_bytes).unwrap();

    let engine_types = alternate.join("Data/EngineTypes");
    let (file, _) = scan_family(&engine_types, "car", CarType::parse)
        .records
        .into_iter()
        .find(|(_, car)| car.id_name == "PlanetT" && car.flag == 3)
        .expect("the fixture's tender descriptor");
    let descriptor = engine_types.join(file);
    let mut bytes = fs::read(&descriptor).unwrap();
    bytes[4..8].copy_from_slice(&1_u32.to_le_bytes());
    fs::write(descriptor, bytes).unwrap();
    let refusal = twin.refused("resume", &[], "CheckpointCorrupt");
    assert!(refusal.contains("state_sha256"), "{refusal}");
    assert_eq!(original.resume()["state_sha256"], start["state_sha256"]);
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Temp {
    path: PathBuf,
}

impl Temp {
    fn new(tag: &str) -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3-session-{}-{}-{tag}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir");
        Temp { path }
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        #[cfg(unix)]
        restore_all(&self.path);
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A stand-in installation root for the refusals that happen before any
/// boot: an empty directory beside the pair, not the pair's own directory,
/// because the commands refuse a pair inside the installation (#163).
fn stand_in_home(temp: &Temp) -> PathBuf {
    let home = temp.path.join("installation");
    fs::create_dir_all(&home).expect("stand-in installation");
    home
}

/// A checkpoint and log pair, and the installation the commands use.
struct Pair {
    checkpoint: PathBuf,
    log: PathBuf,
    home: Option<PathBuf>,
}

impl Pair {
    fn in_dir(directory: &Path, home: Option<&Path>) -> Pair {
        Pair {
            checkpoint: directory.join("session.json"),
            log: directory.join("orders.jsonl"),
            home: home.map(Path::to_path_buf),
        }
    }

    /// Runs `sim session <action>` on the pair with `args`.
    fn run(&self, action: &str, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
        command
            .args(["sim", "session", action, "--checkpoint"])
            .arg(&self.checkpoint)
            .arg("--log")
            .arg(&self.log)
            .args(args);
        // The installation is only ever the explicit `--path`, so advice that
        // names a command is checked as printed.
        command.env_remove("RT3_HOME");
        if let Some(home) = &self.home {
            command.arg("--path").arg(home);
        }
        command.output().expect("run rt3ctl sim session")
    }

    /// Runs a command that must succeed and returns its JSON report.
    fn ok(&self, action: &str, args: &[&str]) -> Value {
        let output = self.run(action, args);
        assert!(
            output.status.success(),
            "sim session {action} {args:?} failed: {}",
            stderr(&output)
        );
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
            panic!(
                "bad JSON ({error}): {}",
                String::from_utf8_lossy(&output.stdout)
            )
        })
    }

    fn init(&self, save: &Path, months: &str) -> Value {
        self.ok(
            "init",
            &[
                "--save",
                save.to_str().expect("UTF-8 path"),
                "--months",
                months,
                "--seed",
                "7",
            ],
        )
    }

    fn step(&self, ticks: u64) -> Value {
        self.ok("step", &["--ticks", &ticks.to_string()])
    }

    fn resume(&self) -> Value {
        self.ok("resume", &["--json"])
    }

    /// Runs `action`, which must fail, and returns its error; for a pair
    /// whose log may not exist, so the files are not compared.
    fn refused_or_missing(&self, action: &str, args: &[&str]) -> String {
        let output = self.run(action, args);
        assert!(!output.status.success(), "sim session {action} must fail");
        stderr(&output)
    }

    fn files(&self) -> (Vec<u8>, Vec<u8>) {
        (
            fs::read(&self.checkpoint).expect("checkpoint"),
            fs::read(&self.log).expect("log"),
        )
    }

    /// Runs `action`, which must be refused with `name`, and checks that
    /// neither file changed.
    fn refused(&self, action: &str, args: &[&str], name: &str) -> String {
        let before = self.files();
        let output = self.run(action, args);
        let message = stderr(&output);
        assert!(
            !output.status.success() && message.contains(&format!("rt3ctl: {name}: ")),
            "sim session {action} must be refused with {name}: {message}"
        );
        assert_eq!(self.files(), before, "a refused {action} changed a file");
        message
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Writes `value` as rt3ctl writes a checkpoint: pretty JSON and a newline.
fn write_checkpoint(path: &Path, value: &Value) {
    let mut text = serde_json::to_string_pretty(value).unwrap();
    text.push('\n');
    fs::write(path, text).unwrap();
}

/// Writes `lines` as rt3ctl writes a log: one compact JSON object a line.
fn write_log(path: &Path, lines: &[Value]) {
    let text: String = lines
        .iter()
        .map(|line| format!("{}\n", serde_json::to_string(line).unwrap()))
        .collect();
    fs::write(path, text).unwrap();
}

/// The header line that opens the log of session `session_id`, as rt3ctl
/// writes it.
fn log_header(session_id: &str) -> String {
    format!(
        "{}\n",
        serde_json::to_string(&json!({
            "format": "rt3ctl-session-log",
            "session_id": session_id,
            "version": 1,
        }))
        .unwrap()
    )
}

/// The log's lines as JSON, its header line first.
fn log_lines(path: &Path) -> Vec<Value> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Runs the command a message advises (the text between "run `" and the
/// next backquote) through the shell, as printed, with `RT3_HOME` unset.
#[cfg(unix)]
fn run_advice(message: &str) -> Output {
    let start = message.find("run `").expect("advice") + "run `".len();
    let advice = &message[start..start + message[start..].find('`').expect("advice end")];
    let advice = advice.strip_prefix("rt3ctl ").expect("an rt3ctl command");
    Command::new("sh")
        .arg("-c")
        .arg(format!("\"$RT3CTL\" {advice}"))
        .env("RT3CTL", env!("CARGO_BIN_EXE_rt3ctl"))
        .env_remove("RT3_HOME")
        .output()
        .expect("run the advice")
}

/// The consist `sim boot` declares when no saved consist is asked for.
fn catalogue_consist(home: &Path) -> Consist {
    let data = home.join("Data/EngineTypes");
    let locomotives = scan_family(&data, "lco", Locomotive::parse);
    let cars = scan_family(&data, "car", CarType::parse);
    let (_, planet) = locomotives
        .records
        .iter()
        .find(|(_, record)| record.name.starts_with("Planet"))
        .expect("Planet locomotive");
    let typed_cars: Vec<CarType> = cars
        .records
        .iter()
        .take(4)
        .map(|(_, record)| record.clone())
        .collect();
    Consist::new(planet, &typed_cars)
}

/// One in-memory session booted as `sim session init --months <months>
/// --seed 7` boots it.
fn live_session(home: &Path, save_path: &Path, months: u32) -> Session {
    let bytes = fs::read(save_path).unwrap();
    let save = save::from_bytes(&bytes).expect("save");
    let rules = SessionRules {
        ticks_per_month: 30,
        months,
        seed: 7,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let (session, _) = Session::from_save(
        &save,
        world::load_cargo(home).expect("cargo"),
        catalogue_consist(home),
        [(0, "station 0"), (1, "station 1")],
        rules,
    )
    .expect("session");
    let site = engine::site::site_from_save(&bytes, &engine::site::Extents::load(home)).unwrap();
    session.with_track_site(site).unwrap()
}

/// The live reference: one in-memory session booted as `sim session init
/// --months 2 --seed 7` boots it, run to tick 60, extended to four months
/// there and run 30 more ticks, with no checkpoint or log in between.
fn live_extended_run(home: &Path, save_path: &Path) -> Session {
    let mut session = live_session(home, save_path, 2);
    session.step_ticks(60);
    session
        .apply(SessionOrder::SetHorizon { months: Some(4) })
        .expect("raise");
    session.step_ticks(30);
    session
}

/// `sim boot --months <months> --seed 7 --json` on the fixture: one
/// uninterrupted process.
fn boot_report(home: &Path, save: &Path, months: u32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["sim", "boot", "--save"])
        .arg(save)
        .args(["--months", &months.to_string(), "--seed", "7", "--json"])
        .arg("--path")
        .arg(home)
        .output()
        .expect("run rt3ctl sim boot");
    assert!(output.status.success(), "{}", stderr(&output));
    serde_json::from_slice(&output.stdout).expect("boot JSON")
}

fn month_digest(report: &Value, month: u64) -> Value {
    report["monthly"]
        .as_array()
        .expect("monthly")
        .iter()
        .find(|entry| entry["month"] == month)
        .map(|entry| entry["state_sha256"].clone())
        .expect("month")
}

/// C3: a session checkpointed at several points and resumed by later
/// processes reaches the uninterrupted run's tick, month and digest; an
/// extended horizon is replayed at its tick; the digest records time and the
/// tick of each order.
#[test]
fn a_resumed_session_matches_the_uninterrupted_run() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the session run");
        return;
    };
    let temp = Temp::new("resume");

    // No orders: the resumed session equals `sim boot`'s single process.
    let plain = Pair::in_dir(&temp.path.join("plain"), Some(&home));
    fs::create_dir_all(temp.path.join("plain")).unwrap();
    let start = plain.init(&save, "4");
    assert_eq!(
        (start["tick"].clone(), start["orders"].clone()),
        (json!(0), json!(0))
    );
    let uninterrupted = boot_report(&home, &save, 4);
    assert_eq!(
        start["state_sha256"],
        uninterrupted["start"]["state_sha256"]
    );
    plain.step(45);
    let at_90 = plain.step(45);
    assert_eq!(
        (at_90["tick"].clone(), at_90["month"].clone()),
        (json!(90), json!(3))
    );
    assert_eq!(at_90["state_sha256"], month_digest(&uninterrupted, 3));
    assert_eq!(plain.resume(), at_90);
    let end = plain.step(1000);
    assert_eq!(end["tick"], uninterrupted["end"]["tick"]);
    assert_eq!(end["month"], uninterrupted["end"]["month"]);
    assert_eq!(end["state_sha256"], uninterrupted["end"]["state_sha256"]);
    assert_eq!(end["finished"], true);

    // A two-month session reaches its horizon at tick 60, as `sim boot
    // --months 2` does, and an extension at that tick carries it on.
    let short = boot_report(&home, &save, 2);
    let chunked = Pair::in_dir(&temp.path.join("chunked"), Some(&home));
    fs::create_dir_all(temp.path.join("chunked")).unwrap();
    chunked.init(&save, "2");
    chunked.step(45);
    let stopped = chunked.step(45);
    assert_eq!(stopped["tick"], 60, "the horizon stops the clock");
    assert_eq!(stopped["finished"], true);
    assert_eq!(stopped["state_sha256"], short["end"]["state_sha256"]);
    let message = chunked.refused("set-horizon", &["--months", "2"], "HorizonNotRaised");
    assert!(message.contains("the horizon is 2 months"), "{message}");
    let at_60 = fs::read(&chunked.checkpoint).unwrap();
    let extended = chunked.ok("set-horizon", &["--months", "4"]);
    assert_eq!(
        (extended["tick"].clone(), extended["orders"].clone()),
        (json!(60), json!(1))
    );
    assert_eq!(extended["finished"], false);
    let line: Value = serde_json::from_str(
        fs::read_to_string(&chunked.log)
            .unwrap()
            .lines()
            .last()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        line,
        json!({
            "seq": 1,
            "at_tick": 60,
            "checkpoint_sha256": hex(&sha256(&at_60)),
            "order": {"set-horizon": {"months": 4}},
            "state_sha256": extended["state_sha256"],
        })
    );
    chunked.step(10);
    let chunked_90 = chunked.step(20);
    assert_eq!(chunked.resume(), chunked_90);

    // The same orders at the same ticks in larger steps reach the same state.
    let whole = Pair::in_dir(&temp.path.join("whole"), Some(&home));
    fs::create_dir_all(temp.path.join("whole")).unwrap();
    whole.init(&save, "2");
    whole.step(60);
    whole.ok("set-horizon", &["--months", "4"]);
    let whole_90 = whole.step(30);
    assert_eq!(whole_90, chunked_90);

    // ... and the in-memory run that never saved reaches it too.
    let live = live_extended_run(&home, &save);
    assert_eq!(
        (
            json!(live.tick()),
            json!(live.month()),
            json!(live.orders().len()),
            json!(hex(&live.state_digest()))
        ),
        (
            chunked_90["tick"].clone(),
            chunked_90["month"].clone(),
            chunked_90["orders"].clone(),
            chunked_90["state_sha256"].clone()
        )
    );
    assert_eq!(
        (whole_90["tick"].clone(), whole_90["month"].clone()),
        (json!(90), json!(3))
    );
    assert_ne!(
        whole_90["state_sha256"], at_90["state_sha256"],
        "the boot horizon and the order are part of the state"
    );

    // One more tick is another state.
    let later = whole.step(1);
    assert_eq!(later["tick"], 91);
    assert_ne!(later["state_sha256"], chunked_90["state_sha256"]);

    // The same order at another tick is another state at tick 90.
    let early = Pair::in_dir(&temp.path.join("early"), Some(&home));
    fs::create_dir_all(temp.path.join("early")).unwrap();
    early.init(&save, "2");
    early.step(30);
    early.ok("set-horizon", &["--months", "4"]);
    let early_90 = early.step(60);
    assert_eq!(early_90["tick"], 90);
    assert_ne!(early_90["state_sha256"], chunked_90["state_sha256"]);

    // An unbounded horizon raises a bounded one.
    let unbounded = whole.ok("set-horizon", &["--months", "none"]);
    assert_eq!(unbounded["horizon_months"], Value::Null);
    assert_eq!(unbounded["orders"], 2);
    let message = whole.refused("set-horizon", &["--months", "none"], "HorizonNotRaised");
    assert!(message.contains("the horizon is unbounded"), "{message}");
    assert_eq!(whole.resume(), unbounded);
}

/// Sets `directory`'s mode and reports whether that removed the access the
/// fault needs: writing (`0o555`) or listing, which a directory sync needs
/// (`0o300`). A process that keeps the access (for example as root) cannot
/// inject the fault; the mode is restored and the caller skips.
#[cfg(unix)]
fn restrict_to(directory: &Path, mode: u32) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(mode)).expect("chmod");
    let blocked = if mode & 0o200 == 0 {
        let probe = directory.join("probe");
        let denied = fs::write(&probe, b"").is_err();
        fs::remove_file(&probe).ok();
        denied
    } else {
        fs::File::open(directory)
            .and_then(|dir| dir.sync_all())
            .is_err()
    };
    if !blocked {
        restore(directory);
        eprintln!("mode {mode:o} does not restrict this process; skipping fault injection");
    }
    blocked
}

#[cfg(unix)]
fn restrict(directory: &Path) -> bool {
    restrict_to(directory, 0o555)
}

#[cfg(unix)]
fn restore(directory: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o755)).expect("chmod");
}

#[cfg(unix)]
fn restore_all(root: &Path) {
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                restore(&entry.path());
            }
        }
    }
}

/// Files in `directory` other than lock files.
fn entries(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .expect("dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| !(name.starts_with(".rt3ctl-") && name.ends_with(".lock")))
        .collect();
    names.sort_unstable();
    names
}

/// `--saved-position` is part of the boot a checkpoint records: the session
/// starts at the saved train, resumes to the same state, and a session booted
/// without it records and resumes as before.
#[test]
fn a_session_started_at_the_saved_train_resumes_to_the_same_state() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the saved position session");
        return;
    };
    let temp = Temp::new("saved-position");
    let placed = Pair::in_dir(&temp.path.join("placed"), Some(&home));
    fs::create_dir_all(temp.path.join("placed")).unwrap();
    let start = placed.ok(
        "init",
        &[
            "--save",
            save.to_str().expect("UTF-8 path"),
            "--months",
            "2",
            "--seed",
            "7",
            "--saved-position",
        ],
    );
    let plain = Pair::in_dir(&temp.path.join("plain"), Some(&home));
    fs::create_dir_all(temp.path.join("plain")).unwrap();
    let plain_start = plain.init(&save, "2");
    assert_ne!(start["state_sha256"], plain_start["state_sha256"]);

    let recorded: Value =
        serde_json::from_slice(&fs::read(&placed.checkpoint).unwrap()).expect("checkpoint");
    assert_eq!(recorded["boot"]["saved_position"], true);
    assert_eq!(recorded["boot"]["saved_position_basis"], "lead_car");
    let recorded_plain: Value =
        serde_json::from_slice(&fs::read(&plain.checkpoint).unwrap()).expect("checkpoint");
    assert!(
        recorded_plain["boot"].get("saved_position").is_none(),
        "a run without the flag records nothing new"
    );

    let at_45 = placed.step(45);
    assert_eq!(placed.resume(), at_45);
    let end = placed.step(1000);
    assert_eq!(end["finished"], true);
    assert_eq!(placed.resume(), end);
}

/// #112 through C3: a checkpoint write that fails after the log committed
/// `SetHorizon` is reported, the other commands refuse until `recover` rolls
/// the checkpoint forward, and the order is applied exactly once.
#[cfg(unix)]
#[test]
fn a_failed_checkpoint_write_is_recovered_without_reapplying() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the checkpoint fault");
        return;
    };
    let temp = Temp::new("checkpoint-fault");
    let checkpoints = temp.path.join("check points");
    fs::create_dir_all(&checkpoints).unwrap();
    let pair = Pair {
        checkpoint: checkpoints.join("session.json"),
        log: temp.path.join("orders.jsonl"),
        home: Some(home),
    };
    pair.init(&save, "2");
    pair.step(60);
    let before = fs::read(&pair.checkpoint).unwrap();

    if !restrict(&checkpoints) {
        return;
    }
    let output = pair.run("set-horizon", &["--months", "4"]);
    restore(&checkpoints);
    let message = stderr(&output);
    assert!(!output.status.success(), "the checkpoint write must fail");
    assert!(
        message.contains("order seq 1 is committed to the log")
            && message.contains("Do not repeat the order")
            && message.contains("sim session recover"),
        "unexpected error: {message}"
    );
    let advice = message.clone();
    assert_eq!(
        fs::read(&pair.checkpoint).unwrap(),
        before,
        "checkpoint untouched"
    );
    assert_eq!(entries(&checkpoints), ["session.json"], "no temporary file");
    let committed = fs::read_to_string(&pair.log).unwrap();
    assert_eq!(committed.lines().count(), 2, "the header, then the order");
    let line: Value = serde_json::from_str(committed.lines().last().unwrap()).unwrap();

    // Every other command names the committed order and changes nothing.
    for (action, args) in [
        ("step", &["--ticks", "1"][..]),
        ("set-horizon", &["--months", "5"][..]),
        ("resume", &[][..]),
    ] {
        let message = pair.refused(action, args, "LogMismatch");
        assert!(
            message.contains("1 committed order(s) after the checkpoint (log seq 1 to 1)")
                && message.contains("sim session recover"),
            "{action}: {message}"
        );
    }

    // A committed line that does not replay to its digest is not rolled
    // forward.
    let mut wrong = log_lines(&pair.log);
    wrong[1]["state_sha256"] = json!("0".repeat(64));
    write_log(&pair.log, &wrong);
    let message = pair.refused("recover", &[], "LogMismatch");
    assert!(message.contains("log line 1: replayed state"), "{message}");
    fs::write(&pair.log, &committed).unwrap();

    // The advice works as printed: the installation comes from its --path,
    // with RT3_HOME unset, and the path with a space is quoted.
    let output = run_advice(&advice);
    assert!(output.status.success(), "{}", stderr(&output));
    let recovered: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(recovered["recovered"], 1);
    assert_eq!(recovered["orders"], 1);
    assert_eq!(recovered["tick"], 60);
    assert_eq!(recovered["state_sha256"], line["state_sha256"]);
    let again = pair.ok("recover", &[]);
    assert_eq!(again["recovered"], 0);
    assert_eq!(again["state_sha256"], line["state_sha256"]);

    // The order was applied once: repeating it raises nothing.
    pair.refused("set-horizon", &["--months", "4"], "HorizonNotRaised");
    let resumed = pair.step(30);
    assert_eq!(
        (resumed["tick"].clone(), resumed["orders"].clone()),
        (json!(90), json!(1))
    );
    assert_eq!(fs::read_to_string(&pair.log).unwrap(), committed);
}

/// #112 through C3: a log write that fails before the rename commits nothing,
/// so the order can be repeated.
#[cfg(unix)]
#[test]
fn a_failed_log_write_commits_nothing() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the log fault");
        return;
    };
    let temp = Temp::new("log-fault");
    let logs = temp.path.join("logs");
    fs::create_dir_all(&logs).unwrap();
    let pair = Pair {
        checkpoint: temp.path.join("session.json"),
        log: logs.join("orders.jsonl"),
        home: Some(home),
    };
    pair.init(&save, "2");
    pair.step(60);
    let before = pair.files();

    if !restrict(&logs) {
        return;
    }
    let output = pair.run("set-horizon", &["--months", "4"]);
    restore(&logs);
    assert!(!output.status.success(), "the log write must fail");
    assert!(
        stderr(&output).contains("the order was not committed and both files are unchanged"),
        "unexpected error: {}",
        stderr(&output)
    );
    assert_eq!(pair.files(), before);
    assert_eq!(entries(&logs), ["orders.jsonl"], "no temporary file");

    let retry = pair.ok("set-horizon", &["--months", "4"]);
    assert_eq!(retry["orders"], 1);
}

/// #112 through C3: an order is never bound to a checkpoint that is not yet
/// durable. With the checkpoint's directory unsyncable (files in separate
/// directories, so the log's sync cannot flush it), a step reports its tick
/// as not durable, and the next order commits nothing until the checkpoint
/// can be synced.
#[cfg(unix)]
#[test]
fn an_order_waits_for_a_durable_checkpoint() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the durable-base check");
        return;
    };
    let temp = Temp::new("durable-base");
    let checkpoints = temp.path.join("checkpoints");
    let logs = temp.path.join("logs");
    fs::create_dir_all(&checkpoints).unwrap();
    fs::create_dir_all(&logs).unwrap();
    let pair = Pair {
        checkpoint: checkpoints.join("session.json"),
        log: logs.join("orders.jsonl"),
        home: Some(home),
    };
    pair.init(&save, "2");
    let log_before = fs::read(&pair.log).unwrap();

    if !restrict_to(&checkpoints, 0o300) {
        return;
    }
    let stepped = pair.run("step", &["--ticks", "30"]);
    let order = pair.run("set-horizon", &["--months", "4"]);
    let log_meanwhile = fs::read(&pair.log).unwrap();
    restore(&checkpoints);
    assert!(!stepped.status.success());
    assert!(
        stderr(&stepped).contains("saved at tick 30 but its directory could not be synced"),
        "{}",
        stderr(&stepped)
    );
    assert!(!order.status.success());
    assert!(
        stderr(&order).contains("could not be made durable before the order")
            && stderr(&order).contains("the order was not committed"),
        "{}",
        stderr(&order)
    );
    assert_eq!(log_meanwhile, log_before, "nothing was committed");

    // Once the directory can be synced, the order binds to the tick-30
    // checkpoint and commits.
    let committed = pair.ok("set-horizon", &["--months", "4"]);
    assert_eq!(
        (committed["tick"].clone(), committed["orders"].clone()),
        (json!(30), json!(1))
    );
}

/// A changed checkpoint field, log line or save is refused by name, and the
/// refused command overwrites nothing.
#[test]
fn tampered_records_are_refused_by_name() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping tampering refusals");
        return;
    };
    let temp = Temp::new("tamper");
    let own_save = temp.path.join("copy.gms");
    fs::copy(&save, &own_save).unwrap();
    let pair = Pair::in_dir(&temp.path, Some(&home));
    pair.init(&own_save, "2");
    pair.step(60);
    pair.ok("set-horizon", &["--months", "4"]);
    pair.step(15);
    let (checkpoint, log) = pair.files();
    let original: Value = serde_json::from_slice(&checkpoint).unwrap();

    // CheckpointCorrupt: a field that disagrees with the replayed session.
    for (field, value) in [
        ("tick", json!(74)),
        ("month", json!(3)),
        ("horizon_months", json!(5)),
        ("finished", json!(true)),
        ("state_sha256", json!("0".repeat(64))),
    ] {
        let mut edited = original.clone();
        edited[field] = value;
        write_checkpoint(&pair.checkpoint, &edited);
        pair.refused("step", &["--ticks", "1"], "CheckpointCorrupt");
    }
    let mut edited = original.clone();
    edited["boot"]["seed"] = json!(8);
    write_checkpoint(&pair.checkpoint, &edited);
    pair.refused("resume", &[], "CheckpointCorrupt");

    // CheckpointCorrupt: a covered line whose digest was changed together
    // with the checkpoint's log hash, so only the line's replay can tell.
    let mut lines = log_lines(&pair.log);
    lines[1]["state_sha256"] = json!("0".repeat(64));
    write_log(&pair.log, &lines);
    let mut edited = original.clone();
    edited["log_sha256"] = json!(hex(&sha256(&fs::read(&pair.log).unwrap())));
    write_checkpoint(&pair.checkpoint, &edited);
    let message = pair.refused("step", &["--ticks", "1"], "CheckpointCorrupt");
    assert!(message.contains("log line 1: replayed state"), "{message}");
    fs::write(&pair.log, &log).unwrap();

    // CheckpointCorrupt: a member given twice, or the same checkpoint
    // reformatted.
    let text = String::from_utf8(checkpoint.clone()).unwrap();
    for bad in [
        text.replacen("\"tick\": 75", "\"tick\": 999,\n  \"tick\": 75", 1),
        serde_json::to_string(&original).unwrap(),
    ] {
        assert_ne!(bad, text);
        fs::write(&pair.checkpoint, &bad).unwrap();
        pair.refused("step", &["--ticks", "1"], "CheckpointCorrupt");
    }
    fs::write(&pair.checkpoint, &checkpoint).unwrap();

    // LogMismatch: a line whose digest, order or tick differs, a member
    // given twice, a cut line, or a log that lost its order.
    let text = String::from_utf8(log.clone()).unwrap();
    for bad in [
        text.replace("\"at_tick\":60", "\"at_tick\":61"),
        text.replace("\"months\":4", "\"months\":5"),
        text.replacen("\"state_sha256\":\"", "\"state_sha256\":\"0", 1),
        text.replace("\"seq\":1", "\"seq\":1,\"seq\":1"),
        text.trim_end().to_string(),
        String::new(),
    ] {
        assert_ne!(bad, text);
        fs::write(&pair.log, &bad).unwrap();
        pair.refused("step", &["--ticks", "1"], "LogMismatch");
    }
    fs::write(&pair.log, &log).unwrap();

    // MapMismatch: the save changed or is gone.
    let save_bytes = fs::read(&own_save).unwrap();
    let mut changed = save_bytes.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    fs::write(&own_save, &changed).unwrap();
    pair.refused("step", &["--ticks", "1"], "MapMismatch");
    fs::remove_file(&own_save).unwrap();
    pair.refused("resume", &[], "MapMismatch");
    fs::write(&own_save, &save_bytes).unwrap();

    // InstallMissing: an installation without the save's map.
    let empty = temp.path.join("empty-install");
    fs::create_dir_all(&empty).unwrap();
    let elsewhere = Pair {
        checkpoint: pair.checkpoint.clone(),
        log: pair.log.clone(),
        home: Some(empty),
    };
    let message = elsewhere.refused("step", &["--ticks", "1"], "InstallMissing");
    assert!(message.contains("is not in the installation"), "{message}");

    // Untouched, the pair still resumes.
    assert_eq!(pair.resume()["tick"], 75);
}

/// Recovery rolls forward only an interrupted commit: the one line appended
/// against this checkpoint file, in this session's log. Another session's
/// log, even one that replays cleanly from the same boot or from identical
/// inputs, is refused by its header; this session's line beside an older
/// checkpoint is refused by its binding; and so is a second line.
#[test]
fn recovery_refuses_a_log_from_another_checkpoint() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the foreign log check");
        return;
    };
    let temp = Temp::new("foreign");
    fs::create_dir_all(temp.path.join("a")).unwrap();
    fs::create_dir_all(temp.path.join("b")).unwrap();
    let a = Pair::in_dir(&temp.path.join("a"), Some(&home));
    let b = Pair::in_dir(&temp.path.join("b"), Some(&home));
    a.init(&save, "2");
    a.step(30);
    b.init(&save, "2");
    b.step(30);
    let b_at_30 = fs::read(&b.checkpoint).unwrap();
    b.step(30);
    let b_at_60 = fs::read(&b.checkpoint).unwrap();
    b.ok("set-horizon", &["--months", "4"]);

    // B's line, beside A's checkpoint at tick 30.
    fs::copy(&b.log, &a.log).unwrap();
    for action in ["recover", "step", "resume"] {
        let args: &[&str] = if action == "step" {
            &["--ticks", "1"]
        } else {
            &[]
        };
        let message = a.refused(action, args, "LogMismatch");
        assert!(message.contains("belongs to session"), "{message}");
    }

    // A session in the very state B's line was appended in (the same save's
    // bytes at another path, tick 60) still did not append it: the log's
    // header names B's session.
    let twin_dir = temp.path.join("twin");
    fs::create_dir_all(&twin_dir).unwrap();
    let twin_save = twin_dir.join("copy.gms");
    fs::copy(&save, &twin_save).unwrap();
    let twin = Pair::in_dir(&twin_dir, Some(&home));
    twin.init(&twin_save, "2");
    let twin_60 = twin.step(60);
    assert_eq!(
        twin_60["state_sha256"],
        serde_json::from_slice::<Value>(&b_at_60).unwrap()["state_sha256"],
        "the same state"
    );
    fs::copy(&b.log, &twin.log).unwrap();
    let message = twin.refused("recover", &[], "LogMismatch");
    assert!(message.contains("belongs to session"), "{message}");

    // Two sessions initialized alike, from the same save path with the same
    // inputs, are still two sessions: they differ by identity, so one's log
    // is refused beside the other's checkpoint.
    let same_a = Pair::in_dir(&temp.path.join("same-a"), Some(&home));
    let same_b = Pair::in_dir(&temp.path.join("same-b"), Some(&home));
    fs::create_dir_all(temp.path.join("same-a")).unwrap();
    fs::create_dir_all(temp.path.join("same-b")).unwrap();
    same_a.init(&save, "2");
    same_b.init(&save, "2");
    let (first, second) = (
        serde_json::from_slice::<Value>(&fs::read(&same_a.checkpoint).unwrap()).unwrap(),
        serde_json::from_slice::<Value>(&fs::read(&same_b.checkpoint).unwrap()).unwrap(),
    );
    assert_ne!(first["session_id"], second["session_id"]);
    assert_eq!(
        first["state_sha256"], second["state_sha256"],
        "the same state"
    );
    same_b.ok("set-horizon", &["--months", "4"]);
    fs::copy(&same_b.log, &same_a.log).unwrap();
    let message = same_a.refused("recover", &[], "LogMismatch");
    assert!(message.contains("belongs to session"), "{message}");

    // B's own log beside B's own older checkpoint (tick 30): the same
    // session, but the line was appended against the tick-60 checkpoint.
    let older = Pair::in_dir(&temp.path.join("older"), Some(&home));
    fs::create_dir_all(temp.path.join("older")).unwrap();
    fs::write(&older.checkpoint, &b_at_30).unwrap();
    fs::copy(&b.log, &older.log).unwrap();
    for action in ["recover", "step"] {
        let args: &[&str] = if action == "step" {
            &["--ticks", "1"]
        } else {
            &[]
        };
        let message = older.refused(action, args, "LogMismatch");
        assert!(message.contains("was not appended against it"), "{message}");
    }

    // The same line beside B's own checkpoint from before it is an
    // interrupted commit, and recovers; a second line after it does not.
    let c = Pair::in_dir(&temp.path.join("c"), Some(&home));
    fs::create_dir_all(temp.path.join("c")).unwrap();
    fs::write(&c.checkpoint, &b_at_60).unwrap();
    fs::copy(&b.log, &c.log).unwrap();
    let mut lines = log_lines(&b.log);
    let mut second = lines[1].clone();
    second["seq"] = json!(2);
    lines.push(second);
    write_log(&c.log, &lines);
    let message = c.refused("recover", &[], "LogMismatch");
    assert!(
        message.contains("2 lines after the checkpoint"),
        "{message}"
    );
    fs::copy(&b.log, &c.log).unwrap();
    let recovered = c.ok("recover", &[]);
    assert_eq!(recovered["recovered"], 1);
    assert_eq!(recovered, {
        let mut report = b.resume();
        report["recovered"] = json!(1);
        report
    });
}

/// A checkpoint for `save` with no order at tick 0, written by hand; the
/// state digest is a placeholder, because these refusals come before a boot.
fn handmade_checkpoint(save: &Path, save_sha256: &str) -> Value {
    json!({
        "format": "rt3ctl-session-checkpoint",
        "version": 1,
        "session_version": engine::session::SESSION_VERSION,
        "session_id": "c".repeat(64),
        "log": "orders.jsonl",
        "boot": {
            "save": save.to_str().unwrap(),
            "save_sha256": save_sha256,
            "months": 2,
            "seed": 7,
            "stations": [],
            "saved_consist": false,
            "saved_route": false,
        },
        "tick": 0,
        "month": 0,
        "horizon_months": 2,
        "finished": false,
        "orders": 0,
        "log_sha256": hex(&sha256(log_header(&"c".repeat(64)).as_bytes())),
        "state_sha256": "0".repeat(64),
    })
}

/// The refusals that come before any boot, without an installation.
#[test]
fn malformed_pairs_are_refused_before_booting() {
    let temp = Temp::new("malformed");
    let save = temp.path.join("not-a-save.gms");
    fs::write(&save, b"not a save").unwrap();
    let empty = temp.path.join("empty-install");
    fs::create_dir_all(&empty).unwrap();
    let pair = Pair::in_dir(&temp.path, Some(&empty));
    let header = log_header(&"c".repeat(64));
    fs::write(&pair.log, &header).unwrap();

    let write = |value: &Value| write_checkpoint(&pair.checkpoint, value);
    let good = handmade_checkpoint(&save, &hex(&sha256(b"not a save")));

    // CheckpointCorrupt: not JSON, not a checkpoint, a missing or extra
    // field, or a malformed digest.
    fs::write(&pair.checkpoint, b"{ truncated").unwrap();
    pair.refused("step", &["--ticks", "1"], "CheckpointCorrupt");
    let edits: [fn(&mut Value); 8] = [
        |v: &mut Value| v["format"] = json!("rt3ctl-order-checkpoint"),
        |v: &mut Value| {
            v.as_object_mut().unwrap().remove("tick");
        },
        |v: &mut Value| v["extra"] = json!(1),
        |v: &mut Value| v["boot"]["stations"] = json!([[0]]),
        |v: &mut Value| v["log_sha256"] = json!("ABC"),
        |v: &mut Value| v["boot"]["months"] = json!(0),
        |v: &mut Value| v["boot"]["save"] = json!("not-a-save.gms"),
        |v: &mut Value| v["session_id"] = json!("short"),
    ];
    for edit in edits {
        let mut value = good.clone();
        edit(&mut value);
        write(&value);
        pair.refused("resume", &[], "CheckpointCorrupt");
    }

    // CheckpointCorrupt, not CheckpointVersion: a version given twice is
    // ambiguous, whichever value a reader would keep.
    let text = {
        let mut text = serde_json::to_string_pretty(&good).unwrap();
        text.push('\n');
        text
    };
    let twice = text.replacen("\"version\": 1", "\"version\": 1,\n  \"version\": 2", 1);
    assert_ne!(twice, text);
    fs::write(&pair.checkpoint, twice).unwrap();
    pair.refused("step", &["--ticks", "1"], "CheckpointCorrupt");

    // CheckpointVersion: another format version or session version, named
    // before any other field is read.
    let mut value = good.clone();
    value["version"] = json!(3);
    value["future"] = json!("field");
    write(&value);
    pair.refused("step", &["--ticks", "1"], "CheckpointVersion");
    let mut value = good.clone();
    value["session_version"] = json!(4);
    write(&value);
    pair.refused("resume", &[], "CheckpointVersion");

    // CheckpointCorrupt: boot inputs init would refuse.
    for stations in [
        json!([[0, "A"], [1, "B"], [2, "C"]]),
        json!([[0, "A"], [0, "B"]]),
        json!([[0, ""]]),
        json!([[2, "out of range"]]),
    ] {
        let mut value = good.clone();
        value["boot"]["stations"] = stations;
        write(&value);
        pair.refused("resume", &[], "CheckpointCorrupt");
    }
    let mut value = good.clone();
    value["boot"]["saved_route"] = json!(true);
    value["boot"]["stations"] = json!([[0, "contradictory"]]);
    write(&value);
    let message = pair.refused("step", &["--ticks", "1"], "CheckpointCorrupt");
    assert!(
        message.contains("saved route with declared stations"),
        "{message}"
    );

    // CheckpointCorrupt: a log path init never records.
    for log in ["", "/abs/orders.jsonl", "a//orders.jsonl", "./orders.jsonl"] {
        let mut value = good.clone();
        value["log"] = json!(log);
        write(&value);
        pair.refused("resume", &[], "CheckpointCorrupt");
    }

    // LogMismatch: a log other than the one the checkpoint records, even a
    // byte-identical copy.
    write(&good);
    let copy = Pair {
        checkpoint: pair.checkpoint.clone(),
        log: temp.path.join("copy.jsonl"),
        home: pair.home.clone(),
    };
    fs::write(&copy.log, &header).unwrap();
    let message = copy.refused("set-horizon", &["--months", "3"], "LogMismatch");
    assert!(message.contains("relative to its directory"), "{message}");

    // LogMismatch: the log holds a line the checkpoint does not cover, but
    // not a valid one; the log is missing, empty, or another session's.
    write(&good);
    fs::write(&pair.log, format!("{header}{{\"seq\":1}}\n")).unwrap();
    pair.refused("resume", &[], "LogMismatch");
    for log in [String::new(), log_header(&"d".repeat(64))] {
        fs::write(&pair.log, &log).unwrap();
        pair.refused("resume", &[], "LogMismatch");
    }
    fs::remove_file(&pair.log).unwrap();
    let output = pair.run("resume", &[]);
    assert!(
        stderr(&output).contains("rt3ctl: LogMismatch: ") && !pair.log.exists(),
        "{}",
        stderr(&output)
    );
    fs::write(&pair.log, &header).unwrap();

    // MapMismatch: the save is not the recorded one.
    write(&handmade_checkpoint(&save, &"0".repeat(64)));
    pair.refused("resume", &[], "MapMismatch");

    // BootFailed: the recorded save is the one recorded, but not a save the
    // engine can start from.
    write(&good);
    let message = pair.refused("step", &["--ticks", "1"], "BootFailed");
    assert!(
        message.contains("not a supported version-9701 save"),
        "{message}"
    );

    // InstallMissing: no installation root at all.
    write(&good);
    let rootless = Pair {
        checkpoint: pair.checkpoint.clone(),
        log: pair.log.clone(),
        home: None,
    };
    let message = rootless.refused("step", &["--ticks", "1"], "InstallMissing");
    assert!(message.contains("pass --path or set RT3_HOME"), "{message}");
}

/// `init` never replaces an existing checkpoint or log.
#[test]
fn init_protects_an_existing_session() {
    let temp = Temp::new("init-exists");
    // The stand-in installation is another directory: the listing below must
    // see only what the refused `init` might have left in the pair's own.
    let home = Temp::new("init-exists-home");
    let save = temp.path.join("save.gms");
    fs::write(&save, b"x").unwrap();
    for existing in ["session.json", "orders.jsonl"] {
        let pair = Pair::in_dir(&temp.path, Some(&home.path));
        fs::write(temp.path.join(existing), b"kept").unwrap();
        let output = pair.run("init", &["--save", save.to_str().unwrap(), "--months", "2"]);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("refusing to replace a session"),
            "{}",
            stderr(&output)
        );
        assert_eq!(fs::read(temp.path.join(existing)).unwrap(), b"kept");
        fs::remove_file(temp.path.join(existing)).unwrap();
        assert_eq!(entries(&temp.path), ["save.gms"]);
    }
}

/// `init` refuses a save whose real path is not UTF-8 before it publishes
/// anything, because the checkpoint could not record that path faithfully.
#[cfg(unix)]
#[test]
fn init_refuses_a_save_path_it_cannot_record() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let temp = Temp::new("non-utf8");
    let real = temp.path.join(OsStr::from_bytes(b"save-\xff.gms"));
    if fs::write(&real, b"x").is_err() {
        eprintln!("this file system refuses non-UTF-8 names; skipping");
        return;
    }
    let link = temp.path.join("link.gms");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let pair = Pair::in_dir(&temp.path, Some(&stand_in_home(&temp)));
    let output = pair.run("init", &["--save", link.to_str().unwrap(), "--months", "2"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("is not valid UTF-8"),
        "{}",
        stderr(&output)
    );
    assert!(!pair.checkpoint.exists() && !pair.log.exists());
}

/// A log path that is the checkpoint's lock file is refused before any lock
/// is taken, so a refused command never creates the log there.
#[test]
fn a_pair_path_on_a_lock_file_is_refused() {
    let temp = Temp::new("lock-path");
    let checkpoint = temp.path.join("session.json");
    fs::write(&checkpoint, b"{ malformed").unwrap();
    let lock = temp.path.join(format!(
        ".rt3ctl-{}.lock",
        &hex(&sha256(b"session.json"))[..16]
    ));
    let pair = Pair {
        checkpoint: checkpoint.clone(),
        log: lock.clone(),
        home: Some(stand_in_home(&temp)),
    };
    for action in ["step", "recover"] {
        let args: &[&str] = if action == "step" {
            &["--ticks", "1"]
        } else {
            &[]
        };
        let output = pair.run(action, args);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("is the path of the lock file"),
            "{}",
            stderr(&output)
        );
        assert!(!lock.exists(), "{action} created the log");
    }
    assert_eq!(fs::read(&checkpoint).unwrap(), b"{ malformed");
}

/// A lock file that is a symbolic link to the pair's log is refused, and the
/// log it points to is not created.
#[cfg(unix)]
#[test]
fn a_lock_file_link_is_not_followed() {
    let temp = Temp::new("lock-link");
    let checkpoint = temp.path.join("session.json");
    let log = temp.path.join("orders.jsonl");
    fs::write(&checkpoint, b"{ malformed").unwrap();
    let lock = temp.path.join(format!(
        ".rt3ctl-{}.lock",
        &hex(&sha256(b"session.json"))[..16]
    ));
    std::os::unix::fs::symlink(&log, &lock).unwrap();
    let pair = Pair {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        home: Some(stand_in_home(&temp)),
    };
    for action in ["step", "set-horizon", "recover"] {
        let args: &[&str] = match action {
            "step" => &["--ticks", "1"],
            "set-horizon" => &["--months", "3"],
            _ => &[],
        };
        let output = pair.run(action, args);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("the lock file is not a regular file"),
            "{}",
            stderr(&output)
        );
        assert!(!log.exists(), "{action} created the log through the link");
    }
}

/// #112 through C3: after an order is committed to the log and the
/// checkpoint write fails, a retry pointed at another log (absent, or
/// another session's empty log) commits nothing, so the committed order is
/// not stranded. Recovery requires the log to be made durable: with the
/// log's directory unsyncable it changes nothing. Then it rolls forward.
#[cfg(unix)]
/// #162: the log's directory is part of its place. A copy of the log with
/// the same name in another directory, and a log in a directory that is not
/// there, are each `LogMismatch` for every command that takes the pair, and
/// leave the pair's files and the file system as they were. (The fault
/// injection in the next test cannot run as root; this one does not need it.)
#[test]
fn a_log_in_another_or_a_missing_directory_is_a_log_mismatch() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the log place check");
        return;
    };
    let temp = Temp::new("log-place");
    let pair = Pair::in_dir(&temp.path.join("a"), Some(&home));
    fs::create_dir_all(temp.path.join("a")).unwrap();
    pair.init(&save, "2");
    let before = pair.files();

    let other_directory = temp.path.join("b");
    fs::create_dir_all(&other_directory).unwrap();
    let same_name = other_directory.join("orders.jsonl");
    fs::copy(&pair.log, &same_name).unwrap();
    let missing_directory = temp.path.join("no-such-directory");
    let missing = missing_directory.join("orders.jsonl");

    for (what, log) in [
        ("the same name in another directory", &same_name),
        ("a directory that is not there", &missing),
    ] {
        let elsewhere = Pair {
            checkpoint: pair.checkpoint.clone(),
            log: log.clone(),
            home: Some(home.clone()),
        };
        for (action, args) in [
            ("resume", vec!["--json"]),
            ("recover", vec![]),
            ("set-horizon", vec!["--months", "4"]),
            ("step", vec!["--ticks", "1"]),
        ] {
            let message = elsewhere.refused_or_missing(action, &args);
            assert!(
                message.contains("rt3ctl: LogMismatch: "),
                "{action} with {what}: {message}"
            );
        }
        assert_eq!(pair.files(), before, "{what} changed the pair");
    }
    assert_eq!(fs::read(&same_name).unwrap(), before.1, "the copy changed");
    assert!(!missing_directory.exists(), "a directory was created");
}

#[cfg(unix)]
#[test]
fn a_committed_order_cannot_be_stranded_by_another_log() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the stranded order check");
        return;
    };
    let temp = Temp::new("stranded");
    let checkpoints = temp.path.join("checkpoints");
    let logs = temp.path.join("logs");
    fs::create_dir_all(&checkpoints).unwrap();
    fs::create_dir_all(&logs).unwrap();
    let pair = Pair {
        checkpoint: checkpoints.join("session.json"),
        log: logs.join("orders.jsonl"),
        home: Some(home.clone()),
    };
    pair.init(&save, "2");
    let before = fs::read(&pair.checkpoint).unwrap();
    // A stale copy of the log, taken before the order: same header, same
    // (empty) committed prefix.
    let stale = logs.join("stale.jsonl");
    fs::copy(&pair.log, &stale).unwrap();

    if !restrict(&checkpoints) {
        return;
    }
    let output = pair.run("set-horizon", &["--months", "4"]);
    restore(&checkpoints);
    assert!(
        !output.status.success() && stderr(&output).contains("order seq 1 is committed"),
        "{}",
        stderr(&output)
    );
    let committed = fs::read(&pair.log).unwrap();

    // Another log path: absent, or another session's.
    let other = Pair::in_dir(&temp.path.join("other"), Some(&home));
    fs::create_dir_all(temp.path.join("other")).unwrap();
    other.init(&save, "2");
    for log in [logs.join("absent.jsonl"), other.log.clone(), stale.clone()] {
        let elsewhere = Pair {
            checkpoint: pair.checkpoint.clone(),
            log: log.clone(),
            home: Some(home.clone()),
        };
        let existed = log.exists();
        let message = elsewhere.refused_or_missing("set-horizon", &["--months", "3"]);
        assert!(message.contains("rt3ctl: LogMismatch: "), "{message}");
        assert_eq!(log.exists(), existed, "no log created");
    }
    assert_eq!(fs::read(&pair.checkpoint).unwrap(), before);
    assert_eq!(fs::read(&pair.log).unwrap(), committed);

    // Recovery that cannot make the log durable leaves the checkpoint.
    if restrict_to(&logs, 0o300) {
        let output = pair.run("recover", &[]);
        restore(&logs);
        assert!(
            !output.status.success() && stderr(&output).contains("could not make the log durable"),
            "{}",
            stderr(&output)
        );
        assert_eq!(fs::read(&pair.checkpoint).unwrap(), before);
    }
    let recovered = pair.ok("recover", &[]);
    assert_eq!(
        (
            recovered["recovered"].clone(),
            recovered["horizon_months"].clone()
        ),
        (json!(1), json!(4))
    );

    // The pair moved together, keeping its relative places, still resumes.
    let moved = temp.path.join("moved");
    fs::create_dir_all(&moved).unwrap();
    fs::rename(&checkpoints, moved.join("checkpoints")).unwrap();
    fs::rename(&logs, moved.join("logs")).unwrap();
    let moved = Pair {
        checkpoint: moved.join("checkpoints").join("session.json"),
        log: moved.join("logs").join("orders.jsonl"),
        home: Some(home),
    };
    let resumed = moved.ok("resume", &["--json"]);
    assert_eq!(
        (resumed["horizon_months"].clone(), resumed["orders"].clone()),
        (json!(4), json!(1))
    );
}

/// `init` creates the log before the checkpoint: when the checkpoint cannot
/// be created, the log is left alone with advice to remove it, no checkpoint
/// exists, and a second init refuses the leftover log.
#[cfg(unix)]
#[test]
fn a_partial_init_leaves_no_checkpoint() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the partial init check");
        return;
    };
    let temp = Temp::new("partial-init");
    let checkpoints = temp.path.join("checkpoints");
    fs::create_dir_all(&checkpoints).unwrap();
    let pair = Pair {
        checkpoint: checkpoints.join("session.json"),
        log: temp.path.join("orders.jsonl"),
        home: Some(home),
    };
    // The lock file must exist before the directory is made read-only.
    fs::write(
        checkpoints.join(format!(
            ".rt3ctl-{}.lock",
            &hex(&sha256(b"session.json"))[..16]
        )),
        b"",
    )
    .unwrap();
    if !restrict(&checkpoints) {
        return;
    }
    let output = pair.run(
        "init",
        &[
            "--save",
            save.to_str().unwrap(),
            "--months",
            "2",
            "--seed",
            "7",
        ],
    );
    restore(&checkpoints);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("the checkpoint was not created, and the log was")
            && stderr(&output).contains("remove"),
        "{}",
        stderr(&output)
    );
    assert!(!pair.checkpoint.exists() && pair.log.exists());
    let again = pair.run(
        "init",
        &[
            "--save",
            save.to_str().unwrap(),
            "--months",
            "2",
            "--seed",
            "7",
        ],
    );
    assert!(
        stderr(&again).contains("refusing to replace a session"),
        "{}",
        stderr(&again)
    );
}

/// A checkpoint or log path that is a symbolic link is refused before
/// anything is locked, read or written: a log link to the checkpoint's
/// absent lock file is not created through, and neither a link to the real
/// log nor one to the real checkpoint is used.
#[cfg(unix)]
#[test]
fn a_data_path_link_is_refused() {
    let temp = Temp::new("data-link");
    let lock = temp.path.join(format!(
        ".rt3ctl-{}.lock",
        &hex(&sha256(b"session.json"))[..16]
    ));
    let checkpoint = temp.path.join("session.json");
    fs::write(&checkpoint, b"{ malformed").unwrap();
    let to_lock = Pair {
        checkpoint: checkpoint.clone(),
        log: temp.path.join("orders.jsonl"),
        home: Some(stand_in_home(&temp)),
    };
    std::os::unix::fs::symlink(&lock, &to_lock.log).unwrap();
    let real_log = temp.path.join("real.jsonl");
    fs::write(&real_log, log_header(&"c".repeat(64))).unwrap();
    let to_log = Pair {
        checkpoint: checkpoint.clone(),
        log: temp.path.join("linked.jsonl"),
        home: Some(stand_in_home(&temp)),
    };
    std::os::unix::fs::symlink(&real_log, &to_log.log).unwrap();
    let to_checkpoint = Pair {
        checkpoint: temp.path.join("linked.json"),
        log: real_log.clone(),
        home: Some(stand_in_home(&temp)),
    };
    std::os::unix::fs::symlink(&checkpoint, &to_checkpoint.checkpoint).unwrap();

    for pair in [&to_lock, &to_log, &to_checkpoint] {
        for (action, args) in [
            ("step", &["--ticks", "1"][..]),
            ("set-horizon", &["--months", "3"][..]),
            ("recover", &[][..]),
            ("resume", &[][..]),
        ] {
            let before = (fs::read(&checkpoint).unwrap(), fs::read(&real_log).unwrap());
            let output = pair.run(action, args);
            assert!(!output.status.success());
            assert!(
                stderr(&output).contains("is a symbolic link"),
                "{action}: {}",
                stderr(&output)
            );
            assert!(!lock.exists(), "{action} created a file through the link");
            assert_eq!(
                (fs::read(&checkpoint).unwrap(), fs::read(&real_log).unwrap()),
                before
            );
        }
    }
}

/// A spur from a chain end of the fixture's saved chain that the session
/// accepts: the first of a fixed search over the chain ends, eight headings
/// and four lengths, so the test needs no coordinates of the private map.
fn accepted_spur(session: &Session) -> BuildTrackPath {
    let ends: Vec<(WorldPoint, usize, usize)> = session
        .track_world()
        .targets()
        .iter()
        .filter_map(|target| match target.kind {
            TargetKind::ChainEnd { piece, chain } => Some((target.at, piece, chain)),
            _ => None,
        })
        .collect();
    for (at, piece, chain) in ends {
        for length in [60.0, 120.0, 40.0, 200.0] {
            for heading in 0..8 {
                let angle = f64::from(heading) * std::f64::consts::FRAC_PI_4;
                let path = BuildTrackPath {
                    points: vec![
                        at,
                        [at[0] + length * angle.cos(), at[1] + length * angle.sin()],
                    ],
                    joins: [Some(Join::ChainEnd { piece, chain }), None],
                };
                let mut probe = session.clone();
                if probe
                    .apply(SessionOrder::BuildTrackPath(path.clone()))
                    .is_ok()
                {
                    return path;
                }
            }
        }
    }
    panic!("no spur from a chain end is accepted on the fixture");
}

/// The order's log form, as the `--order` argument.
fn order_arg(value: &Value) -> String {
    serde_json::to_string(value).unwrap()
}

/// One in-memory session booted as `sim session init --months <months>
/// --seed 7 --saved-route` boots it: the saved route, whose stations are
/// attached to the saved chain, with the catalogue consist.
fn live_saved_route_session(home: &Path, save_path: &Path, months: u32) -> Session {
    let bytes = fs::read(save_path).unwrap();
    let save = save::from_bytes(&bytes).expect("save");
    let rules = SessionRules {
        ticks_per_month: 30,
        months,
        seed: 7,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let (session, _) = Session::from_save_with_saved_route(
        &save,
        world::load_cargo(home).expect("cargo"),
        catalogue_consist(home),
        SaveConsistMode::Declared,
        rules,
    )
    .expect("saved-route session");
    let site = engine::site::site_from_save(&bytes, &engine::site::Extents::load(home)).unwrap();
    session.with_track_site(site).unwrap()
}

/// C5 (#181): the client's build, purchase, dispatch and undo go through
/// `sim session order` into the log, one process each, at their ticks.
/// `resume` replays the log line by line and reproduces the digest of the
/// same orders applied in one process; each refusal is named and writes
/// nothing.
#[test]
fn client_orders_are_logged_and_resumed() {
    let Some((home, save)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the client order log check");
        return;
    };
    let temp = Temp::new("client-orders");
    let pair = Pair::in_dir(&temp.path, Some(&home));
    pair.ok(
        "init",
        &[
            "--save",
            save.to_str().expect("UTF-8 path"),
            "--months",
            "2",
            "--seed",
            "7",
            "--saved-route",
        ],
    );
    let mut live = live_saved_route_session(&home, &save, 2);
    let consist = catalogue_consist(&home);
    let slot = |session: &Session, label: &str| {
        session
            .station_attachments()
            .iter()
            .find(|attachment| attachment.label == label)
            .unwrap_or_else(|| panic!("{label} is on the saved chain"))
            .slot
    };
    let (bath, gloucester) = (slot(&live, "Bath"), slot(&live, "Gloucester"));

    // An undo with nothing built is refused by name.
    let undo = json!({"remove-last-build": {}});
    let message = pair.refused("order", &["--order", &order_arg(&undo)], "UndoRefused");
    assert!(message.contains("NothingToRemove"), "{message}");

    pair.step(5);
    live.step_ticks(5);
    let spur = accepted_spur(&live);
    let Some(Join::ChainEnd { piece, chain }) = spur.joins[0] else {
        unreachable!("the spur starts at a chain end")
    };
    let build = json!({"build-track-path": {
        "joins": [{"chain-end": {"chain": chain, "piece": piece}}, null],
        "points": spur.points.iter().map(|[x, z]| json!([x, z])).collect::<Vec<_>>(),
    }});
    pair.ok("order", &["--order", &order_arg(&build)]);
    live.apply(SessionOrder::BuildTrackPath(spur))
        .expect("the spur");

    let buy = json!({"buy-train": {"cars": consist.cars, "locomotive": consist.locomotive}});
    pair.ok("order", &["--order", &order_arg(&buy)]);
    live.apply(SessionOrder::BuyTrain {
        locomotive: consist.locomotive.clone(),
        cars: consist.cars.clone(),
    })
    .expect("buy");

    // A track and a purchase refusal, each by its own name and with the
    // engine's reason (#183).
    let empty_path = json!({"build-track-path": {"joins": [null, null], "points": []}});
    let message = pair.refused(
        "order",
        &["--order", &order_arg(&empty_path)],
        "TrackRefused",
    );
    let Err(Refusal::Track(reason)) =
        live.clone()
            .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
                points: Vec::new(),
                joins: [None, None],
            }))
    else {
        panic!("the engine refuses an empty path as a track refusal")
    };
    assert!(
        message.contains(&format!("rt3ctl: TrackRefused: {reason:?}")),
        "{message}"
    );
    let unnamed = json!({"buy-train": {"cars": [], "locomotive": ""}});
    let message = pair.refused("order", &["--order", &order_arg(&unnamed)], "BuyRefused");
    assert!(
        message.contains("rt3ctl: BuyRefused: BadLocomotiveName"),
        "{message}"
    );

    pair.step(3);
    live.step_ticks(3);
    let off_chain = json!({"assign-schedule": {"dwell_ticks": 5, "stops": [bath, 99], "train": 1}});
    let message = pair.refused(
        "order",
        &["--order", &order_arg(&off_chain)],
        "DispatchRefused",
    );
    assert!(
        message.contains("StopNotOnChain { station: 99 }"),
        "{message}"
    );
    let dispatch = json!({"assign-schedule": {
        "dwell_ticks": 5,
        "stops": [bath, gloucester],
        "train": 1,
    }});
    pair.ok("order", &["--order", &order_arg(&dispatch)]);
    live.apply(SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![bath, gloucester],
        dwell_ticks: 5,
    })
    .expect("dispatch");

    pair.step(10);
    live.step_ticks(10);
    // The spur is off the route between Bath and Gloucester, so the undo is
    // accepted while the train runs.
    pair.ok("order", &["--order", &order_arg(&undo)]);
    live.apply(SessionOrder::RemoveLastBuild).expect("undo");
    pair.step(7);
    live.step_ticks(7);

    let resumed = pair.resume();
    assert_eq!(resumed["tick"], live.tick());
    assert_eq!(resumed["orders"], 4);
    assert_eq!(resumed["state_sha256"], hex(&live.state_digest()));
    let lines = log_lines(&pair.log);
    let logged: Vec<(Value, Value)> = lines[1..]
        .iter()
        .map(|line| (line["at_tick"].clone(), line["order"].clone()))
        .collect();
    assert_eq!(
        logged,
        [
            (json!(5), build),
            (json!(5), buy),
            (json!(8), dispatch),
            (json!(18), undo),
        ]
    );
}

/// #181: a malformed or non-canonical `--order` is refused before anything
/// is read, locked or booted: no installation is needed and no file appears.
#[test]
fn a_malformed_order_is_refused_before_booting() {
    let temp = Temp::new("malformed-order");
    let pair = Pair::in_dir(&temp.path, None);
    for (order, expected) in [
        ("{not json", "--order: not JSON"),
        (
            r#"{"build-track-path":{"joins":[null,null],"points":[[1,2.0],[3.0,4.0]]}}"#,
            "bad coordinate 1",
        ),
        (r#"{"sell-train":{}}"#, "unknown order \"sell-train\""),
        // Spellings `serde_json` would otherwise read as another order or
        // as a float (#181 round 1).
        (
            r#"{"build-track-path":{"joins":[null,null],"points":[[-0,2.0]]}}"#,
            "write {\"build-track-path\":{\"joins\":[null,null],\"points\":[[-0.0,2.0]]}}",
        ),
        (
            r#"{"build-track-path":{"joins":[null,null],"points":[[18446744073709551616,2.0]]}}"#,
            "canonical form",
        ),
        (
            r#"{"set-horizon":{"months":2,"months":4}}"#,
            "canonical form",
        ),
        (
            r#"{"build-track-path":{"joins":[null,{"chain-end":{"chain":0,"chain":1,"piece":3}}],"points":[[1.0,2.0]]}}"#,
            "canonical form",
        ),
        (r#"{"remove-last-build": {}}"#, "canonical form"),
    ] {
        let message = pair.refused_or_missing("order", &["--order", order]);
        assert!(message.contains(expected), "{order}: {message}");
    }
    let message = pair.refused_or_missing("order", &[]);
    assert!(message.contains("--order is required"), "{message}");
    assert_eq!(
        fs::read_dir(&temp.path).unwrap().count(),
        0,
        "no file, not even a lock file, appears"
    );
}

#[test]
fn a_saved_railways_train_accounts_reconcile_with_its_company_books() {
    use engine::schedule::DEFAULT_DWELL_TICKS;
    use rt3_kit::companies::Line;

    let (Some(home), Some(runs)) = (env_path("RT3_HOME"), env_path("RT3_TRIP_RUNS")) else {
        eprintln!("RT3_HOME or RT3_TRIP_RUNS unset; skipping the train-account fixture");
        return;
    };
    let save = runs.join("a/a-built.gms");
    let mut game = rt3ctl::session_cmd::new_imported_save_session(&home, &save, 3, 7)
        .expect("the original's Bath–Gloucester railway");
    let opening = game.clone();
    let stops: Vec<_> = ["Bath", "Gloucester"]
        .into_iter()
        .map(|name| {
            game.built_stations()
                .iter()
                .find(|one| one.label == name)
                .expect(name)
                .id
        })
        .collect();
    let ledger = |session: &Session| {
        let books = session.books().expect("company books");
        let line = |line| books.line(line, 0).expect("ledger line");
        [
            line(Line::FreightRevenue) + line(Line::ExpressRevenue),
            -line(Line::Fuel),
            -line(Line::TrainMaintenance),
        ]
    };
    let before = ledger(&game);
    for capacity in [8, 1] {
        game.apply(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".into(),
            cars: vec!["Boxcar".into(); capacity],
        })
        .expect("train purchase");
    }
    let [hauling, idle] = game
        .trains()
        .into_iter()
        .map(|one| one.id)
        .collect::<Vec<_>>()
        .try_into()
        .expect("two trains");
    game.apply(SessionOrder::AssignSchedule {
        train: hauling,
        stops,
        dwell_ticks: DEFAULT_DWELL_TICKS,
    })
    .expect("Bath–Gloucester route");
    game.step_ticks(64);
    let account = |session: &Session, train| {
        session
            .trains()
            .into_iter()
            .find(|one| one.id == train)
            .and_then(|one| one.operating)
            .expect("train account")
    };
    let hauling_account = account(&game, hauling);
    let idle_account = account(&game, idle);
    assert!(hauling_account.revenue > 10_000.0);
    assert!(hauling_account.fuel > 0.0);
    assert_eq!(idle_account.revenue, 0.0);
    assert_eq!(idle_account.fuel, 0.0);
    assert_eq!(idle_account.upkeep, 1_000.0);
    let reported = [
        hauling_account.revenue + idle_account.revenue,
        hauling_account.fuel + idle_account.fuel,
        hauling_account.upkeep + idle_account.upkeep,
    ];
    for ((start, end), amount) in before.into_iter().zip(ledger(&game)).zip(reported) {
        assert!(
            (end - start - amount).abs() < 0.01,
            "ledger {start} through {end}, train account {amount}"
        );
    }
    let reopened =
        Session::replay(opening, game.orders(), game.tick()).expect("replayed the orders");
    assert_eq!(reopened.state_digest(), game.state_digest());
    assert_eq!(account(&reopened, hauling), hauling_account);
    assert_eq!(account(&reopened, idle), idle_account);
}

/// A warning of the shareholders that the save has stands since the tenth version: it is the
/// company's (`+0x357`). A game kept with the ninth goes on without it, to the same state.
#[test]
fn a_save_states_warning_of_the_shareholders_stands() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping a warning in a save");
        return;
    };
    let mut bytes = fs::read(&save).unwrap();
    let records = rt3_kit::companies::read(&bytes).unwrap().records;
    let ours = &records.iter().find(|one| one.data[0x3f] != 0).unwrap().data;
    let at = bytes
        .windows(ours.len())
        .position(|one| one == ours.as_slice())
        .unwrap();
    assert_eq!(bytes[at + 0x357..at + 0x35b], [0; 4], "nobody was warned");
    bytes[at + 0x357..at + 0x35b].copy_from_slice(&1828i32.to_le_bytes());

    let begun = |name: &str, bytes: &[u8]| {
        let temp = Temp::new(name);
        let file = temp.path.join("a.gms");
        fs::write(&file, bytes).unwrap();
        let pair = Pair::in_dir(&temp.path, Some(&home));
        let file = file.to_str().expect("UTF-8 path");
        let state = pair.ok("init", &["--save", file, "--import-state", "--months", "2"]);
        (temp, pair, state)
    };
    let (_plain, plain, without) = begun("not-warned", &fs::read(&save).unwrap());
    let (_temp, warned, with) = begun("warned", &bytes);
    assert_ne!(with["state_sha256"], without["state_sha256"]);
    // By the ninth version it is as if nobody had been warned: both saves come to one state.
    // What a checkpoint of that version has to say is told by the refusal of another state.
    let as_ninth = |pair: &Pair, state: &str| {
        let mut kept: Value = serde_json::from_slice(&fs::read(&pair.checkpoint).unwrap()).unwrap();
        kept["boot"]["save_state"] = json!(9);
        kept["state_sha256"] = json!(state);
        let text = serde_json::to_string_pretty(&kept).unwrap() + "\n";
        fs::write(&pair.checkpoint, text).unwrap();
    };
    let comes_to = |pair: &Pair| {
        as_ninth(pair, &"0".repeat(64));
        let refused = stderr(&pair.run("resume", &["--json"]));
        let state = refused.split("state_sha256 ").nth(1).expect("the state");
        state[..64].to_string()
    };
    let state = comes_to(&plain);
    assert_eq!(comes_to(&warned), state);
    as_ninth(&warned, &state);
    assert_eq!(warned.resume()["state_sha256"], json!(state));
}
