//! The company's average speed, its miles of track and the territories it joins (#411),
//! over authored ground: a mine at one end of a line and a town that wants its ore at the
//! other.

mod ore;

use std::collections::BTreeMap;

use engine::rules::{Rules, Verdict};
use engine::session::{Outcome, ScenarioRules, Session, SessionOrder, RULES_VERSION};
use engine::territory::{Territories, Territory};
use ore::*;
use rt3_kit::events::kind::{self, Action, Measure, Period, TrackOwner, TrackPart, TrainClass};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join, Mode, Operand, Operation, Scenario,
    ScenarioEvent, Target, Territory as Filter, Tested, Trigger,
};

const GOLD: Verdict = Verdict::Won(kind::Medal::Gold);
const YEAR: u64 = TPM * 12;
/// What the mine makes in a year.
const ORE_MADE: f64 = 24.0;

/// Gold at a month's end where a measure is at least so much.
fn gold(version: u32, measure: Measure, operand: i32, territory: Filter) -> ScenarioRules {
    let list = |effects| EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects,
    };
    let win = Effect {
        kind: 0,
        action: Action::Win(kind::Medal::Gold),
        value: 1,
        operation: Operation::Flag,
        lasts: None,
        site: None,
        name: None,
    };
    let event = ScenarioEvent {
        id: 1,
        name: Vec::new(),
        text: Vec::new(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Dialog,
        trigger: Trigger::MonthEnd,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory,
        conditions: vec![Condition {
            kind: 0,
            measure,
            comparison: Comparison::AtLeast,
            operand: Operand::Value(operand),
            join: Join::And,
            places: [0, 0],
            cargo: None,
        }],
        effects: [list(vec![win]), list(vec![]), list(vec![]), list(vec![])],
    };
    ScenarioRules {
        version,
        rules: Rules::new(Scenario {
            events: vec![event],
            end_offset: 0,
        }),
        cities: BTreeMap::new(),
        territories: vec![1, 2, 3],
    }
}

fn speed_of(class: TrainClass, period: Period) -> Measure {
    Measure::CompanySpeed(class, period)
}

/// Three strips of land: the mine is in the first, the town in the second or the third.
/// The third has no border of its own and is drawn as `drawn_as`.
fn lands(borders: [usize; 2], drawn_as: i32) -> Territories {
    let (cols, rows) = (COLS - 1, ROWS - 1);
    let land = |col: usize| 1 + borders.iter().filter(|border| col >= **border).count() as u8;
    let cells = (0..rows * cols).map(|cell| land(cell % cols)).collect();
    let country = |id, drawn_as| Territory {
        id,
        name: format!("Land {id}"),
        restricted: false,
        price: 0,
        drawn_as,
    };
    let countries = vec![country(1, 1), country(2, 2), country(3, drawn_as)];
    Territories::new(countries, cells, cols).expect("whole rows")
}

fn boot(rules: ScenarioRules) -> Session {
    plain()
        .with_freight(opening(ORE_MADE))
        .and_then(|session| session.with_territories(lands([18, 40], 3)))
        .and_then(Session::with_trains)
        .and_then(|session| session.with_rules(rules))
        .expect("a map start")
}

/// The mean is of what the weeks' ends saw of each leg, weighed by loads and way. The
/// line is too short for the train's best speed. Of all years it is told once one is over.
#[test]
fn a_companys_speed_is_its_trains_by_what_they_hauled_and_counts_once_a_year_is_over() {
    let ever = Period::LifeToDate;
    let mut session = boot(gold(
        RULES_VERSION,
        speed_of(TrainClass::Freight, ever),
        3,
        Filter::None,
    ));
    railway(&mut session);
    train(&mut session, 2, &[MINE, TOWN]);
    // A leg at a time, by hand: the speeds at the weeks' ends since it left.
    let (mut hauled, mut sped) = (0.0, 0.0);
    let (mut left, mut mean, mut before) = (None, 0.0, 0.0);
    let mut calls = 0;
    while session.tick() < YEAR - 1 {
        session.step();
        let loads = session.hauled(None, ever).expect("counted");
        let one = session.trains()[0];
        let trip = one.trip.expect("it runs");
        if (session.tick() % TPM + 1) % (TPM / 4) == 1 {
            if let Some(left) = left {
                let minutes = |ticks: u64| ticks as f64 * 40_320.0 / TPM as f64;
                let (all, week) = (minutes(session.tick() - left), minutes(TPM / 4));
                let part = all.min(week);
                // The speed it had as the tick ended; at a stop it has none.
                let speed = trip.movement.speed * TPM as f64 / (0.003_83 * 40_320.0);
                mean = (mean * (all - part) + speed * part) / all;
            }
        }
        if loads > before {
            hauled += loads - before;
            sped += (loads - before) * mean;
        }
        if !trip.dwelling() && left.is_none() || trip.stops.len() != calls {
            (left, mean) = (Some(session.tick()), 0.0);
        }
        if trip.dwelling() {
            left = None;
        }
        (before, calls) = (loads, trip.stops.len());
    }
    let speed = |session: &Session, class, period| session.speed(class, period).expect("kept");
    let this_year = |session: &Session, class| speed(session, class, Period::YearToDate);
    let now = this_year(&session, TrainClass::Freight);
    assert!(now > 3.0 && now < 25.0, "{now}");
    assert!(
        (now - sped / hauled).abs() < 1.0,
        "{now} and {}",
        sped / hauled
    );
    assert_eq!(this_year(&session, TrainClass::All), now);
    assert_eq!(this_year(&session, TrainClass::Express), 0.0);
    // Nothing of all years yet, so no medal, though it is fast enough.
    assert_eq!(speed(&session, TrainClass::Freight, ever), 0.0);
    session.step();
    let first = speed(&session, TrainClass::Freight, ever);
    assert!(first > 3.0 && (first - now).abs() < 1.0, "{first}");
    assert_eq!(session.outcome(), Outcome::Pending);
    assert_eq!(this_year(&session, TrainClass::Freight), 0.0);
    session.step_ticks(TPM);
    assert!(matches!(session.outcome(), Outcome::Medal { .. }));
}

/// What has been run and seen is part of the state: a game taken up in the middle of a
/// leg goes on as the one that was never left.
#[test]
fn speeds_go_on_over_a_save_and_a_years_end_and_are_gone_after_a_reset() {
    let rules = || {
        gold(
            RULES_VERSION,
            speed_of(TrainClass::All, Period::LifeToDate),
            99,
            Filter::None,
        )
    };
    let mut session = boot(rules());
    railway(&mut session);
    train(&mut session, 2, &[MINE, TOWN]);
    session.step_ticks(YEAR + 17);
    let mut again =
        Session::replay(boot(rules()), session.orders(), session.tick()).expect("replayed");
    assert_eq!(again.state_digest(), session.state_digest());
    for game in [&mut session, &mut again] {
        game.step_ticks(YEAR);
    }
    assert_eq!(again.state_digest(), session.state_digest());
    let ever = |session: &Session| session.speed(TrainClass::All, Period::LifeToDate);
    assert!(ever(&session).expect("kept") > 0.0);
    session.reset();
    assert_eq!(ever(&session), Some(0.0));
    assert_eq!(session.state_digest(), boot(rules()).state_digest());
}

fn line(from: [f64; 2], to: [f64; 2]) -> SessionOrder {
    SessionOrder::BuildTrackPath(engine::track::BuildTrackPath {
        points: vec![from, to],
        joins: [None, None],
    })
}

/// Pieces of some 33 units, two to a mile, each in the territory of its middle.
#[test]
fn track_is_counted_by_pieces_in_all_and_by_territory() {
    let rules = gold(RULES_VERSION, Measure::CompanyTrackMiles, 15, Filter::None);
    let mut session = boot(rules);
    assert_eq!(session.track_pieces(None), 0);
    // The border is at 18 cells of 92 units, 1,656.
    order(&mut session, line([1_123.2, 1_500.0], [2_122.2, 1_500.0]));
    assert_eq!(session.track_pieces(None), 30);
    assert_eq!(
        [1, 2, 3].map(|land| session.track_pieces(Some(land))),
        [16, 14, 0]
    );
    session.step_ticks(TPM);
    assert!(
        matches!(session.outcome(), Outcome::Medal { .. }),
        "15 miles"
    );

    let judged = |measure, operand, land| {
        let mut session = boot(gold(RULES_VERSION, measure, operand, land));
        assert!(session.can_judge(GOLD), "{measure:?}");
        order(&mut session, line([1_123.2, 1_500.0], [2_122.2, 1_500.0]));
        session.step_ticks(TPM);
        session.outcome() != Outcome::Pending
    };
    assert!(!judged(Measure::CompanyTrackMiles, 16, Filter::None));
    let pieces = |owner, part| Measure::TrackPieces(owner, part);
    for owner in [TrackOwner::Game, TrackOwner::Company] {
        assert!(judged(pieces(owner, TrackPart::All), 30, Filter::None));
        assert!(!judged(pieces(owner, TrackPart::All), 31, Filter::None));
        assert!(!judged(pieces(owner, TrackPart::Double), 1, Filter::None));
    }
    for owner in [TrackOwner::Territory, TrackOwner::CompanyInTerritory] {
        let single = pieces(owner, TrackPart::Single);
        assert!(judged(single, 14, Filter::One(2)) && !judged(single, 15, Filter::One(2)));
        assert!(!judged(single, 1, Filter::One(3)));
    }
}

/// A territory counts by a station in it that another hangs together with, wherever that
/// is; one drawn as another counts as that one. Where companies share track the other station
/// lies in another territory, as in the original.
#[test]
fn a_territory_is_joined_by_a_station_that_another_hangs_together_with() {
    let count_of = |shares: bool, borders, drawn_as, line: bool| {
        let mut session = plain()
            .with_freight(opening(ORE_MADE))
            .and_then(|session| session.with_territories(lands(borders, drawn_as)))
            .and_then(|session| match shares {
                true => session.with_trains()?.with_shared_track(),
                false => Some(session),
            })
            .expect("a map start");
        assert_eq!(session.territories_connected(), Some(0));
        if line {
            railway(&mut session);
        } else {
            for at in [MINE_AT, TOWN_AT] {
                order(
                    &mut session,
                    SessionOrder::BuildTracksideStation {
                        at,
                        heading: 0.0,
                        size: Default::default(),
                    },
                );
            }
        }
        session.territories_connected().expect("it has territories")
    };
    let count = |borders, drawn_as, line| count_of(false, borders, drawn_as, line);
    assert_eq!(count([18, 40], 3, true), 2);
    assert_eq!(count([18, 40], 3, false), 0, "no track between them");
    assert_eq!(count([39, 40], 3, true), 1, "both in one");
    assert_eq!(count([18, 19], 3, true), 2, "the third");
    assert_eq!(count([18, 19], 1, true), 1, "drawn as the first");
    assert_eq!(count_of(true, [18, 40], 3, true), 2);
    assert_eq!(count_of(true, [39, 40], 3, true), 0, "both in one");
    assert_eq!(count_of(true, [18, 19], 1, true), 0, "drawn as the first");
    assert_eq!(plain().territories_connected(), None);
}

#[test]
fn a_game_of_the_version_before_does_not_judge_them() {
    let measures = [
        speed_of(TrainClass::All, Period::LifeToDate),
        Measure::CompanyTrackMiles,
        Measure::CompanyTerritoriesConnected,
        Measure::TrackPieces(TrackOwner::Company, TrackPart::All),
    ];
    for measure in measures {
        let game = |version| boot(gold(version, measure, 0, Filter::None));
        assert!(!game(8).can_judge(GOLD) && game(RULES_VERSION).can_judge(GOLD));
        assert_eq!(game(8).speed(TrainClass::All, Period::YearToDate), None);
    }
    // This track is never told: it has no bridge's pieces of its own.
    let bridges = Measure::TrackPieces(TrackOwner::Company, TrackPart::Bridge);
    assert!(!boot(gold(RULES_VERSION, bridges, 0, Filter::None)).can_judge(GOLD));
    // Trains that carry nothing have no speed.
    let bare = plain().with_rules(gold(RULES_VERSION, measures[0], 0, Filter::None));
    assert!(!bare.expect("a map start").can_judge(GOLD));
}
