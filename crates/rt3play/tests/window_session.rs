//! Save, reopen and the outcome through the window's visible controls
//! (#314, U2): Save and Load in the file menu keep the session and bring
//! it back — the date, the railway, the train and the outcome — a failed
//! save is not shown as a success and does not close the window, an invalid or locked pair is reported
//! and the session in the window stays, and the medal is presented over
//! the world. No display and no private fixture; it cannot skip.

mod common;
use client_core::Tool;
use common::*;
use rt3play::chrome::{Control, Rect};
use rt3play::PointerState;

/// The railway, a bought train and a dispatch, through the visible
/// controls: two stations, the route, the train, both stops, Dispatch.
/// Five orders, and the scenario is decided.
fn railway_and_train(window: &mut Window) {
    two_stations_and_route(window);
    dispatch_train(window);
}

/// The Train tool's buttons: Buy, both stops by their buttons, Dispatch.
fn dispatch_train(window: &mut Window) {
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 1_200);
    window.click_control(Control::AddStop(offers[1].0), 1_300);
    window.click_control(Control::Dispatch, 1_400);
}

fn files(window: &mut Window) -> rt3play::chrome::Files {
    window
        .host
        .chrome_state(true)
        .files
        .expect("the session is kept in a pair")
}

fn message(window: &mut Window) -> String {
    window.host.message().unwrap_or_default()
}

/// The player saves by the Save button and reopens by the Reopen button:
/// the date, the railway, the train and the outcome come back as they
/// were saved.
#[test]
fn save_and_reopen_by_visible_controls_bring_the_date_railway_train_and_outcome_back() {
    let (mut window, pair) = Window::kept();
    railway_and_train(&mut window);
    window.click_control(Control::Continue, 1_500);
    window.host.advance(120);
    let digest = window.host.session().state_digest();
    let date = window.host.session().date().map(|date| date.to_string());
    assert_eq!(date.as_deref(), Some("March 1840"), "{date:?}");

    // Save by its button: the menu says what was done, and where the
    // session is kept.
    window.click_control(Control::Save, 1_600);
    assert_eq!(pair.borrow().saves, 1);
    let kept = files(&mut window);
    assert_eq!(kept.kept_in, "session.json + orders.jsonl");
    assert_eq!(kept.status.as_deref(), Some("Saved at tick 120"));
    assert!(kept.ok);
    assert_eq!(message(&mut window), "", "a save that worked says nothing");

    // Time passes: the session is two months further on.
    window.host.advance(100);
    assert_eq!(window.host.session().tick(), 220);
    assert_ne!(window.host.session().state_digest(), digest);
    let view = *window.host.view();

    // Reopen by its button: what was saved is what the window shows.
    window.click_control(Control::Reopen, 1_700);
    assert_eq!(pair.borrow().reopens, 1);
    assert_eq!(window.host.session().tick(), 120);
    assert_eq!(
        window.host.session().date().map(|date| date.to_string()),
        date
    );
    assert_eq!(window.host.session().state_digest(), digest);
    // The railway: two stations and the route between them.
    assert_eq!(window.host.session().built_stations().len(), 2);
    assert_eq!(window.host.session().network().paths().len(), 3);
    // The train: bought, dispatched, and in the roster.
    assert!(
        window.host.session().player_route().is_some(),
        "the train runs"
    );
    let row = window.host.roster().expect("a roster row");
    assert!(row.starts_with("Train 1: "), "{row}");
    assert!(window.host.train_at().is_some(), "the train is drawn");
    // The outcome, in the objective's pane and in the window's own words.
    let state = window.host.chrome_state(true);
    assert!(
        state
            .outcome
            .as_deref()
            .is_some_and(|o| o.starts_with("gold")),
        "{:?}",
        state.outcome
    );
    assert_eq!(state.outcome_title.as_deref(), Some("Gold medal"));
    let kept = state.files.expect("files");
    assert_eq!(kept.status.as_deref(), Some("Loaded at tick 120"));
    assert!(kept.ok);
    // The view stays where the player left it, and no draft is held.
    assert_eq!(*window.host.view(), view);
    assert_eq!(window.host.core().train().picked(), None);
}

/// A save that fails is not shown as a success: the bar says so beside
/// Save, the message says why, and the session is as it was.
#[test]
fn a_failed_save_is_not_presented_as_success() {
    let (mut window, pair) = Window::kept();
    railway_and_train(&mut window);
    let digest = window.host.session().state_digest();
    pair.borrow_mut().fail_save = Some("the disk is full".to_string());

    window.click_control(Control::Save, 1_500);
    assert_eq!(pair.borrow().saves, 1);
    let kept = files(&mut window);
    assert_eq!(kept.status.as_deref(), Some("Not saved"));
    assert!(!kept.ok);
    assert_eq!(message(&mut window), "Not saved: the disk is full");
    assert_eq!(window.host.session().state_digest(), digest);

    // It is said over the world, and written in the help strip in the
    // colour of a refusal while the pointer is still on Save.
    assert_eq!(window.chrome.banner(), Some("Not saved"));
    let help = Rect {
        x: 0,
        y: 566,
        w: i64::from(WIDTH),
        h: 34,
    };
    let frame = window.frame();
    assert!(count(&frame, help, REFUSED) > 50, "in the refusal's ink");
    assert_eq!(count(&frame, help, KEPT), 0, "and not in a success's");

    // When the pair saves again, the menu says so.
    pair.borrow_mut().fail_save = None;
    window.click_control(Control::Save, 1_600);
    let kept = files(&mut window);
    assert_eq!(kept.status.as_deref(), Some("Saved at tick 0"));
    assert!(kept.ok);
    assert_eq!(window.chrome.banner(), Some("Saved at tick 0"));
    settle(&mut window, 1_700);
    let frame = window.frame();
    assert!(count(&frame, help, KEPT) > 50);
    assert_eq!(count(&frame, help, REFUSED), 0);
    assert_eq!(message(&mut window), "");
}

/// A pair that cannot be opened is reported, and the session in the
/// window stays as it is.
#[test]
fn an_invalid_pair_is_reported_and_the_session_stays() {
    let (mut window, pair) = Window::kept();
    railway_and_train(&mut window);
    window.click_control(Control::Continue, 1_500);
    window.host.advance(10);
    let digest = window.host.session().state_digest();
    pair.borrow_mut().invalid = Some("the log does not continue the checkpoint".to_string());

    window.click_control(Control::Reopen, 1_600);
    assert_eq!(pair.borrow().reopens, 1);
    let kept = files(&mut window);
    assert_eq!(kept.status.as_deref(), Some("Not loaded"));
    assert!(!kept.ok);
    assert_eq!(
        message(&mut window),
        "Not reopened: the log does not continue the checkpoint"
    );
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.session().tick(), 10);

    // The window holds the pair again: a save goes through.
    pair.borrow_mut().invalid = None;
    window.click_control(Control::Save, 1_700);
    assert_eq!(pair.borrow().saves, 1);
    let kept = files(&mut window);
    assert_eq!(kept.status.as_deref(), Some("Saved at tick 10"));
    assert!(kept.ok);
}

/// A pair another program holds is reported, and nothing more is written
/// to it.
#[test]
fn a_locked_pair_is_reported_and_nothing_more_is_written() {
    let (mut window, pair) = Window::kept();
    railway_and_train(&mut window);
    window.click_control(Control::Continue, 1_500);
    let digest = window.host.session().state_digest();
    pair.borrow_mut().locked = true;

    window.click_control(Control::Reopen, 1_600);
    let kept = files(&mut window);
    assert_eq!(kept.status.as_deref(), Some("Not loaded"));
    let said = message(&mut window);
    assert!(
        said.starts_with("Not reopened: another rt3ctl command is updating the pair"),
        "{said}"
    );
    assert!(said.contains("locked by another program"), "{said}");
    assert_eq!(window.host.session().state_digest(), digest);

    // Nothing more is written: the next save fails and says why.
    window.click_control(Control::Save, 1_700);
    let kept = files(&mut window);
    assert_eq!(kept.status.as_deref(), Some("Not saved"));
    assert!(!kept.ok);
    assert_eq!(message(&mut window), format!("Not saved: {LOCKED}"));
    assert_eq!(window.host.session().state_digest(), digest);
}

/// The medal is presented over the world when the scenario is decided:
/// the sheet takes the pointer for itself, and Continue dismisses it.
#[test]
fn the_medal_is_presented_in_the_game_view_and_dismissed() {
    let (mut window, _pair) = Window::kept();
    two_stations_and_route(&mut window);
    // While the scenario is pending there is no sheet.
    assert_eq!(window.chrome.result_rect(), None);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 1_200);
    window.click_control(Control::AddStop(offers[1].0), 1_300);

    // The dispatch decides it: the sheet opens over the world.
    window.click_control(Control::Dispatch, 1_400);
    let sheet = window.chrome.result_rect().expect("the outcome's sheet");
    let viewport = window.chrome.viewport();
    assert!(viewport.contains(sheet.x as f64, sheet.y as f64));
    assert!(sheet.bottom() <= viewport.bottom());
    // The headline is written on it in the note's ink, the outcome and the
    // objective in the words' own.
    let frame = window.frame();
    assert!(count(&frame, sheet, NOTE) > 100, "the headline");
    assert!(count(&frame, sheet, [238, 236, 214]) > 200, "the words");

    // The sheet takes the pointer for itself: a click on it, beside its
    // button, reaches no world.
    let on_sheet = (sheet.right() as f32 - 20.0, sheet.y as f32 + 20.0);
    let pressed = window.poll(&pointer(Some(on_sheet), true, 0.0, 1_500));
    assert_eq!(pressed.world.pointer, PointerState::default());
    let released = window.poll(&pointer(Some(on_sheet), false, 0.0, 1_540));
    assert!(released.clicks.is_empty());

    // Continue dismisses it; the outcome stays in the objective's pane, and
    // the sheet does not open again while the outcome is the same.
    window.click_control(Control::Continue, 1_600);
    assert_eq!(window.chrome.result_rect(), None);
    assert_eq!(window.chrome.rect_of(Control::Continue), None);
    settle(&mut window, 1_700);
    assert_eq!(window.chrome.result_rect(), None);
    let state = window.host.chrome_state(true);
    assert!(state
        .outcome
        .as_deref()
        .is_some_and(|o| o.starts_with("gold")));
    assert_eq!(state.outcome_title.as_deref(), Some("Gold medal"));
}

/// One sheet at a time: the briefing takes the place of the outcome's
/// sheet, its button is its own, and closing it leaves the world open.
#[test]
fn the_briefing_takes_the_place_of_the_outcomes_sheet() {
    let (mut window, _pair) = Window::kept();
    railway_and_train(&mut window);
    assert!(window.chrome.result_open());
    window.click_control(Control::Briefing, 1_500);
    assert!(window.chrome.briefing_open());
    assert_eq!(window.chrome.result_rect(), None);
    assert_eq!(window.chrome.rect_of(Control::Continue), None);
    let (x, y) = rect_of(&window.chrome, Control::Start).centre();
    assert_eq!(window.chrome.control_at(x, y), Some(Control::Start));
    window.click_control(Control::Start, 1_600);
    assert!(!window.chrome.briefing_open());
    assert_eq!(window.chrome.result_rect(), None, "it was seen");
}

/// The file menu takes the place of the outcome's sheet too, which is there again after it (#769).
#[test]
fn the_file_menu_stands_alone_over_the_outcome() {
    let (mut window, _pair) = Window::kept();
    railway_and_train(&mut window);
    assert!(window.chrome.result_open());
    window.click_control(Control::File, 1_500);
    assert!(window.chrome.file_open());
    assert_eq!(window.chrome.result_rect(), None);
    assert_eq!(window.chrome.open(), ["file menu"]);
    window.click_control(Control::CloseFile, 1_600);
    assert_eq!(window.chrome.open(), ["result"]);
    window.click_control(Control::Continue, 1_700);
    assert_eq!(window.chrome.result_rect(), None);
}

/// Quit saves and closes. When the save fails the window stays and says
/// why, and only a second click on Quit leaves without the railway.
#[test]
fn quit_saves_first_and_a_failed_save_keeps_the_window_open() {
    let (mut window, pair) = Window::kept();
    window.click_control(Control::Start, 50);
    window.click_control(Control::Quit, 100);
    assert!(window.chrome.quitting());
    assert_eq!(pair.borrow().saves, 1);

    let (mut window, pair) = Window::kept();
    window.click_control(Control::Start, 50);
    pair.borrow_mut().fail_save = Some("the disk is full".to_string());
    window.click_control(Control::Quit, 100);
    assert!(!window.chrome.quitting(), "the window stays");
    assert!(window.chrome.file_open());
    assert_eq!(window.chrome.banner(), Some("Not saved"));
    assert_eq!(message(&mut window), "Not saved: the disk is full");
    // Another click in between: Quit warns again.
    window.click_control(Control::CloseFile, 1_000);
    window.click_control(Control::Quit, 2_000);
    assert!(!window.chrome.quitting(), "the warning is given again");
    window.click_control(Control::Quit, 3_000);
    assert!(window.chrome.quitting(), "the second click leaves");
}
