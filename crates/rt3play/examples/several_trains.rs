//! Measures and pictures a game with ten trains (#383,
//! `docs/evidence/several-trains-v1.md`):
//!
//! ```sh
//! cargo run --release -p rt3play --example several_trains -- <map> <city> <city>... --out <dir>
//! ```
//!
//! It joins the cities in the order given, buys ten trains, and says how long a
//! frame takes while they run and how long thirty years take to open. The
//! pictures show the original's models: keep them private. It needs `RT3_HOME`.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use client_core::Tool;
use engine::session::{Session, SessionOrder};
use engine::track::distance;
use rt3ctl::session_cmd::{route_order, run, Action, SessionCommand, SessionStore};
use rt3play::chrome::{Chrome, ChromeState, Control, List};
use rt3play::clock::{SessionClock, Speed};
use rt3play::launch::{prepare, Play};
use rt3play::skin::Skin;
use rt3play::{window, PointerState, Poll, Projection, SessionHost};

const TRAINS: usize = 10;
const YEARS: u64 = 30;
/// The window's tick at normal speed, and a frame, in milliseconds.
const TICK_MS: u64 = 500;
const FRAME_MS: u64 = 16;

fn site(session: &Session, city: &str) -> Option<[f64; 2]> {
    let centre = session.places().iter().find(|p| p.name == city)?.at;
    let mut points: Vec<[f64; 2]> = (-20_i32..=20)
        .flat_map(|dx| (-20_i32..=20).map(move |dz| (dx, dz)))
        .map(|(dx, dz)| {
            [
                centre[0] + 23.0 * f64::from(dx),
                centre[1] + 23.0 * f64::from(dz),
            ]
        })
        .collect();
    points.sort_by(|a, b| distance(*a, centre).total_cmp(&distance(*b, centre)));
    points
        .into_iter()
        .find(|at| session.check_trackside_station(*at, 0.0).is_ok())
}

struct Shown {
    chrome: Chrome,
    host: SessionHost,
    clock: SessionClock,
    state: ChromeState,
    now: u64,
}

impl Shown {
    fn poll(&mut self, pointer: PointerState) {
        let poll = Poll {
            pointer,
            keys: Vec::new(),
            t_ms: self.now,
        };
        let (chrome, host, clock) = (&mut self.chrome, &mut self.host, &mut self.clock);
        (_, self.state) = window::poll(chrome, host, clock, &poll, &mut |_| false);
    }

    fn wait(&mut self, ms: u64) {
        self.now += ms;
        self.poll(PointerState::default());
    }

    fn click(&mut self, control: Control) {
        let rect = self.chrome.rect_of(control).expect("the control is there");
        let (x, y) = rect.centre();
        for primary in [false, true, false] {
            self.now += FRAME_MS;
            self.poll(PointerState {
                position: Some((x as f32, y as f32)),
                primary,
                ..PointerState::default()
            });
        }
    }

    fn picture(&self, path: PathBuf) {
        let world = self.host.frame().expect("a frame");
        let frame = self.chrome.compose(&world, &self.state);
        std::fs::write(path, raster2d::png(&frame)).expect("write the picture");
    }

    /// Runs the clock for `frames` frames and gives the mean and the worst
    /// time of one, in milliseconds.
    fn frames(&mut self, frames: u32) -> (f64, f64) {
        let mut times = Vec::new();
        for _ in 0..frames {
            let start = Instant::now();
            self.wait(FRAME_MS);
            let world = self.host.frame().expect("a frame");
            let frame = self.chrome.compose(&world, &self.state);
            std::hint::black_box(rt3play::pixels(&frame));
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        (mean, times.into_iter().fold(0.0, f64::max))
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.iter().position(|arg| arg == "--out").expect("--out");
    let dir = PathBuf::from(args.remove(out + 1));
    args.remove(out);
    let (map, cities) = args.split_first().expect("a map and its cities");
    let home = PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    std::fs::create_dir_all(&dir).expect("the directory");
    let [checkpoint, log] = ["ten.json", "ten.jsonl"].map(|name| dir.join(name));
    for file in [&checkpoint, &log] {
        let _ = std::fs::remove_file(file);
    }
    let _ = run(SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.clone()),
        json: false,
        action: Action::InitMap {
            map: map.clone(),
            months: 600,
            seed: 7,
            costs: true,
            computer_players: 0,
        },
    });
    let open = |checkpoint: &Path, log: &Path| {
        let opened = SessionStore::open(checkpoint.into(), log.into(), Some(home.clone()));
        opened
            .map_err(|refusal| refusal.to_string())
            .expect("opens")
    };
    let mut opened = open(&checkpoint, &log);
    let mut order = |order: SessionOrder| {
        opened.store.save(&opened.session).expect("saved");
        opened.session.apply(order.clone()).expect("applied");
        opened.store.commit(&opened.session, &order).expect("kept");
        // So that the trains do not all leave at once.
        opened.session.step_ticks(3);
        opened.session.clone()
    };
    let mut session = order(SessionOrder::SetHorizon { months: None });
    for (index, city) in cities.iter().enumerate() {
        let at = site(&session, city).expect("a site");
        session = order(SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        });
        if index > 0 {
            session = order(route_order(&session, index, index + 1).expect("a route"));
        }
    }
    let ids: Vec<usize> = session.built_stations().iter().map(|s| s.id).collect();
    for train in 1..=TRAINS {
        order(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".to_string(),
            cars: vec!["Boxcar".to_string(); 4],
        });
        let first = train % ids.len();
        let stops = vec![ids[first], ids[(first + 1) % ids.len()]];
        order(SessionOrder::AssignSchedule {
            train,
            stops,
            dwell_ticks: 5,
        });
    }
    opened.store.save(&opened.session).expect("saved");
    let line = opened.session.trains()[0]
        .route
        .expect("a route")
        .0
        .length()
        / 2.0;
    println!("the first line is {line:.0} units long");
    drop(opened);

    let skin = Rc::new(Skin::load(&home).expect("the art"));
    for (width, height) in [(800, 600), (1280, 960)] {
        let play = Play {
            width,
            height,
            projection: Projection::ThreeD,
            boxes: false,
            profile: Default::default(),
        };
        let (chrome, host) = prepare(
            checkpoint.clone(),
            log.clone(),
            Some(home.clone()),
            Rc::clone(&skin),
            play,
        )
        .expect("the window");
        let mut shown = Shown {
            chrome,
            host,
            clock: SessionClock::new(TICK_MS, true),
            state: ChromeState::default(),
            now: 0,
        };
        shown.wait(FRAME_MS);
        shown.click(Control::List(List::Trains));
        shown.picture(dir.join(format!("list-{width}.png")));
        shown.click(Control::Train(3));
        shown.click(Control::Clock { paused: false });
        let (mean, worst) = shown.frames(120);
        println!("{width}x{height}: the view stands: {mean:.1} ms a frame, {worst:.1} at most");
        shown.picture(dir.join(format!("train-{width}.png")));
        shown.click(Control::Follow);
        let (mean, worst) = shown.frames(120);
        println!("{width}x{height}: it follows a train: {mean:.1} ms, {worst:.1} at most");
        shown.click(Control::Speed(Speed::VeryFast));
        let (mean, worst) = shown.frames(120);
        println!("{width}x{height}: very fast: {mean:.1} ms, {worst:.1} at most");
        shown.picture(dir.join(format!("follow-{width}.png")));
        shown.click(Control::View(Projection::Planar));
        let (mean, worst) = shown.frames(120);
        println!("{width}x{height}: the plan, very fast: {mean:.1} ms, {worst:.1} at most");
        shown.click(Control::View(Projection::ThreeD));
        if width > 800 {
            continue;
        }
        shown.click(Control::Clock { paused: false });
        // Two trains that meet, from the wait to the way being clear.
        let waits = |shown: &Shown| {
            let trains = shown.host.session().trains();
            let waiting = trains.iter().find(|train| train.waiting);
            waiting.map(|train| train.id)
        };
        for _ in 0..200_000 {
            if waits(&shown).is_some() {
                break;
            }
            shown.wait(FRAME_MS);
        }
        if let Some(id) = waits(&shown) {
            shown.host.stop_following();
            shown.host.choose_train(id);
            shown.wait(0);
            for step in 0..6 {
                shown.picture(dir.join(format!("meet-{step}.png")));
                shown.wait(TICK_MS);
            }
        }
        // Five frames of one tick, of a train at full speed in a still view.
        for _ in 0..2_000 {
            let trains = shown.host.session().trains();
            let fast = trains.iter().find(|train| train.moved > 100.0);
            if let Some(id) = fast.map(|train| train.id) {
                shown.host.choose_train(id);
                break;
            }
            shown.wait(FRAME_MS);
        }
        for step in 0..5 {
            shown.picture(dir.join(format!("between-{step}.png")));
            shown.wait(TICK_MS / 5);
        }
        shown.host.select_tool(Tool::Train);
        shown.wait(FRAME_MS);
        shown.picture(dir.join("buy.png"));
        shown.host.select_tool(Tool::Select);
        shown.wait(FRAME_MS);
        shown.click(Control::List(List::Trains));
        shown.click(Control::Train(3));
        shown.click(Control::Retire);
        shown.picture(dir.join("retire.png"));
    }

    let mut opened = open(&checkpoint, &log);
    let start = Instant::now();
    opened.session.step_ticks(YEARS * 12 * 30);
    println!(
        "{YEARS} years run in {:.1} s",
        start.elapsed().as_secs_f64()
    );
    let company = opened.session.player();
    println!("{} trips, revenue {:.0}", company.trips, company.revenue);
    opened.store.save(&opened.session).expect("saved");
    drop(opened);
    let start = Instant::now();
    let opened = open(&checkpoint, &log);
    println!(
        "{YEARS} years with {} trains open in {:.1} s",
        opened.session.trains().len(),
        start.elapsed().as_secs_f64()
    );
}
