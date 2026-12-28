//! Track laid with one drag (P7, #353), through the window: a press on an end
//! of track, a drag and a release lay a stretch that bends out of the track
//! it leaves; what is not a drag of track is what it was before.

mod common;
use client_core::Tool;
use common::*;
use engine::session::SessionOrder;
use engine::track::{distance, station_track, turn_degrees, End, Join};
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
    assert!(panel.hint.expect("beside the pointer").contains("level"));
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

/// The original lays the part that is on land (`docs/evidence/water-track-played-v1.md`).
#[test]
fn a_drag_into_water_ends_at_the_shore_and_says_so() {
    let (mut window, ahead, _) = ready();
    let start = pixel_in(&window, ahead);
    let water = pixel_in(&window, WATER);
    let orders = window.host.orders().len();
    // Before a drag the pointer over water says that none begins there.
    let_go(&mut window, water, 900);
    let notice = window.host.tool_panel().notice.expect("a refusal");
    assert!(notice.contains("water"), "{notice}");
    hold(&mut window, start, 1_000);
    hold(&mut window, water, 1_050);
    let panel = window.host.tool_panel();
    assert_eq!(panel.notice, None);
    let hint = panel.hint.expect("beside the pointer");
    assert!(hint.ends_with("up to the shore"), "{hint}");
    let said = panel.lines.join("; ");
    assert!(said.contains("cannot end in water"), "{said}");
    let_go(&mut window, water, 1_100);
    assert_eq!(window.host.orders().len(), orders + 1);
    let session = window.host.session();
    let laid = session.network().paths().last().expect("laid");
    let end = *laid.last().unwrap();
    let world = session.track_world();
    use engine::track::TrackWorld;
    assert!(!world.is_water(end), "{end:?}");
    assert!(engine::track::distance(end, WATER) < 1.5 * 92.0, "{end:?}");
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
        assert_eq!(
            window.host.tool_panel().lines[0],
            "Small station on your track"
        );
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

/// The two stations joined, and the middle of the line between them.
fn joined() -> (Window, [f64; 2]) {
    let (mut window, ahead, behind) = ready();
    window.click_control(Control::Route, 800);
    assert!(window.host.guide().joined);
    let path = window.host.session().network().paths().last().unwrap();
    let middle = [(ahead[0] + behind[0]) / 2.0, (ahead[1] + behind[1]) / 2.0];
    let on = |pair: &[[f64; 2]]| engine::track::nearest_on_segment(middle, pair[0], pair[1]);
    let from = path
        .windows(2)
        .map(on)
        .min_by(|a, b| distance(*a, middle).total_cmp(&distance(*b, middle)))
        .unwrap();
    (window, from)
}

/// A drag that begins in the middle of a line lays a branch, which leaves the
/// line without a corner; undo leaves the line as it was (#360).
#[test]
fn a_drag_from_the_middle_of_a_line_lays_a_branch() {
    let (mut window, from) = joined();
    let before = window.host.session().network().clone();
    let start = pixel_in(&window, from);
    window.poll(&pointer(Some(start), false, 0.0, 900));
    let shown = window.host.track_preview().expect("a preview");
    assert!(matches!(shown.end, End::Join(Join::Branch { .. })));
    let end = pixel_in(&window, [from[0] + 200.0, from[1] + 220.0]);
    hold(&mut window, start, 1_000);
    hold(&mut window, end, 1_100);
    assert!(window.host.laying());
    let_go(&mut window, end, 1_200);
    let order = window.host.orders().last().unwrap().order.clone();
    let SessionOrder::BuildTrackPath(branch) = order else {
        panic!("a branch: {:?}", window.host.notice());
    };
    assert!(matches!(branch.joins, [Some(Join::Branch { .. }), None]));
    let session = window.host.session();
    assert_eq!(session.chains().len(), 1);
    assert_eq!(session.chains()[0].lines.len(), 2);
    let Some(Join::Branch { path }) = branch.joins[0] else {
        unreachable!("matched above")
    };
    let way = session.network().branch_ways(path, branch.points[0])[0];
    let lead = turn_degrees(
        [branch.points[0][0] - way[0], branch.points[0][1] - way[1]],
        branch.points[0],
        branch.points[1],
    );
    assert!(lead.min(180.0 - lead) < 11.0, "{lead}");
    assert_eq!(window.host.core().track().network(), session.network());

    window.click_control(Control::Undo, 2_000);
    assert_eq!(*window.host.session().network(), before);
    assert_eq!(*window.host.core().track().network(), before);
}

/// Let go on a line, a drag from a station joins it there. Route does the
/// same for a station that lies beside the line, and the train then runs
/// between the old stations and the new one.
#[test]
fn a_third_station_joins_the_middle_of_the_line() {
    for by_route in [false, true] {
        let (mut window, from) = joined();
        window.click_control(Control::Tool(Tool::Station), 1_000);
        let site = [from[0] - 60.0, from[1] - 420.0];
        window.host.look_at([from[0], from[1] - 200.0]);
        let at = pixel_in(&window, site);
        window.click(at, 2_000);
        let stations = window.host.session().built_stations().to_vec();
        assert_eq!(stations.len(), 3, "{:?}", window.host.notice());
        window.click_control(Control::Tool(Tool::Track), 3_000);
        if by_route {
            window.click_control(Control::Route, 3_500);
        } else {
            let own = station_track(stations[2].at, stations[2].heading);
            let (start, end) = (pixel_in(&window, own[2]), pixel_in(&window, from));
            hold(&mut window, start, 4_000);
            hold(&mut window, end, 4_100);
            let_go(&mut window, end, 4_200);
        }
        let session = window.host.session();
        let SessionOrder::BuildTrackPath(path) = &session.orders().last().unwrap().order else {
            panic!("no track: {:?}", window.host.notice());
        };
        let branches = |join: &Option<Join>| matches!(join, Some(Join::Branch { .. }));
        assert_eq!(path.joins.iter().filter(|join| branches(join)).count(), 1);
        assert_eq!(session.chains().len(), 1, "one railway");
        assert_eq!(session.station_places().len(), 3);

        window.click_control(Control::Tool(Tool::Train), 5_000);
        window.click_control(Control::Buy, 5_100);
        assert_eq!(window.chrome.offers().len(), 3);
        window.click_control(Control::AddStop(stations[0].id), 5_200);
        window.click_control(Control::AddStop(stations[2].id), 5_300);
        window.click_control(Control::Dispatch, 5_400);
        assert!(window.host.session().player_route().is_some());
    }
}

/// The three drags that were tried in the running original at a lone house
/// (`docs/evidence/track-laying-rules-v1.md`), by mouse in the installed *Britain*: one whose
/// straight line leads through it bends round it and goes on to its end; one a cell beside it
/// runs straight; one that ends at it is not laid through it, and says why.
#[test]
fn a_drag_bends_round_a_house() {
    use engine::freight::CELL_UNITS;
    let dir = std::env::temp_dir().join(format!("rt3play-round-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let size = (WIDTH, HEIGHT);
    let Some(mut window) = Installed::open_map(&dir, "Britain", size, true) else {
        eprintln!("RT3_HOME unset; skipping the drag round a house");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    let session = window.host.session();
    let middle = |corners: &[[f64; 2]]| {
        [0, 1].map(|axis| corners.iter().map(|at| at[axis]).sum::<f64>() / corners.len() as f64)
    };
    // A house with nothing else near: the lines beside it are free to both sides.
    let lone = |building: usize| {
        let (kind, corners) = session.building_ground(building)?;
        let at = middle(&corners);
        let line = |up: f64| [-3.0, 3.0].map(|x| [at[0] + x * CELL_UNITS, at[1] + up]);
        let free = |up: f64| {
            let [from, to] = line(up);
            is_clear(session, from, to)
        };
        let open = [-92.0, -60.0, 60.0, 92.0].into_iter().all(free);
        (kind == "House" && !free(0.0) && open).then_some(at)
    };
    let house = (0..2_000).find_map(lone).expect("a house by itself");
    window.click_control(Control::Tool(Tool::Track), 100);
    window.host.look_at(house);
    settle(&mut window, 200);
    let mut drag = |up: f64, to: f64, t_ms: u64| {
        let [from, to] = [-2.5, to].map(|x| [house[0] + x * CELL_UNITS, house[1] + up]);
        let (press, over) = (pixel_in(&window, from), pixel_in(&window, to));
        window.poll(&pointer(Some(press), false, 0.0, t_ms));
        hold(&mut window, press, t_ms + 20);
        hold(&mut window, over, t_ms + 40);
        hold(&mut window, over, t_ms + 60);
        let before = window.host.orders().len();
        let_go(&mut window, over, t_ms + 80);
        let orders = window.host.orders();
        let laid = orders.get(before).map(|one| match &one.order {
            SessionOrder::BuildTrackPath(path) => path.points.clone(),
            SessionOrder::LayTrack { path, .. } => path.points.clone(),
            other => panic!("{other:?}"),
        });
        let said = window.host.notice();
        if laid.is_some() {
            window.click_control(Control::Undo, t_ms + 90);
        }
        (laid, said, to)
    };
    let (through, said, to) = drag(0.0, 2.5, 1_000);
    let through = through.unwrap_or_else(|| panic!("{said:?}"));
    let last = through[through.len() - 1];
    assert!(distance(last, to) < 25.0, "{last:?} for {to:?}");
    let long = engine::track::path_length(&through);
    let straight = distance(through[0], last);
    assert!(long > straight + 1.0 && long < 1.2 * straight, "{long}");
    let (beside, said, _) = drag(92.0, 2.5, 3_000);
    let beside = beside.unwrap_or_else(|| panic!("{said:?}"));
    assert_eq!(beside.len(), 2, "straight: {beside:?}");
    let (at_it, said, _) = drag(0.0, 0.0, 5_000);
    assert_eq!(at_it, None);
    let said = said.expect("why not");
    assert!(said.contains("in the way"), "{said}");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two stations of the installed *Britain*, both south of the Thames: the nearest ends of
/// their track are joined over the river and back, and *Route* looks for the cheapest.
#[test]
fn route_is_not_led_over_a_river_and_back() {
    use engine::session::Look;
    let dir = std::env::temp_dir().join(format!("rt3play-river-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let size = (WIDTH, HEIGHT);
    let Some(window) = Installed::open_map(&dir, "Britain", size, true) else {
        eprintln!("RT3_HOME unset; skipping the way beside a river");
        return;
    };
    let mut session = window.host.session().clone();
    // The first stood 46 to the east, where a house is since `opening` 2.
    for at in [[23_328.0, 8_410.0], [21_422.7, 7_253.4]] {
        let order = SessionOrder::BuildTracksideStation {
            at,
            heading: std::f64::consts::FRAC_PI_4,
            size: Default::default(),
        };
        session.apply(order).expect("a station");
    }
    let ids: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    let world = session.track_world();
    let [exact, cheapest] = [Look::Exact, Look::Cheapest].map(|look| {
        let way = session.way_between_by([ids[0], ids[1]], Default::default(), look);
        way.expect("a way").points
    });
    let wet = |points: &[[f64; 2]]| {
        use engine::track::TrackWorld;
        points.windows(2).any(|leg| {
            let at =
                |part: f64| [0, 1].map(|axis| leg[0][axis] + part * (leg[1][axis] - leg[0][axis]));
            (0..=20).any(|step| world.is_water(at(f64::from(step) / 20.0)))
        })
    };
    assert!(wet(&exact), "the nearest ends are joined over the river");
    assert!(!wet(&cheapest));
    let [before, now] = [&exact, &cheapest].map(|points| session.track_cost(points));
    assert!(now < 0.8 * before, "{now} and {before}");
}

/// A refused site names the building that is in its way and what it costs to clear, for a
/// station and for track, in the installed *Britain*.
#[test]
fn a_refusal_names_the_building_and_the_price_of_its_ground() {
    let dir = std::env::temp_dir().join(format!("rt3play-named-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let size = (WIDTH, HEIGHT);
    let Some(mut window) = Installed::open_map(&dir, "Britain", size, true) else {
        eprintln!("RT3_HOME unset; skipping the building in the way");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    let session = window.host.session();
    let middle = |corners: &[[f64; 2]]| {
        [0, 1].map(|axis| corners.iter().map(|at| at[axis]).sum::<f64>() / corners.len() as f64)
    };
    let (house, cost) = (0..2_000)
        .find_map(|building| {
            let (kind, corners) = session.building_ground(building)?;
            let at = middle(&corners);
            let cost = session.building_at(at)?.cost?;
            (kind == "House").then_some((at, cost))
        })
        .expect("a house");
    let price = format!("clear it for ${:.0}", cost / 1000.0);
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Flexible(false), 150);
    window.host.look_at(house);
    settle(&mut window, 200);
    let at = pixel_in(&window, house);
    window.poll(&pointer(Some(at), false, 0.0, 300));
    let said = window.host.tool_panel();
    assert_eq!(said.notice.as_deref(), Some("In the way: House"));
    let next = said.next.expect("a remedy");
    assert!(next.contains(&price), "{next}: {price}");
}

/// The dial turns toward the nearest town until the player turns it, and stands still in a
/// game's *Locked*: London's station lies along the line to Guildford, south-west of it.
#[test]
fn the_dial_turns_toward_the_next_town_until_it_is_turned() {
    let dir = std::env::temp_dir().join(format!("rt3play-aimed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let size = (WIDTH, HEIGHT);
    let Some(mut window) = Installed::open_map(&dir, "Britain", size, true) else {
        eprintln!("RT3_HOME unset; skipping the dial");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    let places = window.host.session().places();
    let london = places
        .iter()
        .find(|one| one.name == "London")
        .expect("it")
        .at;
    let over = |window: &mut Window, t_ms: u64| {
        window.host.look_at(london);
        let at = pixel_in(window, london);
        window.poll(&pointer(Some(at), false, 0.0, t_ms));
        window.host.core().station_step()
    };
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Flexible(false), 150);
    assert_eq!(over(&mut window, 200), 0, "locked");
    window.click_control(Control::Flexible(true), 250);
    let aimed = over(&mut window, 300);
    assert_eq!(aimed, 3, "by 1,951 west and 1,157 south");
    window.click_control(Control::TurnStation(1), 400);
    assert_eq!(over(&mut window, 500), 4, "the player's own");
}
