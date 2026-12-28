//! The original's prices of track and the locomotives of the date (#394), with
//! authored types, trees and events: what is on sale and when, what an event does
//! to it, what track costs over level ground, a slope, trees and water, and that
//! what is shown is paid, counted and given back.

mod ore;

use engine::bridge::PIECE;
use engine::market::{sensible, Effects, Market, Model};
use engine::prices::{LocomotivePrice, Prices};
use engine::route::find_route;
use engine::rules::{Change, Rules, Subject};
use engine::session::{
    BuyRefusal, Refusal, ReplaceRefusal, ScenarioRules, Session, SessionOrder, SessionRules,
};
use engine::track::{
    path_length, BuildTrackPath, Join, OpenWater, Refusal as Track, WorldPoint, TERRAIN_CELL_UNITS,
};
use engine::world::World;
use ore::*;
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory, Tested, Trigger,
};
use rt3_kit::terrain::HeightGrid;
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;

fn model(name: &str, years: [u32; 2], power: Power, price: f64) -> Model {
    Model {
        name: name.to_string(),
        title: format!("{name} 2-2-0"),
        id: format!("{name}L"),
        years,
        power,
        top_speed: 25.0,
        price,
        upkeep: 5_000.0,
        allowed: true,
        in_region: true,
    }
}

/// An early and a later steam engine, one the map does not allow, one of another
/// region that it does not either, a diesel and an electric one.
fn models() -> Vec<Model> {
    let mut barred = model("Barred", [1835, 1900], Power::Steam, 15_000.0);
    barred.allowed = false;
    let mut foreign = model("Foreign", [1836, 1900], Power::Steam, 16_000.0);
    (foreign.allowed, foreign.in_region) = (false, false);
    vec![
        model("Early", [1829, 1841], Power::Steam, 10_000.0),
        model("Later", [1841, 1873], Power::Steam, 30_000.0),
        barred,
        foreign,
        model("Diesel", [1845, 1900], Power::Diesel, 80_000.0),
        model("Wire", [1830, 1900], Power::Electric, 90_000.0),
    ]
}

fn market(cells: usize, cols: usize) -> Market {
    Market {
        models: models(),
        any_time: false,
        trees: Trees {
            counts: vec![0; cells],
            cols,
        },
    }
}

fn change(action: Action, value: i32, name: Option<&str>) -> Change {
    Change {
        action,
        value,
        operation: Operation::Flag,
        lasts: None,
        name: name.map(|name| name.as_bytes().to_vec()),
        subject: Subject::default(),
    }
}

fn after(changes: &[Change]) -> Effects {
    let mut effects = Effects::default();
    changes.iter().for_each(|change| effects.take(change));
    effects
}

fn names(year: u32, month: u8, effects: &Effects) -> Vec<String> {
    let offers = market(1, 1).on_sale(year, month, effects);
    offers.into_iter().map(|offer| offer.name).collect()
}

#[test]
fn a_locomotive_is_sold_from_june_of_its_first_year_to_the_end_of_its_last() {
    let none = Effects::default();
    assert_eq!(names(1840, 12, &none), ["Early"]);
    assert_eq!(names(1841, 5, &none), ["Early"]);
    // The newest is first.
    assert_eq!(names(1841, 6, &none), ["Later", "Early"]);
    assert_eq!(names(1842, 1, &none), ["Later"]);
    assert_eq!(names(1873, 12, &none), ["Diesel", "Later"]);
    assert_eq!(names(1874, 1, &none), ["Diesel"]);
    // Before 1830 it is 1830.
    assert_eq!(names(1829, 1, &none), ["Early"]);
    // Where there is none, the nearest that is not electric: 1901 is 56 years
    // from the diesel's first, and all are over.
    assert_eq!(names(1901, 1, &none), ["Diesel"]);
    assert_eq!(names(9_000, 1, &none), ["Diesel"]);
    let anything = Market {
        any_time: true,
        ..market(1, 1)
    };
    assert_eq!(anything.on_sale(1840, 1, &none).len(), 5, "but the wire");
}

#[test]
fn an_event_puts_a_locomotive_on_sale_or_takes_it_off() {
    let one = Action::LocomotiveAvailable(3);
    // By its own name in either case, whatever the map and the year.
    let given = after(&[change(one, 1, Some("barredl"))]);
    assert_eq!(names(1833, 1, &given), ["Barred", "Early"]);
    assert_eq!(names(1950, 1, &given), ["Barred"]);
    let taken = after(&[change(one, 0, Some("EarlyL"))]);
    assert_eq!(names(1841, 6, &taken), ["Later"]);
    // All of a kind of power: only by the years, and only of the map's region.
    let steam = Action::Modifier("steam-available");
    let all = after(&[change(steam, 1, None)]);
    assert_eq!(names(1840, 1, &all), ["Barred", "Early"]);
    let none = after(&[change(steam, 0, None)]);
    assert_eq!(names(1850, 1, &none), ["Diesel"]);
    // One that lasts for a time only is not applied.
    let mut short = change(one, 1, Some("BarredL"));
    short.lasts = Some((1, 0));
    assert_eq!(after(&[short]), Effects::default());
}

#[test]
fn prices_change_by_percent_for_the_game_and_the_company() {
    let mut dearer = change(Action::Modifier("engine-cost"), 25, None);
    dearer.operation = Operation::Add;
    let mut own = dearer.clone();
    own.action = Action::LocomotiveCost(1);
    (own.value, own.name) = (-50, Some(b"LaterL".to_vec()));
    own.subject.company = Some(engine::rules::Party { id: 1, human: true });
    let effects = after(&[dearer.clone(), dearer, own]);
    let offers = market(1, 1).on_sale(1841, 6, &effects);
    let prices: Vec<f64> = offers.iter().map(|offer| offer.price).collect();
    // 30,000 × 1.5 × 0.5 and 10,000 × 1.5.
    assert_eq!(prices, [22_500.0, 15_000.0]);
}

#[test]
fn the_first_offer_is_the_cheapest_to_own_that_can_be_paid() {
    let mut offers = market(1, 1).on_sale(1841, 6, &Effects::default());
    // Speed is worth nothing where no train reaches it.
    offers[0].top_speed = 60.0;
    offers[1].upkeep = 6_100.0;
    let name = |cash| sensible(&offers, cash).map(|offer| offer.name.as_str());
    assert_eq!(name(1e6), Some("Later"));
    assert_eq!(name(20_000.0), Some("Early"));
    assert_eq!(name(0.0), Some("Early"), "the cheapest, to save for");
    assert!(sensible(&[], 1e6).is_none());
}

fn prices() -> Prices {
    let engine = |model: Model| LocomotivePrice {
        name: model.name,
        price: model.price,
        upkeep: model.upkeep,
    };
    Prices::new(50_000.0, models().into_iter().map(engine).collect())
}

fn game(costs: bool) -> Session {
    let session = plain();
    let session = if costs {
        session.with_prices(prices()).expect("prices")
    } else {
        session
    };
    session
        .with_freight(opening(48.0))
        .and_then(|session| session.with_trains())
        .and_then(|session| session.with_market(market(ROWS * COLS, COLS)))
        .expect("a game with a market")
}

fn buy(name: &str) -> SessionOrder {
    SessionOrder::BuyTrain {
        locomotive: name.to_string(),
        cars: vec!["Boxcar".to_string()],
    }
}

#[test]
fn only_what_is_on_sale_is_sold_and_a_train_outlives_its_type() {
    for costs in [true, false] {
        let boot = game(costs);
        let mut session = boot.clone();
        railway(&mut session);
        let before = session.state_digest();
        for (name, reason) in [
            ("Later", BuyRefusal::NotOnSale),
            ("Barred", BuyRefusal::NotOnSale),
            ("Unheard of", BuyRefusal::NotOnSale),
            ("Wire", BuyRefusal::NoElectricTrack),
        ] {
            assert_eq!(session.apply(buy(name)), Err(Refusal::Buy(reason)));
        }
        assert_eq!(session.state_digest(), before, "a refusal changes nothing");
        let cash = session.player().cash;
        order(&mut session, buy("Early"));
        let paid = if costs { 10_000.0 } else { 0.0 };
        assert_eq!(session.player().cash, cash - paid);
        assert_eq!(session.paid_for(1), costs.then_some(paid));
        let assign = SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![MINE, TOWN],
            dwell_ticks: 5,
        };
        order(&mut session, assign);
        // Three years on it is no longer sold, and runs.
        session.step_ticks(TPM * 36);
        let sold = session.on_sale().expect("a market");
        assert!(sold.iter().all(|offer| offer.name != "Early"));
        let refused = Err(Refusal::Buy(BuyRefusal::NotOnSale));
        assert_eq!(session.apply(buy("Early")), refused);
        let trips = session.player().trips;
        session.step_ticks(TPM * 24);
        assert!(session.player().trips > trips);
        assert_eq!(session.assets().trains, paid);
        order(&mut session, buy("Later"));

        let again = Session::replay(boot, session.orders(), session.tick()).expect("replays");
        assert_eq!(again.state_digest(), session.state_digest());
        let mut fresh = session.clone();
        fresh.reset();
        assert_eq!(fresh.state_digest(), game(costs).state_digest());
    }
}

#[test]
fn a_market_is_in_the_digest_and_comes_before_any_order() {
    let boot = game(true);
    let mut other = market(ROWS * COLS, COLS);
    other.trees.counts[0] = 1;
    let wooded = boot.clone().with_market(other).expect("a new game");
    assert_ne!(wooded.state_digest(), boot.state_digest());
    let mut started = boot;
    railway(&mut started);
    assert!(started.with_market(market(ROWS * COLS, COLS)).is_none());
}

/// A map whose height is `height(row, col)`, with trees where `trees` says.
fn land(
    height: impl Fn(usize, usize) -> f32,
    trees: impl Fn(usize, usize) -> u8,
    cash: f64,
) -> Session {
    let cells = || (0..ROWS * COLS).map(|index| (index / COLS, index % COLS));
    let heights: Vec<f32> = cells().map(|(row, col)| height(row, col)).collect();
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: ROWS,
            cols: COLS,
            zero_cells: heights.iter().filter(|height| **height == 0.0).count(),
            heights,
            nan_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let mut rules = SessionRules {
        ticks_per_month: TPM as u32,
        months: 240,
        ..SessionRules::default()
    };
    rules.company.initial_cash = cash;
    let mut market = market(ROWS * COLS, COLS);
    market.trees.counts = cells().map(|(row, col)| trees(row, col)).collect();
    Session::from_map(world, 1900, rules)
        .and_then(|session| session.with_prices(prices()))
        .and_then(|session| session.with_bridges(OpenWater::everywhere()))
        .and_then(|session| session.with_market(market))
        .expect("a map start")
}

fn lay(points: &[WorldPoint]) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points: points.to_vec(),
        joins: [None, None],
    })
}

/// Ten pieces of track eastward from `x`.
fn ten(x: f64) -> [WorldPoint; 2] {
    [[x, 1_500.0], [x + 10.0 * PIECE, 1_500.0]]
}

#[test]
fn track_costs_by_piece_what_ground_climb_and_trees_make_of_it() {
    let level = land(|_, _| 20.0, |_, _| 0, 5e6);
    // 1000 + 100 × 1.5^1.2, less a tenth at the easy level.
    assert_eq!(level.track_cost(&ten(1_000.0)), 10.0 * 1_045.0);
    assert!((level.track_per_unit() - 1_045.0 / PIECE).abs() < 1e-9);
    // However it is drawn.
    let [from, to] = ten(1_000.0);
    let drawn = [from, [1_100.0, 1_500.0], [1_217.0, 1_500.0], to];
    assert_eq!(level.track_cost(&drawn), level.track_cost(&[from, to]));

    // Three trees on every cell: $750 a piece, less the tenth.
    let wooded = land(|_, _| 20.0, |_, _| 3, 5e6);
    assert_eq!(wooded.track_cost(&ten(1_000.0)), 10.0 * 1_720.0);

    // A slope costs about what it climbs, and either way the same.
    let rising = |by: f32| land(move |_, col| 20.0 + by * col as f32, |_, _| 0, 5e6);
    let [gentle, steep] = [rising(5.0), rising(20.0)].map(|land| land.track_cost(&ten(1_000.0)));
    assert!(
        gentle > 1.2 * 10_450.0 && steep > 2.0 * gentle,
        "{gentle} {steep}"
    );
    let [from, to] = ten(1_000.0);
    let back = rising(20.0).track_cost(&[to, from]);
    assert!((back - steep).abs() <= 10.0, "{back} {steep}");
}

#[test]
fn a_bridge_costs_its_pieces_and_its_ramps() {
    let river = land(|_, col| if col == 25 { 0.0 } else { 20.0 }, |_, _| 0, 5e6);
    let over = [[1_500.0, 1_500.0], [3_100.0, 1_500.0]];
    let world = river.track_world();
    let decks = engine::bridge::raised(&over, &world);
    let deck: f64 = decks
        .iter()
        .filter(|one| one.bridge.is_some())
        .map(|one| (one.to() - one.from()) / PIECE)
        .sum();
    let ground = (path_length(&over) / PIECE - deck) * 1_045.0;
    let cost = river.track_cost(&over);
    // $5,000 a piece less the tenth; the ramps are banks of earth, and dear.
    let bridge = deck.round() * 4_500.0;
    assert!(cost > ground + bridge, "{cost} {ground} {bridge}");
    assert!(cost < 1.6 * (ground + bridge), "{cost} {ground} {bridge}");
}

#[test]
fn what_is_shown_is_paid_counted_and_given_back() {
    let hills = |row: usize, col: usize| 60.0 + 1.5 * ((row * 7 + col * 5) % 11) as f32;
    let mut session = land(hills, |row, col| ((row + col) % 7) as u8, 60_000.0);
    let line = [[1_000.0, 1_500.0], [1_600.0, 1_700.0]];
    let shown = session.track_cost(&line);
    assert!(shown > 10_000.0 && shown.fract() == 0.0);
    let cash = session.player().cash;
    session.apply(lay(&line)).expect("laid");
    assert_eq!(session.player().cash, cash - shown);
    assert_eq!(session.assets().track, shown);
    assert_eq!(session.assets().book_value(), cash);
    assert_eq!(session.yearly_upkeep(), shown * 0.05);
    // Not while it cannot be paid.
    let long = [[1_600.0, 1_700.0], [4_200.0, 1_700.0]];
    let (cost, left) = (session.track_cost(&long), session.player().cash);
    let on = Join::CommittedEnd { path: 0, end: 1 };
    let further = SessionOrder::BuildTrackPath(BuildTrackPath {
        points: long.to_vec(),
        joins: [Some(on), None],
    });
    match session.apply(further) {
        Err(Refusal::Track(Track::TooExpensive(short))) => {
            assert_eq!((short.cost, short.cash), (cost as i64, left as i64));
        }
        other => panic!("{other:?}"),
    }
    session
        .apply(SessionOrder::RemoveLastBuild)
        .expect("undone");
    assert_eq!(session.player().cash, cash);
    assert_eq!(session.assets().book_value(), cash);
}

#[test]
fn a_route_goes_round_a_hill_that_costs_more_to_climb() {
    // A ridge with a gap in it.
    let ridge = |row: usize, col: usize| match (col.abs_diff(25), row) {
        (_, 24..=27) => 20.0,
        (away, _) if away < 5 => 20.0 + 70.0 * (5 - away) as f32,
        _ => 20.0,
    };
    let session = land(ridge, |_, _| 0, 5e6);
    let cell = |col: f64, row: f64| [col, row].map(|at| at * TERRAIN_CELL_UNITS);
    let (from, to) = (cell(12.0, 16.0), cell(38.0, 16.0));
    let world = session.track_world();
    let route = find_route(&world, from, to).expect("a way");
    let cost = session.track_cost(&route.points);
    let straight = session.track_cost(&[from, to]);
    assert!(cost < 0.5 * straight, "{cost} {straight}");
    assert!(route.steepest_grade < 0.05);
}

/// An event of the founding or of a year, for the company.
fn event(id: usize, trigger: Trigger, year: Option<i32>, effects: Vec<Effect>) -> ScenarioEvent {
    let list = |effects| EffectList {
        target: Target::Game,
        territory: 0,
        once_per_object: false,
        effects,
    };
    let condition = |measure, operand| Condition {
        kind: 0,
        measure,
        comparison: Comparison::Equal,
        operand: Operand::Value(operand),
        join: Fold::And,
        places: [0; 2],
        cargo: None,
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
        once: true,
        companies: Tested::None,
        players: Tested::None,
        territory: Territory::None,
        conditions: vec![match year {
            Some(year) => condition(Measure::CurrentYear, year),
            None => condition(Measure::Always, 0),
        }],
        effects: [
            list(effects),
            list(Vec::new()),
            list(Vec::new()),
            list(Vec::new()),
        ],
    }
}

fn effect(action: Action, operation: Operation, value: i32, name: Option<&str>) -> Effect {
    Effect {
        kind: 0,
        action,
        value,
        operation,
        lasts: None,
        site: None,
        name: name.map(|name| name.as_bytes().to_vec()),
    }
}

/// A scenario's events reach the market, and a train is worth what it was bought
/// for when its price has changed.
#[test]
fn a_scenarios_events_change_the_market() {
    let gives = effect(
        Action::LocomotiveAvailable(9),
        Operation::Flag,
        1,
        Some("BarredL"),
    );
    let cheap = |what, by| effect(Action::Modifier(what), Operation::Add, by, None);
    let events = vec![
        event(1, Trigger::CompanyStarted, None, vec![gives]),
        event(
            2,
            Trigger::YearBeginning,
            Some(1841),
            vec![cheap("engine-cost", 100), cheap("track-cost", -50)],
        ),
    ];
    let rules = ScenarioRules {
        version: engine::session::RULES_VERSION,
        rules: Rules::new(Scenario {
            events,
            end_offset: 0,
        }),
        cities: Default::default(),
        territories: Vec::new(),
    };
    // In either order of the boot.
    let first = game(true).with_rules(rules.clone()).expect("rules");
    let last = plain()
        .with_prices(prices())
        .and_then(|session| session.with_freight(opening(48.0)))
        .and_then(|session| session.with_trains())
        .and_then(|session| session.with_rules(rules))
        .and_then(|session| session.with_market(market(ROWS * COLS, COLS)))
        .expect("rules");
    assert_eq!(first.state_digest(), last.state_digest());
    let boot = first.clone();
    let mut session = first;
    order(&mut session, buy("Barred"));
    let line = [[1_000.0, 2_500.0], [1_600.0, 2_500.0]];
    let before = session.track_cost(&line);
    session.step_ticks(TPM * 12);
    let offers = session.on_sale().expect("a market");
    let barred = offers.iter().find(|offer| offer.name == "Barred");
    assert_eq!(barred.map(|offer| offer.price), Some(30_000.0));
    assert_eq!(session.assets().trains, 15_000.0, "at what was paid");
    let halved = session.track_cost(&line);
    assert!((halved - before / 2.0).abs() < 20.0, "{before} {halved}");
    order(&mut session, buy("Barred"));
    assert_eq!(session.assets().trains, 45_000.0);
    order(&mut session, SessionOrder::RetireTrain { train: 1 });
    assert_eq!(session.assets().trains, 30_000.0);
    let again = Session::replay(boot, session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

/// Another locomotive costs its whole price, and what was paid for the old one leaves the
/// books; the train runs on with its stops, and it is there after the game is run again.
#[test]
fn a_train_gets_another_locomotive_for_its_whole_price() {
    for costs in [true, false] {
        let boot = game(costs);
        let mut session = boot.clone();
        railway(&mut session);
        order(&mut session, buy("Early"));
        let assign = SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![MINE, TOWN],
            dwell_ticks: 5,
        };
        order(&mut session, assign);
        session.step_ticks(TPM * 60 + 3);
        let replace = |train: usize, name: &str| SessionOrder::ReplaceLocomotive {
            train,
            locomotive: name.to_string(),
        };
        let before = session.state_digest();
        for (train, name, reason) in [
            (2, "Later", ReplaceRefusal::UnknownTrain { train: 2 }),
            (1, "Early", ReplaceRefusal::Buy(BuyRefusal::NotOnSale)),
            (1, "Wire", ReplaceRefusal::Buy(BuyRefusal::NoElectricTrack)),
        ] {
            let refused = session.apply(replace(train, name));
            assert_eq!(refused, Err(Refusal::Replace(reason)));
        }
        assert_eq!(session.state_digest(), before, "a refusal changes nothing");

        let place = |session: &Session| {
            let trains = session.trains();
            let trip = trains[0].trip.expect("it runs");
            (trip.movement.distance, trip.stops.clone(), trains[0].loaded)
        };
        let (cash, stood) = (session.player().cash, place(&session));
        order(&mut session, replace(1, "Later"));
        let paid = if costs { 30_000.0 } else { 0.0 };
        assert_eq!(session.player().cash, cash - paid);
        assert_eq!(session.assets().trains, paid);
        assert_eq!(session.trains()[0].consist.locomotive, "Later");
        assert_eq!(place(&session), stood);
        let trips = session.player().trips;
        session.step_ticks(TPM * 24);
        assert!(session.player().trips > trips);

        let again = Session::replay(boot, session.orders(), session.tick()).expect("replays");
        assert_eq!(again.state_digest(), session.state_digest());
    }
}
