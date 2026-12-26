//! What an event hands from company to company (#575, #588,
//! `docs/evidence/event-property-v1.md`): the thing and what it earns go over, and its value
//! and its upkeep stay in the books of who had it.

mod beside;
mod old_line;
mod ore;
mod two;

use beside::*;
use engine::effects::EVENTS_VERSION;
use engine::session::{Session, SessionOrder};
use engine::standing::{Railway, Train};
use old_line::*;
use ore::*;
use rt3_kit::companies::Line;
use rt3_kit::events::kind::{Action, Belongings, Measure};
use rt3_kit::events::scenario::{Comparison, ScenarioEvent, Trigger};
use two::*;

const RAILWAY: [Action; 3] = [
    Action::Confiscate(Belongings::Trains),
    Action::Confiscate(Belongings::Track),
    Action::Confiscate(Belongings::Stations),
];
const TRAINS: [Action; 1] = [Action::Confiscate(Belongings::Trains)];

/// Two companies, of which the other may buy no trains by itself.
fn barred(trains: [Vec<Train>; 2], version: u32, events: Vec<ScenarioEvent>) -> Session {
    two_of(true, trains, version, events)
}

fn quiet_game(events: Vec<ScenarioEvent>) -> Session {
    let one = || vec![train_to_town(None)];
    barred([one(), one()], EVENTS_VERSION, events)
}

fn seize(actions: &[Action], company: u32, land: Option<u32>) -> ScenarioEvent {
    on(Trigger::MonthBeginning, actions, Some(company), land)
}

const VALUES: [Line; 3] = [Line::Track, Line::Stations, Line::Trains];

/// Trains, stations and service buildings of the player and of the other.
fn counts(session: &Session) -> [[usize; 3]; 2] {
    let own = [
        session.trains().len(),
        session.built_stations().len(),
        session.services().len(),
    ];
    let one = only(session);
    let buildings = session.others()[0].buildings.len();
    let stations = one.stations.len();
    [own, [one.trains.len(), stations, buildings - stations]]
}

#[test]
fn a_whole_railway_goes_over_and_the_books_stay() {
    for (to, pieces_then, counts_then) in [
        (OTHERS, [0, 65 + 55], [[0, 0, 0], [2, 4, 2]]),
        (OWN, [65 + 55, 0], [[2, 4, 2], [0, 0, 0]]),
    ] {
        let boot = quiet_game(vec![seize(&RAILWAY, to, None)]);
        let mut session = boot.clone();
        let mut quiet = quiet_game(Vec::new());
        session.step_ticks(TPM);
        quiet.step_ticks(TPM);
        assert_eq!(counts(&quiet), [[1, 2, 1]; 2]);
        assert_eq!(pieces(&session), pieces_then, "to {to}");
        assert_eq!(counts(&session), counts_then, "to {to}");
        assert!(session.left_out().is_some_and(|left| left.is_empty()));
        // What the books have beside the things is of the state.
        assert!(session.state_line().contains("aside player "));
        assert!(session.state_line().contains("aside rival "));
        assert!(!quiet.state_line().contains("aside "));
        // On the ground each station is known by its number, whosever it is.
        for one in only(&session).stations {
            let mut buildings = session.others()[0].buildings.iter();
            let shown = buildings.find(|shown| shown.at == one.at).expect("shown");
            assert!(
                shown.slot == one.id || one.at[1] > 1_900.0,
                "{}",
                shown.slot
            );
        }
        // No line of any ledger is written.
        for line in VALUES {
            let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
            let (now, before) = (lines(&session, line), lines(&quiet, line));
            assert!(
                near(now[0], before[0]) && near(now[1], before[1]),
                "{line:?}"
            );
        }
        // No cash either, but for the week's bill of the trains, which comes just after: it is
        // the new owner's, as in the original's March of the run.
        let bill = |session: &Session, of: usize| {
            [Line::TrainMaintenance, Line::Fuel]
                .map(|line| lines(session, line)[of])
                .iter()
                .sum::<f64>()
        };
        for of in [0, 1] {
            let apart = |session: &Session| lines(session, Line::Cash)[of] - bill(session, of);
            assert!((apart(&session) - apart(&quiet)).abs() < 1e-6, "{to} {of}");
        }
        let (giver, taker) = if to == OWN { (1, 0) } else { (0, 1) };
        assert!(bill(&session, giver) > bill(&quiet, giver));
        assert!(bill(&session, taker) < bill(&quiet, taker));
        // Track and stations are kept by who had them, trains by who has them.
        session.step_ticks(TPM * 3);
        quiet.step_ticks(TPM * 3);
        for line in [Line::TrackMaintenance, Line::StationMaintenance] {
            let (now, before) = (lines(&session, line), lines(&quiet, line));
            for (now, before) in now.iter().zip(before) {
                assert!((now - before).abs() < 1e-6 && *now < 0.0, "{line:?}");
            }
        }
        let [own, theirs] = lines(&session, Line::TrainMaintenance);
        let [who, other] = match to {
            OWN => [own, theirs],
            _ => [theirs, own],
        };
        assert!(who < other, "{who} {other}");
        replays(&boot, &session);
    }
}

/// The trains run on where they were, with what they had aboard, and earn for the new owner.
#[test]
fn its_trains_run_on_and_earn_for_the_new_owner() {
    let game = |events| {
        barred(
            [Vec::new(), vec![train_to_town(None)]],
            EVENTS_VERSION,
            events,
        )
    };
    let mut session = game(vec![seize(&RAILWAY, OWN, None)]);
    let mut quiet = game(Vec::new());
    session.step_ticks(TPM);
    quiet.step_ticks(TPM);
    let place =
        |trip: Option<&engine::schedule::Train>| trip.expect("it runs").movement.position().1;
    let now = session.trains();
    let before = only(&quiet);
    assert_eq!(place(now[0].trip), place(before.trains[0].trip));
    let stops = |ids: &[usize]| ids.to_vec();
    let theirs: Vec<usize> = before.stations.iter().map(|one| one.id).collect();
    let ours: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    assert_eq!(
        stops(&ours)[2..],
        stops(&theirs)[..],
        "they keep their numbers"
    );
    session.step_ticks(YEAR);
    assert!(lines(&session, Line::FreightRevenue)[0] > 0.0);
    assert_eq!(only(&session).loads, 0.0);
}

#[test]
fn in_one_land_the_line_is_cut_at_the_border() {
    for to in [OTHERS, OWN] {
        let boot = quiet_game(vec![seize(&RAILWAY, to, Some(EASTERN))]);
        let mut session = boot.clone();
        session.step_ticks(TPM);
        let [own, theirs] = pieces(&session);
        assert_eq!(own + theirs, 65 + 55, "nothing is lost");
        let [ours, others] = counts(&session);
        assert_eq!(
            (ours[1], others[1]),
            if to == OWN { (3, 1) } else { (1, 3) }
        );
        // The markets in the east went, and the mines in the west did not.
        let giver = match to {
            OWN => only(&session).stations.to_vec(),
            _ => session.built_stations().to_vec(),
        };
        assert_eq!(giver.len(), 1);
        assert_eq!(giver[0].at[0], 1_000.0);
        session.step_ticks(TPM * 3);
        replays(&boot, &session);
    }
}

/// *Chicago to New York* lends the railway to the government, and has it back.
#[test]
fn what_was_lent_comes_back_as_it_was() {
    let mut back = seize(&RAILWAY, OWN, None);
    let second = asks(Measure::CurrentMonth, Comparison::Equal, 2);
    back.conditions.push(second);
    back.trigger = Trigger::MonthEnd;
    back.id = 2;
    let mut session = quiet_game(vec![seize(&RAILWAY, OTHERS, None), back]);
    let mut quiet = quiet_game(Vec::new());
    session.step_ticks(TPM * 2);
    quiet.step_ticks(TPM * 2);
    assert_eq!(counts(&session), [[2, 4, 2], [0, 0, 0]]);
    assert_eq!(pieces(&session), [120, 0]);
    for line in VALUES {
        let (now, before) = (lines(&session, line), lines(&quiet, line));
        assert!(
            (now[0] - before[0]).abs() < 1e-6,
            "{line:?} {now:?} {before:?}"
        );
    }
    // All of it can be built on and taken down again.
    let station = session.built_stations()[0].id;
    let order = SessionOrder::TakeDownStation { station };
    session.apply(order).expect("it is the player's");
}

/// What is destroyed is written off the books of who has it, which never had its value: the
/// original's trains stood at -$360,000 then.
#[test]
fn what_was_seized_and_is_destroyed_leaves_less_than_nothing() {
    let mut quake = on(
        Trigger::MonthEnd,
        &[Action::Destroy(Belongings::Trains)],
        Some(OWN),
        None,
    );
    quake.id = 2;
    let second = asks(Measure::CurrentMonth, Comparison::Equal, 2);
    quake.conditions.push(second);
    let none = || vec![train_to_town(None)];
    let events = vec![seize(&TRAINS, OWN, None), quake];
    let mut session = barred([Vec::new(), none()], EVENTS_VERSION, events);
    session.step_ticks(TPM * 2);
    assert!(session.trains().is_empty() && only(&session).trains.is_empty());
    assert_eq!(lines(&session, Line::Trains), [-30_000.0, 30_000.0]);
    assert_eq!(lines(&session, Line::MiscCosts)[0], -30_000.0);
}

/// *War Effort* keeps a locomotive without stops in a depot until the player has earned it,
/// and takes one of two that wait at the start.
#[test]
fn a_train_that_waits_is_found_where_it_stands() {
    let waiting = |x: f64| Train {
        stops: Vec::new(),
        cargo: Vec::new(),
        next: None,
        ..train_to_town(Some([x, Z]))
    };
    let after = |version, actions: &[Action], company, land| {
        let trains = [
            vec![waiting(1_000.0), waiting(2_400.0)],
            vec![waiting(2_400.0)],
        ];
        let mut session = barred(trains, version, vec![seize(actions, company, land)]);
        session.step_ticks(TPM);
        (session.trains().len(), only(&session).trains.len())
    };
    let destroy = [Action::Destroy(Belongings::Trains)];
    assert_eq!(after(3, &TRAINS, OWN, Some(EASTERN)), (3, 0));
    assert_eq!(
        after(3, &TRAINS, OWN, Some(1)),
        (2, 1),
        "it stands in the east"
    );
    assert_eq!(after(3, &destroy, OWN, Some(EASTERN)), (1, 1));
    assert_eq!(after(3, &destroy, OWN, None), (0, 1));
    // Where no land is named it need not be known where one stands.
    let nowhere = Train {
        at: None,
        ..waiting(0.0)
    };
    let event = seize(&destroy, OWN, None);
    let mut session = barred([vec![nowhere], Vec::new()], 3, vec![event]);
    session.step_ticks(TPM);
    assert!(session.trains().is_empty());
    // The second version found none of them.
    assert_eq!(after(2, &destroy, OWN, None), (2, 1));
}

/// A game kept by an older version leaves it out and says so, and so does any for what no
/// map asks: the engine cannot part a station from its track.
#[test]
fn what_is_not_handed_over_is_said() {
    let left = |version, actions: &[Action]| -> Vec<String> {
        let one = || vec![train_to_town(None)];
        let event = seize(actions, OWN, None);
        let mut session = barred([one(), one()], version, vec![event]);
        session.step_ticks(TPM);
        assert_eq!(pieces(&session), [65, 55]);
        session
            .left_out()
            .expect("events")
            .keys()
            .cloned()
            .collect()
    };
    let all = [
        "confiscate-stations",
        "confiscate-track",
        "confiscate-trains",
    ];
    assert_eq!(left(2, &RAILWAY), all);
    assert_eq!(left(3, &TRAINS), Vec::<String>::new());
    let alone = Action::Confiscate(Belongings::Stations);
    assert_eq!(left(3, &[alone]), ["confiscate-stations"]);
    let alone = Action::Confiscate(Belongings::Track);
    assert_eq!(left(3, &[alone]), ["confiscate-track"]);
    let everything = Action::Confiscate(Belongings::All);
    assert_eq!(left(3, &[everything]), ["confiscate-all"]);
}

/// A station at the border goes by where it stands, and its trains' place at the track with it.
#[test]
fn a_station_at_the_border_keeps_the_track_it_stands_at() {
    let mut own = Railway {
        company: OWN,
        trains: Vec::new(),
        ..old_line()
    };
    // The land ends at x = 1,840, where two pieces meet.
    let border = &mut own.buildings[2];
    border.at[0] = 1_830.0;
    border.on = Some((0, [1_840.0, Z]));
    let theirs = Railway {
        trains: Vec::new(),
        ..shifted(old_line())
    };
    let event = seize(&RAILWAY, OTHERS, Some(EASTERN));
    let mut session = two_with(true, [own, theirs], EVENTS_VERSION, vec![event]);
    session.step_ticks(TPM);
    let left: Vec<f64> = session
        .built_stations()
        .iter()
        .map(|one| one.at[0])
        .collect();
    assert_eq!(left, [1_000.0, 1_830.0]);
    assert!(pieces(&session)[0] < 65);
}

/// Without the trains named, those of who had the line wait for other stops.
#[test]
fn trains_that_lost_their_line_wait() {
    let boot = quiet_game(vec![seize(&RAILWAY[1..], OTHERS, None)]);
    let mut session = boot.clone();
    session.step_ticks(TPM);
    assert_eq!(counts(&session), [[1, 0, 0], [1, 4, 2]]);
    let train = &session.trains()[0];
    assert!(train.trip.is_none() && train.route.is_none());
    session.step_ticks(TPM * 2);
    replays(&boot, &session);
}

/// The government that has no railway gets one, and buys trains for it as others do.
#[test]
fn a_company_without_a_railway_does_business_with_the_one_it_gets() {
    let own = Railway {
        company: OWN,
        trains: Vec::new(),
        ..old_line()
    };
    let nothing = Railway {
        company: OTHERS,
        ..Railway::default()
    };
    let event = seize(&RAILWAY, OTHERS, None);
    let boot = two_with(false, [own, nothing], EVENTS_VERSION, vec![event]);
    let mut session = boot.clone();
    session.step_ticks(TPM);
    // Its month's turn comes just after the event's.
    let one = only(&session);
    assert_eq!(one.stations.len(), 2);
    assert!(!one.trains.is_empty());
    assert!(one.trains[0].route.is_some(), "it knows the way");
    session.step_ticks(TPM * 2);
    replays(&boot, &session);
}
