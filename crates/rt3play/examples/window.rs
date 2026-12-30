//! Draws the whole window over a recorded game, after clicks, without a screen: for looking at
//! its panels at any size.
//!
//! ```sh
//! cargo run --release -p rt3play --example window -- <recorded> <width>x<height> <folder> <name>=<step>,<step>...
//! ```
//!
//! `RT3_PROFILE` names the profile of a game that is not of 1.05 (`community-106`).
//!
//! What is recorded is a folder with `session.json` and `orders.jsonl`; it is only read. A step
//! is a control as the program names it (`List(Industry)`, `ExpandList`, `Ledger`: any that is
//! shown and prints so), `at:<x>:<y>` for a click there, `over:<x>:<y>` for the pointer
//! alone, `wheel:<x>:<y>:<steps>`, `escape` for that key, `controls`, which prints what can be
//! clicked, or `wander:<clicks>`, which clicks through what it finds, the least known first, and
//! prints the buttons that lie on each other. Each
//! `<folder>/<name>.png` is one after its steps, and begins where the one before ended. A word
//! that has no room on its button is printed. The pictures show the original's art: they are
//! private and are never committed.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use rt3_kit::profile::Profile;
use rt3play::chrome::Chrome;
use rt3play::clock::SessionClock;
use rt3play::skin::Skin;
use rt3play::window;
use rt3play::{store, HostKey, PointerState, Poll, Projection};

#[path = "../tests/common/wander.rs"]
mod wander;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [recorded, size, folder, shots @ ..] = args.as_slice() else {
        return Err("window <recorded> <width>x<height> <folder> <name>=<step>,...".into());
    };
    let home = PathBuf::from(std::env::var_os("RT3_HOME").ok_or("RT3_HOME is not set")?);
    let number = |text: &str| text.parse::<u32>().map_err(|e| format!("{text}: {e}"));
    let (width, height) = size.split_once('x').ok_or("a size is <width>x<height>")?;
    let (width, height) = (number(width)?, number(height)?);
    let folder = PathBuf::from(folder);
    let kept = folder.join("window-session");
    std::fs::create_dir_all(&kept).map_err(|e| e.to_string())?;
    for name in ["session.json", "orders.jsonl"] {
        let from = PathBuf::from(recorded).join(name);
        std::fs::copy(from, kept.join(name)).map_err(|e| e.to_string())?;
    }
    let skin = Rc::new(Skin::load(&home)?);
    let mut chrome = Chrome::new(width, height).with_skin(Rc::clone(&skin));
    let v = chrome.viewport();
    let (checkpoint, log) = (kept.join("session.json"), kept.join("orders.jsonl"));
    let (wide, high) = (v.w as u32, v.h as u32);
    let mut kept = store::Opening::new(checkpoint, log, Some(home));
    let named = std::env::var("RT3_PROFILE").ok();
    let mut all = Profile::ALL.into_iter();
    kept.choice.profile = all.find(|one| Some(one.id()) == named.as_deref());
    let host = store::open_as(kept, window::opening_view, wide, high);
    let mut host = (host.map_err(|e| format!("{e:?}"))?)
        .with_projection(Projection::ThreeD)
        .with_skin(Rc::clone(&skin));
    chrome.set_asked(host.goal().is_some());
    chrome.show_map(host.terrain(), &host.objective_towns());
    chrome.show_borders(host.borders());
    let mut clock = SessionClock::new(500, true);
    let mut now = 1000;
    // Whether the next poll has that key.
    let escape = Cell::new(false);
    let mut poll = |chrome: &mut Chrome, host: &mut _, at, down, wheel| {
        now += 50;
        let pointer = PointerState {
            position: at,
            primary: down,
            wheel,
            ..PointerState::default()
        };
        let poll = Poll {
            pointer,
            keys: escape
                .take()
                .then_some(HostKey::Escape)
                .into_iter()
                .collect(),
            t_ms: now,
        };
        window::poll(chrome, host, &mut clock, &poll, &mut |_| false).1
    };
    poll(&mut chrome, &mut host, None, false, 0.0);
    for shot in shots {
        let (name, steps) = shot.split_once('=').ok_or("a picture is <name>=...")?;
        let mut state = poll(&mut chrome, &mut host, None, false, 0.0);
        for step in steps.split(',').filter(|step| !step.is_empty()) {
            let parts: Vec<&str> = step.split(':').collect();
            let place = |nth: usize| -> Result<f32, String> {
                let part = parts.get(nth).ok_or(format!("{step}: a place"))?;
                part.parse().map_err(|e| format!("{step}: {e}"))
            };
            let at = match parts[0] {
                "controls" => {
                    for (control, rect) in chrome.controls() {
                        println!("{control:?} {rect:?}");
                    }
                    continue;
                }
                "escape" => {
                    escape.set(true);
                    state = poll(&mut chrome, &mut host, None, false, 0.0);
                    continue;
                }
                "wander" => {
                    let world = host.frame().map_err(|e| format!("{e:?}"))?;
                    let mut known = BTreeMap::new();
                    let mut seen = 0;
                    let mut found = BTreeSet::new();
                    for _ in 0..place(1)? as usize {
                        found.extend(wander::on_each_other(&chrome));
                        let sheets = wander::sheets(&chrome);
                        if sheets.len() > 1 {
                            found.insert(format!(
                                "sheets on each other: {}",
                                sheets
                                    .iter()
                                    .map(|one| one.0)
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ));
                        }
                        let least = wander::least_known(&chrome, &mut known);
                        let Some((x, y)) = least else {
                            escape.set(true);
                            poll(&mut chrome, &mut host, None, false, 0.0);
                            continue;
                        };
                        let at = Some((x as f32, y as f32));
                        for down in [false, true, false, false] {
                            state = poll(&mut chrome, &mut host, at, down, 0.0);
                        }
                        let picture = chrome.compose(&world, &state);
                        let new = known.values().sum::<usize>() > 0 && known.len() > seen;
                        if new && std::env::var_os("SHOTS").is_some() {
                            seen = known.len();
                            let file = folder.join(format!("{name}-{seen:03}.png"));
                            std::fs::write(&file, raster2d::png(&picture))
                                .map_err(|e| e.to_string())?;
                        }
                    }
                    println!("{} kinds of control", known.len());
                    found.iter().for_each(|words| println!("{words}"));
                    continue;
                }
                "at" | "over" | "wheel" => (place(1)?, place(2)?),
                _ => {
                    let all = chrome.controls();
                    let mut all = all.iter();
                    let found = all.find(|one| format!("{:?}", one.0) == *step);
                    let (x, y) = found.ok_or(format!("no {step} is shown"))?.1.centre();
                    (x as f32, y as f32)
                }
            };
            let wheel = if parts[0] == "wheel" { place(3)? } else { 0.0 };
            state = poll(&mut chrome, &mut host, Some(at), false, wheel);
            if !matches!(parts[0], "over" | "wheel") {
                poll(&mut chrome, &mut host, Some(at), true, 0.0);
                poll(&mut chrome, &mut host, Some(at), false, 0.0);
                state = poll(&mut chrome, &mut host, Some(at), false, 0.0);
            }
        }
        let world = host.frame().map_err(|e| format!("{e:?}"))?;
        let file = folder.join(format!("{name}.png"));
        std::fs::write(&file, raster2d::png(&chrome.compose(&world, &state)))
            .map_err(|e| e.to_string())?;
    }
    for words in skin.cramped() {
        println!("no room: {words}");
    }
    for words in skin.cut() {
        println!("cut: {words}");
    }
    Ok(())
}
