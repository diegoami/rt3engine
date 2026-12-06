//! `rt3play` — the live window over the 2D view (milestone 9 claims C4 and
//! C6, #196 and #197). The window and its pixel buffer are `minifb`;
//! everything the player's input means is in the library (`rt3play`), tested
//! without a window. With `--scenario` (or nothing) it shows a scenario; with
//! `--checkpoint` and `--log` it plays a session kept in that pair.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use client_core::scenario;
use client_core::scene;
use client_core::view::ViewState;
use client_core::Tool;
use engine::session::Session;
use engine::track::TERRAIN_CELL_UNITS;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use rt3play::{
    apply_to_view, draw, pixels, store, view_for, HostKey, PointerState, Poll, SessionHost,
    Translator,
};

const USAGE: &str = "rt3play — the live window over the 2D view

Usage:
  rt3play [--scenario <file>] [--size <width>x<height>] [--screenshot <output.png>] [--frames <n>]
  rt3play --checkpoint <file> --log <file> [--path <install-root>] [--tick-ms <n>]
          [--size <width>x<height>] [--screenshot <output.png>] [--frames <n>]

  With neither --scenario nor --checkpoint, the committed C4 synthetic
  scenario is shown. The window opens at the scenario's centre and zoom.
  Left or middle drag, or the arrow keys, pan; the wheel, + and - zoom.
  --screenshot writes the first frame shown as a PNG (the pixels the
  window got, not an operating-system capture).
  --frames closes the window after n frames (a smoke run).

  With --checkpoint and --log, a session made by `rt3ctl sim session init`
  is played, and every order and save goes into that pair (the pair is
  locked while the window is open; the installation root is --path, else
  RT3_HOME). The window's title is the status line and the message area.
    F1 Select, F2 Track, F3 Train     Ctrl+Z undo the last build
    Track: click points; click a station point or a track end, or double
      click, to finish a path; Enter finishes, Esc cancels the draft.
    Train: B buys a train like yours; 1-9 add the nth offered stop;
      Backspace removes the last stop; D dispatches.
    S saves now; P pauses the clock; closing the window saves.
  --tick-ms is the real time of one session tick (default 500).
";

struct Options {
    scenario: Option<PathBuf>,
    checkpoint: Option<PathBuf>,
    log: Option<PathBuf>,
    path: Option<PathBuf>,
    tick_ms: u64,
    width: u32,
    height: u32,
    screenshot: Option<PathBuf>,
    frames: Option<u64>,
}

fn parse(args: &[String]) -> Result<Option<Options>, String> {
    let mut options = Options {
        scenario: None,
        checkpoint: None,
        log: None,
        path: None,
        tick_ms: 500,
        width: 800,
        height: 600,
        screenshot: None,
        frames: None,
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--help" || arg == "help" {
            return Ok(None);
        }
        let value = it
            .next()
            .filter(|value| !value.starts_with("--"))
            .ok_or_else(|| format!("{arg} needs a value"))?;
        match arg.as_str() {
            "--scenario" => options.scenario = Some(PathBuf::from(value)),
            "--checkpoint" => options.checkpoint = Some(PathBuf::from(value)),
            "--log" => options.log = Some(PathBuf::from(value)),
            "--path" => options.path = Some(PathBuf::from(value)),
            "--tick-ms" => {
                options.tick_ms = value
                    .parse()
                    .ok()
                    .filter(|ms| *ms > 0)
                    .ok_or("--tick-ms needs a positive number")?
            }
            "--screenshot" => options.screenshot = Some(PathBuf::from(value)),
            "--size" => {
                let (width, height) = value.split_once('x').ok_or("--size is <width>x<height>")?;
                options.width = width.parse().map_err(|_| "--size is <width>x<height>")?;
                options.height = height.parse().map_err(|_| "--size is <width>x<height>")?;
            }
            "--frames" => {
                options.frames = Some(value.parse().map_err(|_| "--frames needs a number")?)
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if options.checkpoint.is_some() != options.log.is_some() {
        return Err("--checkpoint and --log go together".to_string());
    }
    if options.scenario.is_some() && options.checkpoint.is_some() {
        return Err("--scenario and --checkpoint are two different modes".to_string());
    }
    Ok(Some(options))
}

fn host_key(key: Key) -> HostKey {
    match key {
        Key::Left => HostKey::Left,
        Key::Right => HostKey::Right,
        Key::Up => HostKey::Up,
        Key::Down => HostKey::Down,
        Key::Equal | Key::NumPadPlus => HostKey::Plus,
        Key::Minus | Key::NumPadMinus => HostKey::Minus,
        Key::Enter | Key::NumPadEnter => HostKey::Enter,
        Key::Escape => HostKey::Escape,
        Key::F1 => HostKey::Tool(Tool::Select),
        Key::F2 => HostKey::Tool(Tool::Track),
        Key::F3 => HostKey::Tool(Tool::Train),
        other => HostKey::Other(other as u32),
    }
}

fn run(options: Options) -> Result<(), String> {
    if options.checkpoint.is_some() {
        return play(options);
    }
    let text = match &options.scenario {
        Some(path) => std::fs::read_to_string(path)
            .map_err(|error| format!("read {}: {error}", path.display()))?,
        None => raster2d::C4_SCENARIO.to_string(),
    };
    let scenario = scenario::parse(&text).map_err(|error| format!("scenario refused: {error}"))?;
    let scene = scene::build(&scenario.input);
    let mut view = view_for(&scenario.view).map_err(|error| error.to_string())?;
    let (width, height) = (options.width, options.height);
    let mut window = Window::new(
        "rt3play — rt3engine 2D view",
        width as usize,
        height as usize,
        WindowOptions::default(),
    )
    .map_err(|error| format!("open the window: {error}"))?;
    window.set_target_fps(60);

    let clock = Instant::now();
    let mut translator = Translator::new();
    let mut frame = draw(&scene, &view, width, height).map_err(|error| error.to_string())?;
    let mut buffer = pixels(&frame);
    let mut shown = 0u64;
    let mut screenshot = options.screenshot.clone();
    while window.is_open() && options.frames.is_none_or(|frames| shown < frames) {
        let position = window.get_mouse_pos(MouseMode::Discard);
        let poll = Poll {
            pointer: PointerState {
                position,
                primary: window.get_mouse_down(MouseButton::Left),
                middle: window.get_mouse_down(MouseButton::Middle),
                secondary: window.get_mouse_down(MouseButton::Right),
                wheel: window.get_scroll_wheel().map_or(0.0, |(_, y)| y),
            },
            keys: window
                .get_keys_pressed(KeyRepeat::Yes)
                .into_iter()
                .map(host_key)
                .collect(),
            t_ms: clock.elapsed().as_millis() as u64,
        };
        let events = translator.poll(&view, width, height, &poll);
        let before = view;
        for event in &events {
            apply_to_view(&mut view, event);
        }
        if view != before {
            frame = draw(&scene, &view, width, height).map_err(|error| error.to_string())?;
            buffer = pixels(&frame);
        }
        window
            .update_with_buffer(&buffer, width as usize, height as usize)
            .map_err(|error| format!("show the frame: {error}"))?;
        shown += 1;
        if let Some(path) = screenshot.take() {
            std::fs::write(&path, raster2d::png(&frame))
                .map_err(|error| format!("write {}: {error}", path.display()))?;
            println!("screenshot {}", path.display());
        }
    }
    println!("frames {shown}");
    Ok(())
}

/// The pointer, the keys and the clock as the window reports them now.
fn poll_window(window: &Window, clock: &Instant) -> Poll {
    let ctrl = window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl);
    let keys = window
        .get_keys_pressed(KeyRepeat::Yes)
        .into_iter()
        .map(|key| {
            if ctrl && key == Key::Z {
                HostKey::Undo
            } else {
                host_key(key)
            }
        })
        .collect();
    Poll {
        pointer: PointerState {
            position: window.get_mouse_pos(MouseMode::Discard),
            primary: window.get_mouse_down(MouseButton::Left),
            middle: window.get_mouse_down(MouseButton::Middle),
            secondary: window.get_mouse_down(MouseButton::Right),
            wheel: window.get_scroll_wheel().map_or(0.0, |(_, y)| y),
        },
        keys,
        t_ms: clock.elapsed().as_millis() as u64,
    }
}

/// The keys the host maps to the Train tool's buttons, and `S` and `P`.
/// Returns whether the clock is paused after them.
fn buttons(window: &Window, host: &mut SessionHost, paused: bool) -> bool {
    let pressed = |key| window.is_key_pressed(key, KeyRepeat::No);
    if pressed(Key::S) {
        match host.save() {
            Ok(()) => println!("saved at tick {}", host.session().tick()),
            Err(error) => eprintln!("rt3play: not saved: {error}"),
        }
    }
    if host.core().tool() == Tool::Train {
        if pressed(Key::B) {
            host.buy_like_player();
        }
        if pressed(Key::Backspace) {
            host.remove_last_stop();
        }
        if pressed(Key::D) {
            host.dispatch();
        }
        let digits = [
            Key::Key1,
            Key::Key2,
            Key::Key3,
            Key::Key4,
            Key::Key5,
            Key::Key6,
            Key::Key7,
            Key::Key8,
            Key::Key9,
        ];
        for (index, key) in digits.into_iter().enumerate() {
            if pressed(key) {
                if let Some(place) = host.offered_stops().get(index) {
                    let station = place.station;
                    host.add_stop(station);
                }
            }
        }
    }
    paused ^ pressed(Key::P)
}

/// The view a session opens at: the middle of its map, at the Region zoom.
fn opening_view(session: &Session) -> ViewState {
    let grid = &session.world().terrain;
    let centre = [
        grid.cols as f64 * TERRAIN_CELL_UNITS / 2.0,
        grid.rows as f64 * TERRAIN_CELL_UNITS / 2.0,
    ];
    let mut view = ViewState::new(centre, 1);
    view.zoom(-1, centre);
    view
}

/// Plays a session kept in a checkpoint and log pair.
fn play(options: Options) -> Result<(), String> {
    let (checkpoint, log) = options
        .checkpoint
        .clone()
        .zip(options.log.clone())
        .ok_or("--checkpoint and --log go together")?;
    let (width, height) = (options.width, options.height);
    let mut host = store::open(
        checkpoint,
        log,
        options.path.clone(),
        opening_view,
        width,
        height,
    )?;

    let mut window = Window::new(
        "rt3play — rt3engine",
        width as usize,
        height as usize,
        WindowOptions::default(),
    )
    .map_err(|error| format!("open the window: {error}"))?;
    window.set_target_fps(60);

    let clock = Instant::now();
    let mut last_tick_ms = 0u64;
    let mut paused = false;
    let mut shown = 0u64;
    let mut screenshot = options.screenshot.clone();
    let mut buffer = Vec::new();
    let mut drawn = None;
    let mut title = String::new();
    while window.is_open() && options.frames.is_none_or(|frames| shown < frames) {
        let poll = poll_window(&window, &clock);
        host.poll(&poll);
        paused = buttons(&window, &mut host, paused);
        if !paused {
            let due = (poll.t_ms - last_tick_ms) / options.tick_ms;
            if due > 0 {
                host.advance(due);
                last_tick_ms += due * options.tick_ms;
            }
        } else {
            last_tick_ms = poll.t_ms;
        }
        // Draw when something that shows has changed: the view, the
        // session's tick, its orders, the pointer's rubber band.
        let state = (
            *host.view(),
            host.session().tick(),
            host.orders().len(),
            host.core().track().draft().cloned(),
            host.core()
                .track()
                .draft()
                .is_some()
                .then_some(poll.pointer.position),
        );
        if drawn.as_ref() != Some(&state) {
            let frame = host.frame().map_err(|error| error.to_string())?;
            buffer = pixels(&frame);
            if let Some(path) = screenshot.take() {
                std::fs::write(&path, raster2d::png(&frame))
                    .map_err(|error| format!("write {}: {error}", path.display()))?;
                println!("screenshot {}", path.display());
            }
            drawn = Some(state);
        }
        let status = host.status();
        if status != title {
            window.set_title(&format!("rt3play — {status}"));
            title = status;
        }
        window
            .update_with_buffer(&buffer, width as usize, height as usize)
            .map_err(|error| format!("show the frame: {error}"))?;
        shown += 1;
    }
    host.save().map_err(|error| format!("not saved: {error}"))?;
    println!(
        "frames {shown} tick {} orders {}",
        host.session().tick(),
        host.session().orders().len()
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args) {
        Ok(None) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Some(options)) => match run(options) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("rt3play: {message}");
                ExitCode::from(1)
            }
        },
        Err(message) => {
            eprintln!("rt3play: {message}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn a_session_needs_both_files_and_is_not_a_scenario() {
        assert!(parse(&args(&["--checkpoint", "c"])).is_err());
        assert!(parse(&args(&["--log", "l"])).is_err());
        assert!(parse(&args(&[
            "--scenario",
            "s",
            "--checkpoint",
            "c",
            "--log",
            "l"
        ]))
        .is_err());
        let options = parse(&args(&[
            "--checkpoint",
            "c",
            "--log",
            "l",
            "--tick-ms",
            "250",
        ]))
        .expect("parses")
        .expect("options");
        assert_eq!(options.checkpoint, Some(PathBuf::from("c")));
        assert_eq!(options.log, Some(PathBuf::from("l")));
        assert_eq!(options.tick_ms, 250);
        assert!(parse(&args(&["--tick-ms", "0"])).is_err());
    }
}
