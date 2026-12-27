//! A session judged by its map's own rules (#372): when each moment comes, a
//! medal for track alone, the loss, the digest, reset and replay, over authored
//! rules and flat ground.

use std::collections::BTreeMap;

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::prices::{LocomotivePrice, Prices};
use engine::rules::{Rules, Verdict};
use engine::session::{
    Medal, Outcome, Place, ScenarioDate, ScenarioRules, Session, SessionOrder, SessionRules,
    BUILT_STATION_BASE, RULES_VERSION,
};
use engine::track::{station_points, BuildTrackPath, Join, WorldPoint};
use engine::world::World;
use rt3_kit::events::kind::{self, Action, Measure, Owner};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory, Tested, Trigger,
};
use rt3_kit::terrain::HeightGrid;

const TPM: u64 = 8;
const A: WorldPoint = [1000.0, 1500.0];
const B: WorldPoint = [2400.0, 1500.0];

fn condition(measure: Measure, comparison: Comparison, operand: i32) -> Condition {
    Condition {
        kind: 0,
        measure,
        comparison,
        operand: Operand::Value(operand),
        join: Fold::And,
        places: [4, 9],
        cargo: None,
    }
}

fn event(
    id: usize,
    trigger: Trigger,
    conditions: Vec<Condition>,
    action: Action,
    operation: Operation,
) -> ScenarioEvent {
    let list = |effects| EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects,
    };
    ScenarioEvent {
        id,
        name: Vec::new(),
        text: Vec::new(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Dialog,
        trigger,
        mode: Mode::SinglePlayer,
        once: operation == Operation::Flag,
        companies: Tested::All,
        players: Tested::All,
        territory: Territory::All,
        conditions,
        effects: [
            list(vec![Effect {
                kind: 0,
                action,
                value: 1,
                operation,
                lasts: None,
                site: None,
                name: None,
            }]),
            list(Vec::new()),
            list(Vec::new()),
            list(Vec::new()),
        ],
    }
}

/// Book value counts what was built and the engine that runs; cash does not.
#[test]
fn book_value_and_cash_are_two_measures() {
    let judged = |measure, build: bool| {
        let rich = vec![condition(measure, Comparison::AtLeast, 900_000)];
        let engine = |name: &str, price| LocomotivePrice {
            name: name.to_string(),
            price,
            upkeep: 0.0,
        };
        let engines = vec![engine("Old", 10_000.0), engine("New", 30_000.0)];
        let mut prices = Prices::new(50_000.0, engines);
        prices.upkeep_per_year = 0.0;
        let mut session = plain()
            .with_prices(prices)
            .and_then(|session| session.with_rules(gold_at_a_weeks_end(rich, RULES_VERSION)))
            .expect("a map start");
        assert_eq!(session.assets().book_value(), 1_000_000.0);
        if build {
            for at in [A, B] {
                let order = SessionOrder::BuildTracksideStation {
                    at,
                    heading: 0.0,
                    size: Default::default(),
                };
                session.apply(order).expect("built");
            }
            let buy = |name: &str| SessionOrder::BuyTrain {
                locomotive: name.to_string(),
                cars: vec!["Boxcar".to_string()],
            };
            session.apply(buy("Old")).expect("bought");
            let worth = session.assets().book_value();
            assert_eq!(worth, 1_000_000.0, "money has become things");
            // The engine that is replaced goes from the books.
            session.apply(buy("New")).expect("bought");
            let assets = session.assets();
            assert_eq!((assets.trains, assets.stations), (30_000.0, 100_000.0));
            assert_eq!(assets.book_value(), 990_000.0);
        }
        session.step_ticks(TPM);
        session.outcome() != Outcome::Pending
    };
    assert!(judged(Measure::CompanyBookValue, true));
    assert!(!judged(Measure::CompanyCash, true));
    assert!(judged(Measure::CompanyCash, false));
}

/// A game keeps the facts of the version it was started with.
#[test]
fn an_older_game_does_not_learn_new_facts() {
    let game = |version| {
        let any = vec![condition(Measure::CompanyBookValue, Comparison::AtLeast, 0)];
        plain()
            .with_rules(gold_at_a_weeks_end(any, version))
            .expect("a map start")
    };
    let gold = Verdict::Won(kind::Medal::Gold);
    assert!(!game(1).can_judge(gold) && game(2).can_judge(gold));
    let mut old = game(1);
    old.step_ticks(TPM);
    assert_eq!(old.outcome(), Outcome::Pending);
    assert_eq!(old.rules_state().unanswered().count(), 1);
}

/// Gold for the conditions at any week's end, and nothing else.
fn gold_at_a_weeks_end(conditions: Vec<Condition>, version: u32) -> ScenarioRules {
    let gold = Action::Win(kind::Medal::Gold);
    ScenarioRules {
        version,
        rules: Rules::new(Scenario {
            events: vec![event(
                1,
                Trigger::WeekEnd,
                conditions,
                gold,
                Operation::Flag,
            )],
            end_offset: 0,
        }),
        ..rules()
    }
}

/// Gold for joining the cities by track before 1842, silver for having them
/// joined at the end of 1842, the loss as 1843 begins; and a count of each
/// moment in a variable of the game.
fn rules() -> ScenarioRules {
    let joined = || {
        condition(
            Measure::CityToCity { by_company: true },
            Comparison::Equal,
            1,
        )
    };
    let year = |comparison, year| condition(Measure::CurrentYear, comparison, year);
    let win = |medal| (Action::Win(medal), Operation::Flag);
    let mut events = Vec::new();
    for (number, trigger) in [
        (1, Trigger::WeekEnd),
        (2, Trigger::MonthEnd),
        (3, Trigger::YearEnd),
        (4, Trigger::YearBeginning),
    ] {
        events.push(event(
            10 + usize::from(number),
            trigger,
            vec![year(Comparison::AtLeast, 1)],
            Action::Variable(Owner::Game, number),
            Operation::Add,
        ));
    }
    let (gold, flag) = win(kind::Medal::Gold);
    events.push(event(
        1,
        Trigger::TrackOrStationPlaced,
        vec![joined(), year(Comparison::AtMost, 1841)],
        gold,
        flag,
    ));
    let (silver, flag) = win(kind::Medal::Silver);
    events.push(event(
        2,
        Trigger::YearEnd,
        vec![joined(), year(Comparison::Equal, 1842)],
        silver,
        flag,
    ));
    // Nobody can answer this one here.
    let (bronze, flag) = win(kind::Medal::Bronze);
    events.push(event(
        3,
        Trigger::YearEnd,
        vec![condition(Measure::PlayerNetWorth, Comparison::AtLeast, 0)],
        bronze,
        flag,
    ));
    events.push(event(
        4,
        Trigger::YearBeginning,
        vec![year(Comparison::AtLeast, 1843)],
        Action::Lose,
        Operation::Flag,
    ));
    ScenarioRules {
        version: RULES_VERSION,
        rules: Rules::new(Scenario {
            events,
            end_offset: 0,
        }),
        cities: BTreeMap::from([(4, "Boston".to_string()), (9, "Buffalo".to_string())]),
        territories: vec![1],
    }
}

fn plain() -> Session {
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 40,
            cols: 60,
            heights: vec![10.0; 2400],
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let place = |name: &str, at| Place {
        name: name.to_string(),
        at,
    };
    Session::from_map(
        world,
        1840,
        SessionRules {
            ticks_per_month: TPM as u32,
            months: 1_000,
            seed: 0,
            company: CompanyRules {
                initial_cash: 1_000_000.0,
                ..CompanyRules::default()
            },
            policy: CompetitorPolicy::default(),
        },
    )
    .unwrap()
    .with_places(vec![place("Boston", A), place("Buffalo", B)])
    .unwrap()
}

fn session() -> Session {
    plain().with_rules(rules()).expect("a map start")
}

fn stations(session: &mut Session) {
    for at in [A, B] {
        session
            .apply(SessionOrder::BuildStation { at, heading: 0.0 })
            .unwrap();
    }
}

fn track(session: &mut Session) {
    let [_, ahead] = station_points(A, 0.0);
    let [behind, _] = station_points(B, 0.0);
    let join = |station, point| {
        Some(Join::Station {
            station: BUILT_STATION_BASE + station,
            point,
        })
    };
    session
        .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![ahead, behind],
            joins: [join(0, 1), join(1, 0)],
        }))
        .unwrap();
}

fn at(year: u32, month: u8) -> ScenarioDate {
    ScenarioDate { year, month }
}

#[test]
fn track_between_the_cities_wins_without_a_train() {
    let mut session = session();
    session.step_ticks(TPM * 14 + 3);
    stations(&mut session);
    assert_eq!(session.outcome(), Outcome::Pending, "stations alone");
    let gold = Verdict::Won(kind::Medal::Gold);
    let holds = |session: &Session| -> Vec<Option<bool>> {
        session.standing(gold).iter().map(|s| s.holds).collect()
    };
    assert_eq!(holds(&session), [Some(false), Some(true)]);
    track(&mut session);
    assert_eq!(holds(&session), [Some(true), Some(true)]);
    // The track can still be taken back: the rules look at it as time goes on.
    assert_eq!(session.outcome(), Outcome::Pending);
    session.step();
    let won = Outcome::Medal {
        medal: Medal::Gold,
        date: at(1841, 3),
    };
    assert_eq!(session.outcome(), won);
    // It stands, whatever comes.
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    session.step_ticks(TPM * 40);
    assert_eq!(session.outcome(), won);
}

/// The order pair of #576: a line that joins the cities and is taken back in the same moment
/// wins nothing. In a game made before, it did.
#[test]
fn track_that_is_taken_back_at_once_wins_nothing() {
    let after = |version: u32| {
        let rules = ScenarioRules { version, ..rules() };
        let mut session = plain().with_rules(rules).expect("a map start");
        session.step_ticks(TPM * 14 + 3);
        stations(&mut session);
        track(&mut session);
        session.apply(SessionOrder::RemoveLastBuild).unwrap();
        session.step_ticks(TPM);
        let gold = session.standing(Verdict::Won(kind::Medal::Gold))[0].holds;
        assert_eq!(gold, Some(false), "nothing joins them");
        let again = Session::replay(
            plain()
                .with_rules(ScenarioRules {
                    version,
                    ..self::rules()
                })
                .unwrap(),
            session.orders(),
            session.tick(),
        );
        assert_eq!(again.unwrap().state_digest(), session.state_digest());
        session.outcome()
    };
    assert_eq!(after(RULES_VERSION), Outcome::Pending);
    let date = at(1841, 3);
    let medal = Medal::Gold;
    assert_eq!(after(9), Outcome::Medal { medal, date });
}

/// Track laid on the last day that counts wins on that day, though the rules look at it as
/// the next begins.
#[test]
fn track_counts_for_the_day_it_was_laid() {
    let on = |ticks: u64| {
        let mut session = session();
        // To the end of 1841, the last year of gold.
        session.step_ticks(TPM * 24 - 1);
        stations(&mut session);
        session.step_ticks(ticks);
        track(&mut session);
        session.step();
        session.outcome()
    };
    let (medal, date) = (Medal::Gold, at(1841, 12));
    assert_eq!(on(0), Outcome::Medal { medal, date });
    assert_eq!(on(1), Outcome::Pending);
}

#[test]
fn a_period_ends_by_its_own_date_and_the_next_begins() {
    // Joined too late for gold: silver comes as December 1842 ends, before
    // the loss of January 1843.
    let mut late = session();
    late.step_ticks(TPM * 24);
    assert_eq!(late.date(), Some(at(1842, 1)));
    stations(&mut late);
    track(&mut late);
    late.step_ticks(TPM * 12 - 1);
    assert_eq!(late.outcome(), Outcome::Pending);
    late.step();
    assert_eq!(
        late.outcome(),
        Outcome::Medal {
            medal: Medal::Silver,
            date: at(1842, 12),
        }
    );
    let mut never = session();
    never.step_ticks(TPM * 36 - 1);
    assert_eq!(never.outcome(), Outcome::Pending);
    never.step();
    assert_eq!(never.outcome(), Outcome::Lost { date: at(1843, 1) });
}

#[test]
fn a_month_has_four_weeks() {
    let mut session = session();
    session.step_ticks(TPM * 12);
    let text = session.rules_state().canonical();
    for line in [
        "variable 0 0 1 48",
        "variable 0 0 2 12",
        "variable 0 0 3 1",
        "variable 0 0 4 1",
        // The bronze's net worth.
        "unanswered 3",
    ] {
        assert!(text.lines().any(|l| l == line), "{line}");
    }
}

#[test]
fn what_cannot_be_answered_is_known_beforehand() {
    let session = session();
    assert!(session.can_judge(Verdict::Won(kind::Medal::Gold)));
    assert!(session.can_judge(Verdict::Won(kind::Medal::Silver)));
    assert!(!session.can_judge(Verdict::Won(kind::Medal::Bronze)));
    assert!(session.can_judge(Verdict::Lost));
    assert!(!plain().can_judge(Verdict::Lost), "it has no rules");
}

#[test]
fn the_rules_are_in_the_digest_and_replay_and_reset() {
    let start = session();
    assert_ne!(start.state_digest(), plain().state_digest());
    let mut live = start.clone();
    live.step_ticks(TPM * 5 + 1);
    stations(&mut live);
    live.step_ticks(TPM * 3);
    track(&mut live);
    live.step_ticks(TPM * 2);
    let replayed = Session::replay(start.clone(), live.orders(), live.tick()).expect("replays");
    assert_eq!(replayed.state_digest(), live.state_digest());
    assert_eq!(replayed.outcome(), live.outcome());
    live.reset();
    assert_eq!(live.state_digest(), start.state_digest());
    // An objective and rules exclude each other, and both come first.
    assert!(replayed.with_rules(rules()).is_none());
}
