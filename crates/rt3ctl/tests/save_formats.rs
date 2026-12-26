//! `rt3ctl` on files of the versions 9801 and 9901 (#454): saves are listed by `save
//! inspect` and `save diff` and refused by whatever would make a world of one, and a map of
//! 1.06 is played by a run of 1.06 alone.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn rt3ctl(args: &[&str], paths: &[&Path]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
    command.args(args).args(paths);
    command.output().expect("rt3ctl runs")
}

/// The variable's save, or the one of that name beside the vanilla start.
fn start(variable: &str, beside: &str) -> Option<PathBuf> {
    let named = |name: &str| {
        let path = std::env::var_os(name).filter(|path| !path.is_empty())?;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Some(root.join(path))
    };
    let path = named(variable).or_else(|| {
        let start = named("RT3_CONTROL_SAVE_105")?;
        Some(start.with_file_name(beside)).filter(|path| !beside.is_empty() && path.is_file())
    });
    if path.is_none() {
        eprintln!("{variable} unset; skipping what needs that save");
    }
    path
}

fn error(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty());
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_start_of_version_9901_is_listed_and_played_by_nothing() {
    let minimal = start("RT3_CONTROL_SAVE_106", "rt3c-bi-1829-106.gms");
    let full = start("RT3_CONTROL_SAVE_106_FULL", "rt3c-bi-1829-106-full.gms");
    for path in [&minimal, &full].into_iter().flatten() {
        let output = rt3ctl(
            &["save", "inspect", "--json", "--calendar", "--path"],
            &[path],
        );
        assert!(output.status.success(), "{output:?}");
        let listed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
        assert_eq!(listed["version"], 9901);
        assert_eq!(listed["source_map"], "British Isles.gmp");
        assert_eq!(listed["calendar"]["current"], "1829-01-01 00:00");
        assert_eq!(listed["companies"]["names"][2], "Great Republic");

        let refused = error(&rt3ctl(
            &["sim", "boot", "--months", "1", "--save"],
            &[path],
        ));
        assert!(
            refused.contains("not a supported version-9701 save"),
            "{refused}"
        );
    }
    let (Some(minimal), Some(full)) = (minimal, full) else {
        return;
    };
    let diff = |a: &Path, b: &Path| {
        let (a, b) = (a.to_str().expect("text"), b.to_str().expect("text"));
        rt3ctl(&["save", "diff", "--path-a", a, "--path-b", b], &[])
    };
    let output = diff(&minimal, &full);
    assert!(output.status.success(), "{output:?}");
    if let Some(vanilla) = start("RT3_CONTROL_SAVE_105", "") {
        let refused = error(&diff(&vanilla, &minimal));
        assert!(refused.contains("versions 9701 and 9901"), "{refused}");
    }
}

/// A file of `docs/evidence/original-railway-files-v1.md`.
fn railway(name: &str) -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folder = std::env::var_os("RT3_RAILWAY_FILES").filter(|path| !path.is_empty());
    let folder = folder.map_or_else(
        || ".cache/research/original-railway-files-2026-12-24".into(),
        PathBuf::from,
    );
    let path = root.join(folder).join(name);
    if !path.is_file() {
        eprintln!("{name} is not there; skipping what needs it");
        return None;
    }
    Some(path)
}

#[test]
fn a_save_with_a_railway_is_listed_in_every_version_and_played_in_one() {
    for (name, version, cars, stations) in [
        ("rt3c-bi-line-105.gms", 9701, 3, ["Bath", "Gloucester"]),
        ("rt3c-bi-line-106-full.gms", 9901, 3, ["Bath", "Gloucester"]),
        ("rt3c-ec-line-105.gms", 9801, 2, ["Xinxiang", "Puyang"]),
    ] {
        let Some(path) = railway(name) else { continue };
        let all = [
            "save",
            "inspect",
            "--json",
            "--calendar",
            "--consist",
            "--routes",
            "--station-names",
            "--path",
        ];
        let output = rt3ctl(&all, &[&path]);
        assert!(output.status.success(), "{output:?}");
        let listed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
        assert_eq!(listed["version"], version);
        assert_eq!(listed["consists"][0].as_array().map(Vec::len), Some(cars));
        let names = [0, 1].map(|at| listed["station_names"][at]["name"].clone());
        assert_eq!(names, stations);
        assert_eq!(listed["routes"][0]["destinations"][1]["name"], stations[1]);
        if version != 9701 {
            let boot = ["sim", "boot", "--months", "1", "--save"];
            let refused = error(&rt3ctl(&boot, &[&path]));
            assert!(
                refused.contains("not a supported version-9701 save"),
                "{refused}"
            );
        }
    }
}

#[test]
fn a_9701_railway_runs_under_each_profile() {
    let Some(path) = railway("rt3c-bi-line-105.gms") else {
        return;
    };
    for (profile, variable) in [
        ("vanilla-105", "RT3_HOME"),
        ("community-106", "RT3_HOME_106"),
        ("community-106-full", "RT3_HOME_106_FULL"),
    ] {
        if std::env::var_os(variable).is_none_or(|value| value.is_empty()) {
            eprintln!("{variable} unset; skipping the 9701 railway on {profile}");
            continue;
        }
        let output = rt3ctl(
            &[
                "sim",
                "boot",
                "--profile",
                profile,
                "--months",
                "2",
                "--calendar",
                "--saved-route",
                "--json",
                "--save",
            ],
            &[&path],
        );
        assert!(output.status.success(), "{profile}: {output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
        assert_eq!(report["profile"]["id"], profile);
        assert_eq!(report["profile"]["rules_applied"], "1.05");
        assert_eq!(
            report["route"]["station_labels"],
            serde_json::json!(["Bath", "Gloucester"])
        );
        assert_eq!(report["consist"]["source"], "save");
        assert_eq!(report["calendar"]["saved_current"], "1829-02-01 00:46");
        assert_eq!(report["end"]["date"], "1829-04-01 00:46");
        assert_eq!(report["end"]["finished"], true);
    }
}

/// The map that 1.06's editor wrote of *British Isles*, in the place of the shipped one:
/// a game of 1.06 on it is the very game on the shipped one, month by month, with its
/// rivals, freight and events. A run of 1.05 refuses it, and so does one of 1.06 once the
/// map has something new.
#[test]
fn a_map_of_1_06_is_played_as_its_twin_by_1_06_alone() {
    let Some(twin) = railway("rt3c-bi-map-106-full.gmp") else {
        return;
    };
    let named = |name: &str| std::env::var_os(name).filter(|path| !path.is_empty());
    let Some(home) = named("RT3_HOME_106_FULL") else {
        eprintln!("RT3_HOME_106_FULL unset; skipping the game on a map of 1.06");
        return;
    };
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(home);
    let work = std::env::temp_dir().join(format!("rt3-map-106-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let root = work.join("root");
    for folder in [
        "Data/CargoTypes",
        "Data/BuildingTypes",
        "Data/EngineTypes",
        "Data/PopTopExtraContent",
        "maps",
    ] {
        std::fs::create_dir_all(root.join(folder)).expect("a folder");
        if folder == "maps" {
            continue;
        }
        for entry in std::fs::read_dir(home.join(folder)).expect("a folder") {
            let from = entry.expect("a file").path();
            let to = root.join(folder).join(from.file_name().unwrap());
            std::fs::copy(&from, to).expect("copied");
        }
    }
    let shipped = std::fs::read(home.join("maps/British Isles.gmp")).expect("the map");
    let twin = std::fs::read(twin).expect("the map");
    let mut locked = twin.clone();
    locked[974 + 0x39] = 1;
    let session = |map: &[u8], name: &str, profile: &str| {
        std::fs::write(root.join("maps/British Isles.gmp"), map).expect("written");
        let pair = ["json", "jsonl"].map(|end| work.join(format!("{name}.{end}")));
        let run = |action: &[&str]| {
            let mut args = vec!["sim", "session", action[0], "--checkpoint"];
            let [checkpoint, log] = [&pair[0], &pair[1]].map(|path| path.to_str().unwrap());
            args.extend([checkpoint, "--log", log, "--profile", profile]);
            args.extend(["--path", root.to_str().unwrap()]);
            args.extend(&action[1..]);
            rt3ctl(&args, &[])
        };
        let begin = [
            "init",
            "--map",
            "British Isles",
            "--months",
            "14",
            "--seed",
            "7",
            "--costs",
        ];
        let mut said = vec![run(&begin)];
        for _ in 0..if said[0].status.success() { 13 } else { 0 } {
            said.push(run(&["step", "--ticks", "30"]));
        }
        said
    };
    let states = |all: &[Output]| -> Vec<serde_json::Value> {
        all.iter()
            .map(|one| {
                assert!(one.status.success(), "{one:?}");
                let last = String::from_utf8_lossy(&one.stdout);
                serde_json::from_str(last.lines().last().expect("a line")).expect("JSON")
            })
            .collect()
    };
    let full = "community-106-full";
    let old = states(&session(&shipped, "shipped", full));
    let new = states(&session(&twin, "twin", full));
    // No computer founds a company on this map, as in the original: too few of its towns can
    // be joined (`rivals` 8, #538). So no rival is played here on either map.
    assert_eq!(old[13]["rivals"], serde_json::json!([]));
    assert_eq!(old, new, "one game");

    let refused = error(&session(&locked, "locked", full)[0]);
    assert!(refused.contains("a locked economy"), "{refused}");
    // No profile named is 1.05, which has never opened such a map.
    std::fs::write(root.join("maps/British Isles.gmp"), &twin).expect("written");
    let old = work.join("old");
    std::fs::create_dir_all(&old).expect("a folder");
    std::fs::rename(root.join("maps"), old.join("maps")).expect("moved");
    let refused = error(&rt3ctl(
        &["sim", "inspect", "British Isles", "--path"],
        &[&old],
    ));
    assert!(
        refused.contains("unsupported .gmp version 9901"),
        "{refused}"
    );
    let _ = std::fs::remove_dir_all(&work);
}
