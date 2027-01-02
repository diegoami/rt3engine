//! `rt3play` — the live window over the 3D view, with the 2D view on a key
//! (milestone 10 claims C2 and C8; milestone 9 claims C4 and C6, #196 and
//! #197). The window and its pixel buffer are `minifb`; everything the
//! player's input means is in the library (`rt3play`), tested without a
//! window. Started as an icon starts it, it opens the launcher (P1, #337),
//! which starts or continues a game. With `--demo` or `--scenario` it shows
//! a scenario; with `--checkpoint` and `--log` it plays a session kept in
//! that pair.

use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use client_core::scenario;
use client_core::scene;
use client_core::Tool;
use minifb::{Key, Scale};
use rt3_kit::profile::Profile;
use rt3ctl::durable::refuse_file_in_an_installation;
use rt3ctl::player;
use rt3ctl::whose;
use rt3play::chrome::Who;
use rt3play::edge::Edge;
use rt3play::fell;
use rt3play::together::Beside;
use rt3play::{
    apply_to_view,
    chrome::{Chrome, Wish},
    clock::{SessionClock, Speed},
    draw_in,
    drawing::{Drawing, Remembered, Renderer},
    edition, film, ground,
    keys::Act,
    launch::{
        any_seed, campaign::Mark, prepare, resize, run_of, Launcher, NotHanded, Pair, Play, Search,
        Setup, Shelf, Shown, Started, Target, OFFERS,
    },
    options::Kept as KeptOptions,
    pixels,
    screen::{self, Pixels, Screen},
    skin::Skin,
    sounds::{
        effects::{Ear, StartEar},
        Sounds,
    },
    view_for, watch, window, HostKey, Poll, Projection, SessionHost, Translator,
};

const USAGE: &str = "rt3play — the live window over the 3D view, the 2D view on a key

Usage:
  rt3play [--profile <id>] [--path <install-root>] [--save <file.gms>] [--tick-ms <n>] [--2d] [--boxes]
           [--size <width>x<height>] [--scale <n>] [--screenshot <output.png>] [--frames <n>]
           [--renderer auto|cpu|gpu] [--frame-times] [--no-panels]
  rt3play --demo | --scenario <file> [--2d] [--size <width>x<height>] [--scale <n>] [--screenshot <output.png>] [--frames <n>]
  rt3play --checkpoint <file> --log <file> [--profile <id>] [--path <install-root>] [--tick-ms <n>] [--2d] [--boxes]
           [--size <width>x<height>] [--scale <n>] [--screenshot <output.png>] [--frames <n>]
  rt3play --checkpoint <file> --log <file> --film <output.mp4> [--film-ticks <n>] [--profile <id>]
           [--path <install-root>] [--size <width>x<height>]
           [--film-months <n>] [--film-fast] [--film-sound all|no-music|none]
           [--renderer auto|cpu|gpu] [--no-panels]
  rt3play --bot <scenario> --seed <n> --film <output.mp4> [and what goes with a film]
  rt3play --bot <scenario> [--seed <n>] [and what goes with --watch]
  rt3play --watch <file.rt3game | recording's folder | kept game's .json>
           [--profile <id>] [--path <install-root>]
           [--tick-ms <n>] [--2d] [--boxes] [--size <width>x<height>] [--scale <n>]
           [--screenshot <output.png>] [--frames <n>]

  With none of --demo, --scenario and --checkpoint, the launcher opens:
  Play Go West! starts a new game, Continue opens the saved game chosen in
  the list (the newest at first), and Quit ends the program. All three are
  worked with the mouse. The installation is --path, else RT3_HOME, else
  the folder remembered in installation.txt beside the saved games; --path
  is remembered there. The games are kept in RT3_SAVES, else in
  rt3engine/saves under %APPDATA% (Windows), $XDG_DATA_HOME or
  ~/.local/share. A new game never replaces another.

  Original saves, in the launcher's panel, lists the saved games of the
  original in the installation's folder Saved Games. One that is chosen is
  looked into first, and a page says what a game begun from it has and has
  not. --save opens that page for a file that lies elsewhere. The save is
  only read: the new game keeps a copy of it beside its own files.

  Every start is of RT3 1.05, unless --profile names another: vanilla-105,
  community-106 (the community patch) or community-106-full (with all it
  adds). The button beside Quit changes it too. 1.06 has games of its own,
  in a folder of that name beside those of 1.05, with its own
  installation.txt; its variables are RT3_HOME_106 and RT3_HOME_106_FULL.
  New games of it, but for Go West!, are played by seven of its own rules:
  a station's price is not held to where its cargo went, goods that lose
  cost the company money, what an event sets for a time goes back to what
  it was, an economy set below nothing is a depression, another
  company's train waits for a car at its first stop, a train told to take
  one cargo alone takes it at a loss too, and other companies look for an
  industry to buy every month. All else goes by the rules of 1.05, and a
  kept game by those it was begun with.

  The window opens in the 3D view (an isometric camera) unless --2d is
  given. --demo shows the committed C4 synthetic scenario, which needs no
  installation. A scenario's window opens at its centre and zoom.
    V switches between the 3D and the 2D view: one session, one view.
    Left or middle drag, or the arrow keys, pan; the wheel, + and - zoom.
    Q and E turn the camera a step left or right; R and F raise or lower
      it; a drag with the right button turns it.
  --screenshot writes the first frame shown as a PNG (the pixels the
  window got, not an operating-system capture).
  --frames closes the window after n frames (a smoke run).
  --scale <n> opens the window at n times the frame's pixels (1, 2, 4, 8,
  16 or 32). The frame and the pointer stay in the frame's own pixels.
  A session window is at least 640x480, so the controls fit.

  With --checkpoint and --log, a session made by `rt3ctl sim session init`
  is played, and every order and save goes into that pair (the pair is
  locked while the window is open; the installation root is --path, else
  RT3_HOME). With an installation the 3D view draws the original's models
  for trains and stations; --boxes keeps the declared boxes instead.
  The window has a top bar (the date, Run and Pause, 2D and 3D, and the
  briefing), a side panel (the tools, the objective, its towns, an
  overview map and the outcome) and a message bar. Every control is
  clickable and has a key where a key reaches it:
    F1 Select, F2 Track, F3 Train, F4 Station; V switches the view; I lists industry; P
      pauses or runs the clock; Ctrl+Z undoes the last build.
  Objective scenarios open paused so you can get oriented and build. A
  fresh one opens with its briefing; Start dismisses it. A town's button
  in the panel, or its mark on the overview map, moves the view to the
  town at the play zoom; a click or a drag on the overview moves the view
  to that point.
  The Station, Track and Train tools have a panel over the map's
  bottom-left corner: what the tool is doing, what it would refuse and
  what to do next, and its buttons. Left and Right turn the Station
  tool's heading; Commit, Cancel, Undo and Route are the Track tool's;
  Buy, Pick, a button for each station offered as the next stop, Remove,
  Clear and Dispatch are the Train tool's, with Focus Train once it runs.
    Station: click to build a station there (free; refused in water, off
      the map and over a building or a station); T and G turn its heading
      by 45 degrees (the title shows it); the two ends of its track are
      the track tool's snap points.
    Track: click points; click a station point or your track, or double
      click, to finish a path; Enter finishes, Esc cancels the draft.
      L lays a route between the objective towns' stations in the window.
    Train: B buys a train like yours, or with the locomotive chosen in the
      window (the first one in Go West!: a Planet Loco and two Boxcars); 1-9 add the nth offered stop; Backspace removes the
      last stop; D dispatches. A dispatch leaves no draft: Pick takes
      the train again for a new schedule.
    S saves now; closing the window saves.
  The message bar's right end holds Save and Reopen, beside the pair the
  session is kept in; what the last save or reopen did is shown there in
  its place. Save makes the current tick durable; Reopen opens the pair
  again as it was last kept. When the scenario is decided, a sheet over
  the map shows the medal or the loss; Continue dismisses it.
  The window can be made any size; without --size it opens nearly as large
  as the screen.
  Esc opens a menu with the options, all shortcuts and the ways out; the game
  waits meanwhile. What is set there is remembered beside the saved games, in
  options.txt.
  Tab puts all panels away, so that the world alone shows, and brings them
  back, as Hide in the bar does; --no-panels begins so, and films so.
  H opens the log of all that happened in the game, and closes it.
  The graphics card draws the 3D view, in perspective as the original shows
  it, where the computer has one, and else the processor. A line says which.
  F8 changes over in a game, and the button Graphics in the launcher;
  that is remembered beside the saved games, in drawing.txt. --renderer cpu
  or gpu holds for one start, and auto for one as if nothing were
  remembered. A card that fails is let go of, and the game goes on.
  F9 shows in the upper right of the world who draws it and how many
  milliseconds a picture and its parts take, and takes it away; --frame-times
  begins so.
  --tick-ms is the real time of one session tick (default 500; 64 for a
  game that is watched).
  --watch shows a game from its first order, as the bot or you played it:
  a file .rt3game that somebody shared (`rt3ctl experiment pack` makes one),
  a folder with session.json and orders.jsonl, as an experiment records it,
  or a kept game by its .json file. The word --watch can be left out for a
  .rt3game file or a recording's folder, so that one can be dropped on the
  program; the launcher's Recorded lists those that lie beside it. In the launcher, Watch does the same
  with the game chosen in the list. A line over the world says what is
  done and why; the bar has Pause, Slower and Faster, and P pauses too. The
  view goes near to each thing that is built, bought or sent off, until you
  move it; Go along again gives it back. You can open every list and sheet, but give no
  order. The game is only read, and needs no ffmpeg. On Windows:
    rt3play.exe --watch C:\\games\\win --path C:\\games\\RT3
  --bot lets the bot play a new game of a scenario of the launcher's list
  while you watch it in the same way. In the launcher, Watch the bot does so
  with the scenario, level and players chosen there. Each game has a number,
  which the top line and the list of saved games show; --seed with that
  number, or the number typed on the launcher's screen, plays the same game
  again. It is a kept game like your own, as far as you watched it.
  Take over, in the bar of either, lets you go on with the game yourself
  from where it is. A recording stays as it is: what you play is a new game.
  --film <output.mp4> with --checkpoint and --log opens no window: it plays
  the kept game again from its first order, with the view on what is built,
  and gives the pictures to the program ffmpeg, which has to be installed.
  The pair is only read. With --bot in their place the bot plays that game
  first, which takes a minute or some, and it is kept nowhere. --film-fast
  looks at less and shorter. --film-ticks is how many ticks lie between two
  pictures, of which there are 30 a second (default 3; a month has 30).
  A film has the original's music and sounds, for your own use. One that is
  to be shown to others should be made with --film-sound none.
";

#[derive(Clone)]
struct Options {
    /// The committed synthetic scenario.
    demo: bool,
    scenario: Option<PathBuf>,
    checkpoint: Option<PathBuf>,
    log: Option<PathBuf>,
    path: Option<PathBuf>,
    /// A saved game of the original to begin from, for the launcher.
    save: Option<PathBuf>,
    /// How long a tick lasts, where it is said.
    tick_ms: Option<u64>,
    /// The window's size, where one is asked for.
    size: Option<(u32, u32)>,
    screenshot: Option<PathBuf>,
    frames: Option<u64>,
    projection: Projection,
    /// The declared boxes instead of the installation's models.
    boxes: bool,
    /// The installation profile: vanilla 1.05 where none is named.
    profile: Option<Profile>,
    /// The window's pixels per frame pixel: 1, 2, 4, 8, 16 or 32.
    scale: Scale,
    /// Where a film of the pair is written, and the ticks between two pictures of it.
    film: Option<PathBuf>,
    film_ticks: u64,
    /// Less is looked at in it.
    film_fast: bool,
    /// Only so many months of it.
    film_months: Option<u64>,
    film_sound: film::Heard,
    /// The panels are put away at first, and in a film.
    no_panels: bool,
    /// The recording to watch: its folder, or a kept game's checkpoint.
    watch: Option<PathBuf>,
    /// The scenario the bot is to play, and the number of the game.
    bot: Option<String>,
    seed: Option<u64>,
    /// Who draws the 3D view, where it is said.
    renderer: Option<Renderer>,
    /// Whether the window says how long its pictures take.
    frame_times: bool,
}

fn parse(args: &[String]) -> Result<Option<Options>, String> {
    let mut args = args.to_vec();
    let profile = rt3ctl::profile::Choice::take(&mut args)?.profile;
    let mut options = Options {
        demo: false,
        scenario: None,
        checkpoint: None,
        log: None,
        path: None,
        save: None,
        tick_ms: None,
        size: None,
        screenshot: None,
        frames: None,
        projection: Projection::ThreeD,
        boxes: false,
        profile,
        scale: Scale::X1,
        film: None,
        film_ticks: 3,
        film_fast: false,
        film_months: None,
        film_sound: film::Heard::default(),
        no_panels: false,
        watch: None,
        bot: None,
        seed: None,
        renderer: None,
        frame_times: false,
    };
    // A recorded game that is dropped on the program, or opened with it.
    if let [file] = args.as_slice() {
        let path = Path::new(file);
        let shared = path
            .extension()
            .is_some_and(|it| it == rt3ctl::share::ENDING);
        if shared || path.join("session.json").is_file() {
            // It says itself which version it was played with.
            let its = rt3ctl::share::Found::at(path).and_then(|found| found.profile);
            let mut all = Profile::ALL.into_iter();
            let its = its.and_then(|id| all.find(|profile| profile.id() == id));
            options.profile = options.profile.or(its);
            options.watch = Some(path.to_path_buf());
            return Ok(Some(options));
        }
    }
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--help" || arg == "help" {
            return Ok(None);
        }
        if arg == "--2d" {
            options.projection = Projection::Planar;
            continue;
        }
        if arg == "--demo" {
            options.demo = true;
            continue;
        }
        if arg == "--frame-times" {
            options.frame_times = true;
            continue;
        }
        if arg == "--no-panels" {
            options.no_panels = true;
            continue;
        }
        if arg == "--film-fast" {
            options.film_fast = true;
            continue;
        }
        if arg == "--boxes" {
            options.boxes = true;
            continue;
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
            "--save" => {
                let save = std::path::absolute(value).map_err(|error| error.to_string())?;
                options.save = Some(save);
            }
            "--tick-ms" => {
                let ms = value.parse().ok().filter(|ms| *ms > 0);
                options.tick_ms = Some(ms.ok_or("--tick-ms needs a positive number")?)
            }
            "--screenshot" => options.screenshot = Some(PathBuf::from(value)),
            "--renderer" => options.renderer = Some(value.parse()?),
            "--bot" => options.bot = Some(value.clone()),
            "--seed" => options.seed = Some(value.parse().map_err(|_| "--seed needs a number")?),
            "--watch" => options.watch = Some(PathBuf::from(value)),
            "--film" => options.film = Some(PathBuf::from(value)),
            "--film-ticks" => {
                options.film_ticks = value
                    .parse()
                    .ok()
                    .filter(|ticks| *ticks > 0)
                    .ok_or("--film-ticks needs a positive number")?
            }
            "--film-sound" => options.film_sound = value.parse()?,
            "--film-months" => {
                let months = value.parse().ok().filter(|months| *months > 0);
                options.film_months = Some(months.ok_or("--film-months needs a positive number")?)
            }
            "--size" => {
                let (width, height) = value.split_once('x').ok_or("--size is <width>x<height>")?;
                let side = |side: &str| side.parse().map_err(|_| "--size is <width>x<height>");
                options.size = Some((side(width)?, side(height)?));
            }
            "--frames" => {
                options.frames = Some(value.parse().map_err(|_| "--frames needs a number")?)
            }
            "--scale" => {
                options.scale = match value.parse() {
                    Ok(1) => Scale::X1,
                    Ok(2) => Scale::X2,
                    Ok(4) => Scale::X4,
                    Ok(8) => Scale::X8,
                    Ok(16) => Scale::X16,
                    Ok(32) => Scale::X32,
                    _ => return Err("--scale is 1, 2, 4, 8, 16 or 32".to_string()),
                }
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if options.checkpoint.is_some() != options.log.is_some() {
        return Err("--checkpoint and --log go together".to_string());
    }
    if options.film.is_some() && options.checkpoint.is_none() && options.bot.is_none() {
        return Err(
            "--film is of a kept game or of the bot's: name its --checkpoint and --log, or --bot"
                .to_string(),
        );
    }
    if options.seed.is_some() && options.bot.is_none() {
        return Err("--seed is the number of a game of --bot".to_string());
    }
    if options.watch.is_some() && options.bot.is_some() {
        return Err("--watch is of a kept game, --bot of a new one".to_string());
    }
    if (options.watch.is_some() || options.bot.is_some())
        && (options.demo
            || options.scenario.is_some()
            || options.checkpoint.is_some()
            || options.save.is_some())
    {
        return Err("--watch and --bot are of one game, and name it themselves".to_string());
    }
    if options.save.is_some()
        && (options.demo || options.scenario.is_some() || options.checkpoint.is_some())
    {
        return Err("--save is for the launcher, which begins a game from it".to_string());
    }
    if options.demo && (options.scenario.is_some() || options.checkpoint.is_some()) {
        return Err("--demo is a scenario of its own".to_string());
    }
    if options.scenario.is_some() && options.checkpoint.is_some() {
        return Err("--scenario and --checkpoint are two different modes".to_string());
    }
    if options.profile.is_some() && (options.demo || options.scenario.is_some()) {
        return Err(
            "--profile does not apply to a drawn scenario, which reads no installation".into(),
        );
    }
    Ok(Some(options))
}

/// Opens what the arguments ask for: a pair, a scenario, or the launcher.
fn run(options: Options) -> Result<(), String> {
    if let Some(path) = &options.screenshot {
        refuse_file_in_an_installation(options.path.as_deref(), path)?;
    }
    if let Some(output) = options.film.clone() {
        film(options, &output)
    } else if let Some(map) = options.bot.clone() {
        bot(options, &map)
    } else if let Some(game) = options.watch.clone() {
        watch(options, &game)
    } else if options.checkpoint.is_some() {
        play(options)
    } else if options.demo || options.scenario.is_some() {
        show(options)
    } else {
        launch(options)
    }
}

/// Films a pair, or a new game of the bot's, with ffmpeg. A file that is there is not written over.
fn film(options: Options, output: &Path) -> Result<(), String> {
    refuse_file_in_an_installation(options.path.as_deref(), output)?;
    let profile = options.profile.unwrap_or_default();
    let (game, path) = match (&options.bot, &options.checkpoint, &options.log) {
        (Some(map), ..) => {
            let map = scenario(map)?;
            let seed = options.seed.unwrap_or_else(any_seed);
            let root = root_of(&options, profile)?.ok_or("--bot needs --path or RT3_HOME")?;
            println!("the bot plays {map}, --seed {seed}: it is filmed when it has ended");
            (film::Game::Bots { map, seed }, Some(root))
        }
        (None, Some(checkpoint), Some(log)) => {
            let (checkpoint, log) = (checkpoint.clone(), log.clone());
            let kept = film::Game::Kept { checkpoint, log };
            (kept, options.path.clone())
        }
        _ => return Err("--film is of a kept game".to_string()),
    };
    if output.exists() {
        return Err(format!("{} is there already", output.display()));
    }
    // The film's format wants even sides.
    let (width, height) = options.size.unwrap_or(SMALL);
    let (width, height) = (width & !1, height & !1);
    // The pictures first and the sound beside them; both are put into one file at the end.
    let heard = options.film_sound != film::Heard::None;
    let [pictures_in, sound_in] =
        ["pictures.mp4", "sound.wav"].map(|name| output.with_extension(name));
    let first = if heard { &pictures_in } else { output };
    let mut sound = match heard {
        true => Some(Wave::create(&sound_in)?),
        false => None,
    };
    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-n",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
        ])
        .args(["-s", &format!("{width}x{height}")])
        .args(["-r", &film::RATE.to_string(), "-i", "-"])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "23"])
        .args(["-movflags", "+faststart"])
        .arg(first)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| format!("--film needs the program ffmpeg: {error}"))?;
    let mut pictures = ffmpeg.stdin.take().ok_or("ffmpeg takes no pictures")?;
    let what = film::Film {
        game,
        path,
        profile: options.profile,
        width,
        height,
        ticks: options.film_ticks,
        fast: options.film_fast,
        months: options.film_months,
        bare: options.no_panels,
        heard: options.film_sound,
        renderer: options
            .renderer
            .or_else(|| remembered().renderer())
            .unwrap_or(Renderer::Auto),
    };
    let filmed = film::film(what, &mut |frame, moments| {
        if let Some(sound) = &mut sound {
            sound.write(moments)?;
        }
        let written = pictures.write_all(&frame.rgba);
        written.map_err(|error| format!("ffmpeg takes no more pictures: {error}"))
    });
    drop(pictures);
    let ended = ffmpeg.wait().map_err(|error| error.to_string())?;
    if let (Err(_), true) = (&filmed, heard) {
        // Half a film is none, and its parts are of no use.
        for part in [&pictures_in, &sound_in] {
            let _ = std::fs::remove_file(part);
        }
    }
    let filmed = filmed?;
    if !ended.success() {
        return Err("ffmpeg could not write the film".to_string());
    }
    if let Some(sound) = sound {
        sound.end()?;
        join(&pictures_in, &sound_in, output)?;
    }
    println!(
        "{}: {} seconds, {} orders, {}",
        output.display(),
        filmed.frames / film::RATE,
        filmed.orders,
        filmed.outcome
    );
    Ok(())
}

/// Puts the pictures and the sound of a film into one file, and takes the two away.
fn join(pictures: &Path, sound: &Path, output: &Path) -> Result<(), String> {
    let ended = Command::new("ffmpeg")
        .args(["-n", "-loglevel", "error", "-i"])
        .arg(pictures)
        .arg("-i")
        .arg(sound)
        .args(["-c:v", "copy", "-c:a", "aac", "-b:a", "192k"])
        .args(["-movflags", "+faststart"])
        .arg(output)
        .status()
        .map_err(|error| error.to_string())?;
    if !ended.success() {
        return Err(format!(
            "ffmpeg could not join the film; its parts are {} and {}",
            pictures.display(),
            sound.display()
        ));
    }
    for part in [pictures, sound] {
        std::fs::remove_file(part).map_err(|error| format!("{}: {error}", part.display()))?;
    }
    Ok(())
}

/// A wave file of two channels that is written as it comes.
struct Wave {
    file: std::io::BufWriter<std::fs::File>,
    bytes: u32,
}

impl Wave {
    const HEAD: u32 = 44;

    fn create(path: &Path) -> Result<Wave, String> {
        let file = std::fs::File::create_new(path);
        let file = file.map_err(|error| format!("{}: {error}", path.display()))?;
        let mut wave = Wave {
            file: std::io::BufWriter::new(file),
            bytes: 0,
        };
        wave.put(&[0; Wave::HEAD as usize])?;
        Ok(wave)
    }

    fn put(&mut self, bytes: &[u8]) -> Result<(), String> {
        let written = self.file.write_all(bytes);
        written.map_err(|error| format!("the film's sound: {error}"))
    }

    fn write(&mut self, moments: &[f32]) -> Result<(), String> {
        let samples = moments.iter().map(|one| (one * 32_767.0) as i16);
        let bytes: Vec<u8> = samples.flat_map(i16::to_le_bytes).collect();
        self.bytes = self.bytes.saturating_add(bytes.len() as u32);
        self.put(&bytes)
    }

    /// Writes the head, for now its length is known.
    fn end(mut self) -> Result<(), String> {
        let rate = film::SAMPLES;
        let mut head = Vec::new();
        head.extend(b"RIFF");
        head.extend((self.bytes.saturating_add(Wave::HEAD - 8)).to_le_bytes());
        head.extend(b"WAVEfmt ");
        head.extend(16u32.to_le_bytes());
        // Whole numbers, two channels of 16 bits.
        head.extend([1u16, 2].iter().flat_map(|one| one.to_le_bytes()));
        head.extend([rate, rate * 4].iter().flat_map(|one| one.to_le_bytes()));
        head.extend([4u16, 16].iter().flat_map(|one| one.to_le_bytes()));
        head.extend(b"data");
        head.extend(self.bytes.to_le_bytes());
        let back = self.file.seek(std::io::SeekFrom::Start(0));
        back.map_err(|error| format!("the film's sound: {error}"))?;
        self.put(&head)?;
        let flushed = self.file.flush();
        flushed.map_err(|error| format!("the film's sound: {error}"))
    }
}

/// The size of a picture that is drawn where no window tells one.
const SMALL: (u32, u32) = (800, 600);
/// The shape a window opens in where no size is asked for: as large as the screen holds it so
/// many times over, which leaves room for the window's own frame.
const SHAPE: (usize, usize) = (160, 100);

/// Opens the program's window, which can be made any size, and plays in it.
fn in_window<T: Send>(
    options: &Options,
    game: impl FnOnce(&mut Screen) -> Result<T, String> + Send,
) -> Result<T, String> {
    let title = "rt3play — rt3engine";
    screen::run(title, options.size, SHAPE, options.scale, game)?
}

/// Something to see while a map and its art are read.
fn wait(screen: &mut Screen) -> Result<(), String> {
    let size = screen.size();
    let blank = raster2d::Frame::new(size.0, size.1, [64, 38, 26]);
    screen.present(&Arc::new(pixels(&blank)), size)
}

/// The step of the sea that the window shows, after `last`. For the sea alone a window
/// that is not in front draws nothing.
fn sea(screen: &Screen, host: &SessionHost, last: u64) -> u64 {
    match screen.is_active() {
        true => host.sea(),
        false => last,
    }
}

/// What is remembered of who draws the 3D view.
fn remembered() -> Remembered {
    let shelf = Shelf::find(cfg!(windows), |name| std::env::var_os(name));
    Remembered::beside(shelf.as_ref())
}

fn kept_options() -> KeptOptions {
    let shelf = Shelf::find(cfg!(windows), |name| std::env::var_os(name));
    KeptOptions::beside(shelf.as_ref())
}

fn write_screenshot(path: &Path, frame: &raster2d::Frame) -> Result<(), String> {
    std::fs::write(path, raster2d::png(frame))
        .map_err(|error| format!("write {}: {error}", path.display()))?;
    println!("screenshot {}", path.display());
    Ok(())
}

/// Shows a scenario, in no session: the view moves and turns, and nothing
/// is ordered.
fn show(options: Options) -> Result<(), String> {
    let text = match &options.scenario {
        Some(path) => std::fs::read_to_string(path)
            .map_err(|error| format!("read {}: {error}", path.display()))?,
        None => raster2d::C4_SCENARIO.to_string(),
    };
    let read = || scenario::parse(&text).map_err(|error| format!("scenario refused: {error}"));
    // One that is refused opens no window. The game's thread reads its own.
    read()?;
    let mut projection = options.projection;
    let size = options.size.unwrap_or(SMALL);
    let (width, height) = size;
    let sized = Options {
        size: Some(size),
        ..options.clone()
    };
    in_window(&sized, |screen| {
        let scenario = read()?;
        let scene = scene::build(&scenario.input);
        let mut view = view_for(&scenario.view).map_err(|error| error.to_string())?;
        let clock = Instant::now();
        let mut translator = Translator::new();
        let mut frame =
            draw_in(&scene, &view, projection, width, height).map_err(|error| error.to_string())?;
        let mut buffer = Arc::new(pixels(&frame));
        let mut shown = 0u64;
        let mut screenshot = options.screenshot.clone();
        while screen.is_open() && options.frames.is_none_or(|frames| shown < frames) {
            let poll = screen.poll(&clock, size);
            let switched = poll.keys.contains(&HostKey::ToggleView);
            let ground = ground(projection, &view, scene.terrain.as_ref(), width, height)
                .map_err(|error| error.to_string())?;
            let keys = Poll {
                pointer: poll.pointer,
                keys: poll
                    .keys
                    .iter()
                    .copied()
                    .filter(|key| *key != HostKey::ToggleView)
                    .collect(),
                t_ms: poll.t_ms,
            };
            let before = view;
            for event in translator.poll_on(&ground, &keys) {
                apply_to_view(&mut view, &event);
            }
            if switched {
                projection = match projection {
                    Projection::Planar => Projection::ThreeD,
                    Projection::ThreeD => Projection::Planar,
                };
            }
            if view != before || switched {
                frame = draw_in(&scene, &view, projection, width, height)
                    .map_err(|error| error.to_string())?;
                buffer = Arc::new(pixels(&frame));
            }
            screen.present(&buffer, size)?;
            shown += 1;
            if let Some(path) = screenshot.take() {
                write_screenshot(&path, &frame)?;
            }
        }
        println!("frames {shown}");
        Ok(())
    })
}

/// The figures among the keys, and `None` for one that takes the last figure back.
fn typed(pressed: &[Key]) -> Vec<Option<u8>> {
    let figure = |key: &Key| match key {
        Key::Key0 | Key::NumPad0 => Some(Some(0)),
        Key::Key1 | Key::NumPad1 => Some(Some(1)),
        Key::Key2 | Key::NumPad2 => Some(Some(2)),
        Key::Key3 | Key::NumPad3 => Some(Some(3)),
        Key::Key4 | Key::NumPad4 => Some(Some(4)),
        Key::Key5 | Key::NumPad5 => Some(Some(5)),
        Key::Key6 | Key::NumPad6 => Some(Some(6)),
        Key::Key7 | Key::NumPad7 => Some(Some(7)),
        Key::Key8 | Key::NumPad8 => Some(Some(8)),
        Key::Key9 | Key::NumPad9 => Some(Some(9)),
        Key::Backspace | Key::Delete => Some(None),
        _ => None,
    };
    pressed.iter().filter_map(figure).collect()
}

/// The keys for train actions, saving and pausing.
/// Returns whether the player pressed the clock's pause key.
fn buttons(asked: &[Act], host: &mut SessionHost) -> bool {
    let mut pauses = false;
    for act in asked {
        match *act {
            Act::Pause => pauses = true,
            Act::Save => match host.save() {
                Ok(()) => println!("saved at tick {}", host.session().tick()),
                Err(error) => eprintln!("rt3play: not saved: {error}"),
            },
            _ if host.core().tool() != Tool::Train => {}
            Act::Buy => {
                host.buy_like_player();
            }
            Act::RemoveStop => {
                host.remove_last_stop();
            }
            Act::Dispatch => {
                host.dispatch();
            }
            Act::AddStop(index) => {
                if let Some(station) = host.offered_stops().get(index) {
                    host.add_stop(*station);
                }
            }
            Act::Host(_) | Act::Drawer | Act::Times | Act::Silence | Act::NextPiece => {}
        }
    }
    pauses
}

/// The keys for the sound, and what is said of them.
fn sound_keys(acts: &[Act], sounds: &mut Sounds) -> Option<String> {
    if acts.contains(&Act::NextPiece) {
        sounds.next_piece();
    }
    if !acts.contains(&Act::Silence) {
        return None;
    }
    sounds.silence();
    let words = match sounds.told().silenced {
        true => "All is silent (M brings the sound back)",
        false => "The sound is back",
    };
    Some(words.to_string())
}

/// Does what the keys and the menu ask of the window itself, tells the menu how that stands,
/// and remembers what was set.
fn settle(
    acts: &[Act],
    (sounds, ear): (&mut Sounds, &mut Ear),
    (chrome, host): (&mut Chrome, &mut SessionHost),
    drawing: &mut Drawing,
    (clock, kept): ((bool, Speed), &mut KeptOptions),
    now_ms: u64,
) {
    let wish = chrome.take_wish();
    if acts.contains(&Act::Times) || wish == Some(Wish::Times) {
        drawing.toggle_times(host);
    }
    if acts.contains(&Act::Drawer) || wish == Some(Wish::Drawer) {
        let words = drawing.change(host);
        chrome.announce_news(&words, now_ms);
    }
    sounds.hear(ear, (chrome, host), clock, now_ms);
    let sound = sound_keys(acts, sounds);
    if let Some(Wish::Silence) = wish {
        sounds.silence();
    }
    if let Some(Wish::NextPiece) = wish {
        sounds.next_piece();
    }
    sounds.poll(now_ms, chrome.options().music);
    if let Some(words) = sounds.take_said().or(sound) {
        chrome.announce_news(&words, now_ms);
    }
    chrome.tell_sound(sounds.told());
    let [times, _, card] = drawing.shown(host);
    chrome.tell_menu(card, times, clock.1);
    let set = chrome.options();
    host.set_light(set.hour, set.night, set.weather);
    host.set_trees_aside(set.trees_aside);
    kept.keep(chrome.options());
}

/// The size of a session window: at least the size the controls fit in.
fn session_window_size(width: u32, height: u32) -> Result<(u32, u32), String> {
    if width < Chrome::MIN_WIDTH || height < Chrome::MIN_HEIGHT {
        return Err(format!(
            "--size is at least {}x{} for a session window, got {width}x{height}",
            Chrome::MIN_WIDTH,
            Chrome::MIN_HEIGHT
        ));
    }
    Ok((width, height))
}

/// How a session is shown, from the arguments.
fn how(options: &Options) -> Result<Play, String> {
    let (width, height) = options.size.unwrap_or(SMALL);
    let (width, height) = session_window_size(width, height)?;
    Ok(Play {
        width,
        height,
        projection: options.projection,
        boxes: options.boxes,
        profile: options.profile.unwrap_or_default(),
    })
}

/// The same in a window that is open.
fn within(how: Play, screen: &Screen) -> Play {
    let (width, height) = screen.size();
    Play {
        width,
        height,
        ..how
    }
}

/// How a game in the window ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    Closed,
    /// The player left it for the start screen.
    ForStart,
    /// The same, for the campaign's page there.
    ForCampaign,
}

/// Who has a game that is open in the window, with what each needs of it.
enum Hand {
    Player(Box<(Chrome, SessionHost, Option<Pair>)>),
    /// Somebody watches: a recording, or the bot.
    Watcher(Box<Shown>),
}

/// How a game left its loop: for good, or into the other's hands.
enum Went {
    Out(Ended),
    To(Hand),
}

/// Has a game in the window until it is left, by turns in the player's hands and in the
/// bot's, as often as the player likes. `places` is where a game that changes hands is kept,
/// and the installation.
fn go_on(
    screen: &mut Screen,
    mut hand: Hand,
    places: Option<(Shelf, PathBuf)>,
    options: &Options,
) -> Result<Ended, String> {
    let shelf = places.as_ref().map(|(shelf, _)| shelf);
    loop {
        let went = match hand {
            Hand::Player(open) => {
                let (chrome, host, pair) = *open;
                play_in(screen, (chrome, host), pair.as_ref(), shelf, options)?
            }
            Hand::Watcher(shown) => watch_in(screen, *shown, places.as_ref(), options)?,
        };
        match went {
            Went::Out(ended) => return Ok(ended),
            Went::To(other) => hand = other,
        }
    }
}

/// Opens the launcher, and plays the game it starts in the same window, until the player
/// leaves the program and not only a game. `--frames` counts the launcher's frames and the
/// game's together.
fn launch(options: Options) -> Result<(), String> {
    in_window(&options.clone(), |screen| {
        start_screen(screen, options, Ended::ForStart)
    })
}

/// The start screen after a game that was opened without it, where the player asks for it.
fn after(screen: &mut Screen, mut options: Options, ended: Ended) -> Result<(), String> {
    match ended {
        Ended::Closed => Ok(()),
        Ended::ForStart | Ended::ForCampaign => {
            forget_start(&mut options);
            start_screen(screen, options, ended)
        }
    }
}

/// Who was to draw at the start held for that game alone. What was chosen since, in its menu
/// or with a key, is remembered, and the start screen has that.
fn forget_start(options: &mut Options) {
    options.renderer = None;
}

/// The start screen, after a game that ended so, and the games that are begun there.
fn start_screen(screen: &mut Screen, mut options: Options, mut ended: Ended) -> Result<(), String> {
    while ended != Ended::Closed {
        ended = launch_one(screen, &mut options, ended)?;
        forget_start(&mut options);
    }
    Ok(())
}

fn launch_one(screen: &mut Screen, options: &mut Options, after: Ended) -> Result<Ended, String> {
    let how = how(options)?;
    // Reading the art and the saved games takes a moment.
    wait(screen)?;
    let mut size = screen.size();
    let shelf = Shelf::find(cfg!(windows), |name| std::env::var_os(name));
    let search = Search {
        profile: options.profile,
        path: options.path.clone(),
        save: options.save.clone(),
        renderer: options.renderer,
        redirected: cfg!(windows)
            .then(|| std::env::var_os("LOCALAPPDATA"))
            .flatten(),
        homes: Profile::ALL.map(|profile| std::env::var_os(profile.root_variable())),
    };
    let mut launcher = Launcher::start(size, shelf, search, options.boxes);
    if after == Ended::ForCampaign {
        launcher.show_the_campaign();
    }
    let shown: Vec<String> = launcher
        .targets()
        .into_iter()
        .filter(|placed| !matches!(placed.target, Target::Game(_)))
        .map(|placed| placed.label)
        .collect();
    println!("launcher: {}", shown.join(", "));

    let clock = Instant::now();
    let mut drawn: Vec<u8> = Vec::new();
    let mut buffer = Pixels::default();
    let mut frames = 0u64;
    let set = kept_options().options();
    let mut ear = StartEar::default();
    screen.sounds.in_game(false);
    screen.forget();
    while screen.is_open()
        && !launcher.quitting()
        && options.frames.is_none_or(|limit| frames < limit)
    {
        size = screen.size();
        launcher.resize(size.0, size.1);
        let poll = screen.poll(&clock, size);
        for figure in typed(screen.fresh()) {
            launcher.type_number(figure);
        }
        launcher.route(&poll);
        let root = launcher.places().map(|(_, root)| root);
        screen.sounds.from(root.as_deref());
        let asked = screen.asked();
        sound_keys(&asked, &mut screen.sounds);
        let heard = ear.hear(&launcher, size.0);
        screen.sounds.play(&heard, set.sounds);
        screen.sounds.poll(poll.t_ms, set.music);
        launcher.begin_early();
        let frame = launcher.draw();
        if frame.rgba != drawn || buffer.len() * 4 != frame.rgba.len() {
            buffer = Arc::new(pixels(&frame));
            if let Some(path) = options.screenshot.take() {
                write_screenshot(&path, &frame)?;
            }
            drawn = frame.rgba;
        }
        screen.present(&buffer, size)?;
        frames += 1;
        if launcher.opening().is_some() {
            // Once more, so that the words are on the screen for the wait.
            screen.present(&buffer, size)?;
            options.renderer = launcher.renderer();
            // The music fades while the map is read.
            screen.sounds.in_game(true);
            let started = launcher.go_on_opening(within(how, screen));
            if let Some(shown) = launcher.take_shown() {
                options.frames = options.frames.map(|limit| limit - frames);
                let hand = Hand::Watcher(Box::new(shown));
                return go_on(screen, hand, launcher.places(), options);
            }
            if let Some(started) = started {
                options.frames = options.frames.map(|limit| limit - frames);
                let Started { chrome, host, pair } = started;
                let pair = Some(pair);
                let hand = Hand::Player(Box::new((chrome, host, pair)));
                return go_on(screen, hand, launcher.places(), options);
            }
        }
    }
    println!("frames {frames}");
    Ok(Ended::Closed)
}

/// The installation a session of the arguments' profile is opened with.
fn root_of(options: &Options, profile: Profile) -> Result<Option<PathBuf>, String> {
    let run = run_of(profile);
    Ok(if run.profile.is_some() {
        let installation = run.installation(options.path.as_deref());
        let installation = installation.map_err(|none| none.message)?;
        Some(installation.root().to_path_buf())
    } else {
        if let Err(other) = run.refuse_another(options.path.as_deref()) {
            eprintln!("rt3play: note: no profile is named. {}", other.message);
        }
        rt3ctl::install_root(options.path.clone())
    })
}

/// Shows a game from its first order.
fn watch(options: Options, game: &Path) -> Result<(), String> {
    let how = how(&options)?;
    let root = root_of(&options, how.profile)?;
    in_window(&options.clone(), |screen| {
        // The map and the art take a moment.
        wait(screen)?;
        let skin = Rc::new(Skin::of(root.as_deref(), options.boxes));
        let shelf = Shelf::find(cfg!(windows), |name| std::env::var_os(name));
        let places = shelf.map(|all| all.of(how.profile)).zip(root.clone());
        let (chrome, host, watch) = watch::open_any(game, root, skin, within(how, screen))?;
        let shown = Shown {
            chrome,
            host,
            watch,
            pair: None,
        };
        let ended = go_on(screen, Hand::Watcher(Box::new(shown)), places, &options)?;
        after(screen, options, ended)
    })
}

/// A scenario of the launcher's list by its name.
fn scenario(map: &str) -> Result<&'static str, String> {
    let mut all = OFFERS.iter().map(|offer| offer.map);
    all.find(|one| one.eq_ignore_ascii_case(map))
        .ok_or_else(|| format!("--bot: there is no scenario {map:?} in the launcher's list"))
}

/// Lets the bot play a scenario by its name, and shows it.
fn bot(options: Options, map: &str) -> Result<(), String> {
    let how = how(&options)?;
    let map = scenario(map)?;
    let root = root_of(&options, how.profile)?.ok_or("--bot needs --path or RT3_HOME")?;
    let shelf = Shelf::find(cfg!(windows), |name| std::env::var_os(name));
    let shelf = shelf.ok_or("There is no folder for saved games. Set RT3_SAVES to one.")?;
    in_window(&options.clone(), |screen| {
        wait(screen)?;
        let skin = Rc::new(Skin::of(Some(&root), options.boxes));
        let setup = Setup {
            map,
            level: Default::default(),
            computer_players: 0,
            start_year: None,
            seed: options.seed.unwrap_or_else(any_seed),
        };
        println!("the bot plays {}, --seed {}", setup.map, setup.seed);
        let shelf = shelf.of(how.profile);
        let shown = shelf.let_the_bot_play(&root, setup, skin, within(how, screen))?;
        let hand = Hand::Watcher(Box::new(shown));
        let ended = go_on(screen, hand, Some((shelf, root)), &options)?;
        after(screen, options, ended)
    })
}

/// Shows a watched game in the window until it is closed, or taken over: then it is played
/// there. A game of the bot's is kept as far as it was shown, and nothing of another.
/// `places` is where a game that is taken over is kept, and the installation.
fn watch_in(
    screen: &mut Screen,
    mut game: Shown,
    places: Option<&(Shelf, PathBuf)>,
    options: &Options,
) -> Result<Went, String> {
    let edition = edition::name(options.profile.unwrap_or_default());
    let mut kept = kept_options();
    let set = kept.options();
    game.chrome.set_options(set);
    let times = options.frame_times || set.times;
    let mut drawing = Drawing::new(options.renderer, remembered(), times);
    println!("{}", drawing.begin(&mut game.host));
    game.chrome.put_away(options.no_panels, 0);
    screen.sounds.from(game.host.installation());
    screen.sounds.in_game(true);
    let mut ear = Ear::default();
    let clock = Instant::now();
    let mut pace = SessionClock::new(options.tick_ms.unwrap_or(watch::TICK_MS), false);
    pace.run(set.speed, 0);
    let mut screenshot = options.screenshot.clone();
    let (mut shown, mut drawn, mut buffer) = (0u64, None, Pixels::default());
    let (mut title, mut told) = (String::new(), false);
    let mut edge = Edge::default();
    let mut sea = 0;
    screen.forget();
    let can = player::why_not(game.host.session()).is_none();
    game.chrome.tell_partner(can);
    while screen.is_open()
        && !game.chrome.quitting()
        && options.frames.is_none_or(|frames| shown < frames)
    {
        let size = screen.size();
        game.resize(size.0, size.1);
        let poll = screen.poll(&clock, size);
        game.host.hold(if game.chrome.menu_open() {
            &[]
        } else {
            screen.down()
        });
        edge.look(
            &game.chrome,
            &mut game.host,
            (&poll.pointer, poll.t_ms),
            screen.is_active(),
        );
        let pause = screen.asked().contains(&Act::Pause);
        let state = game.poll(&mut pace, &poll, pause);
        if game.watch.asks_for_it() {
            let handed = places.map(|(shelf, root)| shelf.hand_over(root, &mut game));
            match handed.unwrap_or_else(|| Err("There is no folder for saved games.".into())) {
                Ok(pair) => {
                    println!("taken over as {} {}", pair.name, held(&game.host));
                    if game.watch.stays_beside() {
                        pair.keep_beside(Some(""));
                    }
                    // The bot stops as the watching is let go of.
                    let Shown {
                        chrome,
                        host,
                        watch,
                        ..
                    } = game;
                    drop(watch);
                    let pair = Some(pair);
                    return Ok(Went::To(Hand::Player(Box::new((chrome, host, pair)))));
                }
                Err(why) => game.chrome.announce_news(&why, poll.t_ms),
            }
        }
        settle(
            &screen.asked(),
            (&mut screen.sounds, &mut ear),
            (&mut game.chrome, &mut game.host),
            &mut drawing,
            ((pace.paused(), pace.speed()), &mut kept),
            poll.t_ms,
        );
        game.host.set_corner_room(game.chrome.corner_room());
        let host = &game.host;
        sea = self::sea(screen, host, sea);
        let now = (
            (
                *host.view(),
                size,
                (host.lens(), host.lean()),
                drawing.shown(host),
            ),
            host.projection(),
            (
                host.session().tick(),
                host.motion(),
                (sea, host.light_behind()),
            ),
            host.orders().len(),
            state.clone(),
            game.chrome.shown(),
        );
        if drawn.as_ref() != Some(&now) {
            let began = Instant::now();
            let world = host.frame().map_err(|error| error.to_string())?;
            let world_done = Instant::now();
            let frame = game.chrome.compose(&world, &state);
            buffer = Arc::new(pixels(&frame));
            if let Some(words) = drawing.drawn(&mut game.host, began, world_done, screen.shown()) {
                game.chrome.announce_news(&words, poll.t_ms);
            }
            if let Some(path) = screenshot.take() {
                write_screenshot(&path, &frame)?;
            }
            drawn = Some(now);
        }
        let words = format!("rt3play — watching | {} | {edition}", game.host.status());
        if words != title {
            screen.set_title(&words);
            title = words;
        }
        if game.watch.over() && !told {
            println!("watched to its end: {}", held(&game.host));
            told = true;
            keep_watched(&mut game)?;
        }
        screen.present(&buffer, size)?;
        shown += 1;
    }
    if !told {
        keep_watched(&mut game)?;
    }
    println!("frames {shown} {}", held(&game.host));
    match game.watch.failure() {
        Some(why) => Err(why.to_string()),
        None => Ok(Went::Out(ended(&game.chrome))),
    }
}

fn ended(chrome: &Chrome) -> Ended {
    match chrome.leaves_for_start() {
        true if chrome.leaves_for_the_campaign().is_some() => Ended::ForCampaign,
        true => Ended::ForStart,
        false => Ended::Closed,
    }
}

fn keep_watched(game: &mut Shown) -> Result<(), String> {
    game.watch
        .keep(&mut game.host)
        .map_err(|error| format!("not saved: {error}"))?;
    if let Some(pair) = &game.pair {
        println!("kept as {}", pair.name);
        // The launcher opens a game without a note to see what it is.
        if let Err(error) = pair.note(game.host.session()) {
            eprintln!("rt3play: no note beside the saved game: {error}");
        }
    }
    Ok(())
}

/// Plays a session kept in a checkpoint and log pair.
fn play(options: Options) -> Result<(), String> {
    let (checkpoint, log) = options
        .checkpoint
        .clone()
        .zip(options.log.clone())
        .ok_or("--checkpoint and --log go together")?;
    let how = how(&options)?;
    let root = root_of(&options, how.profile)?;
    in_window(&options.clone(), |screen| {
        wait(screen)?;
        let skin = Rc::new(Skin::of(root.as_deref(), options.boxes));
        let how = within(how, screen);
        let (chrome, host) = prepare(checkpoint, log, root, skin, how)?;
        let pair = None;
        let hand = Hand::Player(Box::new((chrome, host, pair)));
        let ended = go_on(screen, hand, None, &options)?;
        after(screen, options, ended)
    })
}

/// Plays an open session in the window until it is closed or quit, and
/// saves it. A game of the launcher's has its note kept beside its `pair`.
fn play_in(
    screen: &mut Screen,
    (mut chrome, mut host): (Chrome, SessionHost),
    pair: Option<&Pair>,
    shelf: Option<&Shelf>,
    options: &Options,
) -> Result<Went, String> {
    println!(
        "{}",
        if host.models_loaded() {
            "the original's models are drawn"
        } else {
            "declared geometry is drawn (no models were loaded)"
        }
    );
    // The launcher reads a game without a good note by opening it, so a
    // note that cannot be written is no failure of the save.
    let note = |host: &SessionHost| {
        if let Some(Err(error)) = pair.map(|pair| pair.note(host.session())) {
            eprintln!("rt3play: no note beside the saved game: {error}");
        }
    };
    match pair {
        Some(pair) => {
            pair.is_played_by_you(&host);
            pair.tell_hands(&host);
        }
        None => chrome.tell_only_opened(),
    }
    host.read_views(&pair.map(Pair::views).unwrap_or_default());
    let mut views = host.views_text();
    // How a game of the campaign ended stands on its page, once.
    let campaign = pair.filter(|pair| pair.is_of_the_campaign());
    let mut marked = None;
    let mut medal_told = false;
    let mut mark = |host: &SessionHost, resigned: bool| {
        let reached = Mark::of(host.session().outcome());
        let reached = reached.or(resigned.then_some(Mark::Lost));
        let new = reached.filter(|_| marked != reached);
        if let (Some(pair), Some(new)) = (campaign, new) {
            marked = reached;
            if let Err(error) = pair.note_for_the_campaign(host.session(), new) {
                eprintln!("rt3play: {error}");
            }
        }
        reached.is_some()
    };
    let edition = edition::name(host.profile());
    let mut kept = kept_options();
    let set = kept.options();
    chrome.set_options(set);
    let times = options.frame_times || set.times;
    let mut drawing = Drawing::new(options.renderer, remembered(), times);
    println!("{}", drawing.begin(&mut host));
    chrome.put_away(options.no_panels, 0);
    screen.sounds.from(host.installation());
    screen.sounds.in_game(true);
    let mut ear = Ear::default();
    let mut noted = (host.orders().len(), host.kept().clone());
    println!("opened {}", held(&host));
    // What stands open over the world, for a script that plays by the clock: news comes
    // on a day, and no picture says which.
    let mut open = None;

    let clock = Instant::now();
    let mut edge = Edge::default();
    // The player says when a game begins, of a sandbox too, which has no goal.
    let waits = host.goal().is_some() || host.session().sandbox().is_some();
    let mut session_clock = SessionClock::new(options.tick_ms.unwrap_or(500), waits);
    let paused = session_clock.paused();
    session_clock.run(set.speed, 0);
    session_clock.set_paused(paused, 0);
    let mut shown = 0u64;
    let mut screenshot = options.screenshot.clone();
    let mut buffer = Pixels::default();
    chrome.tell_partner(player::why_not(host.session()).is_none());
    // The bot is beside the player again where it was as the game was closed.
    let known = pair.and_then(Pair::beside);
    let mut beside = known.and_then(|known| {
        let kept = Some(known.as_str()).filter(|known| !known.is_empty());
        let bot = Beside::of_the_bot(host.session(), kept).ok()?;
        Some(bot.with_notes(pair.map(|pair| fell::path_beside(&pair.checkpoint))))
    });
    let mut drawn = None;
    let mut sea = 0;
    let mut title = String::new();
    screen.forget();
    while screen.is_open()
        && !chrome.quitting()
        && options.frames.is_none_or(|frames| shown < frames)
    {
        let size = screen.size();
        resize(&mut chrome, &mut host, size);
        let mut poll = screen.poll(&clock, size);
        let mut asked = screen.asked();
        let (typed, timer) = (screen.typed(), &mut session_clock);
        if window::type_in(&mut chrome, &mut host, timer, &mut poll, typed) {
            asked.clear();
            host.hold(&[]);
        } else {
            host.hold(if chrome.menu_open() {
                &[]
            } else {
                screen.down()
            });
        }
        // One poll of the window, as the window tests and the journey test
        // drive it: the controls take their clicks, the world sees what is
        // left, the window's own keys are answered, the clock steps the
        // session, and the chrome is told what the host shows now.
        edge.look(
            &chrome,
            &mut host,
            (&poll.pointer, poll.t_ms),
            screen.is_active(),
        );
        chrome.hold_many(screen.shifted());
        let (routed, state) = window::poll(
            &mut chrome,
            &mut host,
            &mut session_clock,
            &poll,
            &mut |host| buttons(&asked, host),
        );
        match chrome.take_who() {
            Some(Who::Player) => {
                let stopped = beside.take().is_some_and(|one| one.has_stopped());
                if let Some(pair) = pair {
                    pair.keep_beside(None);
                    pair.write_down(&[whose::beside(host.session(), false)], &host);
                }
                chrome.play_together(false);
                host.show_planned(Vec::new(), None);
                // Where the bot stopped by itself that is said already.
                if !stopped {
                    chrome.announce("You play alone", poll.t_ms);
                }
            }
            Some(Who::Together) if beside.is_none() => {
                match Beside::of_the_bot(host.session(), None) {
                    Ok(bot) => {
                        let notes = pair.map(|pair| fell::path_beside(&pair.checkpoint));
                        beside = Some(bot.with_notes(notes));
                        if let Some(pair) = pair {
                            pair.keep_beside(Some(""));
                            pair.write_down(&[whose::beside(host.session(), true)], &host);
                        }
                        chrome.announce("The bot plays along", poll.t_ms);
                    }
                    Err(why) => chrome.announce_news(why, poll.t_ms),
                }
            }
            _ => {}
        }
        if let Some(beside) = &mut beside {
            beside.step(&mut chrome, &mut host, &mut session_clock, poll.t_ms);
            let written = beside.take_written();
            if let Some(pair) = pair.filter(|_| !written.is_empty()) {
                pair.write_down(&written, &host);
            }
            if let Some((pair, known)) = pair.zip(beside.take_kept()) {
                pair.keep_beside(Some(&known));
            }
        }
        let ended = mark(&host, false);
        chrome.tell_campaign(campaign.map(|_| ended));
        if let Some(pair) = campaign.filter(|_| ended && !std::mem::replace(&mut medal_told, true))
        {
            chrome.tell_medal(pair.kept_by_the_campaign(host.session()));
        }
        if chrome.hands_to_the_bot() {
            if let Some((shelf, pair)) = shelf.zip(pair) {
                match shelf.hand_to_the_bot(chrome, host, pair.clone()) {
                    Ok(shown) => {
                        println!("handed to the bot as {} {}", pair.name, held(&shown.host));
                        return Ok(Went::To(Hand::Watcher(Box::new(shown))));
                    }
                    Err(NotHanded(back)) => {
                        let why;
                        (why, chrome, host) = *back;
                        chrome.announce_news(&why, poll.t_ms);
                    }
                }
            }
        }
        let now = (host.orders().len(), host.kept().clone());
        if now != noted {
            note(&host);
            noted = now;
        }
        if let Some(pair) = pair.filter(|_| host.views_text() != views) {
            views = host.views_text();
            pair.keep_views(&views);
        }
        // Draw when something that shows has changed: the view, the
        // projection, the session's tick, the trains between two ticks, the
        // orders, the pointer's rubber band, and what the controls show.
        settle(
            &screen.asked(),
            (&mut screen.sounds, &mut ear),
            (&mut chrome, &mut host),
            &mut drawing,
            ((session_clock.paused(), session_clock.speed()), &mut kept),
            poll.t_ms,
        );
        let chrome_shown = chrome.shown();
        sea = self::sea(screen, &host, sea);
        let shown_state = (
            (
                *host.view(),
                size,
                (host.lens(), host.lean()),
                drawing.shown(&host),
            ),
            host.projection(),
            (
                host.session().tick(),
                host.motion(),
                (sea, host.light_behind()),
            ),
            host.orders().len(),
            host.core().track().draft().cloned(),
            routed.world.pointer.position,
            state.clone(),
            chrome_shown,
        );
        if drawn.as_ref() != Some(&shown_state) {
            host.set_corner_room(chrome.corner_room());
            let began = Instant::now();
            let world = host.frame().map_err(|error| error.to_string())?;
            let world_done = Instant::now();
            let frame = chrome.compose(&world, &state);
            buffer = Arc::new(pixels(&frame));
            if let Some(words) = drawing.drawn(&mut host, began, world_done, screen.shown()) {
                chrome.announce_news(&words, poll.t_ms);
            }
            if let Some(path) = screenshot.take() {
                write_screenshot(&path, &frame)?;
            }
            drawn = Some(shown_state);
        }
        let status = if session_clock.paused() {
            format!("Paused (P to run) | {}", host.status())
        } else {
            host.status()
        };
        let now_open = chrome.open();
        if open.as_ref() != Some(&now_open) {
            let words = now_open.join(", ");
            println!(
                "shows: {}",
                if words.is_empty() { "nothing" } else { &words }
            );
            open = Some(now_open);
        }
        if status != title {
            screen.set_title(&format!("rt3play — {status} | {edition}"));
            title = status;
        }
        screen.present(&buffer, size)?;
        shown += 1;
    }
    host.save().map_err(|error| format!("not saved: {error}"))?;
    note(&host);
    mark(&host, chrome.leaves_for_the_campaign() == Some(true));
    println!("frames {shown} {}", held(&host));
    Ok(Went::Out(ended(&chrome)))
}

/// What the session holds, for the record of a run: a game is opened with
/// what it was closed with (P5, #349).
fn held(host: &SessionHost) -> String {
    let session = host.session();
    let digest: String = session
        .state_digest()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!(
        "tick {} orders {} digest {digest}",
        session.tick(),
        session.orders().len()
    )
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
    use rt3ctl::share::pair_of;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn a_film_is_made_without_the_panels() {
        for args in [
            ["--no-panels", "--film", "a.mp4"],
            ["--film", "a.mp4", "--no-panels"],
        ] {
            let args = ["--checkpoint", "a.json", "--log", "a.jsonl"]
                .into_iter()
                .chain(args);
            let args: Vec<String> = args.map(str::to_string).collect();
            let options = parse(&args).expect("understood").expect("no help");
            assert!(options.no_panels && options.film == Some(PathBuf::from("a.mp4")));
        }
    }

    #[test]
    fn a_film_can_be_of_a_game_of_the_bots() {
        let of = |more: &[&str]| parse(&args(&[&["--film", "a.mp4"], more].concat()));
        let options = of(&["--film-fast", "--bot", "Russia", "--seed", "318"]);
        let options = options.expect("understood").expect("no help");
        assert!(options.film_fast && options.bot.as_deref() == Some("Russia"));
        assert_eq!(options.seed, Some(318));
        assert!(of(&[]).is_err());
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
        assert_eq!(options.tick_ms, Some(250));
        assert!(parse(&args(&["--tick-ms", "0"])).is_err());
    }

    #[test]
    fn a_game_to_watch_is_a_folder_or_a_kept_game() {
        let watch = |list: &[&str]| parse(&args(list)).map(|options| options?.watch);
        assert_eq!(watch(&["--watch", "win"]), Ok(Some(PathBuf::from("win"))));
        assert!(watch(&["--watch"]).is_err());
        assert!(watch(&["--watch", "win", "--demo"]).is_err());
        assert!(watch(&["--watch", "win", "--bot", "Italy"]).is_err());
        assert!(watch(&["--seed", "3"]).is_err());
        let bot = parse(&args(&["--bot", "Italy", "--seed", "3"]));
        let bot = bot.expect("parses").expect("options");
        assert_eq!((bot.bot.as_deref(), bot.seed), (Some("Italy"), Some(3)));
        assert!(watch(&["--watch", "win", "--checkpoint", "c", "--log", "l"]).is_err());
        let pair = |game: &str| pair_of(Path::new(game));
        assert_eq!(
            pair("games/go-west-003.json").1,
            PathBuf::from("games/go-west-003.orders.jsonl")
        );
        assert_eq!(
            pair("win/session.json").1,
            PathBuf::from("win/orders.jsonl")
        );
        let folder = std::env::temp_dir();
        assert_eq!(
            pair_of(&folder),
            (folder.join("session.json"), folder.join("orders.jsonl"))
        );
    }

    #[test]
    fn the_demo_is_asked_for_and_is_no_other_mode() {
        let demo = |list: &[&str]| parse(&args(list)).expect("parses").expect("options").demo;
        assert!(!demo(&[]), "no arguments open the launcher");
        assert!(demo(&["--demo", "--frames", "3"]));
        assert!(parse(&args(&["--demo", "--scenario", "s"])).is_err());
        assert!(parse(&args(&["--demo", "--checkpoint", "c", "--log", "l"])).is_err());
    }

    #[test]
    fn the_window_opens_in_3d_unless_told_otherwise() {
        assert_eq!(
            parse(&args(&[]))
                .expect("parses")
                .expect("options")
                .projection,
            Projection::ThreeD
        );
        assert_eq!(
            parse(&args(&["--2d", "--size", "320x200"]))
                .expect("parses")
                .expect("options")
                .projection,
            Projection::Planar
        );
        // The declared boxes instead of the installation's models.
        let options = parse(&args(&["--boxes", "--checkpoint", "c", "--log", "l"]))
            .expect("parses")
            .expect("options");
        assert!(options.boxes);
        assert!(!parse(&args(&[])).expect("parses").expect("options").boxes);
    }

    #[test]
    fn who_draws_is_said_or_left_open() {
        let of = |list: &[&str]| {
            parse(&args(list)).map(|options| {
                let options = options.expect("options");
                (options.renderer, options.frame_times)
            })
        };
        assert_eq!(of(&[]), Ok((None, false)));
        assert_eq!(of(&["--renderer", "cpu"]), Ok((Some(Renderer::Cpu), false)));
        assert_eq!(
            of(&["--renderer", "auto"]),
            Ok((Some(Renderer::Auto), false))
        );
        let both = of(&["--renderer", "gpu", "--frame-times"]);
        assert_eq!(both, Ok((Some(Renderer::Gpu), true)));
        assert!(of(&["--renderer"]).is_err());
        assert!(of(&["--renderer", "card"]).is_err());
    }

    #[test]
    fn a_session_window_too_small_for_the_controls_is_refused() {
        assert_eq!(
            session_window_size(320, 200),
            Err("--size is at least 640x480 for a session window, got 320x200".to_string())
        );
        assert_eq!(
            session_window_size(480, 320),
            Err("--size is at least 640x480 for a session window, got 480x320".to_string())
        );
        assert_eq!(
            session_window_size(800, 200),
            Err("--size is at least 640x480 for a session window, got 800x200".to_string())
        );
        assert_eq!(session_window_size(640, 480), Ok((640, 480)));
        assert_eq!(session_window_size(800, 600), Ok((800, 600)));
    }

    #[test]
    fn the_window_scale_is_a_whole_power_of_two_up_to_32() {
        let scale = |list: &[&str]| {
            let options = parse(&args(list)).expect("parses").expect("options");
            options.scale
        };
        assert!(matches!(scale(&[]), Scale::X1));
        assert!(matches!(scale(&["--scale", "1"]), Scale::X1));
        assert!(matches!(scale(&["--scale", "2"]), Scale::X2));
        assert!(matches!(scale(&["--scale", "4"]), Scale::X4));
        assert!(matches!(scale(&["--scale", "8"]), Scale::X8));
        assert!(matches!(scale(&["--scale", "16"]), Scale::X16));
        assert!(matches!(scale(&["--scale", "32"]), Scale::X32));
        for refused in ["0", "3", "64", "x2", "1.5"] {
            assert!(
                parse(&args(&["--scale", refused])).is_err(),
                "{refused} is refused"
            );
        }
        assert!(parse(&args(&["--scale"])).is_err());
    }

    #[test]
    fn figures_are_typed_in_their_order_and_taken_back() {
        let keys = [Key::Key4, Key::A, Key::NumPad8, Key::Backspace, Key::Key0];
        assert_eq!(typed(&keys), [Some(4), Some(8), None, Some(0)]);
    }
}
