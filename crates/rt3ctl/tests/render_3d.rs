//! Milestone 10 claim C1: the `rt3ctl render --3d` command draws the
//! committed synthetic scenario through the orthographic camera and prints
//! the golden frame hash. These tests run the built binary, as the owner
//! does on Windows; they need no private fixture and cannot skip.

use std::path::PathBuf;
use std::process::{Command, Output};

/// The golden frame hash of the committed scenario in 3D at the isometric
/// preset, pinned here a second time on purpose: the command and the
/// `raster3d` gate must both move when the frame does
/// (`docs/evidence/raster3d-v1.md`).
const GOLDEN: &str = "332a105ed6be41fa23b647900a99da41bee3844e6bf307f18204e83504f6055a";

/// The same scenario from the south at 45 degrees: a second point of the
/// camera's table, so a command that ignored `--yaw` and `--pitch` fails.
const FROM_THE_SOUTH: &str = "fce6143684d4c006b5a7325045660b7f164cdab456a536b0f9f3fa89ddfec6cf";

/// The milestone 9 golden hash, printed by the 2D command as before.
const GOLDEN_2D: &str = "be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63";

fn rt3ctl(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(args)
        .output()
        .expect("run rt3ctl")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("UTF-8 report")
}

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
    let dir = std::env::temp_dir().join(format!("rt3ctl-render3d-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir.join(name)
}

#[test]
fn render_3d_prints_the_golden_hash_at_the_isometric_preset() {
    let output = rt3ctl(&["render", "--3d"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(printed_hash(&output), GOLDEN);
    let report = stdout(&output);
    assert!(report.contains("frame 256x192"), "{report}");
    assert!(report.contains("view 3d yaw 4 pitch 1\n"), "{report}");
}

#[test]
fn render_3d_names_its_steps_and_draws_the_scenario_it_is_given() {
    let turned = rt3ctl(&["render", "--3d", "--yaw", "0", "--pitch", "2"]);
    assert!(turned.status.success(), "{turned:?}");
    assert_eq!(printed_hash(&turned), FROM_THE_SOUTH);
    assert!(stdout(&turned).contains("view 3d yaw 0 pitch 2\n"));
    // Naming the preset's steps is the preset.
    let named = rt3ctl(&["render", "--3d", "--yaw", "4", "--pitch", "1"]);
    assert_eq!(printed_hash(&named), GOLDEN);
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
    let path = scratch("moved.txt");
    std::fs::write(&path, moved).expect("write the moved scenario");
    let other = rt3ctl(&["render", "--3d", "--scenario", path.to_str().unwrap()]);
    assert!(other.status.success(), "{other:?}");
    assert_ne!(printed_hash(&other), GOLDEN);
}

#[test]
fn the_2d_report_is_as_milestone_9_recorded_it() {
    let output = rt3ctl(&["render"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(printed_hash(&output), GOLDEN_2D);
    assert_eq!(
        stdout(&output),
        format!(
            "scenario committed C4 synthetic scenario\nframe 256x192\nframe-hash {GOLDEN_2D}\n"
        )
    );
}

#[test]
fn render_3d_refuses_a_step_outside_the_tables_with_a_named_reason() {
    for args in [
        vec!["render", "--3d", "--yaw", "32"],
        vec!["render", "--3d", "--pitch", "5"],
        vec!["render", "--3d", "--yaw", "north"],
        vec!["render", "--3d", "--pitch"],
        vec!["render", "--3d", "--3d"],
        vec!["render", "--yaw", "1"],
        vec!["render", "--pitch", "0"],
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

#[test]
fn render_3d_writes_a_png_beside_the_hash() {
    let path = scratch("frame-3d.png");
    let _ = std::fs::remove_file(&path);
    let output = rt3ctl(&["render", "--3d", "--png", path.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(printed_hash(&output), GOLDEN);
    let bytes = std::fs::read(&path).expect("the PNG");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
}
