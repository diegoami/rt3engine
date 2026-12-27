//! What a train takes on, carries and is paid for (#381), over authored
//! ground: a mine at one end of a line and a town that wants its ore at the
//! other.

mod ore;

use std::collections::BTreeMap;

use engine::carriage::FREIGHT_VERSION;
use engine::rules::{Rules, Verdict};
use engine::session::{
    Outcome, ScenarioRules, Session, SessionOrder, COMMUNITY_VERSION, RULES_VERSION,
};
use ore::*;
use rt3_kit::events::kind::{self, Action, Haul, Measure, Period};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory, Tested, Trigger,
};

/// A train of `cars` cars from the mine to the town and back, for ever.
fn running(mines: f64, cars: usize) -> Session {
    let mut session = plain().with_freight(opening(mines)).expect("freight");
    railway(&mut session);
    train(&mut session, cars, &[MINE, TOWN, MINE]);
    session
}

fn aboard(session: &Session) -> f64 {
    session.aboard().iter().map(|line| line.loads).sum()
}

fn ore_at(session: &Session, station: usize) -> f64 {
    let freight = session.freight().expect("freight");
    let cells = freight.stop_cells(station);
    cells.iter().map(|&cell| freight.stock(cell, ORE)).sum()
}

/// Steps until the trip count grows, at most ten years.
fn next_trip(session: &mut Session) {
    let trips = session.player().trips;
    for _ in 0..TPM * 120 {
        session.step();
        if session.player().trips > trips {
            return;
        }
    }
    panic!("no trip in ten years");
}

#[test]
fn loading_takes_goods_from_one_place_and_arriving_leaves_them_at_the_other() {
    let mut session = plain().with_freight(opening(12.0)).expect("freight");
    railway(&mut session);
    let before = [MINE, TOWN].map(|station| ore_at(&session, station));
    assert!(before[0] > 1.0, "the mine has ore: {before:?}");
    train(&mut session, 2, &[MINE, TOWN, MINE]);
    // Loaded at once, in the same quarter of a day.
    let loads = aboard(&session);
    assert!(loads > 0.9, "{loads}");
    let left = before[0] - ore_at(&session, MINE);
    assert!((left - loads).abs() < 1e-5, "{left} left and {loads} came");
    let taken = session.freight().unwrap().flow(ORE).used;

    // On arrival what was aboard is in the town's cell.
    let mut carried = loads;
    let mut town = 0.0;
    for _ in 0..TPM * 24 {
        carried = aboard(&session);
        town = ore_at(&session, TOWN);
        session.step();
        if aboard(&session) == 0.0 {
            break;
        }
    }
    let came = ore_at(&session, TOWN) - town;
    // A quarter-day or two of the model may have run beside it.
    assert!((came - carried).abs() < 0.3, "{came} of {carried} came");
    assert!(session.hauled(Some(b"ore"), Period::LifeToDate) == Some(f64::from(carried as f32)));
    assert!(taken > 0.0);
}

#[test]
fn a_part_of_a_load_counts_as_a_part() {
    // A poor mine: a car leaves with what there is.
    let mut session = running(1.5, 4);
    let mut carried = 0.0;
    let mut before = 0.0;
    for _ in 0..TPM * 60 {
        session.step();
        let now = aboard(&session);
        if now == 0.0 {
            carried += before;
        }
        before = now;
    }
    let hauled = session.hauled(Some(b"Ore"), Period::LifeToDate).unwrap();
    assert!(
        hauled > 1.0 && (hauled - carried).abs() < 1e-4,
        "{hauled} and {carried}"
    );
    assert!((hauled - hauled.round()).abs() > 1e-3, "{hauled}");
}

#[test]
fn all_ore_is_somewhere() {
    let mut session = running(12.0, 4);
    session.step_ticks(TPM * 60 + 3);
    let freight = session.freight().unwrap();
    let flow = freight.flow(ORE);
    let cells = freight.map().ground.cells();
    let stock: f64 = (0..cells).map(|cell| freight.stock(cell, ORE)).sum();
    drop(freight);
    // What a train takes counts as used and what it brings as made, so the
    // loads hauled are in both, and what is aboard only in the first.
    let left = flow.made - flow.used - flow.wasted;
    assert!((stock - left).abs() < 2e-3, "{stock} and {left}");
    assert!(session.hauled(None, Period::LifeToDate).unwrap() > 20.0);
}

#[test]
fn a_delivery_is_paid_once_also_when_the_game_is_saved_on_the_way() {
    let mut session = running(12.0, 3);
    session.step_ticks(40);
    assert!(aboard(&session) > 0.0, "under way");
    let boot = || plain().with_freight(opening(12.0)).unwrap();
    let digest = session.state_digest();
    let mut resumed = Session::replay(boot(), session.orders(), session.tick()).expect("replayed");
    assert_eq!(resumed.state_digest(), digest);
    assert_eq!(resumed.aboard(), session.aboard());
    for game in [&mut session, &mut resumed] {
        next_trip(game);
        next_trip(game);
    }
    assert_eq!(resumed.state_digest(), session.state_digest());
    // Every dollar of revenue is in a receipt, and in the cash.
    let receipts = session.trip_receipts();
    let paid: f64 = receipts.iter().map(|trip| trip.fare).sum();
    assert_eq!(receipts.len(), 2);
    assert!(paid > 50_000.0, "{paid}");
    // The arrivals bring the same, and are told again as the game is worked out again.
    let (all, arrivals) = session.arrivals_after(0);
    assert_eq!(all, arrivals.len() as u64);
    let brought: f64 = arrivals.iter().map(|one| one.dollars).sum();
    assert!((brought - paid).abs() < 1e-6, "{arrivals:?}");
    assert!(arrivals.is_sorted_by_key(|one| one.tick));
    assert_eq!(resumed.arrivals_after(0), session.arrivals_after(0));
    assert_eq!(
        session.arrivals_after(all - 1).1,
        &arrivals[arrivals.len() - 1..]
    );
    assert!(session.arrivals_after(all).1.is_empty());
    let company = session.player();
    // The third trip has begun and has brought nothing yet.
    assert!((company.revenue - paid).abs() < 1e-6);
    assert!((company.cash - 1_000_000.0 - company.revenue + company.costs).abs() < 1e-6);
    for trip in receipts {
        let goods: f64 = trip.cargo.iter().map(|line| line.dollars).sum();
        assert_eq!(goods, trip.fare);
        assert!((trip.cash_after - trip.cash_before - trip.net()).abs() < 1e-6);
        // Back from the town there is nothing the mine pays more for.
        assert_eq!(trip.cargo.len(), 1);
        assert_eq!(trip.cargo[0].cargo, "Ore");
    }
}

#[test]
fn nothing_is_paid_for_an_empty_trip_or_one_to_a_cheaper_place() {
    // No ore is made, so there is nothing to carry.
    let mut empty = running(0.0, 4);
    next_trip(&mut empty);
    assert_eq!(empty.player().revenue, 0.0);
    assert!(empty.trip_receipts()[0].cargo.is_empty());
    assert!(empty.trip_receipts()[0].net() < 0.0, "it costs to run");

    // Away from where ore is dear a train takes none, though there is some.
    let mut session = plain().with_freight(opening(12.0)).unwrap();
    railway(&mut session);
    let town = session.freight().unwrap().stop_cell(TOWN).unwrap();
    session.freight().unwrap().add_stock(town, ORE, 5.0);
    train(&mut session, 4, &[TOWN, MINE]);
    assert_eq!(session.aboard(), []);
    next_trip(&mut session);
    assert_eq!(session.player().revenue, 0.0);
    assert_eq!(session.hauled(None, Period::LifeToDate), Some(0.0));
}

#[test]
fn a_load_earns_the_difference_of_the_prices_and_loses_with_time() {
    let mut session = plain().with_freight(opening(24.0)).unwrap();
    railway(&mut session);
    let price = |session: &Session, id| {
        let freight = session.freight().unwrap();
        f64::from(freight.stop_price(id, ORE).unwrap())
    };
    let gap = price(&session, TOWN) - price(&session, MINE);
    train(&mut session, 1, &[MINE, TOWN]);
    let [line] = &session.aboard()[..] else {
        panic!("one cargo");
    };
    // The easy game pays 1.37. Both places are in their first year, which adds
    // 15 % in a town, here the mine's, and half as much in open country.
    let terms = line.dollars / line.loads / gap;
    assert!((terms - 1.37 * 1.15 * 1.075).abs() < 0.001, "{terms}");
    let promised = line.dollars;
    next_trip(&mut session);
    let paid = session.trip_receipts()[0].fare;
    // 0.03 % a day of what it was, over some days.
    assert!(
        paid < promised && paid > promised * 0.95,
        "{paid} of {promised}"
    );
}

#[test]
fn a_train_runs_at_its_locomotives_speed_and_an_unknown_one_as_before() {
    let mut session = running(12.0, 1);
    session.step_ticks(TPM);
    let quick = session.player_train().as_ref().unwrap().movement.cruise;
    // 20 mph × 40,320 minutes × 0.00383 units, over the ticks of a month.
    assert!((quick - 110.304).abs() < 1e-9, "{quick}");
    let buy = SessionOrder::BuyTrain {
        locomotive: "Unheard of".to_string(),
        cars: vec!["Boxcar".to_string()],
    };
    order(&mut session, buy);
    let assign = SessionOrder::AssignSchedule {
        train: 2,
        stops: vec![MINE, TOWN],
        dwell_ticks: 5,
    };
    order(&mut session, assign);
    let cruise = session.player_train().as_ref().unwrap().movement.cruise;
    assert_eq!(cruise, engine::movement::MAX_SPEED);
}

#[test]
fn a_view_that_asks_for_prices_changes_nothing() {
    let run = |watched: bool| {
        let mut session = running(12.0, 3);
        for tick in 0..TPM * 15 {
            session.step();
            if watched && tick % 3 == 0 {
                assert!(!session.goods(MINE).is_empty());
            }
        }
        session.state_digest()
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn a_build_sets_the_goods_aside_and_undoing_it_brings_them_back() {
    let mut session = running(12.0, 3);
    session.step_ticks(20);
    let (before, cash) = (session.aboard(), session.player().cash);
    assert!(!before.is_empty());
    let path = branch(&session);
    order(&mut session, SessionOrder::BuildTrackPath(path));
    assert_eq!(session.aboard(), []);
    session.step_ticks(3);
    assert_eq!(session.player().revenue, 0.0, "nobody is paid for them");
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.aboard(), before);
    assert_eq!(session.player().cash, cash);
}

#[test]
fn a_new_start_is_the_same_start() {
    let mut session = running(12.0, 3);
    session.step_ticks(TPM * 30);
    let (orders, tick, digest) = (
        session.orders().to_vec(),
        session.tick(),
        session.state_digest(),
    );
    session.reset();
    assert_eq!(
        session.state_digest(),
        plain().with_freight(opening(12.0)).unwrap().state_digest()
    );
    let again = Session::replay(session, &orders, tick).expect("replayed");
    assert_eq!(again.state_digest(), digest);
}

#[test]
fn a_game_with_freight_is_another_game_and_starts_as_one() {
    assert_eq!(FREIGHT_VERSION, 5);
    let with = plain().with_freight(opening(12.0)).unwrap();
    assert!(with.has_freight() && !plain().has_freight());
    assert_ne!(with.state_digest(), plain().state_digest());
    let mut late = plain();
    late.step();
    assert!(late.with_freight(opening(12.0)).is_none());
    assert_eq!(plain().hauled(None, Period::LifeToDate), None);
}

/// Gold at any week's end with so many loads of ore hauled.
fn asks_for(loads: i32, cargo: Option<&str>, version: u32) -> ScenarioRules {
    let measure = match cargo {
        Some(_) => Measure::CargoLoads(Haul::Company, Period::LifeToDate, 1),
        None => Measure::Loads(Haul::Game, Period::LifeToDate),
    };
    let none = || EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects: Vec::new(),
    };
    let gold = EffectList {
        effects: vec![Effect {
            kind: 0,
            action: Action::Win(kind::Medal::Gold),
            value: 1,
            operation: Operation::Flag,
            lasts: None,
            site: None,
            name: None,
        }],
        ..none()
    };
    let event = ScenarioEvent {
        id: 1,
        name: Vec::new(),
        text: Vec::new(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Dialog,
        trigger: Trigger::WeekEnd,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Territory::All,
        conditions: vec![Condition {
            kind: 0,
            measure,
            comparison: Comparison::AtLeast,
            operand: Operand::Value(loads),
            join: Fold::And,
            places: [0, 0],
            cargo: cargo.map(|name| name.as_bytes().to_vec()),
        }],
        effects: [gold, none(), none(), none()],
    };
    ScenarioRules {
        version,
        rules: Rules::new(Scenario {
            events: vec![event],
            end_offset: 0,
        }),
        cities: BTreeMap::new(),
        territories: vec![1],
    }
}

const GOLD: Verdict = Verdict::Won(kind::Medal::Gold);

#[test]
fn a_medal_for_50_loads_is_not_given_for_49() {
    let ruled = |cargo| {
        let mut session = plain()
            .with_freight(opening(24.0))
            .and_then(|session| session.with_rules(asks_for(50, cargo, RULES_VERSION)))
            .unwrap();
        assert!(session.can_judge(GOLD));
        railway(&mut session);
        train(&mut session, 1, &[MINE, TOWN, MINE]);
        session
    };
    for cargo in [Some("Ore"), None] {
        let mut session = ruled(cargo);
        let hauled = |session: &Session| session.hauled(Some(b"Ore"), Period::LifeToDate).unwrap();
        let mut most = 0.0;
        while session.outcome() == Outcome::Pending {
            most = hauled(&session);
            session.step();
            assert!(session.month() < 1_900, "{most} loads in all this time");
        }
        // One car brings a load at most, so 49 stood for a week and more.
        assert!(hauled(&session) >= 50.0 && most >= 50.0, "{most}");
        let one = session.standing(GOLD);
        assert_eq!(one[0].value, Some(hauled(&session) as i64));
        let years = |period| session.hauled(None, period).unwrap();
        assert!(years(Period::YearToDate) < 20.0, "only this year's");
        assert_eq!(years(Period::LifeToDate), hauled(&session));
    }
    // One load short is no medal, at every week's end until it comes.
    let mut session = ruled(Some("Ore"));
    let mut ends_at_49 = 0;
    while session.outcome() == Outcome::Pending {
        session.step();
        let loads = session.hauled(Some(b"Ore"), Period::LifeToDate).unwrap();
        if loads as i64 == 49 && session.tick().is_multiple_of(TPM / 4) {
            assert_eq!(session.outcome(), Outcome::Pending);
            ends_at_49 += 1;
        }
    }
    assert!(ends_at_49 > 0);
}

#[test]
fn an_older_game_and_a_cargo_that_is_not_carried_are_not_judged() {
    let judged = |cargo, version| {
        let session = plain().with_freight(opening(12.0)).unwrap();
        let session = session.with_rules(asks_for(0, cargo, version)).unwrap();
        session.can_judge(GOLD)
    };
    assert!(judged(Some("Ore"), RULES_VERSION) && judged(None, RULES_VERSION));
    assert!(!judged(Some("Ore"), 2) && !judged(None, 2));
    assert!(!judged(Some("Mail"), RULES_VERSION));
    // Without freight nothing is counted.
    let fares = plain()
        .with_rules(asks_for(0, None, RULES_VERSION))
        .unwrap();
    assert!(!fares.can_judge(GOLD));
}

/// A game of the version before several trains (#383): a purchase replaces the
/// train, a build clears its route and an undo brings that back. The digests are
/// that version's own.
#[test]
fn a_game_with_one_train_replays_to_its_digests() {
    let mut session = running(12.0, 3);
    session.step_ticks(40);
    let spur = branch(&session);
    order(&mut session, SessionOrder::BuildTrackPath(spur));
    assert!(session.player_route().is_none(), "a build clears the route");
    session.step_ticks(3);
    order(&mut session, SessionOrder::RemoveLastBuild);
    session.step_ticks(TPM * 14);
    assert_eq!(
        digest(&session),
        "0dbb798b0109d44e2b0c2189071ea5e8cb4c6764b1ed0fc85de9e4a1234afa6a"
    );
    train(&mut session, 4, &[MINE, TOWN]);
    assert_eq!(session.player_train_id(), 2);
    session.step_ticks(TPM * 20);
    assert_eq!(
        digest(&session),
        "166d8e9f1f15d970bd9652257f8f4c930dbdfc1aefcb514cbf93eb517deae022"
    );
}

fn digest(session: &Session) -> String {
    let bytes = session.state_digest();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A train waits at the mine with half a load. Then the two stations change
/// places, so that the train takes on the rest where ore is dear, for where it is cheap.
/// What the car was worth before and after that, and the game.
fn topped_up_for_a_loss(community: Option<u32>) -> (f64, f64, Session) {
    let mut session = plain().with_freight(opening(6.0)).expect("freight");
    if let Some(version) = community {
        session = session.with_community(version).expect("before any order");
    }
    railway(&mut session);
    let there = ore_at(&session, MINE) as f32;
    (session.freight().unwrap()).take(MINE, TOWN, ORE, there - 0.501);
    train(&mut session, 1, &[MINE, TOWN]);
    let first = session.aboard()[0].clone();
    assert!(first.loads < 0.6, "there is room: {}", first.loads);
    {
        let mut freight = session.freight().unwrap();
        for id in [MINE, TOWN] {
            freight.close_stop(id);
        }
        for (id, at) in [(MINE, TOWN_AT), (TOWN, MINE_AT)] {
            freight
                .open_stop(id, at[0] / 92.0, at[1] / 92.0)
                .expect("on the map");
        }
        let dear = freight.stop_cell(MINE).unwrap();
        freight.add_stock(dear, ORE, 5.0);
    }
    loop {
        session.step();
        let now = session.aboard()[0].clone();
        if now.loads > first.loads {
            return (first.dollars, now.dollars, session);
        }
        assert!(session.tick() < TPM, "nothing was taken on");
    }
}

#[test]
fn by_the_rules_of_1_06_a_top_up_can_cost_what_the_car_was_worth() {
    let (before, after, mut session) = topped_up_for_a_loss(None);
    assert!(after > before * 0.99, "1.05 leaves it: {before}, {after}");
    next_trip(&mut session);
    assert!(session.trip_receipts()[0].fare > 0.0);

    for version in 1..=COMMUNITY_VERSION {
        let (before, after, mut session) = topped_up_for_a_loss(Some(version));
        assert!(before > 0.0 && after < 0.0, "{before}, {after}");
        // What is lost is taken from the company, once.
        next_trip(&mut session);
        let receipt = session.trip_receipts()[0].clone();
        assert!(receipt.fare < 0.0 && receipt.fare >= after, "{receipt:?}");
        assert_eq!(session.player().revenue, receipt.fare);
    }
}

#[test]
fn a_game_by_the_rules_of_1_06_is_another_game_from_the_start() {
    assert_eq!(COMMUNITY_VERSION, 5);
    let with = || plain().with_freight(opening(12.0)).unwrap();
    assert_eq!(with().community(), None);
    let mut digests = vec![with().state_digest()];
    for version in 1..=COMMUNITY_VERSION {
        let game = with().with_community(version).unwrap();
        assert_eq!(game.community(), Some(version));
        assert!(!digests.contains(&game.state_digest()), "{version}");
        digests.push(game.state_digest());
    }
    for unknown in [0, COMMUNITY_VERSION + 1] {
        assert!(with().with_community(unknown).is_none());
    }
    assert!(
        plain().with_community(1).is_none(),
        "no freight, no such rules"
    );
    let mut late = with();
    late.step();
    assert!(late.with_community(1).is_none());
}

/// A new start keeps the rules, and comes to the same day by day.
#[test]
fn a_game_by_the_rules_of_1_06_replays_to_its_digests() {
    let start = || {
        let session = plain().with_freight(opening(12.0)).unwrap();
        session.with_community(COMMUNITY_VERSION).unwrap()
    };
    let mut session = start();
    railway(&mut session);
    train(&mut session, 4, &[MINE, TOWN, MINE]);
    session.step_ticks(TPM * 30);
    let again = Session::replay(start(), session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_digest(), session.state_digest());
    assert_eq!(again.community(), Some(COMMUNITY_VERSION));
}
