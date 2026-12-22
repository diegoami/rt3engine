//! Milestone 10 claim C4 (#281), through the client: a pair made by
//! `rt3ctl sim session init --map` opens in the window host, draws the map
//! in 3D and in 2D with no track, station or train, takes its first order
//! at tick 0, is saved, reopened and resumed. The run needs the installation
//! (`RT3_HOME`) and skips without it.
//!
//! The journey of #315 is the same pair driven through the window's visible
//! controls at the baseline size, from the briefing to the medal, the save
//! and the reopen.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use client_core::input::{Button, InputEvent};
use client_core::scene::{fixed_point, Item};
use client_core::view::ViewState;
use client_core::Tool;
use engine::track::distance;
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::chrome::{Chrome, Control, Routed};
use rt3play::clock::SessionClock;
use rt3play::{store, window, Ground, HostKey, PointerState, Poll, Projection, SessionHost};

fn home() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("RT3_HOME")?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3play-mapstart-{}-{}-{tag}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir");
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn command(temp: &Temp, home: &Path, action: Action) -> SessionCommand {
    SessionCommand {
        checkpoint: temp.0.join("session.json"),
        log: temp.0.join("orders.jsonl"),
        path: Some(home.to_path_buf()),
        json: false,
        action,
    }
}

fn succeeded(command: SessionCommand) {
    assert_eq!(
        format!("{:?}", run(command)),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );
}

fn open(temp: &Temp, home: &Path, view: ViewState, projection: Projection) -> SessionHost {
    store::open(
        temp.0.join("session.json"),
        temp.0.join("orders.jsonl"),
        Some(home.to_path_buf()),
        |_| view,
        640,
        480,
    )
    .expect("open the pair")
    .with_projection(projection)
}

fn trains(host: &SessionHost) -> usize {
    host.scene()
        .items
        .iter()
        .filter(|item| matches!(item, Item::Train { .. }))
        .count()
}

fn assert_objective_label(frame: &raster2d::Frame, x: u32, y: u32, name: &str) {
    let ink = [255, 222, 130];
    assert_eq!(frame.pixel(x, y), ink, "missing marker for {name}");
    // Both names begin with B. Check its first stroke above the marker.
    let width = name.len() as u32 * 12 + 6;
    assert_eq!(
        frame.pixel(x - width / 2 + 4, y - 25),
        ink,
        "missing label for {name}"
    );
}

#[test]
fn a_map_pair_opens_draws_takes_an_order_and_resumes_in_both_views() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the map start client run");
        return;
    };
    let temp = Temp::new("played");
    succeeded(command(
        &temp,
        &home,
        Action::InitMap {
            map: "Go West!".to_string(),
            months: 24,
            seed: 7,
            costs: false,
        },
    ));
    let view = ViewState::at([17_710.0, 11_822.0], 1).expect("overview zoom");

    let mut host = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(host.session().tick(), 0);
    assert_eq!(trains(&host), 0, "no train is drawn at the start");
    let frame_3d = host.frame().expect("the map is drawn in 3D");
    assert_eq!((frame_3d.width, frame_3d.height), (640, 480));
    assert!(host.terrain().is_some(), "the map's terrain is read");
    for (name, at) in [
        ("Boston", [31_312.63, 9_111.49]),
        ("Buffalo", [582.31, 13_696.86]),
    ] {
        let height = raster3d::ground_at(host.terrain().unwrap(), at[0], at[1]).unwrap();
        let [x, z] = fixed_point(at);
        let (x, y) = host
            .camera()
            .unwrap()
            .pixel([x, (height * 16.0).round() as i64, z]);
        assert_objective_label(&frame_3d, x.round() as u32, y.round() as u32, name);
    }
    assert_eq!(host.toggle_view(), Projection::Planar);
    let frame_2d = host.frame().expect("the map is drawn in 2D");
    assert_ne!(frame_2d.rgba, frame_3d.rgba);
    assert_objective_label(&frame_2d, 468, 269, "Boston");
    assert_objective_label(&frame_2d, 134, 220, "Buffalo");
    assert_eq!(host.toggle_view(), Projection::ThreeD);

    // The first order at tick 0: a purchase. It has no route, so nothing
    // runs, and it is kept in the pair.
    host.select_tool(client_core::Tool::Train);
    let cars = vec!["Boxcar".to_string()];
    assert_eq!(host.buy("Planet Loco", &cars), Some(Ok(())));
    assert_eq!(host.session().orders().len(), 1);
    assert_eq!(host.session().orders()[0].at_tick, 0);
    host.advance(40);
    assert_eq!(trains(&host), 0, "a train without a route is not drawn");
    host.save().expect("saved");
    let (digest, tick) = (host.session().state_digest(), host.session().tick());
    let frame_at_save = host.frame().expect("drawable").rgba;
    drop(host);

    let resumed = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(resumed.session().tick(), tick);
    assert_eq!(resumed.session().state_digest(), digest);
    assert_eq!(resumed.session().orders().len(), 1);
    assert_eq!(resumed.frame().expect("drawable").rgba, frame_at_save);
    drop(resumed);

    succeeded(command(&temp, &home, Action::Resume));
}

/// Click a legal pixel near the city marker used by the on-screen label.
fn build_for_city(host: &mut SessionHost, city: &str, t_ms: u64) {
    let at = host
        .session()
        .places()
        .iter()
        .find(|place| place.name == city)
        .unwrap_or_else(|| panic!("missing city marker for {city}"))
        .at;
    let centre = host.view().centre();
    host.input(InputEvent::Pan {
        dx_world: centre[0] - at[0],
        dz_world: centre[1] - at[1],
    });
    let terrain = host.terrain().expect("Go West! terrain");
    let camera = host.camera().expect("3D camera");
    let ground = host.ground().expect("3D picking surface");
    let height = raster3d::ground_at(terrain, at[0], at[1]).expect("city on the map");
    let [x, z] = fixed_point(at);
    let (screen_x, screen_y) = camera.pixel([x, (height * 16.0).round() as i64, z]);
    let pixel = (-4_i32..=4)
        .flat_map(|dx| (-4_i32..=4).map(move |dy| (dx, dy)))
        .filter_map(|(dx, dy)| {
            let x = screen_x.round() + f64::from(dx) * 4.0;
            let y = screen_y.round() + f64::from(dy) * 4.0;
            let point = ground.world(x, y)?;
            host.session().check_trackside_station(point, 0.0).ok()?;
            Some((distance(point, at), (x as f32, y as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or_else(|| panic!("no legal station pixel near {city}"))
        .1;

    for (primary, t_ms) in [(true, t_ms), (false, t_ms + 40)] {
        host.poll(&Poll {
            pointer: PointerState {
                position: Some(pixel),
                primary,
                ..PointerState::default()
            },
            keys: Vec::new(),
            t_ms,
        });
    }
    let station = host
        .session()
        .built_stations()
        .last()
        .expect("built station");
    assert_eq!(station.serves, [city], "{}", host.status());
}

#[test]
fn go_west_3d_playthrough_builds_dispatches_and_resumes() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the Go West! 3D client playthrough");
        return;
    };
    let temp = Temp::new("go-west-3d");
    succeeded(command(
        &temp,
        &home,
        Action::InitMap {
            map: "Go West!".to_string(),
            months: 324,
            seed: 7,
            costs: false,
        },
    ));
    let view = ViewState::new([0.0, 0.0], 1);
    let mut host = open(&temp, &home, view, Projection::ThreeD);
    assert!(host.status().starts_with("January 1840 | 3D view"));
    assert!(host.status().contains("outcome: pending"));
    assert!(host.orders().is_empty());

    let route = |host: &mut SessionHost, t_ms| {
        host.poll(&Poll {
            keys: vec![HostKey::RouteObjective],
            t_ms,
            ..Poll::default()
        })
    };
    host.select_tool(Tool::Track);
    route(&mut host, 0);
    assert!(host
        .status()
        .contains("Build a station serving Boston first"));
    assert!(host.orders().is_empty());

    host.select_tool(Tool::Station);
    build_for_city(&mut host, "Boston", 100);
    build_for_city(&mut host, "Buffalo", 1_100);
    assert_eq!(host.orders().len(), 2);
    let station_digest = host.session().state_digest();
    host.save().expect("save both stations");
    let view = *host.view();
    drop(host);

    let mut host = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(host.session().state_digest(), station_digest);
    host.select_tool(Tool::Track);
    let world = host.join_points()[0];
    host.input(InputEvent::PointerDown {
        id: 0,
        world,
        button: Button::Primary,
        t_ms: 100,
    });
    host.input(InputEvent::PointerUp {
        id: 0,
        world,
        t_ms: 140,
    });
    let draft = host
        .core()
        .track()
        .draft()
        .cloned()
        .expect("manual track draft");
    route(&mut host, 200);
    assert!(host.status().contains("Finish or cancel the track draft"));
    assert_eq!(host.core().track().draft(), Some(&draft));
    assert_eq!(host.session().state_digest(), station_digest);
    host.input(InputEvent::Cancel);
    route(&mut host, 300);
    assert!(host.status().contains("Route laid"), "{}", host.status());
    assert_eq!(host.orders().len(), 3);
    assert!(matches!(
        host.orders()[2].order,
        engine::session::SessionOrder::BuildTrackPath(_)
    ));
    let route_digest = host.session().state_digest();
    route(&mut host, 400);
    assert!(
        host.status().contains("already joined"),
        "{}",
        host.status()
    );
    assert_eq!(host.session().state_digest(), route_digest);
    assert!(host.status().contains("outcome: pending"));
    host.select_tool(Tool::Train);
    assert_eq!(host.buy_like_player(), Some(Ok(())));
    let stops = host.offered_stops();
    assert_eq!(stops.len(), 2);
    for stop in stops {
        host.add_stop(stop.station);
    }
    assert_eq!(host.dispatch(), Some(Ok(())), "{}", host.status());
    assert_eq!(host.orders().len(), 5);
    assert!(host.status().contains("outcome: gold in January 1840"));
    assert_eq!(trains(&host), 1);
    let train_position = |host: &SessionHost| {
        host.scene()
            .items
            .into_iter()
            .find_map(|item| match item {
                Item::Train { head, .. } => Some(head),
                _ => None,
            })
            .expect("train in the 3D scene")
    };
    let train_at_dispatch = train_position(&host);
    host.advance(40);
    assert_ne!(train_position(&host), train_at_dispatch, "the train moved");
    host.save().expect("save the running train");
    let digest = host.session().state_digest();
    let frame = host.frame().expect("3D frame before closing").rgba;
    drop(host);

    succeeded(command(&temp, &home, Action::Resume));
    let resumed = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(resumed.session().state_digest(), digest);
    assert!(resumed.status().starts_with("February 1840 | 3D view"));
    assert!(resumed.status().contains("outcome: gold in January 1840"));
    assert_eq!(resumed.frame().expect("resumed 3D frame").rgba, frame);
}

/// The window as the binary opens it on a pair: the controls at the
/// baseline size, the host drawing the viewport between them, the live
/// clock, and the briefing of a fresh scenario.
struct Window {
    chrome: Chrome,
    host: SessionHost,
    clock: SessionClock,
}

fn pointer(position: Option<(f32, f32)>, primary: bool, t_ms: u64) -> Poll {
    Poll {
        pointer: PointerState {
            position,
            primary,
            ..PointerState::default()
        },
        keys: Vec::new(),
        t_ms,
    }
}

fn count(frame: &raster2d::Frame, colour: [u8; 3]) -> usize {
    frame
        .rgba
        .chunks(4)
        .filter(|pixel| [pixel[0], pixel[1], pixel[2]] == colour)
        .count()
}

impl Window {
    fn open(temp: &Temp, home: &Path) -> Window {
        let mut chrome = Chrome::new(800, 600);
        let viewport = chrome.viewport();
        let host = store::open(
            temp.0.join("session.json"),
            temp.0.join("orders.jsonl"),
            Some(home.to_path_buf()),
            window::opening_view,
            viewport.w as u32,
            viewport.h as u32,
        )
        .expect("open the pair")
        .with_projection(Projection::ThreeD);
        chrome.show_map(host.terrain(), &host.objective_towns());
        if host.session().objective().is_some() && host.orders().is_empty() {
            chrome.open_briefing();
        }
        let clock = SessionClock::new(500, host.session().objective().is_some());
        Window {
            chrome,
            host,
            clock,
        }
    }

    /// One poll of the window, as the binary's loop runs it.
    fn poll(&mut self, poll: &Poll) -> Routed {
        let (routed, _) = window::poll(
            &mut self.chrome,
            &mut self.host,
            &mut self.clock,
            poll,
            &mut |_| false,
        );
        routed
    }

    fn click(&mut self, at: (f32, f32), t_ms: u64) {
        let pressed = self.poll(&pointer(Some(at), true, t_ms));
        assert!(pressed.clicks.is_empty(), "a press is not a click");
        self.poll(&pointer(Some(at), false, t_ms + 40));
    }

    /// A click on a control, at its middle, and the window pixel it was
    /// made at.
    fn click_control(&mut self, control: Control, t_ms: u64) -> (f32, f32) {
        let (x, y) = self
            .chrome
            .rect_of(control)
            .unwrap_or_else(|| panic!("{control:?} is laid out"))
            .centre();
        let at = (x as f32, y as f32);
        self.click(at, t_ms);
        at
    }

    /// The frame the window shows.
    fn frame(&mut self) -> raster2d::Frame {
        let state = self.host.chrome_state(self.clock.paused());
        self.chrome
            .compose(&self.host.frame().expect("drawable"), &state)
    }

    fn orders(&self) -> usize {
        self.host.orders().len()
    }

    fn outcome(&self) -> String {
        self.host.session().outcome().describe()
    }
}

/// The window pixel of a station site the session accepts (`legal`) or
/// refuses, as near a city as the view shows it, the town being focused
/// and the pixel clear of the tool's panel.
fn site(window: &Window, city: &str, legal: bool) -> (f32, f32) {
    let at = window
        .host
        .session()
        .places()
        .iter()
        .find(|place| place.name == city)
        .unwrap_or_else(|| panic!("missing city marker for {city}"))
        .at;
    let terrain = window.host.terrain().expect("Go West! terrain");
    let camera = window.host.camera().expect("3D camera");
    let ground = window.host.ground().expect("3D picking surface");
    let height = raster3d::ground_at(terrain, at[0], at[1]).expect("city on the map");
    let [x, z] = fixed_point(at);
    let (screen_x, screen_y) = camera.pixel([x, (height * 16.0).round() as i64, z]);
    let v = window.chrome.viewport();
    let panel = window.chrome.activity_rect();
    (-12_i32..=12)
        .flat_map(|dx| (-12_i32..=12).map(move |dy| (dx, dy)))
        .filter_map(|(dx, dy)| {
            let x = screen_x.round() + f64::from(dx) * 4.0;
            let y = screen_y.round() + f64::from(dy) * 4.0;
            let point = ground.world(x, y)?;
            if window
                .host
                .session()
                .check_trackside_station(point, 0.0)
                .is_ok()
                != legal
            {
                return None;
            }
            let at_pixel = (x as f32, (y + v.y as f64) as f32);
            if panel
                .is_some_and(|panel| panel.contains(f64::from(at_pixel.0), f64::from(at_pixel.1)))
            {
                return None;
            }
            Some((distance(point, at), at_pixel))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or_else(|| panic!("no station pixel near {city}"))
        .1
}

/// The clicks of the journey, as the native-window smoke path replays
/// them with the real mouse: where to click, and what the window's title
/// then says about the orders and the outcome.
struct Smoke(Vec<String>);

impl Smoke {
    fn step(
        &mut self,
        name: &str,
        at: (f32, f32),
        click: bool,
        capture: Option<&str>,
        window: &Window,
    ) {
        let capture = capture.map_or("null".to_string(), |name| format!("\"{name}\""));
        self.0.push(format!(
            "    {{\"name\": \"{name}\", \"x\": {}, \"y\": {}, \"click\": {click}, \
             \"capture\": {capture}, \"orders\": {}, \"outcome\": \"{}\"}}",
            at.0.round() as i64,
            at.1.round() as i64,
            window.orders(),
            window.outcome()
        ));
    }

    fn write(&self, path: &Path) {
        let text = format!(
            "{{\n  \"size\": \"800x600\",\n  \"steps\": [\n{}\n  ]\n}}\n",
            self.0.join(",\n")
        );
        fs::write(path, text).expect("write the smoke script");
    }
}

/// The *Go West!* journey through the window's visible controls at the
/// baseline size (#315): the briefing, Start, each town by its button, a
/// station beside it by a click on the map, the route by the Route button,
/// the train by Buy, both stops by their buttons and Dispatch, the medal
/// over the world, Save, close and reopen. The rendered feedback and the
/// durable order and digest changes are both checked. With
/// `RT3_SMOKE_SCRIPT` set, the clicks are written there for the
/// native-window smoke path.
#[test]
fn go_west_journey_through_the_visible_controls_is_saved_closed_and_reopened() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the Go West! journey");
        return;
    };
    let temp = Temp::new("go-west-journey");
    succeeded(command(
        &temp,
        &home,
        Action::InitMap {
            map: "Go West!".to_string(),
            months: 324,
            seed: 7,
            costs: false,
        },
    ));
    let log = temp.0.join("orders.jsonl");
    let mut smoke = Smoke(Vec::new());

    // The opening: paused, with the briefing over the map.
    let mut window = Window::open(&temp, &home);
    assert!(window.chrome.briefing_open());
    assert!(window.clock.paused());
    assert_eq!(window.orders(), 0);
    let opening = window.frame();
    let sheet = window.chrome.briefing_rect();
    for (x, y) in [
        (sheet.x + 4, sheet.y + 4),
        (sheet.right() - 4, sheet.y + 4),
        (sheet.right() - 4, sheet.bottom() - 4),
    ] {
        assert_eq!(
            opening.pixel(x as u32, y as u32),
            [64, 38, 26],
            "the briefing's sheet is drawn over the world at ({x}, {y})"
        );
    }

    // Start, then the Station tool by its button.
    let at = window.click_control(Control::Start, 50);
    smoke.step("start", at, true, None, &window);
    assert!(!window.chrome.briefing_open());
    let at = window.click_control(Control::Tool(Tool::Station), 100);
    smoke.step("station-tool", at, true, None, &window);

    // Boston by its button. A site the session refuses is drawn in red
    // and its click is refused: nothing is ordered and nothing is kept.
    let at = window.click_control(Control::Focus(0), 200);
    smoke.step("boston", at, true, None, &window);
    let digest = window.host.session().state_digest();
    let refused = site(&window, "Boston", false);
    window.poll(&pointer(Some(refused), false, 300));
    let refused_frame = window.host.frame().expect("drawable");
    assert!(
        count(&refused_frame, [235, 96, 84]) > 50,
        "in the colour of a refusal"
    );
    smoke.step(
        "boston-refused",
        refused,
        false,
        Some("construction-refusal"),
        &window,
    );
    window.click(refused, 400);
    smoke.step("boston-refused-click", refused, true, None, &window);
    assert_eq!(window.orders(), 0);
    assert!(
        window
            .host
            .message()
            .is_some_and(|message| message.to_lowercase().contains("refused")),
        "{:?}",
        window.host.message()
    );
    assert_eq!(window.host.session().state_digest(), digest);
    // The log holds its header line and one line per order.
    assert_eq!(fs::read_to_string(&log).expect("log").lines().count(), 1);

    // A site it accepts is drawn in green before the click, and the click
    // builds the station.
    let boston = site(&window, "Boston", true);
    window.poll(&pointer(None, false, 500));
    let plain = window.host.frame().expect("drawable");
    window.poll(&pointer(Some(boston), false, 600));
    let preview = window.host.frame().expect("drawable");
    assert_ne!(
        preview.rgba, plain.rgba,
        "the preview is drawn over the world"
    );
    assert!(
        count(&preview, [120, 220, 140]) > 50,
        "in the colour of a site the session accepts"
    );
    smoke.step(
        "boston-preview",
        boston,
        false,
        Some("construction-preview"),
        &window,
    );
    window.click(boston, 700);
    smoke.step("boston-station", boston, true, None, &window);
    assert_eq!(window.orders(), 1);
    assert_eq!(window.host.session().built_stations()[0].serves, ["Boston"]);

    // Buffalo by its button, a station beside it.
    let at = window.click_control(Control::Focus(1), 700);
    smoke.step("buffalo", at, true, None, &window);
    let buffalo = site(&window, "Buffalo", true);
    window.click(buffalo, 800);
    smoke.step("buffalo-station", buffalo, true, None, &window);
    assert_eq!(window.orders(), 2);
    assert_eq!(
        window.host.session().built_stations()[1].serves,
        ["Buffalo"]
    );

    // The Track tool and its Route button.
    let at = window.click_control(Control::Tool(Tool::Track), 900);
    smoke.step("track-tool", at, true, None, &window);
    let at = window.click_control(Control::Route, 1_000);
    smoke.step("route", at, true, None, &window);
    assert_eq!(window.orders(), 3);
    assert_eq!(window.host.session().network().paths().len(), 3);

    // The Train tool: Buy, both stations by their buttons, Dispatch.
    let at = window.click_control(Control::Tool(Tool::Train), 1_100);
    smoke.step("train-tool", at, true, None, &window);
    let at = window.click_control(Control::Buy, 1_200);
    smoke.step("buy", at, true, None, &window);
    assert_eq!(window.orders(), 4);
    let offers = window.chrome.offers().to_vec();
    assert_eq!(
        offers
            .iter()
            .map(|(_, label)| label.as_str())
            .collect::<Vec<_>>(),
        ["Boston", "Buffalo"]
    );
    let at = window.click_control(Control::AddStop(offers[0].0), 1_300);
    smoke.step("stop-boston", at, true, None, &window);
    let at = window.click_control(Control::AddStop(offers[1].0), 1_400);
    smoke.step("stop-buffalo", at, true, Some("route-setup"), &window);
    let railway = window.host.railway();
    assert_eq!(railway.draft.len(), 2);
    assert_eq!(railway.blocked, None, "ready to dispatch");
    let at = window.click_control(Control::Dispatch, 1_500);
    smoke.step("dispatch", at, true, Some("medal"), &window);
    assert_eq!(window.orders(), 5);
    assert_eq!(window.outcome(), "gold in January 1840");

    // The medal is presented over the world.
    let sheet = window.chrome.result_rect().expect("the outcome's sheet");
    let medal = window.frame();
    let lettered = (sheet.x..sheet.right())
        .flat_map(|x| (sheet.y..sheet.bottom()).map(move |y| (x, y)))
        .filter(|(x, y)| medal.pixel(*x as u32, *y as u32) == [255, 222, 130])
        .count();
    assert!(lettered > 100, "the medal's headline");
    let at = window.click_control(Control::Continue, 1_600);
    smoke.step("continue", at, true, None, &window);

    // Save by its button in the file menu; the log holds every order.
    let at = window.click_control(Control::File, 1_650);
    smoke.step("file", at, true, None, &window);
    let at = window.click_control(Control::Save, 1_700);
    smoke.step("save", at, true, Some("saved"), &window);
    let files = window.host.chrome_state(true).files.expect("the pair");
    assert_eq!(files.status.as_deref(), Some("Saved at tick 0"));
    assert_eq!(fs::read_to_string(&log).expect("log").lines().count(), 6);
    let digest = window.host.session().state_digest();

    // Close: the window saves and lets the pair go.
    window.host.save().expect("saved on closing");
    drop(window);

    // Reopen: the date, the railway, the train and the outcome return.
    let mut reopened = Window::open(&temp, &home);
    reopened.poll(&pointer(None, false, 50));
    assert_eq!(reopened.orders(), 5);
    assert_eq!(reopened.host.session().state_digest(), digest);
    assert_eq!(
        reopened
            .host
            .session()
            .date()
            .map(|date| date.to_string())
            .as_deref(),
        Some("January 1840")
    );
    assert_eq!(reopened.host.session().built_stations().len(), 2);
    assert_eq!(reopened.host.session().network().paths().len(), 3);
    assert!(
        reopened.host.session().player_route().is_some(),
        "the train runs"
    );
    assert!(reopened.host.roster().is_some(), "the roster row");
    assert_eq!(reopened.outcome(), "gold in January 1840");
    assert!(!reopened.chrome.briefing_open());
    assert!(
        reopened.chrome.result_rect().is_some(),
        "the medal is presented again"
    );
    let state = reopened.host.chrome_state(true);
    assert!(state
        .outcome
        .as_deref()
        .is_some_and(|o| o.starts_with("gold")));

    if let Some(path) = std::env::var_os("RT3_SMOKE_SCRIPT") {
        smoke.write(Path::new(&path));
    }
}
