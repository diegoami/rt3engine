//! Who goes first as the player says it, a train that the player stops, and the names of trains
//! and stations (#693, `docs/evidence/train-priority-v1.md`), over a mine, a town and a line
//! between them.

mod ore;

use engine::prices::{LocomotivePrice, Prices};
use engine::session::{
    HeadRefusal, NameRefusal, Priority, Refusal, RetireRefusal, Session, SessionOrder, TrainStatus,
    Work, TRAINS_VERSION,
};
use ore::*;

fn laid() -> Session {
    let prices = Prices {
        station: 50_000.0,
        track_per_unit: 10.0,
        fare_per_car_unit: 20.0,
        upkeep_per_year: 0.05,
        locomotives: vec![LocomotivePrice {
            name: "Quick".to_string(),
            price: 30_000.0,
            upkeep: 6_000.0,
        }],
    };
    let mut session = plain()
        .with_prices(prices)
        .and_then(|session| session.with_freight(opening(48.0)))
        .and_then(|session| session.with_trains_of(TRAINS_VERSION))
        .expect("a game with several trains");
    railway(&mut session);
    session
}

fn send(session: &mut Session, stops: [usize; 2]) -> usize {
    let buy = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string()],
    };
    order(session, buy);
    let train = session.player_train_id();
    let assign = SessionOrder::AssignSchedule {
        train,
        stops: stops.to_vec(),
        dwell_ticks: 2,
    };
    order(session, assign);
    train
}

/// Two trains on their way to one another's station, well clear of both. The first has goods.
fn under_way() -> Session {
    let mut session = laid();
    send(&mut session, [MINE, TOWN]);
    session.step_ticks(6);
    send(&mut session, [TOWN, MINE]);
    session.step_ticks(3);
    session
}

fn status(session: &Session, id: usize) -> TrainStatus<'_> {
    let trains = session.trains();
    *trains.iter().find(|train| train.id == id).expect("a train")
}

fn head(session: &Session, id: usize) -> f64 {
    let trip = status(session, id).drawn.expect("drawn");
    trip.movement.position().1[0]
}

fn set(session: &mut Session, train: usize, priority: Priority) {
    order(session, SessionOrder::SetPriority { train, priority });
}

/// Which of the two lets the other through where they meet.
fn who_waits(mut session: Session) -> usize {
    for _ in 0..200 {
        session.step();
        let waits = [1, 2].into_iter().find(|id| status(&session, *id).waiting);
        if let Some(waits) = waits {
            return waits;
        }
    }
    panic!("they never meet");
}

#[test]
fn a_higher_priority_goes_first_whatever_is_aboard() {
    assert_eq!(status(&under_way(), 1).priority, Some(Priority::Normal));
    // With the same one it goes as before: the dearer cargo first.
    assert_eq!(who_waits(under_way()), 2);
    for (first, second, waits) in [
        (Priority::Normal, Priority::High, 1),
        (Priority::Low, Priority::Normal, 1),
        (Priority::High, Priority::Normal, 2),
        (Priority::Low, Priority::Low, 2),
        (Priority::High, Priority::High, 2),
    ] {
        let mut session = under_way();
        set(&mut session, 1, first);
        set(&mut session, 2, second);
        assert_eq!(who_waits(session), waits, "{first:?} {second:?}");
    }
}

#[test]
fn a_stopped_train_stands_at_once_and_others_run_through_it() {
    let mut session = under_way();
    let place = head(&session, 1);
    let trips = session.player().trips;
    set(&mut session, 1, Priority::Stopped);
    let mut passed = false;
    for _ in 0..200 {
        session.step();
        let train = status(&session, 1);
        assert!(train.stopped && !train.waiting);
        assert_eq!((head(&session, 1), train.moved), (place, 0.0));
        assert!(!status(&session, 2).waiting, "nobody waits for it");
        passed |= head(&session, 2) < place;
    }
    assert!(passed && session.player().trips > trips);
    assert!(!session.aboard_train(1).is_empty(), "it keeps its goods");
    // It goes on from there, as a click on the original's button has it: with a low one.
    assert_eq!(Priority::Stopped.next(), Priority::Low);
    set(&mut session, 1, Priority::Low);
    let far = |session: &Session| (head(session, 1) - place).abs();
    for _ in 0..200 {
        session.step();
        if far(&session) > 100.0 {
            return;
        }
    }
    panic!("it goes on");
}

#[test]
fn one_that_is_stopped_at_a_station_does_its_work_and_stays() {
    let mut session = laid();
    let train = send(&mut session, [MINE, TOWN]);
    assert!(status(&session, train).trip.expect("a trip").dwelling());
    let place = head(&session, train);
    set(&mut session, train, Priority::Stopped);
    session.step_ticks(30);
    let now = status(&session, train);
    assert!(now.stopped && now.trip.is_some_and(|trip| !trip.dwelling()));
    assert_eq!(head(&session, train), place);
    assert!(!session.aboard_train(train).is_empty(), "it has loaded");
    // Its upkeep goes on.
    let costs = session.player().costs;
    session.step_ticks(TPM * 6);
    assert!(session.player().costs > costs);
}

#[test]
fn a_game_without_these_orders_is_the_game_it_was() {
    let plain = under_way();
    let mut same = plain.clone();
    set(&mut same, 1, Priority::Low);
    assert!(same.state_line().contains(" priority low"));
    set(&mut same, 1, Priority::Normal);
    let state = |session: &Session| {
        let text = session.state_line();
        text[..text.find("orders ").expect("orders")].to_string()
    };
    assert_eq!(state(&same), state(&plain));
    let none = SessionOrder::SetPriority {
        train: 9,
        priority: Priority::High,
    };
    let refused = same.apply(none);
    let unknown = RetireRefusal::UnknownTrain { train: 9 };
    assert_eq!(refused, Err(Refusal::Retire(unknown)));
}

#[test]
fn trains_and_stations_take_names_and_give_them_back() {
    let mut session = under_way();
    let name = |train, name: &str| SessionOrder::NameTrain {
        train,
        name: name.to_string(),
    };
    order(&mut session, name(1, " The Flyer "));
    assert_eq!(session.train_name(1), Some("The Flyer"));
    assert_eq!(session.train_name(2), None);
    let long = "x".repeat(31);
    for (bad, why) in [
        (long.as_str(), NameRefusal::TooLong { most: 30 }),
        ("a\nb", NameRefusal::Unwritable),
        ("12", NameRefusal::Number),
    ] {
        assert_eq!(session.apply(name(1, bad)), Err(Refusal::Name(why)));
    }
    order(&mut session, name(1, ""));
    assert_eq!(session.train_name(1), None);
    let label = session.built_stations()[0].label.clone();
    let station = |station, name: &str| SessionOrder::NameStation {
        station,
        name: name.to_string(),
    };
    order(&mut session, station(MINE, "The Pits"));
    assert_eq!(session.station_name(MINE), Some("The Pits"));
    assert_eq!(session.called(&label), "The Pits");
    assert_eq!(session.built_stations()[0].label, label, "the rules' own");
    let unknown = NameRefusal::UnknownStation { station: 7 };
    let refused = session.apply(station(7, "None"));
    assert_eq!(refused, Err(Refusal::Name(unknown)));
    // They run as before.
    let mut plain = under_way();
    session.step_ticks(TPM * 10);
    plain.step_ticks(TPM * 10);
    assert_eq!(session.player(), plain.player());
}

#[test]
fn a_train_says_whether_it_unloads_or_loads() {
    let mut session = laid();
    let train = send(&mut session, [MINE, TOWN]);
    // A game of one speed for all tells no work apart.
    let work = status(&session, train).work;
    assert!(matches!(work, None | Some(Work::Loading)), "{work:?}");
}

/// A train with three stops is sent forwards and back among them, from the line and from a
/// stop, and goes round as before from the one it was sent to (#764).
#[test]
fn a_train_goes_on_from_the_stop_it_is_sent_to() {
    let mut session = laid();
    let between = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [1_700.0, 1_500.0],
        flipped: false,
        size: Default::default(),
    };
    order(&mut session, between);
    let half = session.built_stations()[2].id;
    let assign = |session: &mut Session, stops: Vec<usize>| {
        let buy = SessionOrder::BuyTrain {
            locomotive: "Quick".to_string(),
            cars: vec!["Boxcar".to_string()],
        };
        order(session, buy);
        let train = session.player_train_id();
        let assign = SessionOrder::AssignSchedule {
            train,
            stops,
            dwell_ticks: 2,
        };
        order(session, assign);
        train
    };
    let train = assign(&mut session, vec![MINE, half, TOWN]);
    let head_for =
        |session: &mut Session, stop: usize| session.apply(SessionOrder::HeadFor { train, stop });
    // The next stops it comes to, by their places.
    let calls = |session: &mut Session, count: usize| {
        let mut found = Vec::new();
        let mut bound = session.bound_for(train).expect("a way");
        for _ in 0..2_000 {
            session.step();
            let now = session.bound_for(train).expect("a way");
            if now != bound {
                found.push(bound);
                bound = now;
            }
            if found.len() == count {
                return found;
            }
        }
        panic!("{found:?}");
    };
    // From the first stop, where it stands, past the second.
    assert_eq!(session.bound_for(train), Some(1));
    let stands = Err(Refusal::Head(HeadRefusal::StandsThere));
    assert_eq!(head_for(&mut session, 0), stands);
    head_for(&mut session, 2).expect("to the town");
    assert!(!status(&session, train).trip.expect("a trip").dwelling());
    assert_eq!(calls(&mut session, 5), [2, 0, 1, 2, 0]);
    // On the way to the second, back to the first, and then to the last.
    session.step_ticks(4);
    assert_eq!(session.bound_for(train), Some(1));
    let place = head(&session, train);
    head_for(&mut session, 0).expect("back to the mine");
    assert_eq!(head(&session, train), place);
    head_for(&mut session, 2).expect("to the town");
    assert_eq!(head(&session, train), place);
    head_for(&mut session, 0).expect("back to the mine");
    assert_eq!(calls(&mut session, 4), [0, 1, 2, 0]);
    // A train that is stopped takes it and stays where it is.
    session.step_ticks(4);
    set(&mut session, train, Priority::Stopped);
    session.step();
    let place = head(&session, train);
    head_for(&mut session, 2).expect("to the town");
    session.step_ticks(20);
    assert_eq!(head(&session, train), place);
    set(&mut session, train, Priority::Normal);
    assert_eq!(calls(&mut session, 2), [2, 0]);

    let other = SessionOrder::HeadFor { train: 9, stop: 0 };
    let unknown = HeadRefusal::UnknownTrain { train: 9 };
    assert_eq!(session.apply(other), Err(Refusal::Head(unknown)));
}
