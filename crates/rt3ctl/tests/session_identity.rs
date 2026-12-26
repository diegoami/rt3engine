//! A kept game and the profile it belongs to (#456). What version 1 writes is
//! pinned here from the program as it was before games carried a profile.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::session::{ScenarioDate, SessionOrder, COMMUNITY_VERSION};
use rt3_kit::profile::{Digest, Profile, Records, Resolver, Rules};
use rt3_kit::save::sha256;
use rt3ctl::session_cmd::{parse, run_as, Choice, Refusal, SessionStore};
use serde_json::{json, Value};

const VANILLA: Profile = Profile::Vanilla105;
const CORE: Profile = Profile::Community106;
const FULL: Profile = Profile::Community106Full;

/// The variable's folder, or none, saying so.
fn root(variable: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(variable).filter(|path| !path.is_empty())?);
    let path = if path.is_absolute() {
        path
    } else {
        repository().join(path)
    };
    Some(path)
}

fn need(variable: &str) -> Option<PathBuf> {
    let found = root(variable);
    if found.is_none() {
        eprintln!("{variable} unset; skipping the games of its installation");
    }
    found
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rt3-identity-{}-{next}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a folder");
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A checkpoint and its log.
#[derive(Clone)]
struct Pair {
    checkpoint: PathBuf,
    log: PathBuf,
}

impl Pair {
    fn at(dir: &Path) -> Pair {
        Pair {
            checkpoint: dir.join("session.json"),
            log: dir.join("orders.jsonl"),
        }
    }

    fn files(&self) -> [Vec<u8>; 2] {
        [&self.checkpoint, &self.log].map(|file| fs::read(file).expect("a file of the pair"))
    }

    fn digests(&self) -> [String; 2] {
        self.files().map(|bytes| {
            let digest = sha256(&bytes);
            digest[..8]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect()
        })
    }
}

/// `rt3ctl sim session`, which names no profile.
fn unnamed(pair: &Pair, home: &Path, action: &[&str]) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
    command.args(["sim", "session", action[0], "--checkpoint"]);
    command.arg(&pair.checkpoint).arg("--log").arg(&pair.log);
    command.arg("--path").arg(home).args(&action[1..]);
    let output = command.output().expect("rt3ctl runs");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{action:?}: {error}");
}

/// The game release v0.11.0 kept, played on by every command that writes. The
/// digests are of the files as the program wrote them before #456.
#[test]
fn a_game_of_version_1_is_written_as_it_always_was() {
    let Some(home) = need("RT3_HOME") else { return };
    let temp = Temp::new();
    let pair = Pair::at(&temp.0);
    let kept = Pair::at(&repository().join("tools/fixtures/session-v0.11.0"));
    fs::copy(&kept.checkpoint, &pair.checkpoint).expect("copied");
    fs::copy(&kept.log, &pair.log).expect("copied");
    const HORIZON: [&str; 3] = ["set-horizon", "--months", "130"];
    const ORDER: [&str; 3] = [
        "order",
        "--order",
        r#"{"assign-schedule":{"dwell_ticks":3,"stops":[1000000,1000001],"train":1}}"#,
    ];
    let steps: [(&[&str], [&str; 2]); 6] = [
        (&["resume"], ["d1ab1ce936ba9abc", "781abc106de496a9"]),
        (&["recover"], ["d1ab1ce936ba9abc", "781abc106de496a9"]),
        (
            &["step", "--ticks", "7"],
            ["71f0628e23dbe022", "781abc106de496a9"],
        ),
        (&HORIZON, ["0d2778c9fe1787b0", "2d21563af73c430f"]),
        (&ORDER, ["6ffe6623a481ca84", "a9c25d5195c3eff3"]),
        (
            &["step", "--ticks", "30"],
            ["9a8b87c791aec9de", "a9c25d5195c3eff3"],
        ),
    ];
    for (action, expected) in steps {
        let before = pair.files();
        unnamed(&pair, &home, action);
        assert_eq!(pair.digests(), expected, "{action:?}");
        if !["set-horizon", "order"].contains(&action[0]) {
            continue;
        }
        // The same from an order whose checkpoint was not written.
        let after = pair.files();
        fs::write(&pair.checkpoint, &before[0]).expect("put back");
        unnamed(&pair, &home, &["recover"]);
        assert_eq!(pair.files(), after, "{action:?} recovered");
    }
}

fn text(path: &Path) -> String {
    path.to_str().expect("a path in UTF-8").to_owned()
}

/// A `sim session` command on a pair, under a choice.
fn act(pair: &Pair, home: &Path, choice: &Choice, action: &[&str]) -> Result<(), Refusal> {
    let mut args = vec![action[0].to_owned()];
    args.extend(["--checkpoint".to_owned(), text(&pair.checkpoint)]);
    args.extend(["--log".to_owned(), text(&pair.log)]);
    args.extend(["--path".to_owned(), text(home)]);
    args.extend(action[1..].iter().map(|arg| arg.to_string()));
    run_as(parse(args.iter()).expect("a command"), choice.clone())
}

fn done(pair: &Pair, home: &Path, choice: &Choice, action: &[&str]) {
    act(pair, home, choice, action).unwrap_or_else(|refusal| panic!("{action:?}: {refusal}"));
}

/// The refusal of a command that has to leave both files as they were, and
/// nothing beside them but the locks.
fn refused(pair: &Pair, home: &Path, choice: &Choice, action: &[&str]) -> String {
    let before = pair.files();
    let refusal = act(pair, home, choice, action).expect_err("refused");
    assert_eq!(pair.files(), before, "{action:?}");
    let dir = pair.checkpoint.parent().expect("a folder");
    for entry in fs::read_dir(dir).expect("a folder") {
        let name = entry.expect("a file").file_name();
        let name = name.to_string_lossy();
        let pair = ["session.json", "orders.jsonl"].contains(&&*name);
        assert!(pair || name.ends_with(".lock"), "{name}");
    }
    let message = refusal.to_string();
    if message.starts_with("ProfileMismatch") {
        assert!(!message.contains(&text(home)), "no path: {message}");
    }
    message
}

fn checkpoint(pair: &Pair) -> Value {
    serde_json::from_slice(&pair.files()[0]).expect("JSON")
}

fn header(pair: &Pair) -> Value {
    let log = pair.files()[1].clone();
    let line = log.split(|byte| *byte == b'\n').next().expect("a line");
    serde_json::from_slice(line).expect("JSON")
}

/// The orders of the kept game, as they stand in its log.
fn orders() -> Vec<String> {
    let kept = Pair::at(&repository().join("tools/fixtures/session-v0.11.0"));
    let log = String::from_utf8(kept.files()[1].clone()).expect("text");
    let lines = log.lines().skip(1);
    lines
        .map(|line| {
            let line: Value = serde_json::from_str(line).expect("JSON");
            line["order"].to_string()
        })
        .collect()
}

const START: [&str; 7] = [
    "init", "--map", "Go West!", "--months", "120", "--seed", "7",
];

const FREIGHT_START: [&str; 8] = [
    "init",
    "--map",
    "Germantown",
    "--months",
    "3",
    "--seed",
    "7",
    "--costs",
];
const FREIGHT_ANSWER: [&str; 3] = [
    "order",
    "--order",
    r#"{"answer-choice":{"answer":1,"event":10}}"#,
];

/// The three installations that are there.
fn owned() -> Vec<(Profile, PathBuf)> {
    let all = Profile::ALL.into_iter();
    all.filter_map(|profile| Some((profile, need(profile.root_variable())?)))
        .collect()
}

/// Every command that writes, on a game of each profile and on one that names
/// none: the version and the profile stay, an order whose checkpoint was not
/// written is recovered to the same bytes, and the end is that of a game played
/// in one go.
#[test]
fn every_command_keeps_the_version_and_the_profile() {
    let mut ends = Vec::new();
    let mut games: Vec<_> = (owned().into_iter())
        .map(|(profile, home)| (Some(profile), home))
        .collect();
    games.extend(root("RT3_HOME").map(|home| (None, home)));
    for (profile, home) in games {
        let choice = profile.map_or(Choice::default(), Choice::of);
        let temp = Temp::new();
        let pair = Pair::at(&temp.0);
        done(&pair, &home, &choice, &START);
        let carried = checkpoint(&pair)["profile"].clone();
        match profile {
            None => assert_eq!(carried, Value::Null),
            Some(profile) => {
                assert_eq!(carried["id"], profile.id());
                assert_eq!(carried["rules"], profile.rules().id());
                assert_eq!(carried.as_object().map(|all| all.len()), Some(3));
            }
        }
        let keeps = |after: &str| {
            let version = if profile.is_some() { 2 } else { 1 };
            for file in [checkpoint(&pair), header(&pair)] {
                assert_eq!(file["version"], version, "{after}");
                assert_eq!(file["profile"], carried, "{after}");
            }
            let files = pair.files().concat();
            let files = String::from_utf8_lossy(&files);
            assert!(!files.contains(&text(&home)), "no path: {after}");
        };
        keeps("init");

        let orders = orders();
        let mut actions: Vec<Vec<&str>> = (orders.iter())
            .map(|order| vec!["order", "--order", order.as_str()])
            .collect();
        actions.push(vec!["step", "--ticks", "40"]);
        actions.push(vec!["set-horizon", "--months", "130"]);
        actions.push(vec!["step", "--ticks", "20"]);
        for action in &actions {
            let before = pair.files();
            done(&pair, &home, &choice, action);
            keeps(action[0]);
            if action[0] != "step" {
                let after = pair.files();
                fs::write(&pair.checkpoint, &before[0]).expect("put back");
                let ahead = refused(&pair, &home, &choice, &["resume"]);
                assert!(ahead.starts_with("LogMismatch"), "{ahead}");
                done(&pair, &home, &choice, &["recover"]);
                assert_eq!(pair.files(), after, "{action:?} recovered");
            }
        }
        let kept = pair.files();
        done(&pair, &home, &choice, &["recover"]);
        done(&pair, &home, &choice, &["resume"]);
        assert_eq!(pair.files(), kept);

        // The store that the window plays through, and its Reopen.
        let open = |pair: &Pair| {
            let (checkpoint, log) = (pair.checkpoint.clone(), pair.log.clone());
            SessionStore::open_as(checkpoint, log, Some(home.clone()), choice.clone())
                .unwrap_or_else(|refusal| panic!("{refusal}"))
        };
        let mut opened = open(&pair);
        assert_eq!(opened.store.profile(), profile);
        opened.session.step_ticks(5);
        opened.store.save(&opened.session).expect("saved");
        keeps("save");
        opened.store.release_locks();
        let again = opened
            .store
            .reopen()
            .unwrap_or_else(|refusal| panic!("{refusal}"));
        assert_eq!(again.store.profile(), profile);
        let end = again.session.state_digest();
        drop(again);

        // The same game without a stop.
        let temp = Temp::new();
        let whole = Pair::at(&temp.0);
        done(&whole, &home, &choice, &START);
        let mut session = open(&whole).session;
        for order in opened.session.orders() {
            session.step_ticks(order.at_tick - session.tick());
            session.apply(order.order.clone()).expect("applied");
        }
        session.step_ticks(opened.session.tick() - session.tick());
        assert_eq!(session.state_digest(), end, "{profile:?}");
        ends.push((profile, end));
    }
    // *Go West!* has none of 1.06's rules, and the data is equal: vanilla, named or
    // not, and the core patch come to one state. Only what the files carry tells them
    // apart.
    let of = |profile| {
        ends.iter()
            .find(|(one, _)| *one == profile)
            .map(|(_, end)| end)
    };
    if let (Some(none), Some(named)) = (of(None), of(Some(VANILLA))) {
        assert_eq!(none, named);
    }
    if let (Some(named), Some(core)) = (of(Some(VANILLA)), of(Some(CORE))) {
        assert_eq!(named, core);
    }
}

/// A map with the freight of its installation, where the full patch's data
/// makes another game: kept, opened and played on, it is the one played on
/// without a stop.
#[test]
fn a_game_with_freight_resumes_on_each_installation() {
    let mut ends = Vec::new();
    for (profile, home) in owned() {
        let choice = Choice::of(profile);
        let temp = Temp::new();
        let pair = Pair::at(&temp.0);
        done(&pair, &home, &choice, &FREIGHT_START);
        let open = || {
            let (checkpoint, log) = (pair.checkpoint.clone(), pair.log.clone());
            SessionStore::open_as(checkpoint, log, Some(home.clone()), choice.clone())
                .unwrap_or_else(|refusal| panic!("{refusal}"))
        };
        let mut whole = open().session;
        assert!(whole.has_freight(), "{profile}");
        whole
            .apply(SessionOrder::AnswerChoice {
                event: 10,
                answer: 1,
            })
            .expect("answer the opening choice");
        done(&pair, &home, &choice, &FREIGHT_ANSWER);
        whole.step_ticks(20);
        done(&pair, &home, &choice, &["step", "--ticks", "20"]);
        whole
            .apply(SessionOrder::SetHorizon { months: Some(4) })
            .expect("raise the horizon");
        done(&pair, &home, &choice, &["set-horizon", "--months", "4"]);
        whole.step_ticks(25);
        done(&pair, &home, &choice, &["step", "--ticks", "25"]);
        let resumed = open().session;
        assert_eq!(resumed.tick(), 45, "{profile}");
        assert_eq!(resumed.month(), 1, "{profile}");
        assert_eq!(resumed.orders(), whole.orders(), "{profile}");
        assert_eq!(resumed.state_digest(), whole.state_digest(), "{profile}");
        // Only a game of 1.06 has any of its rules, from its beginning on.
        let rules = (profile != VANILLA).then_some(COMMUNITY_VERSION);
        assert_eq!(whole.community(), rules, "{profile}");
        assert_eq!(
            checkpoint(&pair)["boot"]["community"],
            json!(rules),
            "{profile}"
        );
        ends.push((profile, whole.state_digest()));
    }
    let of = |profile| {
        ends.iter()
            .find(|(one, _)| *one == profile)
            .map(|(_, end)| end)
    };
    // Equal data, and since #455 other rules.
    if let (Some(vanilla), Some(core)) = (of(VANILLA), of(CORE)) {
        assert_ne!(vanilla, core);
    }
    if let (Some(core), Some(full)) = (of(CORE), of(FULL)) {
        assert_ne!(core, full);
    }
}

/// With the same funded opening as the original's Rule E run, new 1.06
/// games look every month and old ones still validate their annual mark.
#[test]
fn the_funded_community_rivals_look_each_month() {
    for (profile, variable) in [
        (CORE, "RT3_INDUSTRY_106_HOME"),
        (FULL, "RT3_INDUSTRY_106_FULL_HOME"),
    ] {
        let Some(home) = need(variable) else { continue };
        let choice = Choice::of(profile);
        let temp = Temp::new();
        let pair = Pair::at(&temp.0);
        let open = |pair: &Pair| {
            SessionStore::open_as(
                pair.checkpoint.clone(),
                pair.log.clone(),
                Some(home.clone()),
                choice.clone(),
            )
            .unwrap_or_else(|refusal| panic!("{profile}: {refusal}"))
        };
        let start = [
            "init",
            "--map",
            "East Coast, USA",
            "--months",
            "12",
            "--seed",
            "7",
            "--costs",
        ];
        done(&pair, &home, &choice, &start);
        let mut game = open(&pair);
        assert_eq!(game.session.community(), Some(5));
        let opening = game.session.rivals();
        assert_eq!(opening.len(), 2);
        let funded = [opening[0].id, opening[1].id];
        for rival in opening {
            assert_eq!(rival.books.cash(), 3_000_000.0);
            assert_eq!(rival.industry_look, None);
        }
        for month in 2..=12 {
            game.session.step_ticks(30);
            let date = ScenarioDate { year: 1830, month };
            assert_eq!(game.session.date(), Some(date));
            let rivals = game.session.rivals();
            for id in funded {
                let rival = rivals.iter().find(|r| r.id == id).expect("funded rival");
                assert_eq!(
                    rival.industry_look,
                    Some(date),
                    "{profile}, {}, {date}",
                    rival.name
                );
            }
        }
        let end = game.session.state_digest();
        game.store.save(&game.session).expect("keep December");
        drop(game);
        assert_eq!(open(&pair).session.state_digest(), end, "{profile}");

        let fixture = repository().join("tools/fixtures/session-community-4-industry");
        let kept = Pair::at(&fixture.join(profile.id()));
        fs::copy(kept.checkpoint, &pair.checkpoint).expect("a kept checkpoint");
        fs::copy(kept.log, &pair.log).expect("a kept order log");
        let old = open(&pair);
        assert_eq!(old.session.community(), Some(4), "{profile}");
        let old_rivals = old.session.rivals();
        for id in funded {
            let rival = old_rivals
                .iter()
                .find(|r| r.id == id)
                .expect("funded rival");
            assert_eq!(
                rival.industry_look,
                Some(ScenarioDate {
                    year: 1830,
                    month: 11
                }),
                "{profile}, {}",
                rival.name
            );
        }
    }
}

/// Every game with freight, kept after its first month, against every run and
/// every installation.
#[test]
fn a_game_opens_only_under_its_profile_and_on_its_installation() {
    let owned = owned();
    let choices: Vec<(Profile, Choice)> = (Profile::ALL.into_iter())
        .map(|profile| (profile, Choice::of(profile)))
        .chain([(VANILLA, Choice::default())])
        .collect();
    let temp = Temp::new();
    for (kept, home) in &owned {
        let dir = temp.0.join(kept.id());
        fs::create_dir(&dir).expect("a folder");
        let pair = Pair::at(&dir);
        let choice = Choice::of(*kept);
        done(&pair, home, &choice, &FREIGHT_START);
        done(&pair, home, &choice, &FREIGHT_ANSWER);
        done(&pair, home, &choice, &["step", "--ticks", "30"]);
        let kept_checkpoint = checkpoint(&pair);
        let kept_header = header(&pair);
        assert_eq!(kept_checkpoint["tick"], 30, "{kept}");
        assert_eq!(kept_checkpoint["month"], 1, "{kept}");
        let rules = (*kept != VANILLA).then_some(COMMUNITY_VERSION);
        assert_eq!(kept_checkpoint["boot"]["community"], json!(rules), "{kept}");
        for stored in [&kept_checkpoint, &kept_header] {
            assert_eq!(stored["version"], 2, "{kept}");
            assert_eq!(stored["profile"]["id"], kept.id());
            assert_eq!(stored["profile"]["rules"], kept.rules().id());
            assert_eq!(stored["profile"], kept_checkpoint["profile"]);
        }
        let bytes = pair.files();
        for file in &bytes {
            assert!(
                !String::from_utf8_lossy(file).contains(&text(home)),
                "{kept}"
            );
        }
        for (run, choice) in &choices {
            for (held, root) in &owned {
                if run == kept && held == kept {
                    done(&pair, root, choice, &["resume"]);
                    assert_eq!(pair.files(), bytes);
                    continue;
                }
                let message = refused(&pair, root, choice, &["resume"]);
                assert!(message.starts_with("ProfileMismatch"), "{message}");
                assert!(message.contains(kept.id()), "{message}");
                assert!(message.contains(if run == kept { held } else { run }.id()));
                if run != kept {
                    let how = format!("Open it as {kept}");
                    assert!(message.contains(&how), "{message}");
                }
            }
        }
        // No command writes where the first one would not open.
        let other = if *kept == VANILLA { CORE } else { VANILLA };
        for action in [
            &["step", "--ticks", "1"][..],
            &["set-horizon", "--months", "130"],
            &["order", "--order", &orders()[0]],
            &["route", "--from", "1", "--to", "2"],
            &["recover"],
        ] {
            let message = refused(&pair, home, &Choice::of(other), action);
            assert!(message.starts_with("ProfileMismatch"), "{message}");
        }
    }
}

/// A game kept without a profile is a vanilla game, named or not, and is not
/// turned into one that carries it.
#[test]
fn a_game_without_a_profile_is_no_community_game() {
    let Some(home) = need("RT3_HOME") else { return };
    let temp = Temp::new();
    let pair = Pair::at(&temp.0);
    let kept = Pair::at(&repository().join("tools/fixtures/session-v0.11.0"));
    fs::copy(&kept.checkpoint, &pair.checkpoint).expect("copied");
    fs::copy(&kept.log, &pair.log).expect("copied");
    for profile in [CORE, FULL] {
        let root = root(profile.root_variable()).unwrap_or_else(|| home.clone());
        let message = refused(&pair, &root, &Choice::of(profile), &["resume"]);
        assert!(message.starts_with("ProfileMismatch"), "{message}");
        assert!(message.contains("kept without a profile"), "{message}");
        assert!(message.contains("Open it as vanilla-105"), "{message}");
    }
    done(
        &pair,
        &home,
        &Choice::of(VANILLA),
        &["step", "--ticks", "7"],
    );
    assert_eq!(checkpoint(&pair)["version"], 1);
    assert_eq!(pair.digests(), ["71f0628e23dbe022", "781abc106de496a9"]);
}

/// Games of 1.06 kept by earlier versions (`tools/fixtures`), before any of its rules and
/// with the first two, four and five: two stations, a line and a train on *British Isles* with costs, two
/// months in. Ten months on they are where those versions brought them, by the rules they
/// were begun with.
#[test]
fn a_kept_game_of_1_06_goes_on_by_the_rules_it_was_begun_with() {
    for (profile, kept, rules, state) in [
        (CORE, "community-106-v1", None, "a01befc00337a3ef"),
        (FULL, "community-106-full-v1", None, "de6a7d707301f94e"),
        (CORE, "community-106-rules-1", Some(1), "ceb374350b4d2b55"),
        (CORE, "community-106-rules-2", Some(2), "7044865c4dcb930c"),
        (CORE, "community-106-rules-3", Some(3), "9cc788ea2c40bd3c"),
    ] {
        let Some(home) = need(profile.root_variable()) else {
            continue;
        };
        let temp = Temp::new();
        let pair = Pair::at(&temp.0);
        let kept = format!("tools/fixtures/session-{kept}");
        let kept = Pair::at(&repository().join(kept));
        fs::copy(&kept.checkpoint, &pair.checkpoint).expect("copied");
        fs::copy(&kept.log, &pair.log).expect("copied");
        let choice = Choice::of(profile);
        done(&pair, &home, &choice, &["step", "--ticks", "300"]);
        let after = checkpoint(&pair);
        let digest = after["state_sha256"].as_str().expect("a digest");
        assert!(digest.starts_with(state), "{profile}: {digest}");
        assert_eq!(after["boot"], checkpoint(&kept)["boot"], "{profile}");
        assert_eq!(after["boot"]["community"], json!(rules));
    }
}

/// A game of 1.05 made before there were levels of difficulty (#577), with four other
/// companies that lay track and run trains: it names none and plays on to the digest of the
/// program that made it. A new one of the map names *Normal*, or the level that was asked for.
#[test]
fn a_game_made_before_levels_plays_on_and_new_ones_have_one() {
    let Some(home) = need(VANILLA.root_variable()) else {
        return;
    };
    let choice = Choice::of(VANILLA);
    let temp = Temp::new();
    let pair = Pair::at(&temp.0);
    let kept = Pair::at(&repository().join("tools/fixtures/session-vanilla-105-no-level"));
    fs::copy(&kept.checkpoint, &pair.checkpoint).expect("copied");
    fs::copy(&kept.log, &pair.log).expect("copied");
    done(
        &pair,
        &home,
        &Choice::default(),
        &["step", "--ticks", "300"],
    );
    let after = checkpoint(&pair);
    assert_eq!(
        after["state_sha256"],
        "6560ee536ad9d5e7a2753d64953f5b0df4a17d954fbecdb6f6aa2d0295c4d050"
    );
    assert_eq!(after["boot"], checkpoint(&kept)["boot"]);
    assert_eq!(after["boot"].get("level"), None);

    let start = ["init", "--map", "Germantown", "--months", "12"];
    for (more, level) in [
        (&["--costs"][..], json!(1)),
        (&["--costs", "--level", "easy"], json!(0)),
        (&["--costs", "--level", "Expert"], json!(3)),
        (&[], Value::Null),
    ] {
        let temp = Temp::new();
        let pair = Pair::at(&temp.0);
        done(&pair, &home, &choice, &[&start[..], more].concat());
        assert_eq!(checkpoint(&pair)["boot"]["level"], level, "{more:?}");
        done(&pair, &home, &choice, &["resume"]);
    }
}

/// The one map whose event sets the economy below nothing: *New Beginnings*, in January
/// 1999. 1.05 passes over it, and 1.06 makes a depression of it.
#[test]
fn a_depression_comes_to_new_beginnings_in_1_06() {
    for (profile, falls) in [(VANILLA, false), (CORE, true)] {
        let Some(home) = need(profile.root_variable()) else {
            continue;
        };
        let temp = Temp::new();
        let pair = Pair::at(&temp.0);
        let choice = Choice::of(profile);
        let start = ["init", "--map", "New Beginnings", "--months", "120"];
        done(&pair, &home, &choice, &start);
        let (checkpoint, log) = (pair.checkpoint.clone(), pair.log.clone());
        let opened = SessionStore::open_as(checkpoint, log, Some(home), choice);
        let mut session = opened.unwrap_or_else(|refusal| panic!("{refusal}")).session;
        let mut before = None;
        loop {
            if let Some(event) = session.asked().map(|asked| asked.event.id) {
                let first = SessionOrder::AnswerChoice { event, answer: 1 };
                session.apply(first).expect("answered");
                continue;
            }
            let date = session.date().expect("a date");
            if (date.year, date.month) >= (1999, 1) {
                break;
            }
            before = session.economy_state();
            let tick = session.tick();
            session.step();
            assert!(session.tick() > tick, "it stands still in {date}");
        }
        assert!(before.is_some_and(|state| state > 0), "{before:?}");
        let expected = if falls { Some(0) } else { before };
        assert_eq!(session.economy_state(), expected, "{profile}");
    }
}

/// The data of an installation in another folder: what the fingerprint
/// covers, and one map.
fn moved(home: &Path, to: &Path) {
    let folders = [
        "Data/CargoTypes",
        "Data/BuildingTypes",
        "Data/EngineTypes",
        "Data/PopTopExtraContent",
    ];
    for folder in folders {
        fs::create_dir_all(to.join(folder)).expect("a folder");
        for entry in fs::read_dir(home.join(folder)).expect("a folder") {
            let from = entry.expect("a file").path();
            fs::copy(&from, to.join(folder).join(from.file_name().unwrap())).expect("copied");
        }
    }
    for map in ["Go West!.gmp", "British Isles.gmp", "Germantown.gmp"] {
        fs::create_dir_all(to.join("maps")).expect("a folder");
        let map = Path::new("maps").join(map);
        fs::copy(home.join(&map), to.join(&map)).expect("copied");
    }
}

fn edit(file: &Path) -> Vec<u8> {
    let old = fs::read(file).expect("a file");
    let mut new = old.clone();
    // A price, a cost, a speed: a number the parser takes as it is.
    let at = if file.extension().is_some_and(|end| end == "lco") {
        36
    } else {
        26
    };
    new[at] ^= 1;
    fs::write(file, new).expect("written");
    old
}

#[test]
fn a_moved_installation_is_the_same_and_an_edited_one_is_not() {
    for (profile, home) in owned() {
        let choice = Choice::of(profile);
        let temp = Temp::new();
        let (dir, elsewhere) = (temp.0.join("pair"), temp.0.join("elsewhere"));
        fs::create_dir(&dir).expect("a folder");
        moved(&home, &elsewhere);
        let pair = Pair::at(&dir);
        done(&pair, &home, &choice, &FREIGHT_START);
        done(&pair, &elsewhere, &choice, &FREIGHT_ANSWER);
        done(&pair, &elsewhere, &choice, &["step", "--ticks", "30"]);
        assert_eq!(checkpoint(&pair)["tick"], 30, "{profile}");
        done(&pair, &home, &choice, &["resume"]);

        let cargo = elsewhere.join("Data/CargoTypes/Coal.cty");
        let old = edit(&cargo);
        let message = refused(&pair, &elsewhere, &choice, &["resume"]);
        assert!(message.starts_with("ProfileMismatch"), "{message}");
        if profile == VANILLA {
            // An edited vanilla installation is one, only not this one's.
            let content = checkpoint(&pair)["profile"]["content"].clone();
            assert!(message.contains(content.as_str().unwrap()), "{message}");
        }
        fs::write(&cargo, old).expect("put back");
        done(&pair, &elsewhere, &choice, &["resume"]);
    }
}

/// A game begun on an edited vanilla installation keeps the data it found, and
/// opens on that alone: neither on the original nor on another edit.
#[test]
fn a_game_on_an_altered_installation_keeps_what_it_found() {
    let Some(home) = need("RT3_HOME") else { return };
    let choice = Choice::of(VANILLA);
    let temp = Temp::new();
    let (dir, edited) = (temp.0.join("pair"), temp.0.join("edited"));
    fs::create_dir(&dir).expect("a folder");
    moved(&home, &edited);
    edit(&edited.join("Data/CargoTypes/Coal.cty"));
    let pair = Pair::at(&dir);
    done(&pair, &edited, &choice, &START);
    done(&pair, &edited, &choice, &["step", "--ticks", "3"]);
    // The run that names no profile is the same run.
    done(&pair, &edited, &Choice::default(), &["resume"]);
    let message = refused(&pair, &home, &choice, &["resume"]);
    assert!(message.starts_with("ProfileMismatch"), "{message}");
    edit(&edited.join("Data/CargoTypes/Iron.cty"));
    let message = refused(&pair, &edited, &choice, &["resume"]);
    assert!(message.starts_with("ProfileMismatch"), "{message}");
}

/// A save that names what the installation does not have starts nothing.
#[test]
fn a_save_of_another_installation_starts_no_game() {
    let (Some(home), Some(save)) = (need("RT3_HOME"), need("RT3_TRACK_SAVE")) else {
        return;
    };
    let temp = Temp::new();
    let (dir, less) = (temp.0.join("pair"), temp.0.join("less"));
    fs::create_dir(&dir).expect("a folder");
    moved(&home, &less);
    fs::remove_file(less.join("Data/BuildingTypes/Church.bty")).expect("removed");
    let pair = Pair::at(&dir);
    let save = text(&save);
    let begin = ["init", "--save", save.as_str(), "--months", "2"];
    let refusal = act(&pair, &less, &Choice::of(VANILLA), &begin).expect_err("refused");
    let message = refusal.to_string();
    assert!(message.starts_with("ProfileMismatch"), "{message}");
    assert!(message.contains("building Church"), "{message}");
    assert!(!pair.checkpoint.exists() && !pair.log.exists());
    done(&pair, &home, &Choice::of(VANILLA), &begin);
    done(&pair, &home, &Choice::default(), &["resume"]);
    assert_eq!(checkpoint(&pair)["version"], 2);
}

/// Three made-up installations and a pair by hand, for what is refused before
/// a map is read. These run everywhere.
struct Lab {
    temp: Temp,
    resolver: Resolver,
}

impl Lab {
    fn new() -> Lab {
        let temp = Temp::new();
        let roots = Profile::ALL.map(|profile| {
            let root = temp.0.join(profile.id());
            for (file, bytes) in [
                ("maps/M.gmp", "map"),
                ("Data/CargoTypes/Coal.cty", profile.id()),
                ("Data/BuildingTypes/Mill.bca", "mill"),
                ("Data/EngineTypes/Loco.car", "loco"),
            ] {
                let path = root.join(file);
                fs::create_dir_all(path.parent().unwrap()).expect("a folder");
                fs::write(path, bytes).expect("written");
            }
            root
        });
        let [a, b, c] = &roots;
        let none = [
            (Rules::V105, Digest::of(b"5")),
            (Rules::Community106, Digest::of(b"6")),
        ];
        let resolver = Resolver::new(Records::read([a, b, c], none).expect("records"));
        fs::create_dir(temp.0.join("pair")).expect("a folder");
        Lab { temp, resolver }
    }

    fn root(&self, profile: Profile) -> PathBuf {
        self.temp.0.join(profile.id())
    }

    fn choice(&self, profile: Profile) -> Choice {
        Choice {
            profile: Some(profile),
            resolver: self.resolver.clone(),
        }
    }

    fn carried(&self, profile: Profile) -> Value {
        let found = self.resolver.inspect(&self.root(profile)).expect("content");
        let content = found.content().fingerprint();
        json!({
            "content": format!("rt3-content/v1:{content}"),
            "id": profile.id(),
            "rules": profile.rules().id(),
        })
    }

    /// Writes a pair with no orders. `change` has the checkpoint and the log's
    /// header before the header's digest is taken.
    fn pair(&self, carried: Option<Value>, change: impl Fn(&mut Value, &mut Value)) -> Pair {
        let id = "ab".repeat(32);
        let mut header = json!({
            "format": "rt3ctl-session-log", "session_id": id, "version": 1,
        });
        let mut checkpoint = json!({
            "format": "rt3ctl-session-checkpoint", "version": 1, "session_version": 5,
            "session_id": id, "log": "orders.jsonl",
            "boot": {
                "map": "M", "map_sha256": "00".repeat(32), "months": 2, "seed": 0,
                "stations": [], "saved_consist": false, "saved_route": false,
            },
            "tick": 0, "month": 0, "horizon_months": 2, "finished": false, "orders": 0,
            "state_sha256": "00".repeat(32),
        });
        if let Some(carried) = carried {
            for file in [&mut header, &mut checkpoint] {
                file["version"] = json!(2);
                file["profile"] = carried.clone();
            }
        }
        change(&mut checkpoint, &mut header);
        let header = format!("{header}\n");
        let digest = sha256(header.as_bytes());
        let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        checkpoint["log_sha256"] = json!(digest);
        let pair = Pair::at(&self.temp.0.join("pair"));
        let mut text = serde_json::to_string_pretty(&checkpoint).expect("JSON");
        text.push('\n');
        fs::write(&pair.checkpoint, text).expect("written");
        fs::write(&pair.log, header).expect("written");
        pair
    }
}

#[test]
fn refusals_come_in_their_order_and_name_both_sides() {
    let lab = Lab::new();
    let resume = |pair: &Pair, root: Profile, run: Profile| {
        refused(pair, &lab.root(root), &lab.choice(run), &["resume"])
    };
    for kept in Profile::ALL {
        let pair = lab.pair(Some(lab.carried(kept)), |_, _| {});
        // Its own run on its own installation comes as far as the map.
        let message = resume(&pair, kept, kept);
        assert!(message.starts_with("MapMismatch"), "{message}");
        for other in Profile::ALL.into_iter().filter(|other| *other != kept) {
            let message = resume(&pair, other, other);
            assert!(message.starts_with("ProfileMismatch"), "{message}");
            assert!(message.contains(&format!("kept as {kept}")), "{message}");
            assert!(
                message.contains(&format!("this run is {other}")),
                "{message}"
            );
            // The right run, and the wrong installation behind it.
            let message = resume(&pair, other, kept);
            assert!(message.starts_with("ProfileMismatch"), "{message}");
            assert!(message.contains(&format!("is {other}")), "{message}");
        }
        // The profile is asked before the installation, which is not there.
        let other = if kept == VANILLA { FULL } else { VANILLA };
        let nowhere = lab.temp.0.join("nowhere");
        let message = refused(&pair, &nowhere, &lab.choice(other), &["resume"]);
        assert!(message.starts_with("ProfileMismatch"), "{message}");
        let message = refused(&pair, &nowhere, &lab.choice(kept), &["resume"]);
        assert!(message.starts_with("InstallMissing"), "{message}");
        // And a log that is not the checkpoint's before that.
        let mut log = fs::read(&pair.log).expect("a log");
        log.extend(b"{}\n");
        fs::write(&pair.log, log).expect("written");
        let message = refused(&pair, &nowhere, &lab.choice(kept), &["resume"]);
        assert!(message.starts_with("LogMismatch"), "{message}");
    }
    // The run that names none is vanilla's.
    let unnamed = Choice {
        profile: None,
        resolver: lab.resolver.clone(),
    };
    let pair = lab.pair(Some(lab.carried(FULL)), |_, _| {});
    let message = refused(&pair, &lab.root(FULL), &unnamed, &["resume"]);
    assert!(
        message.contains("names no profile and so is vanilla-105"),
        "{message}"
    );
    assert!(
        message.contains("Open it as community-106-full"),
        "{message}"
    );
    let pair = lab.pair(Some(lab.carried(VANILLA)), |_, _| {});
    let message = refused(&pair, &lab.root(VANILLA), &unnamed, &["resume"]);
    assert!(message.starts_with("MapMismatch"), "{message}");

    // The same name on other data.
    let mut old = lab.carried(VANILLA);
    old["content"] = json!(format!("rt3-content/v1:{}", "12".repeat(32)));
    let pair = lab.pair(Some(old), |_, _| {});
    let message = resume(&pair, VANILLA, VANILLA);
    assert!(message.starts_with("ProfileMismatch"), "{message}");
    let now = lab.carried(VANILLA)["content"].clone();
    for side in ["12".repeat(32).as_str(), now.as_str().unwrap()] {
        assert!(message.contains(side), "{message}");
    }
}

#[test]
fn a_damaged_or_a_later_profile_is_refused_by_name() {
    let lab = Lab::new();
    let mine = lab.carried(CORE);
    let both = |change: &dyn Fn(&mut Value)| {
        lab.pair(Some(mine.clone()), |checkpoint, header| {
            change(checkpoint);
            change(header);
        })
    };
    let refusal = |pair: &Pair| refused(pair, &lab.root(CORE), &lab.choice(CORE), &["resume"]);
    let expect = |pair: Pair, name: &str, told: &str| {
        let message = refusal(&pair);
        assert!(message.starts_with(name), "{message}");
        assert!(message.contains(told), "{told}: {message}");
    };
    let later = "CheckpointVersion";
    let damaged = "CheckpointCorrupt";
    let set = |member: &'static str, value: &'static str| {
        both(&move |file: &mut Value| file["profile"][member] = json!(value))
    };
    expect(set("id", "community-107"), later, "community-107");
    expect(set("id", "Community-106"), later, "Community-106");
    expect(set("rules", "1.05"), damaged, "1.05");
    expect(set("content", "0123"), damaged, "fingerprint");
    expect(set("more", "x"), damaged, "more");
    let digest = "34".repeat(32);
    let scheme =
        both(&|file| file["profile"]["content"] = json!(format!("rt3-content/v2:{digest}")));
    expect(scheme, later, "rt3-content/v2");
    let gone = |member: &'static str| {
        both(&move |file: &mut Value| {
            file["profile"].as_object_mut().unwrap().remove(member);
        })
    };
    for member in ["id", "rules", "content"] {
        expect(gone(member), damaged, member);
    }
    expect(
        both(&|file| file["profile"] = json!("community-106")),
        damaged,
        "profile",
    );
    expect(both(&|file| file["version"] = json!(1)), damaged, "profile");
    expect(
        both(&|file| file["version"] = json!(3)),
        later,
        "versions 1 and 2",
    );
    let bare = both(&|file| {
        file.as_object_mut().unwrap().remove("profile");
    });
    expect(bare, damaged, "profile");

    // Rules of 1.06: of a later version, of none, and in a game that is not of 1.06.
    let ruled = |profile: Option<Profile>, version: Value| {
        let carried = profile.map(|profile| lab.carried(profile));
        lab.pair(carried, |checkpoint, _| {
            checkpoint["boot"]["community"] = version.clone();
        })
    };
    for version in [json!(COMMUNITY_VERSION + 1), json!(0), json!("1")] {
        expect(ruled(Some(CORE), version), later, "community of version");
    }
    for profile in [None, Some(VANILLA)] {
        let pair = ruled(profile, json!(1));
        let message = refused(&pair, &lab.root(VANILLA), &lab.choice(VANILLA), &["resume"]);
        assert!(message.starts_with(damaged), "{message}");
        assert!(message.contains("no community profile"), "{message}");
    }

    // One file of the pair is another game's.
    let other = lab.carried(FULL);
    let header =
        |change: &dyn Fn(&mut Value)| lab.pair(Some(mine.clone()), |_, header| change(header));
    expect(
        header(&|log| log["profile"] = other.clone()),
        "LogMismatch",
        "header",
    );
    let older = header(&|log| {
        log["version"] = json!(1);
        log.as_object_mut().unwrap().remove("profile");
    });
    expect(older, "LogMismatch", "version 2");
    let newer = lab.pair(None, |_, header| {
        header["version"] = json!(2);
        header["profile"] = lab.carried(VANILLA);
    });
    let message = refused(
        &newer,
        &lab.root(VANILLA),
        &lab.choice(VANILLA),
        &["resume"],
    );
    assert!(message.starts_with("LogMismatch"), "{message}");
    assert!(message.contains("version 1"), "{message}");
}
