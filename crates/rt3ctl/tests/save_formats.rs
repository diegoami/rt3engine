//! `rt3ctl` on saves of version 9901 (#454): listed by `save inspect` and
//! `save diff`, refused by whatever would make a world of one.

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
    if let Some(path) = start("RT3_TRACK_SAVE", "") {
        let mut bytes = std::fs::read(path).expect("the save reads");
        bytes[..4].copy_from_slice(&9901u32.to_le_bytes());
        let copy = std::env::temp_dir().join(format!("rt3-9901-{}.gms", std::process::id()));
        std::fs::write(&copy, bytes).expect("a copy");
        let output = rt3ctl(&["save", "inspect", "--path"], &[&copy]);
        std::fs::remove_file(&copy).expect("removed");
        let refused = error(&output);
        assert!(refused.contains("in its section of stations"), "{refused}");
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
