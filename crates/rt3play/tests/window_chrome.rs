//! The window's controls over a live session (#310): a fresh window's
//! clock, tools and view are worked by clicking the visible controls; a
//! control consumes its own clicks and scrolls; a gesture that begins in
//! the world stays the world's when it crosses a control, and one that
//! begins on a control is never the world's. No display and no private
//! fixture; it cannot skip.

mod common;
use client_core::Tool;
use common::*;
use engine::session::StationSize;
use rt3play::chrome::{Chrome, Closed, Control, Only, Rect};
use rt3play::skin::Skin;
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
        (Tool::Select, 30_250),
        (Tool::Train, 30_300),
    ] {
        let clicked = window.click_control(Control::Tool(tool), t_ms);
        assert_eq!(clicked.clicks, [Control::Tool(tool)]);
        assert_eq!(window.host.core().tool(), tool);
    }
    // The train window is left by its own button.
    window.click_control(Control::LeaveTrain, 30_400);
    assert_eq!(window.host.core().tool(), Tool::Select);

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
            (Control::Closed(Closed::Stock), 400),
            (Control::Clock { paused: true }, 500),
            (Control::View(projection), 600),
            (Control::File, 620),
            (Control::CloseFile, 640),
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
        // The hammer stands over the lower edge of the world's frame.
        let hammer = rect_of(&window.chrome, Control::Tool(Tool::Station));
        let (x, y) = (hammer.centre().0, hammer.y as f64 + 2.0);
        assert!(window.chrome.viewport().contains(x, y));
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
    // the guide bar, then over it; over the strip's body, which stands on
    // the world's frame, then on it.
    for (from, over) in [
        ((300.0, 30.0), (300.0, 24.0)),
        ((250.0, 389.0), (250.0, 395.0)),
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
        .rect_of(Control::Tool(Tool::Track))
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
        .rect_of(Control::Tool(Tool::Track))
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
    assert_eq!((world.width, world.height), (800, 392));
    let frame = window.frame();
    assert_eq!((frame.width, frame.height), (WIDTH, HEIGHT));
    for (x, y) in [(0, 0), (799, 380), (304, 275), (100, 300), (500, 60)] {
        assert_eq!(
            frame.pixel((v.x + x) as u32, (v.y + y) as u32),
            world.pixel(x as u32, y as u32),
            "the world's ({x}, {y})"
        );
    }

    // The pixels outside the places a change may show in.
    let outside = |rects: &[Rect], pixels: &[(i64, i64)]| -> Vec<(i64, i64)> {
        pixels
            .iter()
            .copied()
            .filter(|(x, y)| !rects.iter().any(|rect| rect.contains(*x as f64, *y as f64)))
            .collect()
    };
    // The help strip: the lower edge of the window.
    let help = Rect {
        x: 0,
        y: 566,
        w: i64::from(WIDTH),
        h: 34,
    };
    // A tool: its hammer, its pane with the tab that closes it, and what
    // the help strip says of it.
    settle(&mut window, 50);
    let before = window.frame();
    window.click_control(Control::Tool(Tool::Track), 100);
    settle(&mut window, 150);
    let moved = changed(&before, &window.frame());
    let panel = window
        .chrome
        .activity_rect()
        .expect("the Track tool's panel");
    assert!(!moved.is_empty());
    assert_eq!(
        outside(
            &[
                rect_of(&window.chrome, Control::Tool(Tool::Select)),
                rect_of(&window.chrome, Control::Tool(Tool::Track)),
                // The original's own place for it passes the felt.
                rect_of(&window.chrome, Control::Undo),
                panel,
                help
            ],
            &moved
        ),
        []
    );

    // The clock: the lamp that was down and the one that is, once the
    // banner over the world is gone.
    let before = window.frame();
    window.click_control(Control::Clock { paused: false }, 200);
    settle(&mut window, 1_800);
    let moved = changed(&before, &window.frame());
    assert!(!moved.is_empty());
    assert_eq!(
        outside(
            &[
                rect_of(&window.chrome, Control::Clock { paused: true }),
                rect_of(&window.chrome, Control::Clock { paused: false })
            ],
            &moved
        ),
        []
    );

    // A message: the help strip alone.
    let before = window.frame();
    window.host.poll(&Poll {
        pointer: PointerState::default(),
        keys: vec![HostKey::Undo],
        t_ms: 1_900,
    });
    assert!(
        window.host.message().is_some(),
        "nothing to undo: a refusal"
    );
    let moved = changed(&before, &window.frame());
    assert!(!moved.is_empty());
    assert_eq!(outside(&[help], &moved), []);
}

/// What nothing but an order, a tick or a tool may change.
fn standing(window: &Window) -> (usize, u64, String, Tool, bool, client_core::view::ViewState) {
    (
        window.host.orders().len(),
        window.host.session().tick(),
        format!("{:?}", window.host.session().state_digest()),
        window.host.core().tool(),
        window.clock.paused(),
        *window.host.view(),
    )
}

/// A control of something this version does not have changes nothing, and
/// neither does the one choice of a group.
#[test]
fn closed_controls_and_only_choices_change_nothing() {
    let mut window = Window::new();
    let mut t_ms = 1_000;
    for (tool, controls) in [
        (
            None,
            vec![
                Control::Closed(Closed::Stock),
                Control::Closed(Closed::Ledger),
                Control::Closed(Closed::Companies),
            ],
        ),
        (
            Some(Tool::Track),
            vec![
                Control::Closed(Closed::StoneBridge),
                Control::Closed(Closed::WoodenBridge),
                Control::Only(Only::SingleTrack),
            ],
        ),
        (
            Some(Tool::Station),
            vec![
                Control::Size(StationSize::Large),
                Control::Size(StationSize::Small),
                Control::Flexible(true),
            ],
        ),
    ] {
        if let Some(tool) = tool {
            window.click_control(Control::Tool(tool), t_ms);
        }
        let before = standing(&window);
        for control in controls {
            t_ms += 1_000;
            let routed = window.click_control(control, t_ms);
            assert_eq!(routed.clicks, [control], "it is hit");
            assert_eq!(standing(&window), before, "{control:?}");
            assert_eq!(window.chrome.banner(), None);
        }
    }
}

/// The file button opens a menu; while it is open a click anywhere else
/// reaches neither the world nor the strip, and Cancel closes it.
#[test]
fn the_file_menu_opens_from_its_button_and_takes_every_click() {
    let mut window = Window::new();
    window.click_control(Control::Tool(Tool::Track), 100);
    let before = standing(&window);
    let radar = window.chrome.overview_rect().expect("the radar").centre();
    let hammer = rect_of(&window.chrome, Control::Tool(Tool::Station)).centre();
    let run = rect_of(&window.chrome, Control::Clock { paused: false }).centre();
    let town = rect_of(&window.chrome, Control::Focus(0)).centre();

    let closed = window.frame();
    window.click_control(Control::File, 200);
    assert!(window.chrome.file_open());
    let menu = window.chrome.file_rect().expect("the menu");
    let open = window.frame();
    let drawn = changed(&closed, &open);
    let over = drawn
        .iter()
        .filter(|(x, y)| menu.contains(*x as f64, *y as f64))
        .count();
    assert!(
        over as i64 > menu.w * menu.h / 2,
        "{over} pixels of the menu"
    );

    for (x, y) in [
        (60.0, 60.0),
        (740.0, 200.0),
        radar,
        hammer,
        run,
        town,
        (menu.x as f64 + 5.0, menu.y as f64 + 5.0),
    ] {
        let routed = window.click((x as f32, y as f32), 1_000);
        assert!(routed.clicks.is_empty(), "({x}, {y})");
        assert_eq!(routed.world.pointer, PointerState::default());
        assert_eq!(routed.overview, None);
        assert_eq!(standing(&window), before, "({x}, {y})");
        assert!(window.host.core().track().draft().is_none());
    }
    window.click_control(Control::CloseFile, 2_000);
    assert!(!window.chrome.file_open());
    assert_eq!(standing(&window), before);
    // The world takes clicks again.
    window.click(WORLD, 3_000);
    assert!(window.host.core().track().draft().is_some());
}

/// The clock's change is said over the world for a moment.
#[test]
fn the_clock_says_that_it_runs_or_is_paused_for_a_moment() {
    let mut window = Window::new();
    for (paused, words, t_ms) in [(false, "Running", 1_000), (true, "Paused", 10_000)] {
        window.click_control(Control::Clock { paused }, t_ms);
        assert_eq!(window.chrome.banner(), Some(words));
        let with = window.frame();
        settle(&mut window, t_ms + 40 + 1_499);
        assert_eq!(window.chrome.banner(), Some(words));
        settle(&mut window, t_ms + 40 + 1_500);
        assert_eq!(window.chrome.banner(), None);
        let v = window.chrome.viewport();
        let gone = changed(&with, &window.frame())
            .iter()
            .filter(|(x, y)| v.contains(*x as f64, *y as f64))
            .count();
        assert!(gone > 100, "{words}: {gone} pixels of the banner");
        // The lamp pressed when it is down already says nothing.
        window.click_control(Control::Clock { paused }, t_ms + 3_000);
        assert_eq!(window.chrome.banner(), None);
    }
}

/// The installation's own layouts: every control whole in the window and
/// hit at its middle, and two of them meet by a sliver at most.
#[test]
fn the_installations_layout_is_hit_tested_as_it_is_drawn() {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; the installation's layout is not checked");
        return;
    };
    let skin = Skin::load(std::path::Path::new(&home)).expect("the installation's art");
    let skin = std::rc::Rc::new(skin);
    for (width, height) in [(800, 600), (1280, 960), (1600, 900)] {
        for tool in [Tool::Select, Tool::Station, Tool::Track] {
            let mut chrome = Chrome::new(width, height).with_skin(std::rc::Rc::clone(&skin));
            chrome.set_tool(tool);
            let controls = chrome.controls();
            for (index, (control, rect)) in controls.iter().enumerate() {
                let name = format!("{width} x {height}, {control:?} {rect:?}");
                assert!(rect.x >= 0 && rect.right() <= i64::from(width), "{name}");
                assert!(rect.y >= 0 && rect.bottom() <= i64::from(height), "{name}");
                let (x, y) = rect.centre();
                assert_eq!(chrome.control_at(x, y), Some(*control), "{name}");
                for (other, with) in &controls[index + 1..] {
                    let w = rect.right().min(with.right()) - rect.x.max(with.x);
                    let h = rect.bottom().min(with.bottom()) - rect.y.max(with.y);
                    let least = rect.w.min(with.w).min(rect.h).min(with.h);
                    assert!(
                        w.min(h) <= least / 3,
                        "{name} and {other:?} {with:?} share {w} x {h}"
                    );
                }
            }
        }
    }
}

/// A sheet has its frame and its felt from the installation: nothing of the world shows through
/// it. Every sheet of the game lost them once, by a wrong bag, and no test saw it.
#[test]
fn nothing_shows_through_a_sheet() {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; the sheets' frame is not checked");
        return;
    };
    let skin = Skin::load(std::path::Path::new(&home)).expect("the installation's art");
    let skin = std::rc::Rc::new(skin);
    for (width, height) in [
        (640, 480),
        (800, 600),
        (1024, 768),
        (1366, 768),
        (1707, 960),
        (2560, 1440),
    ] {
        let mut chrome = Chrome::new(width, height).with_skin(std::rc::Rc::clone(&skin));
        chrome.set_asked(true);
        chrome.open_briefing();
        let v = chrome.viewport();
        let over = |colour| {
            let world = raster2d::Frame::new(v.w as u32, v.h as u32, colour);
            chrome.compose(&world, &Default::default())
        };
        let (red, blue) = (over([255, 0, 0]), over([0, 0, 255]));
        let sheet = chrome.briefing_rect();
        // The page and the posts beside it: above and below the frame is carved.
        let within = |from: i64, size: i64, parts: [i64; 2]| {
            (from + size * parts[0] / 100)..(from + size * parts[1] / 100)
        };
        for y in within(sheet.y, sheet.h, [18, 78]) {
            for x in within(sheet.x, sheet.w, [10, 90]) {
                let at = (x as u32, y as u32);
                let [red, blue] = [&red, &blue].map(|frame| frame.pixel(at.0, at.1));
                // An edge may be soft.
                let same = red.iter().zip(blue).all(|(a, b)| a.abs_diff(b) < 24);
                assert!(
                    same,
                    "{width} x {height}: the world shows at {at:?} of {sheet:?}: {red:?}, {blue:?}"
                );
            }
        }
    }
}
