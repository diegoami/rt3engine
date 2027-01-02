//! The buttons in their brass: every word has room on its button, and no button lies on
//! another, on whatever page and at whatever size (`docs/evidence/original-buttons-v1.md`).

mod common;

use std::collections::{BTreeMap, BTreeSet};

use client_core::Tool;
use common::{over, session_with, settle, wander, Installed, Window};
use engine::prices::Prices;
use raster2d::Frame;
use rt3play::chrome::{Control, Rect};
use rt3play::skin::Board;
use rt3play::{HostKey, Poll};

const SIZES: [(u32, u32); 6] = [
    (640, 480),
    (800, 600),
    (1024, 768),
    (1366, 768),
    (1707, 960),
    (2560, 1440),
];

/// The upper part of a sheet's frame is the installation's own picture of it, pixel by pixel
/// where that is solid: once every sheet had parts of another picture there, and words had
/// room on it all the same.
fn has_its_frame(window: &Window, shown: &Frame, sheet: Rect, name: &str) {
    const FRAME: (&str, usize) = ("DefaultDialog.imb", 0);
    let skin = window.chrome.skin();
    let (width, height) = (shown.width, shown.height);
    let board = Board::of(width, height);
    let on = |colour| {
        let mut frame = Frame::new(width, height, colour);
        let at = (sheet.x, sheet.y);
        skin.image(&mut frame, &board, FRAME, at, None)
            .then_some(frame)
    };
    let (Some(light), Some(dark)) = (on([255; 3]), on([0; 3])) else {
        return;
    };
    let (_, high) = skin.size(&board, FRAME.0, FRAME.1).expect("its size");
    let (mut solid, mut same) = (0, 0);
    for y in sheet.y.max(0)..sheet.y + high / 2 {
        for x in sheet.x..sheet.right() {
            let at = |frame: &Frame| frame.pixel(x as u32, y as u32);
            if at(&light) == at(&dark) {
                solid += 1;
                same += usize::from(at(&light) == at(shown));
            }
        }
    }
    assert!(solid > 500, "{name}: {solid} pixels of its frame");
    assert!(
        same * 100 > solid * 97,
        "{name} at {width}: {same} of {solid} are its frame's"
    );
}

/// Clicks so often on what was clicked least, and draws the controls after each.
fn wander_through(
    window: &mut Window,
    clicks: usize,
    size: (u32, u32),
    framed: &mut BTreeSet<&'static str>,
) -> usize {
    let mut known = BTreeMap::new();
    let world = window.host.frame().expect("drawable");
    let mut now = 1_000;
    let mut seen = BTreeSet::new();
    for click in 0..clicks {
        let least = wander::least_known(&window.chrome, &mut known);
        // The menu has no button of its own in a small window.
        match least.filter(|_| click % 60 != 59) {
            Some((x, y)) => {
                window.click((x as f32, y as f32), now);
            }
            None => {
                window.poll(&Poll {
                    keys: vec![HostKey::Escape],
                    t_ms: now,
                    ..Poll::default()
                });
            }
        }
        window.poll(&common::pointer(None, false, 0.0, now + 50));
        now += 100;
        let state = window.host.chrome_state(window.clock.paused());
        let frame = window.chrome.compose(&world, &state);
        let cramped = window.chrome.skin().cramped();
        assert!(cramped.is_empty(), "{size:?}: no room: {cramped:?}");
        let cut = window.chrome.skin().cut();
        assert!(cut.is_empty(), "{size:?}: cut off: {cut:?}");
        let sheets = wander::sheets(&window.chrome);
        assert!(
            sheets.len() < 2,
            "{size:?}: sheets on each other: {sheets:?}"
        );
        for (sheet, rect) in sheets {
            // The ledger is a book with a cover of its own, the papers are printed on theirs,
            // and the stock market stands in place of the panes.
            let book = window.chrome.controls();
            let book = book.iter().any(|(control, _)| {
                matches!(control, Control::TurnLedger(_) | Control::Trade { .. })
            });
            let paper = window.chrome.open();
            let book = book || paper.iter().any(|words| words.ends_with("newspaper"));
            // The file menu is a picture of its own in the original's art.
            let own = book || sheet == "file menu";
            if !own && seen.insert(sheet) {
                has_its_frame(window, &frame, rect, sheet);
                framed.insert(sheet);
            }
        }
        let on = wander::on_each_other(&window.chrome);
        assert!(on.is_empty(), "{size:?}: {on:?}");
    }
    known.len()
}

#[test]
fn every_word_has_room_without_an_installation() {
    for size in SIZES {
        let prices = Prices::new(50_000.0, Vec::new());
        let session = session_with(900_000.0).with_prices(prices);
        let mut window = over(session.expect("a game with costs"));
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        let kinds = wander_through(&mut window, 150, size, &mut BTreeSet::new());
        assert!(kinds > 40, "{size:?}: {kinds} kinds of control");
    }
}

#[test]
fn every_word_has_room_in_the_originals_letters() {
    let dir = std::env::temp_dir().join(format!("rt3play-buttons-{}", std::process::id()));
    let mut framed = BTreeSet::new();
    for (index, size) in SIZES.into_iter().enumerate() {
        let map = ["Mississippi Valley", "France", "War Effort"][index % 3];
        std::fs::create_dir_all(&dir).expect("a directory");
        let Some(mut window) = Installed::open_map(&dir, map, size, true) else {
            eprintln!("RT3_HOME unset; skipping the original's letters");
            return;
        };
        let kinds = wander_through(&mut window, 170, size, &mut framed);
        assert!(kinds > 60, "{size:?}: {kinds} kinds of control");
        drop(window);
        let _ = std::fs::remove_dir_all(&dir);
    }
    // A sandbox has neither a goal nor money, and every button of its own.
    for size in [(640, 480), (1920, 1080)] {
        std::fs::create_dir_all(&dir).expect("a directory");
        let window = Installed::open_sandbox(&dir, "Germany", size);
        let kinds = wander_through(&mut window.expect("a sandbox"), 170, size, &mut framed);
        assert!(kinds > 40, "{size:?}: {kinds} kinds of control");
        let _ = std::fs::remove_dir_all(&dir);
    }
    // The kinds of sheet whose frame was held against the installation's.
    for sheet in [
        "briefing",
        "bank",
        "cargo or ledger",
        "industry",
        "news",
        "rights",
    ] {
        assert!(framed.contains(sheet), "{sheet} never opened: {framed:?}");
    }
}

/// The line of the medals tells to its end, which is the year in which the game is lost, in
/// every window: a mend of it was once guarded by nothing (#779).
#[test]
fn the_line_of_the_medals_is_told_to_its_end() {
    let dir = std::env::temp_dir().join(format!("rt3play-medals-{}", std::process::id()));
    for map in ["Mississippi Valley", "France", "War Effort"] {
        std::fs::create_dir_all(&dir).expect("a directory");
        let Some(mut window) = Installed::open_map(&dir, map, SIZES[0], true) else {
            eprintln!("RT3_HOME unset; skipping the line of the medals");
            return;
        };
        window.click_control(Control::Start, 10);
        window.read_on(60);
        for (nth, size) in SIZES
            .into_iter()
            .chain([(720, 480), (1000, 1000)])
            .enumerate()
        {
            rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
            settle(&mut window, 1_000 + 100 * nth as u64);
            let world = window.host.frame().expect("drawable");
            let state = window.host.chrome_state(window.clock.paused());
            assert!(state.lost.is_some(), "{map} can be lost");
            window.chrome.compose(&world, &state);
            let cut = window.chrome.skin().cut();
            assert!(cut.is_empty(), "{map} at {size:?}: cut off: {cut:?}");
        }
        drop(window);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A new game has no track to hang a wire over: the button says so.
#[test]
fn a_wire_over_all_track_is_refused_where_there_is_none() {
    let dir = std::env::temp_dir().join(format!("rt3play-no-track-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(mut window) = Installed::open_map(&dir, "France", (800, 600), true) else {
        eprintln!("RT3_HOME unset; skipping a map with electric track");
        return;
    };
    window.click_control(Control::Start, 10);
    window.read_on(60);
    window.click_control(Control::Tool(Tool::Track), 500);
    settle(&mut window, 600);
    window.click_control(Control::WireAll, 700);
    settle(&mut window, 800);
    let card = window.host.railway().take.expect("why not");
    assert!(!card.sure && !card.line, "{card:?}");
    assert!(
        card.title.starts_with("There is no track of yours"),
        "{card:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// In a small window the bar has no button for the menu: the folder's sheet leads to it, so
/// that the options and the start screen are reached with the mouse alone.
#[test]
fn the_folder_leads_to_the_menu_at_every_size() {
    use rt3play::chrome::{MenuDo, MenuPage};
    for size in SIZES {
        let mut window = over(session_with(900_000.0));
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        window.click_control(Control::Start, 100);
        window.click_control(Control::File, 200);
        settle(&mut window, 250);
        window.click_control(Control::Settings, 300);
        settle(&mut window, 350);
        assert!(window.chrome.file_rect().is_none(), "{size:?}");
        let options = Control::Menu(MenuDo::Show(MenuPage::Options));
        window.click_control(options, 400);
        settle(&mut window, 450);
        let back = Control::Menu(MenuDo::Show(MenuPage::Main));
        assert!(window.chrome.rect_of(back).is_some(), "{size:?}");
        window.click_control(back, 500);
        settle(&mut window, 550);
        let leave = Control::Menu(MenuDo::Leave);
        assert!(window.chrome.rect_of(leave).is_some(), "{size:?}");
    }
}
