//! The layout, its hit test and its drawing, without an installation: the
//! same places and words serve a window with one.

use super::paint::{INK, NOTE, REFUSED};
use super::*;
use crate::options::Options;
use engine::session::StationSize;
use raster2d::Frame;

const TRACK: Control = Control::Tool(Tool::Track);
const STATION: Control = Control::Tool(Tool::Station);
const TRAIN: Control = Control::Tool(Tool::Train);
const SELECT: Control = Control::Tool(Tool::Select);
const RUN: Control = Control::Clock { paused: false };
const PAUSE: Control = Control::Clock { paused: true };
const STOCK: Control = Control::Closed(Closed::Stock);

/// The sizes every layout is checked at.
const SIZES: [(u32, u32); 3] = [(800, 600), (1280, 960), (1600, 900)];
/// The world's colour in the frames composed here.
const SKY: Rgb = [10, 20, 30];
/// A window pixel over the open world of an 800 x 600 window.
const WORLD: (f32, f32) = (300.0, 200.0);
/// The palette, repeated: a colour changed by accident fails here.
const WOOD: Rgb = [64, 38, 26];
const FELT: Rgb = [24, 78, 48];
const KEPT: Rgb = [132, 226, 150];
const BRASS: Rgb = [214, 192, 112];
const BRASS_DOWN: Rgb = [170, 146, 74];
const FOOTPRINT: Rgb = [250, 250, 240];
const TOWN: Rgb = [236, 236, 236];

/// A 24 x 32 cell terrain, rising to the north-east, with a water corner
/// in the north-west.
fn terrain() -> TerrainLayer {
    let (rows, cols) = (24, 32);
    TerrainLayer {
        rows,
        cols,
        heights: (0..rows * cols)
            .map(|index| {
                let (row, col) = (index / cols, index % cols);
                (10 + row + col) as i64 * 16
            })
            .collect(),
        water: (0..rows * cols)
            .map(|index| {
                let (row, col) = (index / cols, index % cols);
                row > rows - 6 && col < 6
            })
            .collect(),
        by_cell: false,
    }
}

fn towns() -> Vec<Town> {
    vec![
        Town {
            name: "Westville".to_string(),
            at: [200.0, 400.0],
        },
        Town {
            name: "Eastburg".to_string(),
            at: [2400.0, 1800.0],
        },
    ]
}

fn mapped_in(width: u32, height: u32) -> Chrome {
    let mut chrome = Chrome::new(width, height);
    chrome.show_map(Some(&terrain()), &towns());
    chrome
}

/// A window over the map, with the briefing closed.
fn mapped() -> Chrome {
    mapped_in(800, 600)
}

fn at(chrome: &Chrome, control: Control) -> (f32, f32) {
    let (x, y) = chrome.rect_of(control).expect("a control").centre();
    (x as f32, y as f32)
}

fn poll(position: Option<(f32, f32)>, primary: bool, t_ms: u64) -> Poll {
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

/// A press and a release over the same pixel.
fn click(chrome: &mut Chrome, position: (f32, f32)) -> Routed {
    let pressed = chrome.route(&poll(Some(position), true, 100));
    let released = chrome.route(&poll(Some(position), false, 140));
    assert!(pressed.clicks.is_empty(), "a press is not a click");
    released
}

fn world(chrome: &Chrome) -> Frame {
    let v = chrome.viewport();
    Frame::new(v.w as u32, v.h as u32, SKY)
}

fn shown(chrome: &Chrome, state: &ChromeState) -> Frame {
    chrome.compose(&world(chrome), state)
}

fn pixels(rect: Rect) -> impl Iterator<Item = (u32, u32)> {
    (rect.y..rect.bottom())
        .flat_map(move |y| (rect.x..rect.right()).map(move |x| (x as u32, y as u32)))
}

/// How many pixels of a rectangle have a colour.
fn count(frame: &Frame, rect: Rect, colour: Rgb) -> usize {
    pixels(rect)
        .filter(|(x, y)| frame.pixel(*x, *y) == colour)
        .count()
}

/// How many pixels of a rectangle differ between two frames.
fn changes(before: &Frame, after: &Frame, rect: Rect) -> usize {
    pixels(rect)
        .filter(|(x, y)| before.pixel(*x, *y) != after.pixel(*x, *y))
        .count()
}

fn whole(chrome: &Chrome) -> Rect {
    let (w, h) = chrome.size();
    Rect {
        x: 0,
        y: 0,
        w: i64::from(w),
        h: i64::from(h),
    }
}

fn apart(a: Rect, b: Rect) -> bool {
    a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y
}

/// Whether a rectangle lies whole inside another.
fn within(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

fn help(chrome: &mut Chrome, control: Control) -> (String, String) {
    chrome.route(&poll(Some(at(chrome, control)), false, 0));
    assert_eq!(chrome.hover(), Some(control));
    let ((title, _), (words, _)) = chrome.help_text(&ChromeState::default());
    (title, words)
}

fn scenario() -> ChromeState {
    ChromeState {
        paused: true,
        date: Some("January 1840".to_string()),
        cash: Some("$200K".to_string()),
        scenario: Some("Go West!".to_string()),
        objective: Some("Connect Westville and Eastburg".to_string()),
        medals: vec![
            "Gold by 1856".to_string(),
            "Silver by 1861".to_string(),
            "Bronze by 1866".to_string(),
        ],
        guide: Guide {
            served: vec![false, false],
            next: "Next: build a station at Westville.".to_string(),
            ..Guide::default()
        },
        outcome: Some("pending".to_string()),
        ..ChromeState::default()
    }
}

/// The world's view is the window between the guide bar and the strip, as
/// wide as the window and larger than all the rest together.
#[test]
fn the_viewport_is_the_window_between_the_bar_and_the_strip() {
    let rect = |x, y, w, h| Rect { x, y, w, h };
    for ((width, height), expected) in SIZES.into_iter().zip([
        rect(0, 28, 800, 392),
        rect(0, 45, 1280, 627),
        rect(0, 42, 1600, 588),
    ]) {
        let v = Chrome::new(width, height).viewport();
        assert_eq!(v, expected, "{width} x {height}");
        assert!(2 * v.w * v.h > i64::from(width) * i64::from(height));
    }
    let smallest = Chrome::new(Chrome::MIN_WIDTH, Chrome::MIN_HEIGHT);
    assert_eq!(smallest.viewport(), rect(0, 22, 640, 314));
    // A window smaller than the chrome still has a viewport.
    let tiny = Chrome::new(100, 30).viewport();
    assert!(tiny.w >= 1 && tiny.h >= 1);
}

/// Every state the window can be in, at a size.
fn states(width: u32, height: u32) -> Vec<(String, Chrome)> {
    let mut states = vec![("plain".to_string(), Chrome::new(width, height))];
    for tool in [Tool::Select, Tool::Station, Tool::Track, Tool::Train] {
        let mut chrome = mapped_in(width, height);
        chrome.set_tool(tool);
        states.push((format!("{tool:?}"), chrome.clone()));
        chrome.set_offers(&[(7, "Westville".to_string()), (9, "Eastburg".to_string())]);
        states.push((format!("{tool:?} at work"), chrome));
    }
    let mut chrome = mapped_in(width, height);
    chrome.open_briefing();
    states.push(("briefing".to_string(), chrome));
    let mut chrome = mapped_in(width, height);
    chrome.set_outcome(Some("Gold medal"), Some("gold in January 1840"));
    states.push(("outcome".to_string(), chrome));
    let mut chrome = mapped_in(width, height);
    chrome.file = true;
    states.push(("file menu".to_string(), chrome));
    states
}

/// Every control is whole inside the window and is hit from its first
/// pixel to its last, unless a sheet covers it; no two share a pixel; and
/// none but a sheet's own is over the open world.
#[test]
fn the_layout_drawn_is_the_layout_hit_tested() {
    for (width, height) in SIZES.into_iter().chain([(640, 480)]) {
        for (name, chrome) in states(width, height) {
            let name = format!("{width} x {height}, {name}");
            let sheet = chrome
                .file_rect()
                .or(chrome.result_rect())
                .or(chrome.briefing_open().then(|| chrome.briefing_rect()))
                .or(chrome.train_rect());
            let service: Vec<Control> = chrome
                .train_controls()
                .into_iter()
                .map(|placed| placed.control)
                .collect();
            let own = |control: Control| {
                if chrome.file_open() {
                    places::FILE.contains(&control)
                } else {
                    matches!(control, Control::Start | Control::Continue)
                        || service.contains(&control)
                }
            };
            let placed = chrome.controls();
            assert!(placed.len() >= 26, "{name}: {} controls", placed.len());
            for (index, (control, rect)) in placed.iter().enumerate() {
                assert!(rect.w >= 7 && rect.h >= 7, "{name}: {control:?} {rect:?}");
                assert!(
                    within(whole(&chrome), *rect),
                    "{name}: {control:?} {rect:?}"
                );
                let covered = !own(*control)
                    && (chrome.file_open() || sheet.is_some_and(|sheet| !apart(sheet, *rect)));
                if covered {
                    continue;
                }
                let (x, y) = rect.centre();
                assert_eq!(chrome.control_at(x, y), Some(*control), "{name}");
                if service.contains(control) {
                    // The original's own rectangles meet in its train
                    // window, where the one drawn last is on top.
                    continue;
                }
                for (x, y) in [
                    (rect.x as f64, rect.y as f64),
                    (rect.right() as f64 - 0.5, rect.bottom() as f64 - 0.5),
                ] {
                    assert_eq!(
                        chrome.control_at(x, y),
                        Some(*control),
                        "{name}: ({x}, {y}) of {control:?}"
                    );
                }
                if let Some(sheet) = sheet.filter(|_| own(*control)) {
                    assert!(within(sheet, *rect), "{name}: {control:?} is on its sheet");
                } else {
                    // The strip's body stands over the world's lower edge.
                    let strip = chrome.board.y + 0.58 * chrome.board.h;
                    assert!(
                        rect.bottom() <= chrome.viewport().y || rect.y as f64 >= strip,
                        "{name}: {control:?} is over the open world"
                    );
                }
                for (other, other_rect) in &placed[index + 1..] {
                    assert!(
                        own(*control) != own(*other) || apart(*rect, *other_rect),
                        "{name}: {control:?} {rect:?} and {other:?} {other_rect:?} overlap"
                    );
                }
            }
            let (x, y) = chrome.viewport().centre();
            let open = chrome.region_at(x, y).is_none();
            assert_eq!(open, sheet.is_none(), "{name}: the middle of the world");
        }
    }
}

/// The baseline window's controls, pixel for pixel, as the original's
/// layout has them (`docs/evidence/ui-widget-art-v1.md`).
#[test]
fn the_baseline_window_lays_its_controls_out_at_fixed_pixels() {
    let chrome = mapped();
    let rect = |x, y, w, h| Some(Rect { x, y, w, h });
    assert_eq!(chrome.rect_of(TRACK), rect(191, 402, 38, 39));
    assert_eq!(chrome.rect_of(STATION), rect(229, 402, 38, 39));
    assert_eq!(chrome.rect_of(TRAIN), rect(268, 402, 38, 39));
    assert_eq!(chrome.rect_of(STOCK), rect(229, 492, 38, 39));
}

#[test]
fn a_click_is_a_press_and_a_release_over_the_same_control() {
    let mut chrome = mapped();
    for control in [
        TRACK,
        STATION,
        RUN,
        PAUSE,
        Control::File,
        Control::Focus(1),
        Control::View(Projection::ThreeD),
        Control::Camera(Camera::Reset),
    ] {
        let position = at(&chrome, control);
        assert_eq!(click(&mut chrome, position).clicks, [control]);
    }
    // A press that ends over another control, or over the world, is not a
    // click.
    let (track, train) = (at(&chrome, TRACK), at(&chrome, TRAIN));
    chrome.route(&poll(Some(track), true, 100));
    let released = chrome.route(&poll(Some(train), false, 140));
    assert!(released.clicks.is_empty());
    chrome.route(&poll(Some(track), true, 200));
    let released = chrome.route(&poll(Some(WORLD), false, 240));
    assert!(released.clicks.is_empty());
    // And a release in the world is not a click of the world either: the
    // world saw nothing of the gesture.
    assert_eq!(released.world.pointer, PointerState::default());
}

#[test]
fn a_gesture_that_begins_on_a_control_is_not_the_worlds() {
    let mut chrome = mapped();
    let track = at(&chrome, TRACK);
    let pressed = chrome.route(&poll(Some(track), true, 100));
    assert_eq!(pressed.world.pointer, PointerState::default());
    assert_eq!(chrome.pressed(), Some(TRACK));
    // Dragged into the world: the world still sees nothing.
    let moved = chrome.route(&poll(Some(WORLD), true, 120));
    assert_eq!(moved.world.pointer, PointerState::default());
    let released = chrome.route(&poll(Some(WORLD), false, 140));
    assert!(released.clicks.is_empty());
    assert_eq!(released.world.pointer, PointerState::default());
    assert_eq!(chrome.pressed(), None);
    assert_eq!(chrome.hover(), None);
}

#[test]
fn a_world_gesture_that_crosses_a_control_stays_the_worlds() {
    let mut chrome = mapped();
    let in_world = chrome.route(&poll(Some(WORLD), true, 100));
    assert!(in_world.world.pointer.primary);
    assert_eq!(in_world.world.pointer.position, Some((300.0, 172.0)));
    assert_eq!(chrome.pressed(), None);
    // Over the track hammer: still the world's press, in the world's
    // pixels, so that the drag goes on.
    let track = at(&chrome, TRACK);
    let over = chrome.route(&poll(Some(track), true, 120));
    assert!(over.world.pointer.primary);
    assert!(over.clicks.is_empty());
    assert_eq!(over.world.pointer.position, Some((track.0, track.1 - 28.0)));
    assert_eq!(
        chrome.hover(),
        None,
        "a control under a world gesture is not hovered"
    );
    // Released there: over no world, and no click of the control.
    let released = chrome.route(&poll(Some(track), false, 140));
    assert!(released.clicks.is_empty());
    assert!(!released.world.pointer.primary);
    let (x, y) = released.world.pointer.position.expect("a position");
    assert!(x < 0.0 && y < 0.0, "off the world's frame, not ({x}, {y})");
}

/// The strip and the sheets stand over a part of the world's frame. What
/// is under them is no world: neither the wheel nor the pointer reaches it.
#[test]
fn the_wheel_and_the_pointer_do_not_reach_the_world_under_the_chrome() {
    let wheel = |position| Poll {
        pointer: PointerState {
            position: Some(position),
            wheel: 1.0,
            ..PointerState::default()
        },
        ..Poll::default()
    };
    let mut chrome = mapped();
    chrome.set_tool(Tool::Track);
    let hammer = chrome.rect_of(TRACK).expect("the hammer");
    let tab = chrome.rect_of(SELECT).expect("the pane's close tab");
    let radar = chrome.of_place(&places::RADAR);
    let v = chrome.viewport();
    let mut briefed = mapped();
    briefed.open_briefing();
    let sheet = briefed.briefing_rect().centre();
    for (chrome, (x, y)) in [
        (&mut chrome, (hammer.x as f64 + 5.0, hammer.y as f64 + 2.0)),
        (
            &mut mapped_with_track(),
            (tab.x as f64 + 2.0, tab.y as f64 + 2.0),
        ),
        (&mut mapped(), (radar.x as f64 + 5.0, radar.y as f64 + 5.0)),
        (&mut briefed, sheet),
    ] {
        assert!(v.contains(x, y), "({x}, {y}) is over the world's frame");
        let routed = chrome.route(&wheel((x as f32, y as f32)));
        assert_eq!(routed.world.pointer, PointerState::default(), "({x}, {y})");
    }
}

fn mapped_with_track() -> Chrome {
    let mut chrome = mapped();
    chrome.set_tool(Tool::Track);
    chrome
}

#[test]
fn the_pointer_is_reported_in_the_worlds_pixels_and_the_keys_pass_through() {
    let mut chrome = mapped();
    let routed = chrome.route(&Poll {
        pointer: PointerState {
            position: Some((100.0, 128.0)),
            wheel: 1.0,
            ..PointerState::default()
        },
        keys: vec![crate::HostKey::Escape],
        t_ms: 7,
    });
    assert_eq!(routed.world.pointer.position, Some((100.0, 100.0)));
    assert_eq!(routed.world.pointer.wheel, 1.0);
    assert_eq!(routed.world.keys, [crate::HostKey::Escape]);
    assert_eq!(routed.world.t_ms, 7);
    // The pointer leaving the window is the pointer leaving the world.
    let routed = chrome.route(&Poll::default());
    assert_eq!(routed.world.pointer.position, None);
}

#[test]
fn hover_follows_the_pointer_while_no_button_is_held() {
    let mut chrome = mapped();
    let track = at(&chrome, TRACK);
    chrome.route(&poll(Some(track), false, 100));
    assert_eq!(chrome.hover(), Some(TRACK));
    chrome.route(&poll(Some(WORLD), false, 120));
    assert_eq!(chrome.hover(), None);
}

/// The three hammers: each one's place, its label and its help are its
/// own, so that two bindings swapped fail here thrice.
#[test]
fn the_three_hammers_have_their_own_place_label_help_and_action() {
    let expected = [
        (TRACK, 191, "+Track", "Lay track", "Route"),
        (STATION, 229, "+Depot", "Build station", "dry ground"),
        (TRAIN, 268, "+Train", "Add train", "Buy a train"),
    ];
    let mut chrome = mapped();
    for (control, x, label, title, words) in expected {
        let placed = chrome.placed();
        let placed = placed
            .iter()
            .find(|placed| placed.rect.x == x && placed.rect.y == 402)
            .expect("a hammer");
        assert_eq!(placed.control, control);
        assert_eq!(placed.label, label);
        let (said, more) = help(&mut chrome, control);
        assert_eq!(said, title);
        assert!(more.contains(words), "{more}");
        let place = places::original(control).expect("a control of the original");
        assert_eq!(place.window, "Game");
        assert_eq!(
            place.id,
            [2011, 2012, 2013][usize::from(x > 191) + usize::from(x > 229)]
        );
        let position = (x as f32 + 10.0, 420.0);
        assert_eq!(click(&mut chrome, position).clicks, [control]);
    }
    // The help is written in the strip under them.
    let mut idle = mapped();
    idle.route(&poll(Some(WORLD), false, 0));
    let strip = idle.of_place(&places::HELP);
    let mut hovers = [TRACK, STATION, TRAIN].map(|control| {
        let mut chrome = mapped();
        let position = at(&chrome, control);
        chrome.route(&poll(Some(position), false, 0));
        shown(&chrome, &scenario())
    });
    let idle = shown(&idle, &scenario());
    for frame in &hovers {
        assert!(changes(&idle, frame, strip) > 100);
    }
    let [first, second, third] = &mut hovers;
    assert!(changes(first, second, strip) > 50 && changes(second, third, strip) > 50);
}

/// A control of an operation this version does not have is drawn dimmed
/// and says so; so does the one choice of a group.
#[test]
fn a_closed_control_explains_itself_and_every_control_has_help() {
    for tool in [Tool::Select, Tool::Station, Tool::Track, Tool::Train] {
        let mut chrome = mapped();
        chrome.set_tool(tool);
        for (control, rect) in chrome.controls() {
            let (x, y) = rect.centre();
            if chrome.control_at(x, y) != Some(control) {
                continue; // under the train window
            }
            let (title, words) = help(&mut chrome, control);
            assert!(!title.is_empty() && !words.is_empty(), "{control:?}");
            assert_eq!(
                words.starts_with("Not in this "),
                control.is_closed(),
                "{control:?}: {words}"
            );
        }
    }
    let mut chrome = mapped();
    chrome.set_tool(Tool::Station);
    // Each size of station says who comes to it.
    for size in StationSize::ALL {
        let (title, words) = help(&mut chrome, Control::Size(size));
        assert!(title.contains(size.name()), "{title}");
        assert!(
            words.to_lowercase().contains("passengers and mail"),
            "{words}"
        );
    }
    chrome.file = true;
    let (title, words) = help(&mut chrome, Control::Closed(Closed::Resign));
    assert!(title.contains("Resign") && words == "Only in the campaign.");
    chrome.file = false;
    // The dimming: a closed control's face is darker than an open one's.
    chrome.route(&Poll::default());
    let frame = shown(&chrome, &scenario());
    let face = |control| {
        let r = chrome.rect_of(control).expect("a control");
        frame.pixel((r.x + 3) as u32, (r.y + 3) as u32)
    };
    assert_eq!(face(TRACK), BRASS);
    assert!(face(STOCK)[0] < BRASS[0] - 40, "{:?}", face(STOCK));
}

/// The briefing is opened from the file menu and closed by its Start
/// button, and its sheet takes the pointer for itself.
#[test]
fn the_briefing_takes_its_own_clicks() {
    let mut chrome = mapped();
    assert!(!chrome.briefing_open());
    assert_eq!(chrome.rect_of(Control::Start), None);
    assert_eq!(chrome.rect_of(Control::Briefing), None, "in the file menu");
    chrome.toggle_briefing();
    assert!(chrome.briefing_open());
    let sheet = chrome.briefing_rect();
    assert!(within(whole(&chrome), sheet), "{sheet:?}");
    assert!(sheet.y >= chrome.viewport().y, "under the guide bar");
    let start = chrome.rect_of(Control::Start).expect("the Start button");
    assert!(within(sheet, start));
    // A click on the sheet, beside the button, is nothing at all.
    let on_sheet = (start.right() as f32 + 40.0, start.y as f32 + 4.0);
    let pressed = chrome.route(&poll(Some(on_sheet), true, 100));
    assert_eq!(pressed.world.pointer, PointerState::default());
    let released = chrome.route(&poll(Some(on_sheet), false, 140));
    assert!(released.clicks.is_empty());
    assert!(chrome.briefing_open(), "a click on it does not dismiss it");
    let start = at(&chrome, Control::Start);
    assert_eq!(click(&mut chrome, start).clicks, [Control::Start]);
    chrome.close_briefing();
    assert_eq!(chrome.rect_of(Control::Start), None);
    chrome.open_briefing();
    assert!(chrome.briefing_open());
    chrome.toggle_briefing();
    assert!(!chrome.briefing_open());
    // Without an objective's towns there is no briefing.
    let mut bare = Chrome::new(800, 600);
    bare.open_briefing();
    assert!(!bare.briefing_open());
}

/// While the file menu is open the whole window is its own: no pixel
/// outside its buttons is a control, the radar or the world.
#[test]
fn the_open_file_menu_takes_every_pixel_of_the_window() {
    let mut chrome = mapped();
    assert_eq!(chrome.file_rect(), None);
    for control in places::FILE {
        assert_eq!(chrome.rect_of(control), None, "{control:?}");
    }
    chrome.file = true;
    let menu = chrome.file_rect().expect("the menu");
    assert!(within(chrome.viewport(), menu), "{menu:?}");
    for control in places::FILE {
        let rect = chrome.rect_of(control).expect("a menu's button");
        assert!(within(menu, rect), "{control:?}");
    }
    for (x, y) in pixels(whole(&chrome)).filter(|(x, y)| x % 7 == 0 && y % 7 == 0) {
        match chrome.region_at(f64::from(x), f64::from(y)) {
            Some(Region::Control(control)) => {
                assert!(places::FILE.contains(&control), "{control:?} at ({x}, {y})");
            }
            region => assert_eq!(region, Some(Region::Solid), "({x}, {y})"),
        }
    }
    for control in [TRACK, RUN, Control::Focus(0)] {
        let position = at(&chrome, control);
        assert!(
            click(&mut chrome, position).clicks.is_empty(),
            "{control:?}"
        );
    }
    // It is drawn over the briefing.
    let open = shown(&chrome, &scenario());
    chrome.briefing = true;
    let over = shown(&chrome, &scenario());
    assert_eq!(changes(&open, &over, menu), 0);
}

/// A press on the radar navigates: it reports the world point under the
/// pointer, and the town whose mark it began on. A drag follows the
/// pointer and focuses no town it passes. North is up.
#[test]
fn a_gesture_on_the_radar_navigates_and_takes_no_world_input() {
    let mut chrome = mapped();
    let map = chrome.overview_rect().expect("the radar's map");
    let west = chrome.overview_pixel(towns()[0].at).expect("a pixel");
    let east = chrome.overview_pixel(towns()[1].at).expect("a pixel");
    assert!(map.contains(west.0 as f64, west.1 as f64));
    assert!(map.contains(east.0 as f64, east.1 as f64));
    assert!(west.0 < east.0, "west is left");
    assert!(east.1 < west.1, "the town farther north is higher");
    let (west, east) = (
        (west.0 as f32, west.1 as f32),
        (east.0 as f32, east.1 as f32),
    );

    // A press on a town's mark names the town; the world sees nothing.
    let pressed = chrome.route(&poll(Some(west), true, 100));
    assert_eq!(pressed.world.pointer, PointerState::default());
    let point = pressed.overview.expect("a point");
    assert_eq!(point.town, Some(0));
    assert!((point.world[0] - towns()[0].at[0]).abs() < 40.0);
    assert!((point.world[1] - towns()[0].at[1]).abs() < 40.0);
    let released = chrome.route(&poll(Some(west), false, 140));
    assert!(released.clicks.is_empty());
    assert_eq!(
        released.overview, None,
        "the gesture that focused the town moves nothing"
    );

    // A press on open ground, dragged across the other town's mark to a
    // corner: the point follows the pointer and names no town.
    let from = (map.x as f32 + 40.0, map.y as f32 + 20.0);
    let pressed = chrome.route(&poll(Some(from), true, 200));
    assert_eq!(pressed.overview.map(|point| point.town), Some(None));
    let dragged = chrome.route(&poll(Some(east), true, 220));
    assert_eq!(dragged.overview.map(|point| point.town), Some(None));
    assert!(dragged.world.pointer.position.is_none());
    let corner = (map.right() as f32 - 1.0, map.y as f32);
    let released = chrome.route(&poll(Some(corner), false, 240));
    let point = released.overview.expect("the last point");
    assert_eq!(point.town, None);
    assert!(
        point.world[0] > 2750.0 && point.world[1] > 2100.0,
        "{point:?}"
    );
    assert_eq!(released.world.pointer, PointerState::default());

    // A world gesture that crosses the radar is the world's.
    chrome.route(&poll(Some(WORLD), true, 300));
    let over = chrome.route(&poll(Some(east), true, 320));
    assert!(over.overview.is_none());
    assert!(over.world.pointer.primary);
    let released = chrome.route(&poll(Some(east), false, 340));
    assert!(released.overview.is_none());
    assert!(released.clicks.is_empty());

    // The map's corners are the world's, north up.
    let north_west = chrome
        .overview_world(map.x as f64, map.y as f64)
        .expect("a world point");
    assert_eq!(north_west, [0.0, 23.0 * CELL_UNITS as f64]);
    let south_east = chrome
        .overview_world(map.right() as f64 - 0.5, map.bottom() as f64 - 0.5)
        .expect("a world point");
    assert!(south_east[0] > 2800.0 && south_east[1] < 20.0);
    assert_eq!(chrome.overview_world(300.0, 300.0), None);
}

/// The radar's map stands inside its glass at every size, the smallest
/// included, in the map's own proportions.
#[test]
fn the_radar_is_there_at_every_size() {
    for (width, height) in SIZES.into_iter().chain([(640, 480)]) {
        let chrome = mapped_in(width, height);
        let map = chrome.overview_rect().expect("the radar's map");
        assert!(within(chrome.of_place(&places::RADAR), map));
        assert!(map.w > i64::from(height) / 6);
        let shape = map.w as f64 / map.h as f64;
        assert!((shape - 31.0 / 23.0).abs() < 0.05, "{shape}");
    }
    let mut none = Chrome::new(800, 600);
    none.show_map(None, &towns());
    assert_eq!(none.overview_rect(), None);
    assert!(none.rect_of(Control::Focus(0)).is_some());
}

#[test]
fn the_composed_frame_is_the_world_in_the_viewport_and_the_controls_around_it() {
    let chrome = mapped();
    let mut state = scenario();
    state.tool = Tool::Track;
    state.projection = Projection::ThreeD;
    let frame = shown(&chrome, &state);
    assert_eq!((frame.width, frame.height), (800, 600));
    // Every pixel that is not the chrome's is the world's own.
    let mut open = 0;
    for (x, y) in pixels(chrome.viewport()) {
        if chrome.region_at(f64::from(x), f64::from(y)).is_none() {
            assert_eq!(frame.pixel(x, y), SKY, "({x}, {y})");
            open += 1;
        }
    }
    assert!(open > 800 * 392 * 8 / 10, "{open} pixels of the world");
    assert_eq!(frame.pixel(1, 1), WOOD);
    let pane = chrome.pane();
    assert_eq!(
        frame.pixel((pane.right() - 3) as u32, (pane.bottom() - 3) as u32),
        FELT
    );

    // The selected tool has a pale edge; the clock's lamp and the view of
    // the state are down, and the others are not.
    let face = |frame: &Frame, control| {
        let r = chrome.rect_of(control).expect("a control");
        // Its corners are round.
        frame.pixel((r.x + r.w / 2) as u32, (r.y + 2) as u32)
    };
    assert_eq!(face(&frame, PAUSE), BRASS_DOWN);
    assert_eq!(face(&frame, RUN), BRASS);
    assert_eq!(face(&frame, Control::View(Projection::ThreeD)), BRASS_DOWN);
    assert_eq!(face(&frame, Control::View(Projection::Planar)), BRASS);
    assert_eq!(face(&frame, TRACK), BRASS_DOWN);
    assert_eq!(face(&frame, STATION), BRASS);
    state.paused = false;
    let running = shown(&chrome, &state);
    assert_eq!(face(&running, PAUSE), BRASS);
    assert_eq!(face(&running, RUN), BRASS_DOWN);
}

/// The date, the cash, the next step, the objective and the message each
/// have their place, and nothing is there when there is nothing to say.
#[test]
fn the_date_the_cash_the_next_step_and_the_objective_are_written_in_their_places() {
    let chrome = mapped();
    let state = scenario();
    let frame = shown(&chrome, &state);
    let without = |change: &dyn Fn(&mut ChromeState)| {
        let mut state = state.clone();
        change(&mut state);
        shown(&chrome, &state)
    };
    let bar = Rect {
        h: 28,
        ..whole(&chrome)
    };
    let changes_only = |other: &Frame, place: Rect, what: &str| {
        let all = changes(&frame, other, whole(&chrome));
        assert!(all > 30, "{what} is written: {all}");
        assert_eq!(
            all,
            changes(&frame, other, place),
            "{what} in its place only"
        );
    };
    let date = without(&|state| state.date = None);
    changes_only(&date, chrome.of_place(&places::DATE), "the date");
    let cash = without(&|state| state.cash = None);
    changes_only(&cash, chrome.of_place(&places::CASH), "the cash");
    let next = without(&|state| state.guide.next.clear());
    changes_only(&next, bar, "the next step");
    let objective = without(&|state| state.objective = None);
    changes_only(&objective, chrome.pane(), "the objective");
    let outcome = without(&|state| state.outcome = None);
    changes_only(&outcome, chrome.pane(), "the outcome");
    let said = without(&|state| state.message = Some("The turn is too sharp.".to_string()));
    changes_only(&said, chrome.of_place(&places::HELP), "a message");
    assert!(count(&said, chrome.of_place(&places::HELP), NOTE) > 50);
}

/// The guide bar holds the towns' names whole, apart from each other, and
/// each of the window's own next steps whole beside the camera's buttons.
#[test]
fn the_guide_bar_has_room_for_the_towns_and_every_next_step() {
    let usual = SIZES.map(|window| (window, 100));
    for ((width, height), size) in usual.into_iter().chain(windows_and_sizes()) {
        // The smallest window has room for less than that.
        if width < 800 {
            continue;
        }
        let mut chrome = Chrome::new(width, height);
        chrome.set_options(Options {
            size,
            ..chrome.options()
        });
        let named = |name: &str| Town {
            name: name.to_string(),
            at: [400.0, 400.0],
        };
        chrome.show_map(Some(&terrain()), &[named("Boston"), named("Buffalo")]);
        for (index, name) in ["Boston", "Buffalo"].into_iter().enumerate() {
            let button = chrome.rect_of(Control::Focus(index)).expect("a town");
            let words = chrome.skin.width(&chrome.board, Face::Body, name);
            assert!(words + button.h * 3 / 4 <= button.w, "{name} is whole");
        }
        for next in [
            "Next: find Buffalo and click dry ground beside it.",
            "Next: build a station at Buffalo (the station hammer).",
            "Next: join the two stations (the track hammer).",
            "Next: give your train its stops (the train hammer).",
            "Next: add both stations as stops, then Dispatch.",
            "The time is over. Load goes back to your last save.",
            "Your line is open. Run the clock and follow your train.",
        ] {
            // The last letter shows: leaving it out changes the frame.
            let write = |words: &str| {
                let mut state = ChromeState::default();
                state.guide.next = words.to_string();
                shown(&chrome, &state)
            };
            let short = &next[..next.len() - 1];
            assert_ne!(
                write(next).rgba,
                write(short).rgba,
                "{width} x {height} at {size} %: {next:?} is cut"
            );
        }
    }
}

/// Windows as they are found, and every size of the panels that each has room for.
fn windows_and_sizes() -> Vec<((u32, u32), u32)> {
    let windows = [
        (640, 480),
        (800, 600),
        (1024, 768),
        (1280, 800),
        (1366, 768),
        (1920, 1080),
        (2560, 1440),
        (3440, 1440),
        (3840, 2160),
    ];
    let sizes = |(w, h): (u32, u32)| {
        let sizes = Board::SIZES.into_iter();
        sizes.filter(move |size| Board::has_room(w, h, *size))
    };
    let all = windows.into_iter();
    all.flat_map(|window| sizes(window).map(move |size| (window, size)))
        .collect()
}

fn mapped_at((width, height): (u32, u32), size: u32) -> Chrome {
    let mut chrome = mapped_in(width, height);
    chrome.set_options(Options {
        size,
        ..chrome.options()
    });
    assert_eq!(chrome.panel_size(), size);
    chrome
}

/// The panels grow and shrink with what is set, and the tallest sheets, the train's window
/// and the menu's pages stay in the window with their buttons.
#[test]
fn everything_stays_in_the_window_at_every_size_of_the_panels() {
    for (window, size) in windows_and_sizes() {
        let mut chrome = mapped_at(window, size);
        let named = format!("{window:?} at {size} %");
        let all = whole(&chrome);
        assert!(chrome.viewport().h * 5 > all.h * 2, "{named}: the world");
        let sheet = chrome.sheet(430.0);
        assert!(within(all, sheet), "{named}: {sheet:?}");
        chrome.file = true;
        assert!(within(all, chrome.file_rect().expect("open")), "{named}");
        chrome.file = false;
        chrome.tool = Tool::Train;
        chrome.offers = Vec::new();
        for page in [
            MenuPage::Main,
            MenuPage::Options,
            MenuPage::Sound,
            MenuPage::Shortcuts,
        ] {
            chrome.menu.page = Some(page);
            let menu = chrome.menu_rect().expect("open");
            assert!(within(all, menu), "{named}: {page:?} {menu:?}");
            for placed in chrome.menu_buttons() {
                assert!(within(menu, placed.rect), "{named}: {placed:?}");
                let words = chrome.skin.width(&chrome.board, Face::Body, &placed.label);
                assert!(words < placed.rect.w, "{named}: {placed:?}");
            }
        }
        chrome.menu.page = None;
        for (control, rect) in chrome.controls() {
            assert!(within(all, rect), "{named}: {control:?} {rect:?}");
        }
    }
}

/// A size that a window has no room for gives way to the nearest, and comes back with a
/// window that has the room.
#[test]
fn a_size_without_room_gives_way_until_there_is_room() {
    let mut chrome = mapped_at((2560, 1440), 125);
    let wide = chrome.board.w;
    chrome.resize(1920, 1080);
    assert_eq!((chrome.panel_size(), chrome.options().size), (110, 125));
    chrome.resize(640, 480);
    assert_eq!(chrome.panel_size(), 100);
    chrome.resize(2560, 1440);
    assert_eq!((chrome.panel_size(), chrome.board.w), (125, wide));
}

/// A served town's lamp is lit in the guide bar and in the objective's
/// pane, whatever the view shows.
#[test]
fn a_served_town_is_marked_in_the_bar_and_in_the_objective() {
    let chrome = mapped();
    let mut state = scenario();
    let none = shown(&chrome, &state);
    let button = |index| chrome.rect_of(Control::Focus(index)).expect("a town");
    assert_eq!(count(&none, whole(&chrome), KEPT), 0);
    state.guide.served = vec![true, false];
    let west = shown(&chrome, &state);
    assert!(count(&west, button(0), KEPT) > 20);
    assert_eq!(count(&west, button(1), KEPT), 0);
    assert!(count(&west, chrome.pane(), KEPT) > 20);
    state.guide.served = vec![true, true];
    let both = shown(&chrome, &state);
    assert!(count(&both, button(1), KEPT) > 20);
    assert!(count(&both, chrome.pane(), KEPT) > count(&west, chrome.pane(), KEPT));
}

#[test]
fn a_hovered_and_a_pressed_control_are_drawn_differently() {
    let chrome = mapped();
    let state = ChromeState::default();
    let plain = shown(&chrome, &state);
    for control in [TRACK, RUN, Control::File, Control::Camera(Camera::ZoomIn)] {
        let rect = chrome.rect_of(control).expect("a control");
        let mut hovered = chrome.clone();
        hovered.route(&poll(Some(at(&chrome, control)), false, 0));
        let hovered = shown(&hovered, &state);
        let mut pressed = chrome.clone();
        pressed.route(&poll(Some(at(&chrome, control)), true, 0));
        let pressed = shown(&pressed, &state);
        assert!(changes(&plain, &hovered, rect) > 20, "{control:?} hovered");
        assert!(changes(&plain, &pressed, rect) > 20, "{control:?} pressed");
        assert!(changes(&hovered, &pressed, rect) > 20, "{control:?}");
    }
}

/// The radar shows the terrain north up, the objective's towns, the
/// stations and the outline of what the viewport shows.
#[test]
fn the_radar_shows_the_map_the_towns_and_the_camera_footprint() {
    let mut chrome = mapped();
    let state = scenario();
    let plain = shown(&chrome, &state);
    let map = chrome.overview_rect().expect("the radar's map");
    let mark = |chrome: &Chrome, index: usize| {
        let (x, y) = chrome.overview_pixel(towns()[index].at).expect("a pixel");
        (x as u32, y as u32)
    };
    let (west, east) = (mark(&chrome, 0), mark(&chrome, 1));
    assert_eq!(plain.pixel(west.0, west.1), TOWN);
    assert_eq!(plain.pixel(east.0, east.1), TOWN);
    // The water is in the north-west corner of the map, the high ground
    // in the north-east.
    let corner = |right: bool, bottom: bool| {
        plain.pixel(
            (if right { map.right() - 3 } else { map.x + 2 }) as u32,
            (if bottom { map.bottom() - 3 } else { map.y + 2 }) as u32,
        )
    };
    assert_eq!(corner(false, false), MAP_WATER);
    assert_ne!(corner(false, true), MAP_WATER);
    let (high, low) = (corner(true, false), corner(false, true));
    assert_ne!(high, MAP_WATER);
    assert!(
        high[0] > low[0] && high[1] > low[1],
        "higher ground is lighter"
    );

    // A footprint is drawn in its own colour, inside the map.
    let mut seen = state.clone();
    seen.footprint = vec![
        [400.0, 400.0],
        [1200.0, 400.0],
        [1200.0, 1200.0],
        [400.0, 1200.0],
    ];
    let outlined = shown(&chrome, &seen);
    assert!(count(&outlined, map, FOOTPRINT) >= 20);
    assert_eq!(
        count(&outlined, whole(&chrome), FOOTPRINT),
        count(&outlined, map, FOOTPRINT)
    );
    seen.footprint = vec![[2000.0, 1500.0], [2600.0, 1500.0], [2600.0, 2000.0]];
    assert!(changes(&outlined, &shown(&chrome, &seen), map) > 20);

    // A station is a mark of its own.
    let mut built = state.clone();
    built.stations = vec![[1400.0, 1000.0]];
    assert!(changes(&plain, &shown(&chrome, &built), map) >= 5);

    // The town chosen last is marked in the note's ink.
    chrome.select(1);
    let selected = shown(&chrome, &state);
    assert_eq!(selected.pixel(east.0, east.1), NOTE);
    assert_eq!(selected.pixel(west.0, west.1), TOWN);
}

/// The briefing's words are on its sheet, and its button is over it.
#[test]
fn the_briefing_is_written_on_its_sheet() {
    let mut chrome = mapped();
    let state = scenario();
    let closed = shown(&chrome, &state);
    chrome.open_briefing();
    let sheet = chrome.briefing_rect();
    let open = shown(&chrome, &state);
    assert_eq!(
        changes(&closed, &open, whole(&chrome)),
        changes(&closed, &open, sheet),
        "the sheet and nothing else"
    );
    assert_eq!(open.pixel((sheet.x + 3) as u32, (sheet.y + 3) as u32), WOOD);
    let page = chrome.sheet_page(sheet);
    assert!(count(&open, page, NOTE) > 50, "the scenario's name");
    assert!(count(&open, page, INK) > 300, "the briefing's words");
    let start = chrome.rect_of(Control::Start).expect("Start");
    assert!(apart(page, start), "the button is under the words");
    assert_eq!(
        open.pixel((start.x + 3) as u32, (start.y + 3) as u32),
        BRASS
    );
    // Every paragraph is on the page: its last one, what to do next, too.
    let mut running = state.clone();
    running.paused = false;
    assert!(changes(&open, &shown(&chrome, &running), page) > 20);
    for (width, height) in SIZES {
        let chrome = mapped_in(width, height);
        let page = chrome.sheet_page(chrome.briefing_rect());
        let step = chrome.skin.line(&chrome.board, Face::Body);
        let lines: i64 = chrome
            .briefing_words(&state)
            .iter()
            .map(|(words, _)| {
                let lines = chrome.skin.wrap(&chrome.board, Face::Body, words, page.w);
                lines.len() as i64 * step + step / 3
            })
            .sum();
        assert!(
            lines - step / 3 <= page.h,
            "{width} x {height}: {lines} of {}",
            page.h
        );
    }
}

/// A page too full for all it could say drops the advice, then what to do next, and
/// no line of the medals or of the clock.
#[test]
fn a_full_briefing_leaves_out_the_advice_and_not_its_last_lines() {
    let chrome = mapped();
    let advice = "let a train earn the rest";
    let mut seen = Vec::new();
    for medals in 1..30 {
        let state = ChromeState {
            medals: vec!["Gold".to_string(); medals],
            costs: true,
            cash: Some("$1K".to_string()),
            paused: true,
            ..ChromeState::default()
        };
        if chrome.briefing_spare(&state) < 0 {
            break;
        }
        let words = chrome.briefing_text(&state);
        assert!(words.contains("You have $1K."), "{words}");
        assert!(words.contains("The clock is paused."), "{words}");
        seen.push((words.contains(advice), words.contains("station")));
    }
    seen.dedup();
    assert_eq!(seen, [(true, true), (false, true), (false, false)]);
}

/// The selected tool's pane: its own controls, on the felt of the strip,
/// and another tool's are gone. It takes the pointer for itself.
#[test]
fn the_tools_pane_shows_the_selected_tool_and_takes_its_own_clicks() {
    let mut chrome = mapped();
    assert_eq!(chrome.activity_rect(), None, "the pane shows the objective");
    assert_eq!(chrome.rect_of(SELECT), None, "and has nothing to close");
    let fixed = |chrome: &Chrome| {
        (
            chrome.overview_rect(),
            [TRACK, STATION, TRAIN, STOCK, RUN, Control::File].map(|c| chrome.rect_of(c)),
        )
    };
    let before = fixed(&chrome);
    let station = [
        Control::TurnStation(-1),
        Control::TurnStation(1),
        Control::Size(StationSize::Small),
    ];
    let track = [
        Control::Commit,
        Control::Cancel,
        Control::Undo,
        Control::Route,
        Control::LayDouble,
    ];
    for (tool, own, other) in [
        (Tool::Station, &station[..], &track[..]),
        (Tool::Track, &track[..], &station[..]),
    ] {
        chrome.set_tool(tool);
        assert_eq!(fixed(&chrome), before, "the radar and the tools stay");
        let pane = chrome.activity_rect().expect("the tool's pane");
        for control in own {
            let rect = chrome.rect_of(*control).expect("the tool's control");
            assert!(
                pane.contains(rect.centre().0, rect.centre().1),
                "{control:?}"
            );
        }
        for control in other {
            assert_eq!(chrome.rect_of(*control), None, "{control:?}");
        }
        assert!(chrome.rect_of(SELECT).is_some(), "the pane can be closed");
        // A click on the pane, beside its controls, is nothing at all.
        let (x, y) = pixels(pane)
            .map(|(x, y)| (x as f32, y as f32))
            .find(|(x, y)| chrome.control_at(f64::from(*x), f64::from(*y)).is_none())
            .expect("felt");
        let pressed = chrome.route(&poll(Some((x, y)), true, 100));
        assert_eq!(pressed.world.pointer, PointerState::default());
        let released = chrome.route(&poll(Some((x, y)), false, 140));
        assert!(released.clicks.is_empty());
    }
}

/// The station's dial shows which way the station faces, and its two
/// halves turn it.
#[test]
fn the_dial_shows_the_heading_and_its_halves_turn_it() {
    let mut chrome = mapped();
    chrome.set_tool(Tool::Station);
    let dial = chrome.of_place(&places::DIAL);
    let draw = |needle| {
        shown(
            &chrome,
            &ChromeState {
                tool: Tool::Station,
                needle: Some(needle),
                ..ChromeState::default()
            },
        )
    };
    let (east, north) = (draw((1.0, 0.0)), draw((0.0, -1.0)));
    assert!(changes(&east, &north, dial) > 20);
    assert_eq!(
        changes(&east, &north, whole(&chrome)),
        changes(&east, &north, dial)
    );
    let y = dial.centre().1;
    for (x, steps) in [(dial.x as f64 + 3.0, -1), (dial.right() as f64 - 3.0, 1)] {
        assert_eq!(chrome.control_at(x, y), Some(Control::TurnStation(steps)));
    }
}

/// The pane is drawn with the tool's lines, its refusal and what to do
/// about it, each wrapped to the room it has so that no line is cut; a
/// cost only when the engine computes one.
#[test]
fn the_tools_pane_is_drawn_with_the_tools_lines() {
    for (width, height) in SIZES {
        let mut chrome = mapped_in(width, height);
        chrome.set_tool(Tool::Track);
        let room = chrome.words_rect();
        let plain = shown(&chrome, &ChromeState::default());
        let activity = Activity {
            lines: vec![
                "2 points drafted".to_string(),
                "Pointer on a station".to_string(),
                "Grade 4.0% Yellow".to_string(),
            ],
            notice: Some("A building is in the way".to_string()),
            next: Some("Turn before the building, or cancel.".to_string()),
            cost: None,
            hint: None,
            note: Vec::new(),
        };
        chrome.set_activity(&activity);
        let lines = chrome.panel_lines().expect("the pane's lines");
        assert_eq!(
            lines.join(" "),
            "2 points drafted Pointer on a station Grade 4.0% Yellow Cannot build: \
             A building is in the way Next: Turn before the building, or cancel.",
            "{width} x {height}: every word is there"
        );
        for line in &lines {
            assert!(
                chrome.skin.width(&chrome.board, Face::Body, line) <= room.w,
                "{line:?} is cut"
            );
        }
        let said = shown(&chrome, &ChromeState::default());
        for (ink, what) in [
            (INK, "the tool's lines"),
            (REFUSED, "the refusal"),
            (NOTE, "the remedy"),
        ] {
            assert!(
                count(&said, room, ink) > count(&plain, room, ink) + 50,
                "{what}"
            );
        }
        // The words stand apart from the pane's controls.
        for (control, rect) in chrome.controls() {
            assert!(apart(rect, room), "{control:?} is under the words");
        }
        assert!(!lines.iter().any(|line| line.contains("Cost")));
        let mut costed = activity.clone();
        costed.cost = Some("1,000".to_string());
        costed.next = None;
        chrome.set_activity(&costed);
        let lines = chrome.panel_lines().expect("the pane's lines");
        assert_eq!(lines.last().map(String::as_str), Some("Cost: 1,000"));
    }
}

/// With more text than fits, the pane shows the beginning, a whole number
/// of lines, and writes nothing outside its room.
#[test]
fn a_pane_with_more_text_than_fits_leaves_out_what_does_not_fit() {
    for tool in [Tool::Station, Tool::Track] {
        let mut chrome = mapped();
        chrome.set_tool(tool);
        let before = shown(&chrome, &ChromeState::default());
        let long: Vec<String> = (0..60).map(|n| format!("Line {n} of many")).collect();
        chrome.set_activity(&Activity {
            lines: long.clone(),
            ..Activity::default()
        });
        let lines = chrome.panel_lines().expect("the pane's lines");
        let room = chrome.words_rect();
        assert!(
            lines.len() > 1 && lines.len() < 60,
            "{tool:?}: {}",
            lines.len()
        );
        assert!(lines.len() as i64 * chrome.skin.line(&chrome.board, Face::Body) <= room.h);
        assert_eq!(lines[..], long[..lines.len()]);
        let after = shown(&chrome, &ChromeState::default());
        assert_eq!(
            changes(&before, &after, whole(&chrome)),
            changes(&before, &after, room),
            "{tool:?}"
        );
    }
}

/// The Train tool offers each station the session offers as a stop, whole
/// and by its own control, and takes the pointer for itself. Where its
/// controls stand is its window's own affair.
#[test]
fn the_train_tool_offers_each_station_as_a_stop() {
    let mut chrome = mapped();
    chrome.set_tool(Tool::Train);
    let offered = |chrome: &Chrome| -> std::collections::BTreeSet<usize> {
        chrome
            .controls()
            .iter()
            .filter_map(|(control, _)| match control {
                Control::AddStop(station) => Some(*station),
                _ => None,
            })
            .collect()
    };
    assert!(offered(&chrome).is_empty());
    chrome.set_offers(&[(7, "Westville".to_string()), (9, "Eastburg".to_string())]);
    assert_eq!(offered(&chrome).into_iter().collect::<Vec<_>>(), [7, 9]);
    for station in [7, 9] {
        let position = at(&chrome, Control::AddStop(station));
        let routed = click(&mut chrome, position);
        assert_eq!(routed.clicks, [Control::AddStop(station)]);
        assert_eq!(routed.world.pointer, PointerState::default());
    }
    // Another tool: the Train tool's controls are gone.
    chrome.set_tool(Tool::Station);
    assert!(offered(&chrome).is_empty());
    assert_eq!(chrome.rect_of(Control::Buy), None);
}

/// The objective's pane has room for its longest outcome: the line is
/// written whole inside the pane, over the help strip.
#[test]
fn the_objectives_pane_has_room_for_the_outcome() {
    for (width, height) in SIZES {
        let chrome = mapped_in(width, height);
        let mut state = scenario();
        state.outcome = None;
        let before = shown(&chrome, &state);
        state.outcome = Some("silver in September 1850".to_string());
        let after = shown(&chrome, &state);
        let pane = chrome.pane();
        assert!(count(&after, pane, NOTE) > 100, "{width} x {height}");
        assert_eq!(
            changes(&before, &after, whole(&chrome)),
            changes(&before, &after, pane)
        );
        state.outcome = Some("silver in September 185".to_string());
        assert_ne!(
            shown(&chrome, &state).rgba,
            after.rgba,
            "its last letter shows"
        );
    }
}

/// The file menu says in the help strip where the railway is kept and
/// what the last save did: in one colour for one that worked, in the
/// colour of a refusal for one that did not, with the reason.
#[test]
fn the_file_menu_says_where_the_railway_is_kept_and_what_a_save_did() {
    let mut chrome = mapped();
    chrome.file = true;
    let strip = chrome.of_place(&places::HELP);
    let files = |status: Option<&str>, ok: bool| ChromeState {
        files: Some(Files {
            profile: Default::default(),
            community: None,
            kept_in: "session.json + orders.jsonl".to_string(),
            status: status.map(str::to_string),
            ok,
        }),
        ..ChromeState::default()
    };
    let words = |state: &ChromeState| {
        let ((status, _), (words, _)) = chrome.help_text(state);
        (status, words)
    };
    let untried = files(None, false);
    assert!(words(&untried).1.contains("session.json + orders.jsonl"));
    let frame = shown(&chrome, &untried);
    assert_eq!(
        count(&frame, strip, KEPT) + count(&frame, strip, REFUSED),
        0
    );

    let saved = files(Some("Saved at tick 12"), true);
    assert_eq!(words(&saved).0, "Saved at tick 12");
    let frame = shown(&chrome, &saved);
    assert!(count(&frame, strip, KEPT) > 50);
    assert_eq!(count(&frame, strip, REFUSED), 0);

    let mut failed = files(Some("Not saved"), false);
    failed.message = Some("Not saved: the disk is full".to_string());
    assert_eq!(
        words(&failed),
        (
            "Not saved".to_string(),
            "Not saved: the disk is full".to_string()
        )
    );
    let frame = shown(&chrome, &failed);
    assert!(count(&frame, strip, REFUSED) > 50);
    assert_eq!(count(&frame, strip, KEPT), 0);
}

/// The outcome's sheet: it opens over the world when the outcome is
/// decided, in place of the briefing, takes the pointer for itself and is
/// dismissed by Continue. It opens again for another outcome and closes
/// when the outcome is pending.
#[test]
fn the_outcome_is_shown_over_the_world_when_it_is_decided() {
    let mut chrome = mapped();
    assert_eq!(chrome.result_rect(), None);
    chrome.open_briefing();
    chrome.set_outcome(None, Some("pending"));
    assert_eq!(chrome.result_rect(), None);
    assert!(chrome.briefing_open());
    chrome.set_outcome(Some("Gold medal"), Some("gold in January 1840"));
    assert!(!chrome.briefing_open(), "one sheet at a time");
    let sheet = chrome.result_rect().expect("the sheet");
    assert!(within(chrome.viewport(), sheet));
    // It takes the pointer for itself, beside its button.
    let on_sheet = (sheet.right() as f32 - 20.0, sheet.y as f32 + 20.0);
    let pressed = chrome.route(&poll(Some(on_sheet), true, 100));
    assert_eq!(pressed.world.pointer, PointerState::default());
    let released = chrome.route(&poll(Some(on_sheet), false, 140));
    assert!(released.clicks.is_empty());
    // Its button is hit where it is drawn, and Continue dismisses it.
    let go_on = chrome.rect_of(Control::Continue).expect("Continue");
    assert!(within(sheet, go_on));
    let position = at(&chrome, Control::Continue);
    assert_eq!(click(&mut chrome, position).clicks, [Control::Continue]);
    chrome.close_result();
    assert_eq!(chrome.result_rect(), None);
    assert_eq!(chrome.rect_of(Control::Continue), None);
    // The same outcome does not open it again; another one does.
    chrome.set_outcome(Some("Gold medal"), Some("gold in January 1840"));
    assert_eq!(chrome.result_rect(), None);
    chrome.set_outcome(Some("Silver medal"), Some("silver in January 1842"));
    assert!(chrome.result_rect().is_some());
    // The briefing takes its place when the player asks for it.
    chrome.open_briefing();
    assert_eq!(chrome.result_rect(), None);
    chrome.close_briefing();
    // A pending outcome closes it.
    chrome.set_outcome(Some("Gold medal"), None);
    assert!(chrome.result_open());
    chrome.set_outcome(None, Some("pending"));
    assert_eq!(chrome.result_rect(), None);
    // A loss is written in the colour of a refusal, a medal in another,
    // with the outcome in words and what was to be done under it.
    for (title, ink, other) in [
        ("The scenario is lost", REFUSED, NOTE),
        ("Gold medal", NOTE, REFUSED),
    ] {
        chrome.set_outcome(Some(title), Some("decided in January 1844"));
        let sheet = chrome.result_rect().expect("the sheet");
        let page = chrome.sheet_page(sheet);
        let head = Rect {
            h: chrome.skin.line(&chrome.board, Face::Large),
            ..page
        };
        let body = Rect {
            y: head.bottom(),
            h: page.bottom() - head.bottom(),
            ..page
        };
        let frame = shown(&chrome, &scenario());
        assert!(count(&frame, head, ink) > 100, "{title}");
        assert_eq!(count(&frame, page, other), 0, "{title}");
        let mut bare = scenario();
        bare.objective = None;
        assert!(
            changes(&frame, &shown(&chrome, &bare), body) > 50,
            "the objective"
        );
        assert!(count(&frame, body, INK) > 100, "the outcome in words");
    }
}

/// A banner is over the world for its time and gone after it.
#[test]
fn a_banner_is_shown_over_the_world_for_its_time() {
    let mut chrome = mapped();
    let state = scenario();
    let plain = shown(&chrome, &state);
    chrome.announce("Paused", 1_000);
    assert_eq!(chrome.banner(), Some("Paused"));
    let with = shown(&chrome, &state);
    let v = chrome.viewport();
    assert!(changes(&plain, &with, v) > 100);
    assert_eq!(
        changes(&plain, &with, v),
        changes(&plain, &with, whole(&chrome))
    );
    chrome.tick(1_000 + BANNER_MS - 1);
    assert_eq!(chrome.banner(), Some("Paused"));
    chrome.tick(1_000 + BANNER_MS);
    assert_eq!(chrome.banner(), None);
    assert_eq!(shown(&chrome, &state).rgba, plain.rgba);
    // It takes no click.
    chrome.announce("Paused", 1_000);
    assert_eq!(chrome.region_at(400.0, 28.0 + 392.0 / 5.0 + 5.0), None);
}

/// The note about a refused site is whole inside the world's view beside
/// the pointer, wherever the pointer is, never under it, and is written.
#[test]
fn the_note_about_a_refused_site_stays_beside_the_pointer_and_inside_the_view() {
    let refused = Activity {
        notice: Some("In the water".to_string()),
        next: Some("Choose dry ground.".to_string()),
        ..Activity::default()
    };
    for (width, height) in SIZES {
        let mut chrome = mapped_in(width, height);
        chrome.set_tool(Tool::Station);
        let v = chrome.viewport();
        let (left, right) = (v.x as f32 + 1.0, v.right() as f32 - 1.0);
        let (top, bottom) = (v.y as f32 + 1.0, v.bottom() as f32 - 1.0);
        let middle = (v.centre().0 as f32, v.centre().1 as f32);
        // The lower edge is the world's where no part of the strip stands
        // over it: beside a 4:3 board, or just over the pane.
        let low = (1..200)
            .map(|up| bottom - up as f32)
            .find(|y| chrome.region_at(f64::from(right), f64::from(*y)).is_none())
            .expect("open world at the right edge");
        for (x, y) in [
            middle,
            (left, top),
            (right, top),
            (right, low),
            (left, middle.1),
            (middle.0, top),
        ] {
            chrome.set_activity(&Activity::default());
            chrome.route(&poll(Some((x, y)), false, 0));
            assert_eq!(chrome.pointer_note_rect(), None, "valid ground");
            let before = shown(&chrome, &ChromeState::default());
            chrome.set_activity(&refused);
            let note = chrome.pointer_note_rect().expect("a note");
            let place = format!("{width} x {height} ({x}, {y}): {note:?}");
            assert!(within(v, note), "{place}");
            assert!(!note.contains(f64::from(x), f64::from(y)), "{place}");
            let away =
                |low: i64, high: i64, at: f32| (low as f32 - at).max(at - high as f32).max(0.0);
            let near = away(note.x, note.right(), x).hypot(away(note.y, note.bottom(), y));
            assert!(
                near < width as f32 / 20.0,
                "{near} from the pointer, {place}"
            );
            let after = shown(&chrome, &ChromeState::default());
            assert!(changes(&before, &after, note) > 200, "{place}");
            assert!(count(&after, note, REFUSED) > 50, "the reason, {place}");
            assert!(count(&after, note, INK) > 50, "the remedy, {place}");
        }
        // Over the strip, or while a sheet is open, there is none.
        let hammer = at(&chrome, TRACK);
        chrome.route(&poll(Some(hammer), false, 0));
        assert_eq!(chrome.pointer_note_rect(), None);
        chrome.route(&poll(Some(middle), false, 0));
        assert!(chrome.pointer_note_rect().is_some());
        chrome.file = true;
        assert_eq!(chrome.pointer_note_rect(), None);
        chrome.file = false;
        chrome.route(&Poll::default());
        assert_eq!(chrome.pointer_note_rect(), None);
    }
}

/// Words break at their spaces, and one wider than a line stands alone.
#[test]
fn words_wrap_at_the_spaces_and_a_long_word_stands_alone() {
    let (skin, board) = (Skin::plain(), Board::of(800, 600));
    let wrap = |words: &str, room| skin.wrap(&board, Face::Body, words, room);
    assert_eq!(
        wrap("CONNECT BOSTON AND BUFFALO", 83),
        ["CONNECT BOSTON", "AND BUFFALO"]
    );
    assert_eq!(wrap("GOLD BY 1856", 30), ["GOLD", "BY", "1856"]);
    assert_eq!(wrap("UNBREAKABLE", 30), ["UNBREAKABLE"]);
    assert!(wrap("   ", 30).is_empty());
}

/// A railway with forty of everything that is listed, and trains that have something to
/// choose by in every field.
fn long_lists() -> Railway {
    use client_core::roster::{Carried, Power, Train};
    let train = |id: usize| crate::railway::TrainView {
        id,
        facts: Train {
            id,
            stops: vec![(id % 5, format!("Stop {}", id % 5))],
            cargo: vec![Carried {
                name: "Coal".to_string(),
                express: false,
            }],
            cars: id % 8,
            locomotive: "Planet".to_string(),
            power: Some(Power::Steam),
            bought: Some(1850),
            profit: Some(id as f64),
            ..Train::default()
        },
        ..Default::default()
    };
    Railway {
        several: true,
        year: Some(1850),
        market: true,
        trains: (1..=40).map(train).collect(),
        stations: (0..40)
            .map(|id| crate::railway::StationView {
                id,
                loads: Some([1.0, 2.0]),
                ..Default::default()
            })
            .collect(),
        companies: (0..40)
            .map(|id| crate::railway::CompanyRow {
                id: Some(id),
                ..Default::default()
            })
            .collect(),
        for_sale: (0..40)
            .map(|works| crate::railway::WorksRow {
                works,
                ..Default::default()
            })
            .collect(),
        industries: vec![Default::default(); 40],
        ..Railway::default()
    }
}

/// The route's map has the stations of others that a train can stop at, to be clicked like
/// one's own; no list has them.
#[test]
fn the_routes_map_offers_the_stations_of_others() {
    let view = |id: usize, x: f64| crate::railway::StationView {
        id,
        at: [x, 1_000.0],
        joined: true,
        ..Default::default()
    };
    let mut chrome = mapped();
    chrome.set_tool(Tool::Train);
    chrome.set_railway(
        Railway {
            stations: vec![view(7, 1_000.0)],
            theirs: vec![view(9, 3_000.0)],
            ..Railway::default()
        },
        None,
    );
    let marks = |chrome: &Chrome, station: usize| {
        let controls = chrome.controls().into_iter();
        let own = controls.filter(|(control, _)| *control == Control::AddStop(station));
        own.count()
    };
    let names = [(7, "Westville".to_string()), (9, "Eastburg".to_string())];
    chrome.set_offers(&names);
    // A button by its name and a mark on the map.
    assert_eq!([marks(&chrome, 7), marks(&chrome, 9)], [2, 2]);
}

/// No button and no tab of a list lies on a row of it, at either height, with the
/// installation's layout too where there is one; and the page of the trains' choices has room for all of
/// its rows.
#[test]
fn nothing_lies_on_the_rows_of_a_list() {
    let mut skins = vec![Rc::new(Skin::plain())];
    match std::env::var_os("RT3_HOME") {
        Some(home) => {
            let skin = Skin::load(std::path::Path::new(&home)).expect("the installation's art");
            skins.push(Rc::new(skin));
        }
        None => eprintln!("RT3_HOME unset; the installation's lists are not checked"),
    }
    let apart = |a: Rect, b: Rect| {
        a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y
    };
    for (skin, (width, height)) in skins.iter().flat_map(|skin| SIZES.map(|size| (skin, size))) {
        for (list, page) in [
            (Some(List::Stations), false),
            (Some(List::Industry), false),
            (Some(List::Companies), false),
            (Some(List::Trains), false),
            (Some(List::Trains), true),
            (None, false),
        ] {
            for tall in [false, true] {
                let mut chrome = Chrome::new(width, height).with_skin(Rc::clone(skin));
                chrome.set_railway(long_lists(), None);
                chrome.list = list;
                if list.is_none() {
                    // The industries that can be built, of the station tool.
                    chrome.set_tool(Tool::Station);
                    chrome.types = true;
                }
                if page {
                    // With a choice, so that the row that takes it back is there.
                    chrome.sort_by(Field::Cars);
                    chrome.sort_value(1);
                }
                chrome.expanded = tall;
                let name = format!("{width} x {height}, {list:?}, page {page}, tall {tall}");
                assert!(chrome.showing().is_list(), "{name}");
                let rows: Vec<Rect> = chrome.list_rows().iter().map(|(_, rect)| *rect).collect();
                // The list of industry has the row of its two pages over them.
                let pages = usize::from(list == Some(List::Industry));
                assert!(
                    rows.len() + pages >= if tall { 9 } else { 3 },
                    "{name}: {}",
                    rows.len()
                );
                if page && tall {
                    assert_eq!(rows.len(), chrome.listed(), "{name}: it scrolls");
                    assert_eq!(
                        rows.len(),
                        2 + Field::ALL.len(),
                        "{name}: a field is missing"
                    );
                }
                let tabs = [chrome.close_tab(), chrome.expand_tab()];
                let tabs = tabs
                    .into_iter()
                    .flatten()
                    .map(|tab| ("a tab".to_string(), tab));
                let others = chrome.controls().into_iter();
                let others = others.filter(|(_, rect)| !rows.contains(rect));
                let others = others.map(|(control, rect)| (format!("{control:?}"), rect));
                for (other, rect) in others.chain(tabs) {
                    for row in &rows {
                        assert!(apart(*row, rect), "{name}: {other} {rect:?} on {row:?}");
                    }
                }
                for pair in rows.windows(2) {
                    assert!(pair[0].bottom() <= pair[1].y, "{name}");
                }
                assert!(
                    rows.iter().all(|row| row.bottom() <= i64::from(height)),
                    "{name}"
                );
            }
        }
    }
}

/// The rows of the trains and the stations have what the original's have (#693), and the
/// pointer has something to say on each part of them.
#[test]
fn a_trains_row_says_what_each_part_of_it_is() {
    use crate::railway::{CarView, Going, StationView, Stores, TrainLook, TrainView};
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the rows of the original's lists");
        return;
    };
    let skin = Skin::load(std::path::Path::new(&home)).expect("the installation's art");
    // Every locomotive and the car of every cargo, in any year of the game, has its side view.
    let all = rt3_kit::catalogue::Catalogue::read(std::path::Path::new(&home)).expect("it reads");
    for (file, _) in &all.locomotives {
        let name = file.strip_suffix(".lco").unwrap_or(file);
        assert!(skin.engine_side(name).is_some(), "{file}");
    }
    for (file, cargo) in &all.cargoes {
        for year in [1830, 1849, 1850, 1900, 1950, 2000] {
            let side = skin.car_side(&cargo.name, year);
            assert!(side.is_some(), "{file} in {year}");
        }
    }
    assert_eq!(skin.engine_side("Moonshine"), None);
    let coal = |year| skin.car_side("Coal", year);
    assert_ne!(coal(1840), coal(1960), "the cars of a later age are others");

    let car = |cargo: &str, loads, worth| CarView {
        cargo: cargo.to_string(),
        loads,
        worth,
    };
    let locomotive = all.locomotives[0].0.trim_end_matches(".lco").to_string();
    let look = TrainLook {
        name: None,
        famous: false,
        priority: None,
        place: "Guildford".to_string(),
        doing: Some("At the station".to_string()),
        stops: 2,
        after: Some("London".to_string()),
        locomotive,
        title: "Adler 2-2-2".to_string(),
        age: Some(11),
        cars: vec![car("Mail", 1.0, 17_000.0), car("Coal", 0.5, 5_000.0)],
        speed: Some([5.0, 31.0]),
        going: Some(Going::Gathers),
        stores: Some(Stores {
            oil: 0.73,
            water: Some(0.94),
            sand: 0.1,
        }),
        way: Some(1.0),
        year: 1851,
    };
    let railway = Railway {
        several: true,
        trains: vec![TrainView {
            id: 2,
            earned: "last trip $8,502".to_string(),
            look,
            ..TrainView::default()
        }],
        stations: vec![StationView {
            id: 7,
            name: "Guildford".to_string(),
            serves: vec!["Guildford".to_string()],
            loads: Some([8.6, 4.6]),
            ..StationView::default()
        }],
        ..Railway::default()
    };
    let skin = Rc::new(skin);
    for (width, height) in SIZES {
        let mut chrome = Chrome::new(width, height).with_skin(Rc::clone(&skin));
        chrome.set_railway(railway.clone(), None);
        chrome.list = Some(List::Trains);
        let r = chrome.rect_of(Control::Train(2)).expect("its row");
        let inset = chrome.art(12.0);
        // From the left along the train, and then what stands at the right.
        let mut told: Vec<String> = Vec::new();
        let mut at = |chrome: &mut Chrome, x: i64, y: i64| {
            chrome.previous.position = Some((x as f32, y as f32));
            let (title, words) = chrome.train_told(2).expect("words");
            let both = format!("{title}. {words}");
            if told.last() != Some(&both) {
                told.push(both);
            }
        };
        for x in r.x..r.right() {
            at(&mut chrome, x, r.bottom() - inset);
        }
        for x in [r.x + 4, r.right() - inset - 4] {
            at(&mut chrome, x, r.y + inset);
        }
        let told: Vec<&str> = told.iter().map(String::as_str).collect();
        let has = |words: &str| {
            let found = told.iter().any(|one| one.contains(words));
            assert!(found, "{width}: {words}: {told:?}");
        };
        has("Adler 2-2-2, top speed 31 miles an hour, 11 years old");
        has("Mail. This car is 100% full. It will bring $17K.");
        has("Coal. This car is 50% full. It will bring $5,000.");
        has("5 miles an hour now, and it gathers speed");
        has("Oil 73%, Water 94%, Sand 10%. Under 60% it stops at a tower");
        has("It has 2 stops. The one after Guildford is London.");
        has("Its load will bring $22K");

        chrome.list = Some(List::Stations);
        let (title, words) = chrome.station_told(7).expect("words");
        let loads = "Guildford has 8.6 loads of freight and 4.6 of passengers and mail to haul.";
        assert_eq!(title, loads);
        assert!(words.starts_with("Serves Guildford."), "{words}");
    }
}

/// News that comes while the player reads of an industry waits behind it, with the clock:
/// it once lay under the card and took its clicks.
#[test]
fn news_waits_for_the_card_that_is_read() {
    let mut chrome = mapped();
    let card = crate::railway::IndustryCard {
        works: Some(1),
        title: "Fruit Orchard near Dublin".to_string(),
        deal: Some("Buy".to_string()),
        ..Default::default()
    };
    let railway = Railway {
        works: Some(card),
        ..Railway::default()
    };
    chrome.set_railway(railway, None);
    let news = |count: usize| crate::news::News {
        kept: true,
        cards: Rc::new(vec![
            crate::news::Card {
                kind: crate::news::Kind::Dialog,
                date: "June 1840".to_string(),
                title: None,
                words: "A word".to_string(),
                note: None,
                answers: Vec::new(),
                answered: None,
            };
            count
        ]),
        ..Default::default()
    };
    chrome.set_news(news(0), 0);
    chrome.set_news(news(1), 0);
    assert_eq!(chrome.news_sheet(), None);
    assert!(chrome.holds_the_clock());
    let leave = at(&chrome, Control::LeaveDeal);
    assert_eq!(click(&mut chrome, leave).clicks, [Control::LeaveDeal]);
    chrome.set_railway(Railway::default(), None);
    assert_eq!(chrome.news_sheet(), Some(Sheet::Card(0)));
    let close = at(&chrome, Control::CloseNews);
    assert_eq!(click(&mut chrome, close).clicks, [Control::CloseNews]);
}

#[test]
fn the_wheel_turns_a_long_list() {
    let mut chrome = mapped();
    chrome.set_railway(long_lists(), None);
    chrome.list = Some(List::Stations);
    let (x, y) = chrome.list_rows()[0].1.centre();
    let turn = |chrome: &Chrome, wheel: f32| {
        let mut turned = poll(Some((x as f32, y as f32)), false, 0);
        turned.pointer.wheel = wheel;
        chrome.clone().route(&turned).clicks
    };
    assert_eq!(turn(&chrome, -1.0), [Control::Scroll(2)]);
    assert_eq!(turn(&chrome, 1.0), [Control::Scroll(-2)]);
    chrome.scroll(2);
    assert_eq!(chrome.list_rows()[0].0, 2);
}

/// The plate of a list's scrollbar goes with the pointer, from the first row to the last, and
/// stands where the rows that show are; a click beside it goes a page on.
#[test]
fn a_list_is_scrolled_by_the_plate_of_its_bar() {
    use crate::railway::WorksPage;
    let press = |chrome: &mut Chrome, (x, y): (f64, f64), down: bool| {
        chrome.route(&poll(Some((x as f32, y as f32)), down, 0));
    };
    for (width, height) in SIZES {
        for (list, tall) in [
            (List::Stations, false),
            (List::Trains, false),
            (List::Trains, true),
            (List::Industry, false),
            (List::Industry, true),
            (List::Companies, true),
        ] {
            let mut chrome = Chrome::new(width, height);
            chrome.set_railway(long_lists(), None);
            chrome.list = Some(list);
            chrome.expanded = tall;
            let name = format!("{width} x {height}, {list:?}, tall {tall}");
            let bar = |chrome: &Chrome| chrome.scrollbar(Roll::Rows).expect("a bar");
            let shows = |chrome: &Chrome| {
                let rows = chrome.list_rows();
                (rows[0].0, rows[rows.len() - 1].0)
            };
            let start = bar(&chrome);
            assert_eq!((start.first, start.all), (0, 40), "{name}");
            assert!(start.plate().bottom() <= start.arrow(true).y, "{name}");
            // It can be hit, however long the list is.
            assert!(start.plate().h >= 13 && start.plate().w >= 13, "{name}");
            let rows = chrome.list_rows();
            assert!(
                rows.iter().all(|row| row.1.right() <= start.place.x),
                "{name}"
            );

            let (x, y) = start.plate().centre();
            press(&mut chrome, (x, y), true);
            assert_eq!(shows(&chrome).0, 0, "{name}: a press alone moves nothing");
            // To the middle, over the end, and back beyond the start.
            let track = start.track();
            press(&mut chrome, (x, track.centre().1), true);
            let middle = shows(&chrome);
            assert!(
                (middle.0 + middle.1).abs_diff(39) <= 3,
                "{name}: {middle:?} is not the middle"
            );
            let off = (bar(&chrome).plate().centre().1 - track.centre().1).abs();
            assert!(off <= track.h as f64 / 40.0 + 1.0, "{name}: {off}");
            press(
                &mut chrome,
                (x - 300.0, track.bottom() as f64 + 400.0),
                true,
            );
            assert_eq!(shows(&chrome).1, 39, "{name}: the last row");
            assert_eq!(bar(&chrome).plate().bottom(), track.bottom(), "{name}");
            assert!(chrome.rect_of(Control::Scroll(1)).is_none(), "{name}");
            assert!(chrome.rect_of(Control::Scroll(-1)).is_some(), "{name}");
            press(&mut chrome, (x, -50.0), true);
            assert_eq!(shows(&chrome).0, 0, "{name}");
            press(&mut chrome, (x, -50.0), false);
            press(&mut chrome, (x, track.centre().1), false);
            assert_eq!(shows(&chrome).0, 0, "{name}: it was let go");

            // A click under the plate, and one over it.
            let last = shows(&chrome).1;
            let under = (x, track.bottom() as f64 - 1.0);
            press(&mut chrome, under, true);
            press(&mut chrome, under, false);
            let page = last.max(1).min(39 - last);
            assert_eq!(shows(&chrome).0, page, "{name}: a page on");
            let over = (x, track.y as f64 + 1.0);
            if bar(&chrome).plate().y as f64 > over.1 {
                press(&mut chrome, over, true);
                press(&mut chrome, over, false);
                assert_eq!(shows(&chrome).0, 0, "{name}: a page back");
            }
        }
    }
    // Where all fits there is none.
    let mut chrome = mapped();
    let mut railway = long_lists();
    railway.stations.truncate(2);
    chrome.set_railway(railway, None);
    chrome.list = Some(List::Stations);
    assert_eq!(chrome.scrollbar(Roll::Rows), None);
    assert_eq!(chrome.works_page(), WorksPage::ForSale);
}

/// A list stays where it is when rows come and go before it, and is there again when it is
/// opened again.
#[test]
fn a_list_keeps_its_place() {
    let mut chrome = mapped();
    chrome.set_railway(long_lists(), None);
    chrome.list = Some(List::Stations);
    chrome.scroll(12);
    let first = |chrome: &Chrome| {
        let (index, _) = chrome.list_rows()[0];
        chrome.railway.stations[index].id
    };
    assert_eq!(first(&chrome), 12);
    let mut fewer = long_lists();
    fewer.stations.drain(3..6);
    chrome.set_railway(fewer, None);
    assert_eq!(first(&chrome), 12, "three before it are gone");
    chrome.set_railway(long_lists(), None);
    assert_eq!(first(&chrome), 12, "and there again");
    assert_eq!(chrome.place_of(List::Stations).first, 12);
    assert_eq!(chrome.place_of(List::Trains).first, 0);
}
