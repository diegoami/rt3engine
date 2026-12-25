//! Games under every profile without a game file (#459): three made-up
//! installations, whose data and map read, are played, kept, changed, mistaken
//! for each other and put side by side. Nothing here skips.

#[path = "../../rt3-kit/tests/made_up/mod.rs"]
mod made_up;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use made_up::MAP;
use rt3_kit::profile::Profile;
use rt3ctl::session_cmd::{parse, run_as, Choice, Refusal, SessionStore};
use serde_json::Value;

const VANILLA: Profile = Profile::Vanilla105;
const CORE: Profile = Profile::Community106;
const FULL: Profile = Profile::Community106Full;

/// Three installations, and a resolver that has them on record.
struct Lab {
    dir: PathBuf,
    named: Choice,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Lab {
    fn new() -> Lab {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rt3-matrix-{}-{next}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        let roots = Profile::ALL.map(|profile| dir.join(profile.id()));
        for (root, profile) in roots.iter().zip(Profile::ALL) {
            made_up::install(root, profile);
        }
        let resolver = made_up::recorded(&roots);
        let named = Choice {
            profile: None,
            resolver,
        };
        Lab { dir, named }
    }

    fn root(&self, profile: Profile) -> PathBuf {
        self.dir.join(profile.id())
    }

    /// A run that names the profile, or none.
    fn run(&self, profile: impl Into<Option<Profile>>) -> Choice {
        Choice {
            profile: profile.into(),
            ..self.named.clone()
        }
    }

    /// An empty folder for a game's files.
    fn pair(&self, name: &str) -> Pair {
        let dir = self.dir.join("games").join(name);
        fs::create_dir_all(&dir).expect("a folder");
        Pair {
            checkpoint: dir.join("session.json"),
            log: dir.join("orders.jsonl"),
        }
    }
}

struct Pair {
    checkpoint: PathBuf,
    log: PathBuf,
}

impl Pair {
    fn files(&self) -> [Vec<u8>; 2] {
        [&self.checkpoint, &self.log].map(|file| fs::read(file).expect("a file of the pair"))
    }

    fn checkpoint(&self) -> Value {
        serde_json::from_slice(&self.files()[0]).expect("JSON")
    }

    /// The command line of `sim session` for the pair.
    fn args(&self, action: &[&str]) -> Vec<String> {
        let files = [
            "--checkpoint",
            text(&self.checkpoint),
            "--log",
            text(&self.log),
        ];
        let args = action[..1].iter().chain(&files).chain(&action[1..]);
        args.map(|arg| arg.to_string()).collect()
    }

    fn act(&self, root: &Path, run: &Choice, action: &[&str]) -> Result<(), Refusal> {
        let mut args = self.args(action);
        args.extend(["--path".to_string(), text(root).to_string()]);
        run_as(parse(args.iter()).expect("a command"), run.clone())
    }

    fn done(&self, root: &Path, run: &Choice, action: &[&str]) {
        let done = self.act(root, run, action);
        done.unwrap_or_else(|refusal| panic!("{action:?}: {refusal}"));
    }

    /// Why the command is refused, which leaves both files as they were.
    fn refused(&self, root: &Path, run: &Choice, action: &[&str]) -> String {
        let before = self.files();
        let refusal = self.act(root, run, action).expect_err("refused");
        assert_eq!(self.files(), before, "{action:?}");
        refusal.to_string()
    }
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a path in UTF-8")
}

/// Every file under a folder with its bytes.
fn contents(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(contents(&path));
        } else {
            found.insert(path.clone(), fs::read(path).expect("a file"));
        }
    }
    found
}

const INIT: [&str; 7] = ["init", "--map", MAP, "--months", "4", "--seed", "7"];

/// Two stations, the line between them, a train and its schedule.
const ORDERS: [&[&str]; 5] = [
    &[
        "order",
        "--order",
        r#"{"build-station":{"at":[3000.0,3000.0],"heading":0.0}}"#,
    ],
    &[
        "order",
        "--order",
        r#"{"build-station":{"at":[6000.0,3000.0],"heading":0.0}}"#,
    ],
    &["route", "--from", "1", "--to", "2"],
    &[
        "order",
        "--order",
        r#"{"buy-train":{"cars":["Boxcar"],"locomotive":"Old Loco"}}"#,
    ],
    &[
        "order",
        "--order",
        r#"{"assign-schedule":{"dwell_ticks":3,"stops":[1000000,1000001],"train":1}}"#,
    ],
];

/// Begins a game, gives every order and plays two months of it.
fn play(pair: &Pair, root: &Path, run: &Choice) {
    pair.done(root, run, &INIT);
    for order in ORDERS {
        pair.done(root, run, order);
    }
    pair.done(root, run, &["step", "--ticks", "60"]);
}

/// The default and each profile by name: a railway is built, a train sent off,
/// the horizon moved, and the game opened, recovered and played on. It comes to
/// one state however it is stepped, and vanilla's is the same named or not.
#[test]
fn a_game_is_played_and_resumed_under_every_selector() {
    let lab = Lab::new();
    let mut ends = Vec::new();
    for profile in [None, Some(VANILLA), Some(CORE), Some(FULL)] {
        let (root, run) = (lab.root(profile.unwrap_or_default()), lab.run(profile));
        let name = profile.map_or("unnamed", Profile::id);
        let pair = lab.pair(name);
        play(&pair, &root, &run);
        let kept = pair.checkpoint();
        assert_eq!(kept["orders"], ORDERS.len(), "{name}");
        assert_eq!(kept["version"], if profile.is_some() { 2 } else { 1 });
        assert_eq!(kept["profile"]["id"].as_str(), profile.map(Profile::id));
        for action in [&["resume"][..], &["recover"]] {
            pair.done(&root, &run, action);
        }
        assert_eq!(pair.checkpoint(), kept, "{name}: opening changes nothing");
        for action in [
            &["set-horizon", "--months", "6"][..],
            &["step", "--ticks", "30"],
        ] {
            pair.done(&root, &run, action);
        }

        // The same without a stop, through the store the window plays with.
        let whole = lab.pair(&format!("{name}-whole"));
        whole.done(&root, &run, &INIT);
        let (checkpoint, log) = (whole.checkpoint.clone(), whole.log.clone());
        let opened = SessionStore::open_as(checkpoint, log, Some(root.clone()), run.clone());
        let mut session = opened.unwrap_or_else(|refusal| panic!("{refusal}")).session;
        let (checkpoint, log) = (pair.checkpoint.clone(), pair.log.clone());
        let played = SessionStore::open_as(checkpoint, log, Some(root.clone()), run.clone());
        let played = played.unwrap_or_else(|refusal| panic!("{refusal}")).session;
        for order in played.orders() {
            session.step_ticks(order.at_tick - session.tick());
            session.apply(order.order.clone()).expect("applied");
        }
        session.step_ticks(played.tick() - session.tick());
        assert_eq!(session.tick(), 90, "{name}");
        assert_eq!(session.state_digest(), played.state_digest(), "{name}");
        let trip = &session.trains()[0];
        assert!(
            trip.trip.is_some() || trip.last.is_some(),
            "{name}: it runs"
        );
        ends.push(session.state_digest());
    }
    assert_eq!(ends[0], ends[1], "vanilla, named or not");
}

/// Every kept game against every other selector and every other installation.
#[test]
fn a_game_opens_nowhere_else() {
    let lab = Lab::new();
    for kept in Profile::ALL {
        let pair = lab.pair(kept.id());
        play(&pair, &lab.root(kept), &lab.run(kept));
        for named in [None, Some(VANILLA), Some(CORE), Some(FULL)] {
            for held in Profile::ALL {
                if named.unwrap_or_default() == kept && held == kept {
                    pair.done(&lab.root(held), &lab.run(named), &["resume"]);
                    continue;
                }
                for action in [&["resume"][..], &["step", "--ticks", "1"], &["recover"]] {
                    let why = pair.refused(&lab.root(held), &lab.run(named), action);
                    assert!(why.starts_with("ProfileMismatch"), "{kept} {held}: {why}");
                    // The game's own word comes before the installation is read.
                    let first = why.contains(&format!("kept as {kept},"));
                    assert_eq!(first, named.unwrap_or_default() != kept, "{why}");
                }
            }
        }
    }
}

/// A recipe changes after a game was begun, and is put back.
#[test]
fn a_game_waits_for_the_data_it_was_begun_with() {
    let lab = Lab::new();
    for profile in Profile::ALL {
        let (root, run) = (lab.root(profile), lab.run(profile));
        let pair = lab.pair(profile.id());
        play(&pair, &root, &run);
        let recipe = root.join("Data/BuildingTypes/Mill.bca");
        let old = fs::read(&recipe).expect("a recipe");
        fs::write(&recipe, made_up::works("Mill", "Grain", "Flour")).expect("changed");
        let why = pair.refused(&root, &run, &["resume"]);
        assert!(why.starts_with("ProfileMismatch"), "{profile}: {why}");
        fs::write(&recipe, old).expect("put back");
        pair.done(&root, &run, &["step", "--ticks", "1"]);
    }
}

/// A game of version 1, which names no profile: vanilla's, by name or without,
/// and kept as it is. No community run takes it.
#[test]
fn a_legacy_game_is_vanillas_alone() {
    let lab = Lab::new();
    let root = lab.root(VANILLA);
    let pair = lab.pair("legacy");
    play(&pair, &root, &lab.run(None));
    for run in [lab.run(None), lab.run(VANILLA)] {
        pair.done(&root, &run, &["resume"]);
        pair.done(&root, &run, &["step", "--ticks", "5"]);
        let kept = pair.checkpoint();
        assert_eq!(
            (&kept["version"], &kept["profile"]),
            (&1.into(), &Value::Null)
        );
    }
    for profile in [CORE, FULL] {
        let why = pair.refused(&lab.root(profile), &lab.run(profile), &["resume"]);
        assert!(why.contains("kept without a profile"), "{why}");
    }
}

/// Maps and saves of the versions nobody proved make no game of any profile.
#[test]
fn an_unproven_version_is_refused_under_every_selector() {
    let lab = Lab::new();
    for profile in [None, Some(VANILLA), Some(CORE), Some(FULL)] {
        let (root, run) = (lab.root(profile.unwrap_or_default()), lab.run(profile));
        for version in [9801u32, 9901] {
            let mut bytes = made_up::map();
            bytes[..4].copy_from_slice(&version.to_le_bytes());
            fs::write(root.join("maps/Later.gmp"), &bytes).expect("written");
            let save = lab.dir.join("later.gms");
            fs::write(&save, &bytes).expect("written");
            let pair = lab.pair(&format!("later-{version}"));
            for source in [["--map", "Later"], ["--save", text(&save)]] {
                let init = ["init", source[0], source[1], "--months", "2"];
                let refusal = pair.act(&root, &run, &init).expect_err("refused");
                let told = refusal.to_string();
                assert!(told.contains("970"), "{version} {source:?}: {told}");
                assert!(!pair.checkpoint.exists() && !pair.log.exists());
            }
        }
    }
}

/// Games of all profiles in turn, some refused: no installation changes, no game
/// changes another's files, and the default game after them is the one before.
#[test]
fn the_profiles_keep_out_of_each_others_way() {
    let lab = Lab::new();
    let before = Profile::ALL.map(|profile| contents(&lab.root(profile)));
    let mut defaults = Vec::new();
    let mut kept: BTreeMap<PathBuf, Vec<u8>> = BTreeMap::new();
    for (turn, profile) in [None, Some(CORE), None, Some(FULL), None]
        .iter()
        .enumerate()
    {
        let (root, run) = (lab.root(profile.unwrap_or_default()), lab.run(*profile));
        let pair = lab.pair(&format!("{turn}"));
        play(&pair, &root, &run);
        // One that is refused leaves nothing.
        let wrong = lab.pair(&format!("{turn}-wrong"));
        let other = lab.root(if *profile == Some(CORE) { FULL } else { CORE });
        let other_run = lab.run(profile.unwrap_or(VANILLA));
        assert!(wrong.act(&other, &other_run, &INIT).is_err());
        assert!(!wrong.checkpoint.exists() && !wrong.log.exists());

        let files = String::from_utf8(pair.files().concat()).expect("text");
        for one in Profile::ALL {
            let own = *profile == Some(one);
            assert_eq!(files.contains(&format!("\"{one}\"")), own, "{turn} {one}");
        }
        assert!(!files.contains(text(&lab.dir)), "no path");
        if profile.is_none() {
            defaults.push(pair.checkpoint()["state_sha256"].clone());
        }
        let now = contents(&lab.dir.join("games"));
        for (path, bytes) in &kept {
            assert_eq!(now.get(path), Some(bytes), "{}", path.display());
        }
        kept = now;
    }
    assert_eq!((&defaults[0], &defaults[0]), (&defaults[1], &defaults[2]));
    let after = Profile::ALL.map(|profile| contents(&lab.root(profile)));
    assert!(before == after, "an installation was written to");
}

/// The program itself on the made-up vanilla installation, which it admits as an
/// altered one: the option missing, given, wrong, and without a root.
#[test]
fn the_program_takes_the_default_and_the_explicit_selector() {
    let lab = Lab::new();
    let root = lab.root(VANILLA);
    let program = |args: &[String]| -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
        for profile in Profile::ALL {
            command.env_remove(profile.root_variable());
        }
        command.env("RT3_HOME", &root).args(args);
        command.output().expect("rt3ctl runs")
    };
    let session = |pair: &Pair, action: &[&str], more: &[&str]| {
        let mut args = vec!["sim".to_string(), "session".to_string()];
        args.extend(pair.args(action));
        args.extend(more.iter().map(|arg| arg.to_string()));
        program(&args)
    };
    let mut states = Vec::new();
    for more in [&[][..], &["--profile", "vanilla-105"]] {
        let pair = lab.pair(&format!("program-{}", more.len()));
        for action in [
            &INIT[..],
            ORDERS[0],
            &["step", "--ticks", "40"],
            &["resume"],
        ] {
            let ran = session(&pair, action, more);
            let error = String::from_utf8_lossy(&ran.stderr).into_owned();
            assert!(ran.status.success(), "{action:?} {more:?}: {error}");
            assert_eq!(
                error.contains("altered") || error.contains("not as recorded"),
                !more.is_empty() && action[0] == "init",
                "{action:?}: {error}"
            );
        }
        states.push(pair.checkpoint()["state_sha256"].clone());
    }
    assert_eq!(states[0], states[1]);
    // The variable is vanilla's: a community run has no root, and does not take it.
    for profile in [CORE, FULL] {
        let pair = lab.pair(profile.id());
        let ran = session(&pair, &INIT, &["--profile", profile.id()]);
        let error = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert_eq!(ran.status.code(), Some(1), "{error}");
        assert!(error.contains(profile.root_variable()), "{error}");
        let path = ["--profile", profile.id(), "--path", text(&root)];
        let ran = session(&pair, &INIT, &path);
        assert!(!ran.status.success());
        assert!(!pair.checkpoint.exists() && !pair.log.exists());
    }
}
