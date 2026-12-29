//! The guide from town to route (P2), the reasons beside the pointer (P3)
//! and the camera's buttons (V3), through the window's visible controls:
//! what the frame shows and what the session holds are checked apart. No
//! display and no private fixture; it cannot skip.

mod common;
use client_core::input::InputEvent;
use client_core::view::{ZoomLevel, DEFAULT_PITCH, DEFAULT_YAW, PITCH_DEGREES};
use client_core::Tool;
use common::*;
use engine::prices::{LocomotivePrice, Prices};
use engine::session::Session;
use engine::track::{distance, station_track};
use rt3play::chrome::{Camera, Control};
use rt3play::Ground;

/// Whether the lamp of a town in the guide bar is lit in the frame.
fn lit(window: &mut Window, town: usize) -> bool {
    let button = rect_of(&window.chrome, Control::Focus(town));
    count(&window.frame(), button, KEPT) > 20
}

fn next(window: &Window) -> String {
    window.host.guide().next
}

/// Moves the view's content by pixels, as a drag does.
fn shift(window: &mut Window, dx: f64, dy: f64) {
    let (dx_world, dz_world) = window.host.ground().expect("ground").drag(dx, dy);
    window.host.input(InputEvent::Pan { dx_world, dz_world });
}

/// From the opening to the dispatch the guide names the next step, and
/// only what is built moves it on: a refused placement completes nothing,
/// a served town stays marked whatever the view shows, and the Station
/// tool stays selected across both placements.
#[test]
fn the_guide_leads_from_the_first_town_to_the_running_train() {
    let (mut window, _pair) = Window::kept();
    let towns = window.host.objective_towns();
    window.click_control(Control::Start, 50);
    assert_eq!(window.host.guide().served, [false, false]);
    assert!(next(&window).contains("build a station at Westville"));
    assert!(!lit(&mut window, 0) && !lit(&mut window, 1));

    window.click_control(Control::Tool(Tool::Station), 100);
    let searching = next(&window);
    assert!(searching.contains("find Westville"), "{searching}");

    window.click_control(Control::Flexible(false), 150);
    // A refused placement completes nothing.
    let water = pixel(&mut window, WATER);
    window.poll(&pointer(Some(water), false, 0.0, 200));
    window.click(water, 300);
    assert!(window.host.orders().is_empty());
    assert_eq!(next(&window), searching);
    assert_eq!(window.host.guide().served, [false, false]);
    assert!(!lit(&mut window, 0) && !lit(&mut window, 1));

    // The first station: its town is marked, and stays so elsewhere.
    window.click_control(Control::Focus(0), 400);
    let west = site(&mut window, [towns[0].at[0] + 60.0, towns[0].at[1]]);
    window.click(west, 500);
    assert_eq!(window.host.orders().len(), 1);
    assert_eq!(window.host.core().tool(), Tool::Station, "still selected");
    window.click_control(Control::Focus(1), 600);
    window.host.look_at([3300.0, 300.0]);
    settle(&mut window, 650);
    assert_eq!(window.host.guide().served, [true, false]);
    assert!(lit(&mut window, 0) && !lit(&mut window, 1));
    assert!(next(&window).contains("find Eastburg"), "{}", next(&window));

    // The second, without choosing the tool again.
    let east = site(&mut window, [towns[1].at[0] - 60.0, towns[1].at[1]]);
    window.click(east, 700);
    assert_eq!(window.host.orders().len(), 2);
    assert_eq!(window.host.core().tool(), Tool::Station);
    assert!(lit(&mut window, 0) && lit(&mut window, 1));
    assert!(next(&window).contains("track hammer"), "{}", next(&window));
    assert!(!window.host.guide().joined);

    // The route: exactly three orders.
    window.click_control(Control::Tool(Tool::Track), 800);
    assert!(next(&window).contains("Route"), "{}", next(&window));
    window.click_control(Control::Route, 900);
    assert_eq!(window.host.orders().len(), 3, "{:?}", window.host.orders());
    assert!(window.host.guide().joined);
    assert!(next(&window).contains("buy a train"), "{}", next(&window));

    // Saved and loaded, the guide says the same.
    window.click_control(Control::Save, 1_000);
    let before = window.host.guide();
    window.click_control(Control::Reopen, 1_100);
    assert_eq!(window.host.orders().len(), 3);
    assert_eq!(window.host.guide(), before);
    settle(&mut window, 1_150);
    assert!(lit(&mut window, 0) && lit(&mut window, 1));

    // The train: bought, its stops, and on its way.
    window.click_control(Control::Tool(Tool::Train), 1_200);
    assert!(next(&window).contains("Buy"), "{}", next(&window));
    window.click_control(Control::Buy, 1_300);
    assert!(next(&window).contains("stops"), "{}", next(&window));
    assert!(!window.host.guide().running);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 1_400);
    assert!(next(&window).contains("Dispatch"), "{}", next(&window));
    window.click_control(Control::AddStop(offers[1].0), 1_500);
    window.click_control(Control::Dispatch, 1_600);
    assert!(window.host.guide().running);
    assert!(next(&window).contains("line is open"), "{}", next(&window));
    assert_eq!(window.host.orders().len(), 5);
}

/// A station that was just built is not in the way of itself: nothing is refused under
/// the pointer that built it, until it moves on or presses again (#412).
#[test]
fn a_station_just_built_is_not_refused_under_the_pointer() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);
    let at = site(&mut window, [2_600.0, 1_000.0]);
    window.poll(&pointer(Some(at), false, 0.0, 200));
    assert!(window.host.station_preview().is_some());
    window.click(at, 300);
    assert_eq!(window.host.orders().len(), 1);
    for t_ms in [400, 5_000] {
        window.poll(&pointer(Some(at), false, 0.0, t_ms));
        let activity = window.host.chrome_state(true).activity;
        assert_eq!(activity.notice, None);
        assert_eq!(activity.lines[1], "The station is built");
        assert_eq!(window.chrome.pointer_note_rect(), None);
    }
    // A step aside, where it is in the way, and back.
    let aside = (at.0 + 14.0, at.1);
    for (place, t_ms) in [(aside, 6_000), (at, 6_100)] {
        window.poll(&pointer(Some(place), false, 0.0, t_ms));
        assert!(window.host.chrome_state(true).activity.notice.is_some());
        assert!(window.chrome.pointer_note_rect().is_some());
    }
}

/// The clock stands when the first train is sent, and a train that stands looks like a
/// mistake: the next thing to do is to start it (#412).
#[test]
fn a_train_sent_while_the_clock_stands_asks_for_the_clock() {
    // With costs a near town comes first, and the scenario is still open.
    let plain = session();
    let mut rules = *plain.rules();
    rules.company.initial_cash = 1_000_000.0;
    let planet = LocomotivePrice {
        name: "Planet Loco".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    let costs = Session::from_map(plain.world().clone(), 1840, rules)
        .and_then(|one| one.with_places(plain.places().to_vec()))
        .and_then(|one| one.with_objective(plain.objective().expect("one").clone()))
        .and_then(|one| one.with_prices(Prices::new(50_000.0, vec![planet])));
    let mut window = over(costs.expect("a map start"));
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);
    for (at, t_ms) in [([1_060.0, 1_450.0], 200), ([1_060.0, 2_100.0], 300)] {
        let at = site(&mut window, at);
        window.click(at, t_ms);
    }
    window.click_control(Control::Tool(Tool::Track), 800);
    window.click_control(Control::Route, 900);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    let says = |window: &mut Window| {
        let paused = window.clock.paused();
        window.host.chrome_state(paused).guide.next
    };
    assert!(!says(&mut window).contains("clock"), "it has no stops yet");
    // That it has none is what comes next, and is not written as a mistake.
    let whole = rt3play::chrome::Rect {
        x: 0,
        y: 0,
        w: i64::from(WIDTH),
        h: i64::from(HEIGHT),
    };
    settle(&mut window, 1_150);
    assert!(window.host.railway().blocked.is_some());
    assert_eq!(count(&window.frame(), whole, REFUSED), 0);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 1_200);
    window.click_control(Control::AddStop(offers[1].0), 1_300);
    window.click_control(Control::Dispatch, 1_400);
    assert_eq!(
        says(&mut window),
        "Next: start the clock (the yellow lamp)."
    );
    window.click_control(Control::Clock { paused: false }, 1_500);
    assert!(!says(&mut window).contains("clock"), "it runs");
    // A game that has run before is paused for a reason.
    while window.host.session().player().trips == 0 {
        window.host.advance(1);
    }
    window.clock.set_paused(true, 1_600);
    assert!(!says(&mut window).contains("lamp"));
}

/// Over the water the Station tool says why and what to do beside the
/// pointer, whole inside the view even at its edges; the words are gone
/// over good ground, over the strip and with another tool.
#[test]
fn a_refused_site_is_explained_beside_the_pointer() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Flexible(false), 150);
    let digest = window.host.session().state_digest();
    let v = window.chrome.viewport();
    let (across, down) = (v.w as f64 / 2.0 - 8.0, v.h as f64 / 2.0 - 8.0);
    let mut t_ms = 200;
    for (dx, dy) in [
        (0.0, 0.0),
        (-across, 0.0),
        (across, 0.0),
        (0.0, -down),
        (across, -down),
        (-across, -down),
        (across, down - 20.0),
    ] {
        t_ms += 100;
        window.host.look_at(WATER);
        shift(&mut window, dx, dy);
        let at = pixel_in(&window, WATER);
        window.poll(&pointer(Some(at), false, 0.0, t_ms));
        let preview = window.host.station_preview().expect("the candidate stays");
        assert!(preview.refusal.is_some());
        let note = window.chrome.pointer_note_rect().expect("a note");
        assert!(
            note.x >= v.x
                && note.y >= v.y
                && note.right() <= v.right()
                && note.bottom() <= v.bottom(),
            "{note:?} at {at:?}"
        );
        let (x, y) = note.centre();
        let far = (x - f64::from(at.0)).hypot(y - f64::from(at.1));
        assert!(far < 200.0, "{note:?} is {far} from {at:?}");
        assert!(!note.contains(f64::from(at.0), f64::from(at.1)));
        let frame = window.frame();
        assert!(count(&frame, note, REFUSED) > 50, "the reason at {at:?}");
        assert!(
            count(&frame, note, [238, 236, 214]) > 50,
            "the remedy at {at:?}"
        );
    }
    let activity = window.host.chrome_state(true).activity;
    assert_eq!(activity.notice.as_deref(), Some("In the water"));
    assert_eq!(activity.next.as_deref(), Some("Choose dry ground."));

    // Good ground: nothing is refused there, and the note says which town it would serve.
    let water = pixel(&mut window, WATER);
    window.poll(&pointer(Some(water), false, 0.0, 2_000));
    let note = window.chrome.pointer_note_rect().expect("a note");
    let open = pixel(&mut window, [2_600.0, 1_000.0]);
    window.poll(&pointer(Some(open), false, 0.0, 2_100));
    assert_eq!(window.host.station_preview().expect("a site").refusal, None);
    let activity = window.host.chrome_state(true).activity;
    assert_eq!(activity.notice, None);
    assert!(activity.note[0].contains("serve") || activity.note[0].contains("Serves"));
    assert_eq!(count(&window.frame(), note, REFUSED), 0);

    // Over the strip: gone.
    let water = pixel(&mut window, WATER);
    window.poll(&pointer(Some(water), false, 0.0, 2_200));
    assert!(window.chrome.pointer_note_rect().is_some());
    let (x, y) = rect_of(&window.chrome, Control::Tool(Tool::Station)).centre();
    window.poll(&pointer(Some((x as f32, y as f32)), false, 0.0, 2_300));
    assert_eq!(window.chrome.pointer_note_rect(), None);

    // Another tool, the pointer where it was: gone.
    window.poll(&pointer(Some(water), false, 0.0, 2_400));
    assert!(window.chrome.pointer_note_rect().is_some());
    window.host.select_tool(Tool::Select);
    window.poll(&pointer(Some(water), false, 0.0, 2_500));
    assert_eq!(window.chrome.pointer_note_rect(), None);

    assert!(window.host.orders().is_empty());
    assert_eq!(window.host.session().state_digest(), digest);
}

/// A draft that would be refused where the pointer is says so there; over
/// a point it can join it does not.
#[test]
fn a_refused_draft_is_explained_beside_the_pointer_until_it_can_join() {
    let mut window = Window::opened();
    two_stations(&mut window);
    window.click_control(Control::Tool(Tool::Track), 800);
    let stations = window.host.session().built_stations().to_vec();
    let [_, _, ahead] = station_track(stations[0].at, stations[0].heading);
    let [behind, _, _] = station_track(stations[1].at, stations[1].heading);
    let digest = window.host.session().state_digest();
    window
        .host
        .look_at([(ahead[0] + behind[0]) / 2.0, ahead[1] + 200.0]);
    let start = pixel_in(&window, ahead);
    window.click(start, 900);
    assert!(window.host.core().track().draft().is_some());

    let water = pixel_in(&window, WATER);
    window.poll(&pointer(Some(water), false, 0.0, 1_000));
    let refusal = window.host.track_preview().expect("a preview").refusal;
    assert!(refusal.is_some());
    let note = window.chrome.pointer_note_rect().expect("a note");
    assert!(count(&window.frame(), note, REFUSED) > 50);

    let end = pixel_in(&window, behind);
    window.poll(&pointer(Some(end), false, 0.0, 1_100));
    let refusal = window.host.track_preview().expect("a preview").refusal;
    assert_eq!(refusal, None);
    // The note says what the stretch comes to instead.
    let panel = window.host.tool_panel();
    assert!(panel.notice.is_none() && panel.hint.is_some());

    window.click_control(Control::Cancel, 1_200);
    assert_eq!(window.chrome.pointer_note_rect(), None);
    assert_eq!(window.host.orders().len(), 2);
    assert_eq!(window.host.session().state_digest(), digest);
}

/// How far a world point turns round the middle of the view on the screen
/// when a control is clicked, in radians, clockwise.
fn turned(window: &mut Window, control: Control, at: [f64; 2]) -> f64 {
    let angle = |window: &Window| {
        let (x, y) = pixel_in(window, at);
        let (cx, cy) = window.chrome.viewport().centre();
        (f64::from(y) - cy).atan2(f64::from(x) - cx)
    };
    let before = angle(window);
    window.click_control(control, 1_000);
    // It glides there.
    settle(window, 2_000);
    let turn = angle(window) - before;
    turn.sin().atan2(turn.cos())
}

/// The turn buttons turn the map the way they say, on the screen, about
/// the ground in the middle of the view, which stays there.
#[test]
fn the_turn_buttons_turn_the_map_the_way_they_say_about_the_middle() {
    let (right, left) = (
        Control::Camera(Camera::MapRight),
        Control::Camera(Camera::MapLeft),
    );
    let mut window = Window::new();
    let c = window.host.view().centre();
    for (dx, dz) in [(400.0, 0.0), (0.0, 400.0), (-400.0, 0.0), (0.0, -400.0)] {
        let at = [c[0] + dx, c[1] + dz];
        let clockwise = turned(&mut window, right, at);
        assert!((0.05..0.6).contains(&clockwise), "{at:?}: {clockwise}");
        let back = turned(&mut window, left, at);
        assert!((-0.6..-0.05).contains(&back), "{at:?}: {back}");
    }

    // Close up, a quarter turn and a tilt: the ground stays.
    for _ in 0..3 {
        window.click_control(Control::Camera(Camera::ZoomIn), 2_000);
    }
    assert_eq!(window.host.view().zoom_level(), ZoomLevel::Street);
    let v = window.chrome.viewport();
    let middle = |window: &Window| {
        window
            .host
            .ground()
            .expect("ground")
            .world(v.w as f64 / 2.0, v.h as f64 / 2.0)
            .expect("over the map")
    };
    let kept = middle(&window);
    for camera in [Camera::MapRight; 8]
        .into_iter()
        .chain([Camera::Raise, Camera::Raise, Camera::Lower])
        .chain([Camera::MapLeft; 3])
    {
        window.click_control(Control::Camera(camera), 3_000);
        settle(&mut window, 4_000);
        let now = middle(&window);
        let off = distance(now, kept) / window.host.view().world_per_px();
        assert!(off < 3.0, "{camera:?}: {off} pixels off");
    }
}

/// Lower and Raise stop at the lowest and the highest preset, and Zoom at
/// the nearest and the farthest.
#[test]
fn the_camera_stops_at_its_ends() {
    let mut window = Window::new();
    let last = PITCH_DEGREES.len() as u8 - 1;
    for (camera, pitch) in [
        (Camera::Lower, 0),
        (Camera::Raise, last),
        (Camera::Lower, 0),
    ] {
        let mut before = window.host.view().pitch();
        for _ in 0..8 {
            window.click_control(Control::Camera(camera), 1_000);
            let now = window.host.view().pitch();
            assert!(now.abs_diff(before) <= 1, "{before} to {now}");
            before = now;
        }
        assert_eq!(window.host.view().pitch(), pitch, "{camera:?}");
    }
    for (camera, zoom) in [
        (Camera::ZoomIn, ZoomLevel::Street),
        (Camera::ZoomOut, ZoomLevel::Overview),
    ] {
        for _ in 0..8 {
            window.click_control(Control::Camera(camera), 2_000);
        }
        assert_eq!(window.host.view().zoom_level(), zoom);
    }
}

/// Reset brings the town chosen last to the middle of the view, at the
/// play zoom, the usual turn and height, from any view; with no town
/// chosen, the first. None of the camera's buttons reaches the session.
#[test]
fn reset_brings_the_chosen_town_back_from_any_view() {
    let mut window = Window::new();
    let towns = window.host.objective_towns();
    let digest = window.host.session().state_digest();
    let wander = |window: &mut Window, camera: Camera| {
        for camera in [camera, Camera::MapRight, Camera::MapRight, Camera::Raise] {
            window.click_control(Control::Camera(camera), 2_000);
        }
        window.poll(&pointer(Some(WORLD), true, 0.0, 2_100));
        window.poll(&pointer(Some((500.0, 120.0)), true, 0.0, 2_120));
        window.poll(&pointer(Some((500.0, 120.0)), false, 0.0, 2_140));
        assert_ne!(window.host.view().yaw(), DEFAULT_YAW);
        assert_ne!(window.host.view().pitch(), DEFAULT_PITCH);
        assert_ne!(window.host.view().zoom_level(), ZoomLevel::Game);
    };
    for (chosen, expected) in [(None, 0), (Some(1), 1), (Some(0), 0)] {
        for camera in [Camera::ZoomIn, Camera::ZoomOut] {
            if let Some(index) = chosen {
                window.click_control(Control::Focus(index), 1_000);
            }
            wander(&mut window, camera);
            window.click_control(Control::Camera(Camera::Reset), 3_000);
            let view = *window.host.view();
            assert_eq!(view.zoom_level(), ZoomLevel::Game);
            assert_eq!((view.yaw(), view.pitch()), (DEFAULT_YAW, DEFAULT_PITCH));
            let off = from_middle(&window, towns[expected].at);
            assert!(off < 1.5, "{} is {off} pixels off", towns[expected].name);
            assert_eq!(window.chrome.selected(), Some(expected));
        }
    }
    assert!(window.host.orders().is_empty());
    assert_eq!(window.host.session().tick(), 0);
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.core().tool(), Tool::Select);
}
