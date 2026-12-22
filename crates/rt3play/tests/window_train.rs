//! The Train tool through the window's visible controls (#313, U4): it
//! buys the supported train, offers the stations as stops by name, says
//! whether a dispatch would be accepted, drops a local draft without
//! writing, refuses a missing or disconnected stop with a reason, keeps
//! the bought train and the draft when a dispatch is refused, and finds
//! the running train. What is checked is the clicks, the orders and what
//! is said, not where the controls stand. No display and no private
//! fixture; it cannot skip.

mod common;
use client_core::Tool;
use common::*;
use engine::session::SessionOrder;
use engine::track::distance;
use rt3play::chrome::Control;

/// Why the draft would not be dispatched, and what to do about it.
fn blocked(window: &Window) -> Option<(String, String)> {
    window.host.railway().blocked
}

fn names(window: &Window) -> Vec<String> {
    let offers = window.chrome.offers();
    offers.iter().map(|(_, label)| label.clone()).collect()
}

/// The two stations and the route, the Train tool by its button, and a
/// train bought by its Buy button. Four orders.
fn railway_and_train(window: &mut Window) {
    two_stations_and_route(window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    settle(window, 1_200);
    assert_eq!(window.host.orders().len(), 4, "{:?}", window.host.orders());
}

/// Both stops by their buttons.
fn both_stops(window: &mut Window, t_ms: u64) {
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), t_ms);
    window.click_control(Control::AddStop(offers[1].0), t_ms + 100);
}

/// The player buys the supported train, selects the two stations by their
/// buttons and dispatches: five orders, and the scenario is won. The same
/// train is then given its stops again, as a sixth order.
#[test]
fn the_train_tool_buys_selects_stops_by_visible_controls_and_dispatches() {
    let mut window = Window::opened();
    two_stations_and_route(&mut window);

    // Before a purchase the consist is named, there is no draft, and no
    // station is offered without a train.
    window.click_control(Control::Tool(Tool::Train), 1_000);
    let railway = window.host.railway();
    assert!(railway.consist.contains("Planet Loco"), "{railway:?}");
    assert_eq!(railway.owned, None);
    assert!(!railway.drafting);
    assert!(window.chrome.offers().is_empty());
    assert_eq!(window.chrome.rect_of(Control::Dispatch), None);

    // Buy by its button: an order at once, and the train is picked.
    window.click_control(Control::Buy, 1_100);
    assert_eq!(window.host.orders().len(), 4);
    assert!(matches!(
        window.host.orders()[3].order,
        SessionOrder::BuyTrain { .. }
    ));
    let railway = window.host.railway();
    assert_eq!(railway.owned, Some(1));
    assert!(railway.drafting);

    // The station chooser offers the two stations by name.
    assert_eq!(names(&window), ["Westville", "Eastburg"]);
    let offers = window.chrome.offers().to_vec();
    both_stops(&mut window, 1_300);
    assert_eq!(
        window.host.core().train().stops(),
        [offers[0].0, offers[1].0],
        "in the order clicked"
    );
    assert_eq!(blocked(&window), None, "ready");

    // Dispatch by its button.
    window.click_control(Control::Dispatch, 1_700);
    assert_eq!(window.host.orders().len(), 5, "{:?}", window.host.orders());
    assert!(matches!(
        window.host.orders()[4].order,
        SessionOrder::AssignSchedule { train: 1, ref stops, .. } if stops.len() == 2
    ));
    let state = window.host.chrome_state(true);
    assert!(
        state
            .outcome
            .as_deref()
            .is_some_and(|outcome| outcome.starts_with("gold")),
        "{:?}",
        state.outcome
    );
    assert_eq!(state.outcome_title.as_deref(), Some("Gold medal"));
    let row = window.host.roster().expect("the running train");
    assert!(row.starts_with("Train 1: "), "{row}");
    let route: Vec<String> = window
        .host
        .railway()
        .route
        .into_iter()
        .map(|stop| stop.name)
        .collect();
    assert_eq!(route, ["Westville", "Eastburg"]);

    // A dispatch leaves the tool with no draft; the train is picked again
    // by its button and sent off again.
    assert_eq!(window.host.core().train().picked(), None);
    window.click_control(Control::Continue, 1_750);
    window.click_control(Control::PickTrain, 1_800);
    assert_eq!(window.host.core().train().picked(), Some(1));
    assert!(window.host.core().train().stops().is_empty());
    assert_eq!(window.chrome.rect_of(Control::PickTrain), None);
    assert_eq!(names(&window), ["Westville", "Eastburg"]);
    both_stops(&mut window, 1_900);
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
    both_stops(&mut window, 1_300);
    assert_eq!(window.host.core().train().stops().len(), 2);
    let digest = window.host.session().state_digest();

    window.click_control(Control::RemoveStop, 1_700);
    assert_eq!(window.host.core().train().stops(), [offers[0].0]);

    window.click_control(Control::ClearStops, 1_800);
    assert!(window.host.core().train().stops().is_empty());
    assert_eq!(
        window.host.core().train().picked(),
        Some(1),
        "the train is still picked"
    );
    assert_eq!(window.host.orders().len(), 4);
    assert_eq!(window.host.session().state_digest(), digest);
}

/// A missing stop, and a stop on no track, are refused with a reason and
/// a remedy before the dispatch and by it.
#[test]
fn a_missing_or_disconnected_stop_is_refused_with_a_reason() {
    let mut window = Window::opened();
    railway_and_train(&mut window);
    let offers = window.chrome.offers().to_vec();

    // One stop is too few.
    window.click_control(Control::AddStop(offers[0].0), 1_300);
    let (reason, remedy) = blocked(&window).expect("a reason");
    assert_eq!(reason, "The route needs two stops");
    assert_eq!(remedy, "Add a second stop.");
    window.click_control(Control::Dispatch, 1_500);
    assert_eq!(window.host.orders().len(), 4, "nothing was dispatched");
    // The train window says so while it is open, in the refusal's ink.
    let room = window.chrome.train_rect().expect("the train window");
    assert!(count(&window.frame(), room, REFUSED) > 100);
    assert_eq!(blocked(&window), Some((reason, remedy)));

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
    let (reason, remedy) = blocked(&bare).expect("a reason");
    assert_eq!(reason, "A stop has no track");
    assert!(remedy.starts_with("Remove the stop"), "{remedy}");
    bare.click_control(Control::Dispatch, 1_300);
    assert_eq!(bare.host.orders().len(), 3);
}

/// When the purchase succeeds and the dispatch is refused, the bought
/// train and the draft stay, and the draft is completed without a second
/// purchase.
#[test]
fn a_refused_dispatch_keeps_the_purchased_train_and_the_draft() {
    let mut window = Window::opened();
    railway_and_train(&mut window);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 1_300);
    window.click_control(Control::Dispatch, 1_500);

    assert_eq!(window.host.orders().len(), 4, "the purchase stands");
    assert_eq!(window.host.core().train().picked(), Some(1));
    assert_eq!(window.host.core().train().stops(), [offers[0].0]);
    assert_eq!(window.host.railway().owned, Some(1));
    assert!(blocked(&window).is_some());

    window.click_control(Control::ClearStops, 1_600);
    assert!(window.host.core().train().stops().is_empty());
    assert_eq!(window.host.core().train().picked(), Some(1));
    settle(&mut window, 1_700);
    both_stops(&mut window, 1_800);
    assert_eq!(blocked(&window), None);
    window.click_control(Control::Dispatch, 2_200);
    assert_eq!(window.host.orders().len(), 5);
    let bought = window
        .host
        .orders()
        .iter()
        .filter(|timed| matches!(timed.order, SessionOrder::BuyTrain { .. }))
        .count();
    assert_eq!(bought, 1, "one purchase");
}

/// What the train is doing is said from stop to stop, and its button
/// brings it to the middle of the view.
#[test]
fn the_running_train_is_named_stop_by_stop_and_found_by_its_button() {
    let mut window = Window::opened();
    railway_and_train(&mut window);
    both_stops(&mut window, 1_300);
    // Before the dispatch there is no route and no train to find.
    assert_eq!(window.host.roster(), None);
    assert_eq!(window.chrome.rect_of(Control::FocusTrain), None);

    window.click_control(Control::Dispatch, 1_700);
    window.click_control(Control::Continue, 1_750);
    settle(&mut window, 1_800);
    let row = window.host.roster().expect("the running train");
    assert_eq!(row, "Train 1: at Westville Station");

    let at = window.host.train_at().expect("the train is drawn");
    window.host.look_at([3000.0, 3000.0]);
    window.click_control(Control::FocusTrain, 1_900);
    assert!(from_middle(&window, at) < 4.0, "{at:?}");

    // Time runs: the train leaves the first stop for the second.
    window.host.advance(60);
    let row = window.host.roster().expect("the running train");
    assert!(row.contains("Eastburg Station"), "{row}");
    let moved = window.host.train_at().expect("the train is drawn");
    assert!(distance(moved, at) > 1.0);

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
        Some("Train 1: at Eastburg Station")
    );
    window.host.advance(1);
    assert_eq!(
        window.host.roster().as_deref(),
        Some("Train 1: at Westville Station")
    );
}
