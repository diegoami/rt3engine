//! #460: the installation inventory measures the installation and nothing
//! beside it. What playing produces — saves, screenshots, logs — and this
//! project's own programs copied into the game folder are set aside, so the
//! evidence describes the game and not the machine it lies on; what the game
//! ships is still measured, byte for byte.
//!
//! The installations here are synthetic trees in a temporary directory: no
//! private fixture is needed, so no test here can skip.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The list both classifications are held to (`rt3-kit`).
const CLASSES: &str = include_str!("../../rt3-kit/tests/fixtures/install-classes.txt");

struct Temp {
    path: PathBuf,
}

impl Temp {
    fn new(tag: &str) -> Temp {
        let path = std::env::temp_dir().join(format!(
            "rt3-inventory-evidence-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir");
        Temp { path }
    }

    fn put(&self, relative: &str, bytes: usize) -> PathBuf {
        let file = self.path.join(relative);
        fs::create_dir_all(file.parent().expect("a parent")).expect("parent dir");
        fs::write(&file, vec![0u8; bytes]).expect("write file");
        file
    }

    fn folder(&self, relative: &str) {
        fs::create_dir_all(self.path.join(relative)).expect("folder");
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// The game, as far as the inventory is concerned: a program and a library,
/// typed data, a map, art, and what the installer left, with the two empty
/// folders a fresh installation has.
fn installation(tag: &str) -> Temp {
    let root = Temp::new(tag);
    for (relative, bytes) in [
        ("RT3.exe", 100),
        ("d8tx.dll", 50),
        ("Data/Configuration/engine.cfg", 10),
        ("Data/CargoTypes/Grain.cty", 10),
        ("Data/2D/rt3_2DDS.PK4", 40),
        ("maps/Britain.gmp", 30),
        ("UserSkinningTools/CompanyLogo/a.bmp", 20),
        ("unins000.exe", 60),
        ("unins000.dat", 70),
        ("manual.pdf", 80),
    ] {
        root.put(relative, bytes);
    }
    root.folder("Saved Games");
    root.folder("Screenshots");
    root
}

fn inventory(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["inventory", "--path"])
        .arg(root)
        .args(args)
        .output()
        .expect("run rt3ctl")
}

fn json(root: &Path) -> String {
    let output = inventory(root, &["--json"]);
    assert!(output.status.success(), "rt3ctl inventory --json failed");
    String::from_utf8(output.stdout).expect("the JSON is UTF-8")
}

/// What playing produced, wherever the game puts it or a log lands.
const USER_FILES: [&str; 7] = [
    "Saved Games/a.gms",
    "Saved Games/deep/b.gmc",
    "Data/Saved Games/c.gms",
    "Screenshots/s.png",
    "Data/Screenshots/d.png",
    "rt3.log",
    "goglog.ini",
];

/// This project's programs as `tools/play.cmd` leaves them: at the root of
/// the game folder, and once more where they were downloaded.
const OWN_FILES: [&str; 6] = [
    "rt3ctl.exe",
    "rt3play.exe",
    "play.cmd",
    "drive-download-20261222T164132Z-1-001/rt3ctl.exe",
    "drive-download-20261222T164132Z-1-001/rt3play.exe",
    "drive-download-20261222T164132Z-1-001/play.cmd",
];

#[test]
fn saves_screenshots_and_logs_do_not_change_the_inventory() {
    let root = installation("user-files");
    let before = json(&root.path);
    assert!(
        before.contains("\"total\": {\n    \"files\": 10,\n    \"bytes\": 470\n  },"),
        "{before}"
    );
    // The game's folders for them are no part of the inventory, empty or
    // not: a fresh installation and one that was played in measure the same.
    for name in ["Saved Games", "Screenshots"] {
        assert!(
            !before.contains(&format!("\"{name}\"")),
            "{name} is listed:\n{before}"
        );
    }
    for (index, relative) in USER_FILES.iter().enumerate() {
        root.put(relative, 1_000 + index);
    }
    assert_eq!(
        json(&root.path),
        before,
        "a user's files changed the inventory"
    );
    for relative in USER_FILES {
        fs::remove_file(root.path.join(relative)).expect("remove the user's file");
    }
    assert_eq!(
        json(&root.path),
        before,
        "removing the user's files changed the inventory"
    );
}

#[test]
fn this_project_s_programs_do_not_change_the_inventory() {
    let root = installation("own-programs");
    let before = json(&root.path);
    for (index, relative) in OWN_FILES.iter().enumerate() {
        root.put(relative, 9_000 + index);
    }
    let after = json(&root.path);
    assert_eq!(
        after, before,
        "this project's programs changed the inventory"
    );
    assert!(
        !after.contains("rt3ctl.exe"),
        "a program of this project is listed:\n{after}"
    );
    assert!(
        !after.contains("drive-download"),
        "the download folder is listed:\n{after}"
    );
    for relative in OWN_FILES {
        fs::remove_file(root.path.join(relative)).expect("remove the program");
    }
    assert_eq!(json(&root.path), before);
}

#[test]
fn changed_game_content_is_detected_and_restoring_it_restores_the_inventory() {
    let root = installation("content");
    let before = json(&root.path);
    let grain = root.path.join("Data/CargoTypes/Grain.cty");

    fs::write(&grain, vec![0u8; 11]).expect("a larger record");
    assert_ne!(
        json(&root.path),
        before,
        "a record that grew by a byte went unnoticed"
    );

    root.put("Data/EngineTypes/New.lco", 5);
    let with_loco = json(&root.path);
    assert!(
        with_loco.contains("\"total\": {\n    \"files\": 11,"),
        "{with_loco}"
    );
    assert!(
        with_loco.contains("\"lco\": {\n      \"files\": 1,\n      \"bytes\": 5\n    }"),
        "{with_loco}"
    );

    fs::remove_file(root.path.join("maps/Britain.gmp")).expect("remove the map");
    let without_map = json(&root.path);
    assert!(
        !without_map.contains("\"maps\""),
        "the empty maps folder is still listed:\n{without_map}"
    );
    assert!(
        !without_map.contains("\"gmp\""),
        "a removed map is still counted:\n{without_map}"
    );

    fs::write(root.path.join("RT3.exe"), vec![0u8; 101]).expect("another build");
    assert!(
        json(&root.path).contains("\"exe\": {\n      \"files\": 2,\n      \"bytes\": 161\n    }"),
        "a changed executable went unnoticed"
    );

    fs::write(&grain, vec![0u8; 10]).expect("the record as it was");
    fs::remove_file(root.path.join("Data/EngineTypes/New.lco")).expect("remove the locomotive");
    root.put("maps/Britain.gmp", 30);
    fs::write(root.path.join("RT3.exe"), vec![0u8; 100]).expect("the build as it was");
    assert_eq!(
        json(&root.path),
        before,
        "restoring the files did not restore the inventory"
    );
}

#[test]
fn the_inventory_reads_sizes_and_nothing_else() {
    // The limit of a metadata-only inventory, stated: a file rewritten with
    // the same size measures the same. Equal-sized content is the resolver's
    // to fingerprint (#452); the installation's identity is not claimed here.
    let root = installation("same-size");
    let before = json(&root.path);
    fs::write(root.path.join("Data/CargoTypes/Grain.ctm"), vec![7u8; 10]).expect("a new file");
    fs::rename(
        root.path.join("Data/CargoTypes/Grain.ctm"),
        root.path.join("Data/CargoTypes/Grain.cty"),
    )
    .expect("replace the record by another of the same size");
    assert_eq!(json(&root.path), before);
}

#[test]
fn the_inventory_is_the_same_whatever_the_root_is_called_and_where_it_lies() {
    let root = installation("relocated");
    let before = json(&root.path);
    let moved = Temp::new("relocated-deeper");
    fs::create_dir_all(moved.path.join("elsewhere")).expect("a deeper place");
    fs::rename(&root.path, moved.path.join("elsewhere/renamed")).expect("move the installation");
    // Only the root's own name is the machine's; the check leaves that line out.
    let after = json(&moved.path.join("elsewhere/renamed"));
    assert_eq!(without_root(&after), without_root(&before));
}

/// The report without its `root` line.
fn without_root(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.contains("\"root\""))
        .collect()
}

#[test]
fn every_example_of_the_shared_list_measures_as_its_class_says() {
    // One file per installation, so that the list's examples — some of which
    // share a name as a file and as a folder — each meet the rules alone.
    for line in CLASSES
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let (class, relative) = line.split_once('\t').expect("class, a tab, a path");
        let root = Temp::new("class");
        root.put(relative, 3);
        let output = inventory(&root.path, &["--excluded"]);
        assert!(
            output.status.success(),
            "rt3ctl inventory --excluded failed for {relative}"
        );
        let shown = String::from_utf8(output.stdout).expect("UTF-8");
        let counted = shown
            .lines()
            .any(|l| l.starts_with("total: 1 files, 3 bytes"));
        let set_aside = shown.contains("set aside (not the installation)")
            && shown
                .lines()
                .any(|l| l.ends_with(&format!(" bytes  {relative}")));
        match class {
            "project-tooling" | "user-generated" => {
                assert!(
                    set_aside,
                    "{relative} is {class} and was not set aside:\n{shown}"
                );
                assert!(!counted, "{relative} is {class} and was counted:\n{shown}");
                assert!(
                    shown.contains(&format!("  {class:<16}")),
                    "{relative} is listed under another class:\n{shown}"
                );
            }
            _ => {
                assert!(
                    counted,
                    "{relative} is {class} and was not counted:\n{shown}"
                );
                assert!(
                    !set_aside,
                    "{relative} is {class} and was set aside:\n{shown}"
                );
            }
        }
    }
}

#[test]
fn what_is_set_aside_is_listed_on_request_and_never_in_the_evidence() {
    let root = installation("diagnostic");
    for (index, relative) in USER_FILES.iter().chain(OWN_FILES.iter()).enumerate() {
        root.put(relative, 10 + index);
    }
    let shown = String::from_utf8(inventory(&root.path, &[]).stdout).expect("UTF-8");
    assert!(
        shown.contains(
            "not counted: 7 files of the user's (saves, screenshots, logs), \
             6 of this project's own programs; `rt3ctl inventory --excluded` lists them"
        ),
        "{shown}"
    );
    assert!(
        !shown.contains("a.gms"),
        "the default listing names a save:\n{shown}"
    );

    let listed = String::from_utf8(inventory(&root.path, &["--excluded"]).stdout).expect("UTF-8");
    for (relative, class) in [
        ("Saved Games/a.gms", "user-generated"),
        ("rt3.log", "user-generated"),
        ("rt3ctl.exe", "project-tooling"),
        ("play.cmd", "project-tooling"),
    ] {
        let listed_as = |line: &str| {
            line.starts_with(&format!("  {class} "))
                && line.ends_with(&format!(" bytes  {relative}"))
        };
        assert!(
            listed.lines().any(listed_as),
            "no line sets {relative} aside as {class}:\n{listed}"
        );
    }

    let evidence = json(&root.path);
    for name in [
        "a.gms",
        "rt3.log",
        "rt3ctl.exe",
        "play.cmd",
        "Saved Games/deep",
        "drive-download",
    ] {
        assert!(
            !evidence.contains(name),
            "the evidence names {name}:\n{evidence}"
        );
    }

    let both = inventory(&root.path, &["--json", "--excluded"]);
    assert!(!both.status.success(), "--json --excluded was accepted");
    assert!(String::from_utf8_lossy(&both.stderr).contains("not both"));
}
