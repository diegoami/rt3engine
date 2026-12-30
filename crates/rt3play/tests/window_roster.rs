//! The trains' list narrowed and sorted (#485), by mouse at 800 × 600: what each choice
//! lists, how it is taken back, and that the session does not know of it.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use client_core::roster::Field;
use client_core::Tool;
use common::*;
use engine::prices::{LocomotivePrice, Prices};
use engine::session::Session;
use rt3play::chrome::{Control, List};

fn game() -> Session {
    session()
        .with_freight(ore())
        .and_then(Session::with_trains)
        .expect("a game with several trains")
}

/// Five trains: 1 and 3 begin at the pit with ore, 2 and 4 come from the market, and 5
/// has no stops. The list of them is open and the clock stands.
fn five_trains() -> (Window, Rc<RefCell<MemoryPair>>) {
    five_trains_in(game())
}

fn five_trains_in(session: Session) -> (Window, Rc<RefCell<MemoryPair>>) {
    let pair = Rc::new(RefCell::new(MemoryPair::default()));
    pair.borrow_mut().held = true;
    let Window {
        chrome,
        host,
        clock,
    } = over(session);
    let mut window = Window {
        chrome,
        host: host.with_sink(Box::new(MemorySink(Rc::clone(&pair)))),
        clock,
    };
    two_stations_and_route(&mut window);
    let mut now = 1_000;
    for stops in [Some([0, 1]), Some([1, 0]), Some([0, 1]), Some([1, 0]), None] {
        buy(&mut window, stops, now);
        now += 1_000;
    }
    window.click_control(Control::List(List::Trains), now);
    settle(&mut window, now + 50);
    (window, pair)
}

/// Buys a train, or takes up the one that has no stops, and sends it to the stations given by their place in the list, if any.
fn buy(window: &mut Window, stops: Option<[usize; 2]>, now: u64) {
    window.click_control(Control::Tool(Tool::Train), now);
    settle(window, now + 50);
    if window.chrome.rect_of(Control::Buy).is_some() {
        window.click_control(Control::Buy, now + 100);
    }
    let stations = window.host.railway().stations;
    for (index, stop) in stops.into_iter().flatten().enumerate() {
        let control = Control::AddStop(stations[stop].id);
        window.click_control(control, now + 200 + 100 * index as u64);
    }
    let last = match stops {
        Some(_) => Control::Dispatch,
        None => Control::LeaveTrain,
    };
    window.click_control(last, now + 400);
    settle(window, now + 450);
    if window.chrome.result_open() {
        // The first line wins the shared scenario.
        window.click_control(Control::Continue, now + 500);
    }
}

/// Whether a train stands at a stop.
fn stands(trip: &engine::schedule::Train) -> bool {
    trip.stops
        .last()
        .is_some_and(|stop| stop.departure.is_none())
}

/// The trains the list shows, from the top, with the list at its full height.
fn listed(window: &mut Window) -> Vec<usize> {
    if window.chrome.rect_of(Control::Expand(true)).is_some() {
        window.click_control(Control::Expand(true), 20_000);
        settle(window, 20_050);
    }
    let rows = (1..=5).filter_map(|id| Some((window.chrome.rect_of(Control::Train(id))?.y, id)));
    let mut rows: Vec<(i64, usize)> = rows.collect();
    rows.sort_unstable();
    rows.into_iter().map(|(_, id)| id).collect()
}

/// Opens the page, a field of it and chooses the nth there, and goes back to the trains.
fn choose(window: &mut Window, field: Field, nth: usize) {
    if window.chrome.rect_of(Control::SortTrains(true)).is_some() {
        window.click_control(Control::SortTrains(true), 21_000);
        settle(window, 21_050);
    }
    for control in [
        Control::SortBy(field),
        Control::SortValue(nth),
        Control::ShowTrains,
    ] {
        window.click_control(control, 21_200);
        settle(window, 21_250);
    }
}

#[test]
fn each_choice_lists_its_trains_and_every_train_comes_back() {
    let (mut window, _) = five_trains();
    assert_eq!(listed(&mut window), [1, 2, 3, 4, 5]);
    let at = rect_of(&window.chrome, Control::Expand(false)).centre();
    let at = (at.0 as f32, at.1 as f32);
    window.poll(&pointer(Some(at), false, 0.0, 20_100));
    let all = window.frame();
    // The nth of a field: 0 is anything. Doing: running, at a stop, waiting, broken
    // down, no stops. Cargo: goods, nothing aboard, ore. Stations: Eastburg, Westville.
    for (field, nth, expected) in [
        (Field::Status, 1, vec![]),
        (Field::Status, 2, vec![1, 2, 3, 4]),
        (Field::Status, 5, vec![5]),
        (Field::Cargo, 1, vec![1, 3]),
        (Field::Cargo, 2, vec![2, 4, 5]),
        (Field::Cargo, 3, vec![1, 3]),
        (Field::Station, 1, vec![1, 2, 3, 4]),
        // The four go between the same two stations, whichever they began at.
        (Field::Line, 1, vec![1, 2, 3, 4]),
        (Field::Cars, 1, vec![1, 2, 3, 4, 5]),
        (Field::Number, 1, vec![1, 2, 3, 4, 5]),
        (Field::Trip, 1, vec![]),
        (Field::Trip, 3, vec![1, 2, 3, 4, 5]),
        (Field::Locomotive, 1, vec![1, 2, 3, 4, 5]),
    ] {
        choose(&mut window, field, nth);
        assert_eq!(listed(&mut window), expected, "{field:?} {nth}");
        window.click_control(Control::EveryTrain, 22_000);
        settle(&mut window, 22_050);
        assert_eq!(listed(&mut window), [1, 2, 3, 4, 5]);
        assert!(window.chrome.rect_of(Control::EveryTrain).is_none());
    }
    // To the pixel, once the pointer is where it was.
    window.poll(&pointer(Some(at), false, 0.0, 23_000));
    assert_eq!(changed(&all, &window.frame()).len(), 0);
}

#[test]
fn choices_go_together_and_hold_while_the_trains_run() {
    let (mut window, _) = five_trains();
    // The fullest first: 1 and 3 have ore aboard.
    choose(&mut window, Field::Sort, 3);
    assert_eq!(listed(&mut window)[..2], [1, 3]);
    choose(&mut window, Field::Status, 2);
    assert_eq!(listed(&mut window), [1, 3, 2, 4]);
    choose(&mut window, Field::Cargo, 2);
    assert_eq!(listed(&mut window), [2, 4]);
    // A row is the train it says, and the way back is to the same list.
    window.click_control(Control::Train(4), 24_000);
    settle(&mut window, 24_050);
    assert_eq!(window.host.player_train(), Some(4));
    window.click_control(Control::AllTrains, 24_100);
    settle(&mut window, 24_150);
    assert_eq!(listed(&mut window), [2, 4]);
    // Once they are under way neither stands at a stop.
    while window
        .host
        .session()
        .trains()
        .iter()
        .any(|train| train.trip.is_some_and(stands))
    {
        window.host.advance(1);
    }
    settle(&mut window, 25_000);
    assert_eq!(listed(&mut window), Vec::<usize>::new());
    assert!(window.chrome.rect_of(Control::EveryTrain).is_some());
}

#[test]
fn the_last_trips_pay_narrows_and_sorts() {
    let (mut window, _) = five_trains();
    let paid = |window: &Window| -> Vec<(usize, Option<f64>)> {
        let trains = window.host.session().trains();
        let paid = trains.iter().map(|t| (t.id, t.last.map(|trip| trip.fare)));
        paid.collect()
    };
    while paid(&window).iter().take(4).any(|(_, paid)| paid.is_none()) {
        window.host.advance(1);
    }
    settle(&mut window, 25_000);
    let mut expected = paid(&window);
    expected.retain(|(_, paid)| paid.is_some_and(|paid| paid > 0.0));
    choose(&mut window, Field::Trip, 1);
    choose(&mut window, Field::Sort, 1);
    expected.sort_by(|a, b| b.1.partial_cmp(&a.1).expect("a sum"));
    let expected: Vec<usize> = expected.into_iter().map(|(id, _)| id).collect();
    assert!(expected.len() > 1);
    assert_eq!(listed(&mut window), expected);
}

#[test]
fn train_profit_can_be_filtered_sorted_and_reset_without_writes() {
    let game = session_with(1_000_000.0)
        .with_prices(Prices {
            station: 50_000.0,
            track_per_unit: 10.0,
            fare_per_car_unit: 20.0,
            upkeep_per_year: 0.05,
            locomotives: vec![LocomotivePrice {
                name: "Planet Loco".to_string(),
                price: 10_000.0,
                upkeep: 1_200.0,
            }],
        })
        .and_then(|session| session.with_freight(ore()))
        .and_then(Session::with_trains)
        .expect("a game with train costs");
    let (mut window, pair) = five_trains_in(game);
    window.host.advance(100);
    settle(&mut window, 19_000);
    assert_eq!(listed(&mut window), [1, 2, 3, 4, 5]);
    let keep = |window: &Window| {
        let session = window.host.session();
        let pair = pair.borrow();
        (
            session.tick(),
            session.state_digest(),
            session.orders().to_vec(),
            pair.saves,
            pair.commits,
        )
    };
    let before = keep(&window);
    let mut losses: Vec<_> = window
        .host
        .railway()
        .trains
        .iter()
        .filter_map(|row| {
            row.facts
                .profit
                .filter(|profit| *profit < 0.0)
                .map(|profit| (row.id, profit))
        })
        .collect();
    assert!(losses.contains(&(5, -200.0)), "{losses:?}");
    assert!((1..5).contains(&losses.len()), "{losses:?}");
    choose(&mut window, Field::Profit, 2);
    assert_eq!(
        listed(&mut window),
        losses.iter().map(|(id, _)| *id).collect::<Vec<_>>()
    );
    choose(&mut window, Field::Sort, 6);
    losses.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(
        listed(&mut window),
        losses.iter().map(|(id, _)| *id).collect::<Vec<_>>()
    );
    window.click_control(Control::EveryTrain, 22_000);
    settle(&mut window, 22_050);
    assert_eq!(listed(&mut window), [1, 2, 3, 4, 5]);
    assert_eq!(keep(&window), before);
}

#[test]
fn the_session_and_its_files_do_not_know() {
    let (mut window, pair) = five_trains();
    let state = |window: &Window| {
        let session = window.host.session();
        (
            session.tick(),
            session.orders().to_vec(),
            session.state_digest(),
        )
    };
    let kept = |pair: &Rc<RefCell<MemoryPair>>| {
        let pair = pair.borrow();
        (pair.saves, pair.commits)
    };
    let before = (state(&window), kept(&pair));
    for (field, nth) in [
        (Field::Status, 2),
        (Field::Cargo, 1),
        (Field::Station, 1),
        (Field::Trip, 3),
        (Field::Locomotive, 1),
        (Field::Sort, 4),
    ] {
        choose(&mut window, field, nth);
    }
    assert_eq!(listed(&mut window), [1, 3]);
    window.click_control(Control::EveryTrain, 26_000);
    settle(&mut window, 26_050);
    assert_eq!((state(&window), kept(&pair)), before);
}

#[test]
fn a_train_the_choice_hides_keeps_its_pane_and_one_sold_leaves_the_list() {
    let (mut window, _) = five_trains();
    listed(&mut window);
    window.click_control(Control::Train(5), 24_000);
    settle(&mut window, 24_050);
    assert_eq!(window.host.player_train(), Some(5));
    // Back in the list, those with stops alone: the window stays on train 5, which has none.
    window.click_control(Control::AllTrains, 24_100);
    settle(&mut window, 24_150);
    choose(&mut window, Field::Station, 1);
    assert_eq!(listed(&mut window), [1, 2, 3, 4]);
    assert_eq!(window.host.player_train(), Some(5));
    // The pane of one that is listed, which then no longer fits the choice.
    choose(&mut window, Field::Status, 2);
    window.click_control(Control::Train(2), 24_200);
    settle(&mut window, 24_250);
    while window.host.session().trains()[1].trip.is_none_or(stands) {
        window.host.advance(1);
    }
    settle(&mut window, 24_300);
    assert_eq!(window.host.player_train(), Some(2));
    assert!(window.chrome.rect_of(Control::Retire).is_some(), "its pane");
    // Sold, it is gone from the narrowed list, and the choice holds for the others.
    window.click_control(Control::Retire, 24_400);
    settle(&mut window, 24_450);
    window.click_control(Control::RetireNow, 24_500);
    settle(&mut window, 24_550);
    choose(&mut window, Field::Status, 0);
    assert_eq!(listed(&mut window), [1, 3, 4]);
    window.click_control(Control::EveryTrain, 24_600);
    settle(&mut window, 24_650);
    assert_eq!(listed(&mut window), [1, 3, 4, 5]);
}

#[test]
fn a_station_taken_down_leaves_an_empty_list_that_says_how_to_go_back() {
    let (mut window, _) = five_trains();
    let stations = window.host.railway().stations;
    choose(&mut window, Field::Station, 1);
    assert_eq!(listed(&mut window), [1, 2, 3, 4]);
    let gone = stations.iter().find(|one| one.name.starts_with("Eastburg"));
    let gone = gone.expect("the station").clone();
    window.click_control(Control::Tool(Tool::Track), 24_000);
    window.click_control(Control::TakeDown, 24_100);
    let at = pixel(&mut window, gone.at);
    window.poll(&pointer(Some(at), false, 0.0, 24_200));
    window.click(at, 24_300);
    settle(&mut window, 24_350);
    window.click_control(Control::TakeNow, 24_400);
    settle(&mut window, 24_450);
    assert_eq!(window.host.railway().stations.len(), 1);
    // No train stops there any more. The choice is not dropped in silence.
    window.click_control(Control::List(List::Trains), 24_500);
    settle(&mut window, 24_550);
    assert_eq!(listed(&mut window), Vec::<usize>::new());
    window.click_control(Control::EveryTrain, 24_600);
    settle(&mut window, 24_650);
    assert_eq!(listed(&mut window), [1, 2, 3, 4, 5]);
}

#[test]
fn the_rows_and_the_button_stand_clear_of_each_other() {
    let (mut window, _) = five_trains();
    // Train 5 is taken up again, and more are bought than the list has room for.
    for more in 0..6 {
        buy(&mut window, Some([0, 1]), 10_000 + 1_000 * more);
    }
    window.click_control(Control::List(List::Trains), 19_000);
    settle(&mut window, 19_050);
    let sort = rect_of(&window.chrome, Control::SortTrains(true));
    // The list is at its first row, so that nothing leads up from there.
    assert!(window.chrome.rect_of(Control::Scroll(-1)).is_none());
    let first = [Control::Train(1), Control::Scroll(1)].map(|one| rect_of(&window.chrome, one));
    window.click_control(Control::Scroll(1), 20_000);
    settle(&mut window, 20_050);
    let up = rect_of(&window.chrome, Control::Scroll(-1));
    for other in first.into_iter().chain([up]) {
        let apart = other.right() <= sort.x
            || sort.right() <= other.x
            || other.bottom() <= sort.y
            || sort.bottom() <= other.y;
        assert!(apart, "{other:?} {sort:?}");
    }
    assert!(sort.right() <= i64::from(WIDTH) && sort.bottom() <= i64::from(HEIGHT));
    // The page stands at the full height, and the list is as low as it was after it.
    window.click_control(Control::SortTrains(true), 23_000);
    settle(&mut window, 23_050);
    assert!(window
        .chrome
        .rect_of(Control::SortBy(Field::Sort))
        .is_some());
    window.click_control(Control::SortTrains(false), 23_100);
    settle(&mut window, 23_150);
    assert_eq!(rect_of(&window.chrome, Control::SortTrains(true)), sort);
    assert!(window.chrome.rect_of(Control::Expand(true)).is_some());
    // The stations' list has none, nor has a list without a train.
    window.click_control(Control::List(List::Stations), 24_000);
    settle(&mut window, 24_050);
    assert!(window.chrome.rect_of(Control::SortTrains(true)).is_none());
}

/// The arrows in a train's pane go from one train to the next, and from the last to the first;
/// the small map gets the way of the one that is looked at.
#[test]
fn the_arrows_look_at_one_train_after_another() {
    let (mut window, _) = five_trains();
    window.click_control(Control::Train(1), 20_000);
    settle(&mut window, 20_050);
    let mut now = 20_100;
    let mut turn = |window: &mut Window, by: i32| {
        window.click_control(Control::TurnTrain(by), now);
        settle(window, now + 50);
        now += 100;
        window.host.railway().owned
    };
    assert_eq!(turn(&mut window, 1), Some(2));
    let way = window.host.railway().way;
    let stations = window.host.railway().stations;
    let near = |at: [f64; 2]| {
        let away = way.iter().map(|on| (on[0] - at[0]).hypot(on[1] - at[1]));
        away.fold(f64::INFINITY, f64::min)
    };
    assert!(stations.iter().all(|one| near(one.at) < 100.0), "{way:?}");
    assert_eq!(turn(&mut window, -1), Some(1));
    assert_eq!(turn(&mut window, -1), Some(5));
    assert!(window.host.railway().way.is_empty(), "it has no stops");
    assert_eq!(turn(&mut window, 1), Some(1));
}
