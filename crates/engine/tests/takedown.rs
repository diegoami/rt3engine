//! Taking down track and stations (#425): on a railway that stood as the game began and on
//! what the player built, with what it costs, what refuses it, and what becomes of trains,
//! towns and books. Each game is replayed from its orders.

mod old_line;
mod ore;

use std::collections::BTreeSet;

use engine::prices::Shortfall;
use engine::session::{
    Fate, Refusal, Session, SessionOrder, TakeDown, TakeDownRefusal, UndoRefusal,
    BUILT_STATION_BASE,
};
use engine::track::{BuildTrackPath, Join, Stretch, WorldPoint};
use old_line::*;
use ore::*;

const PIT: usize = BUILT_STATION_BASE;

fn track(path: usize, from: usize, to: usize) -> TakeDown {
    TakeDown::Track(vec![Stretch { path, from, to }])
}

fn take(session: &mut Session, what: &TakeDown) {
    let said = session.check_take_down(what).expect("nothing refuses it");
    let before = session.player().cash;
    order(session, what.clone().order());
    // What was said is what came of it.
    assert_eq!(session.player().cash, before - said.cost);
    assert_eq!(session.yearly_upkeep(), said.upkeep[1]);
    assert_eq!(session.track_pieces(None) / 2, said.miles[1]);
}

fn refused(session: &Session, what: &TakeDown) -> TakeDownRefusal {
    let refusal = session.check_take_down(what).expect_err("refused");
    let mut tried = session.clone();
    let applied = tried.apply(what.clone().order());
    assert_eq!(applied, Err(Refusal::TakeDown(refusal.clone())));
    assert_eq!(tried.state_digest(), session.state_digest(), "untouched");
    refusal
}

/// The orders over a new game come to the same.
fn replays(session: &Session, boot: Session) {
    let again = Session::replay(boot, session.orders(), session.tick()).expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
    assert_eq!(again.assets(), session.assets());
    assert_eq!(again.network(), session.network());
    let mut reset = session.clone();
    reset.reset();
    let orders = session.orders().to_vec();
    let again = Session::replay(reset, &orders, session.tick()).expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest(), "from a reset");
}

/// Lets the train get well away from its stop.
fn under_way() -> Session {
    let mut session = standing();
    let far = |session: &Session| {
        let trains = session.trains();
        let trip = trains[0].trip.expect("a trip");
        !trip.dwelling() && (1_130.0..1_170.0).contains(&trip.movement.distance)
    };
    for _ in 0..10_000 {
        if far(&session) {
            return session;
        }
        session.step();
    }
    panic!("the train never got there");
}

#[test]
fn a_piece_costs_five_hundred_and_its_price_leaves_the_books() {
    let mut session = standing();
    let before = (session.assets(), session.player().clone());
    // The last three pieces of the branch: 65 stood, worth the same each here.
    let what = track(1, 7, 9);
    let said = session.check_take_down(&what).expect("free to go");
    assert_eq!((said.pieces, said.cost), (3, 1_500.0));
    let share = 400_000.0 * 3.0 / 65.0;
    assert!((said.written_off - share).abs() < 1e-6);
    assert_eq!(said.miles, [32, 31]);
    assert!(said.trains.is_empty() && said.towns.is_empty());
    take(&mut session, &what);
    let after = session.assets();
    assert_eq!(after.cash, before.0.cash - 1_500.0);
    assert!((after.track - (before.0.track - share)).abs() < 1e-6);
    assert_eq!(after.stations, before.0.stations);
    // Both are costs, and only one takes cash.
    let costs = session.player().costs - before.1.costs;
    assert!((costs - 1_500.0 - share).abs() < 1e-6);
    // The end is free again where the line now ends.
    let ends = session.network().all_free_ends();
    assert!(ends.contains(&[1_240.0, Z + 280.0]));
    assert_eq!(session.standing_count(None).pieces, 62);
    replays(&session, standing());
}

#[test]
fn what_the_map_says_was_paid_for_a_piece_is_what_goes() {
    // The stations of the map were not all as dear.
    let mut own = old_line();
    own.building_paid = vec![30_000.0, 10_000.0, 80_000.0];
    let mut session = boot().with_railways(railways(own)).expect("it stands");
    let worth = session.worth_by_piece(&session.pieces());
    assert!((worth.pieces.iter().sum::<f64>() - 400_000.0).abs() < 1e-6);
    assert!((worth.stations[&EAST] - 120_000.0).abs() < 1e-6);
    assert!((worth.services[&1] - 15_000.0).abs() < 1e-6);
    assert_eq!(worth.kept_for, [0.05; 2]);
    let said = session.check_take_down(&TakeDown::Service(1)).unwrap();
    assert_eq!(said.cost, 5_000.0);
    assert!((said.written_off - 180_000.0 / 12.0).abs() < 1e-6);
    take(&mut session, &TakeDown::Service(1));
    let said = session.check_take_down(&TakeDown::Station(EAST)).unwrap();
    assert!((said.written_off - 180_000.0 * 8.0 / 12.0).abs() < 1e-6);
    assert_eq!(said.towns, ["Pit", "Market"]);
}

#[test]
fn a_bridge_and_a_tunnel_go_as_a_whole() {
    let session = under_way();
    let pieces = session.pieces();
    // Any piece of the bridge, or of a ramp: 1,400 to 1,640.
    for piece in [along(1_400.0), along(1_480.0), along(1_600.0)] {
        let chosen = BTreeSet::from([pieces.number(0, piece)]);
        let whole = session.with_whole_bridges(&pieces, &chosen);
        let whole = pieces.stretches(&whole);
        let bridge = Stretch {
            path: 0,
            from: along(1_400.0),
            to: along(1_600.0),
        };
        assert_eq!(whole, [bridge], "{piece}");
    }
    let chosen = BTreeSet::from([pieces.number(0, along(2_040.0))]);
    let whole = session.with_whole_bridges(&pieces, &chosen);
    assert_eq!(whole.len(), 3, "the tunnel");
    // The order names one piece, and the tunnel is gone.
    let mut session = standing();
    let what = track(0, along(2_040.0), along(2_040.0));
    let said = session
        .check_take_down(&what)
        .expect("nothing stands there");
    assert_eq!((said.pieces, said.cost), (3, 1_500.0));
    take(&mut session, &what);
    assert_eq!(session.standing_count(None).tunnel, 0);
    assert_eq!(session.standing_count(None).bridge, 2);
}

#[test]
fn a_line_cut_in_two_is_two_lines_that_can_be_joined_again() {
    let mut session = standing();
    let what = track(0, along(1_640.0), along(1_640.0));
    let said = session.check_take_down(&what).expect("free to go");
    assert_eq!(said.towns, ["Pit", "Market"]);
    assert_eq!(said.trains, [(1, Fate::Waits)]);
    take(&mut session, &what);
    assert_eq!(session.chains().len(), 2);
    assert_eq!(session.cities_connected(), 0);
    // The train is there, and says that it has no stops.
    let trains = session.trains();
    assert_eq!((trains.len(), trains[0].route.is_none()), (1, true));
    // What stood is still known for what it is.
    let network = session.network();
    let lines = network.standing_lines().expect("the lines");
    assert_eq!(lines.len(), 3);
    let counted: usize = (lines.iter()).map(|line| line.whole_pieces().count()).sum();
    assert_eq!(counted, 64);
    // The gap is laid again, and the train sent off.
    let ends = network.all_free_ends();
    assert!(ends.contains(&[1_640.0, Z]) && ends.contains(&[1_680.0, Z]));
    let end = |at: WorldPoint| {
        let paths = 0..network.paths().len();
        let free = |path: usize| network.free_ends(path).into_iter();
        let mut ends = paths.flat_map(free);
        ends.find(|end| end.0 == at).map(|end| end.1)
    };
    let gap = BuildTrackPath {
        joins: [end([1_640.0, Z]), end([1_680.0, Z])],
        points: vec![[1_640.0, Z], [1_680.0, Z]],
    };
    order(&mut session, SessionOrder::BuildTrackPath(gap));
    assert_eq!(session.chains().len(), 1);
    assert_eq!(session.cities_connected(), 2);
    let send = SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![PIT, EAST],
        dwell_ticks: 5,
    };
    order(&mut session, send);
    session.step_ticks(20 * TPM);
    assert!(session.player().trips > 0);
    // That piece can be undone once no train needs it, and nothing before it.
    order(&mut session, SessionOrder::RetireTrain { train: 1 });
    order(&mut session, SessionOrder::RemoveLastBuild);
    let nothing = Err(Refusal::Undo(UndoRefusal::NothingToRemove));
    assert_eq!(session.apply(SessionOrder::RemoveLastBuild), nothing);
    replays(&session, standing());
}

#[test]
fn a_branch_keeps_to_what_is_left_of_the_line() {
    // West of the junction at 1,240, where the pieces of the pit's station end.
    let mut session = standing();
    let west = track(0, along(1_160.0), along(1_200.0));
    take(&mut session, &west);
    let chains = session.chains();
    assert_eq!(chains.len(), 2);
    let joined = chains.iter().find(|chain| chain.lines.len() == 2);
    assert!(joined.is_some(), "the branch hangs on the eastern part");
    assert_eq!(session.network().all_free_ends().len(), 4);
    // And with the piece east of it gone too the branch is a line by itself.
    let at = session.pieces().nearest([1_260.0, Z], |_| true).unwrap().0;
    let (path, piece) = session.pieces().place(at);
    take(&mut session, &track(path, piece, piece));
    assert_eq!(session.chains().len(), 3);
    let ends = session.network().all_free_ends();
    assert!(ends.contains(&[1_240.0, Z]) && ends.len() == 6);
    replays(&session, standing());
}

#[test]
fn a_station_goes_and_its_track_stays() {
    let mut session = standing();
    let what = TakeDown::Station(EAST);
    let said = session.check_take_down(&what).expect("free to go");
    assert_eq!((said.pieces, said.cost), (0, 5_000.0));
    assert!((said.written_off - 60_000.0).abs() < 1e-6);
    assert_eq!(said.trains, [(1, Fate::Waits)], "with one stop left");
    take(&mut session, &what);
    let left: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    assert_eq!(left, [PIT]);
    assert_eq!(session.standing_count(None).pieces, 65);
    assert!(session.goods(EAST).is_empty());
    // The track there can go now, and a new station gets an id of its own.
    let at = session.pieces().nearest([2_400.0, Z], |_| true).unwrap().0;
    let (path, piece) = session.pieces().place(at);
    let new = SessionOrder::BuildStationOnTrack {
        path,
        at: [2_300.0, Z],
        flipped: false,
        size: Default::default(),
    };
    let mut other = session.clone();
    order(&mut other, new);
    let built = other.built_stations().last().unwrap().id;
    assert_eq!((built, other.stood(built)), (EAST + 1, false));
    order(&mut other, SessionOrder::RemoveLastBuild);
    assert_eq!(other.built_stations().len(), 1);
    take(&mut session, &track(path, piece, piece));
    replays(&session, standing());
    replays(&other, standing());
}

#[test]
fn track_at_a_station_a_tower_or_a_train_stays() {
    let session = under_way();
    let at = |x: f64| track(0, along(x), along(x));
    // The station stands between two pieces: those and two more to either side.
    let station =
        |what| matches!(what, TakeDownRefusal::StationThere { station, .. } if station == PIT);
    assert!(station(refused(&session, &at(880.0))));
    assert!(station(refused(&session, &at(1_080.0))));
    assert!(session.check_take_down(&at(840.0)).is_ok());
    assert!(session.check_take_down(&at(1_120.0)).is_ok());
    let tower = refused(&session, &at(1_760.0));
    assert!(
        matches!(tower, TakeDownRefusal::ServiceThere { building: 1, ref name } if name == "Pit Tower")
    );
    // The train has come some 1,150 from the pit, five vehicles of 28 long.
    let trains = session.trains();
    let head = 1_000.0 + trains[0].trip.unwrap().movement.distance;
    let there = TakeDownRefusal::TrainOnTrack { train: 1 };
    assert_eq!(refused(&session, &at(head + 40.0)), there);
    assert_eq!(refused(&session, &at(head - 100.0)), there);
    assert!(session.check_take_down(&at(1_280.0)).is_ok());
    // And what is none.
    let nothing = refused(&session, &TakeDown::Track(Vec::new()));
    assert_eq!(nothing, TakeDownRefusal::NothingNamed);
    for (path, from, to) in [(0, 54, 55), (0, 5, 4), (9, 0, 0)] {
        let unknown = refused(&session, &track(path, from, to));
        assert_eq!(unknown, TakeDownRefusal::UnknownTrack);
    }
    let unknown = TakeDownRefusal::UnknownStation { station: 7 };
    assert_eq!(refused(&session, &TakeDown::Station(7)), unknown);
    let unknown = TakeDownRefusal::UnknownService { building: 0 };
    assert_eq!(refused(&session, &TakeDown::Service(0)), unknown);
}

#[test]
fn a_company_without_the_money_takes_nothing_down() {
    let mut session = standing();
    // A station a time, until there is too little for another.
    let mut z = 200.0;
    while session.player().cash >= 5_000.0 {
        let line = BuildTrackPath {
            points: vec![EAST_END, [EAST_END[0], Z - 1_000.0], [EAST_END[0], z]],
            joins: [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
        };
        // Track of the same length, over and over: it ends in the red.
        if session.apply(SessionOrder::BuildTrackPath(line)).is_err() {
            break;
        }
        z += 10.0;
    }
    while session.player().cash >= 5_000.0 {
        session.step_ticks(TPM);
        if session.tick() > 4_000 * TPM {
            break;
        }
        let at = [300.0 + (session.tick() % 7) as f64, 300.0];
        let _ = session.apply(SessionOrder::BuildStation { at, heading: 0.0 });
        let buy = SessionOrder::BuyTrain {
            locomotive: "Quick".to_string(),
            cars: vec!["Boxcar".to_string()],
        };
        let _ = session.apply(buy);
    }
    let short = refused(&session, &TakeDown::Station(EAST));
    let TakeDownRefusal::TooExpensive(Shortfall { cost, .. }) = short else {
        panic!("{short:?}");
    };
    assert_eq!(cost, 5_000);
}

#[test]
fn a_train_with_other_stops_left_goes_to_them() {
    let mut session = standing();
    let spot = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [2_160.0, Z],
        flipped: false,
        size: Default::default(),
    };
    order(&mut session, spot);
    let middle = session.built_stations().last().unwrap().id;
    let send = |stops: Vec<usize>| SessionOrder::AssignSchedule {
        train: 1,
        stops,
        dwell_ticks: 5,
    };
    order(&mut session, send(vec![PIT, middle, EAST]));
    session.step_ticks(3 * TPM);
    let what = TakeDown::Station(EAST);
    let said = session.check_take_down(&what).expect("free to go");
    assert_eq!(said.trains, [(1, Fate::StartsAgain)]);
    take(&mut session, &what);
    let trains = session.trains();
    let stops: Vec<usize> = (trains[0].route.unwrap().1.stops.iter())
        .map(|stop| stop.station.slot)
        .collect();
    assert_eq!(stops, [PIT, middle, PIT]);
    // Its line goes on beyond the last stop, which it no longer needs.
    let trips = session.player().trips;
    session.step_ticks(20 * TPM);
    assert!(session.player().trips > trips);
    let end = track(0, along(2_300.0), along(2_760.0));
    let said = session.check_take_down(&end).expect("free to go");
    assert!(said.trains.is_empty(), "it runs on");
    let place = |session: &Session| session.trains()[0].trip.unwrap().movement.position().1;
    let before = place(&session);
    take(&mut session, &end);
    assert_eq!(place(&session), before);
    replays(&session, standing());
}

#[test]
fn what_the_player_built_goes_like_the_rest() {
    let mut session = standing();
    order(&mut session, SessionOrder::BuildTrackPath(onward()));
    let paid = 1_000_000.0 - session.player().cash;
    let trackside = SessionOrder::BuildTracksideStation {
        at: [400.0, 700.0],
        heading: 0.0,
        size: Default::default(),
    };
    order(&mut session, trackside);
    let lonely = session.built_stations().last().unwrap().id;
    let upkeep = session.yearly_upkeep();
    // 408.8 units: thirteen pieces, of which six go.
    let what = track(2, 7, 12);
    let said = session.check_take_down(&what).expect("free to go");
    assert_eq!((said.pieces, said.cost), (6, 3_000.0));
    assert!((said.written_off - paid * 6.0 / 13.0).abs() < 1e-6);
    take(&mut session, &what);
    assert!((upkeep - session.yearly_upkeep() - said.written_off * 0.05).abs() < 1e-6);
    // The station that nothing joins takes its own track along.
    let what = TakeDown::Station(lonely);
    let said = session.check_take_down(&what).expect("free to go");
    assert_eq!((said.cost, said.written_off), (5_000.0, 50_000.0));
    assert_eq!(said.pieces, 8);
    let paths = session.network().paths().len();
    take(&mut session, &what);
    assert_eq!(session.network().paths().len(), paths - 1);
    assert_eq!(session.track_pieces(None), 65 + 7);
    // The rest of that line goes with it, and the old one can be gone on from again.
    let rest = track(2, 0, 6);
    take(&mut session, &rest);
    assert!(session.network().all_free_ends().contains(&EAST_END));
    order(&mut session, SessionOrder::BuildTrackPath(onward()));
    order(&mut session, SessionOrder::RemoveLastBuild);
    replays(&session, standing());
}

#[test]
fn a_games_own_track_goes_where_none_stood() {
    // One train at a time, and nothing on the map.
    let boot = || plain().with_freight(opening(48.0)).expect("goods");
    let mut session = boot();
    ore::railway(&mut session);
    train(&mut session, 2, &[MINE, TOWN]);
    session.step_ticks(TPM);
    let there = refused(&session, &track(0, 0, 0));
    assert!(matches!(
        there,
        TakeDownRefusal::StationThere { station: MINE, .. }
    ));
    let trip = |session: &Session| session.player_train().as_ref().unwrap().clone();
    let on = trip(&session).movement.distance;
    let count = session.pieces().on(0);
    let long = session.network().paths()[0].windows(2);
    let long: f64 = long.map(|leg| leg[1][0] - leg[0][0]).sum();
    let under = (on / long * count as f64) as usize;
    if (4..count - 4).contains(&under) {
        let there = refused(&session, &track(0, under, under));
        assert_eq!(there, TakeDownRefusal::TrainOnTrack { train: 1 });
    }
    // Far from the train: it loses its way, and says so.
    let far = if under > count / 2 { 4 } else { count - 5 };
    let what = track(0, far, far);
    let said = session.check_take_down(&what).expect("free to go");
    assert_eq!((said.cost, said.written_off), (0.0, 0.0), "a sandbox");
    assert_eq!(said.trains, [(1, Fate::Waits)]);
    take(&mut session, &what);
    assert!(session.player_route().is_none());
    assert_eq!(session.player_train_id(), 1, "and it is still there");
    // The stations by themselves, whose track ends at them.
    take(&mut session, &TakeDown::Station(MINE));
    assert_eq!(session.built_stations().len(), 1);
    let nothing = Err(Refusal::Undo(UndoRefusal::NothingToRemove));
    assert_eq!(session.apply(SessionOrder::RemoveLastBuild), nothing);
    replays(&session, boot());
}

#[test]
fn a_tower_on_the_line_can_go_and_trains_no_longer_stop_there() {
    let mut session = standing();
    assert_eq!(session.services(), [1]);
    take(&mut session, &TakeDown::Service(1));
    assert!(session.services().is_empty());
    let there = track(0, along(1_800.0), along(1_800.0));
    assert!(session.check_take_down(&there).is_ok());
    let gone = TakeDownRefusal::UnknownService { building: 1 };
    assert_eq!(refused(&session, &TakeDown::Service(1)), gone);
    replays(&session, standing());
}

#[test]
fn the_pieces_are_the_maps_own() {
    // A station cuts one in two for the trains, and it is still one piece.
    let session = standing();
    let pieces = session.pieces();
    assert_eq!((pieces.count(), pieces.on(0), pieces.on(1)), (65, 55, 10));
    let line = pieces.line(Stretch {
        path: 1,
        from: 2,
        to: 4,
    });
    assert_eq!(line[0], [1_240.0, Z + 80.0]);
    assert_eq!(line[line.len() - 1], [1_240.0, Z + 200.0]);
    // From the branch to the line by the junction, and as far as the line goes on.
    let from = pieces.number(1, 1);
    let to = pieces.number(0, along(1_320.0));
    let way = pieces.between(from, to).expect("they hang together");
    assert_eq!(way.len(), 5);
    // The train goes from the pit to the market and back, and nowhere else: from the piece
    // that begins at the one to that which ends at the other.
    let used = session.pieces_in_use(&pieces);
    let way: Vec<usize> = (along(1_000.0)..along(2_400.0)).collect();
    assert_eq!(used.into_iter().collect::<Vec<_>>(), way);
    let branch = pieces.line_through(pieces.number(1, 5), |_| false);
    assert_eq!(branch.len(), 10);
    let line = pieces.line_through(pieces.number(0, along(1_240.0)), |_| false);
    assert_eq!(
        line.len(),
        55 - along(1_240.0),
        "from the piece at the junction"
    );
    let line = pieces.line_through(pieces.number(0, 30), |_| false);
    assert_eq!(line.len(), 55 - along(1_240.0));
}
