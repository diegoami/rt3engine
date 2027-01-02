//! The interrupted journey of *Go West!* (P5, #349): from the launcher, with
//! the mouse alone, the game is quit before the train is bought, continued by
//! another process, and quit and continued once more after its medal. It is
//! played as a game with costs and as a sandbox.
//!
//! The test plays it in process and keeps a plan: every click, what the
//! window's title then says, and the picture the window then shows. With
//! `RT3_REHEARSAL` naming a directory the plans are written there, for
//! `tools/windows-smoke.ps1` and `tools/x11-journey.py` to replay in the real
//! program. The pictures show the installation's art: keep them private.
//! It skips itself without `RT3_HOME`.

mod common;
use client_core::Tool;
use common::*;
use engine::money::Deal;
use engine::services::Serves;
use engine::session::Outcome;
use rt3play::chrome::{Control, List, MenuDo, MenuPage, Rect};
use rt3play::clock::Speed;
use rt3play::drawing::Renderer;
use rt3play::launch::{Launcher, Play, Shelf, Started, Target};
use rt3play::options::Options;
use rt3play::railway::BankPage;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// What a process held when it opened a game and when it closed it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
    orders: usize,
    outcome: String,
    tick: u64,
    digest: [u8; 32],
}

impl Held {
    fn of(window: &Window) -> Held {
        let session = window.host.session();
        Held {
            orders: session.orders().len(),
            outcome: session.outcome().describe(),
            tick: session.tick(),
            digest: session.state_digest(),
        }
    }
}

/// What must have been seen of an interruption before the purchase: a
/// process closed the game with three orders and no outcome, the next one
/// opened exactly that, and only then were the train and its route ordered.
fn interrupted_before_the_purchase(runs: &[(Held, Held)]) -> Result<(), String> {
    let at = runs
        .windows(2)
        .find(|pair| pair[0].1.orders == 3 && pair[1].1.orders > 4)
        .ok_or("no process was closed with three orders and followed by the purchase")?;
    let (closed, opened) = (&at[0].1, &at[1].0);
    if closed.outcome != Outcome::Pending.describe() {
        return Err(format!("the outcome was {} already", closed.outcome));
    }
    if closed != opened {
        return Err(format!("closed with {closed:?} and opened with {opened:?}"));
    }
    Ok(())
}

#[test]
fn a_restart_after_the_medal_is_no_interruption_before_the_purchase() {
    let held = |orders, outcome: &str, digest| Held {
        orders,
        outcome: outcome.to_string(),
        tick: 0,
        digest: [digest; 32],
    };
    let gold = "gold in January 1840";
    // The Windows proof of #315: one process to the medal, and a reload.
    let old = [
        (held(0, "pending", 0), held(5, gold, 5)),
        (held(5, gold, 5), held(5, gold, 5)),
    ];
    assert!(interrupted_before_the_purchase(&old).is_err());
    let good = [
        (held(0, "pending", 0), held(3, "pending", 3)),
        (held(3, "pending", 3), held(5, gold, 5)),
    ];
    assert_eq!(interrupted_before_the_purchase(&good), Ok(()));
    let mut other = good.clone();
    other[1].0.digest = [4; 32];
    assert!(interrupted_before_the_purchase(&other).is_err());
    let mut decided = good;
    decided[0].1.outcome = gold.to_string();
    decided[1].0.outcome = gold.to_string();
    assert!(interrupted_before_the_purchase(&decided).is_err());
}

/// The kinds of journey, as `tools/journey_proof.py` names them.
const GO_WEST: &str = "go-west";
const OPENING_YEARS: &str = "opening-years";
const START_SCREEN: &str = "start-screen";

/// The plan's one line per step, and where its pictures go.
struct Plan {
    dir: Option<PathBuf>,
    /// What the journey is, and so what a record of it must show.
    kind: &'static str,
    /// The size of the window in the plan, and of a frame pixel on screen.
    size: (u32, u32),
    steps: String,
    count: usize,
    /// Who draws the world, in the program's words; empty for the processor.
    drawn: String,
    /// What the player set in an earlier process, as the program keeps it beside the games.
    options: Options,
}

impl Plan {
    /// The first directory the steps' pictures are kept in, when asked for.
    fn new(kind: &'static str, name: &str, size: (u32, u32)) -> Plan {
        let dir = std::env::var_os("RT3_REHEARSAL").map(|dir| Path::new(&dir).join(name));
        if let Some(dir) = &dir {
            std::fs::create_dir_all(dir).expect("the plan's directory");
        }
        Plan {
            dir,
            kind,
            size,
            steps: String::new(),
            count: 0,
            drawn: String::new(),
            options: Options::default(),
        }
    }

    /// A step: `more` is what else the step asks of the window, as JSON
    /// members with a leading comma. `frame` is what it must then show.
    fn step(&mut self, part: &str, name: &str, more: &str, frame: Option<&raster2d::Frame>) {
        self.count += 1;
        let mut shown = String::new();
        if let (Some(dir), Some(frame)) = (&self.dir, frame) {
            let file = format!("{:02}-{name}.png", self.count);
            std::fs::write(dir.join(&file), raster2d::png(frame)).expect("written");
            shown = format!(", \"frame\": \"{file}\"");
        }
        let comma = if self.steps.is_empty() { "" } else { ",\n" };
        write!(
            self.steps,
            "{comma}    {{\"part\": \"{part}\", \"name\": \"{name}\"{more}{shown}}}"
        )
        .expect("a string");
    }

    fn write(&self) {
        let Some(dir) = &self.dir else { return };
        let (w, h) = self.size;
        let text = format!(
            "{{\n  \"kind\": \"{}\",\n  \"drawn\": {:?},\n  \"size\": \"{w}x{h}\",\n  \"steps\": [\n{}\n  ]\n}}\n",
            self.kind, self.drawn, self.steps
        );
        std::fs::write(dir.join("plan.json"), text).expect("written");
    }
}

/// A process: the launcher, then the game it opened.
struct Process<'a> {
    window: Window,
    plan: &'a mut Plan,
    part: &'static str,
    t_ms: u64,
    /// Round all that stood in the world's corner so far: it fades by the clock on the wall.
    corner: Option<Rect>,
}

impl<'a> Process<'a> {
    /// Starts the program again and opens a game from the launcher.
    fn start(
        plan: &'a mut Plan,
        saves: &Path,
        home: &Path,
        part: &'static str,
        target: Target,
    ) -> Process<'a> {
        Process::started(plan, saves, home, part, &[], target)
    }

    /// The same, after clicks that stay in the launcher.
    fn started(
        plan: &'a mut Plan,
        saves: &Path,
        home: &Path,
        part: &'static str,
        first: &[(&str, Target)],
        target: Target,
    ) -> Process<'a> {
        let (width, height) = plan.size;
        let shelf = Shelf::new(saves.to_path_buf(), saves.display().to_string());
        let skin = std::rc::Rc::new(rt3play::skin::Skin::load(home).expect("the art"));
        let mut launcher =
            Launcher::new((width, height), skin, Some(shelf), Ok(home.to_path_buf()));
        // As the program does when it starts: another scenario has a row more.
        launcher.offer_the_last();
        let press = |launcher: &mut Launcher, target: Target| {
            let (x, y) = launcher
                .rect_of(target)
                .unwrap_or_else(|| panic!("{target:?} is shown"))
                .centre();
            let at = (x as f32, y as f32);
            // The pointer rests there, on what the click brought.
            for down in [false, true, false, false] {
                launcher.route(&pointer(Some(at), down, 0.0, 0));
            }
            at
        };
        for (name, target) in first {
            let at = press(&mut launcher, *target);
            let more = format!(", \"x\": {}, \"y\": {}, \"launcher\": true", at.0, at.1);
            plan.step(part, name, &more, Some(&launcher.draw()));
        }
        let at = press(&mut launcher, target);
        let Started {
            mut chrome,
            mut host,
            ..
        } = launcher
            .open(Play {
                width,
                height,
                projection: rt3play::Projection::ThreeD,
                boxes: false,
                profile: Default::default(),
            })
            .unwrap_or_else(|| panic!("{target:?} opens: {:?}", launcher.words()));
        // Whoever draws the real window: a graphics card has another camera, and so other
        // pixels for a click into the world.
        if let Some(name) = std::env::var_os("RT3_REHEARSAL_RENDERER") {
            let renderer = name.to_str().map(str::parse::<Renderer>);
            let renderer = renderer.expect("a name").expect("one who draws");
            plan.drawn = renderer.draw(&mut host);
        }
        chrome.set_options(plan.options);
        let window = Window {
            chrome,
            host,
            clock: rt3play::clock::SessionClock::new(500, true),
        };
        let mut process = Process {
            window,
            plan,
            part,
            t_ms: 0,
            corner: None,
        };
        let name = format!("{target:?}").to_lowercase();
        process.window.poll(&pointer(Some(at), false, 0.0, 1));
        process.record(&name, at, "", true);
        process
    }

    /// Records a click that was made at `at`, and what it left.
    fn record(&mut self, name: &str, at: (f32, f32), more: &str, shown: bool) {
        let frame = (shown && self.plan.dir.is_some()).then(|| self.window.frame());
        // Where the world is seen: a graphics card draws it in other pixels than the
        // processor, which drew the picture.
        let v = self.window.chrome.viewport();
        let mut more = match &frame {
            Some(_) => format!("{more}, \"world\": [{}, {}, {}, {}]", v.x, v.y, v.w, v.h),
            None => more.to_string(),
        };
        for one in self.window.chrome.corner_rects() {
            let all = self.corner.unwrap_or(one);
            let (x, y) = (all.x.min(one.x), all.y.min(one.y));
            self.corner = Some(Rect {
                x,
                y,
                w: all.right().max(one.right()) - x,
                h: all.bottom().max(one.bottom()) - y,
            });
        }
        if let (Some(_), Some(all)) = (&frame, self.corner) {
            let box_of = [all.x, all.y, all.w, all.h];
            more += &format!(", \"fades\": {box_of:?}");
        }
        let held = Held::of(&self.window);
        let sheets = wander::sheets(&self.window.chrome);
        assert!(sheets.len() < 2, "{name}: on each other: {sheets:?}");
        let open = self.window.chrome.open();
        let more = format!(", \"open\": {open:?}{more}");
        let more = format!(
            ", \"x\": {}, \"y\": {}, \"orders\": {}, \"outcome\": \"{}\"{more}",
            at.0, at.1, held.orders, held.outcome
        );
        self.plan.step(self.part, name, &more, frame.as_ref());
    }

    /// Clicks a pixel of the window.
    fn click(&mut self, name: &str, at: (f32, f32)) {
        self.t_ms += 1_000;
        self.window.click(at, self.t_ms);
        // What the click brought under the resting pointer lights up at the
        // next poll, and may move what is under it once more. It rests there as long as the
        // real one does, and is told what it is on.
        for later in [80, 120, 600] {
            let resting = pointer(Some(at), false, 0.0, self.t_ms + later);
            self.window.poll(&resting);
        }
        let paused = self.window.clock.paused();
        // Words that stand for a moment are gone sooner or later in the real program:
        // the picture is of the window after them.
        let mut more = "";
        if self.plan.kind != GO_WEST && paused && self.window.chrome.banner().is_some() {
            self.t_ms += 2_000;
            self.window.poll(&pointer(Some(at), false, 0.0, self.t_ms));
            assert_eq!(self.window.chrome.banner(), None, "{name}");
            more = ", \"rest\": 2";
        }
        self.record(name, at, more, paused);
    }

    fn control(&mut self, name: &str, control: Control) {
        let (x, y) = self
            .window
            .chrome
            .rect_of(control)
            .unwrap_or_else(|| panic!("{name}: {control:?} is shown"))
            .centre();
        self.click(name, (x as f32, y as f32));
    }

    /// A control of the file menu, which is opened first.
    fn file(&mut self, name: &str, control: Control) {
        if !self.window.chrome.file_open() {
            self.control("file", Control::File);
        }
        self.control(name, control);
    }

    /// A station for a town, by one click in the view as it stands.
    fn station(&mut self, name: &str, town: [f64; 2]) {
        let before = self.window.host.orders().len();
        let at = site(&self.window, town, true);
        self.click(name, at);
        assert_eq!(self.window.host.orders().len(), before + 1, "{name}");
    }

    /// Lets the clock run until `done`, and records what the window must
    /// then have come to: the title's date, and that the world has moved.
    fn run(&mut self, name: &str, done: impl Fn(&Window) -> bool) {
        while !done(&self.window) {
            self.t_ms += 400;
            settle(&mut self.window, self.t_ms);
            assert!(!self.window.host.session().finished(), "{name}: in time");
        }
        let date = self.window.host.session().date().expect("a date");
        let v = self.window.chrome.viewport();
        let more = format!(
            ", \"until\": {}, \"moves\": [{}, {}, {}, {}]",
            date.year * 12 + u32::from(date.month),
            v.x,
            v.y,
            v.w,
            v.h
        );
        self.plan.step(self.part, name, &more, None);
    }

    /// Quits by the file menu, which saves.
    fn quit(mut self) -> Held {
        self.file("quit", Control::Quit);
        assert!(self.window.chrome.quitting());
        self.window.host.save().expect("kept");
        Held::of(&self.window)
    }

    fn held(&self) -> Held {
        Held::of(&self.window)
    }

    fn stops(&self) -> Vec<usize> {
        let railway = self.window.host.railway();
        let joined = railway.stations.iter().filter(|station| station.joined);
        joined.map(|station| station.id).collect()
    }
}

/// The window pixel nearest a town, in the view as it is, where a station
/// would be accepted, or refused.
fn site(window: &Window, near: [f64; 2], legal: bool) -> (f32, f32) {
    use rt3play::Ground;
    let v = window.chrome.viewport();
    let ground = window.host.ground().expect("ground");
    (20..v.h - 80)
        .step_by(6)
        .flat_map(|y| (200..v.w - 200).step_by(6).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let at = ground.world(x as f64, y as f64)?;
            let session = window.host.session();
            let accepted = session.check_trackside_station(at, 0.0).is_ok();
            let away = engine::track::distance(at, near);
            (accepted == legal).then_some((away, ((x + v.x) as f32, (y + v.y) as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a site in view")
        .1
}

/// Plays the journey, and returns what each process opened and closed with.
fn journey(size: (u32, u32), costs: bool) -> Option<Vec<(Held, Held)>> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from)?;
    let kind = if costs { "costs" } else { "sandbox" };
    let name = format!("{kind}-{}x{}", size.0, size.1);
    let dir = std::env::temp_dir().join(format!("rt3play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut plan = Plan::new(GO_WEST, &name, size);
    let mut runs = Vec::new();

    // The first process: two stations and the line between them.
    let new = if costs { Target::New } else { Target::Sandbox };
    let mut game = Process::start(&mut plan, &dir, &home, "build", new);
    let opened = game.held();
    assert_eq!(opened.orders, 0);
    assert!(game.window.chrome.briefing_open() && game.window.clock.paused());
    game.control("start", Control::Start);
    game.control("station-tool", Control::Tool(Tool::Station));
    game.control("boston", Control::Focus(0));
    let towns: Vec<[f64; 2]> = game
        .window
        .host
        .objective_towns()
        .iter()
        .map(|town| town.at)
        .collect();
    // A flexible station would find itself a place on the shore.
    game.control("locked", Control::Flexible(false));
    let water = site(&game.window, towns[0], false);
    game.click("refused-site", water);
    assert_eq!(game.held(), opened, "a refused site changes nothing");
    assert!(game.window.chrome.pointer_note_rect().is_some());
    game.station("boston-station", towns[0]);
    // With costs the whole line is out of reach: a near town comes first.
    let second = if costs {
        let places = game.window.host.session().places();
        let lowell = places.iter().find(|p| p.name == "Lowell").expect("a town");
        let at = lowell.at;
        let (x, y) = game.window.chrome.overview_pixel(at).expect("on the radar");
        game.click("lowell", (x as f32, y as f32));
        at
    } else {
        game.control("buffalo", Control::Focus(1));
        towns[1]
    };
    game.station("second-station", second);
    game.control("track-tool", Control::Tool(Tool::Track));
    game.control("route", Control::Route);
    assert_eq!(game.held().orders, 3, "{:?}", game.window.host.notice());
    game.file("save", Control::Save);
    let closed = game.quit();
    runs.push((opened, closed));

    // The second: the same railway, and only now the train.
    let mut game = Process::start(&mut plan, &dir, &home, "buy", Target::Continue);
    let opened = game.held();
    assert_eq!(opened, runs[0].1, "what was closed is what is opened");
    assert!(game.window.clock.paused());
    game.control("train-tool", Control::Tool(Tool::Train));
    game.control("buy-train", Control::Buy);
    let stops = game.stops();
    game.control("one-stop", Control::AddStop(stops[0]));
    game.control("refused-dispatch", Control::Dispatch);
    assert_eq!(game.held().orders, 4, "one stop is no route");
    game.control("second-stop", Control::AddStop(stops[1]));
    game.control("dispatch", Control::Dispatch);
    assert_eq!(game.held().orders, 5);
    assert_eq!(game.held().outcome, "pending");
    game.control("trains", Control::List(List::Trains));
    game.control("follow", Control::Follow);
    let start = game.window.host.train_at().expect("the train");
    let next = |window: &Window| {
        let route = window.host.railway().route;
        route.iter().position(|stop| stop.current)
    };
    let stop = next(&game.window);
    if costs {
        game.control("very-fast", Control::Speed(Speed::VeryFast));
        game.run("first-trip", |window| next(window) != stop);
        // The first line earns what the rest of the railway costs.
        game.run("earn", |window| {
            window.host.session().player().cash > 3_300_000.0
        });
        game.control("pause", Control::Clock { paused: true });
        game.control("station-tool", Control::Tool(Tool::Station));
        game.control("buffalo", Control::Focus(1));
        game.station("buffalo-station", towns[1]);
        game.control("track-tool", Control::Tool(Tool::Track));
        game.control("route", Control::Route);
        assert_eq!(game.held().orders, 7, "{:?}", game.window.host.notice());
        game.control("train-tool", Control::Tool(Tool::Train));
        let stops = game.stops();
        game.control("first-stop", Control::AddStop(stops[0]));
        game.control("last-stop", Control::AddStop(stops[2]));
        game.control("dispatch", Control::Dispatch);
        assert_eq!(game.held().orders, 8);
        // The medal is judged as the month ends.
        game.control("run", Control::Clock { paused: false });
        game.run("medal", |window| window.chrome.result_open());
        assert!(game.held().outcome.starts_with("gold in "));
        game.control("continue", Control::Continue);
        game.control("pause", Control::Clock { paused: true });
    } else {
        game.control("run", Control::Clock { paused: false });
        game.run("moving", |window| {
            let now = window.host.train_at().expect("the train");
            engine::track::distance(start, now) > 100.0
        });
        game.run("medal", |window| window.chrome.result_open());
        assert_eq!(game.held().outcome, "gold in January 1840");
        game.control("continue", Control::Continue);
        game.control("very-fast", Control::Speed(Speed::VeryFast));
        game.run("first-trip", |window| next(window) != stop);
        game.control("pause", Control::Clock { paused: true });
    }
    let route = game.window.host.railway().route;
    let closed = game.quit();
    runs.push((opened, closed));

    // The third: the active route, the tick and the result are back.
    let game = Process::start(&mut plan, &dir, &home, "return", Target::Continue);
    let opened = game.held();
    assert_eq!(opened, runs[1].1);
    assert_eq!(game.window.host.railway().route, route);
    let closed = game.quit();
    assert_eq!(closed, opened, "looking changes nothing");
    runs.push((opened, closed));
    plan.write();
    let _ = std::fs::remove_dir_all(&dir);
    Some(runs)
}

#[test]
fn a_game_with_costs_is_interrupted_before_the_purchase_and_won() {
    let Some(runs) = journey((800, 600), true) else {
        eprintln!("RT3_HOME unset; skipping the rehearsal with costs");
        return;
    };
    assert_eq!(interrupted_before_the_purchase(&runs), Ok(()));
    assert!(runs[2].1.outcome.starts_with("gold in "));
}

#[test]
fn a_sandbox_is_interrupted_before_the_purchase_and_won() {
    let Some(runs) = journey((1280, 960), false) else {
        eprintln!("RT3_HOME unset; skipping the rehearsal of a sandbox");
        return;
    };
    assert_eq!(interrupted_before_the_purchase(&runs), Ok(()));
    assert_eq!(runs[1].1.orders, 5);
    assert_eq!(runs[2].1.outcome, "gold in January 1840");
}

/// The smallest window the release promises, for the journey on a real desktop
/// (`tools/windows-play.ps1`).
#[test]
fn a_sandbox_is_won_in_the_smallest_window() {
    let Some(runs) = journey((640, 480), false) else {
        eprintln!("RT3_HOME unset; skipping the rehearsal in the smallest window");
        return;
    };
    assert_eq!(interrupted_before_the_purchase(&runs), Ok(()));
    assert_eq!(runs[2].1.outcome, "gold in January 1840");
}

/// The start screen without an installation: what the real program can be asked with the
/// system's pointer on a machine that has no game, as the project's own checks do on Windows.
#[test]
fn the_start_screen_is_clicked_through_without_an_installation() {
    for size in [(640, 480), (800, 600), (1280, 720)] {
        let name = format!("start-{}x{}", size.0, size.1);
        let dir = std::env::temp_dir().join(format!("rt3play-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // The screen names the folder of the saves, as it was given.
        let shelf = Shelf::new(dir.clone(), "saves".to_string());
        let mut screen = Launcher::start(size, Some(shelf), Default::default(), false);
        let mut plan = Plan::new(START_SCREEN, &name, size);
        for (name, target) in [
            ("graphics", Target::Drawing),
            ("graphics-again", Target::Drawing),
            ("version", Target::Edition),
            ("version-again", Target::Edition),
            ("quit", Target::Quit),
        ] {
            let (x, y) = screen.rect_of(target).expect("it is shown").centre();
            let at = (x as f32, y as f32);
            let before = screen.draw();
            for down in [false, true, false] {
                screen.route(&pointer(Some(at), down, 0.0, 0));
            }
            if screen.opening().is_some() {
                // Another version is looked for while its words stand.
                let play = Play {
                    width: size.0,
                    height: size.1,
                    projection: rt3play::Projection::ThreeD,
                    boxes: false,
                    profile: Default::default(),
                };
                assert!(screen.open(play).is_none());
                screen.route(&pointer(Some(at), false, 0.0, 0));
            }
            let more = format!(", \"x\": {}, \"y\": {}, \"launcher\": true", at.0, at.1);
            let after = screen.draw();
            let quits = target == Target::Quit;
            assert!(quits || after.rgba != before.rgba, "{name} does something");
            assert_eq!(screen.quitting(), quits);
            plan.step("start", name, &more, (!quits).then_some(&after));
        }
        plan.write();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The kind of news on the open sheet, by what the program says of it.
fn news_kind(window: &Window) -> Option<String> {
    let open = window.chrome.open();
    let news = open.iter().find_map(|words| words.strip_prefix("news "))?;
    news.split_once(": ").map(|(_, kind)| kind.to_string())
}

/// What the clock is run for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    /// The end of a month, counted from the year 0.
    Month(u32),
    /// The map's question, which must come by then.
    Question(u32),
}

impl Process<'_> {
    /// Runs the clock, and reads what the map says meanwhile: a sheet that comes is
    /// closed at `close`, on whatever day it comes. The plan has that pixel and no day,
    /// for the clock of the real program is the machine's.
    /// Returns the kinds of news that were read.
    fn play_on(&mut self, name: &str, what: For, close: (f32, f32), moves: Rect) -> Vec<String> {
        let (until, asks) = match what {
            For::Month(month) => (month, false),
            For::Question(month) => (month, true),
        };
        let part = |frame: &raster2d::Frame| -> Vec<[u8; 3]> {
            let rows = moves.y..moves.bottom();
            rows.flat_map(|y| (moves.x..moves.right()).map(move |x| (x as u32, y as u32)))
                .map(|(x, y)| frame.pixel(x, y))
                .collect()
        };
        settle(&mut self.window, self.t_ms);
        let before = part(&self.window.frame());
        let (mut moved, mut polls) = (false, 0);
        let mut told = Vec::new();
        loop {
            self.t_ms += 100;
            settle(&mut self.window, self.t_ms);
            let date = self.window.host.session().date().expect("a date");
            let month = date.year * 12 + u32::from(date.month);
            let new = self.window.chrome.novelty_rect();
            assert_eq!(new, None, "{name}: the plan has no click for it");
            match news_kind(&self.window).as_deref() {
                Some("question") => {
                    assert!(asks, "{name}: nothing is asked before {until}, at {month}");
                    break;
                }
                Some(kind) => {
                    told.push(kind.to_string());
                    let (x, y) = rect_of(&self.window.chrome, Control::CloseNews).centre();
                    assert_eq!((x as f32, y as f32), close, "every sheet closes there");
                    self.window.click(close, self.t_ms + 10);
                    continue;
                }
                None => {}
            }
            assert!(month <= until, "{name}: not by {until}");
            if month == until && !asks {
                break;
            }
            polls += 1;
            if !moved && polls % 8 == 0 {
                moved = part(&self.window.frame()) != before;
            }
        }
        assert!(moved, "{name}: the train is seen to move");
        // The window's date is past the month before, or stands at the question's.
        let (until, kind) = if asks {
            (until, ", \"wait\": \"question\"")
        } else {
            (until - 1, "")
        };
        let more = format!(
            ", \"until\": {until}{kind}, \"read\": [{}, {}], \"moves\": [{}, {}, {}, {}]",
            close.0, close.1, moves.x, moves.y, moves.w, moves.h
        );
        self.plan.step(self.part, name, &more, None);
        told
    }

    /// Pauses the clock. In the real program news may come first, which is then read.
    fn pause(&mut self, close: (f32, f32)) {
        let (x, y) = rect_of(&self.window.chrome, Control::Clock { paused: true }).centre();
        let at = (x as f32, y as f32);
        self.t_ms += 1_000;
        self.window.click(at, self.t_ms);
        assert!(self.window.clock.paused() && news_kind(&self.window).is_none());
        let more = format!(", \"pauses\": true, \"read\": [{}, {}]", close.0, close.1);
        self.record("pause", at, &more, false);
    }

    fn open(&self) -> Vec<String> {
        self.window.chrome.open()
    }

    /// The names of the orders given from the nth on.
    fn orders_from(&self, nth: usize) -> Vec<String> {
        let orders = self.window.host.session().orders()[nth..].iter();
        let name = |words: String| words.split(' ').next().unwrap_or_default().to_string();
        orders.map(|one| name(one.order.canonical())).collect()
    }
}

/// The opening years of *Eastern Canada* with costs, as a new player would play them:
/// money is borrowed, two towns are joined, which the papers tell; after a restart a
/// locomotive is chosen, sent with goods alone, and a year run; the books are
/// read and a farm is bought. The next New Year the map asks its question; the game is
/// closed at it, opened at it and answered. Three years later the papers write of a war,
/// while the clock runs; they are read, and the game is opened once more.
fn canada() -> Option<Vec<(Held, Held)>> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from)?;
    let name = "canada-costs-800x600";
    let dir = std::env::temp_dir().join(format!("rt3play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut plan = Plan::new(OPENING_YEARS, name, (800, 600));
    let mut runs = Vec::new();

    // The first process: a loan, two stations and the line between them.
    let other = [
        ("scenarios", Target::Another),
        ("other-scenario", Target::Offer(1)),
    ];
    let mut game = Process::started(&mut plan, &dir, &home, "build", &other, Target::New);
    let opened = game.held();
    assert_eq!((opened.orders, opened.tick), (0, 0));
    assert_eq!(game.open(), ["briefing"]);
    game.control("start", Control::Start);
    // First the player is told of the railway they take over (#420).
    assert_eq!(news_kind(&game.window).as_deref(), Some("newspaper"));
    let first = game.window.chrome.news_words().join(" ");
    assert!(first.contains("18 miles of track"), "{first}");
    // Where every paper is closed.
    let (x, y) = rect_of(&game.window.chrome, Control::CloseNews).centre();
    let close = (x as f32, y as f32);
    game.control("read-what-is-taken-over", Control::CloseNews);
    assert!(game.open().is_empty(), "{:?}", game.open());
    // A plan knows no day on which something new comes, and one pixel to close what does: the
    // player wants no window that opens by itself but the papers.
    game.file("settings", Control::Settings);
    for (name, act) in [
        ("options", MenuDo::Show(MenuPage::Options)),
        ("windows", MenuDo::Show(MenuPage::Windows)),
        ("the-ledger-stays-shut", MenuDo::YearlyLedger),
        ("no-window-for-a-locomotive", MenuDo::NewEngines),
        ("none-for-industry", MenuDo::NewIndustry),
        ("none-for-its-ways", MenuDo::NewRecipes),
        ("none-for-a-record", MenuDo::Records),
        ("to-the-menu", MenuDo::Show(MenuPage::Main)),
        ("go-on", MenuDo::GoOn),
    ] {
        game.control(name, Control::Menu(act));
    }
    game.plan.options = game.window.chrome.options();
    assert!(!game.plan.options.new_engines && !game.plan.options.yearly_ledger);
    assert!(game.open().is_empty(), "{:?}", game.open());
    game.control("money", Control::Bank(BankPage::Company));
    game.control("bonds", Control::TurnTo(BankPage::Bonds));
    game.control("ask-for-a-loan", Control::AskDeal(Deal::IssueBond));
    assert_eq!(game.open(), ["bonds", "question of money"]);
    let lines = game.window.host.railway().deal.expect("asked").lines;
    // The company is as young as the game, whatever the map says (`money` 4). The original
    // says the same of this very loan: 11 %, due in 1923, $1,395K in cash and credit CC, the
    // third of ten.
    assert!(lines[2].contains("credit goes from 6 to 3"), "{lines:?}");
    game.control("borrow", Control::MakeDeal);
    game.control("close-the-bank", Control::CloseBank);
    game.control("station-tool", Control::Tool(Tool::Station));
    let towns = game.window.host.objective_towns();
    let names: Vec<&str> = towns.iter().map(|town| town.name.as_str()).collect();
    assert_eq!(names, ["Montreal", "Ottawa"]);
    game.control("montreal", Control::Focus(0));
    game.station("montreal-station", towns[0].at);
    let refused = game.window.chrome.pointer_note_rect();
    assert_eq!(refused, None, "nothing is wrong with a station just built");
    game.control("ottawa", Control::Focus(1));
    game.station("ottawa-station", towns[1].at);
    game.control("track-tool", Control::Tool(Tool::Track));
    game.control("route", Control::Route);
    // The papers tell of it when the clock runs: it can still be taken back (#576).
    assert!(game.open().is_empty());
    let station = "build-trackside-station";
    assert_eq!(
        game.orders_from(0),
        ["issue-bond", station, station, "build-track-path"]
    );
    game.file("save", Control::Save);
    let closed = game.quit();
    runs.push((opened, closed));

    // The second: a locomotive that is not the one offered first, its cargo, a year.
    let mut game = Process::start(&mut plan, &dir, &home, "play", Target::Continue);
    let opened = game.held();
    assert_eq!(opened, runs[0].1, "what was closed is what is opened");
    game.control("train-tool", Control::Tool(Tool::Train));
    let engines = game.window.host.railway().engines;
    let duke = engines.iter().position(|one| one.name.starts_with("Duke"));
    let duke = duke.expect("on sale in 1893");
    assert!(!engines[duke].chosen, "another is offered first");
    game.control("locomotive", Control::Engine(duke));
    game.control("buy-train", Control::Buy);
    let stops = game.stops();
    // The route goes to the station that stood at Montreal.
    assert_eq!(stops.len(), 2);
    game.control("first-stop", Control::AddStop(stops[0]));
    game.control("second-stop", Control::AddStop(stops[1]));
    game.control("cargo", Control::Cargo);
    // Goods. With passengers and mail alone, as until `opening` 2, the line does not pay what
    // the loan costs here, and the shareholders dismiss the player in December 1897.
    game.control("goods", Control::TakeGoods);
    game.control("close-the-cargo", Control::LeaveCargo);
    let (x, y) = rect_of(&game.window.chrome, Control::Dispatch).centre();
    let over = pointer(Some((x as f32, y as f32)), false, 0.0, game.t_ms + 500);
    game.window.poll(&over);
    let state = game.window.host.chrome_state(true);
    let help = game.window.chrome.help_title(&state);
    assert_eq!(help, "Dispatch", "the original's button there buys");
    game.control("dispatch", Control::Dispatch);
    assert_eq!(game.held().tick, 0);
    let state = game.window.host.chrome_state(true);
    assert!(state.guide.next.contains("start the clock"), "{state:?}");
    // Two towers and a shed on the line, each where the button takes the view.
    game.control("station-tool", Control::Tool(Tool::Station));
    for (name, serves) in [
        ("tower", Serves::Tower),
        ("second-tower", Serves::Tower),
        ("shed", Serves::Shed),
    ] {
        game.control(name, Control::Serve(serves));
        let train = game.window.host.session().trains()[0].id;
        let wanted = game.window.host.session().next_service(train, serves);
        let at = pixel_in(&game.window, wanted.expect("one is asked for").0.at);
        game.click(&format!("{name}-on-the-line"), at);
        assert_eq!(game.window.host.tool_panel().notice, None, "it is built");
    }
    // What moves is the train's mark on the small map: between two looks the train can
    // pass through a part of the view and be gone.
    game.control("montreal", Control::Focus(0));
    let moves = game.window.chrome.overview_rect().expect("the small map");
    game.control("very-fast", Control::Speed(Speed::VeryFast));
    game.play_on("a-year", For::Month(1894 * 12 + 1), close, moves);
    game.pause(close);
    let (orders, tick) = (game.held().orders, game.held().tick);
    assert_eq!(orders, 10);
    assert!(tick >= 12 * 30, "a year has passed");
    let next = game.window.host.guide().next;
    assert!(next.contains("Quebec") && next.contains('$'), "{next}");
    game.control("money", Control::Bank(BankPage::Company));
    let (shown, all) = game.window.chrome.bank_rows();
    assert_eq!((shown, all), (9, 9), "with what last year earned");
    game.control("ledger", Control::Ledger);
    assert_eq!(game.open(), ["ledger"]);
    game.control("close-the-ledger", Control::LeaveCargo);

    // What is for sale is found in its list: a farm or a mine the company can pay, the
    // first of them, which earned most for its price.
    game.control("close-the-pane", Control::Tool(Tool::Select));
    game.control("for-sale", Control::List(List::Industry));
    let first = game.window.host.railway().for_sale[0].clone();
    game.control("look-at-the-first", Control::Works(first.works));
    assert_eq!(game.open(), ["industry"]);
    let works = game.window.host.railway().works.expect("it is looked at");
    assert!(first.name.starts_with(&works.title), "{first:?}");
    game.control("ask-for-it", Control::Deal);
    assert_eq!(game.open(), ["question of industry"]);
    game.control("buy-it", Control::DealNow);
    assert_eq!(game.window.host.session().industries_owned(), 1);
    game.control("close-its-sheet", Control::LeaveDeal);
    game.control("back-to-montreal", Control::Focus(0));

    // On to the question of January 1895. The game is closed while it is asked.
    game.control("very-fast", Control::Speed(Speed::VeryFast));
    game.play_on("asked", For::Question(1895 * 12 + 1), close, moves);
    assert_eq!(
        game.orders_from(4),
        [
            "buy-train",
            "choose-cargo",
            "assign-schedule",
            "build-service",
            "build-service",
            "build-service",
            "buy-industry"
        ]
    );
    let closed = game.quit();
    runs.push((opened, closed));

    // The third: it asks again, and gets its answer. Then the clock runs to the paper of
    // January 1898, which is the map's own by date.
    let mut game = Process::start(&mut plan, &dir, &home, "answer", Target::Continue);
    let opened = game.held();
    assert_eq!(opened, runs[1].1);
    assert_eq!(news_kind(&game.window).as_deref(), Some("question"));
    game.control("answer", Control::Answer(1));
    assert_eq!(game.orders_from(11), ["answer-choice"]);
    assert!(game.open().is_empty());
    game.control("very-fast", Control::Speed(Speed::VeryFast));
    let told = game.play_on("the-papers", For::Month(1898 * 12 + 2), close, moves);
    assert!(told.iter().any(|kind| kind == "newspaper"), "{told:?}");
    game.pause(close);
    let closed = game.quit();
    runs.push((opened, closed));

    // The fourth: all of it is back, and nothing is asked twice.
    let mut game = Process::start(&mut plan, &dir, &home, "return", Target::Continue);
    let opened = game.held();
    assert_eq!(opened, runs[2].1);
    assert!(game.open().is_empty());
    assert_eq!(game.window.host.session().industries_owned(), 1);
    game.control("money", Control::Bank(BankPage::Company));
    game.control("close-the-bank", Control::CloseBank);
    let closed = game.quit();
    assert_eq!(closed, opened, "looking changes nothing");
    runs.push((opened, closed));
    plan.write();
    let _ = std::fs::remove_dir_all(&dir);
    Some(runs)
}

#[test]
fn the_opening_years_of_eastern_canada_are_played_with_costs() {
    let Some(runs) = canada() else {
        eprintln!("RT3_HOME unset; skipping the rehearsal of Eastern Canada");
        return;
    };
    let orders: Vec<usize> = runs.iter().map(|(_, closed)| closed.orders).collect();
    assert_eq!(orders, [4, 11, 12, 12]);
    assert!(runs.iter().all(|(_, closed)| closed.outcome == "pending"));
}
