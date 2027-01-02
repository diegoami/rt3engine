//! The program's own window on a display. Each test skips itself without one, but where
//! `RT3_DISPLAY_EXPECTED` is set it fails instead: a run that means to look at the window
//! cannot pass without it. CI sets it, with `xvfb-run`.

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use minifb::{Key, Scale};
use rt3play::screen;

const EXPECTED: &str = "RT3_DISPLAY_EXPECTED";

/// Whether there is a display, and for the one that sends keys the program that does.
fn there_is(sends: bool) -> bool {
    let sent = || Command::new("xdotool").arg("version").output().is_ok();
    let missing = match std::env::var_os("DISPLAY") {
        None => "DISPLAY is unset",
        Some(_) if sends && !sent() => "xdotool is not installed",
        Some(_) => return true,
    };
    assert!(
        std::env::var_os(EXPECTED).is_none(),
        "{EXPECTED} is set, and {missing}"
    );
    eprintln!("{missing}; skipping the program's own window");
    false
}

/// A folder for the saved games, gone with the test.
struct Saves(PathBuf);

impl Drop for Saves {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_program_without_arguments_opens_the_launcher() {
    if !there_is(false) {
        return;
    }
    let name = format!("rt3play-display-{}", std::process::id());
    let saves = Saves(std::env::temp_dir().join(name));
    let output = Command::new(env!("CARGO_BIN_EXE_rt3play"))
        .args(["--frames", "3", "--renderer", "cpu"])
        .env("RT3_SAVES", &saves.0)
        .env_remove("RT3_HOME")
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&output.stdout);
    let why = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains(
            "launcher: Play Go West!, Other, Play sandbox, Watch the bot, any, Continue, Watch, You play alone: the bot cannot play this map, Graphics, RT3 1.05, Quit, Campaign: 16 scenarios, Recorded"
        ),
        "the launcher's targets are shown: {said}{why}"
    );
    assert!(output.status.success(), "{why}");
}

/// Keys that are pressed on the display reach the game: a letter as a key and as text, one
/// that has no letter as a key alone, each once.
#[test]
fn a_key_and_a_letter_go_through_the_window() {
    if !there_is(true) {
        return;
    }
    let title = format!("rt3play keys {}", std::process::id());
    let send = {
        let title = title.clone();
        move || {
            // It would wait for ever for a window that is gone.
            let sent = Command::new("timeout")
                .args([
                    "15",
                    "xdotool",
                    "search",
                    "--sync",
                    "--name",
                    &title,
                    "windowfocus",
                ])
                .args(["--sync", "key", "--delay", "60", "h", "F9"])
                .output()
                .expect("xdotool runs");
            let why = String::from_utf8_lossy(&sent.stderr).to_string();
            assert!(sent.status.success(), "{why}");
        }
    };
    let size = Some((320, 240));
    let (keys, text) = screen::run(&title, size, (4, 3), Scale::X1, |screen| {
        let clock = Instant::now();
        let picture = std::sync::Arc::new(vec![0; 640 * 480]);
        let sends = std::thread::spawn(send);
        let (mut keys, mut text) = (Vec::new(), String::new());
        let done = |keys: &[Key], text: &str| keys.len() >= 2 && !text.is_empty();
        let time = Duration::from_secs(20);
        while !done(&keys, &text) && screen.is_open() && clock.elapsed() < time {
            screen.present(&picture, (640, 480)).expect("it is shown");
            screen.poll(&clock, (640, 480));
            // Where a keyboard has F9 beside another key's signs, xdotool holds Alt for it.
            let held = [Key::LeftAlt, Key::RightAlt, Key::LeftShift, Key::LeftCtrl];
            keys.extend(screen.fresh().iter().filter(|key| !held.contains(key)));
            text.push_str(&screen.typed().text);
        }
        sends.join().expect("the keys were sent");
        (keys, text)
    })
    .expect("a window");
    assert_eq!((keys, text.as_str()), (vec![Key::H, Key::F9], "h"));
}
