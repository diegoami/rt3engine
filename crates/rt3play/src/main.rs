//! `rt3play` — the live window over the 2D view (milestone 9 claim C4,
//! slice 4, #196). The window and its pixel buffer are `minifb`; everything
//! the player's input means is in the library (`rt3play`), tested without a
//! window.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use client_core::scenario;
use client_core::scene;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use rt3play::{apply_to_view, draw, pixels, view_for, HostKey, PointerState, Poll, Translator};

const USAGE: &str = "rt3play — the live window over the 2D view

Usage:
  rt3play [--scenario <file>] [--size <width>x<height>] [--screenshot <output.png>] [--frames <n>]

  With no --scenario, the committed C4 synthetic scenario is shown. The
  window opens at the scenario's centre and zoom.
  Left or middle drag, or the arrow keys, pan; the wheel, + and - zoom.
  --screenshot writes the first frame shown as a PNG (the pixels the
  window got, not an operating-system capture).
  --frames closes the window after n frames (a smoke run).
";

struct Options {
    scenario: Option<PathBuf>,
    width: u32,
    height: u32,
    screenshot: Option<PathBuf>,
    frames: Option<u64>,
}

fn parse(args: &[String]) -> Result<Option<Options>, String> {
    let mut options = Options {
        scenario: None,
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
        other => HostKey::Other(other as u32),
    }
}

fn run(options: Options) -> Result<(), String> {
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
