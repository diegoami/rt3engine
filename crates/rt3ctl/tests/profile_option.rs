//! `--profile` at every entry point (#457). What a command prints without the
//! option is pinned here from the program as it was before it had one.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use rt3_kit::profile::Profile;
use rt3_kit::save::sha256;
use serde_json::Value;

const VANILLA: Profile = Profile::Vanilla105;
const CORE: Profile = Profile::Community106;
const FULL: Profile = Profile::Community106Full;
const VARIABLES: [&str; 3] = ["RT3_HOME", "RT3_HOME_106", "RT3_HOME_106_FULL"];

fn file(variable: &str) -> Option<PathBuf> {
    let path = std::env::var_os(variable).filter(|path| !path.is_empty());
    let Some(path) = path.map(PathBuf::from) else {
        eprintln!("{variable} unset; skipping what needs it");
        return None;
    };
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Some(repository.join(path))
}

fn home(profile: Profile) -> Option<PathBuf> {
    file(profile.root_variable())
}

struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rt3-option-{}-{next}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a folder");
        Temp(path)
    }

    fn files(&self) -> usize {
        fs::read_dir(&self.0).expect("a folder").count()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug)]
struct Ran {
    code: Option<i32>,
    out: Vec<u8>,
    err: String,
}

impl Ran {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.out).into_owned()
    }

    /// The report on standard output, or the line `sim run` ends with.
    fn json(&self) -> Value {
        let last = self.err.lines().last().unwrap_or_default();
        serde_json::from_slice(&self.out)
            .ok()
            .filter(|report: &Value| report.get("profile").is_some())
            .or_else(|| serde_json::from_str(last).ok())
            .unwrap_or_else(|| panic!("no report with a profile: {self:?}"))
    }
}

/// Runs the program with these root variables alone.
fn run_with(roots: &[(&str, &Path)], args: &[&str]) -> Ran {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
    for variable in VARIABLES {
        command.env_remove(variable);
    }
    command.envs(roots.iter().copied());
    let output = command.args(args).output().expect("rt3ctl runs");
    Ran {
        code: output.status.code(),
        out: output.stdout,
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn run(args: &[&str]) -> Ran {
    run_with(&[], args)
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a path in UTF-8")
}

fn digest(bytes: &[u8]) -> String {
    let digest = sha256(bytes);
    (digest[..8].iter())
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// `args` with the save and the track save in place of `@save` and `@track`;
/// none where that file is not there.
fn filled(args: &str) -> Option<Vec<String>> {
    args.split('|')
        .map(|arg| match arg {
            "@save" => file("RT3_SAVE").map(|path| text(&path).to_owned()),
            "@track" => file("RT3_TRACK_SAVE").map(|path| text(&path).to_owned()),
            other => Some(other.to_owned()),
        })
        .collect()
}

/// The commands that make a world of an installation, and the digest of what
/// each printed for vanilla before #457.
const WORLDS: [(&str, &str); 12] = [
    ("sim|inspect|Germantown", "dcece36105271643"),
    ("sim|inspect|Germantown|--json", "96831e43fa7d2da4"),
    ("sim|run|Germantown|--months|3", "06f15dd1c58d3daa"),
    ("sim|freight|Germantown|--months|6", "6ccb6533a693af3c"),
    (
        "sim|freight|Germantown|--months|6|--json",
        "436271a271deb13c",
    ),
    ("sim|compare|British Isles|--save|@save", "c22a40110fee2d5c"),
    (
        "sim|compare|British Isles|--save|@save|--json",
        "d9a0418ed5139d99",
    ),
    ("sim|boot|--save|@track|--months|2", "2951901d74dd05f2"),
    (
        "sim|boot|--save|@track|--months|2|--json",
        "72fbbf5170fdeea7",
    ),
    (
        "sim|boot|--save|@track|--months|2|--json|--saved-consist",
        "1caa9a854b575c8f",
    ),
    ("sim|company|--track-save|@track", "45fac2220a533af3"),
    ("sim|company|--track-save|@track|--json", "f5d66d9d8bb509c9"),
];

/// The commands that list an installation's files, and the same digests for the
/// three installations. `map terrain` prints the map's path, which is cut.
const LISTS: [(&str, [&str; 3]); 10] = [
    (
        "inventory",
        ["1859357aa3fd5120", "aa8588b8eb3b9e3e", "776ecc0766d9cb9f"],
    ),
    (
        "inventory|--json",
        ["81290aa2cfac7864", "000f902fc341dc3e", "b553977c1eedc128"],
    ),
    (
        "inventory|--excluded",
        ["98b51d30b0644c6e", "97447eb076bc0e58", "fa94987af5c2332c"],
    ),
    // The full patch's nineteen archives in `PopTopExtraContent` were not listed
    // before; vanilla and the core patch have none there.
    (
        "pk4|list",
        ["2d49518c243fb623", "2d49518c243fb623", "a64bd51b9b94afe2"],
    ),
    (
        "pk4|list|--json",
        ["1157b6b46a8fa0f3", "1157b6b46a8fa0f3", "22aa3dcd2f50d803"],
    ),
    (
        "models|corpus|--json",
        ["adbf5133fe2c48f2", "adbf5133fe2c48f2", "3343bb7763bd09f3"],
    ),
    (
        "typed|list",
        ["b7d21351177b29b3", "b7d21351177b29b3", "e36ce2cfaf4a3526"],
    ),
    (
        "typed|list|--json",
        ["11398e5b725d612e", "11398e5b725d612e", "5c3d06a8fc7e0356"],
    ),
    ("map|list", ["7be75f830120bb7b"; 3]),
    ("map|list|--json", ["1ee73468d3c136c4"; 3]),
];

fn with<'a>(args: &'a [String], more: &[&'a str]) -> Vec<&'a str> {
    let args = args.iter().map(String::as_str);
    args.chain(more.iter().copied()).collect()
}

/// Every case on a few threads.
fn each<T: Sync>(cases: &[T], check: impl Fn(&T) + Sync) {
    thread::scope(|scope| {
        for part in cases.chunks(cases.len().div_ceil(4).max(1)) {
            scope.spawn(|| part.iter().for_each(&check));
        }
    });
}

/// The default, with the root from `--path` and from the variable: standard
/// output is what it was, and nothing is said of a profile.
#[test]
fn a_run_without_the_option_prints_what_it_always_did() {
    let Some(vanilla) = home(VANILLA) else { return };
    each(&WORLDS, |(args, expected)| {
        let Some(args) = filled(args) else { return };
        for ran in [
            run(&with(&args, &["--path", text(&vanilla)])),
            run_with(&[("RT3_HOME", &vanilla)], &with(&args, &[])),
        ] {
            assert_eq!(ran.code, Some(0), "{args:?}: {}", ran.err);
            assert_eq!(digest(&ran.out), *expected, "{args:?}");
            assert!(!ran.err.contains("rt3ctl:"), "{args:?}: {}", ran.err);
            assert!(!ran.err.contains("profile"), "{args:?}: {}", ran.err);
        }
    });
}

/// A listing with the profile's name for the folder's own, which a player's installation has
/// (#757), and with nothing beside the game: the digests are of copies like that.
fn by_its_profiles_name(listed: &str, home: &Path, profile: Profile) -> String {
    let folder = home.file_name().and_then(|name| name.to_str());
    let folder = folder.expect("a name in UTF-8");
    // One of the game's own files has the name that its folder has at a player's.
    let own = "Launch Railroad Tycoon 3.lnk";
    let parts = listed
        .split(own)
        .map(|part| part.replace(folder, profile.id()));
    let listed = parts.collect::<Vec<_>>().join(own);
    // The copies have nothing beside the game, and a player's folder may (#768).
    let number = |word: &str| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit());
    let lines = listed.split('\n').map(|line| {
        if !line.starts_with("not counted: ") {
            return line.to_string();
        }
        let words = line.split(' ');
        let words = words.map(|word| if number(word) { "0" } else { word });
        words.collect::<Vec<_>>().join(" ")
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The listings, which do not ask whose folder it is, and those of a named
/// profile, which say on standard error whose it was found to be.
#[test]
fn a_listing_is_the_same_with_and_without_the_option() {
    for (place, profile) in Profile::ALL.into_iter().enumerate() {
        let Some(home) = home(profile) else { continue };
        each(&LISTS, |(args, expected)| {
            let args = filled(args).expect("no save in it");
            let ran = run(&with(&args, &["--path", text(&home)]));
            assert_eq!((ran.code, &*ran.err), (Some(0), ""), "{profile} {args:?}");
            let listed = by_its_profiles_name(&ran.text(), &home, profile);
            // What a player's own folder has beside the game is no list of ours.
            if args[..] != ["inventory", "--excluded"] || home.ends_with(profile.id()) {
                assert_eq!(
                    digest(listed.as_bytes()),
                    expected[place],
                    "{profile} {args:?}"
                );
            }

            let named = with(&args, &["--profile", profile.id(), "--path", text(&home)]);
            let named = run(&named);
            if args[0] == "models" && profile == FULL {
                assert_eq!(named.code, Some(2));
                assert!(named.err.contains("--profile does not apply here"));
                return;
            }
            assert_eq!(named.code, Some(0), "{profile} {args:?}: {}", named.err);
            assert_eq!(named.out, ran.out, "{profile} {args:?}");
            assert!(named.err.contains(profile.id()), "{}", named.err);
            assert!(!named.err.contains(text(&home)), "no path: {}", named.err);
        });
    }
}

/// `map terrain` prints the map's path, so its digest is not one for all.
#[test]
fn the_terrain_listing_is_the_same_too() {
    const EXPECTED: [&str; 3] = ["42760ff3e00be26a", "42760ff3e00be26a", "42760ff3e00be26a"];
    for (profile, expected) in Profile::ALL.into_iter().zip(EXPECTED) {
        let Some(home) = home(profile) else { continue };
        let args = ["map", "terrain", "Germantown", "--path", text(&home)];
        let ran = run(&args);
        // The path of the map is told as the system writes it.
        let cut = ran.text().replace(text(&home), "");
        let cut = cut.replacen(r"\maps\", "/maps/", 1);
        assert_eq!(digest(cut.as_bytes()), expected, "{profile}");
        let named = run(&[&args[..], &["--profile", profile.id()]].concat());
        assert_eq!(named.out, ran.out, "{profile}: {}", named.err);
    }
}

/// Each profile by its name, with the root from its own variable: the report
/// says what was played, without a path. On vanilla it is the default's report
/// and that one member.
#[test]
fn a_world_of_each_profile_says_what_it_is() {
    for profile in Profile::ALL {
        let Some(home) = home(profile) else { continue };
        let roots = [(profile.root_variable(), home.as_path())];
        each(&WORLDS, |(args, _)| {
            let Some(args) = filled(args) else { return };
            let ran = run_with(&roots, &with(&args, &["--profile", profile.id()]));
            assert_eq!(ran.code, Some(0), "{profile} {args:?}: {}", ran.err);
            assert!(ran.err.contains(profile.id()), "{}", ran.err);
            let note = ran.err.contains("1.06's own are not applied here");
            assert_eq!(note, profile != VANILLA, "{}", ran.err);
            let all = ran.text() + &ran.err;
            assert!(!all.contains(text(&home)), "no path: {all}");
            let reports = args.iter().any(|arg| arg == "--json") || args[1] == "run";
            if reports {
                let mut report = ran.json();
                let said = report["profile"].take();
                assert_eq!(said["id"], profile.id());
                assert_eq!(said["rules"], profile.rules().id());
                assert_eq!(said["rules_applied"], "1.05");
                let content = said["content"].as_str().expect("the content");
                assert!(content.starts_with("rt3-content/v1:"), "{content}");
                assert!(ran.err.contains(content), "{}", ran.err);
                if profile == VANILLA && args[1] != "run" {
                    let plain = run(&with(&args, &["--path", text(&home)]));
                    let plain: Value = serde_json::from_slice(&plain.out).expect("JSON");
                    report.as_object_mut().expect("an object").remove("profile");
                    assert_eq!(report, plain, "{args:?}");
                }
            } else if profile == VANILLA && args[1] != "boot" {
                let plain = run(&with(&args, &["--path", text(&home)]));
                assert_eq!(ran.out, plain.out, "{args:?}");
            }
        });
    }
}

/// Without the option a community installation makes no world and begins no
/// game, whatever names it.
#[test]
fn a_community_installation_is_not_played_unasked() {
    for profile in [CORE, FULL] {
        let Some(home) = home(profile) else { continue };
        let temp = Temp::new();
        let checkpoint = temp.0.join("session.json");
        let log = temp.0.join("orders.jsonl");
        let mut cases: Vec<Vec<String>> =
            WORLDS.iter().filter_map(|(args, _)| filled(args)).collect();
        for source in [
            "--map|Go West!|--months|12",
            "--save|@track|--months|2|--saved-consist",
        ] {
            let Some(source) = filled(source) else {
                continue;
            };
            let begin = ["sim", "session", "init", "--checkpoint", text(&checkpoint)];
            let begin = begin.into_iter().chain(["--log", text(&log)]);
            cases.push(begin.map(str::to_owned).chain(source).collect());
        }
        cases.extend(filled("observe|British Isles|--port|0|--track-save|@track"));
        each(&cases, |args| {
            for (ran, from) in [
                (run(&with(args, &["--path", text(&home)])), "--path"),
                (
                    run_with(&[("RT3_HOME", &home)], &with(args, &[])),
                    "RT3_HOME",
                ),
            ] {
                assert_eq!(ran.code, Some(1), "{args:?}: {}", ran.err);
                assert!(ran.out.is_empty(), "{args:?}");
                let why = format!(
                    "vanilla-105 (root from {from}): this installation is {profile}. Choose \
                     {profile} for this run, or name a root of vanilla-105. The option for it is \
                     --profile {profile}"
                );
                assert!(ran.err.trim_end().ends_with(&why), "{args:?}: {}", ran.err);
            }
        });
        assert_eq!(temp.files(), 0, "nothing was written");
    }
}

/// What the option is not for refuses it. Without it these print what they did.
#[test]
fn a_command_that_reads_no_installation_refuses_the_option() {
    let temp = Temp::new();
    let checkpoint = text(&temp.0.join("pair.json")).to_owned();
    let log = text(&temp.0.join("pair.jsonl")).to_owned();
    let pair = format!("--checkpoint|{checkpoint}|--log|{log}");
    let refused = [
        "save|inspect|--path|no.gms".to_owned(),
        "save|diff|--path-a|no.gms|--path-b|no.gms".to_owned(),
        "map|markers|no.gmp".to_owned(),
        "map|buildings|no.gmp".to_owned(),
        "map|heading-fit|no.json".to_owned(),
        "map|heading-draft|no.gmp|--series|a|--type|b".to_owned(),
        "render".to_owned(),
        "pk4|list|--archive|no.pk4".to_owned(),
        format!("sim|init|{pair}|--station|1:A"),
        format!("sim|build-track|{pair}|--from|1|--to|2|--length|3"),
        format!("sim|buy-train|{pair}|--locomotive|a"),
        format!("sim|assign-schedule|{pair}"),
        format!("sim|replay|{pair}"),
        format!("sim|recover|{pair}"),
    ];
    for args in &refused {
        let args: Vec<&str> = args.split('|').collect();
        for profile in Profile::ALL {
            let ran = run(&[&args[..], &["--profile", profile.id()]].concat());
            assert_eq!(ran.code, Some(2), "{args:?}: {}", ran.err);
            assert!(ran.err.contains("--profile does not apply here"));
            assert!(ran.out.is_empty());
        }
    }
    assert_eq!(temp.files(), 0, "nothing was written");

    let before = [
        ("render", "bbf6271117fea021"),
        ("map|buildings|@track", "900203ba6c7ffc02"),
        ("save|inspect|--path|@track|--json", "3008d7b4cd12455e"),
    ];
    for (args, expected) in before {
        let Some(args) = filled(args) else { continue };
        let ran = run(&with(&args, &[]));
        assert_eq!((ran.code, &*ran.err), (Some(0), ""), "{args:?}");
        assert_eq!(digest(&ran.out), expected, "{args:?}");
    }
}

#[test]
fn a_missing_or_contradictory_option_stops_the_run() {
    let start = ["sim", "inspect", "Germantown"];
    for (more, why) in [
        (&["--profile"][..], "--profile needs a value"),
        (&["--profile", "--json"], "--profile needs a value"),
        (&["--profile", "1.06"], "vanilla-105, community-106"),
        (
            &["--profile", "Community-106"],
            "vanilla-105, community-106",
        ),
        (
            &["--profile", "vanilla-105", "--profile", "community-106"],
            "--profile is given twice",
        ),
        (&["--profile", "community-106"], "RT3_HOME_106"),
    ] {
        let ran = run(&[&start[..], more].concat());
        assert_eq!(ran.code, Some(2), "{more:?}: {}", ran.err);
        assert!(ran.err.contains(why), "{more:?}: {}", ran.err);
        assert!(ran.out.is_empty());
    }
    // Another profile's variable is no root, and a wrong folder ends the search.
    if let Some(vanilla) = home(VANILLA) {
        let named = [&start[..], &["--profile", "community-106"]].concat();
        let ran = run_with(&[("RT3_HOME", &vanilla)], &named);
        assert_eq!(ran.code, Some(2), "{}", ran.err);
        let ran = run(&[&named[..], &["--path", text(&vanilla)]].concat());
        assert_eq!(ran.code, Some(1), "{}", ran.err);
        assert!(ran.err.contains("this installation is vanilla-105"));
        if let Some(core) = home(CORE) {
            let args = [&named[..], &["--path", text(&vanilla)]].concat();
            let ran = run_with(&[("RT3_HOME_106", &core)], &args);
            assert_eq!(ran.code, Some(1), "{}", ran.err);
        }
    }
}

/// A game begun, played on, recovered and opened with the option, and what the
/// wrong option, or none, says of it.
#[test]
fn a_session_takes_the_option_at_every_step() {
    for profile in Profile::ALL {
        let Some(home) = home(profile) else { continue };
        let temp = Temp::new();
        let checkpoint = temp.0.join("session.json");
        let log = temp.0.join("orders.jsonl");
        let session = |action: &[&str], more: &[&str]| {
            let files = ["--checkpoint", text(&checkpoint), "--log", text(&log)];
            let roots = [(profile.root_variable(), home.as_path())];
            let start = ["sim", "session", action[0]];
            run_with(&roots, &[&start[..], &files, &action[1..], more].concat())
        };
        let named = ["--profile", profile.id()];
        let files = || [&checkpoint, &log].map(|file| fs::read(file).expect("a file"));
        for action in [
            &["init", "--map", "Go West!", "--months", "12"][..],
            &["step", "--ticks", "7"],
            &["set-horizon", "--months", "13"],
            &["recover"],
        ] {
            let ran = session(action, &named);
            assert_eq!(ran.code, Some(0), "{profile} {action:?}: {}", ran.err);
        }
        let ran = session(&["resume", "--json"], &named);
        assert_eq!(ran.json()["profile"]["id"], profile.id());
        assert!(!ran.text().contains(text(&home)), "no path");
        let ran = session(&["resume"], &named);
        assert!(ran.text().contains(&format!("profile {profile} with ")));

        // Under the other profiles, and under none, nothing opens or changes.
        let kept = files();
        let how = format!("--profile {profile}");
        for other in Profile::ALL.into_iter().filter(|other| *other != profile) {
            for action in [&["resume"][..], &["step", "--ticks", "1"], &["recover"]] {
                let more = ["--profile", other.id(), "--path", text(&home)];
                let ran = session(action, &more);
                assert_eq!(ran.code, Some(1), "{other} {action:?}");
                assert!(ran.err.contains(&how), "{}", ran.err);
            }
        }
        let ran = session(&["resume"], &["--path", text(&home)]);
        assert_eq!(ran.code == Some(0), profile == VANILLA, "{}", ran.err);
        if profile != VANILLA {
            assert!(ran.err.contains(&how), "{}", ran.err);
        }
        assert_eq!(files(), kept);

        // An order that was logged and not checkpointed: the advice can be
        // followed as it stands.
        let ran = session(&["set-horizon", "--months", "14"], &named);
        assert_eq!(ran.code, Some(0), "{}", ran.err);
        fs::write(&checkpoint, &kept[0]).expect("put back");
        let ran = session(&["resume"], &named);
        assert!(ran.err.contains("recover"), "{}", ran.err);
        assert!(ran.err.contains(&how), "{}", ran.err);
    }
}

/// A game of version 1 goes on where it always did. On a community
/// installation one line says what that is.
#[test]
fn a_game_that_names_no_profile_goes_on_anywhere() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = repository.join("tools/fixtures/session-v0.11.0");
    let mut ends = Vec::new();
    for profile in Profile::ALL {
        let Some(home) = home(profile) else { continue };
        let temp = Temp::new();
        let checkpoint = temp.0.join("session.json");
        let log = temp.0.join("orders.jsonl");
        fs::copy(fixture.join("session.json"), &checkpoint).expect("copied");
        fs::copy(fixture.join("orders.jsonl"), &log).expect("copied");
        let start = ["sim", "session", "step", "--ticks", "7"];
        let files = ["--checkpoint", text(&checkpoint), "--log", text(&log)];
        let ran = run(&[&start[..], &files, &["--path", text(&home)]].concat());
        if profile == VANILLA {
            assert_eq!(ran.err, "");
        } else {
            let note = format!("this installation is {profile}");
            assert!(ran.err.contains(&note), "{}", ran.err);
        }
        if profile == FULL {
            // Its data makes another game of the same orders, as before.
            assert_eq!(ran.code, Some(1), "{}", ran.err);
            assert!(ran.err.contains("CheckpointCorrupt"), "{}", ran.err);
            continue;
        }
        assert_eq!(ran.code, Some(0), "{profile}: {}", ran.err);
        assert!(ran.err.lines().count() <= 1, "{}", ran.err);
        ends.push(fs::read(&checkpoint).expect("a checkpoint"));
    }
    if home(VANILLA).is_some() {
        assert_eq!(digest(&ends[0]), "71f0628e23dbe022");
    }
}

/// Community runs that succeed, fail and are stopped, between two default runs
/// from the same folder: the second prints what the first did.
#[test]
fn no_run_leaves_a_profile_to_the_next() {
    let (Some(vanilla), Some(core)) = (home(VANILLA), home(CORE)) else {
        return;
    };
    let temp = Temp::new();
    let start = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
        command.current_dir(&temp.0).env("HOME", &temp.0);
        command
            .env("XDG_CONFIG_HOME", &temp.0)
            .env("XDG_CACHE_HOME", &temp.0);
        command.env("RT3_HOME", &vanilla).env("RT3_HOME_106", &core);
        command.env_remove("RT3_HOME_106_FULL").args(args);
        command
    };
    let freight = ["sim", "freight", "Germantown", "--months", "6", "--json"];
    let default = || start(&freight).output().expect("rt3ctl runs");
    let first = default();
    assert_eq!(digest(&first.stdout), "436271a271deb13c");
    let named = |profile| [&freight[..], &["--profile", profile]].concat();
    let ran = start(&named("community-106")).output().expect("runs");
    assert!(ran.status.success());
    let ran = start(&named("community-106-full")).output().expect("runs");
    assert!(!ran.status.success());
    let mut stopped = start(&named("community-106")).spawn().expect("runs");
    stopped.kill().expect("stopped");
    stopped.wait().expect("ended");
    let second = default();
    assert_eq!(second.stdout, first.stdout);
    assert_eq!(second.stderr, first.stderr);
    assert_eq!(temp.files(), 0, "no run leaves a file");
}

/// A save that names what the installation lacks is refused by every command
/// that takes one, where the profile is named. Without it nobody looks.
#[test]
fn a_save_of_another_installation_makes_no_world() {
    let Some(vanilla) = home(VANILLA) else { return };
    let temp = Temp::new();
    for folder in [
        "Data/CargoTypes",
        "Data/BuildingTypes",
        "Data/EngineTypes",
        "maps",
    ] {
        fs::create_dir_all(temp.0.join(folder)).expect("a folder");
        for entry in fs::read_dir(vanilla.join(folder)).expect("a folder") {
            let name = entry.expect("a file").file_name();
            let map = folder == "maps" && name != "British Isles.gmp";
            if map || name == "Church.bty" {
                continue;
            }
            let file = Path::new(folder).join(name);
            fs::copy(vanilla.join(&file), temp.0.join(&file)).expect("copied");
        }
    }
    for args in [
        "sim|boot|--save|@track|--months|2",
        "sim|compare|British Isles|--save|@save",
        "sim|company|--track-save|@track",
        "observe|British Isles|--port|0|--track-save|@track",
    ] {
        let Some(args) = filled(args) else { continue };
        let named = ["--path", text(&temp.0), "--profile", "vanilla-105"];
        let ran = run(&with(&args, &named));
        assert_eq!(ran.code, Some(1), "{args:?}: {}", ran.err);
        assert!(ran.out.is_empty(), "{args:?}");
        assert!(ran.err.contains("building Church"), "{}", ran.err);
        if args[0] == "sim" {
            let ran = run(&with(&args, &["--path", text(&temp.0)]));
            assert_eq!(ran.code, Some(0), "{args:?}: {}", ran.err);
        }
    }
}
