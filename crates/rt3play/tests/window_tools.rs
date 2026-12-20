//! The Station and Track tools through the window's visible controls
//! (#312): clicks through the normal UI place two stations that serve
//! the objective's towns and lay a route between them; a refused or
//! canceled placement leaves the log and the digest unchanged; the
//! preview and the commit use the same picked site; the tool's panel
//! shows the join points, the grade and the manual actions; and no cost
//! is shown while the engine computes none. No display and no private
//! fixture; it cannot skip.

mod common;
use client_core::Tool;
use common::*;
use engine::session::SessionOrder;
use engine::track::{distance, station_points, End, Join};
use rt3play::chrome::Control;
use rt3play::{Ground, Projection};

/// The window pixel whose ground point is nearest a world point, with
/// the view centred on it. `legal` keeps only the pixels where a station
/// would be accepted.
fn pixel_over(window: &mut Window, at: [f64; 2], legal: bool) -> (f32, f32) {
    window.host.look_at(at);
    let ground = window.host.ground().expect("ground");
    let v = window.chrome.viewport();
    let (cx, cy) = (v.w as f64 / 2.0, v.h as f64 / 2.0);
    (-8..=8)
        .flat_map(|dx| (-8..=8).map(move |dy| (dx, dy)))
        .filter_map(|(dx, dy)| {
            let (x, y) = (cx + dx as f64 * 2.0, cy + dy as f64 * 2.0);
            let point = ground.world(x, y)?;
            if legal && window.host.session().check_station(point, 0.0).is_err() {
                return None;
            }
            Some((distance(point, at), (x as f32, (y + v.y as f64) as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("the point is on the map")
        .1
}

/// The window pixel over a world point.
fn pixel(window: &mut Window, at: [f64; 2]) -> (f32, f32) {
    pixel_over(window, at, false)
}

/// The window pixel over a world point on the ground, in the view as it
/// is: the 3D camera's own projection, so the view need not move.
fn pixel_in(window: &Window, at: [f64; 2]) -> (f32, f32) {
    let terrain = window.host.terrain().expect("terrain");
    let height = raster3d::ground_at(terrain, at[0], at[1]).expect("on the map");
    let [x, z] = client_core::scene::fixed_point(at);
    let (x, y) =
        window
            .host
            .camera()
            .expect("camera")
            .pixel([x, (height * 16.0).round() as i64, z]);
    let v = window.chrome.viewport();
    assert!(
        (0.0..v.w as f64).contains(&x) && (0.0..v.h as f64).contains(&y),
        "{at:?} is in the viewport, not at ({x}, {y})"
    );
    (x.round() as f32, (y + v.y as f64).round() as f32)
}

/// A legal station site as near a world point as the view shows.
fn site(window: &mut Window, at: [f64; 2]) -> (f32, f32) {
    pixel_over(window, at, true)
}

/// Two stations through the visible controls: each town's button, the
/// Station tool's button, a site beside the town, a click.
fn two_stations(window: &mut Window) -> [(f32, f32); 2] {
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

/// Clicks through the normal UI — the briefing's Start, the towns'
/// buttons, the Station tool and a site beside each town, then the
/// Track tool and its Route button — place two stations that serve the
/// two objective towns and lay a route between them.
#[test]
fn clicks_through_the_ui_place_two_stations_and_lay_a_route() {
    let mut window = Window::opened();
    two_stations(&mut window);
    let towns = window.host.objective_towns();
    let stations = window.host.session().built_stations().to_vec();
    assert_eq!(stations.len(), 2);
    assert_eq!(
        stations[0].serves,
        [towns[0].name.clone()],
        "{}",
        stations[0].label
    );
    assert_eq!(
        stations[1].serves,
        [towns[1].name.clone()],
        "{}",
        stations[1].label
    );

    window.click_control(Control::Tool(Tool::Track), 800);
    window.click_control(Control::Route, 900);
    let orders: Vec<SessionOrder> = window
        .host
        .orders()
        .iter()
        .map(|timed| timed.order.clone())
        .collect();
    assert_eq!(orders.len(), 3, "{orders:?}");
    assert!(matches!(orders[0], SessionOrder::BuildStation { .. }));
    assert!(matches!(orders[1], SessionOrder::BuildStation { .. }));
    let SessionOrder::BuildTrackPath(path) = &orders[2] else {
        panic!("the third order is the route: {orders:?}");
    };
    // The route runs from the first station to the second.
    let [_, ahead] = station_points(stations[0].at, stations[0].heading);
    let [behind, _] = station_points(stations[1].at, stations[1].heading);
    assert_eq!(path.points.first(), Some(&ahead));
    assert_eq!(path.points.last(), Some(&behind));
    assert_eq!(window.host.session().network().paths().len(), 1);
    // The route was laid without leaving the window, and the tool's
    // panel says so in the message bar.
    assert!(
        window
            .host
            .message()
            .is_some_and(|message| message.contains("Route laid")),
        "{:?}",
        window.host.message()
    );
}

/// A placement the session refuses, and a draft that is canceled, leave
/// the order log and the session digest unchanged; the refusal names
/// itself in the message bar and the tool's panel says what to do next.
#[test]
fn a_refused_or_canceled_placement_leaves_the_log_and_digest_unchanged() {
    let mut window = Window::opened();
    let digest = window.host.session().state_digest();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);

    // Water: the panel says so before the click, and the click is refused.
    let water = pixel(&mut window, WATER);
    window.poll(&pointer(Some(water), false, 0.0, 200));
    let preview = window.host.station_preview().expect("a preview");
    assert_eq!(
        preview.refusal.as_ref().map(|r| r.name()),
        Some("StationInWater")
    );
    let activity = window.host.chrome_state(true).activity;
    assert_eq!(activity.notice.as_deref(), Some("StationInWater"));
    assert_eq!(activity.next.as_deref(), Some("CHOOSE DRY GROUND"));
    window.click(water, 300);
    assert!(window.host.orders().is_empty());
    // The message bar names the refusal in the core's declared form.
    assert!(
        window
            .host
            .message()
            .is_some_and(|message| message.contains("Station(InWater)")),
        "{:?}",
        window.host.message()
    );

    // The house: a station on it is refused by name.
    let house = pixel(&mut window, HOUSE);
    window.poll(&pointer(Some(house), false, 0.0, 400));
    let preview = window.host.station_preview().expect("a preview");
    assert_eq!(
        preview.refusal.as_ref().map(|r| r.name()),
        Some("StationOverlapsBuilding")
    );
    window.click(house, 500);
    assert!(window.host.orders().is_empty());
    assert_eq!(window.host.session().state_digest(), digest);

    // A track draft that is canceled: nothing is ordered, and the digest
    // is the boot session's.
    window.click_control(Control::Tool(Tool::Track), 600);
    let open = pixel(&mut window, [1500.0, 1500.0]);
    window.click(open, 700);
    assert!(window.host.core().track().draft().is_some());
    window.click_control(Control::Cancel, 800);
    assert!(window.host.core().track().draft().is_none());
    assert!(window.host.orders().is_empty());
    assert_eq!(window.host.session().state_digest(), digest);

    // A draft whose commit the session refuses: the draft is kept and
    // nothing is ordered.
    window.click(open, 900);
    let in_water = pixel(&mut window, WATER);
    window.click(in_water, 1_000);
    window.click_control(Control::Commit, 1_100);
    assert!(
        window.host.orders().is_empty(),
        "{:?}",
        window.host.orders()
    );
    assert!(window.host.core().track().draft().is_some());
    assert!(
        window
            .host
            .message()
            .is_some_and(|message| message.contains("InWater")),
        "{:?}",
        window.host.message()
    );
    assert_eq!(window.host.session().state_digest(), digest);
}

/// The preview and the commit use the same picked site: the site the
/// preview showed before the click is the site the session built on.
#[test]
fn the_preview_and_the_commit_use_the_same_picked_site() {
    let mut window = Window::opened();
    let towns = window.host.objective_towns();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Focus(0), 200);
    let pixel = site(&mut window, [towns[0].at[0] + 60.0, towns[0].at[1]]);
    window.poll(&pointer(Some(pixel), false, 0.0, 300));
    let preview = window.host.station_preview().expect("a preview");
    assert_eq!(preview.refusal, None);
    assert_eq!(preview.serves, [towns[0].name.clone()]);
    window.click(pixel, 400);
    let Some(SessionOrder::BuildStation { at, heading }) =
        window.host.orders().first().map(|t| &t.order)
    else {
        panic!("a station was built: {:?}", window.host.orders());
    };
    assert_eq!(*at, preview.at, "the built site is the previewed site");
    assert_eq!(*heading, preview.heading);
    // The station the session built is the previewed footprint.
    let built = &window.host.session().built_stations()[0];
    assert_eq!(built.at, preview.at);
    assert_eq!(built.heading, preview.heading);
    assert_eq!(built.serves, preview.serves);
    // The heading buttons turn the preview: the next site is previewed
    // with the new heading.
    window.click_control(Control::TurnStation(1), 500);
    let other = site(&mut window, [towns[0].at[0] - 60.0, towns[0].at[1]]);
    window.poll(&pointer(Some(other), false, 0.0, 600));
    let turned = window.host.station_preview().expect("a preview");
    assert!((turned.heading - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
    assert_ne!(turned.polygon, preview.polygon);
}

/// The Track tool's panel: the points laid, what a click would snap to,
/// the draft's grade, and the manual actions — Commit, Cancel, Undo and
/// Route — each by its own button.
#[test]
fn the_track_panel_shows_the_join_points_the_grade_and_the_manual_actions() {
    let mut window = Window::opened();
    two_stations(&mut window);
    let stations = window.host.session().built_stations().to_vec();
    window.click_control(Control::Tool(Tool::Track), 800);

    // The join points are the two connection points of each station.
    let [west_behind, west_ahead] = station_points(stations[0].at, stations[0].heading);
    let [east_behind, east_ahead] = station_points(stations[1].at, stations[1].heading);
    let mut joins = window.host.join_points();
    joins.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut expected = [west_behind, west_ahead, east_behind, east_ahead];
    expected.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_eq!(joins, expected);
    let ahead = west_ahead;
    let behind = east_behind;

    // One view holds both stations' points and the ground between them.
    let mid = [(ahead[0] + behind[0]) / 2.0, ahead[1]];
    window.host.look_at(mid);
    let start = pixel_in(&window, ahead);
    let middle = pixel_in(&window, mid);

    // Over open ground the join points and the snap are drawn: a mark on
    // each of the four points a track can join, and one where a click
    // would take.
    window.poll(&pointer(Some(middle), false, 0.0, 850));
    let drawn = window.host.frame().expect("drawable");
    let count = |colour: [u8; 3]| {
        drawn
            .rgba
            .chunks(4)
            .filter(|pixel| [pixel[0], pixel[1], pixel[2]] == colour)
            .count()
    };
    assert_eq!(count([255, 170, 60]), 4 * 25, "a mark on each join point");
    assert_eq!(count([255, 255, 255]), 25, "the point a click would take");

    // Pointing at a station point snaps to it, and the panel says so.
    window.poll(&pointer(Some(start), false, 0.0, 900));
    let preview = window.host.track_preview().expect("a preview");
    assert_eq!(preview.at, ahead);
    assert!(matches!(preview.end, End::Join(Join::Station { .. })));
    let activity = window.host.chrome_state(true).activity;
    assert!(
        activity
            .lines
            .iter()
            .any(|line| line == "SNAP: STATION POINT"),
        "{:?}",
        activity.lines
    );
    assert!(activity
        .lines
        .iter()
        .any(|line| line == "CLICK TO START A PATH"));

    // The click starts the draft there; the panel counts the point.
    window.click(start, 1_000);
    assert_eq!(
        window
            .host
            .core()
            .track()
            .draft()
            .map(|draft| draft.points.len()),
        Some(1)
    );
    assert!(window
        .host
        .chrome_state(true)
        .activity
        .lines
        .iter()
        .any(|line| line == "1 POINT(S) LAID"));

    // Over open ground the panel shows the draft's grade and its band.
    window.poll(&pointer(Some(middle), false, 0.0, 1_100));
    let preview = window.host.track_preview().expect("a preview");
    let (percent, band) = preview.grade.expect("a grade");
    assert!(percent.abs() < 1.0, "{percent}");
    let activity = window.host.chrome_state(true).activity;
    assert!(
        activity
            .lines
            .iter()
            .any(|line| line == &format!("GRADE {percent:.1}% {band:?}")),
        "{:?}",
        activity.lines
    );

    // Cancel drops the draft and orders nothing.
    window.click_control(Control::Cancel, 1_200);
    assert!(window.host.core().track().draft().is_none());
    assert_eq!(window.host.orders().len(), 2);

    // A path laid by clicks from the station's point, and finished by the
    // Commit button, is ordered; Undo then removes it, as an order.
    window.click(start, 1_300);
    window.click(middle, 1_400);
    window.click_control(Control::Commit, 1_500);
    assert_eq!(window.host.orders().len(), 3, "{:?}", window.host.orders());
    let SessionOrder::BuildTrackPath(path) = &window.host.orders()[2].order else {
        panic!("the third order is the path: {:?}", window.host.orders());
    };
    assert_eq!(path.points.first(), Some(&ahead));
    assert_eq!(path.points.len(), 2);
    assert_eq!(window.host.session().network().paths().len(), 1);
    window.click_control(Control::Undo, 1_600);
    assert_eq!(window.host.orders().len(), 4);
    assert!(matches!(
        window.host.orders()[3].order,
        SessionOrder::RemoveLastBuild
    ));
    assert!(window.host.session().network().paths().is_empty());
    // Nothing is left to remove: the message says so and no order is
    // logged.
    window.click_control(Control::Undo, 1_700);
    assert_eq!(window.host.orders().len(), 4);
    assert!(window.host.message().is_some());
}

/// No cost is shown while the engine computes none: the panel has no
/// cost line, and building a station leaves the company's cash as it was.
#[test]
fn no_cost_is_shown_while_the_engine_computes_none() {
    let mut window = Window::opened();
    let towns = window.host.objective_towns();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Focus(0), 200);
    let pixel = site(&mut window, [towns[0].at[0] + 60.0, towns[0].at[1]]);
    window.poll(&pointer(Some(pixel), false, 0.0, 300));
    assert_eq!(window.host.chrome_state(true).activity.cost, None);
    let cash = window.host.session().player().cash;
    window.click(pixel, 400);
    assert_eq!(window.host.orders().len(), 1);
    assert_eq!(
        window.host.session().player().cash,
        cash,
        "building costs nothing"
    );
    assert_eq!(window.host.chrome_state(true).activity.cost, None);
    window.click_control(Control::Tool(Tool::Track), 500);
    assert_eq!(window.host.chrome_state(true).activity.cost, None);
}

/// The previews are drawn over the world's frame: the Station tool's
/// catchment, footprint and connection points in the colour of a site
/// the session would accept or refuse, and they follow the pointer. With
/// the pointer out of the window there is no preview.
#[test]
fn the_previews_are_drawn_over_the_world_and_follow_the_pointer() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);
    let at = pixel(&mut window, [1500.0, 1500.0]);
    settle(&mut window, 200);
    let plain = window.host.frame().expect("drawable");
    let count = |frame: &raster2d::Frame, colour: [u8; 3]| {
        frame
            .rgba
            .chunks(4)
            .filter(|pixel| [pixel[0], pixel[1], pixel[2]] == colour)
            .count()
    };
    assert_eq!(count(&plain, [120, 220, 140]), 0);
    assert_eq!(count(&plain, [235, 96, 84]), 0);

    // A site the session would accept is drawn in the accepted colour.
    window.poll(&pointer(Some(at), false, 0.0, 300));
    let previewed = window.host.frame().expect("drawable");
    assert!(count(&previewed, [120, 220, 140]) > 50);
    // The preview follows the pointer.
    let moved = (at.0 + 40.0, at.1 + 30.0);
    window.poll(&pointer(Some(moved), false, 0.0, 400));
    assert_ne!(window.host.frame().expect("drawable").rgba, previewed.rgba);
    // A site it would refuse is drawn in the refusal colour.
    let water = pixel(&mut window, WATER);
    window.poll(&pointer(Some(water), false, 0.0, 500));
    let refused = window.host.frame().expect("drawable");
    assert!(count(&refused, [235, 96, 84]) > 50);

    // With the pointer out of the window, and the view back where it was,
    // the frame is the world's own.
    window.host.look_at([1500.0, 1500.0]);
    settle(&mut window, 600);
    assert_eq!(window.host.frame().expect("drawable").rgba, plain.rgba);

    // In the 2D view the preview is drawn too.
    window.click_control(Control::View(Projection::Planar), 700);
    let flat = pixel(&mut window, [1500.0, 1500.0]);
    window.poll(&pointer(Some(flat), false, 0.0, 800));
    assert!(count(&window.host.frame().expect("drawable"), [120, 220, 140]) > 50);
}
