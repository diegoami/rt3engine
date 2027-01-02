//! What the window tests share: a synthetic scenario session, and a
//! window of the baseline size driven as `rt3play`'s window drives it —
//! the controls take their clicks, the world sees what is left, and the
//! clock steps the session.

#![allow(dead_code)]

pub mod old_line;
pub mod wander;

use client_core::session_scene::SavedTrack;
use client_core::view::ViewState;
use client_core::Tool;
use engine::carriage::Opening;
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::freight::{
    BuildingKind, Cargo, Freight, FreightMap, Ground as Grid, Land, Placed, Recipe, Special,
};
use engine::session::{Objective, Place, Session, SessionOrder, SessionRules};
use engine::track::{distance, Footprint, Provenance, TrackSite};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;
use rt3play::chrome::{Chrome, Control, List, Rect, Routed};
use rt3play::clock::SessionClock;
use rt3play::host::OrderSink;
use rt3play::skin::Skin;
use rt3play::{window, Ground, PointerState, Poll, Projection, SessionHost};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 600;
/// A pixel of the open world, in the window.
pub const WORLD: (f32, f32) = (300.0, 300.0);

/// A 40 × 40 land grid at height 10 with two towns and the objective of
/// connecting them, as a scenario start with no track, station or train.
/// One cell is water and one house stands away from the towns, so the
/// tools have something to refuse.
pub fn session() -> Session {
    session_with(CompanyRules::default().initial_cash)
}

/// The same with so much cash, for a game with costs.
pub fn session_with(cash: f64) -> Session {
    let size = 40;
    let mut heights = vec![10.0; size * size];
    heights[20 * size + 14] = 0.0;
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: size,
            cols: size,
            heights,
            nan_cells: 0,
            zero_cells: 1,
        },
        city_records: 2,
        building_records: 1,
        cargo: Vec::new(),
    };
    Session::from_map(
        world,
        1840,
        SessionRules {
            ticks_per_month: 50,
            months: 24,
            seed: 1,
            company: CompanyRules {
                initial_cash: cash,
                ..CompanyRules::default()
            },
            policy: CompetitorPolicy::default(),
        },
    )
    .expect("a map start")
    .with_track_site(TrackSite {
        footprints: vec![Footprint {
            slot: 3,
            building_type: "House".to_string(),
            provenance: Provenance::Declared,
            polygon: engine::site::rectangle([1450.0, 2300.0], 0.0, [46.0, 46.0]),
        }],
        stations: Vec::new(),
    })
    .expect("site")
    .with_places(vec![
        Place {
            name: "Westville".to_string(),
            at: [1000.0, 1450.0],
        },
        Place {
            name: "Eastburg".to_string(),
            at: [1900.0, 1450.0],
        },
    ])
    .expect("places")
    .with_objective(Objective {
        cities: ["Westville".to_string(), "Eastburg".to_string()],
        gold: 1841,
        silver: 1842,
        bronze: 1843,
    })
    .expect("objective")
}

/// The freight of the shared map with a pit by Westville and a market for its
/// ore in Eastburg.
pub fn ore() -> Opening {
    let size = 40;
    let land = Land {
        cols: size,
        rows: size,
        heights: vec![10.0; size * size],
        classes: vec![0; size * size],
    };
    let kind = |name: &str, industry, output, inputs| BuildingKind {
        name: name.to_string(),
        industry,
        port: false,
        special: Special::None,
        capacity: 0.0,
        cost: 0.0,
        upgradeable: false,
        recipes: vec![Recipe {
            output,
            inputs,
            years: (1800, 9999),
        }],
    };
    let at = |kind, x: f64| Placed {
        kind,
        x: x / 92.0,
        z: 1450.0 / 92.0,
        size: 1,
        town: 0,
    };
    let cargo = |name: &str, price| Cargo {
        name: name.to_string(),
        price,
        factor: 0.1,
        from_year: 1800,
        offered: true,
        express: false,
    };
    let map = FreightMap {
        ground: Grid::new(&land).expect("ground"),
        cargo: vec![cargo("Ore", 30_000.0), cargo("Tools", 170_000.0)],
        kinds: vec![
            kind("Pit", true, Some((0, 24.0)), vec![]),
            kind("Market", false, None, vec![(0, 24.0)]),
            // Nobody has one until the company builds it.
            BuildingKind {
                capacity: 6.0,
                cost: 400_000.0,
                ..kind("Forge", true, Some((1, 1.0)), vec![(0, 1.0)])
            },
        ],
        buildings: vec![at(0, 1000.0), at(1, 1900.0)],
        start_year: 1840,
        economy: 2,
        opening: Vec::new(),
    };
    let owners = vec![1; map.ground.cells()];
    let mut freight = Freight::new(map, 5, 1).expect("freight");
    freight.warm_up();
    Opening {
        bodies: None,
        freight,
        owners,
        regions: BTreeSet::new(),
        speeds: BTreeMap::new(),
        looks: BTreeMap::new(),
        names: BTreeMap::new(),
    }
}

/// A window of the baseline size over a session.
pub fn over(session: Session) -> Window {
    let mut chrome = Chrome::new(WIDTH, HEIGHT);
    let viewport = chrome.viewport();
    let host = SessionHost::new(
        session,
        SavedTrack::new(Vec::new()),
        ViewState::new([1840.0, 1840.0], 1),
        viewport.w as u32,
        viewport.h as u32,
    )
    .with_projection(Projection::ThreeD);
    chrome.show_map(host.terrain(), &host.objective_towns());
    chrome.show_borders(host.borders());
    chrome.open_briefing();
    Window {
        chrome,
        host,
        clock: SessionClock::new(500, true),
    }
}

/// The water cell of the session's map, as a world point.
pub const WATER: [f64; 2] = [14.0 * 92.0 + 20.0, 20.0 * 92.0 + 20.0];
/// The house of the session's map, as a world point.
pub const HOUSE: [f64; 2] = [1450.0, 2300.0];

pub fn pointer(position: Option<(f32, f32)>, primary: bool, wheel: f32, t_ms: u64) -> Poll {
    Poll {
        pointer: PointerState {
            position,
            primary,
            wheel,
            ..PointerState::default()
        },
        keys: Vec::new(),
        t_ms,
    }
}

/// A window of the baseline size: its controls, the session host drawing
/// the viewport between them, and the live clock.
pub struct Window {
    pub chrome: Chrome,
    pub host: SessionHost,
    pub clock: SessionClock,
}

impl Window {
    pub fn new() -> Window {
        Window::in_view(Projection::ThreeD)
    }

    pub fn in_view(projection: Projection) -> Window {
        Window::built(projection, None)
    }

    /// A fresh objective scenario whose session is kept in a pair in
    /// memory, which the test holds as well: it can make a save fail,
    /// make the pair one that cannot be opened, or lock it as another
    /// program would.
    pub fn kept() -> (Window, Rc<RefCell<MemoryPair>>) {
        let pair = Rc::new(RefCell::new(MemoryPair {
            held: true,
            ..MemoryPair::default()
        }));
        let sink = Box::new(MemorySink(Rc::clone(&pair)));
        let mut window = Window::built(Projection::ThreeD, Some(sink));
        window.chrome.open_briefing();
        (window, pair)
    }

    fn built(projection: Projection, sink: Option<Box<dyn OrderSink>>) -> Window {
        let mut chrome = Chrome::new(WIDTH, HEIGHT);
        let viewport = chrome.viewport();
        let mut host = SessionHost::new(
            session(),
            SavedTrack::new(Vec::new()),
            ViewState::new([1840.0, 1840.0], 1),
            viewport.w as u32,
            viewport.h as u32,
        )
        .with_projection(projection);
        if let Some(sink) = sink {
            host = host.with_sink(sink);
        }
        chrome.show_map(host.terrain(), &host.objective_towns());
        chrome.show_borders(host.borders());
        let clock = SessionClock::new(500, host.session().objective().is_some());
        Window {
            chrome,
            host,
            clock,
        }
    }

    /// A fresh objective scenario as the window opens it: paused, with
    /// its briefing shown.
    pub fn opened() -> Window {
        let mut window = Window::new();
        window.chrome.open_briefing();
        window
    }

    /// One poll of the window, as the window's loop runs it: the controls
    /// take their clicks, the world sees what is left, and the clock steps
    /// the session. The chrome is hit-tested as it was last drawn, and is
    /// told what the host shows now, so that the frame drawn from it is
    /// laid out for this text and these offers.
    pub fn poll(&mut self, poll: &Poll) -> Routed {
        let (routed, _state) = window::poll(
            &mut self.chrome,
            &mut self.host,
            &mut self.clock,
            poll,
            &mut |_| false,
        );
        routed
    }

    /// A click as two polls: the press, then the release 40 ms later.
    pub fn click(&mut self, at: (f32, f32), t_ms: u64) -> Routed {
        let pressed = self.poll(&pointer(Some(at), true, 0.0, t_ms));
        assert!(pressed.clicks.is_empty(), "a press is not a click");
        self.poll(&pointer(Some(at), false, 0.0, t_ms + 40))
    }

    /// A click on a control, at its middle. A control of the file menu opens the menu first.
    pub fn click_control(&mut self, control: Control, t_ms: u64) -> Routed {
        let filed = matches!(
            control,
            Control::Save | Control::Reopen | Control::Briefing | Control::Quit
        );
        if filed && !self.chrome.file_open() {
            self.click_control(Control::File, t_ms);
        }
        let of_the_new = matches!(
            control,
            Control::NewLook | Control::NewTrains | Control::NewName | Control::LeaveNew
        );
        if !of_the_new {
            self.leave_new(t_ms);
        }
        self.click_shown(control, t_ms)
    }

    fn click_shown(&mut self, control: Control, t_ms: u64) -> Routed {
        let (x, y) = rect_of(&self.chrome, control).centre();
        self.click((x as f32, y as f32), t_ms)
    }

    /// Closes each window that tells of something new, as a player does who is at something
    /// else: the clock waits for that.
    pub fn leave_new(&mut self, t_ms: u64) {
        while self.chrome.novelty_rect().is_some() {
            self.click_shown(Control::LeaveNew, t_ms);
        }
    }

    /// Reads what the map says until nothing is open any more: closes each sheet, with
    /// the first answer to a question.
    pub fn read_on(&mut self, t_ms: u64) {
        self.leave_new(t_ms);
        while self.chrome.news_sheet().is_some() {
            let asks = self.chrome.rect_of(Control::Answer(0)).is_some();
            let done = if asks {
                Control::Answer(0)
            } else {
                Control::CloseNews
            };
            self.click_control(done, t_ms);
        }
    }

    /// The window's pause key, which the window answers itself.
    pub fn pause_key(&mut self, t_ms: u64) {
        self.clock.toggle(t_ms);
    }

    /// The frame the window shows.
    pub fn frame(&mut self) -> raster2d::Frame {
        let mut state = self.host.chrome_state(self.clock.paused());
        state.speed = self.clock.speed();
        let frame = self
            .chrome
            .compose(&self.host.frame().expect("drawable"), &state);
        let cramped = self.chrome.skin().cramped();
        assert!(cramped.is_empty(), "no room on a button: {cramped:?}");
        frame
    }
}

/// A fresh *Go West!* window over a real pair in a directory, with the
/// installation's models and art.
pub struct Installed;

impl Installed {
    /// A sandbox.
    pub fn open(dir: &std::path::Path, width: u32, height: u32) -> Option<Window> {
        Installed::open_game(dir, width, height, false)
    }

    /// A sandbox, or a game with costs.
    pub fn open_game(
        dir: &std::path::Path,
        width: u32,
        height: u32,
        costs: bool,
    ) -> Option<Window> {
        Installed::open_map(dir, "Go West!", (width, height), costs)
    }

    /// A new game of any map of the installation.
    pub fn open_map(
        dir: &std::path::Path,
        map: &str,
        size: (u32, u32),
        costs: bool,
    ) -> Option<Window> {
        Installed::open_map_of(dir, map, size, (costs, 7))
    }

    /// [`Installed::open_map`] by a seed of its own.
    pub fn open_map_of(
        dir: &std::path::Path,
        map: &str,
        (width, height): (u32, u32),
        (costs, seed): (bool, u64),
    ) -> Option<Window> {
        let home = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from)?;
        let (checkpoint, log) = (dir.join("session.json"), dir.join("orders.jsonl"));
        let _ = std::fs::remove_file(&checkpoint);
        let _ = std::fs::remove_file(&log);
        let made = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
            checkpoint,
            log,
            path: Some(home),
            json: false,
            action: rt3ctl::session_cmd::Action::InitMap {
                map: map.to_string(),
                months: 400,
                seed,
                costs,
                computer_players: 0,
            },
        });
        assert_eq!(
            format!("{made:?}"),
            format!("{:?}", std::process::ExitCode::SUCCESS)
        );
        let mut window = Installed::resume(dir, width, height)?;
        window.chrome.open_briefing();
        Some(window)
    }

    /// A new sandbox as the original has it, which has no goal.
    pub fn open_sandbox(dir: &std::path::Path, map: &str, size: (u32, u32)) -> Option<Window> {
        let home = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from)?;
        let (checkpoint, log) = (dir.join("session.json"), dir.join("orders.jsonl"));
        let _ = std::fs::remove_file(&checkpoint);
        let _ = std::fs::remove_file(&log);
        let _ = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
            checkpoint,
            log,
            path: Some(home),
            json: false,
            action: rt3ctl::session_cmd::Action::InitMapChosen {
                map: map.to_string(),
                months: 400,
                seed: 7,
                costs: false,
                choices: rt3ctl::session_cmd::Choices {
                    sandbox: Some(engine::session::Sandbox::default()),
                    ..Default::default()
                },
            },
        });
        Installed::resume(dir, size.0, size.1)
    }

    /// The window over a pair already in the directory, as a program
    /// started again opens it.
    pub fn resume(dir: &std::path::Path, width: u32, height: u32) -> Option<Window> {
        let home = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from)?;
        let (checkpoint, log) = (dir.join("session.json"), dir.join("orders.jsonl"));
        let skin = Rc::new(Skin::load(&home).expect("the installation's art"));
        let mut chrome = Chrome::new(width, height).with_skin(Rc::clone(&skin));
        let v = chrome.viewport();
        let host = rt3play::store::open(
            checkpoint,
            log,
            Some(home),
            window::opening_view,
            v.w as u32,
            v.h as u32,
        )
        .expect("the pair opens")
        .with_projection(Projection::ThreeD)
        .with_skin(skin);
        chrome.set_asked(host.goal().is_some());
        chrome.show_map(host.terrain(), &host.objective_towns());
        chrome.show_borders(host.borders());
        let clock = SessionClock::new(500, true);
        Some(Window {
            chrome,
            host,
            clock,
        })
    }
}

/// The rectangle of a control.
pub fn rect_of(chrome: &Chrome, control: Control) -> Rect {
    chrome
        .rect_of(control)
        .unwrap_or_else(|| panic!("{control:?} is shown"))
}

/// The pointer out of the window, so that no control is hovered and no
/// tool draws a preview.
pub fn settle(window: &mut Window, t_ms: u64) {
    window.poll(&pointer(None, false, 0.0, t_ms));
}

/// Builds by mouse every tower and shed that the guide asks for, as far as the company can
/// pay: the station pane's button takes the view to the place, and a click there builds it.
/// How many were built.
pub fn serve_the_trains(window: &mut Window, t_ms: u64) -> usize {
    use engine::services::Serves;
    let wanted = |window: &Window| {
        let session = window.host.session();
        let trains = session.trains();
        let mut all = Serves::ALL.into_iter().flat_map(|serves| {
            let of = |id| Some((serves, session.next_service(id, serves)?.0.at));
            let found: Vec<_> = trains.iter().filter_map(|train| of(train.id)).collect();
            found
        });
        all.next()
    };
    let mut built = 0;
    while let Some((serves, at)) = wanted(window) {
        let session = window.host.session();
        let price = session.service_price(serves).unwrap_or(0.0);
        if price > session.player().cash {
            break;
        }
        let now = t_ms + 1_000 * built as u64;
        window.click_control(Control::Tool(Tool::Station), now);
        window.click_control(Control::Serve(serves), now + 100);
        settle(window, now + 200);
        let orders = window.host.orders().len();
        let pixel = pixel_in(window, at);
        window.click(pixel, now + 300);
        assert_eq!(window.host.orders().len(), orders + 1, "{serves:?}");
        built += 1;
    }
    if built > 0 {
        // The pane of the train it was for comes back by the list.
        let (now, train) = (t_ms + 1_000 * built as u64, window.host.player_train());
        window.click_control(Control::Tool(Tool::Select), now);
        window.click_control(Control::List(List::Trains), now + 100);
        window.click_control(Control::Train(train.expect("a train")), now + 200);
    }
    built
}

/// The window pixel whose ground point is nearest a world point, with
/// the view centred on it. `legal` keeps only the pixels where a station
/// would be accepted.
pub fn pixel_over(window: &mut Window, at: [f64; 2], legal: bool) -> (f32, f32) {
    window.host.look_at(at);
    let ground = window.host.ground().expect("ground");
    let v = window.chrome.viewport();
    let (cx, cy) = (v.w as f64 / 2.0, v.h as f64 / 2.0);
    (-8..=8)
        .flat_map(|dx| (-8..=8).map(move |dy| (dx, dy)))
        .filter_map(|(dx, dy)| {
            let (x, y) = (cx + dx as f64 * 2.0, cy + dy as f64 * 2.0);
            let point = ground.world(x, y)?;
            if legal
                && window
                    .host
                    .session()
                    .check_trackside_station(point, 0.0)
                    .is_err()
            {
                return None;
            }
            Some((distance(point, at), (x as f32, (y + v.y as f64) as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("the point is on the map")
        .1
}

/// The window pixel over a world point.
pub fn pixel(window: &mut Window, at: [f64; 2]) -> (f32, f32) {
    pixel_over(window, at, false)
}

/// The window pixel over a world point on the ground, in the view as it
/// is: the 3D camera's own projection, so the view need not move.
pub fn pixel_in(window: &Window, at: [f64; 2]) -> (f32, f32) {
    let terrain = window.host.terrain().expect("terrain");
    let height = raster3d::ground_at(terrain, at[0], at[1]).expect("on the map");
    let [x, z] = client_core::scene::fixed_point(at);
    let (x, y) = window.host.camera().expect("camera").pixel([
        x,
        (height * client_core::scene::HEIGHT_FIXED_PER_UNIT as f64).round() as i64,
        z,
    ]);
    let v = window.chrome.viewport();
    assert!(
        (0.0..v.w as f64).contains(&x) && (0.0..v.h as f64).contains(&y),
        "{at:?} is in the viewport, not at ({x}, {y})"
    );
    (x.round() as f32, (y + v.y as f64).round() as f32)
}

/// How many pixels the ground at a world point is from the middle of the
/// world's view.
pub fn from_middle(window: &Window, at: [f64; 2]) -> f64 {
    let (x, y) = pixel_in(window, at);
    let (cx, cy) = window.chrome.viewport().centre();
    (f64::from(x) - cx).hypot(f64::from(y) - cy)
}

/// How many pixels of a rectangle of a frame have a colour.
pub fn count(frame: &raster2d::Frame, rect: Rect, colour: [u8; 3]) -> usize {
    (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x as u32, y as u32)))
        .filter(|(x, y)| frame.pixel(*x, *y) == colour)
        .count()
}

/// The pixels of the window that differ between two frames.
pub fn changed(before: &raster2d::Frame, after: &raster2d::Frame) -> Vec<(i64, i64)> {
    (0..i64::from(HEIGHT))
        .flat_map(|y| (0..i64::from(WIDTH)).map(move |x| (x, y)))
        .filter(|(x, y)| before.pixel(*x as u32, *y as u32) != after.pixel(*x as u32, *y as u32))
        .collect()
}

/// The inks of a refusal, of a success and of a note in the window's own
/// controls.
pub const REFUSED: [u8; 3] = [255, 132, 116];
pub const KEPT: [u8; 3] = [132, 226, 150];
pub const NOTE: [u8; 3] = [255, 222, 130];

/// A legal station site as near a world point as the view shows.
pub fn site(window: &mut Window, at: [f64; 2]) -> (f32, f32) {
    pixel_over(window, at, true)
}

/// Two stations through the visible controls: each town's button, the
/// Station tool's button, a site beside the town, a click.
pub fn two_stations(window: &mut Window) -> [(f32, f32); 2] {
    let towns = window.host.objective_towns();
    let west = [towns[0].at[0] + 60.0, towns[0].at[1]];
    let east = [towns[1].at[0] - 60.0, towns[1].at[1]];
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Focus(0), 200);
    let west_pixel = site(window, west);
    window.poll(&pointer(Some(west_pixel), false, 0.0, 300));
    window.click(west_pixel, 400);
    window.click_control(Control::Focus(1), 500);
    let east_pixel = site(window, east);
    window.poll(&pointer(Some(east_pixel), false, 0.0, 600));
    window.click(east_pixel, 700);
    [west_pixel, east_pixel]
}

/// The two stations and the route between them, through the visible
/// controls: the Track tool's button and its Route button.
pub fn two_stations_and_route(window: &mut Window) {
    two_stations(window);
    window.click_control(Control::Tool(Tool::Track), 800);
    window.click_control(Control::Route, 900);
}

/// What a pair locked by another program says, and what a write to it
/// says.
pub const LOCKED: &str = "the pair is locked by another program; nothing more is written";

/// A session pair kept in memory, as the window's session files (#314): a
/// copy of the session as it was last saved or committed. Every order is
/// kept as it is committed and a save keeps the current tick, as the
/// real pair does; a test can make a save fail, make the pair one that
/// cannot be opened, or lock it as another program would.
#[derive(Default)]
pub struct MemoryPair {
    kept: Option<Session>,
    /// Why a save fails, when one does.
    pub fail_save: Option<String>,
    /// Why the pair cannot be opened, when it cannot.
    pub invalid: Option<String>,
    /// Whether another program holds the pair.
    pub locked: bool,
    /// Whether the window holds the pair: it lets go to reopen it, and
    /// takes it back when it cannot.
    pub held: bool,
    /// How many saves and reopens the window asked for.
    pub saves: usize,
    /// And how many orders it kept.
    pub commits: usize,
    pub reopens: usize,
}

/// The pair as the host's sink holds it: shared with the test.
#[derive(Clone)]
pub struct MemorySink(pub Rc<RefCell<MemoryPair>>);

impl OrderSink for MemorySink {
    fn before(&mut self, _session: &Session) -> Result<(), String> {
        Ok(())
    }

    fn committed(&mut self, session: &Session, _order: &SessionOrder) -> Result<(), String> {
        let mut pair = self.0.borrow_mut();
        if !pair.held || pair.locked {
            return Err(LOCKED.to_string());
        }
        pair.kept = Some(session.clone());
        pair.commits += 1;
        Ok(())
    }

    fn save(&mut self, session: &Session) -> Result<(), String> {
        let mut pair = self.0.borrow_mut();
        pair.saves += 1;
        if !pair.held || pair.locked {
            return Err(LOCKED.to_string());
        }
        if let Some(reason) = &pair.fail_save {
            return Err(reason.clone());
        }
        pair.kept = Some(session.clone());
        Ok(())
    }

    fn kept_in(&self) -> String {
        "session.json + orders.jsonl".to_string()
    }

    fn reopen(&mut self) -> Result<(Session, SavedTrack), String> {
        let mut pair = self.0.borrow_mut();
        pair.reopens += 1;
        pair.held = false;
        if pair.locked {
            return Err(
                "another rt3ctl command is updating the pair; try again when it has finished"
                    .to_string(),
            );
        }
        if let Some(reason) = &pair.invalid {
            return Err(reason.clone());
        }
        let session = pair.kept.clone().ok_or("nothing is kept")?;
        pair.held = true;
        Ok((session, SavedTrack::new(Vec::new())))
    }

    fn lock_again(&mut self) -> Result<(), String> {
        let mut pair = self.0.borrow_mut();
        if pair.locked {
            Err(LOCKED.to_string())
        } else {
            pair.held = true;
            Ok(())
        }
    }
}

/// The pixel nearest a point, in the view as it is, where a station would
/// be accepted, or refused. The view does not move: a player's hand could
/// not move it either without a click.
pub fn in_view(window: &Window, near: [f64; 2], legal: bool) -> (f32, f32) {
    use rt3play::Ground;
    let v = window.chrome.viewport();
    let ground = window.host.ground().expect("ground");
    (20..v.h - 80)
        .step_by(6)
        .flat_map(|y| (200..v.w - 200).step_by(6).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let at = ground.world(x as f64, y as f64)?;
            let accepted = window
                .host
                .session()
                .check_trackside_station(at, 0.0)
                .is_ok();
            let away = engine::track::distance(at, near);
            (accepted == legal).then_some((away, ((x + v.x) as f32, (y + v.y) as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a site in view")
        .1
}

/// Whether no building that the game drew and no water is under a bed of track from one place
/// straight to another.
pub fn is_clear(session: &Session, from: [f64; 2], to: [f64; 2]) -> bool {
    use engine::track::{distance, TrackWorld};
    let world = session.track_world();
    let long = distance(from, to).max(1.0);
    let along = [0, 1].map(|axis| (to[axis] - from[axis]) / long);
    let steps = (long / 8.0).ceil() as usize;
    (0..=steps).all(|step| {
        // Half its width, and room for a click that is a little off.
        [-30.0, -17.0, 0.0, 17.0, 30.0].iter().all(|aside| {
            let far = long * step as f64 / steps as f64;
            let at = [
                from[0] + along[0] * far - along[1] * aside,
                from[1] + along[1] * far + along[0] * aside,
            ];
            session.building_at(at).is_none() && !world.is_water(at)
        })
    })
}

/// Whether track can leave a station that runs from west to east for three cells at either
/// end. The place nearest a town can be shut in between houses and a river, which a player
/// sees.
pub fn has_a_way_out(session: &Session, at: [f64; 2]) -> bool {
    let [west, _, east] = engine::track::station_track(at, 0.0);
    [(west, -1.0), (east, 1.0)].into_iter().any(|(end, side)| {
        let out = [end[0] + side * 3.0 * engine::freight::CELL_UNITS, end[1]];
        is_clear(session, [end[0] + side * 5.0, end[1]], out)
    })
}

/// Puts what lies at `from` at `to` as well, without a copy of an installation's gigabyte.
#[cfg(unix)]
pub fn link(from: &std::path::Path, to: &std::path::Path) {
    std::os::unix::fs::symlink(from, to).expect("a link");
}

/// The same on Windows, where only some may make a link: a folder is joined there, which all
/// may, and a file is copied.
#[cfg(windows)]
pub fn link(from: &std::path::Path, to: &std::path::Path) {
    if from.is_file() {
        std::fs::copy(from, to).expect("a copy");
        return;
    }
    // A joined folder is named by a plain path.
    let from = from.display().to_string();
    let from = from.trim_start_matches(r"\\?\");
    let mut command = std::process::Command::new("cmd");
    let made = command.args(["/C", "mklink", "/J"]).arg(to).arg(from);
    let made = made.output().expect("a command");
    assert!(made.status.success(), "{made:?}");
}
