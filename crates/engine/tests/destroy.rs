//! What an event destroys (#585, #588, `docs/evidence/event-property-v1.md`): of the player's
//! company, of another one, and of everybody, in one of two lands or everywhere.

mod beside;
mod old_line;
mod ore;

use beside::*;
use engine::effects::EVENTS_VERSION;
use engine::freight::Freight;
use engine::rivals::Rivals;
use engine::session::Session;
use engine::standing::{Line as Track, Railway, Railways, Train};
use engine::track::WorldPoint;
use old_line::*;
use ore::*;
use rt3_kit::companies::Line;
use rt3_kit::events::kind::{Action, Belongings, Measure};
use rt3_kit::events::scenario::{Comparison, ScenarioEvent, Territory as Filter, Trigger};
use rt3_kit::money::Bars;

const OWN: u32 = 3;
const EAST: u32 = 2;
/// The other company's line lies so far south of the player's.
const SOUTH: f64 = 600.0;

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
    // *Always* would ask for each company in turn.
    let mut asked = vec![asks(Measure::CurrentYear, Comparison::Equal, 1_840)];
    asked.extend(company.map(|id| asks(Measure::CompanyId, Comparison::Equal, id as i32)));
    asked.extend(land.map(|_| asks(Measure::ForceTerritories, Comparison::Equal, 1)));
    let mut event = event(1, trigger, asked, vec![effect(Action::Destroy(what), 1)]);
    event.territory = land.map_or(Filter::None, Filter::One);
    event
}

fn shifted(railway: Railway) -> Railway {
    let down = |[x, z]: WorldPoint| [x, z + SOUTH];
    let lines = railway.lines.iter().take(1).map(|line| {
        let pieces = (0..PIECES).map(|n| {
            engine::standing::Piece::of(
                carrier(WEST + LONG * n as f64),
                engine::standing::Layout::Single,
                false,
            )
        });
        let points: Vec<WorldPoint> = line.points().iter().copied().map(down).collect();
        let heights = vec![14.5; points.len()];
        Track::new(points, heights, pieces.collect(), [None, None]).expect("a line")
    });
    let lines = lines.collect();
    let buildings = railway.buildings.iter().cloned().map(|mut one| {
        one.at = down(one.at);
        one.on = one.on.map(|(line, at)| (line, down(at)));
        one.slot += 10;
        one
    });
    Railway {
        company: OTHERS,
        buildings: buildings.collect(),
        lines,
        ..railway
    }
}

/// Two companies with a line each, the northern one the player's.
fn two(trains: [Vec<Train>; 2], version: u32, events: Vec<ScenarioEvent>) -> Session {
    let [own, theirs] = trains;
    let own = Railway {
        company: OWN,
        trains: own,
        ..old_line()
    };
    let theirs = Railway {
        trains: theirs,
        ..shifted(old_line())
    };
    let railways = Railways {
        own: Some(own),
        others: vec![theirs],
        ..Railways::default()
    };
    let rivals = Rivals::new(others(200_000.0)).expect("one is there");
    begun_with((100_000, Bars::default()), Some(rivals), railways, events)
        .with_events_of(version)
        .expect("before any order")
}

fn game_of(events: Vec<ScenarioEvent>) -> Session {
    let one = || vec![train_to_town(None)];
    two([one(), one()], EVENTS_VERSION, events)
}

/// The books of the player's company and the other's, a line of them.
fn lines(session: &Session, line: Line) -> [f64; 2] {
    let own = session.books().expect("books");
    [own, only(session).books].map(|books| books.line(line, 0).unwrap())
}

fn pieces(session: &Session) -> [usize; 2] {
    let theirs = session.others()[0].count().pieces;
    [session.standing_count(None).pieces, theirs]
}

fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

#[test]
fn the_players_own_goes_in_one_land_and_is_written_off() {
    let boot = game_of(vec![quake(Belongings::Track, Some(OWN), Some(EAST))]);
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
    let mut session = game_of(vec![quake(Belongings::All, None, Some(EAST))]);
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
    for land in [1, EAST] {
        assert_eq!(left(EVENTS_VERSION, land), 0, "{land}");
    }
    assert_eq!((left(1, 1), left(1, EAST)), (1, 0));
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
