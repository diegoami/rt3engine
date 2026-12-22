//! The opening view, the train window with its route map, the live service,
//! the stations' list and following a train (V1, U4, P4, P6, V6, U5), all
//! by pointer polls and with no key. No display and no private fixture.

mod common;
use client_core::view::ZoomLevel;
use client_core::Tool;
use common::*;
use engine::track::distance;
use rt3play::chrome::{Camera, Control, List, MapMove};
use rt3play::{window, Projection};

/// Two stations joined by track, with the train window open.
fn joined() -> Window {
    let mut window = Window::opened();
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window
}

fn stations(window: &Window) -> [usize; 2] {
    let railway = window.host.railway();
    [railway.stations[0].id, railway.stations[1].id]
}

fn dispatched() -> Window {
    let mut window = joined();
    window.click_control(Control::Buy, 1_100);
    for (index, id) in stations(&window).into_iter().enumerate() {
        window.click_control(Control::AddStop(id), 1_200 + 100 * index as u64);
    }
    window.click_control(Control::Dispatch, 1_500);
    window.click_control(Control::Continue, 1_600);
    window
}

/// The pixels of a rectangle.
fn part(window: &mut Window, rect: rt3play::chrome::Rect) -> Vec<[u8; 3]> {
    let frame = window.frame();
    (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
        .map(|(x, y)| frame.pixel(x as u32, y as u32))
        .collect()
}

#[test]
fn a_scenario_opens_over_its_first_town_with_a_site_to_build_on() {
    let session = session();
    let view = window::opening_view(&session);
    let mut window = Window::opened();
    window.click_control(Control::Start, 50);
    let boston = window.host.objective_towns()[0].clone();
    assert_eq!(view.zoom_level(), ZoomLevel::Game);
    assert!(distance(view.centre(), boston.at) < 1.0);

    // The town and a legal site are in the world's view, clear of the strip.
    window.click_control(Control::Focus(0), 100);
    let (x, y) = pixel_in(&window, boston.at);
    assert_eq!(window.chrome.control_at(f64::from(x), f64::from(y)), None);
    let v = window.chrome.viewport();
    let middle = (v.x + v.w / 2) as f64;
    assert!(
        (f64::from(x) - middle).abs() < 4.0,
        "{x} is not at {middle}"
    );
    let at = site(&mut window, boston.at);
    window.click_control(Control::Tool(Tool::Station), 200);
    window.click(at, 300);
    assert_eq!(window.host.orders().len(), 1);
    assert_eq!(window.host.session().tick(), 0);
}

#[test]
fn a_click_on_the_route_map_adds_a_numbered_stop_and_leaves_the_worlds_view() {
    let mut window = joined();
    assert!(window.chrome.train_rect().is_some());
    window.click_control(Control::Buy, 1_100);
    let [west, east] = stations(&window);
    let map = window.chrome.route_map_rect().expect("the route map");
    let view = *window.host.view();

    // The second station first: the order is the player's.
    for (nth, id) in [east, west].into_iter().enumerate() {
        let rect = window
            .chrome
            .controls()
            .into_iter()
            .find(|(control, rect)| {
                *control == Control::AddStop(id) && map.contains(rect.centre().0, rect.centre().1)
            })
            .expect("a marker on the map")
            .1;
        let before = part(&mut window, map);
        let (x, y) = rect.centre();
        window.click((x as f32, y as f32), 1_200 + 100 * nth as u64);
        settle(&mut window, 1_290 + 100 * nth as u64);
        assert_eq!(window.host.railway().draft.len(), nth + 1);
        assert_ne!(part(&mut window, map), before, "the marker is numbered");
    }
    assert_eq!(window.host.railway().draft, [east, west]);
    assert_eq!(*window.host.view(), view, "the world's camera stays");

    // The map's own zoom and pan move only it.
    let before = part(&mut window, map);
    window.click_control(Control::Map(MapMove::In), 1_500);
    settle(&mut window, 1_590);
    assert_ne!(part(&mut window, map), before);
    window.click_control(Control::Map(MapMove::East), 1_600);
    assert_eq!(*window.host.view(), view);
    assert_eq!(
        window.host.orders().len(),
        4,
        "two stations, track, a train"
    );
}

#[test]
fn an_incomplete_route_is_refused_repaired_and_dispatched_with_one_purchase() {
    let mut window = joined();
    window.click_control(Control::Buy, 1_100);
    let [west, east] = stations(&window);
    window.click_control(Control::AddStop(west), 1_200);
    let digest = window.host.session().state_digest();
    window.click_control(Control::Dispatch, 1_300);
    assert_eq!(window.host.session().state_digest(), digest);
    let (reason, remedy) = window.host.railway().blocked.expect("a reason");
    assert!(
        reason.contains("two stops") && remedy.contains("second"),
        "{reason} {remedy}"
    );

    window.click_control(Control::ClearStops, 1_350);
    assert!(window.host.railway().draft.is_empty());
    window.click_control(Control::AddStop(west), 1_370);

    // Leaving keeps the train and drops the stops; coming back takes the
    // train up again.
    window.click_control(Control::LeaveTrain, 1_400);
    assert!(window.chrome.train_rect().is_none());
    window.click_control(Control::Tool(Tool::Train), 1_500);
    assert!(window.host.railway().drafting);
    assert!(window.host.railway().draft.is_empty());
    assert!(
        window.chrome.rect_of(Control::Buy).is_none(),
        "it is bought"
    );

    for (index, id) in [west, east].into_iter().enumerate() {
        window.click_control(Control::AddStop(id), 1_600 + 100 * index as u64);
    }
    window.click_control(Control::RemoveStop, 1_800);
    window.click_control(Control::AddNext, 1_900);
    assert_eq!(window.host.railway().draft, [west, east]);
    window.click_control(Control::Dispatch, 2_000);

    // The window gives way to the live service with both stops.
    assert!(window.chrome.train_rect().is_none());
    let railway = window.host.railway();
    assert_eq!(railway.route.len(), 2);
    assert_eq!(railway.route.iter().filter(|stop| stop.current).count(), 1);
    let orders = window.host.orders();
    assert_eq!(orders.len(), 5, "two stations, track, one train, one route");
}

#[test]
fn a_station_of_the_list_is_found_and_inspecting_orders_nothing() {
    let mut window = dispatched();
    let (digest, orders) = (
        window.host.session().state_digest(),
        window.host.orders().len(),
    );
    window.click_control(Control::List(List::Stations), 2_000);
    assert_eq!(window.chrome.list(), Some(List::Stations));
    let railway = window.host.railway();
    for (index, station) in railway.stations.iter().enumerate() {
        let row = Control::Station(station.id);
        window.click_control(row, 2_100 + 200 * index as u64);
        assert_eq!(window.host.inspected(), Some(station.id));
        let (x, y) = pixel_in(&window, station.at);
        let v = window.chrome.viewport();
        let (cx, cy) = v.centre();
        assert!(
            (f64::from(x) - cx).hypot(f64::from(y) - cy) < 6.0,
            "{} is at {x}, {y}",
            station.name
        );
        assert!(window.chrome.rect_of(row).is_some(), "the list stays open");
    }
    window.click_control(Control::Expand(true), 2_600);
    assert!(window.chrome.rect_of(Control::Expand(false)).is_some());
    window.click_control(Control::Expand(false), 2_700);
    // A click on the list's felt reaches no world.
    let pane = window
        .chrome
        .rect_of(Control::Station(railway.stations[1].id));
    let below = pane.expect("a row").bottom() + 12;
    window.click((500.0, below as f32), 2_800);
    window.click_control(Control::Tool(Tool::Select), 2_900);
    assert_eq!(
        (window.chrome.list(), window.host.inspected()),
        (None, None)
    );
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.orders().len(), orders);
}

#[test]
fn an_empty_list_says_so_and_a_train_not_bought_is_not_followed() {
    let mut window = Window::new();
    window.click_control(Control::List(List::Stations), 100);
    assert!(window.host.railway().stations.is_empty());
    window.click_control(Control::List(List::Trains), 200);
    assert!(window.chrome.rect_of(Control::Follow).is_none());
    window.host.set_following(true);
    assert!(!window.host.following());
}

#[test]
fn a_followed_train_stays_in_the_middle_until_the_map_is_dragged() {
    let mut window = dispatched();
    window.click_control(Control::Follow, 2_000);
    assert!(window.host.following());
    let orders = window.host.orders().len();
    window.click_control(Control::Clock { paused: false }, 2_100);
    let start = window.host.train_at().expect("a train");
    let v = window.chrome.viewport();
    let (mut moved, mut t) = (0.0f64, 2_200);
    for _ in 0..60 {
        t += 500;
        settle(&mut window, t);
        let Some(at) = window.host.train_at() else {
            continue;
        };
        moved = moved.max(distance(at, start));
        let (x, y) = pixel_in(&window, at);
        let (cx, cy) = v.centre();
        assert!(
            (f64::from(x) - cx).abs() < v.w as f64 / 4.0
                && (f64::from(y) - cy).abs() < v.h as f64 / 4.0,
            "the train is at {x}, {y}"
        );
    }
    // Far enough that a view left where it was would have lost it.
    let across = v.w as f64 * window.host.view().world_per_px();
    assert!(moved > across / 2.0, "the train moved {moved} of {across}");
    // Pause holds the view; a zoom keeps following; a drag lets go.
    window.click_control(Control::Clock { paused: true }, t + 100);
    let view = *window.host.view();
    settle(&mut window, t + 5_000);
    assert_eq!(*window.host.view(), view);
    window.click_control(Control::Camera(Camera::ZoomOut), t + 5_100);
    assert!(window.host.following());
    for (step, x) in [300.0f32, 330.0, 380.0].into_iter().enumerate() {
        window.poll(&pointer(
            Some((x, 200.0)),
            true,
            0.0,
            t + 5_200 + 20 * step as u64,
        ));
    }
    settle(&mut window, t + 5_300);
    assert!(!window.host.following());
    assert_eq!(window.host.orders().len(), orders);
    assert_eq!(window.host.projection(), Projection::ThreeD);
}

/// The radar's outline runs round the view: neighbouring points are
/// neighbours on the border, so its lines cross no part of the view.
#[test]
fn the_views_outline_runs_round_the_border() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Focus(0), 100);
    let outline = window.host.view_outline();
    let next = |index: usize| outline[(index + 1) % outline.len()];
    let round: f64 = (0..outline.len())
        .map(|index| distance(outline[index], next(index)))
        .sum();
    let corners = [0, 16, 32, 48].map(|index| outline[index]);
    let sides: f64 = (0..4)
        .map(|index| distance(corners[index], corners[(index + 1) % 4]))
        .sum();
    assert!(round < sides * 1.2, "{round} round a view of {sides}");
}

/// Whatever changes the window's frame changes what the window compares
/// before it draws: a list opened, a row chosen, a map moved, a follow.
#[test]
fn every_change_of_the_controls_is_one_the_window_redraws_for() {
    let mut window = dispatched();
    settle(&mut window, 2_000);
    for (index, control) in [
        Control::List(List::Stations),
        Control::Expand(true),
        Control::Station(stations(&window)[1]),
        Control::List(List::Trains),
        Control::Follow,
        Control::PickTrain,
        Control::Map(MapMove::Out),
        Control::LeaveTrain,
        Control::File,
    ]
    .into_iter()
    .enumerate()
    {
        let t = 5_000 * (index as u64 + 1);
        let before = (window.chrome.shown(), window.frame().rgba);
        window.click_control(control, t);
        settle(&mut window, t + 100);
        assert_ne!(window.frame().rgba, before.1, "{control:?} shows");
        assert_ne!(window.chrome.shown(), before.0, "{control:?}");
    }
}
