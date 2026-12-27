//! Who may build where, and loads counted by territory (#385), over authored
//! ground: a mine at one end of a line, a town that wants its ore at the other,
//! and a border between them or beyond them.

mod ore;

use std::collections::BTreeMap;

use engine::prices::{LocomotivePrice, Prices, Shortfall};
use engine::route::{find_route, find_route_with_rights};
use engine::rules::{Rules, Verdict};
use engine::session::{
    DispatchRefusal, Outcome, Refusal, ScenarioRules, Session, SessionOrder, RULES_VERSION,
};
use engine::territory::{piece_middles, AccessRefusal, NoRights, Territories, Territory, Way};
use engine::track::{
    station_points, BuildTrackPath, Refusal as TrackRefusal, StationRefusal, TrackWorld,
};
use ore::*;
use rt3_kit::events::kind::{self, Action, Haul, Measure, Period};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory as Filter, Tested, Trigger,
};

const HOME: i32 = 1;
const ABROAD: i32 = 2;
const PRICE: i64 = 300_000;
const EVER: Period = Period::LifeToDate;

fn country(id: i32, name: &str, restricted: bool) -> Territory {
    Territory {
        id,
        name: name.to_string(),
        restricted,
        price: PRICE,
        drawn_as: id,
    }
}

/// Two countries with the border at a column: the mine is in column 10, the
/// town in column 26. `west` is the country the mine is in.
fn map(border: usize, west: i32, closed: bool) -> Territories {
    let (cols, rows) = (COLS - 1, ROWS - 1);
    let east = HOME + ABROAD - west;
    let cells = (0..rows * cols).map(|cell| if cell % cols < border { west } else { east } as u8);
    let countries = vec![
        country(HOME, "Home", false),
        country(ABROAD, "Abroad", closed),
    ];
    Territories::new(countries, cells.collect(), cols).expect("whole rows")
}

fn prices() -> Prices {
    let engine = LocomotivePrice {
        name: "Quick".to_string(),
        price: 10_000.0,
        upkeep: 0.0,
    };
    let mut prices = Prices::new(50_000.0, vec![engine]);
    prices.upkeep_per_year = 0.0;
    prices
}

fn over(map: Territories) -> Session {
    plain().with_territories(map).expect("a map start")
}

/// The game with goods and trains, its line and one train of two cars.
fn trading(map: Territories, stops: &[usize]) -> Session {
    let mut session = plain()
        .with_freight(opening(24.0))
        .and_then(|session| session.with_territories(map))
        .and_then(Session::with_trains)
        .expect("a map start");
    railway(&mut session);
    train(&mut session, 2, stops);
    session
}

/// Loads of ore from home, from abroad, to home and to abroad.
fn counted(session: &Session) -> [f64; 4] {
    [
        (HOME, Way::From),
        (ABROAD, Way::From),
        (HOME, Way::To),
        (ABROAD, Way::To),
    ]
    .map(|(territory, way)| {
        let of = |cargo| {
            session
                .hauled_by(territory, way, cargo, EVER)
                .expect("counted")
        };
        assert_eq!(of(None), of(Some(b"Ore")), "nothing else is hauled");
        of(None)
    })
}

fn all(session: &Session) -> f64 {
    session.hauled(Some(b"Ore"), EVER).expect("counted")
}

/// Runs until something more has been hauled, at most ten years.
fn delivery(session: &mut Session) -> f64 {
    let before = all(session);
    for _ in 0..TPM * 120 {
        session.step();
        if all(session) > before {
            return all(session) - before;
        }
    }
    panic!("nothing was hauled in ten years");
}

#[test]
fn a_domestic_load_counts_from_and_to_its_country_and_nowhere_else() {
    let mut session = trading(map(40, HOME, true), &[MINE, TOWN]);
    let loads = delivery(&mut session);
    assert_eq!(counted(&session), [loads, 0.0, loads, 0.0]);
}

#[test]
fn a_load_over_the_border_counts_from_one_side_and_to_the_other() {
    let mut out = trading(map(18, HOME, false), &[MINE, TOWN]);
    let loads = delivery(&mut out);
    assert_eq!(counted(&out), [loads, 0.0, 0.0, loads]);
    let paid = out.paid_by(ABROAD, Way::To, EVER).expect("counted");
    assert!((paid - out.player().revenue).abs() < 1.0, "{paid}");
    assert_eq!(out.paid_by(ABROAD, Way::From, EVER), Some(0.0));

    let mut home = trading(map(18, ABROAD, false), &[MINE, TOWN]);
    let loads = delivery(&mut home);
    assert_eq!(counted(&home), [0.0, loads, loads, 0.0]);
}

/// The way back is empty: arriving with nothing counts nothing, and each load
/// is counted once however often its train calls.
#[test]
fn an_empty_train_counts_nothing_and_a_load_counts_once() {
    let mut session = trading(map(18, HOME, false), &[MINE, TOWN]);
    delivery(&mut session);
    let before = counted(&session);
    let calls = |session: &Session| session.trains()[0].trip.map_or(0, |trip| trip.stops.len());
    let there = calls(&session);
    // The town's stop, and the mine's again.
    while calls(&session) == there {
        assert_eq!(counted(&session), before);
        session.step();
    }
    assert_eq!(counted(&session), before, "back at the mine with nothing");
    session.step_ticks(TPM * 60);
    let [out, back, to_home, to_abroad] = counted(&session);
    assert_eq!([back, to_home], [0.0, 0.0]);
    assert!(out > before[0] && out == to_abroad);
    assert!((out - all(&session)).abs() < 1e-3, "{out}");
}

/// Goods that go on from a stop on the way are counted again from there, not
/// from where they were made.
#[test]
fn a_load_carried_on_from_a_stop_on_the_way_counts_from_that_stop() {
    let mut session = plain()
        .with_freight(opening(24.0))
        .and_then(|session| session.with_territories(map(14, HOME, false)))
        .and_then(Session::with_trains)
        .expect("a map start");
    railway(&mut session);
    let at = session
        .network()
        .spot_on(0, [1700.0, 1500.0])
        .expect("on the line")
        .at;
    let halt = session.next_station_id();
    let stand = SessionOrder::BuildStationOnTrack {
        path: 0,
        at,
        flipped: false,
        size: Default::default(),
    };
    order(&mut session, stand);
    train(&mut session, 2, &[MINE, halt, TOWN]);
    let first = delivery(&mut session);
    assert_eq!(
        counted(&session),
        [first, 0.0, 0.0, first],
        "to the halt, abroad"
    );
    let second = delivery(&mut session);
    let [from_home, from_abroad, to_home, to_abroad] = counted(&session);
    assert_eq!([from_home, from_abroad, to_home], [first, second, 0.0]);
    assert_eq!(to_abroad as f32, first as f32 + second as f32);
}

/// Saved with ore aboard and played on: counted once, by the same territories,
/// with this year's apart from the years' before.
#[test]
fn loads_by_territory_go_on_over_a_save_and_a_years_end() {
    let boot = || {
        plain()
            .with_freight(opening(24.0))
            .and_then(|session| session.with_territories(map(18, HOME, true)))
            .and_then(Session::with_trains)
            .expect("a map start")
    };
    let mut session = boot();
    order(&mut session, SessionOrder::BuyAccess { territory: ABROAD });
    railway(&mut session);
    train(&mut session, 2, &[MINE, TOWN]);
    session.step_ticks(20);
    assert!(!session.aboard_train(1).is_empty(), "ore is on its way");
    assert_eq!(counted(&session), [0.0; 4]);
    let mut again = Session::replay(boot(), session.orders(), session.tick()).expect("replayed");
    assert_eq!(again.state_digest(), session.state_digest());
    for game in [&mut session, &mut again] {
        delivery(game);
        game.step_ticks(TPM * 30);
    }
    assert_eq!(again.state_digest(), session.state_digest());
    assert_eq!(again.has_access(ABROAD), Some(true));
    let by = |period| {
        session
            .hauled_by(ABROAD, Way::To, None, period)
            .expect("counted")
    };
    assert!(by(Period::YearToDate) < by(EVER), "this year's are fewer");
    // Reset is a new game: no rights and nothing hauled.
    session.reset();
    assert_eq!(session.state_digest(), boot().state_digest());
    assert_eq!(session.has_access(ABROAD), Some(false));
    // One without territories is another game, and counts by none.
    let without = plain().with_freight(opening(24.0)).unwrap();
    assert_eq!(without.hauled_by(HOME, Way::To, None, EVER), None);
    assert_eq!(without.has_access(ABROAD), None);
}

fn abroad(price: Option<i64>) -> NoRights {
    NoRights {
        territory: ABROAD,
        name: "Abroad".to_string(),
        price,
    }
}

fn station(at: [f64; 2]) -> SessionOrder {
    SessionOrder::BuildTracksideStation {
        at,
        heading: 0.0,
        size: Default::default(),
    }
}

fn line(points: Vec<[f64; 2]>) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points,
        joins: [None, None],
    })
}

#[test]
fn building_abroad_without_rights_is_refused_with_the_name_and_the_price() {
    let mut session = plain()
        .with_prices(prices())
        .and_then(|session| session.with_territories(map(18, HOME, true)))
        .expect("a map start");
    let digest = session.state_digest();
    let none = abroad(Some(PRICE));
    assert_eq!(
        session.apply(station(TOWN_AT)),
        Err(Refusal::Station(StationRefusal::NoRights(none.clone())))
    );
    // The border is at 1,656. A line that ends beyond it, and one that only
    // runs through a corner of the other country.
    let refused = Err(Refusal::Track(TrackRefusal::NoRights(none)));
    let across = vec![[1000.0, 1500.0], [2000.0, 1500.0]];
    assert_eq!(session.apply(line(across.clone())), refused);
    let through = vec![
        [1500.0, 1200.0],
        [1700.0, 1400.0],
        [1700.0, 1500.0],
        [1500.0, 1700.0],
    ];
    assert_eq!(session.apply(line(through)), refused);
    assert_eq!(session.state_digest(), digest, "nothing changed");
    // The same without territories, and up to the border with them.
    order(&mut session, line(vec![[1000.0, 1500.0], [1650.0, 1500.0]]));
    let mut anywhere = plain();
    order(&mut anywhere, line(across));
    // A station in home whose own track would lie over the border.
    let near = session.check_trackside_station([1600.0, 2500.0], std::f64::consts::FRAC_PI_2);
    let along = session.check_trackside_station([1600.0, 2500.0], 0.0);
    let ok = [near, along].iter().filter(|check| check.is_ok()).count();
    assert_eq!(ok, 1, "one heading lays its track abroad");
}

/// A region that a country is drawn over takes the country's rights.
#[test]
fn a_region_without_a_border_of_its_own_is_as_open_as_its_country() {
    let session = |drawn_as| {
        let mut countries = vec![
            country(HOME, "Home", false),
            country(ABROAD, "Region", true),
        ];
        countries[1].drawn_as = drawn_as;
        let cells = map(18, HOME, true);
        let (cols, rows) = cells.size();
        let own = (0..rows * cols).map(|cell| if cell % cols < 18 { 1 } else { 2 });
        over(Territories::new(countries, own.collect(), cols).expect("whole rows"))
    };
    assert!(session(HOME).check_trackside_station(TOWN_AT, 0.0).is_ok());
    assert!(session(ABROAD)
        .check_trackside_station(TOWN_AT, 0.0)
        .is_err());
}

#[test]
fn rights_are_bought_once_and_only_cash_and_book_value_fall() {
    let game = |cash: f64| {
        let mut costly = prices();
        costly.station = 1_000_000.0 - cash;
        let mut session = plain()
            .with_prices(costly)
            .and_then(|session| session.with_territories(map(18, HOME, true)))
            .expect("a map start");
        order(&mut session, station(MINE_AT));
        assert_eq!(session.player().cash, cash);
        session
    };
    let buy = SessionOrder::BuyAccess { territory: ABROAD };
    let mut session = game(400_000.0);
    let (worth, costs) = (session.assets().book_value(), session.player().costs);
    assert_eq!(session.check_access(ABROAD), Ok(PRICE));
    order(&mut session, buy.clone());
    assert_eq!(session.player().cash, 100_000.0);
    assert_eq!(session.assets().book_value(), worth - PRICE as f64);
    assert_eq!(session.player().costs, costs, "no cost of the year");
    let again = AccessRefusal::HasAccess {
        name: "Abroad".to_string(),
    };
    assert_eq!(session.apply(buy.clone()), Err(Refusal::Access(again)));
    // What is left does not pay for a station, but the site is good.
    let next = session.check_trackside_station(TOWN_AT, 0.0);
    assert!(matches!(next, Err(StationRefusal::TooExpensive(_))));

    // A dollar short.
    let mut poor = game(PRICE as f64 - 1.0);
    let short = Shortfall {
        cost: PRICE,
        cash: PRICE - 1,
    };
    let dear = AccessRefusal::TooExpensive {
        name: "Abroad".to_string(),
        short,
    };
    assert_eq!(poor.apply(buy.clone()), Err(Refusal::Access(dear)));
    // Nobody sells the right to one that is open, or to none.
    let unknown = |territory| Err(AccessRefusal::UnknownTerritory { territory });
    assert_eq!(poor.check_access(7), unknown(7));
    assert_eq!(plain().check_access(ABROAD), unknown(ABROAD));
    let home = poor.check_access(HOME);
    assert!(matches!(home, Err(AccessRefusal::HasAccess { .. })));
}

#[test]
fn a_sandbox_asks_for_the_rights_and_takes_nothing_for_them() {
    let mut session = over(map(18, HOME, true));
    let cash = session.player().cash;
    let refused = session.check_trackside_station(TOWN_AT, 0.0);
    assert_eq!(refused, Err(StationRefusal::NoRights(abroad(Some(0)))));
    order(&mut session, SessionOrder::BuyAccess { territory: ABROAD });
    assert_eq!(session.player().cash, cash);
    assert!(session.check_trackside_station(TOWN_AT, 0.0).is_ok());
}

/// The search goes round a closed country, says what it would need where there
/// is no way round, and takes the straight way once the rights are there.
#[test]
fn a_route_keeps_out_of_a_closed_country_while_there_is_another_way() {
    // Abroad is a block in the way, open to the south; then a whole strip.
    let blocked = |deep: usize| {
        let (cols, rows) = (COLS - 1, ROWS - 1);
        let inside = |cell: usize| (14..22).contains(&(cell % cols)) && cell / cols >= deep;
        let cells = (0..rows * cols).map(|cell| if inside(cell) { 2 } else { 1 });
        let countries = vec![
            country(HOME, "Home", false),
            country(ABROAD, "Abroad", true),
        ];
        over(Territories::new(countries, cells.collect(), cols).expect("whole rows"))
    };
    let (from, to) = ([1000.0, 1500.0], [2400.0, 1500.0]);
    let mut session = blocked(12);
    let world = session.track_world();
    let round = find_route(&world, from, to).expect("round the south");
    assert!(round.length > 1_600.0, "{}", round.length);
    let free = |points: &[[f64; 2]], world: &dyn TrackWorld| {
        piece_middles(points)
            .iter()
            .all(|at| world.no_rights(*at).is_none())
    };
    assert!(free(&round.points, &world));
    order(&mut session, line(round.points));

    let mut session = blocked(0);
    let world = session.track_world();
    assert_eq!(find_route(&world, from, to), None);
    let through = find_route_with_rights(&world, from, None, to, None).expect("through it");
    assert!(!free(&through.points, &world));
    let refused = session.apply(line(through.points.clone()));
    let none = TrackRefusal::NoRights(abroad(Some(0)));
    assert_eq!(refused, Err(Refusal::Track(none)));
    order(&mut session, SessionOrder::BuyAccess { territory: ABROAD });
    let world = session.track_world();
    let straight = find_route(&world, from, to).expect("open");
    assert_eq!(straight.points, through.points);
    assert_eq!(find_route_with_rights(&world, from, None, to, None), None);
}

fn condition(measure: Measure, operand: i32, place: i32) -> Condition {
    Condition {
        kind: 0,
        measure,
        comparison: Comparison::AtLeast,
        operand: Operand::Value(operand),
        join: Fold::And,
        places: [place, 0],
        cargo: matches!(measure, Measure::CargoLoads(..)).then(|| b"Ore".to_vec()),
    }
}

fn event(
    id: usize,
    trigger: Trigger,
    territory: Filter,
    conditions: Vec<Condition>,
    (action, value): (Action, i32),
) -> ScenarioEvent {
    let list = |effects| EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects,
    };
    let effect = Effect {
        kind: 0,
        action,
        value,
        operation: Operation::Flag,
        lasts: None,
        site: None,
        name: None,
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
        companies: Tested::All,
        players: Tested::All,
        territory,
        conditions,
        effects: [list(vec![effect]), list(vec![]), list(vec![]), list(vec![])],
    }
}

fn rules(version: u32, events: Vec<ScenarioEvent>) -> ScenarioRules {
    ScenarioRules {
        version,
        rules: Rules::new(Scenario {
            events,
            end_offset: 0,
        }),
        cities: BTreeMap::from([(4, "Pit".to_string()), (9, "Market".to_string())]),
        territories: vec![HOME, ABROAD],
    }
}

const GOLD: Verdict = Verdict::Won(kind::Medal::Gold);

/// Gold at a week's end where a measure of one territory is at least so much.
fn gold(version: u32, measure: Measure, operand: i32, territory: i32, place: i32) -> ScenarioRules {
    let asked = vec![condition(measure, operand, place)];
    let win = (Action::Win(kind::Medal::Gold), 1);
    let one = Filter::One(territory as u32);
    rules(version, vec![event(1, Trigger::WeekEnd, one, asked, win)])
}

/// Every measure by territory of the new version, on the side it is about and
/// on the other; and none in a game of the version before.
#[test]
fn the_rules_measures_by_territory_are_judged_each_on_its_side() {
    let judged = |measure, operand, territory, place| {
        let mut session = plain()
            .with_freight(opening(24.0))
            .and_then(|session| session.with_territories(map(18, HOME, false)))
            .and_then(|s| s.with_rules(gold(RULES_VERSION, measure, operand, territory, place)))
            .expect("a map start");
        assert!(session.can_judge(GOLD), "{measure:?}");
        session.step_ticks(TPM / 4);
        assert_eq!(
            session.outcome(),
            Outcome::Pending,
            "{measure:?} before anything"
        );
        railway(&mut session);
        train(&mut session, 2, &[MINE, TOWN, MINE]);
        session.step_ticks(TPM * 60);
        session.outcome() != Outcome::Pending
    };
    let from = |haul| Measure::CargoLoads(haul, EVER, 1);
    for haul in [Haul::FromTerritory, Haul::FromTerritoryByCompany] {
        assert!(judged(from(haul), 2, HOME, 0) && !judged(from(haul), 1, ABROAD, 0));
        assert!(judged(Measure::Loads(haul, EVER), 2, HOME, 0));
    }
    for haul in [Haul::ToTerritory, Haul::ToTerritoryByCompany] {
        assert!(judged(from(haul), 2, ABROAD, 0) && !judged(from(haul), 1, HOME, 0));
        let paid = Measure::TerritoryRevenue(haul, EVER);
        assert!(judged(paid, 10_000, ABROAD, 0) && !judged(paid, 1, HOME, 0));
    }
    for by_company in [false, true] {
        let to_city = Measure::TerritoryToCity { by_company };
        assert!(judged(to_city, 1, HOME, 9), "home to the market");
        assert!(judged(to_city, 1, ABROAD, 4), "abroad to the pit");
        assert!(
            !judged(to_city, 1, HOME, 4),
            "the pit's one station is no line"
        );
        let to_land = Measure::TerritoryToTerritory { by_company };
        assert!(judged(to_land, 1, HOME, ABROAD) && judged(to_land, 1, ABROAD, HOME));
        assert!(!judged(to_land, 1, HOME, HOME), "not with itself");
    }

    let older = |measure| {
        let session = plain()
            .with_freight(opening(24.0))
            .and_then(|session| session.with_territories(map(18, HOME, false)))
            .and_then(|session| session.with_rules(gold(3, measure, 0, HOME, ABROAD)));
        session.expect("a map start").can_judge(GOLD)
    };
    assert!(!older(from(Haul::ToTerritory)) && !older(Measure::CompanyHasAccess));
    assert!(!older(Measure::TerritoryToTerritory { by_company: true }));
    // A game that has no territories, and a cargo that is not carried.
    let bare = plain().with_freight(opening(24.0)).unwrap();
    let asked = gold(RULES_VERSION, from(Haul::ToTerritory), 0, HOME, 0);
    assert!(!bare.with_rules(asked).unwrap().can_judge(GOLD));
}

/// As the maps write it: the right is a company's to a territory, so the event
/// has to be about both.
fn in_1841() -> Vec<Condition> {
    vec![
        condition(Measure::CurrentYear, 1841, 0),
        condition(Measure::ForceCompanies, 1, 0),
        condition(Measure::ForceTerritories, 1, 0),
    ]
}

/// Access is a yes or no of the company's own: bought here.
#[test]
fn access_is_judged_as_the_company_has_it() {
    let boot = || {
        let asked = gold(RULES_VERSION, Measure::CompanyHasAccess, 1, ABROAD, 0);
        over(map(18, HOME, true))
            .with_rules(asked)
            .expect("a map start")
    };
    let mut session = boot();
    session.step_ticks(TPM);
    assert_eq!(session.outcome(), Outcome::Pending);
    order(&mut session, SessionOrder::BuyAccess { territory: ABROAD });
    session.step_ticks(TPM);
    assert_ne!(session.outcome(), Outcome::Pending);
}

/// An event gives the right to a closed country at the founding, and another
/// takes that to an open one. Only the new facts do so, and what is closed by an
/// event is not for sale.
#[test]
fn an_event_gives_and_takes_the_right_to_a_territory() {
    let events = || {
        let always = || vec![condition(Measure::Always, 0, 0)];
        let access = |on| (Action::TerritoryAccess, on);
        let one = |id: i32| Filter::One(id as u32);
        vec![
            event(1, Trigger::CompanyStarted, one(ABROAD), always(), access(1)),
            event(2, Trigger::YearBeginning, one(HOME), in_1841(), access(0)),
        ]
    };
    let boot = |version| {
        let session = over(map(18, HOME, true)).with_rules(rules(version, events()));
        session.expect("a map start")
    };
    assert_eq!(boot(3).has_access(ABROAD), Some(false), "older facts");
    let mut session = boot(RULES_VERSION);
    assert_eq!(session.has_access(ABROAD), Some(true));
    assert!(session.check_trackside_station(TOWN_AT, 0.0).is_ok());
    // The order in which the boot inputs are given does not matter.
    let other = plain().with_rules(rules(RULES_VERSION, events()));
    let other = other.and_then(|session| session.with_territories(map(18, HOME, true)));
    let other = other.expect("a map start");
    assert_eq!(other.state_digest(), session.state_digest());

    session.step_ticks(TPM * 12 + 1);
    assert_eq!(session.has_access(HOME), Some(false));
    let shut = AccessRefusal::NotForSale {
        name: "Home".to_string(),
    };
    assert_eq!(session.check_access(HOME), Err(shut));
    let at_home = session.check_trackside_station(MINE_AT, 0.0);
    assert!(matches!(at_home, Err(StationRefusal::NoRights(none)) if none.price.is_none()));
    let again = Session::replay(boot(RULES_VERSION), session.orders(), session.tick());
    assert_eq!(again.unwrap().state_digest(), session.state_digest());
}

/// A right that a map takes at the founding and gives back by a choice stays:
/// no choice is applied yet.
#[test]
fn a_right_that_a_choice_would_give_back_is_not_taken() {
    let land = |id: i32| Filter::One(id as u32);
    let founding = |id, trigger, on| {
        let always = vec![condition(Measure::Always, 0, 0)];
        event(
            id,
            trigger,
            land(HOME),
            always,
            (Action::TerritoryAccess, on),
        )
    };
    let access = |events| {
        let session = over(map(18, HOME, true)).with_rules(rules(RULES_VERSION, events));
        session.expect("a map start").has_access(HOME)
    };
    let shut = || founding(1, Trigger::CompanyStarted, 0);
    assert_eq!(access(vec![shut()]), Some(false));
    let given = founding(2, Trigger::AfterChoice, 1);
    assert_eq!(access(vec![shut(), given]), Some(true));
}

/// A train's new stops may not lead it where its company has lost the rights.
#[test]
fn a_train_is_not_sent_through_a_country_that_was_closed() {
    let shut = event(
        1,
        Trigger::YearBeginning,
        Filter::One(ABROAD as u32),
        in_1841(),
        (Action::TerritoryAccess, 0),
    );
    let mut session = over(map(18, HOME, false))
        .with_rules(rules(RULES_VERSION, vec![shut]))
        .and_then(Session::with_trains)
        .expect("a map start");
    railway(&mut session);
    train(&mut session, 1, &[MINE, TOWN]);
    assert_eq!(session.check_schedule(1, &[TOWN, MINE], 5), Ok(()));
    session.step_ticks(TPM * 12 + 1);
    let refused = session.check_schedule(1, &[TOWN, MINE], 5);
    assert_eq!(refused, Err(DispatchRefusal::NoRights(abroad(None))));
    // The station's own ends lie at home, so a line there is still laid.
    let [behind, _] = station_points(MINE_AT, 0.0);
    assert!(session.track_world().no_rights(behind).is_none());
}
