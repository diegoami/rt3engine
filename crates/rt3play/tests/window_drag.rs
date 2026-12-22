//! Track laid with one drag (P7, #353), through the window: a press on an end
//! of track, a drag and a release lay a stretch that bends out of the track
//! it leaves; what is not a drag of track is what it was before.

mod common;
use client_core::Tool;
use common::*;
use engine::session::SessionOrder;
use engine::track::{distance, station_track, turn_degrees, Join};
use rt3play::chrome::Control;
use rt3play::{Ground, HostKey, PointerState, Poll};

/// The Track tool over both stations, and the ends that face each other.
fn ready() -> (Window, [f64; 2], [f64; 2]) {
    let mut window = Window::opened();
    two_stations(&mut window);
    window.click_control(Control::Tool(Tool::Track), 800);
    let built = window.host.session().built_stations().to_vec();
    let [_, _, ahead] = station_track(built[0].at, built[0].heading);
    let [behind, _, _] = station_track(built[1].at, built[1].heading);
    window
        .host
        .look_at([(ahead[0] + behind[0]) / 2.0, ahead[1] + 150.0]);
    (window, ahead, behind)
}

fn hold(window: &mut Window, at: (f32, f32), t_ms: u64) {
    window.poll(&pointer(Some(at), true, 0.0, t_ms));
}

fn let_go(window: &mut Window, at: (f32, f32), t_ms: u64) {
    window.poll(&pointer(Some(at), false, 0.0, t_ms));
}

/// The sharpest turn of a line, with the way it leaves and arrives.
fn sharpest(points: &[[f64; 2]]) -> f64 {
    points
        .windows(3)
        .map(|p| turn_degrees(p[0], p[1], p[2]))
        .fold(0.0, f64::max)
}

#[test]
fn a_drag_from_a_station_lays_what_the_preview_shows_and_the_map_stays() {
    let (mut window, ahead, _) = ready();
    let centre = window.host.view().centre();
    let start = pixel_in(&window, ahead);
    let goal = [ahead[0] + 250.0, ahead[1] + 260.0];
    let end = pixel_in(&window, goal);
    hold(&mut window, start, 1_000);
    assert!(!window.host.laying(), "a press alone lays nothing");
    hold(
        &mut window,
        ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0),
        1_050,
    );
    assert!(window.host.laying());
    hold(&mut window, end, 1_100);
    let shown = window.host.scene();
    let panel = window.host.tool_panel();
    assert!(panel.hint.expect("beside the pointer").contains("easy"));
    assert!(window.chrome.pointer_note_rect().is_some());
    assert_eq!(window.host.orders().len(), 2, "nothing until it is let go");
    let_go(&mut window, end, 1_150);

    assert_eq!(window.host.view().centre(), centre, "the map did not move");
    assert_eq!(window.host.orders().len(), 3);
    let SessionOrder::BuildTrackPath(path) = &window.host.orders()[2].order else {
        panic!("a path");
    };
    assert_eq!(
        path.joins,
        [Some(Join::CommittedEnd { path: 0, end: 1 }), None]
    );
    assert_eq!(path.points[0], ahead);
    assert!(distance(*path.points.last().unwrap(), goal) < 6.0);
    // It bends out of the station's track, with no corner anywhere.
    let mut line = vec![[ahead[0] - 100.0, ahead[1]]];
    line.extend(&path.points);
    assert!(path.points.len() > 4 && sharpest(&line) < 11.0, "{line:?}");
    // The preview was that very line.
    let draft = |scene: &client_core::scene::Scene| {
        scene.items.iter().find_map(|item| match item {
            client_core::scene::Item::PlayerTrack {
                centre,
                draft: true,
                ..
            } => Some(centre.clone()),
            _ => None,
        })
    };
    let fixed: Vec<_> = path
        .points
        .iter()
        .map(|at| client_core::scene::fixed_point(*at))
        .collect();
    assert_eq!(draft(&shown), Some(fixed));
    assert_eq!(draft(&window.host.scene()), None, "the tool is idle again");

    // The next drag goes on from the new end, and undo takes one stretch.
    let at = *path.points.last().unwrap();
    let start = pixel_in(&window, at);
    hold(&mut window, start, 2_000);
    hold(&mut window, (start.0 + 40.0, start.1), 2_050);
    let_go(&mut window, (start.0 + 40.0, start.1), 2_100);
    assert_eq!(window.host.orders().len(), 4);
    window.click_control(Control::Undo, 2_300);
    assert_eq!(window.host.session().network().paths().len(), 3);
}

#[test]
fn a_drag_from_one_station_to_the_other_joins_them() {
    let (mut window, ahead, behind) = ready();
    let (start, end) = (pixel_in(&window, ahead), pixel_in(&window, behind));
    hold(&mut window, start, 1_000);
    hold(&mut window, (start.0 + 30.0, start.1), 1_050);
    // Let go near the other end: it snaps to it.
    let_go(&mut window, (end.0 - 6.0, end.1 + 4.0), 1_100);
    assert!(window.host.guide().joined, "{:?}", window.host.notice());
    let SessionOrder::BuildTrackPath(path) = &window.host.orders()[2].order else {
        panic!("a path");
    };
    assert_eq!(*path.points.last().unwrap(), behind);
}

/// A drag that begins on open ground moves the map, and a press and release on
/// an end is still a click that starts a path point by point.
#[test]
fn other_drags_move_the_map_and_a_click_is_a_click() {
    let (mut window, ahead, _) = ready();
    let centre = window.host.view().centre();
    let ground = pixel_in(&window, [ahead[0] + 100.0, ahead[1] + 300.0]);
    hold(&mut window, ground, 1_000);
    hold(&mut window, (ground.0 + 60.0, ground.1), 1_050);
    let_go(&mut window, (ground.0 + 60.0, ground.1), 1_100);
    assert!(distance(window.host.view().centre(), centre) > 50.0);
    assert_eq!(window.host.orders().len(), 2);
    let end = pixel_in(&window, ahead);
    window.click(end, 1_500);
    let draft = window.host.core().track().draft().expect("a draft");
    assert_eq!(draft.points, [ahead]);
    let next = pixel_in(&window, [ahead[0] + 200.0, ahead[1]]);
    window.click(next, 2_500);
    window.click_control(Control::Commit, 3_500);
    assert_eq!(window.host.orders().len(), 3);
}

/// A press on an end, let go a few pixels away over a control, is no click.
#[test]
fn a_press_on_an_end_let_go_over_a_control_is_no_click() {
    let (mut window, ahead, _) = ready();
    // The end lies just under the guide bar.
    let (x, y) = pixel_in(&window, ahead);
    let at = |row: f64| {
        let ground = window.host.ground().expect("ground");
        ground.world(f64::from(x), row).expect("on the map")
    };
    let (now, goal) = (at(f64::from(y) - 28.0), at(3.0));
    let centre = window.host.view().centre();
    window
        .host
        .look_at([centre[0] + now[0] - goal[0], centre[1] + now[1] - goal[1]]);
    let end = pixel_in(&window, ahead);
    assert!((28.0..34.0).contains(&end.1), "{end:?}");
    hold(&mut window, end, 1_000);
    let_go(&mut window, (end.0, 25.0), 1_050);
    assert!(window.host.core().track().draft().is_none());
}

/// Escape, the right button, and letting go over a button or off the map give
/// the drag up: nothing is ordered, nothing is pressed, and the rest of the
/// gesture does nothing.
#[test]
fn a_drag_that_is_given_up_builds_nothing() {
    for how in ["escape", "right", "control"] {
        let (mut window, ahead, _) = ready();
        let digest = window.host.session().state_digest();
        let centre = window.host.view().centre();
        let start = pixel_in(&window, ahead);
        let away = (start.0 + 50.0, start.1 + 30.0);
        hold(&mut window, start, 1_000);
        hold(&mut window, away, 1_050);
        assert!(window.host.laying());
        match how {
            "escape" => {
                window.poll(&Poll {
                    keys: vec![HostKey::Escape],
                    ..pointer(Some(away), true, 0.0, 1_100)
                });
                hold(&mut window, (away.0 + 20.0, away.1), 1_150);
                let_go(&mut window, (away.0 + 20.0, away.1), 1_200);
            }
            "right" => {
                window.poll(&Poll {
                    pointer: PointerState {
                        position: Some(away),
                        primary: true,
                        secondary: true,
                        ..PointerState::default()
                    },
                    keys: Vec::new(),
                    t_ms: 1_100,
                });
                let_go(&mut window, away, 1_200);
            }
            _ => {
                let (x, y) = rect_of(&window.chrome, Control::Route).centre();
                let_go(&mut window, (x as f32, y as f32), 1_200);
            }
        }
        assert!(!window.host.laying(), "{how}");
        assert!(window.host.core().track().draft().is_none(), "{how}");
        assert_eq!(window.host.session().state_digest(), digest, "{how}");
        assert_eq!(window.host.view().centre(), centre, "{how}");
        // The next drag works.
        hold(&mut window, start, 2_000);
        hold(&mut window, away, 2_050);
        let_go(&mut window, away, 2_100);
        assert_eq!(window.host.orders().len(), 3, "{how}");
    }
}

#[test]
fn a_drag_into_water_is_refused_and_says_why() {
    let (mut window, ahead, _) = ready();
    let digest = window.host.session().state_digest();
    let start = pixel_in(&window, ahead);
    let water = pixel_in(&window, WATER);
    hold(&mut window, start, 1_000);
    hold(&mut window, water, 1_050);
    let note = window.host.tool_panel().notice.expect("a refusal");
    assert!(note.to_lowercase().contains("water"), "{note}");
    let_go(&mut window, water, 1_100);
    assert_eq!(window.host.session().state_digest(), digest);
    let said = window.host.notice().expect("why");
    assert!(said.contains("water"), "{said}");
}

/// Held at the edge of the view, the drag moves the map on under it.
#[test]
fn a_drag_at_the_edge_moves_the_map_on() {
    let (mut window, ahead, _) = ready();
    let start = pixel_in(&window, ahead);
    let before = window.host.view().centre();
    hold(&mut window, start, 1_000);
    for step in 0..30 {
        hold(&mut window, (790.0, start.1), 1_050 + step * 16);
    }
    let after = window.host.view().centre();
    assert!(distance(before, after) > 100.0, "{before:?} {after:?}");
    assert!(window.host.laying());
    window.poll(&Poll {
        keys: vec![HostKey::Escape],
        ..pointer(Some((400.0, 200.0)), false, 0.0, 2_000)
    });
    assert_eq!(window.host.orders().len(), 2);
}

/// Track first, as the original is played: the first stretch is dragged over
/// open ground, a station is put on it at each town, and a train wins the
/// medal. Undo takes a station off the track again.
#[test]
fn the_first_track_is_dragged_anywhere_and_stations_are_put_on_it() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Track), 100);
    let towns = window.host.objective_towns();
    let (west, east) = (towns[0].at, towns[1].at);
    window
        .host
        .look_at([(west[0] + east[0]) / 2.0, west[1] + 100.0]);
    let lines = window.host.tool_panel().lines;
    assert!(lines[0].contains("first track"), "{lines:?}");
    let centre = window.host.view().centre();
    let start = pixel_in(&window, [west[0] - 150.0, west[1]]);
    let end = pixel_in(&window, [east[0] + 150.0, east[1]]);
    hold(&mut window, start, 1_000);
    hold(&mut window, end, 1_100);
    assert!(window.host.laying());
    let_go(&mut window, end, 1_200);
    assert_eq!(window.host.view().centre(), centre);
    assert_eq!(window.host.orders().len(), 1, "{:?}", window.host.notice());

    // Off the track by about where the building will stand, either side.
    window.click_control(Control::Tool(Tool::Station), 2_000);
    for (index, (town, side)) in [(west, -45.0), (east, 45.0)].into_iter().enumerate() {
        let at = pixel_in(&window, [town[0], town[1] + side]);
        let t = 3_000 + 1_000 * index as u64;
        window.poll(&pointer(Some(at), false, 0.0, t));
        let preview = window.host.station_preview().expect("a preview");
        assert_eq!(preview.refusal, None);
        let stop = preview.stands_at.expect("on the track");
        assert_eq!(window.host.tool_panel().lines[0], "On your track");
        // On the side the pointer is on.
        assert!((preview.at[1] - stop[1]) * side > 0.0, "{preview:?}");
        window.click(at, t + 100);
        let built = window.host.session().built_stations().last().cloned();
        let built = built.expect("a station");
        assert_eq!((built.at, built.heading), (preview.at, preview.heading));
        assert!(matches!(
            window.host.orders().last().unwrap().order,
            SessionOrder::BuildStationOnTrack { path: 0, .. }
        ));
    }
    assert!(window.host.guide().joined);
    window.click_control(Control::Tool(Tool::Track), 5_900);
    window.click_control(Control::Undo, 6_000);
    assert_eq!(window.host.session().built_stations().len(), 1);
    window.click_control(Control::Tool(Tool::Station), 6_100);
    let at = pixel_in(&window, [east[0], east[1] - 45.0]);
    window.click(at, 7_000);
    window.click_control(Control::Tool(Tool::Train), 8_000);
    window.click_control(Control::Buy, 8_100);
    for (id, _) in window.chrome.offers().to_vec() {
        window.click_control(Control::AddStop(id), 8_200);
    }
    window.click_control(Control::Dispatch, 8_400);
    assert!(window.chrome.result_open(), "the medal");
    // The core and the session agree on the track after all of it.
    assert_eq!(
        window.host.core().track().network(),
        window.host.session().network()
    );
}

/// Route goes on from where the player's own track ended, not from the
/// station's other end.
#[test]
fn route_goes_on_from_the_end_of_the_line() {
    let (mut window, ahead, behind) = ready();
    let start = pixel_in(&window, ahead);
    let goal = pixel_in(&window, [ahead[0] + 200.0, ahead[1]]);
    hold(&mut window, start, 1_000);
    hold(&mut window, goal, 1_050);
    let_go(&mut window, goal, 1_100);
    window.click_control(Control::Route, 2_000);
    let SessionOrder::BuildTrackPath(path) = &window.host.orders()[3].order else {
        panic!("a route");
    };
    assert_eq!(path.joins[0], Some(Join::CommittedEnd { path: 2, end: 1 }));
    assert_eq!(*path.points.last().unwrap(), behind);
    assert!(window.host.guide().joined);
}
