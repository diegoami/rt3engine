//! Several trains of one company (#383): each on its own work, over a mine, a
//! town and a line between them.

mod ore;

use engine::prices::{LocomotivePrice, Prices};
use engine::rules::Verdict;
use engine::session::{
    DispatchRefusal, Refusal, RetireRefusal, Session, SessionOrder, TakeDown, TrainStatus,
    UndoRefusal, TRAINS_VERSION, VEHICLE_SPACE,
};
use engine::track::{station_points, BuildTrackPath, Join, Stretch, WorldPoint};
use ore::*;

const ROOM: f64 = VEHICLE_SPACE * 2.0;

fn boot() -> Session {
    boot_of(TRAINS_VERSION)
}

/// By the rules of an earlier version of several trains.
fn boot_of(version: u32) -> Session {
    let engine = |name: &str, price, upkeep| LocomotivePrice {
        name: name.to_string(),
        price,
        upkeep,
    };
    let prices = Prices {
        station: 50_000.0,
        track_per_unit: 10.0,
        fare_per_car_unit: 20.0,
        upkeep_per_year: 0.05,
        locomotives: vec![
            engine("Quick", 30_000.0, 6_000.0),
            engine("Slow", 10_000.0, 2_000.0),
        ],
    };
    plain()
        .with_prices(prices)
        .and_then(|session| session.with_freight(opening(48.0)))
        .and_then(|session| session.with_trains_of(version))
        .expect("a game with several trains")
}

fn laid() -> Session {
    let mut session = boot();
    railway(&mut session);
    session
}

fn buy(session: &mut Session, locomotive: &str, cars: usize) -> usize {
    let buy = SessionOrder::BuyTrain {
        locomotive: locomotive.to_string(),
        cars: vec!["Boxcar".to_string(); cars],
    };
    order(session, buy);
    session.player_train_id()
}

fn send(session: &mut Session, train: usize, stops: &[usize], dwell_ticks: u64) {
    let stops = stops.to_vec();
    let assign = SessionOrder::AssignSchedule {
        train,
        stops,
        dwell_ticks,
    };
    order(session, assign);
}

fn status(session: &Session, id: usize) -> TrainStatus<'_> {
    let trains = session.trains();
    *trains.iter().find(|train| train.id == id).expect("a train")
}

/// Where a train's head is on the ground.
fn at(session: &Session, id: usize) -> WorldPoint {
    let (_, [x, z, _]) = status(session, id)
        .drawn
        .expect("drawn")
        .movement
        .position();
    [x, z]
}

fn away(a: WorldPoint, b: WorldPoint) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The state without the log of orders.
fn state(session: &Session) -> String {
    let text = session.state_line();
    text[..text.find("orders ").expect("orders")].to_string()
}

#[test]
fn each_purchase_adds_a_train_that_earns_for_itself() {
    let mut session = laid();
    let cash = session.player().cash;
    let (first, second) = (buy(&mut session, "Quick", 3), buy(&mut session, "Slow", 1));
    assert_eq!((first, second), (1, 2));
    assert_eq!(session.player().cash, cash - 40_000.0);
    assert_eq!(session.assets().trains, 40_000.0);
    let upkeep = session.yearly_upkeep();
    send(&mut session, first, &[MINE, TOWN], 5);
    send(&mut session, second, &[TOWN, MINE], 3);
    session.step_ticks(TPM * 60);
    for (id, stop) in [(first, "Pit Station"), (second, "Market Station")] {
        let train = status(&session, id);
        let last = train.last.expect("a trip");
        assert_eq!((last.train, last.from.as_str()), (id, stop));
        assert!(last.fare > 0.0, "{id} earns");
        let own = |trip: &&engine::session::TripReceipt| trip.train == id;
        assert!(session.trip_receipts().iter().filter(own).count() > 5);
    }
    // Every dollar is some train's.
    let company = session.player();
    let receipts = session.trip_receipts();
    assert_eq!(receipts.len() as u64, company.trips, "all of them are kept");
    let paid: f64 = receipts.iter().map(|trip| trip.fare).sum();
    let on_the_way = company.revenue - paid;
    assert!((0.0..300_000.0).contains(&on_the_way), "{on_the_way}");
    assert_eq!(session.yearly_upkeep(), upkeep);
    // The one makes three trips while the other makes two, or thereabouts.
    let trips = |id| receipts.iter().filter(|trip| trip.train == id).count();
    assert_ne!(trips(first), trips(second));
}

#[test]
fn a_train_runs_back_to_its_first_stop_and_never_leaves_its_line() {
    let mut session = laid();
    let id = buy(&mut session, "Quick", 2);
    send(&mut session, id, &[MINE, TOWN], 4);
    let (_, schedule) = status(&session, id).route.expect("a route");
    let slots: Vec<usize> = schedule
        .stops
        .iter()
        .map(|stop| stop.station.slot)
        .collect();
    assert_eq!(slots, [MINE, TOWN, MINE]);
    let mut before = at(&session, id);
    let mut trips = 0;
    for _ in 0..TPM * 40 {
        session.step();
        let train = status(&session, id);
        let trip = train.drawn.expect("always drawn");
        let now = at(&session, id);
        // It is where the way it came in the tick has led it from.
        assert!((0.0..=112.0).contains(&train.moved), "{}", train.moved);
        assert!(away(before, now) <= train.moved + 1e-6, "no jump");
        assert!(trip.movement.distance - train.moved >= 0.0);
        let path = &trip.movement.path;
        let mut then = trip.movement.clone();
        then.distance -= train.moved;
        let (_, [x, z, _]) = then.position();
        assert!(away([x, z], before) < 1e-6, "{path:?}");
        before = now;
        trips = session.player().trips;
    }
    assert!(trips > 5, "{trips}");
}

#[test]
fn one_train_is_sent_elsewhere_while_the_other_runs_on() {
    let run = |sent: bool| {
        let mut session = laid();
        let one = buy(&mut session, "Quick", 2);
        let other = buy(&mut session, "Slow", 1);
        send(&mut session, one, &[MINE, TOWN], 5);
        session.step_ticks(9);
        let place = at(&session, one);
        if sent {
            send(&mut session, other, &[TOWN, MINE], 60);
        }
        assert_eq!(at(&session, one), place);
        session.step_ticks(2);
        status(&session, one).trip.cloned()
    };
    assert_eq!(run(true), run(false));

    // A running train goes to its new first stop from where it is, turning at
    // the next point of the line, without a jump.
    let mut session = laid();
    let one = buy(&mut session, "Quick", 2);
    send(&mut session, one, &[MINE, TOWN], 2);
    session.step_ticks(9);
    let place = at(&session, one);
    assert!(place[0] > MINE_AT[0] + 60.0 && place[0] < TOWN_AT[0]);
    send(&mut session, one, &[MINE, TOWN], 2);
    assert!(away(at(&session, one), place) < 1e-9, "where it was");
    let trip = status(&session, one).trip.expect("a trip").clone();
    assert!(trip.stops.is_empty() && trip.movement.speed > 0.0);
    assert_eq!(session.aboard_train(one), [], "what it had is lost");
    while status(&session, one).trip.expect("a trip").stops.is_empty() {
        session.step();
    }
    assert_eq!(status(&session, one).trip.unwrap().stops[0].slot, MINE);

    let refuse = |session: &Session, train| session.check_schedule(train, &[MINE, TOWN], 5);
    assert_eq!(
        refuse(&session, 7),
        Err(DispatchRefusal::UnknownTrain { train: 7 })
    );
}

/// Two trains on their way to one another's station, well clear of both.
fn under_way() -> Session {
    let mut session = laid();
    let one = buy(&mut session, "Quick", 1);
    let other = buy(&mut session, "Quick", 1);
    send(&mut session, one, &[MINE, TOWN], 2);
    session.step_ticks(6);
    send(&mut session, other, &[TOWN, MINE], 2);
    session.step_ticks(3);
    session
}

#[test]
fn trains_run_on_while_track_is_built_and_taken_back() {
    let mut session = under_way();
    let mut plain = session.clone();
    let before = state(&session);
    let places = [at(&session, 1), at(&session, 2)];
    // A branch gives the line under them a point.
    let path = branch(&session);
    order(&mut session, SessionOrder::BuildTrackPath(path));
    for (id, place) in [1, 2].into_iter().zip(places) {
        assert!(away(at(&session, id), place) < 1e-9);
        assert!(!session.aboard_train(1).is_empty(), "with its goods");
    }
    session.step_ticks(4);
    order(&mut session, SessionOrder::RemoveLastBuild);
    plain.step_ticks(4);
    // Taken back, it is as if nothing had been built: the way is the same to
    // the last bits of its sums.
    for id in [1, 2] {
        assert!(away(at(&session, id), at(&plain, id)) < 1e-6);
        let points = |session: &Session| status(session, id).route.unwrap().0.points.clone();
        assert_eq!(points(&session), points(&plain));
    }
    assert_eq!(session.player().cash, plain.player().cash);
    session.step_ticks(TPM * 30);
    plain.step_ticks(TPM * 30);
    assert_eq!(session.player().trips, plain.player().trips);
    // In the same tick the undo is exact but for how the line is measured.
    let mut same = under_way();
    let path = branch(&same);
    order(&mut same, SessionOrder::BuildTrackPath(path));
    order(&mut same, SessionOrder::RemoveLastBuild);
    let money = |text: &str| text.lines().nth(4).map(str::to_string);
    assert_eq!(money(&state(&same)), money(&before));
}

/// A branch built and taken back finds every train's way again, on the line and at
/// its stops. The sums of a way's lengths then differ in their last bits, and a train
/// that stood at a stop was taken for one just past it: it was set back to its
/// first stop and lost its goods (#387).
#[test]
fn a_build_elsewhere_moves_no_train() {
    let mut session = crooked(TRAINS_VERSION);
    let mut plain = session.clone();
    for tick in 0..TPM * 40 {
        session.step();
        plain.step();
        let branch = branch(&session);
        order(&mut session, SessionOrder::BuildTrackPath(branch));
        order(&mut session, SessionOrder::RemoveLastBuild);
        for id in [1, 2] {
            let [here, there] = [&session, &plain].map(|session| at(session, id));
            assert!(away(here, there) < 1e-6, "tick {tick}: {here:?} {there:?}");
            assert_eq!(session.aboard_train(id), plain.aboard_train(id));
        }
    }
    assert!(plain.player().trips > 3);
    assert_eq!(session.player().trips, plain.player().trips);
}

/// Two trains on a line with bends, so that no length is a round number.
fn crooked(version: u32) -> Session {
    let mut session = boot_of(version);
    for at in [MINE_AT, TOWN_AT] {
        let build = SessionOrder::BuildStation { at, heading: 0.0 };
        order(&mut session, build);
    }
    let [_, ahead] = station_points(MINE_AT, 0.0);
    let [behind, _] = station_points(TOWN_AT, 0.0);
    let join = |station, point| Some(Join::Station { station, point });
    let count = 47;
    let points = (0..=count)
        .map(|index| {
            let along = f64::from(index) / f64::from(count);
            let bend = 61.7 * (along * std::f64::consts::PI).sin();
            [ahead[0] + (behind[0] - ahead[0]) * along, ahead[1] + bend]
        })
        .collect();
    let path = BuildTrackPath {
        points,
        joins: [join(MINE, 1), join(TOWN, 0)],
    };
    order(&mut session, SessionOrder::BuildTrackPath(path));
    for stops in [[MINE, TOWN], [TOWN, MINE]] {
        let id = buy(&mut session, "Quick", 4);
        send(&mut session, id, &stops, 4);
        session.step_ticks(3);
    }
    session
}

/// Two stations and a line between them that goes round.
fn roundabout() -> (Session, [WorldPoint; 2]) {
    let mut session = boot();
    for at in [MINE_AT, TOWN_AT] {
        order(
            &mut session,
            SessionOrder::BuildStation { at, heading: 0.0 },
        );
    }
    let [_, ahead] = station_points(MINE_AT, 0.0);
    let [behind, _] = station_points(TOWN_AT, 0.0);
    let join = |station, point| Some(Join::Station { station, point });
    let round = vec![
        ahead,
        [ahead[0] + 200.0, ahead[1]],
        [ahead[0] + 340.0, ahead[1] + 40.0],
        [ahead[0] + 460.0, ahead[1] + 130.0],
        [ahead[0] + 580.0, ahead[1] + 170.0],
        [behind[0] - 580.0, behind[1] + 170.0],
        [behind[0] - 460.0, behind[1] + 130.0],
        [behind[0] - 340.0, behind[1] + 40.0],
        [behind[0] - 200.0, behind[1]],
        behind,
    ];
    let path = BuildTrackPath {
        points: round,
        joins: [join(MINE, 1), join(TOWN, 0)],
    };
    order(&mut session, SessionOrder::BuildTrackPath(path));
    (session, [ahead, behind])
}

/// A train on the first half of a new way whose second half is taken back has track under it,
/// but has to turn: it is sent anew. On the second half it keeps it there.
#[test]
fn a_train_that_has_to_turn_does_not_keep_an_undo_back() {
    let (mut session, [ahead, behind]) = roundabout();
    let middle = [(ahead[0] + behind[0]) / 2.0, ahead[1]];
    let from_the_line = |x: f64| ([x, ahead[1]], Some(Join::Branch { path: 0 }));
    let (start, join) = from_the_line(ahead[0] + 200.0);
    let first = BuildTrackPath {
        points: vec![start, middle],
        joins: [join, None],
    };
    order(&mut session, SessionOrder::BuildTrackPath(first));
    let (end, join) = from_the_line(behind[0] - 200.0);
    let second = BuildTrackPath {
        points: vec![middle, end],
        joins: [Some(Join::CommittedEnd { path: 1, end: 1 }), join],
    };
    order(&mut session, SessionOrder::BuildTrackPath(second));
    let id = buy(&mut session, "Quick", 1);
    send(&mut session, id, &[MINE, TOWN], 2);
    let until = |session: &mut Session, x: f64| {
        while at(session, id)[0] < x {
            session.step();
        }
        assert_eq!(at(session, id)[1], ahead[1], "on the straight line");
    };
    until(&mut session, middle[0] - 100.0);
    assert!(at(&session, id)[0] < middle[0]);
    let mut undone = session.clone();
    let place = at(&undone, id);
    order(&mut undone, SessionOrder::RemoveLastBuild);
    assert!(away(at(&undone, id), place) < 1e-9);
    undone.step_ticks(TPM * 10);
    assert!(undone.player().trips > 0);
    let again = Session::replay(boot(), undone.orders(), undone.tick()).expect("it replays");
    assert_eq!(again.state_digest(), undone.state_digest());
    until(&mut session, middle[0] + 1.0);
    let refused = Err(UndoRefusal::TrainOnTrack { train: id });
    assert_eq!(session.check_undo(), refused);
}

#[test]
fn a_new_way_is_taken_from_the_next_stop_and_undone_only_under_no_train() {
    let (mut session, [ahead, behind]) = roundabout();
    let id = buy(&mut session, "Quick", 1);
    send(&mut session, id, &[MINE, TOWN], 2);
    session.step_ticks(9);
    let long = status(&session, id).route.unwrap().0.length();
    let straight = BuildTrackPath {
        points: vec![[ahead[0] + 200.0, ahead[1]], [behind[0] - 200.0, behind[1]]],
        joins: [
            Some(Join::Branch { path: 0 }),
            Some(Join::Branch { path: 0 }),
        ],
    };
    order(&mut session, SessionOrder::BuildTrackPath(straight));
    let train = status(&session, id);
    assert!(train.route.unwrap().0.length() < long - 50.0);
    // This leg stays: the train is on it.
    let trip = train.trip.unwrap();
    let leg = trip.schedule.stops[1].distance - trip.movement.distance;
    let run = trip.movement.distance - trip.start_distance;
    assert!((leg + run - long / 2.0).abs() < 1e-6, "{leg} and {run}");
    // So an undo is free now, and gives the old way back.
    let mut undone = session.clone();
    order(&mut undone, SessionOrder::RemoveLastBuild);
    assert!((status(&undone, id).route.unwrap().0.length() - long).abs() < 1e-6);
    undone.step_ticks(TPM * 6);
    assert!(undone.player().trips > 0);
    // Back from the town it runs on the new line, which then has to stay.
    let on_it = |session: &Session| {
        let [x, z] = at(session, id);
        x > ahead[0] + 280.0 && x < behind[0] - 210.0 && z == ahead[1]
    };
    while !on_it(&session) {
        session.step();
    }
    assert_eq!(
        session.check_undo(),
        Err(UndoRefusal::TrainOnTrack { train: id })
    );
    let before = state(&session);
    let refused = session.apply(SessionOrder::RemoveLastBuild);
    assert!(matches!(refused, Err(Refusal::Undo(_))));
    assert_eq!(state(&session), before);
}

/// Two branches leave the line over the same first piece, so that two points of the track lie
/// on one place, and a train runs over the second.
fn over_twins() -> (Session, usize) {
    over_twins_by(TRAINS_VERSION)
}

fn over_twins_by(version: u32) -> (Session, usize) {
    let mut session = boot_of(version);
    railway(&mut session);
    let (at, join, way) = session.branch_toward(MINE, [1700.0, 2100.0])[0];
    let off = |along: f64, aside: f64| [at[0] + way[0] * along, at[1] + aside];
    let branch = |side: f64| BuildTrackPath {
        points: vec![
            at,
            off(46.0, 0.0),
            off(146.0, 30.0 * side),
            off(246.0, 100.0 * side),
            off(346.0, 200.0 * side),
        ],
        joins: [Some(join), None],
    };
    order(&mut session, SessionOrder::BuildTrackPath(branch(-1.0)));
    let (_, join, _) = session.branch_toward(MINE, [1700.0, 2100.0])[0];
    let second = BuildTrackPath {
        joins: [Some(join), None],
        ..branch(1.0)
    };
    order(&mut session, SessionOrder::BuildTrackPath(second));
    let stands = SessionOrder::BuildStationOnTrack {
        path: 2,
        at: off(296.0, 150.0),
        flipped: false,
        size: Default::default(),
    };
    order(&mut session, stands);
    let there = session.built_stations().last().expect("it").id;
    let id = buy(&mut session, "Quick", 1);
    send(&mut session, id, &[MINE, there], 2);
    (session, id)
}

/// A train on a way over such a place was taken for one without track, and as long as it was
/// there nothing at all could be taken back, not even a station that no track leads to.
#[test]
fn a_station_apart_is_taken_back_wherever_the_trains_are() {
    let (mut session, id) = over_twins();
    let aside = SessionOrder::BuildTracksideStation {
        at: [2400.0, 700.0],
        heading: 0.0,
        size: Default::default(),
    };
    let mut plain = session.clone();
    for tick in 0..TPM * 20 {
        session.step();
        plain.step();
        let mut tried = session.clone();
        order(&mut tried, aside.clone());
        assert_eq!(tried.check_undo(), Ok(()), "tick {tick}");
        let (place, aboard) = (at(&tried, id), tried.aboard_train(id));
        order(&mut tried, SessionOrder::RemoveLastBuild);
        assert!(away(at(&tried, id), place) < 1e-9, "tick {tick}");
        assert_eq!(tried.aboard_train(id), aboard, "tick {tick}");
        let again = Session::replay(boot(), tried.orders(), tried.tick()).expect("it replays");
        assert_eq!(again.state_digest(), tried.state_digest());
    }
    assert!(plain.player().trips > 1);
}

/// Nor does a build set the train back to its first stop, as it did before version 10, or a
/// piece that is taken down elsewhere.
#[test]
fn a_build_leaves_a_train_where_it_is_over_any_track() {
    let jumps = |version: u32| {
        let (mut session, id) = over_twins_by(version);
        let mut jumps = 0;
        for _ in 0..TPM * 6 {
            session.step();
            let mut tried = session.clone();
            let (from, join, way) = session.branch_toward(MINE, [1400.0, 900.0])[0];
            let off = |along: f64, aside: f64| [from[0] + way[0] * along, from[1] + aside];
            let branch = BuildTrackPath {
                points: vec![from, off(100.0, -30.0), off(200.0, -100.0)],
                joins: [Some(join), None],
            };
            let as_before = |tried: &Session| {
                away(at(tried, id), at(&session, id)) < 1e-9
                    && tried.aboard_train(id) == session.aboard_train(id)
            };
            order(&mut tried, SessionOrder::BuildTrackPath(branch));
            if !as_before(&tried) {
                jumps += 1;
                continue;
            }
            // And its end again by the bulldozer.
            let path = tried.network().paths().len() - 1;
            let last = Stretch {
                path,
                from: 3,
                to: 3,
            };
            order(&mut tried, TakeDown::Track(vec![last]).order());
            jumps += usize::from(!as_before(&tried));
        }
        let again = Session::replay(boot_of(version), session.orders(), session.tick());
        assert_eq!(
            again.expect("it replays").state_digest(),
            session.state_digest()
        );
        jumps
    };
    assert_eq!(jumps(TRAINS_VERSION), 0);
    assert_eq!(jumps(9), 30, "a kept game has the jump in it");
}

#[test]
fn a_station_a_train_calls_at_cannot_be_taken_back() {
    let mut session = laid();
    let on_line = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [1700.0, 1500.0],
        flipped: false,
        size: Default::default(),
    };
    let id = buy(&mut session, "Quick", 1);
    send(&mut session, id, &[MINE, TOWN], 2);
    session.step_ticks(8);
    let place = at(&session, id);
    order(&mut session, on_line);
    assert!(away(at(&session, id), place) < 1e-9);
    assert_eq!(session.check_undo(), Ok(()), "nobody calls there");
    let between = session.built_stations()[2].id;
    send(&mut session, id, &[MINE, between], 2);
    assert_eq!(
        session.check_undo(),
        Err(UndoRefusal::TrainOnTrack { train: id })
    );
    order(&mut session, SessionOrder::RetireTrain { train: id });
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.built_stations().len(), 2);
}

#[test]
fn a_retired_train_leaves_the_books_and_nothing_is_paid_for_it() {
    let mut session = under_way();
    let (cash, book) = (session.player().cash, session.assets().book_value());
    let costs = session.player().costs;
    let kept = status(&session, 2).trip.cloned();
    order(&mut session, SessionOrder::RetireTrain { train: 1 });
    assert_eq!(session.player().cash, cash, "nothing comes back");
    assert_eq!(session.assets().book_value(), book - 30_000.0);
    assert_eq!(session.assets().trains, 30_000.0);
    assert_eq!(session.player().costs, costs);
    let ids: Vec<usize> = session.trains().iter().map(|train| train.id).collect();
    assert_eq!(ids, [2]);
    assert_eq!(status(&session, 2).trip.cloned(), kept);
    assert_eq!(
        session.check_retire(1),
        Err(RetireRefusal::UnknownTrain { train: 1 })
    );
    // Its number is not given again.
    assert_eq!(buy(&mut session, "Slow", 0), 3);
    assert_eq!(session.yearly_upkeep() - upkeep_of_track(&session), 8_000.0);
    // A game with one train at a time has no such order.
    let mut one = running_one();
    let refused = one.apply(SessionOrder::RetireTrain { train: 1 });
    assert_eq!(refused, Err(Refusal::Retire(RetireRefusal::OneTrain)));
}

fn upkeep_of_track(session: &Session) -> f64 {
    (session.assets().stations + session.assets().track) * 0.05
}

fn running_one() -> Session {
    let mut session = plain().with_freight(opening(12.0)).unwrap();
    railway(&mut session);
    train(&mut session, 1, &[MINE, TOWN]);
    session
}

/// Steps until a train waits, and gives it and the ticks that took.
fn first_wait(session: &mut Session) -> (usize, u64) {
    for tick in 0..TPM * 24 {
        if let Some(train) = session.trains().iter().find(|train| train.waiting) {
            return (train.id, tick);
        }
        session.step();
    }
    panic!("nobody waits");
}

/// No two trains that hold the line are ever on the same part of it.
fn apart(session: &Session) {
    let trains = session.trains();
    let running: Vec<_> = trains
        .iter()
        .filter(|train| {
            let running = train.trip.is_some_and(|trip| !trip.dwelling());
            running && !train.waiting && train.moved > 0.0
        })
        .collect();
    for (index, a) in running.iter().enumerate() {
        for b in &running[index + 1..] {
            let [a, b] = [a, b].map(|train| {
                let movement = &train.trip.unwrap().movement;
                let mut back = movement.clone();
                let room = VEHICLE_SPACE * (1 + train.consist.cars.len()) as f64;
                back.distance = (movement.distance - room + 0.01).max(0.0);
                let [head, tail] = [movement.position().1[0], back.position().1[0]];
                (head.min(tail), head.max(tail))
            });
            assert!(a.1 <= b.0 + 0.02 || b.1 <= a.0 + 0.02, "{a:?} and {b:?}");
        }
    }
}

#[test]
fn two_trains_that_meet_head_on_pass_and_the_dearer_cargo_goes_first() {
    let mut session = under_way();
    assert!(!session.aboard_train(1).is_empty() && session.aboard_train(2).is_empty());
    let (waits, _) = first_wait(&mut session);
    assert_eq!(waits, 2, "the empty one waits");
    let gap = at(&session, 2)[0] - at(&session, 1)[0];
    let place = at(&session, 2);
    assert!(gap > -112.0 && gap < 20.0, "it stopped at the other: {gap}");
    let mut waited = 0;
    while status(&session, 2).waiting {
        assert_eq!(at(&session, 2), place, "still");
        assert!(status(&session, 1).trip.unwrap().movement.speed > 0.0);
        session.step();
        waited += 1;
        apart(&session);
        assert!(waited < 60, "it waits for ever");
    }
    // The other has gone by with its whole length, and this one starts anew.
    assert!(at(&session, 1)[0] - ROOM >= place[0] - 1.0);
    assert!(status(&session, 2).trip.unwrap().movement.speed <= 2.0);
    for _ in 0..TPM * 120 {
        session.step();
        apart(&session);
    }
    assert!(session.player().trips > 20);
}

#[test]
fn a_fast_train_overtakes_a_slow_one_and_one_with_less_aboard_does_not() {
    // Both leave the mine; the slow one first, and it has no car to load.
    let mut session = laid();
    let slow = buy(&mut session, "Slow", 0);
    send(&mut session, slow, &[MINE, TOWN], 1);
    session.step_ticks(30);
    let fast = buy(&mut session, "Quick", 1);
    send(&mut session, fast, &[MINE, TOWN], 1);
    let (waits, _) = first_wait(&mut session);
    assert_eq!(waits, slow, "ore goes first");
    let place = at(&session, slow);
    while at(&session, fast)[0] < place[0] + 200.0 {
        session.step();
        apart(&session);
    }
    assert!(!status(&session, slow).waiting, "it is on its way again");

    // Of two with nothing aboard the faster goes first.
    let mut session = laid();
    let slow = buy(&mut session, "Slow", 0);
    send(&mut session, slow, &[MINE, TOWN], 1);
    session.step_ticks(30);
    let fast = buy(&mut session, "Quick", 0);
    send(&mut session, fast, &[MINE, TOWN], 1);
    let speed = |session: &Session, id| status(session, id).trip.unwrap().movement.speed;
    while speed(&session, fast) <= speed(&session, slow) {
        session.step();
    }
    assert_eq!(first_wait(&mut session).0, slow);

    // The other way round the fast one falls in behind.
    let mut session = laid();
    let slow = buy(&mut session, "Slow", 2);
    send(&mut session, slow, &[MINE, TOWN], 1);
    session.step_ticks(30);
    let fast = buy(&mut session, "Quick", 0);
    send(&mut session, fast, &[MINE, TOWN], 1);
    let (waits, _) = first_wait(&mut session);
    assert_eq!(waits, fast);
    while status(&session, slow).trip.unwrap().stops.len() < 2 {
        let [own, other] = [fast, slow].map(|id| at(&session, id)[0]);
        assert!(own <= other, "it never goes by");
        apart(&session);
        session.step();
    }
}

#[test]
fn ten_trains_on_one_line_never_stand_still_together() {
    let mut session = laid();
    for number in 0..10 {
        let name = if number % 3 == 0 { "Slow" } else { "Quick" };
        let id = buy_free(&mut session, name, number % 5);
        let stops = if number % 2 == 0 {
            [MINE, TOWN]
        } else {
            [TOWN, MINE]
        };
        send(&mut session, id, &stops, 1 + number as u64);
        session.step_ticks(3);
    }
    let mut waits = 0;
    let mut trips = vec![0u64; 11];
    for _ in 0..TPM * 240 {
        session.step();
        apart(&session);
        let trains = session.trains();
        waits += trains.iter().filter(|train| train.waiting).count();
        assert!(trains
            .iter()
            .any(|train| train.moved > 0.0 || train.trip.unwrap().dwelling() || !train.waiting));
        if let Some(last) = session.trip_receipts().last() {
            trips[last.train] = last.trip;
        }
    }
    assert!(waits > 1_000, "{waits}");
    assert!(trips[1..].iter().all(|trip| *trip > 0), "{trips:?}");
}

/// A train for a company whose cash may have run out.
fn buy_free(session: &mut Session, locomotive: &str, cars: usize) -> usize {
    while session.player().cash < 40_000.0 {
        session.step();
    }
    buy(session, locomotive, cars)
}

#[test]
fn a_game_saved_with_trains_on_the_way_goes_on_the_same() {
    let mut session = under_way();
    let path = branch(&session);
    order(&mut session, SessionOrder::BuildTrackPath(path));
    session.step_ticks(3);
    order(&mut session, SessionOrder::RemoveLastBuild);
    // Saved while one waits for the other.
    first_wait(&mut session);
    let third = buy(&mut session, "Slow", 1);
    send(&mut session, third, &[TOWN, MINE], 5);
    order(&mut session, SessionOrder::RetireTrain { train: 2 });
    session.step_ticks(5);
    let mut again = Session::replay(boot(), session.orders(), session.tick()).expect("replayed");
    assert_eq!(state(&again), state(&session));
    for game in [&mut session, &mut again] {
        game.step_ticks(TPM * 20);
    }
    assert_eq!(again.state_digest(), session.state_digest());
    // A new start is the same start, with no train.
    session.reset();
    assert_eq!(session.state_digest(), boot().state_digest());
    assert!(session.trains().is_empty());
}

#[test]
fn a_game_with_several_trains_is_another_game_and_starts_as_one() {
    let one = plain().with_freight(opening(12.0)).unwrap();
    let several = one.clone().with_trains().unwrap();
    assert!(several.has_several_trains() && !one.has_several_trains());
    assert_ne!(one.state_digest(), several.state_digest());
    let mut late = plain();
    late.step();
    assert!(late.with_trains().is_none());
    assert!(!several.can_judge(Verdict::Lost));
    // Trains without freight earn the declared fare.
    let mut fares = plain().with_trains().unwrap();
    railway(&mut fares);
    for train in 1..=2 {
        buy(&mut fares, "Any", 1);
        send(&mut fares, train, &[MINE, TOWN], 5);
        fares.step_ticks(20);
    }
    fares.step_ticks(TPM * 60);
    assert!(fares.player().trips > 6);
    assert_eq!(fares.player().revenue, 250.0 * fares.player().trips as f64);
}

/// A game started before that was mended keeps the loss, or its log would not
/// replay. The digest is that version's own.
#[test]
fn an_older_game_still_loses_a_trains_way() {
    let mut session = crooked(1);
    for _ in 0..TPM * 40 {
        session.step();
        if session.branch_toward(MINE, [1700.0, 2100.0]).is_empty() {
            continue;
        }
        let branch = branch(&session);
        order(&mut session, SessionOrder::BuildTrackPath(branch));
        let _ = session.apply(SessionOrder::RemoveLastBuild);
    }
    let digest = session.state_digest();
    let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let its_own = "f43a9cf0cf72bf1ff23e6ed22ff95f590a7561ce23db224c03524883634cf2e5";
    assert_eq!(digest, its_own);
    assert_eq!(session.player().trips, 18);
}
