//! The Train tool through the window's visible controls (#313): the
//! panel buys the supported train, offers the stations as stops by name,
//! shows the ordered stops and whether a dispatch would be accepted,
//! cancels a local draft without writing, refuses a missing or
//! disconnected stop with a reason, keeps the purchased train and the
//! draft clear when a dispatch is refused, and follows the train in a
//! roster row that focuses it. No display and no private fixture; it
//! cannot skip.

mod common;
use client_core::Tool;
use common::*;
use engine::session::SessionOrder;
use rt3play::chrome::Control;

fn lines(window: &mut Window) -> Vec<String> {
    window.host.chrome_state(true).activity.lines
}

fn has(window: &mut Window, line: &str) -> bool {
    let lines = lines(window);
    lines.iter().any(|text| text == line)
}

/// The two stations and the route, the Train tool by its button, and a
/// train bought by the panel's Buy button. Four orders.
fn railway_and_train(window: &mut Window) {
    two_stations_and_route(window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    settle(window, 1_200);
    assert_eq!(window.host.orders().len(), 4, "{:?}", window.host.orders());
}

/// The player buys the supported train, selects Boston and Buffalo by
/// their buttons and dispatches: the outcome is in the side panel and
/// the roster row follows the train.
#[test]
fn the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches() {
    let mut window = Window::opened();
    two_stations_and_route(&mut window);

    // Before a purchase the panel names the consist and says what is
    // missing; no station is offered without a train.
    window.click_control(Control::Tool(Tool::Train), 1_000);
    assert!(
        has(&mut window, "CONSIST: Planet Loco + 2 CAR(S)"),
        "{:?}",
        lines(&mut window)
    );
    assert!(has(&mut window, "NO TRAIN: BUY ONE"));
    assert!(has(&mut window, "BUY A TRAIN TO START"));
    assert!(has(&mut window, "LAST: LAID TRACK"));
    assert!(window.chrome.offers().is_empty());

    // Buy by its button.
    window.click_control(Control::Buy, 1_100);
    settle(&mut window, 1_200);
    assert_eq!(window.host.orders().len(), 4);
    assert!(has(&mut window, "TRAIN 1"));
    assert!(has(&mut window, "LAST: BOUGHT TRAIN 1"));

    // The station chooser offers the two stations by name.
    let offers = window.chrome.offers().to_vec();
    assert_eq!(
        offers
            .iter()
            .map(|(_, label)| label.as_str())
            .collect::<Vec<_>>(),
        ["Westville", "Eastburg"]
    );
    window.click_control(Control::AddStop(offers[0].0), 1_300);
    settle(&mut window, 1_400);
    window.click_control(Control::AddStop(offers[1].0), 1_500);
    settle(&mut window, 1_600);
    assert!(
        has(&mut window, "STOPS: Westville > Eastburg"),
        "{:?}",
        lines(&mut window)
    );
    assert!(has(&mut window, "READY TO DISPATCH"));

    // Dispatch by its button.
    window.click_control(Control::Dispatch, 1_700);
    assert_eq!(window.host.orders().len(), 5, "{:?}", window.host.orders());
    assert!(matches!(
        window.host.orders()[4].order,
        SessionOrder::AssignSchedule { train: 1, ref stops, .. } if stops.len() == 2
    ));
    assert!(has(&mut window, "LAST: DISPATCHED TRAIN 1 (2 STOPS)"));

    // The outcome is in the side panel, not only in the title.
    let state = window.host.chrome_state(true);
    assert!(
        state
            .outcome
            .as_deref()
            .is_some_and(|outcome| outcome.starts_with("gold")),
        "{:?}",
        state.outcome
    );
    // The roster row names the train and where it is.
    let row = window.host.roster().expect("a roster row");
    assert!(row.starts_with("TRAIN 1: "), "{row}");

    // A dispatch leaves the tool with no draft: the panel says so, and
    // its Pick button picks the train again for a new schedule.
    assert_eq!(window.host.core().train().picked(), None);
    assert!(has(&mut window, "TRAIN 1: NOT PICKED"));
    assert!(has(&mut window, "BUY ANOTHER TRAIN, OR PICK TRAIN 1"));
    assert!(window.chrome.rect_of(Control::PickTrain).is_some());
    window.click_control(Control::PickTrain, 1_800);
    assert_eq!(window.host.core().train().picked(), Some(1));
    assert!(has(&mut window, "TRAIN 1"));
    assert!(has(&mut window, "STOPS: NONE"));
    assert!(has(&mut window, "REFUSED: TooFewStops"));
    assert_eq!(
        window.chrome.rect_of(Control::PickTrain),
        None,
        "a draft is held"
    );
    // The chooser offers the stations again, and the same schedule is
    // dispatched again, as a sixth order.
    let offers = window.chrome.offers().to_vec();
    assert_eq!(
        offers
            .iter()
            .map(|(_, label)| label.as_str())
            .collect::<Vec<_>>(),
        ["Westville", "Eastburg"]
    );
    window.click_control(Control::AddStop(offers[0].0), 1_900);
    window.click_control(Control::AddStop(offers[1].0), 2_000);
    assert!(has(&mut window, "READY TO DISPATCH"));
    window.click_control(Control::Dispatch, 2_100);
    assert_eq!(window.host.orders().len(), 6, "{:?}", window.host.orders());
}

/// Clear drops the stops chosen so far, and Remove takes the last one
/// off: both are local, so nothing is ordered and the digest is the
/// session's as it was.
#[test]
fn a_local_draft_is_canceled_without_writes() {
    let mut window = Window::opened();
    railway_and_train(&mut window);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 1_300);
    settle(&mut window, 1_400);
    window.click_control(Control::AddStop(offers[1].0), 1_500);
    settle(&mut window, 1_600);
    assert_eq!(window.host.core().train().stops().len(), 2);
    let digest = window.host.session().state_digest();

    window.click_control(Control::RemoveStop, 1_700);
    assert_eq!(window.host.core().train().stops(), [offers[0].0]);
    assert!(has(&mut window, "STOPS: Westville"));

    window.click_control(Control::ClearStops, 1_800);
    assert!(window.host.core().train().stops().is_empty());
    assert_eq!(
        window.host.core().train().picked(),
        Some(1),
        "the train is still picked"
    );
    assert!(has(&mut window, "STOPS: NONE"));
    assert_eq!(window.host.orders().len(), 4);
    assert_eq!(window.host.session().state_digest(), digest);
}

/// A missing stop, and a stop on no track, are refused with a reason
/// before the dispatch and by it.
#[test]
fn a_missing_or_disconnected_stop_is_refused_with_a_reason() {
    let mut window = Window::opened();
    railway_and_train(&mut window);
    let offers = window.chrome.offers().to_vec();

    // One stop is too few.
    window.click_control(Control::AddStop(offers[0].0), 1_300);
    settle(&mut window, 1_400);
    assert!(
        has(&mut window, "REFUSED: TooFewStops"),
        "{:?}",
        lines(&mut window)
    );
    let activity = window.host.chrome_state(true).activity;
    assert_eq!(activity.next.as_deref(), Some("ADD A SECOND STOP"));
    window.click_control(Control::Dispatch, 1_500);
    assert_eq!(window.host.orders().len(), 4, "nothing was dispatched");
    assert!(
        window
            .host
            .message()
            .is_some_and(|message| message.contains("TooFewStops")),
        "{:?}",
        window.host.message()
    );

    // A stop on no track: with no route laid, the stations are on no
    // chain, and a draft that names them is refused for that.
    let mut bare = Window::opened();
    two_stations(&mut bare);
    bare.click_control(Control::Tool(Tool::Train), 1_000);
    bare.click_control(Control::Buy, 1_100);
    settle(&mut bare, 1_200);
    assert!(bare.chrome.offers().is_empty(), "no station is on a chain");
    let stations = bare.host.session().built_stations().to_vec();
    bare.host.add_stop(stations[0].id);
    bare.host.add_stop(stations[1].id);
    assert!(
        has(&mut bare, "REFUSED: StopNotOnChain"),
        "{:?}",
        lines(&mut bare)
    );
    let activity = bare.host.chrome_state(true).activity;
    assert_eq!(
        activity.next.as_deref(),
        Some("REMOVE THE STOP THAT IS NOT ON THE TRACK")
    );
    bare.click_control(Control::Dispatch, 1_300);
    assert_eq!(bare.host.orders().len(), 3);
}

/// When the purchase succeeds and the dispatch is refused, the purchased
/// train and the editable draft are still clear: the panel names the
/// train, keeps the stops chosen, and says why the dispatch is refused.
#[test]
fn a_refused_dispatch_keeps_the_purchased_train_and_the_draft_clear() {
    let mut window = Window::opened();
    railway_and_train(&mut window);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 1_300);
    settle(&mut window, 1_400);
    window.click_control(Control::Dispatch, 1_500);

    assert_eq!(window.host.orders().len(), 4, "the purchase stands");
    assert_eq!(window.host.core().train().picked(), Some(1));
    assert_eq!(window.host.core().train().stops(), [offers[0].0]);
    assert!(has(&mut window, "TRAIN 1"));
    assert!(has(&mut window, "STOPS: Westville"));
    assert!(has(&mut window, "REFUSED: TooFewStops"));
    assert!(has(&mut window, "LAST: BOUGHT TRAIN 1"));

    // The draft is still the player's: Clear empties it and the train
    // stays picked.
    window.click_control(Control::ClearStops, 1_600);
    assert!(window.host.core().train().stops().is_empty());
    assert_eq!(window.host.core().train().picked(), Some(1));
    // With both stops it is ready, and the dispatch is the fifth order.
    settle(&mut window, 1_700);
    window.click_control(Control::AddStop(offers[0].0), 1_800);
    settle(&mut window, 1_900);
    window.click_control(Control::AddStop(offers[1].0), 2_000);
    settle(&mut window, 2_100);
    assert!(has(&mut window, "READY TO DISPATCH"));
    window.click_control(Control::Dispatch, 2_200);
    assert_eq!(window.host.orders().len(), 5);
}

/// The roster row follows the train from stop to stop, and its Focus
/// button moves the view to the train.
#[test]
fn the_roster_row_follows_the_train_and_focuses_it() {
    let mut window = Window::opened();
    railway_and_train(&mut window);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 1_300);
    settle(&mut window, 1_400);
    window.click_control(Control::AddStop(offers[1].0), 1_500);
    settle(&mut window, 1_600);
    // Before the dispatch there is no route and no roster row.
    assert_eq!(window.host.roster(), None);
    assert_eq!(window.chrome.rect_of(Control::FocusTrain), None);

    window.click_control(Control::Dispatch, 1_700);
    settle(&mut window, 1_800);
    let row = window.host.roster().expect("a roster row");
    assert_eq!(row, "TRAIN 1: AT Westville Station");
    assert!(has(&mut window, "TRAIN 1: AT Westville Station"));

    // Focus moves the view's centre to the train.
    let at = window.host.train_at().expect("the train is drawn");
    window.click_control(Control::FocusTrain, 1_900);
    let centre = window.host.view().centre();
    assert!(
        (centre[0] - at[0]).abs() < 1e-6 && (centre[1] - at[1]).abs() < 1e-6,
        "{centre:?} is not {at:?}"
    );

    // Time runs: the train leaves the first stop for the second.
    window.host.advance(60);
    let row = window.host.roster().expect("a roster row");
    assert_ne!(row, "TRAIN 1: AT Westville Station");
    assert!(row.contains("Eastburg Station"), "{row}");
    assert!(window.host.train_at().is_some());

    // The trip ends at the second stop. For the tick between two trips
    // the row stays, naming where the trip ended; then the next trip
    // starts at the first stop.
    let mut ticks = 0;
    while window.host.session().player_train().is_some() {
        window.host.advance(1);
        ticks += 1;
        assert!(ticks < 5_000, "the trip ends");
    }
    assert_eq!(
        window.host.roster().as_deref(),
        Some("TRAIN 1: AT Eastburg Station")
    );
    window.host.advance(1);
    assert_eq!(
        window.host.roster().as_deref(),
        Some("TRAIN 1: AT Westville Station")
    );
}
