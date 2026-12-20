//! The window's controls over a live session (#310): a fresh window's
//! clock, tools and view are worked by clicking the visible controls; a
//! control consumes its own clicks and scrolls; a gesture that begins in
//! the world stays the world's when it crosses a control, and one that
//! begins on a control is never the world's. No display and no private
//! fixture; it cannot skip.

mod common;
use client_core::Tool;
use common::*;
use rt3play::chrome::{Control, Rect};
use rt3play::{Ground, HostKey, PointerState, Poll, Projection};

/// From a fresh window, the visible controls run and pause the clock,
/// choose a tool and switch the view; nothing but the one tick the clock
/// ran reaches the session.
#[test]
fn a_fresh_window_is_worked_by_clicking_its_controls() {
    let mut window = Window::new();
    assert!(window.clock.paused(), "an objective scenario opens paused");
    assert_eq!(window.host.core().tool(), Tool::Select);
    assert_eq!(window.host.projection(), Projection::ThreeD);
    assert_eq!(window.host.session().tick(), 0);

    // Run: the first tick is due one whole tick after the click's release.
    let clicked = window.click_control(Control::Clock { paused: false }, 1_000);
    assert_eq!(clicked.clicks, [Control::Clock { paused: false }]);
    assert!(!window.clock.paused());
    window.poll(&pointer(None, false, 0.0, 1_539));
    assert_eq!(window.host.session().tick(), 0);
    window.poll(&pointer(None, false, 0.0, 1_540));
    assert_eq!(window.host.session().tick(), 1);

    // Pause: no tick, however long the window stays open.
    window.click_control(Control::Clock { paused: true }, 2_000);
    assert!(window.clock.paused());
    window.poll(&pointer(None, false, 0.0, 30_000));
    assert_eq!(window.host.session().tick(), 1);

    // The tools.
    for (tool, t_ms) in [
        (Tool::Track, 30_100),
        (Tool::Station, 30_200),
        (Tool::Train, 30_300),
        (Tool::Select, 30_400),
    ] {
        let clicked = window.click_control(Control::Tool(tool), t_ms);
        assert_eq!(clicked.clicks, [Control::Tool(tool)]);
        assert_eq!(window.host.core().tool(), tool);
    }

    // The view: one session, one view state.
    let view = *window.host.view();
    window.click_control(Control::View(Projection::Planar), 30_500);
    assert_eq!(window.host.projection(), Projection::Planar);
    window.click_control(Control::View(Projection::ThreeD), 30_600);
    assert_eq!(window.host.projection(), Projection::ThreeD);
    assert_eq!(*window.host.view(), view);

    // Nothing was ordered, and the session is the boot session one tick on.
    assert!(window.host.orders().is_empty());
    let mut stepped = session();
    stepped.step_ticks(1);
    assert_eq!(window.host.session().state_digest(), stepped.state_digest());
}

/// The keys reach the actions the controls reach: F2 the Track tool, V
/// the other view, P the clock.
#[test]
fn the_keys_reach_the_same_actions_as_the_controls() {
    let mut clicked = Window::new();
    let mut keyed = Window::new();
    let key = |key| Poll {
        pointer: PointerState::default(),
        keys: vec![key],
        t_ms: 0,
    };

    clicked.click_control(Control::Tool(Tool::Track), 100);
    keyed.host.poll(&key(HostKey::Tool(Tool::Track)));
    assert_eq!(keyed.host.core().tool(), clicked.host.core().tool());

    clicked.click_control(Control::View(Projection::Planar), 200);
    keyed.host.poll(&key(HostKey::ToggleView));
    assert_eq!(keyed.host.projection(), clicked.host.projection());

    // P runs a paused clock and pauses a running one; so do the controls.
    clicked.click_control(Control::Clock { paused: false }, 300);
    keyed.pause_key(300);
    assert!(!keyed.clock.paused() && !clicked.clock.paused());
    clicked.click_control(Control::Clock { paused: true }, 400);
    keyed.pause_key(400);
    assert!(keyed.clock.paused() && clicked.clock.paused());
}

/// A control takes its own clicks and its own scrolls: a click on one
/// drafts nothing, builds nothing and orders nothing, and the wheel over
/// one is no zoom, in the 2D view as in the 3D view.
#[test]
fn a_control_consumes_its_own_clicks_and_scrolls() {
    for projection in [Projection::ThreeD, Projection::Planar] {
        let mut window = Window::in_view(projection);
        window.click_control(Control::Tool(Tool::Track), 100);
        let digest = window.host.session().state_digest();

        for (control, t_ms) in [
            (Control::Tool(Tool::Track), 200),
            (Control::Tool(Tool::Station), 300),
            (Control::Tool(Tool::Train), 400),
            (Control::Clock { paused: true }, 500),
            (Control::View(projection), 600),
            (Control::Tool(Tool::Station), 700),
        ] {
            window.click_control(control, t_ms);
        }
        assert!(
            window.host.orders().is_empty(),
            "{projection:?}: no station, no track"
        );
        assert!(window.host.core().track().draft().is_none());

        // The wheel over a control is the control's; over the world it zooms.
        let zoom = window.host.view().zoom_level();
        let (x, y) = window
            .chrome
            .rect_of(Control::Tool(Tool::Station))
            .expect("a control")
            .centre();
        window.poll(&pointer(Some((x as f32, y as f32)), false, 1.0, 800));
        assert_eq!(window.host.view().zoom_level(), zoom, "{projection:?}");
        window.poll(&pointer(Some(WORLD), false, 1.0, 900));
        assert_ne!(window.host.view().zoom_level(), zoom, "{projection:?}");

        assert!(window.host.orders().is_empty());
        assert_eq!(window.host.session().state_digest(), digest);
    }
}

/// A press that is released over a control a few pixels from where it
/// began is no click either, in the 2D view, where every pixel of the
/// frame is over the world: the release over the control is a release over
/// no world, so it lays nothing.
#[test]
fn a_press_released_over_a_control_a_few_pixels_away_is_no_click() {
    let mut window = Window::in_view(Projection::Planar);
    window.click_control(Control::Tool(Tool::Track), 100);
    // Six pixels: inside the click slop, so only the frame's edge makes
    // the difference. The press is seen over the world; by the next frame
    // the pointer has moved over the control and the button is up. Under
    // the top bar, then over it; beside the side panel, then over it.
    for (from, over) in [
        ((300.0, 30.0), (300.0, 24.0)),
        ((606.0, 300.0), (612.0, 300.0)),
    ] {
        window.poll(&pointer(Some(from), true, 0.0, 200));
        let released = window.poll(&pointer(Some(over), false, 0.0, 220));
        assert!(released.clicks.is_empty());
        assert!(
            window.host.core().track().draft().is_none(),
            "{from:?} to {over:?} laid a point"
        );
        assert!(window.host.orders().is_empty());
    }
    // The same six pixels with both ends over the world are a click, at
    // the press point.
    window.poll(&pointer(Some((300.0, 300.0)), true, 0.0, 300));
    window.poll(&pointer(Some((300.0, 294.0)), false, 0.0, 320));
    let draft = window.host.core().track().draft().expect("a draft");
    assert_eq!(draft.points.len(), 1);
    assert_eq!(
        draft.points[0],
        window
            .host
            .ground()
            .expect("ground")
            .world(300.0, 272.0)
            .expect("over the world")
    );
}

/// A gesture that begins in the world stays the world's when it crosses
/// a control: the drag pans on, and its release over the control is no
/// click of the world and no click of the control.
#[test]
fn a_world_gesture_that_crosses_a_control_ends_as_a_drag() {
    let mut window = Window::new();
    window.click_control(Control::Tool(Tool::Track), 100);
    let (x, y) = window
        .chrome
        .rect_of(Control::Tool(Tool::Select))
        .expect("a control")
        .centre();
    let over = (x as f32, y as f32);

    // A press and release in the world is a click, at the world's own
    // pixel under the window's: the draft's first point.
    let under = window
        .host
        .ground()
        .expect("ground")
        .world(f64::from(WORLD.0), f64::from(WORLD.1 - 28.0))
        .expect("over the world");
    window.click(WORLD, 200);
    let draft = window.host.core().track().draft().expect("a draft");
    assert_eq!(draft.points, [under]);

    // The same press, dragged over a control and released there.
    let centre = window.host.view().centre();
    window.poll(&pointer(Some(WORLD), true, 0.0, 300));
    let moved = window.poll(&pointer(Some(over), true, 0.0, 320));
    assert!(moved.clicks.is_empty());
    let released = window.poll(&pointer(Some(over), false, 0.0, 340));
    assert!(
        released.clicks.is_empty(),
        "the control did not begin the press"
    );
    assert_eq!(
        window
            .host
            .core()
            .track()
            .draft()
            .map(|draft| draft.points.len()),
        Some(1),
        "the release over the control added no point"
    );
    assert!(window.host.orders().is_empty());
    assert_ne!(
        window.host.view().centre(),
        centre,
        "the drag panned the world"
    );
    assert_eq!(window.host.core().tool(), Tool::Track);

    // The Station tool places no station that way either.
    window.click_control(Control::Tool(Tool::Station), 400);
    window.poll(&pointer(Some(WORLD), true, 0.0, 500));
    window.poll(&pointer(Some(over), true, 0.0, 520));
    window.poll(&pointer(Some(over), false, 0.0, 540));
    assert!(window.host.orders().is_empty());
}

/// A gesture that begins on a control is never the world's: dragged into
/// the world, it neither pans nor clicks there, and it is no click of the
/// control when it ends elsewhere.
#[test]
fn a_gesture_that_begins_on_a_control_is_not_the_worlds() {
    let mut window = Window::new();
    window.click_control(Control::Tool(Tool::Track), 100);
    let digest = window.host.session().state_digest();
    let centre = window.host.view().centre();
    let (x, y) = window
        .chrome
        .rect_of(Control::Tool(Tool::Select))
        .expect("a control")
        .centre();

    window.poll(&pointer(Some((x as f32, y as f32)), true, 0.0, 200));
    let moved = window.poll(&pointer(Some(WORLD), true, 0.0, 220));
    assert_eq!(moved.world.pointer, PointerState::default());
    let released = window.poll(&pointer(Some(WORLD), false, 0.0, 240));
    assert!(released.clicks.is_empty());
    assert!(window.host.core().track().draft().is_none());
    assert!(window.host.orders().is_empty());
    assert_eq!(window.host.view().centre(), centre, "no pan");
    assert_eq!(window.host.core().tool(), Tool::Track);
    assert_eq!(window.host.session().state_digest(), digest);
}

/// The layout that is hit-tested is the layout that is drawn: the world
/// is drawn in the viewport as its host draws it, and a click on a
/// control changes the window's frame only where that control is.
#[test]
fn the_window_frame_is_the_world_in_the_viewport_and_the_controls_around_it() {
    let mut window = Window::new();
    let world = window.host.frame().expect("drawable");
    let v = window.chrome.viewport();
    assert_eq!((world.width, world.height), (608, 550));
    let frame = window.frame();
    assert_eq!((frame.width, frame.height), (WIDTH, HEIGHT));
    for (x, y) in [(0, 0), (607, 549), (304, 275), (100, 400), (500, 60)] {
        assert_eq!(
            frame.pixel((v.x + x) as u32, (v.y + y) as u32),
            world.pixel(x as u32, y as u32),
            "the world's ({x}, {y})"
        );
    }

    let changed = |before: &raster2d::Frame, after: &raster2d::Frame| -> Vec<(i64, i64)> {
        (0..i64::from(HEIGHT))
            .flat_map(|y| (0..i64::from(WIDTH)).map(move |x| (x, y)))
            .filter(|(x, y)| {
                before.pixel(*x as u32, *y as u32) != after.pixel(*x as u32, *y as u32)
            })
            .collect()
    };
    let inside = |rects: &[Rect], pixels: &[(i64, i64)]| {
        pixels
            .iter()
            .all(|(x, y)| rects.iter().any(|rect| rect.contains(*x as f64, *y as f64)))
    };
    // A tool: the button that was selected, the one that is, and the
    // selected tool's panel over the world.
    settle(&mut window, 50);
    let before = window.frame();
    window.click_control(Control::Tool(Tool::Track), 100);
    settle(&mut window, 150);
    let moved = changed(&before, &window.frame());
    let panel = window
        .chrome
        .activity_rect()
        .expect("the Track tool's panel");
    // The panel's dark edge stands two pixels outside its rectangle.
    let panel = Rect {
        x: panel.x - 2,
        y: panel.y - 2,
        w: panel.w + 4,
        h: panel.h + 4,
    };
    assert!(
        !moved.is_empty()
            && inside(
                &[
                    rect_of(&window.chrome, Control::Tool(Tool::Select)),
                    rect_of(&window.chrome, Control::Tool(Tool::Track)),
                    panel
                ],
                &moved
            ),
        "{moved:?}"
    );

    // The clock: the button that was selected and the one that is.
    let before = window.frame();
    window.click_control(Control::Clock { paused: false }, 200);
    settle(&mut window, 250);
    let moved = changed(&before, &window.frame());
    assert!(
        !moved.is_empty()
            && inside(
                &[
                    rect_of(&window.chrome, Control::Clock { paused: true }),
                    rect_of(&window.chrome, Control::Clock { paused: false })
                ],
                &moved
            ),
        "{moved:?}"
    );

    // A message: the message bar alone.
    let before = window.frame();
    window.host.poll(&Poll {
        pointer: PointerState::default(),
        keys: vec![HostKey::Undo],
        t_ms: 300,
    });
    assert!(
        window.host.message().is_some(),
        "nothing to undo: a refusal"
    );
    let bar = Rect {
        x: 0,
        y: i64::from(HEIGHT) - 22,
        w: i64::from(WIDTH),
        h: 22,
    };
    let moved = changed(&before, &window.frame());
    assert!(!moved.is_empty() && inside(&[bar], &moved), "{moved:?}");
}
