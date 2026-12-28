//! What an event destroys (#585, #588, `docs/evidence/event-property-v1.md`): of the player's
//! company, of another one, and of everybody, in one of two lands or everywhere.

mod beside;
mod old_line;
mod ore;
mod two;

use beside::*;
use engine::effects::EVENTS_VERSION;
use engine::freight::Freight;
use engine::money::{Bars, MONEY_VERSION};
use engine::session::{Session, SessionOrder};
use engine::standing::{Railway, Railways};
use old_line::*;
use ore::*;
use rt3_kit::companies::Line;
use rt3_kit::events::kind::{Action, Belongings};
use rt3_kit::events::scenario::{ScenarioEvent, Trigger};
use two::*;

/// An event as the first month begins, for a company or for nobody, in a land or everywhere.
fn quake(what: Belongings, company: Option<u32>, land: Option<u32>) -> ScenarioEvent {
    at_a(Trigger::MonthBeginning, what, company, land)
}

fn at_a(
    trigger: Trigger,
    what: Belongings,
    company: Option<u32>,
    land: Option<u32>,
) -> ScenarioEvent {
    on(trigger, &[Action::Destroy(what)], company, land)
}

#[test]
fn the_players_own_goes_in_one_land_and_is_written_off() {
    let boot = game_of(vec![quake(Belongings::Track, Some(OWN), Some(EASTERN))]);
    let mut session = boot.clone();
    let mut quiet = game_of(Vec::new());
    assert_eq!(pieces(&session), [65, 55]);
    session.step_ticks(TPM);
    quiet.step_ticks(TPM);
    // The tunnel in the east goes, the bridge and the branch in the west stay.
    let left = session.standing_count(None);
    assert_eq!((left.pieces, left.bridge, left.tunnel), (41, 2, 0));
    assert_eq!(pieces(&session)[1], 55, "not the other's");
    // The market stood on it. The tower is within two pieces of the border.
    assert_eq!(session.built_stations().len(), 1);
    assert_eq!(session.services().len(), 0);
    // No cash is paid, and what they stood at is a cost.
    assert_eq!(session.player().cash, quiet.player().cash);
    let [now, before] = [&session, &quiet].map(|one| one.assets());
    let (track, stations) = (before.track - now.track, before.stations - now.stations);
    assert!(track > 0.0 && stations > 0.0);
    let more = |line| lines(&quiet, line)[0] - lines(&session, line)[0];
    assert!((more(Line::StationMaintenance) - stations).abs() < 1e-6);
    let trains = before.trains - now.trains;
    assert!((more(Line::MiscCosts) - track - trains).abs() < 1e-6);
    assert!(session.left_out().is_some_and(|left| left.is_empty()));
    session.step_ticks(TPM * 3);
    replays(&boot, &session);
}

#[test]
fn where_nobody_is_named_everything_goes_with_every_building() {
    let boot = game_of(vec![quake(Belongings::All, None, None)]);
    let mut session = boot.clone();
    session.step_ticks(TPM - 1);
    let standing = |session: &Session| session.freight().unwrap().standing().count();
    assert!(standing(&session) > 0);
    let before = lines(&session, Line::MiscCosts);
    session.step();
    assert_eq!(pieces(&session), [0, 0]);
    assert_eq!(standing(&session), 0, "no house and no industry");
    assert!(session.trains().is_empty() && session.built_stations().is_empty());
    let one = only(&session);
    assert!(one.trains.is_empty() && one.stations.is_empty());
    let after = lines(&session, Line::MiscCosts);
    for (before, after) in before.iter().zip(after) {
        assert!(before - after > 30_000.0, "{before} {after}");
    }
    for line in [Line::Trains, Line::Stations] {
        assert_eq!(lines(&session, line), [0.0; 2], "{line:?}");
    }
    // What is gone is part of the state, and the game goes on.
    let gone = |line: &str| line.starts_with("gone ");
    {
        let freight = session.freight().unwrap();
        let state = freight.state();
        assert!(state.lines().any(gone));
        let again = Freight::resume(freight.map().clone(), &state).expect("it reads");
        assert_eq!(again.state(), state);
        assert_eq!(again.standing().count(), 0);
    }
    session.step_ticks(TPM * 3);
    replays(&boot, &session);
}

#[test]
fn in_one_land_what_stands_in_the_other_stays() {
    let mut session = game_of(vec![quake(Belongings::All, None, Some(EASTERN))]);
    session.step_ticks(TPM);
    let places: Vec<f64> = {
        let freight = session.freight().unwrap();
        let standing = freight.standing().map(|(_, one)| one.x * 92.0);
        standing.collect()
    };
    assert_eq!(places, [MINE_AT[0]], "the mine, and not the smithy");
    let [own, theirs] = pieces(&session);
    assert!((1..65).contains(&own) && (1..55).contains(&theirs));
    assert_eq!(session.built_stations().len(), 1);
    assert_eq!(only(&session).stations.len(), 1);
}

#[test]
fn stations_and_trains_go_alone_where_they_are_named() {
    let after = |what| {
        let mut session = game_of(vec![quake(what, None, None)]);
        session.step_ticks(TPM);
        session
    };
    let session = after(Belongings::Stations);
    assert!(session.built_stations().is_empty() && session.services().is_empty());
    assert_eq!((session.trains().len(), pieces(&session)), (1, [65, 55]));
    assert_eq!(session.freight().unwrap().standing().count(), 2);
    let quiet = after(Belongings::Stations);
    let session = after(Belongings::Trains);
    assert!(session.trains().is_empty());
    // What was paid for them is a miscellaneous cost; for stations it is none.
    let costs = |session: &Session| lines(session, Line::MiscCosts);
    let [own, theirs] = [0, 1].map(|n| costs(&quiet)[n] - costs(&session)[n]);
    assert_eq!((own, theirs), (30_000.0, 30_000.0));
    assert_eq!(session.built_stations().len(), 2);
    assert_eq!(pieces(&session), [65, 55]);
    // Buildings are neither stations nor track.
    let session = after(Belongings::Buildings);
    assert_eq!(session.built_stations().len(), 2);
    assert_eq!(session.services().len(), 1);
    assert_eq!(session.trains().len(), 1);
    assert_eq!(session.freight().unwrap().standing().count(), 0);
}

/// A train counts for the land that either end of it is in. By the first version, for a
/// rival's, its head alone does.
#[test]
fn a_train_across_the_border_is_in_both_lands() {
    let left = |version, land| {
        let there = |z| vec![train_to_town(Some([1_860.0, z]))];
        let event = at_a(
            Trigger::ScenarioStart,
            Belongings::Trains,
            Some(OTHERS),
            Some(land),
        );
        let session = two([Vec::new(), there(Z + SOUTH)], version, vec![event]);
        only(&session).trains.len()
    };
    for land in [1, EASTERN] {
        assert_eq!(left(EVENTS_VERSION, land), 0, "{land}");
    }
    assert_eq!((left(1, 1), left(1, EASTERN)), (1, 0));
}

/// A game kept by the first rules of events goes on by them: what is not a rival's alone is
/// left out, and is said to be.
#[test]
fn by_the_first_version_only_a_rivals_goes() {
    let one = || vec![train_to_town(None)];
    for company in [Some(OWN), None] {
        let event = quake(Belongings::Track, company, None);
        let mut session = two([one(), one()], 1, vec![event]);
        session.step_ticks(TPM);
        assert_eq!(pieces(&session), [65, 55]);
        let left = session.left_out().expect("events");
        assert_eq!(left.get("destroy-track"), Some(&1));
    }
    let theirs = quake(Belongings::Track, Some(OTHERS), None);
    let mut session = two([one(), one()], 1, vec![theirs]);
    session.step_ticks(TPM);
    assert_eq!(pieces(&session), [65, 0]);
    let plain = two([one(), one()], 1, Vec::new());
    assert!(plain.clone().with_events_of(EVENTS_VERSION + 1).is_none());
    assert!(plain.with_events_of(0).is_none());
}

/// What is left of a company that was wound up stands, and goes with everybody's.
#[test]
fn what_a_wound_up_company_left_goes_too() {
    let mut end = at_a(
        Trigger::ScenarioStart,
        Belongings::Track,
        Some(OTHERS),
        None,
    );
    end.id = 2;
    end.effects[0].effects = vec![effect(Action::DeactivateCompany, 1)];
    let left = |events| {
        let mut session = game_of(events);
        assert!(only(&session).ended.is_some());
        session.step_ticks(TPM);
        pieces(&session)
    };
    assert_eq!(left(vec![end.clone()]), [65, 55]);
    assert_eq!(
        left(vec![end, quake(Belongings::Track, None, None)]),
        [0, 0]
    );
}

/// The player retires a train: what was paid for it is a cost of the year and takes no cash,
/// since the fifth version of the money (`0x004acda0`).
#[test]
fn a_train_that_is_retired_is_a_loss_of_the_year() {
    let railways = || Railways {
        own: Some(Railway {
            company: OWN,
            trains: vec![train_to_town(None)],
            ..old_line()
        }),
        ..Railways::default()
    };
    let purse = (100_000, Bars::default());
    for (version, booked) in [(MONEY_VERSION, true), (4, false)] {
        let boot = begun_by(version, boot(), purse, None, railways(), Vec::new());
        let mut session = boot.clone();
        let misc = |session: &Session| {
            let books = session.books().expect("books");
            books.line(Line::MiscCosts, 0).expect("a line")
        };
        let (cash, worth, before) = (
            session.player().cash,
            session.assets().trains,
            misc(&session),
        );
        assert!(worth > 0.0);
        let train = session.trains()[0].id;
        let retired = session.apply(SessionOrder::RetireTrain { train });
        assert_eq!(retired, Ok(()));
        assert!(session.trains().is_empty());
        assert_eq!(
            (session.player().cash, session.assets().trains),
            (cash, 0.0)
        );
        let loss = if booked { worth } else { 0.0 };
        assert_eq!(before - misc(&session), loss, "version {version}");
        replays(&boot, &session);
    }
}
