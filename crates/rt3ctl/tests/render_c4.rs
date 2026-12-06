//! Milestone 9 claim C4, slice 3: the `rt3ctl render` command draws the
//! committed synthetic scenario offscreen and prints the golden frame hash.
//! These tests run the built binary, as the owner does on Windows; they need
//! no private fixture and cannot skip.

use std::path::PathBuf;
use std::process::{Command, Output};

/// The golden frame hash of the committed scenario, pinned here a second
/// time on purpose: the command and the raster2d gate must both move when
/// the frame does (`docs/evidence/raster2d-v1.md`).
const GOLDEN: &str = "be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63";

fn rt3ctl(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(args)
        .output()
        .expect("run rt3ctl")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("UTF-8 report")
}

/// The hash on the report's `frame-hash` line.
fn printed_hash(output: &Output) -> String {
    stdout(output)
        .lines()
        .find_map(|line| line.strip_prefix("frame-hash "))
        .expect("a frame-hash line")
        .to_string()
}

fn scenario_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../raster2d/scenarios/c4-synthetic.txt")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rt3ctl-render-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir.join(name)
}

#[test]
fn render_prints_the_golden_hash_of_the_committed_scenario() {
    let output = rt3ctl(&["render"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(printed_hash(&output), GOLDEN);
    assert!(stdout(&output).contains("frame 256x192"));
}

#[test]
fn render_of_the_committed_file_prints_the_same_hash() {
    let file = scenario_file();
    let output = rt3ctl(&["render", "--scenario", file.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(printed_hash(&output), GOLDEN);
}

#[test]
fn render_draws_the_scenario_it_is_given() {
    // A moved train is a different frame, so a command that ignored
    // `--scenario` and drew the committed one would print the golden hash.
    let text = std::fs::read_to_string(scenario_file()).expect("committed scenario");
    let moved = text
        .lines()
        .map(|line| {
            if line.starts_with("train ") {
                line.replacen("0.55", "0.6", 1)
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(moved, text, "the train line must hold a 0.55 to move");
    let path = scratch("moved.txt");
    std::fs::write(&path, moved).expect("write the moved scenario");
    let output = rt3ctl(&["render", "--scenario", path.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert_ne!(printed_hash(&output), GOLDEN);
}

#[test]
fn render_writes_a_png_beside_the_hash() {
    let path = scratch("frame.png");
    let _ = std::fs::remove_file(&path);
    let output = rt3ctl(&["render", "--png", path.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(printed_hash(&output), GOLDEN);
    let bytes = std::fs::read(&path).expect("the PNG");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn render_refuses_with_a_named_reason() {
    let bad = scratch("bad.txt");
    std::fs::write(&bad, "not a scenario\n").expect("write");
    for args in [
        vec!["render", "--scenario", bad.to_str().unwrap()],
        vec!["render", "--scenario", "no-such-file.txt"],
        vec!["render", "--scenario"],
        vec!["render", "--frobnicate"],
    ] {
        let output = rt3ctl(&args);
        assert!(!output.status.success(), "{args:?} must fail");
        assert!(
            !String::from_utf8_lossy(&output.stderr).trim().is_empty(),
            "{args:?} must say why"
        );
        assert!(!stdout(&output).contains("frame-hash"), "{args:?}");
    }
}
