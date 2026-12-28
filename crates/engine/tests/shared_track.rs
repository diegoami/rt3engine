//! Track that joins another company's (#711, `docs/evidence/shared-track-v1.md`), over the
//! mine and the town of the other train tests and the old line between them, which is another
//! company's here.

mod beside;
mod old_line;
mod ore;

use beside::*;
use engine::money::Deal;
use engine::rivals::Rivals;
use engine::session::{Refusal, Session, SessionOrder};
use engine::standing::{Railway, Railways};
use engine::track::{shared, BuildTrackPath, Join, Refusal as TrackRefusal, WorldPoint};
use old_line::*;
use ore::*;
use rt3_kit::events::kind::{Action, Belongings, Measure};
use rt3_kit::events::scenario::{
    Comparison, Effect, Operation, ScenarioEvent, Territory, Tested, Trigger,
};
use rt3_kit::money::Bars;

const THEIRS: Join = Join::Another { company: OTHERS };

fn without_joints(events: Vec<ScenarioEvent>) -> Session {
    let railways = Railways {
        others: vec![old_railway()],
        ..Railways::default()
    };
    let rivals = Rivals::new(others(200_000.0)).expect("one is there");
    begun_with((400_000, Bars::default()), Some(rivals), railways, events)
}

fn boot_of_joints(events: Vec<ScenarioEvent>) -> Session {
    without_joints(events)
        .with_shared_track()
        .expect("before any order")
}

/// Track off the old line at `x`, to the south and on to the east.
fn branch(x: f64, join: Option<Join>) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points: vec![
            [x, Z],
            [x + 100.0, Z + 60.0],
            [x + 200.0, Z + 180.0],
            [x + 200.0, Z + 400.0],
        ],
        joins: [join, None],
    })
}

fn lay(session: &mut Session, order: SessionOrder) {
    let text = order.canonical();
    session
        .apply(order)
        .unwrap_or_else(|no| panic!("{text}: {no:?}"));
}

fn refused(session: &Session, order: SessionOrder) -> TrackRefusal {
    let mut tried = session.clone();
    let Err(Refusal::Track(refusal)) = tried.apply(order) else {
        panic!("it is laid");
    };
    assert_eq!(tried.state_digest(), session.state_digest());
    refusal
}

fn two_branches(events: Vec<ScenarioEvent>) -> (Session, Session) {
    branches_from(boot_of_joints(events))
}

fn branches_from(boot: Session) -> (Session, Session) {
    let mut session = boot.clone();
    lay(&mut session, branch(700.0, Some(THEIRS)));
    lay(&mut session, branch(2_200.0, Some(THEIRS)));
    (boot, session)
}

fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick());
    let again = again.expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

/// Whether the two branches hang together.
fn hang_together(session: &Session) -> bool {
    let own = session.together().own;
    assert_eq!(own.len(), 2, "each is a chain of its own");
    own[0] == own[1]
}

#[test]
fn a_game_without_it_joins_nobodys_track() {
    let session = without_joints(Vec::new());
    assert!(!session.shares_track());
    let others = |refusal| matches!(refusal, TrackRefusal::OthersTrack { .. });
    assert!(others(refused(&session, branch(700.0, None))));
    let mismatch = TrackRefusal::JoinMismatch { end: 0 };
    assert_eq!(refused(&session, branch(700.0, Some(THEIRS))), mismatch);
    let near = shared::joint_near(&session.track_world(), [700.0, Z + 20.0], 50.0);
    assert_eq!(near, None);
    let digest = session.state_digest();
    assert_ne!(boot_of_joints(Vec::new()).state_digest(), digest);
}

#[test]
fn a_branch_off_anothers_line_costs_what_its_track_does() {
    let boot = boot_of_joints(Vec::new());
    let mut session = boot.clone();
    let found = shared::joint_near(&session.track_world(), [700.0, Z + 20.0], 50.0);
    assert_eq!(found, Some(([700.0, Z], THEIRS)));
    let (before, theirs) = (session.player().cash, session.others().to_vec());
    let order = branch(700.0, Some(THEIRS));
    // The same track away from everything, as a first line that joins nothing.
    let SessionOrder::BuildTrackPath(mut alone) = order.clone() else {
        unreachable!("track");
    };
    alone.joins = [None, None];
    alone.points.iter_mut().for_each(|at| at[1] += 300.0);
    let mut elsewhere = boot.clone();
    lay(&mut elsewhere, SessionOrder::BuildTrackPath(alone));
    let price = before - elsewhere.player().cash;
    lay(&mut session, order);
    assert_eq!(before - session.player().cash, price);
    assert!(price > 0.0);
    assert_eq!(session.others(), theirs, "their line is as it was");
    replays(&boot, &session);

    // An undo takes it back, and what had no joint before has none again.
    let network = boot.network().clone();
    lay(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(*session.network(), network);
    assert_eq!(session.player().cash, before);
}

#[test]
fn a_joint_is_on_the_line_on_the_ground_and_leaves_it_gently() {
    let session = boot_of_joints(Vec::new());
    let mismatch = TrackRefusal::JoinMismatch { end: 0 };
    let from = |at: WorldPoint, to: WorldPoint, company| {
        SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![at, to],
            joins: [Some(Join::Another { company }), None],
        })
    };
    // Beside it; another's than named; on the bridge.
    let beside = from([700.0, Z + 5.0], [900.0, Z + 105.0], OTHERS);
    assert_eq!(refused(&session, beside), mismatch);
    let nobodys = from([700.0, Z], [900.0, Z + 100.0], OTHERS + 1);
    assert_eq!(refused(&session, nobodys), mismatch);
    let bridge = from([1_520.0, Z], [1_720.0, Z + 100.0], OTHERS);
    assert_eq!(refused(&session, bridge), mismatch);
    // Straight off it.
    let across = from([700.0, Z], [700.0, Z + 300.0], OTHERS);
    let sharp = refused(&session, across);
    assert!(
        matches!(sharp, TrackRefusal::TooSharp { vertex: 0, .. }),
        "{sharp:?}"
    );
    // One leads off its end, straight on.
    let mut session = session;
    lay(&mut session, from([WEST, Z], [WEST - 200.0, Z], OTHERS));
}

#[test]
fn two_branches_hang_together_by_the_line_between_them() {
    let (boot, session) = two_branches(Vec::new());
    assert!(hang_together(&session));
    let together = session.together();
    assert_eq!(together.own[0], together.others[0][0]);
    replays(&boot, &session);

    // One that joins nothing of theirs does not hang there.
    let mut session = boot.clone();
    lay(&mut session, branch(700.0, Some(THEIRS)));
    let alone = SessionOrder::BuildTracksideStation {
        at: [900.0, 2_300.0],
        heading: 0.0,
        size: Default::default(),
    };
    lay(&mut session, alone);
    assert!(!hang_together(&session));
}

#[test]
fn a_company_that_is_bought_makes_its_joints_ones_own() {
    let (boot, mut session) = two_branches(Vec::new());
    for _ in 0..10 {
        let price = session.outlook(OTHERS, 1).expect("it can be asked").most;
        let company = OTHERS;
        lay(
            &mut session,
            SessionOrder::Deal(Deal::OfferMerger { company, price }),
        );
        if session.last_vote().expect("a vote").carried {
            break;
        }
        session.step_ticks(YEAR);
    }
    assert!(session.last_vote().expect("a vote").carried);
    let joins: Vec<Join> = session
        .network()
        .joins()
        .iter()
        .flatten()
        .flatten()
        .copied()
        .collect();
    assert!(!joins.contains(&THEIRS));
    let onto = |join: &&Join| matches!(join, Join::Branch { path: 0 });
    assert_eq!(joins.iter().filter(onto).count(), 3, "and the old branch");
    assert_eq!(session.chains().len(), 1);
    replays(&boot, &session);
}

fn on_theirs(trigger: Trigger, action: Action) -> ScenarioEvent {
    let one = Effect {
        operation: Operation::Set,
        ..effect(action, 1)
    };
    let here = asks(Measure::CompanyId, Comparison::Equal, OTHERS as i32);
    ScenarioEvent {
        companies: Tested::Computer,
        ..event(1, trigger, vec![here], vec![one])
    }
}

#[test]
fn a_joint_outlives_the_company() {
    let end = on_theirs(Trigger::MonthBeginning, Action::DeactivateCompany);
    let (boot, mut session) = two_branches(vec![end]);
    session.step_ticks(TPM);
    assert!(only(&session).ended.is_some());
    assert!(hang_together(&session));
    replays(&boot, &session);
}

#[test]
fn a_joint_ends_with_the_track_it_is_on() {
    // All of their track east of the border goes.
    let mut quake = on_theirs(Trigger::MonthBeginning, Action::Destroy(Belongings::Track));
    quake
        .conditions
        .push(asks(Measure::ForceTerritories, Comparison::Equal, 1));
    quake.territory = Territory::One(2);
    let (boot, mut session) = two_branches(vec![quake]);
    let ends = |session: &Session| session.network().all_free_ends().len();
    assert_eq!(ends(&session), 2);
    session.step_ticks(TPM);
    let joins = session.network().joins();
    assert_eq!([joins[0][0], joins[1][0]], [Some(THEIRS), None]);
    assert_eq!(ends(&session), 3, "track can go on from there");
    assert!(!hang_together(&session));
    replays(&boot, &session);
}

/// The two branches with a station on each.
fn with_stations(events: Vec<ScenarioEvent>) -> (Session, Session) {
    stations_on(two_branches(events))
}

fn stations_on((boot, mut session): (Session, Session)) -> (Session, Session) {
    for (path, x) in [(0, 900.0), (1, 2_400.0)] {
        let station = SessionOrder::BuildStationOnTrack {
            path,
            at: [x, Z + 290.0],
            flipped: false,
            size: Default::default(),
        };
        lay(&mut session, station);
    }
    (boot, session)
}

/// A train between them, which has no way but over the other company's line.
fn with_a_guest(events: Vec<ScenarioEvent>) -> (Session, Session) {
    guest_on(with_stations(events))
}

fn guest_on((boot, mut session): (Session, Session)) -> (Session, Session) {
    let train = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); 3],
    };
    lay(&mut session, train);
    let stops = session.built_stations().iter().map(|one| one.id).collect();
    let sent = SessionOrder::AssignSchedule {
        train: 1,
        stops,
        dwell_ticks: 5,
    };
    lay(&mut session, sent);
    (boot, session)
}

/// What a player is offered as stops for one train: the two stations are on lines of their
/// own, and one number by the line between them.
#[test]
fn stations_joined_over_anothers_line_have_one_number() {
    let (_, session) = with_stations(Vec::new());
    let places = session.station_places();
    assert_ne!(places[0].chain, places[1].chain);
    let parts = session.station_parts();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].1, parts[1].1);
}

/// Where the head of the player's train is, and whether it waits for another.
fn head(session: &Session) -> (WorldPoint, bool) {
    let train = &session.trains()[0];
    let trip = train.trip.or(train.drawn).expect("on its way");
    let [x, z, _] = trip.movement.position().1;
    ([x, z], train.waiting)
}

#[test]
fn a_train_runs_over_anothers_line_and_gives_way_there() {
    let (boot, mut session) = with_a_guest(Vec::new());
    // Told to go first, which does not help it here.
    let priority = engine::session::Priority::High;
    lay(
        &mut session,
        SessionOrder::SetPriority { train: 1, priority },
    );
    let route = session.trains()[0].route.expect("a way").0.clone();
    let over: Vec<f64> = route
        .points
        .iter()
        .filter(|at| at[1] == Z)
        .map(|at| at[0])
        .collect();
    assert!(over.contains(&700.0) && over.contains(&2_200.0), "{over:?}");

    let (mut waited, mut calls) = (0, [false; 2]);
    for _ in 0..TPM * 24 {
        session.step_ticks(1);
        let own = head(&session);
        // Theirs do not notice the guest: one waits while another of their own runs, alone.
        let trains = only(&session).trains;
        for (index, one) in trains.iter().enumerate().filter(|(_, one)| one.waiting) {
            let mut others = trains
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index);
            assert!(
                others.any(|(_, other)| other.moved > 0.0),
                "{} waits for a guest",
                one.id
            );
        }
        if own.1 {
            waited += 1;
            // With its head or a car of it still on their line.
            assert!(own.0[1] - Z < 4.0 * 24.0, "it waits at {:?}", own.0);
        }
        for (call, x) in calls.iter_mut().zip([900.0, 2_400.0]) {
            *call |= own.0 == [x, Z + 290.0];
        }
    }
    assert_eq!(calls, [true; 2], "it came to both of its stations");
    assert!(waited > 0, "they never met");
    replays(&boot, &session);
}

#[test]
fn a_train_on_anothers_line_keeps_the_joint_from_an_undo() {
    let (_, session) = with_a_guest(Vec::new());
    let mut tried = session.clone();
    // The last things built are the stations; one of them is a stop.
    assert!(tried.apply(SessionOrder::RemoveLastBuild).is_err());
}

#[test]
fn a_guest_stops_where_the_line_it_ran_on_is_destroyed() {
    let mut quake = on_theirs(Trigger::MonthBeginning, Action::Destroy(Belongings::Track));
    quake
        .conditions
        .push(asks(Measure::ForceTerritories, Comparison::Equal, 1));
    quake.territory = Territory::One(2);
    let (boot, mut session) = with_a_guest(vec![quake]);
    session.step_ticks(TPM * 2);
    assert!(session.trains()[0].route.is_none(), "it has no way left");
    replays(&boot, &session);
}

#[test]
fn a_guest_runs_on_when_the_line_becomes_its_companys() {
    let (boot, mut session) = with_a_guest(Vec::new());
    session.step_ticks(20);
    let before = head(&session).0;
    for _ in 0..10 {
        let price = session.outlook(OTHERS, 1).expect("it can be asked").most;
        let company = OTHERS;
        lay(
            &mut session,
            SessionOrder::Deal(Deal::OfferMerger { company, price }),
        );
        if session.last_vote().expect("a vote").carried {
            break;
        }
        session.step_ticks(YEAR);
    }
    assert!(session.last_vote().expect("a vote").carried);
    let train = &session.trains()[0];
    assert!(train.route.is_some() && train.trip.is_some());
    session.step_ticks(TPM);
    let [x, z, _] = session.trains()[0]
        .drawn
        .expect("somewhere")
        .movement
        .position()
        .1;
    assert_ne!([x, z], before);
    replays(&boot, &session);
}

/// A company's *misc. revenue* since the game began, as long as its first year lasts.
fn misc(session: &Session) -> f64 {
    let line = rt3_kit::companies::Line::MiscRevenue;
    only(session).books.line(line, 0).expect("the year now")
}

#[test]
fn the_owner_of_the_line_has_its_part_of_what_a_trip_brings() {
    let (boot, mut session) = with_a_guest(Vec::new());
    let route = session.trains()[0].route.expect("a way").clone();
    // Of the way between the stations, what lies on their line.
    let leg = route.1.stops[1].distance - route.1.stops[0].distance;
    let part = (2_200.0 - 700.0) / leg;
    assert!((0.5..1.0).contains(&part), "{part}");
    let mut paid = 0;
    for _ in 0..TPM * 11 {
        let theirs = misc(&session);
        session.step_ticks(1);
        let now = session.tick();
        let (_, arrivals) = session.arrivals_after(0);
        let came = arrivals.iter().filter(|one| one.tick == now);
        let kept: f64 = came.map(|one| one.dollars).sum();
        let share = misc(&session) - theirs;
        if share == 0.0 {
            assert_eq!(kept, 0.0, "who runs there pays");
            continue;
        }
        paid += 1;
        let whole = kept + share;
        assert!(
            (share / whole - part).abs() < 1e-9,
            "{share} of {whole}, and not {part}"
        );
    }
    assert!(paid > 0, "nothing was brought");
    // The trip's receipt has what the company kept and what the other got.
    let last = session.trip_receipts().iter().rev();
    let last = last
        .clone()
        .find(|one| one.others > 0.0)
        .expect("one that was paid");
    let goods: f64 = last.cargo.iter().map(|line| line.dollars).sum();
    assert!((last.fare + last.others - goods).abs() < 1e-6, "{last:?}");
    assert!((last.others / goods - part).abs() < 1e-9, "{last:?}");
    replays(&boot, &session);
}

#[test]
fn a_guest_takes_water_at_the_owners_tower() {
    let boot = boot_of_joints(Vec::new());
    let boot = boot.with_services().expect("trains need towers");
    let (boot, mut session) = guest_on(stations_on(branches_from(boot)));
    let water = |session: &Session| session.trains()[0].haul.expect("it needs some").water;
    let mut filled = false;
    for _ in 0..TPM * 60 {
        let before = water(&session);
        session.step_ticks(1);
        if water(&session) > before {
            let ([x, z], _) = head(&session);
            // Their only tower is by the line at 1,800.
            assert!(z == Z && (x - 1_800.0).abs() < 60.0, "filled at {x} {z}");
            filled = true;
        }
    }
    assert!(filled, "it never took any");
    replays(&boot, &session);
}

/// A railway of the player's as a save has it, whose line of its own begins on the other's,
/// a little beside it as the pieces of two companies meet in the original.
#[test]
fn a_joint_of_a_save_is_one_here() {
    let line = |points: Vec<WorldPoint>| {
        let count = points.len();
        let pieces = vec![engine::standing::Piece::plain(); count - 1];
        engine::standing::Line::new(points, vec![14.5; count], pieces, [None, None])
    };
    let own = [700.0, 2_200.0].map(|x| {
        let end = [x, Z + 0.3];
        line(vec![end, [x + 40.0, Z + 20.0], [x + 80.0, Z + 60.0]]).expect("a line")
    });
    let own = Railway {
        company: 1,
        lines: own.to_vec(),
        buildings: Vec::new(),
        trains: Vec::new(),
        ..old_line()
    };
    let railways = |joints| Railways {
        own: Some(own.clone()),
        others: vec![old_railway()],
        joints,
        ..Railways::default()
    };
    let game = |shared: bool, joints| {
        let game = boot();
        let game = if shared {
            game.with_shared_track().expect("it begins")
        } else {
            game
        };
        game.with_railways(railways(joints)).expect("they stand")
    };
    let joints = vec![(0, 0, OTHERS), (1, 0, OTHERS)];
    let session = game(true, joints.clone());
    assert!(hang_together(&session));
    let named = session
        .network()
        .joins()
        .iter()
        .filter(|joins| joins[0] == Some(THEIRS));
    assert_eq!(named.count(), 2);
    assert_eq!(session.network().all_free_ends().len(), 2, "the far ends");
    // Where the save has none, or the game not the rule, there is none.
    for session in [game(true, Vec::new()), game(false, joints)] {
        assert!(session
            .network()
            .joins()
            .iter()
            .flatten()
            .all(Option::is_none));
        assert_eq!(session.network().all_free_ends().len(), 4);
    }
}

#[test]
fn whose_stations_count_hangs_on_the_question() {
    // One station of the player's by each town, and one joint: the pit's to their line.
    let boot = boot_of_joints(Vec::new());
    let mut session = boot.clone();
    lay(&mut session, branch(700.0, Some(THEIRS)));
    let station = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [900.0, Z + 290.0],
        flipped: false,
        size: engine::session::StationSize::Large,
    };
    lay(&mut session, station);
    let own = &session.built_stations()[0].serves;
    assert_eq!(*own, ["Pit"], "the player has no station by the market");
    // Theirs is at the market, on the line that the branch is on.
    assert!(
        !session.cities_joined("Pit", "Market"),
        "both must be the player's"
    );
    assert_eq!(session.connected_cities(), ["Pit"], "one may be anybody's");
    // Without the joint the pit is joined to nothing.
    let mut alone = boot.clone();
    let mut track = branch(700.0, None);
    if let SessionOrder::BuildTrackPath(path) = &mut track {
        path.points.iter_mut().for_each(|at| at[1] += 110.0);
    }
    lay(&mut alone, track);
    let station = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [900.0, Z + 400.0],
        flipped: false,
        size: engine::session::StationSize::Large,
    };
    lay(&mut alone, station);
    assert_eq!(alone.connected_cities(), Vec::<String>::new());
}

/// A joint to their line with one station of the player's on the branch, and a train from
/// there to a station of theirs.
fn bound_for_theirs(name: &str, events: Vec<ScenarioEvent>) -> (Session, Session, usize) {
    let boot = boot_of_joints(events);
    let mut session = boot.clone();
    lay(&mut session, branch(700.0, Some(THEIRS)));
    let station = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [900.0, Z + 290.0],
        flipped: false,
        size: Default::default(),
    };
    lay(&mut session, station);
    let stations = session.stations_of_others();
    let theirs = stations.iter().find(|(_, one, _)| one.label.contains(name));
    let (owner, station, _) = theirs.unwrap_or_else(|| panic!("no {name} of {stations:?}"));
    assert_eq!(*owner, OTHERS);
    let there = station.id;
    let train = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); 3],
    };
    lay(&mut session, train);
    send(&mut session, there);
    (boot, session, there)
}

fn send(session: &mut Session, there: usize) {
    let sent = SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![session.built_stations()[0].id, there],
        dwell_ticks: 5,
    };
    lay(session, sent);
}

#[test]
fn anothers_stations_are_stops_where_its_track_is_joined() {
    let mut session = boot_of_joints(Vec::new());
    assert!(session.stations_of_others().is_empty(), "nothing is joined");
    lay(&mut session, branch(700.0, Some(THEIRS)));
    // Nor is there anything of the player's to go there from.
    assert!(session.stops().iter().all(|(id, _)| *id >= 1_000_000));

    let (_, session, there) = bound_for_theirs("Market", Vec::new());
    let stops = session.stops();
    assert_eq!(stops.len(), 3, "its own, and their two");
    assert!(stops.iter().all(|(_, part)| *part == stops[0].1));
    assert_eq!(session.station_parts().len(), 1, "what it has is its own");
    assert_eq!(session.built_stations().len(), 1);
    assert_eq!(session.any_station(there).expect("one").serves, ["Market"]);
    let (_, schedule) = session.trains()[0].route.expect("a way");
    let named = &schedule.stops[1].station;
    assert_eq!(named.slot, there);
    assert!(named.label.contains("Market"), "{}", named.label);

    // Without a joint there is no way to it.
    let mut alone = without_joints(Vec::new());
    let mut track = branch(700.0, None);
    if let SessionOrder::BuildTrackPath(path) = &mut track {
        path.points.iter_mut().for_each(|at| at[1] += 110.0);
    }
    lay(&mut alone, track);
    assert!(alone.stations_of_others().is_empty());
}

/// Seen in the original: a train loads at a station of the owner of the line what waits
/// there, and what that brings is shared by whose track it came over (*Dubuque*, 1861).
#[test]
fn a_guest_loads_at_anothers_station() {
    let (boot, mut session, pit) = bound_for_theirs("Pit", Vec::new());
    let stops = session.stops();
    let market = stops.iter().map(|(id, _)| *id).find(|id| *id > pit);
    let own = session.built_stations()[0].id;
    let round = SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![pit, market.expect("theirs too"), own],
        dwell_ticks: 5,
    };
    lay(&mut session, round);
    let mut seen = (0.0_f64, 0.0_f64);
    for _ in 0..TPM * 11 {
        session.step_ticks(1);
        let aboard: f64 = session.aboard().iter().map(|one| one.loads).sum();
        seen.0 = seen.0.max(aboard);
        let trips = session.trip_receipts().iter();
        seen.1 = trips.map(|one| one.others).sum();
    }
    assert!(seen.0 >= 1.0, "it took {} on at their pit", seen.0);
    assert!(seen.1 > 0.0, "and it brought nothing");
    // From pit to market it is on nothing but their track, so that all of it is theirs.
    let kept: f64 = session.trip_receipts().iter().map(|one| one.fare).sum();
    assert!(kept.abs() < 1e-6, "{kept}");
    replays(&boot, &session);
}

#[test]
fn a_stop_at_anothers_station_outlives_the_company_and_its_sale() {
    // The company ends: its station stands there as before.
    let end = on_theirs(Trigger::MonthBeginning, Action::DeactivateCompany);
    let (boot, mut session, there) = bound_for_theirs("Market", vec![end]);
    session.step_ticks(TPM * 3);
    assert!(only(&session).ended.is_some());
    let bound = |session: &Session| {
        let (_, schedule) = session.trains()[0].route.expect("a way");
        schedule.stops.iter().any(|stop| stop.station.slot == there)
    };
    assert!(bound(&session));
    assert_eq!(session.stations_of_others().len(), 2);
    replays(&boot, &session);

    // The player buys it: the station is the player's, by the same number.
    let (boot, mut session, there) = bound_for_theirs("Market", Vec::new());
    for _ in 0..10 {
        let price = session.outlook(OTHERS, 1).expect("it can be asked").most;
        let company = OTHERS;
        lay(
            &mut session,
            SessionOrder::Deal(Deal::OfferMerger { company, price }),
        );
        if session.last_vote().expect("a vote").carried {
            break;
        }
        session.step_ticks(YEAR);
    }
    assert!(session.last_vote().expect("a vote").carried);
    assert!(session.stations_of_others().is_empty());
    assert!(session.built_stations().iter().any(|one| one.id == there));
    let train = &session.trains()[0];
    assert!(train.route.is_some() && train.trip.is_some());
    replays(&boot, &session);
}

#[test]
fn a_stop_at_anothers_station_ends_with_the_track_there() {
    let mut quake = on_theirs(Trigger::MonthBeginning, Action::Destroy(Belongings::Track));
    quake
        .conditions
        .push(asks(Measure::ForceTerritories, Comparison::Equal, 1));
    quake.territory = Territory::One(2);
    let (boot, mut session, _) = bound_for_theirs("Market", vec![quake]);
    session.step_ticks(TPM * 2);
    assert!(session.trains()[0].route.is_none(), "it has no way left");
    replays(&boot, &session);
}

#[test]
fn an_undo_leaves_a_train_to_anothers_station_its_way() {
    let (boot, mut session, there) = bound_for_theirs("Market", Vec::new());
    lay(&mut session, branch(2_200.0, Some(THEIRS)));
    session.step_ticks(20);
    let before = head(&session).0;
    lay(&mut session, SessionOrder::RemoveLastBuild);
    let (_, schedule) = session.trains()[0].route.expect("a way");
    assert_eq!(schedule.stops[1].station.slot, there);
    // Found again, its way has the same points but for the last bit.
    assert!(engine::track::distance(head(&session).0, before) < 1e-6);
    replays(&boot, &session);
}

#[test]
fn a_station_of_theirs_that_is_gone_is_no_stop_any_more() {
    let mut quake = on_theirs(
        Trigger::MonthBeginning,
        Action::Destroy(Belongings::Stations),
    );
    quake
        .conditions
        .push(asks(Measure::ForceTerritories, Comparison::Equal, 1));
    quake.territory = Territory::One(2);
    let (boot, mut session, pit) = bound_for_theirs("Pit", vec![quake]);
    let stops = session.stops();
    let market = stops.iter().map(|(id, _)| *id).find(|id| *id > pit);
    let own = session.built_stations()[0].id;
    let round = SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![pit, market.expect("theirs too"), own],
        dwell_ticks: 5,
    };
    lay(&mut session, round);
    session.step_ticks(TPM * 2);
    let (_, schedule) = session.trains()[0].route.expect("it goes on");
    let slots: Vec<usize> = schedule.stops.iter().map(|s| s.station.slot).collect();
    assert_eq!(slots, [pit, own, pit]);
    replays(&boot, &session);
}
