//! #163: the commands that write a session or an order pair refuse a
//! checkpoint or log path inside the installation root, resolved through
//! links, before anything is created. The installation is read-only
//! (`CLAUDE.md`, the project slot; `docs/m9-client-ui.md` section 5).
//!
//! The installation here is an empty temporary directory: the refusal
//! happens before the installation, the save or the pair is read, so these
//! tests need no private fixture and cannot skip.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Temp {
    path: PathBuf,
}

impl Temp {
    fn new(tag: &str) -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3-install-root-{}-{}-{tag}",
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
        let _ = fs::remove_dir_all(&self.path);
    }
}

const REFUSAL: &str = "inside the installation root";

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Everything under `root`, as relative names, to see that a refused command
/// created nothing (a lock file included).
fn tree(root: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).into_iter().flatten().flatten() {
            let path = entry.path();
            names.push(path.strip_prefix(root).unwrap().display().to_string());
            if path.is_dir() && !path.is_symlink() {
                pending.push(path);
            }
        }
    }
    names.sort();
    names
}

/// The `sim session` actions, each with the arguments it needs to parse.
fn session_commands(pair: &[&str], root: &Path) -> Vec<Vec<String>> {
    let with = |action: &str, extra: &[&str]| -> Vec<String> {
        let mut args: Vec<String> = ["sim", "session", action]
            .iter()
            .map(ToString::to_string)
            .collect();
        args.extend(pair.iter().map(ToString::to_string));
        args.extend(extra.iter().map(ToString::to_string));
        args.extend(["--path".to_string(), root.display().to_string()]);
        args
    };
    vec![
        with("init", &["--save", "no-such-save.gms", "--months", "2"]),
        with("step", &["--ticks", "1"]),
        with("set-horizon", &["--months", "4"]),
        with("order", &["--order", r#"{"remove-last-build":{}}"#]),
        with("resume", &[]),
        with("recover", &[]),
    ]
}

/// The order-pair commands that write (`replay` only reads). They take the
/// installation from `RT3_HOME` alone.
fn order_commands(pair: &[&str]) -> Vec<Vec<String>> {
    let with = |action: &str, extra: &[&str]| -> Vec<String> {
        let mut args: Vec<String> = ["sim", action].iter().map(ToString::to_string).collect();
        args.extend(pair.iter().map(ToString::to_string));
        args.extend(extra.iter().map(ToString::to_string));
        args
    };
    vec![
        with("init", &["--station", "0:Alpha", "--station", "1:Beta"]),
        with(
            "build-track",
            &["--from", "0", "--to", "1", "--length", "100"],
        ),
        with("buy-train", &["--locomotive", "any"]),
        with("assign-schedule", &[]),
        with("recover", &[]),
    ]
}

fn run(args: &[String], home: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
    command.args(args);
    match home {
        Some(home) => command.env("RT3_HOME", home),
        None => command.env_remove("RT3_HOME"),
    };
    command.output().expect("run rt3ctl")
}

/// Runs every command of both families with the pair at `checkpoint` and
/// `log`, and requires each to be refused with `REFUSAL` and to create
/// nothing under `watched`.
fn assert_refused_everywhere(
    root: &Path,
    checkpoint: &Path,
    log: &Path,
    watched: &Path,
    why: &str,
) {
    let pair = [
        "--checkpoint",
        checkpoint.to_str().unwrap(),
        "--log",
        log.to_str().unwrap(),
    ];
    let before = tree(watched);
    for args in session_commands(&pair, root) {
        // The family's own root: `--path`, with no `RT3_HOME` to help.
        let output = run(&args, None);
        assert!(
            !output.status.success() && stderr(&output).contains(REFUSAL),
            "{why}: {args:?} must be refused: {}",
            stderr(&output)
        );
    }
    for args in order_commands(&pair) {
        // The order commands know the root only from `RT3_HOME`.
        let output = run(&args, Some(root));
        assert!(
            !output.status.success() && stderr(&output).contains(REFUSAL),
            "{why}: {args:?} must be refused: {}",
            stderr(&output)
        );
    }
    assert_eq!(
        tree(watched),
        before,
        "{why}: a refused command created a file"
    );
}

#[test]
fn a_pair_inside_the_installation_is_refused_by_both_families() {
    let temp = Temp::new("inside");
    let root = temp.path.join("RT3");
    fs::create_dir_all(root.join("saves")).unwrap();
    assert_refused_everywhere(
        &root,
        &root.join("saves").join("session.json"),
        &root.join("saves").join("orders.jsonl"),
        &root,
        "both files in a subdirectory of the installation",
    );
    // Only one of the two inside is enough.
    let outside = temp.path.join("outside");
    fs::create_dir_all(&outside).unwrap();
    assert_refused_everywhere(
        &root,
        &outside.join("session.json"),
        &root.join("orders.jsonl"),
        &temp.path,
        "the log alone inside",
    );
    assert_refused_everywhere(
        &root,
        &root.join("session.json"),
        &outside.join("orders.jsonl"),
        &temp.path,
        "the checkpoint alone inside",
    );
}

#[test]
fn the_installation_is_found_through_relative_and_dotted_paths() {
    let temp = Temp::new("dotted");
    let root = temp.path.join("RT3");
    fs::create_dir_all(root.join("a")).unwrap();
    fs::create_dir_all(temp.path.join("elsewhere")).unwrap();
    // A path that leaves and comes back in by `..`.
    let sneaky = temp.path.join("elsewhere").join("..").join("RT3").join("a");
    assert_refused_everywhere(
        &root,
        &sneaky.join("session.json"),
        &sneaky.join("orders.jsonl"),
        &root,
        "a path through `..`",
    );
}

#[cfg(unix)]
#[test]
fn a_link_into_the_installation_is_refused_as_the_directory_is() {
    use std::os::unix::fs::symlink;
    let temp = Temp::new("links");
    let root = temp.path.join("RT3");
    fs::create_dir_all(root.join("saves")).unwrap();
    let outside = temp.path.join("outside");
    fs::create_dir_all(&outside).unwrap();

    // A directory outside that is a link to a directory inside.
    let linked = outside.join("linked");
    symlink(root.join("saves"), &linked).unwrap();
    assert_refused_everywhere(
        &root,
        &linked.join("session.json"),
        &linked.join("orders.jsonl"),
        &root,
        "a directory link into the installation",
    );

    // A file name outside that is a link to a place inside, dangling: the
    // command would create the target.
    let checkpoint = outside.join("session.json");
    symlink(root.join("saves").join("made.json"), &checkpoint).unwrap();
    assert_refused_everywhere(
        &root,
        &checkpoint,
        &outside.join("orders.jsonl"),
        &root,
        "a dangling file link into the installation",
    );

    // The root itself given through a link.
    let root_link = temp.path.join("root-link");
    symlink(&root, &root_link).unwrap();
    assert_refused_everywhere(
        &root_link,
        &root.join("saves").join("session.json"),
        &root.join("saves").join("orders.jsonl"),
        &root,
        "the root given as a link",
    );
}

#[test]
fn a_pair_outside_the_installation_is_not_refused_for_it() {
    let temp = Temp::new("outside");
    let root = temp.path.join("RT3");
    let work = temp.path.join("work");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&work).unwrap();
    let (checkpoint, log) = (work.join("session.json"), work.join("orders.jsonl"));
    let pair = [
        "--checkpoint",
        checkpoint.to_str().unwrap(),
        "--log",
        log.to_str().unwrap(),
    ];
    // They fail for their own reasons (no checkpoint, no save), never this one.
    for args in session_commands(&pair, &root) {
        let output = run(&args, None);
        assert!(!stderr(&output).contains(REFUSAL), "{args:?}");
    }
    for args in order_commands(&pair) {
        let output = run(&args, Some(&root));
        assert!(!stderr(&output).contains(REFUSAL), "{args:?}");
    }
}

/// The commands that write another file than a pair: what a run did, a picture, a packed
/// game, what the mirror remembers. They wrote it wherever they were told to.
#[test]
fn no_command_writes_a_file_of_another_kind_into_the_installation() {
    let temp = Temp::new("files");
    let root = temp.path.join("RT3");
    fs::create_dir_all(root.join("saves")).unwrap();
    let game = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/fixtures/session-bridges-1/checkpoint.json"
    );
    let inside = |name: &str| root.join("saves").join(name).display().to_string();
    let home = root.display().to_string();
    let args = |words: &[&str]| {
        words
            .iter()
            .map(|word| word.to_string())
            .collect::<Vec<_>>()
    };
    let dump = inside("dump.txt");
    let png = inside("picture.png");
    let packed = inside("game.rt3game");
    let memory = inside("memory.json");
    let answers = inside("answers.jsonl");
    let named = [
        args(&["sim", "run", "Ireland", "--months", "1", "--dump", &dump]),
        args(&["render", "--png", &png]),
        args(&["experiment", "pack", game, &packed]),
        args(&["mirror", "next", "--save", game, "--memory", &memory]),
        args(&[
            "mirror",
            "play",
            "--save",
            game,
            "--orders",
            game,
            "--answers",
            &answers,
        ]),
    ];
    for args in &named {
        let output = run(args, Some(&root));
        assert!(!output.status.success(), "{args:?}");
        assert!(
            stderr(&output).contains(REFUSAL),
            "{args:?}: {}",
            stderr(&output)
        );
        assert_eq!(tree(&root), ["saves"], "{args:?}");
    }
    // The root of the command line counts as the one of the environment does.
    let given = [&named[0][..], &args(&["--path", &home])[..]].concat();
    let output = run(&given, None);
    assert!(stderr(&output).contains(REFUSAL), "{}", stderr(&output));
    assert_eq!(tree(&root), ["saves"]);
    // Beside it a picture is written.
    let png = temp.path.join("picture.png");
    let output = run(
        &args(&["render", "--png", png.to_str().unwrap()]),
        Some(&root),
    );
    assert!(
        output.status.success() && png.is_file(),
        "{}",
        stderr(&output)
    );
}

#[test]
fn with_no_installation_nothing_is_refused() {
    let temp = Temp::new("no-root");
    let (checkpoint, log) = (
        temp.path.join("session.json"),
        temp.path.join("orders.jsonl"),
    );
    let pair = [
        "--checkpoint",
        checkpoint.to_str().unwrap(),
        "--log",
        log.to_str().unwrap(),
    ];
    let output = run(&order_commands(&pair)[0], None);
    assert!(output.status.success(), "{}", stderr(&output));
    // A root that does not exist holds nothing either.
    let missing = temp.path.join("no-such-installation");
    let output = run(&order_commands(&pair)[0], Some(&missing));
    assert!(!stderr(&output).contains(REFUSAL), "{}", stderr(&output));
}
