//! The briefing and the overview map over a live session (#311): from
//! the paused opening, visible controls locate the objective's towns; a
//! town's button and its mark on the overview focus it; a click on the
//! overview moves the view; and switching the projection or inspecting
//! the objective changes neither the simulation tick, the order log nor
//! the selected place. No display and no private fixture; it cannot
//! skip.

mod common;
use client_core::input::InputEvent;
use client_core::view::ZoomLevel;
use client_core::Tool;
use common::*;
use rt3play::chrome::Control;
use rt3play::{HostKey, PointerState, Poll, Projection};

/// The mark of a town on the overview, and the outline of what the
/// viewport shows, are drawn in these colours (the window's palette).
const MARK: [u8; 3] = [236, 232, 220];
const FOOTPRINT: [u8; 3] = [250, 250, 240];

fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

/// The pixels of a frame that differ from another's.
fn changed(before: &raster2d::Frame, after: &raster2d::Frame) -> Vec<(i64, i64)> {
    (0..i64::from(HEIGHT))
        .flat_map(|y| (0..i64::from(WIDTH)).map(move |x| (x, y)))
        .filter(|(x, y)| before.pixel(*x as u32, *y as u32) != after.pixel(*x as u32, *y as u32))
        .collect()
}

/// A fresh objective scenario opens paused, with its briefing over the
/// world and a control for each of its towns. The briefing's Start
/// button dismisses it, and where the sheet was the world takes clicks
/// again.
#[test]
fn the_paused_opening_shows_the_briefing_and_the_towns() {
    let mut window = Window::opened();
    assert!(window.clock.paused(), "an objective scenario opens paused");
    assert!(
        window.chrome.briefing_open(),
        "a fresh one opens with its briefing"
    );
    let towns = window.host.objective_towns();
    assert_eq!(towns.len(), 2);
    for (index, town) in towns.iter().enumerate() {
        let button = window
            .chrome
            .rect_of(Control::Focus(index))
            .expect("a town's button");
        assert_eq!(button.w, town.name.len() as i64 * 12 + 6);
    }
    // The overview map is there, with a mark on each town.
    let map = window.chrome.overview_rect().expect("the overview");
    for town in &towns {
        let (x, y) = window.chrome.overview_pixel(town.at).expect("a mark");
        assert!(
            map.contains(x as f64, y as f64),
            "{} is on the overview",
            town.name
        );
    }

    // The briefing is drawn over the world, and nowhere else but its own
    // control in the top bar.
    let open = window.frame();
    let start = window.chrome.rect_of(Control::Start).expect("Start");
    let on_sheet = (start.right() as f32 + 60.0, start.y as f32 + 10.0);
    window.click_control(Control::Start, 100);
    assert!(!window.chrome.briefing_open());
    let closed = window.frame();
    let moved = changed(&open, &closed);
    assert!(!moved.is_empty());
    let viewport = window.chrome.viewport();
    let briefing = rect_of(&window.chrome, Control::Briefing);
    assert!(
        moved
            .iter()
            .all(|(x, y)| viewport.contains(*x as f64, *y as f64)
                || briefing.contains(*x as f64, *y as f64)),
        "the sheet is drawn over the world: {moved:?}"
    );
    assert!(window.clock.paused(), "Start does not run the clock");
    assert!(window.host.orders().is_empty());

    // While it is shown, a click where the sheet is reaches no world.
    // Once dismissed, the same click is the world's.
    window.click_control(Control::Tool(Tool::Track), 200);
    window.click_control(Control::Briefing, 300);
    assert!(window.chrome.briefing_open());
    window.click(on_sheet, 400);
    assert!(
        window.host.core().track().draft().is_none(),
        "the sheet took the click"
    );
    window.click_control(Control::Start, 500);
    window.click(on_sheet, 600);
    assert!(
        window.host.core().track().draft().is_some(),
        "the world takes the click once the sheet is gone"
    );
    assert!(window.host.orders().is_empty(), "a first point is no order");
}

/// A town's button brings the town to the centre of the view at the play
/// zoom, from farther out and from closer in, and marks it as the
/// selected place. Nothing but the view changes.
#[test]
fn a_town_button_focuses_the_town_and_leaves_the_session_alone() {
    let mut window = Window::opened();
    let towns = window.host.objective_towns();
    let digest = window.host.session().state_digest();
    // Farther out than the play zoom, as the window opens an objective
    // scenario.
    window.host.input(InputEvent::Zoom {
        steps: -2,
        anchor_world: window.host.view().centre(),
    });
    assert_eq!(window.host.view().zoom_level(), ZoomLevel::Overview);

    window.click_control(Control::Focus(0), 100);
    assert!(close(window.host.view().centre(), towns[0].at));
    assert_eq!(window.host.view().zoom_level(), ZoomLevel::Game);
    assert_eq!(window.chrome.selected(), Some(0));

    window.click_control(Control::Focus(1), 200);
    assert!(close(window.host.view().centre(), towns[1].at));
    assert_eq!(window.chrome.selected(), Some(1));

    // From closer in, the button zooms out to the play zoom.
    window.host.input(InputEvent::Zoom {
        steps: 2,
        anchor_world: towns[1].at,
    });
    assert_eq!(window.host.view().zoom_level(), ZoomLevel::Detail);
    window.click_control(Control::Focus(1), 300);
    assert_eq!(window.host.view().zoom_level(), ZoomLevel::Game);
    assert!(close(window.host.view().centre(), towns[1].at));

    // Nothing but the view changed, and a town the objective does not
    // name is refused.
    assert_eq!(window.host.session().tick(), 0);
    assert!(window.host.orders().is_empty());
    assert_eq!(window.host.session().state_digest(), digest);
    assert!(!window.host.focus_town(7));
    assert_eq!(window.chrome.selected(), Some(1));
}

/// Switching the projection, by its controls and by its key, and
/// inspecting the objective change neither the simulation tick, the
/// order log nor the selected place.
#[test]
fn switching_projection_or_inspecting_the_objective_changes_nothing_but_the_view() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 50);
    assert!(
        !window.chrome.briefing_open(),
        "the opening briefing is dismissed"
    );
    window.click_control(Control::Focus(1), 100);
    let (tick, orders, digest, selected) = (
        window.host.session().tick(),
        window.host.orders().len(),
        window.host.session().state_digest(),
        window.chrome.selected(),
    );
    assert_eq!(selected, Some(1));

    window.click_control(Control::View(Projection::Planar), 200);
    assert_eq!(window.host.projection(), Projection::Planar);
    window.host.poll(&Poll {
        pointer: PointerState::default(),
        keys: vec![HostKey::ToggleView],
        t_ms: 250,
    });
    assert_eq!(window.host.projection(), Projection::ThreeD);

    window.click_control(Control::Briefing, 300);
    assert!(window.chrome.briefing_open());
    window.click_control(Control::Start, 400);
    assert!(!window.chrome.briefing_open());

    assert_eq!(window.host.session().tick(), tick);
    assert_eq!(window.host.orders().len(), orders);
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.chrome.selected(), selected);
}

/// The overview map navigates: a click on it moves the view's centre to
/// that point, a press on a town's mark focuses the town, a drag follows
/// the pointer, and none of it reaches the world as input. A world
/// gesture that crosses the overview stays the world's.
#[test]
fn the_overview_moves_the_view_and_reaches_no_world_input() {
    let mut window = Window::new();
    let digest = window.host.session().state_digest();
    let map = window.chrome.overview_rect().expect("the overview");
    let towns = window.host.objective_towns();

    // A click on open ground: the view's centre becomes that point, at
    // the same zoom.
    let at = (
        map.x as f32 + map.w as f32 * 0.25,
        map.y as f32 + map.h as f32 * 0.75,
    );
    let world = window
        .chrome
        .overview_world(f64::from(at.0), f64::from(at.1))
        .expect("a world point");
    let routed = window.click(at, 100);
    assert!(routed.clicks.is_empty());
    assert!(close(window.host.view().centre(), world));
    assert_eq!(window.host.view().zoom_level(), ZoomLevel::Game);
    assert_eq!(window.chrome.selected(), None);

    // A press on a town's mark focuses the town, as its button does.
    let (mx, my) = window.chrome.overview_pixel(towns[0].at).expect("a mark");
    window.click((mx as f32, my as f32), 200);
    assert_eq!(window.chrome.selected(), Some(0));
    assert!(close(window.host.view().centre(), towns[0].at));

    // A drag over the overview moves the view with the pointer, and
    // passing a town's mark focuses nothing.
    let from = (map.x as f32 + 20.0, map.y as f32 + 20.0);
    let to = (map.right() as f32 - 20.0, map.bottom() as f32 - 20.0);
    let (ex, ey) = window.chrome.overview_pixel(towns[1].at).expect("a mark");
    window.poll(&pointer(Some(from), true, 0.0, 300));
    window.poll(&pointer(Some((ex as f32, ey as f32)), true, 0.0, 320));
    window.poll(&pointer(Some(to), true, 0.0, 340));
    window.poll(&pointer(Some(to), false, 0.0, 360));
    let world = window
        .chrome
        .overview_world(f64::from(to.0), f64::from(to.1))
        .expect("a world point");
    assert!(close(window.host.view().centre(), world));
    assert_eq!(
        window.chrome.selected(),
        Some(0),
        "the drag selected nothing"
    );

    // A press on the overview dragged into the world is no world
    // gesture: nothing pans and nothing is clicked there.
    window.click_control(Control::Tool(Tool::Track), 400);
    window.poll(&pointer(Some(from), true, 0.0, 500));
    let centre = window.host.view().centre();
    let dragged = window.poll(&pointer(Some(WORLD), true, 0.0, 520));
    assert_eq!(dragged.world.pointer, PointerState::default());
    let released = window.poll(&pointer(Some(WORLD), false, 0.0, 540));
    assert_eq!(released.world.pointer, PointerState::default());
    assert!(released.clicks.is_empty());
    assert_eq!(window.host.view().centre(), centre);
    assert!(window.host.core().track().draft().is_none());

    // A world gesture that crosses the overview is the world's: it pans,
    // it navigates nothing, and its release over the overview is no click.
    let centre = window.host.view().centre();
    window.poll(&pointer(Some(WORLD), true, 0.0, 600));
    let over = window.poll(&pointer(Some(at), true, 0.0, 620));
    assert!(over.overview.is_none());
    let released = window.poll(&pointer(Some(at), false, 0.0, 640));
    assert!(released.overview.is_none());
    assert!(released.clicks.is_empty());
    assert_ne!(
        window.host.view().centre(),
        centre,
        "the drag panned the world"
    );
    assert!(
        window.host.core().track().draft().is_none(),
        "a drag, not a click"
    );

    assert!(window.host.orders().is_empty());
    assert_eq!(window.host.session().state_digest(), digest);
}

/// The window's frame: the world in the viewport as its host draws it,
/// the overview map in the panel with a mark on each town and the
/// outline of what the viewport shows, and the briefing over the world.
#[test]
fn the_window_frame_shows_the_overview_and_the_camera_footprint() {
    let mut window = Window::new();
    let map = window.chrome.overview_rect().expect("the overview");
    let towns = window.host.objective_towns();
    let world = window.host.frame().expect("drawable");
    let frame = window.frame();
    let v = window.chrome.viewport();
    for (x, y) in [(0, 0), (607, 549), (304, 275), (100, 400)] {
        assert_eq!(
            frame.pixel((v.x + x) as u32, (v.y + y) as u32),
            world.pixel(x as u32, y as u32),
            "the world's ({x}, {y})"
        );
    }

    // The marks are on the overview, over its picture of the map.
    let mut marks = 0;
    for town in &towns {
        let (x, y) = window.chrome.overview_pixel(town.at).expect("a mark");
        assert_eq!(frame.pixel(x as u32, y as u32), MARK, "{}", town.name);
        marks += 1;
    }
    assert_eq!(marks, 2);
    let land = frame.pixel((map.x + 4) as u32, (map.y + 4) as u32);
    assert_ne!(land, MARK);
    assert_ne!(
        land,
        [32, 37, 44],
        "the map's picture is drawn, not the panel"
    );

    // The outline of what the viewport shows is drawn in the overview,
    // and follows the view.
    let outline = |frame: &raster2d::Frame| {
        (map.x..map.right())
            .flat_map(|x| (map.y..map.bottom()).map(move |y| (x, y)))
            .filter(|(x, y)| frame.pixel(*x as u32, *y as u32) == FOOTPRINT)
            .count()
    };
    let drawn = outline(&frame);
    assert!(drawn > 20, "{drawn} pixels of the footprint");
    window.host.look_at([3000.0, 3000.0]);
    let moved = window.frame();
    assert!(outline(&moved) > 20);
    assert_ne!(moved.rgba, frame.rgba, "the footprint moved with the view");
    // The opening view is centred on the map's centre: its outline runs
    // round that point of the overview, a mark on each side of it.
    let (cx, cy) = window
        .chrome
        .overview_pixel([1840.0, 1840.0])
        .expect("a pixel");
    let on_row = |x: i64| frame.pixel(x as u32, cy as u32) == FOOTPRINT;
    let on_column = |y: i64| frame.pixel(cx as u32, y as u32) == FOOTPRINT;
    assert!(
        (map.x..cx).any(on_row) && (cx..map.right()).any(on_row),
        "left and right of the centre"
    );
    assert!(
        (map.y..cy).any(on_column) && (cy..map.bottom()).any(on_column),
        "above and below the centre"
    );
}
