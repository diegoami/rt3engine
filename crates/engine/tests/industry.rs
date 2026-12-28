//! Industry a company owns (#393), over authored ground: a mine and a town, and
//! a smithy that turns the mine's ore into tools once somebody builds it.

mod ore;

use std::collections::BTreeMap;

use engine::freight::{Freight, Special};
use engine::industry::{IndustryRefusal, IndustryRules, IndustryType, BUILT_WORKS_BASE};
use engine::prices::{LocomotivePrice, Prices, Shortfall};
use engine::rules::{Rules, Verdict};
use engine::session::{
    rules_for, Outcome, Refusal, ScenarioRules, Session, SessionOrder, RULES_COUNTING_POWER,
    RULES_VERSION,
};
use engine::territory::{Territories, Territory};
use engine::track::{BuildTrackPath, StationRefusal, WorldPoint};
use ore::*;
use rt3_kit::events::kind::{self, Action, Measure, Period};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory as Filter, Tested, Trigger,
};

/// The mine is the first building of the map, the town the second.
const PIT: usize = 0;
const MARKET: usize = 1;
/// The number of what is built first.
const FIRST: usize = 2;
/// In the mine's own cell of the freight, clear of the mine.
const BESIDE: WorldPoint = [1240.0, 1700.0];

fn kinds() -> IndustryRules {
    let kind = |name: &str, label: &str, base: i64, can_build| IndustryType {
        name: name.to_string(),
        label: label.to_string(),
        cost: base + base / 8,
        base,
        upgrade: None,
        first_year: 1800,
        offered: true,
        can_build,
        can_buy: true,
        model: name.to_string(),
        half: [92.0, 92.0],
    };
    IndustryRules {
        types: vec![
            kind("Mine", "Ore Mine", 200_000, false),
            kind("Smithy", "Smithy", 400_000, true),
            IndustryType {
                first_year: 1850,
                ..kind("Foundry", "Foundry", 400_000, true)
            },
            IndustryType {
                offered: false,
                ..kind("Brewery", "Brewery", 400_000, true)
            },
        ],
        ..IndustryRules::default()
    }
}

fn prices() -> Prices {
    let engine = LocomotivePrice {
        name: "Quick".to_string(),
        price: 10_000.0,
        upkeep: 0.0,
    };
    Prices::new(50_000.0, vec![engine])
}

/// A mine of 6 loads a year, whose company starts with $1,000,000.
fn game() -> Session {
    let session = plain().with_prices(prices()).expect("prices");
    let session = session.with_freight(opening(6.0)).expect("freight");
    session.with_industry(kinds()).expect("industry")
}

fn buy(works: usize) -> SessionOrder {
    SessionOrder::BuyIndustry { works }
}

fn sell(works: usize) -> SessionOrder {
    SessionOrder::SellIndustry { works }
}

fn build(kind: &str, at: WorldPoint) -> SessionOrder {
    SessionOrder::BuildIndustry {
        kind: kind.to_string(),
        at,
        heading: 0.0,
    }
}

fn refused(session: &mut Session, order: SessionOrder) -> IndustryRefusal {
    let before = session.state_digest();
    let refusal = session.apply(order).expect_err("refused");
    assert_eq!(session.state_digest(), before, "a refusal changes nothing");
    match refusal {
        Refusal::Industry(refusal) => refusal,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_mine_is_bought_at_the_price_its_books_give_and_moves_from_cash_to_the_books() {
    let mut session = game();
    session.step_ticks(12 * TPM);
    let one = session.industry(PIT).expect("the mine");
    assert_eq!((one.label.as_str(), one.owned), ("Ore Mine", None));
    assert_eq!(one.trade.makes, ["Ore"]);
    assert!(one.trade.ways.is_empty() && one.trade.unaided);
    assert_eq!(one.trade.capacity, 6.0);
    let price = one.price.expect("for sale");
    assert_eq!(price, one.books.price(200_000.0, 1841, 1));
    assert_eq!(session.check_buy_industry(PIT), Ok(price));
    let before = session.assets();
    order(&mut session, buy(PIT));
    let after = session.assets();
    assert_eq!(after.cash, before.cash - price as f64);
    assert_eq!(after.industry, price as f64);
    assert_eq!(after.book_value(), before.book_value());
    assert_eq!(session.industry(PIT).unwrap().owned, Some(price as f64));
    assert_eq!(session.industry_profit(false), Some(0.0));
}

#[test]
fn what_an_industry_earns_is_the_owners_from_the_day_it_is_bought() {
    let mut session = game();
    session.step_ticks(3 * TPM + 5);
    let earned_before = session.industry(PIT).unwrap().books.profit(0);
    assert!(earned_before > 0.0, "the mine earns");
    order(&mut session, buy(PIT));
    let cash = session.player().cash;
    // One run a month, in the week of its number: none in the first week.
    session.step_ticks(TPM * 12 - (3 * TPM + 5));
    let one = session.industry(PIT).unwrap();
    // The year is over: its books are last year's.
    let earned = one.books.profit(1) - earned_before;
    let paid = session.player().cash - cash;
    assert!(
        earned > 0.0 && (paid - earned).abs() < 0.1,
        "{paid} {earned}"
    );
    assert_eq!(session.industry_profit(true), Some(0.0), "a new year");
    let since_the_start = session.industry_profit(false).unwrap();
    assert!((since_the_start - paid).abs() < 0.1);
    // It is revenue of the company.
    assert_eq!(session.player().revenue, since_the_start);
    session.step_ticks(TPM);
    assert!(session.industry_profit(true).unwrap() > 0.0);
}

#[test]
fn a_sale_brings_half_and_the_rest_is_a_loss_of_the_industry() {
    let mut session = game();
    order(&mut session, buy(PIT));
    let paid = session.assets().industry;
    let (cash, book) = (session.player().cash, session.assets().book_value());
    assert_eq!(session.check_sell_industry(PIT), Ok((paid / 2.0) as i64));
    order(&mut session, sell(PIT));
    assert_eq!(session.player().cash, cash + paid / 2.0);
    assert_eq!(session.assets().book_value(), book - paid / 2.0);
    assert_eq!(session.industry_profit(true), Some(-paid / 2.0));
    assert_eq!(session.industries_owned(), 0);
    // It goes on by itself, and for nobody.
    session.step_ticks(3 * TPM);
    assert_eq!(session.industry_profit(true), Some(-paid / 2.0));
    assert!(session.industry(PIT).unwrap().price.is_some(), "for sale");
    let unowned = refused(&mut session, sell(PIT));
    assert_eq!(unowned.name(), "IndustryNotOwned");
}

#[test]
fn a_smithy_makes_tools_of_the_mines_ore_and_its_owner_is_paid() {
    let mut session = game();
    let stock = |session: &Session, cargo: usize| {
        let freight = session.freight().unwrap();
        let cell = freight
            .map()
            .ground
            .cell_at(BESIDE[0] / 92.0, BESIDE[1] / 92.0);
        let cell = cell.unwrap();
        (freight.stock(cell, cargo), freight.demand(cell, cargo))
    };
    // Twin games: one builds, the other does not.
    let mut without = session.clone();
    assert_eq!(
        session.check_build_industry("Smithy", BESIDE, 0.0),
        Ok(450_000)
    );
    let cash = session.player().cash;
    order(&mut session, build("Smithy", BESIDE));
    assert_eq!(session.player().cash, cash - 450_000.0);
    assert_eq!(session.assets().industry, 450_000.0);
    let one = session.industry(FIRST).expect("built");
    assert_eq!((one.at, one.owned), (BESIDE, Some(450_000.0)));
    assert_eq!(one.trade.makes, ["Tools"]);
    assert_eq!(one.trade.ways, [["Ore"]]);
    // It asks for ten months of ore at once.
    assert!(stock(&session, ORE).1 > stock(&without, ORE).1 + 1.0);
    for session in [&mut session, &mut without] {
        session.step_ticks(12 * TPM);
    }
    let flow = |session: &Session| session.freight().unwrap().flow(TOOLS).made;
    assert_eq!(flow(&without), 0.0);
    assert!(flow(&session) > 1.0, "{}", flow(&session));
    let books = session.industry(FIRST).unwrap().books;
    assert_eq!(books.built, 1840);
    assert!(books.revenue[1] > 0.0 && books.material[1] > 0.0);
    let earned = session.industry_profit(false).unwrap();
    assert!((earned - books.profit(1)).abs() < 0.1, "{earned}");
}

#[test]
fn a_built_industry_stands_in_the_way_and_is_not_taken_back_as_a_build() {
    let mut session = game();
    order(&mut session, build("Smithy", BESIDE));
    let footprint = session.track_site().footprints.last().unwrap();
    assert_eq!(footprint.slot, BUILT_WORKS_BASE + FIRST);
    assert!(matches!(
        session.check_station(BESIDE, 0.0),
        Err(StationRefusal::OverlapsBuilding { .. })
    ));
    let through = BuildTrackPath {
        points: vec![[900.0, 1700.0], [1600.0, 1700.0]],
        joins: [None, None],
    };
    let refusal = session.apply(SessionOrder::BuildTrackPath(through));
    assert_eq!(refusal.unwrap_err().name(), "CrossesFootprint");
    // Nothing of the last build's: an undo does not reach it.
    let undo = session.apply(SessionOrder::RemoveLastBuild);
    assert_eq!(undo.unwrap_err().name(), "NothingToRemove");
    let far = [3000.0, 2800.0];
    order(
        &mut session,
        SessionOrder::BuildTracksideStation {
            at: far,
            heading: 0.0,
            size: Default::default(),
        },
    );
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.industries_owned(), 1);
    assert_eq!(session.built_industries()[0].works, FIRST);
}

#[test]
fn every_refusal_says_what_is_wrong() {
    let mut session = game();
    let name = |session: &mut Session, order| refused(session, order).name();
    assert_eq!(name(&mut session, buy(99)), "UnknownIndustry");
    assert_eq!(name(&mut session, buy(MARKET)), "UnknownIndustry", "a town");
    assert_eq!(name(&mut session, sell(PIT)), "IndustryNotOwned");
    assert_eq!(
        name(&mut session, build("Mine", BESIDE)),
        "UnknownIndustryType"
    );
    assert_eq!(
        name(&mut session, build("Castle", BESIDE)),
        "UnknownIndustryType"
    );
    assert_eq!(
        name(&mut session, build("Brewery", BESIDE)),
        "IndustryNotOffered"
    );
    let early = refused(&mut session, build("Foundry", BESIDE));
    let foundry = "Foundry".to_string();
    assert_eq!(
        early,
        IndustryRefusal::NotYet {
            name: foundry,
            year: 1850
        }
    );
    let place = |at| build("Smithy", at);
    assert_eq!(
        name(&mut session, place([f64::NAN, 0.0])),
        "IndustryBadPlacement"
    );
    assert_eq!(
        name(&mut session, place([20.0, 1500.0])),
        "IndustryOutsideMap"
    );
    let mine = refused(&mut session, place(MINE_AT));
    let what = "the ore mine".to_string();
    assert_eq!(mine, IndustryRefusal::InTheWay { what });
    order(
        &mut session,
        SessionOrder::BuildTracksideStation {
            at: [3000.0, 2800.0],
            heading: 0.0,
            size: Default::default(),
        },
    );
    let station = refused(&mut session, place([3000.0, 2800.0]));
    let what = "a station".to_string();
    assert_eq!(station, IndustryRefusal::InTheWay { what });
    order(&mut session, buy(PIT));
    assert_eq!(name(&mut session, buy(PIT)), "IndustryAlreadyOwned");
    order(&mut session, build("Smithy", BESIDE));
    // $1,000,000 less a station, the mine and the smithy.
    let cash = session.player().cash;
    assert!(cash < 450_000.0);
    let poor = refused(&mut session, place([4000.0, 1000.0]));
    let short = Shortfall {
        cost: 450_000,
        cash: cash as i64,
    };
    let smithy = "Smithy".to_string();
    assert_eq!(
        poor,
        IndustryRefusal::TooExpensive {
            name: smithy,
            short
        }
    );
}

#[test]
fn the_ground_must_be_dry_and_level_enough() {
    let raised = |height: f32| {
        let mut world = plain().world().clone();
        // A step across the middle of the site.
        for row in 0..ROWS {
            for col in 0..COLS {
                if col >= 40 {
                    world.terrain.heights[row * COLS + col] = height;
                }
            }
        }
        let rules = *plain().rules();
        Session::from_map(world, 1840, rules)
            .and_then(|session| session.with_freight(opening(6.0)))
            .and_then(|session| session.with_industry(kinds()))
            .expect("a map start")
    };
    let at = [40.0 * 92.0, 1500.0];
    let check = |height| raised(height).check_build_industry("Smithy", at, 0.0);
    assert_eq!(check(40.0), Ok(0));
    assert_eq!(check(300.0), Err(IndustryRefusal::TooSteep));
    assert_eq!(check(0.0), Err(IndustryRefusal::InWater));
}

#[test]
fn a_closed_country_sells_and_takes_no_industry_without_the_rights() {
    let (cols, rows) = (COLS - 1, ROWS - 1);
    let country = |id, name: &str, restricted| Territory {
        id,
        name: name.to_string(),
        restricted,
        price: 100_000,
        drawn_as: id,
    };
    let map = Territories::new(
        vec![country(1, "Home", false), country(2, "Abroad", true)],
        (0..rows * cols)
            .map(|cell| if cell % cols < 20 { 2 } else { 1 })
            .collect(),
        cols,
    );
    let mut session = game().with_territories(map.unwrap()).unwrap();
    for order in [buy(PIT), build("Smithy", BESIDE)] {
        let IndustryRefusal::NoRights(none) = refused(&mut session, order) else {
            panic!("no rights");
        };
        assert_eq!((none.name.as_str(), none.price), ("Abroad", Some(100_000)));
    }
    order(&mut session, SessionOrder::BuyAccess { territory: 2 });
    order(&mut session, buy(PIT));
}

#[test]
fn a_map_can_forbid_buying_and_building() {
    let barred = IndustryRules {
        bars_building: true,
        bars_buying: true,
        ..kinds()
    };
    let session = plain().with_prices(prices()).unwrap();
    let session = session.with_freight(opening(6.0)).unwrap();
    let mut session = session.with_industry(barred).unwrap();
    assert_eq!(
        refused(&mut session, buy(PIT)).name(),
        "IndustryBuyingBarred"
    );
    let refusal = refused(&mut session, build("Smithy", BESIDE));
    assert_eq!(refusal.name(), "IndustryBuildingBarred");
    assert!(session.industries_to_build().is_empty());
}

#[test]
fn a_sandbox_builds_and_buys_for_nothing() {
    let session = plain().with_freight(opening(6.0)).unwrap();
    let mut session = session.with_industry(kinds()).unwrap();
    let cash = session.player().cash;
    order(&mut session, buy(PIT));
    order(&mut session, build("Smithy", BESIDE));
    assert_eq!(session.player().cash, cash);
    order(&mut session, sell(PIT));
    assert_eq!(session.player().cash, cash);
    assert_eq!(session.industry_profit(false), Some(0.0));
}

#[test]
fn a_game_with_industry_replays_and_starts_again_to_the_bit() {
    let mut live = game();
    railway(&mut live);
    train(&mut live, 2, &[MINE, TOWN]);
    order(&mut live, buy(PIT));
    live.step_ticks(8 * TPM + 3);
    order(&mut live, build("Smithy", BESIDE));
    live.step_ticks(14 * TPM + 9);
    order(&mut live, sell(PIT));
    live.step_ticks(2 * TPM);
    let again = Session::replay(game(), live.orders(), live.tick()).expect("replayed");
    assert_eq!(again.state_digest(), live.state_digest());
    assert_eq!(again.assets(), live.assets());
    // One that was asked for its state on the way comes to the same.
    let mut watched = game();
    for timed in live.orders() {
        while watched.tick() < timed.at_tick {
            watched.step();
            watched.industries();
        }
        order(&mut watched, timed.order.clone());
    }
    watched.step_ticks(live.tick() - watched.tick());
    assert_eq!(watched.state_digest(), live.state_digest());
    live.reset();
    assert_eq!(live.state_digest(), game().state_digest());
}

#[test]
fn an_older_game_has_no_industry_and_keeps_its_state() {
    let older = || {
        let session = plain().with_prices(prices()).unwrap();
        session.with_freight(opening(6.0)).unwrap()
    };
    let mut session = older();
    assert_eq!(
        refused(&mut session, buy(PIT)),
        IndustryRefusal::NotInThisGame
    );
    let refusal = refused(&mut session, build("Smithy", BESIDE));
    assert_eq!(refusal, IndustryRefusal::NotInThisGame);
    assert!(session.industries().is_empty());
    assert_eq!(session.industry_profit(false), None);
    assert_ne!(session.state_digest(), game().state_digest());
    assert!(plain().with_industry(kinds()).is_none(), "it takes freight");
}

/// Gold at a week's end once the industry has earned so much.
fn asks_for(profit: i32, period: Period, version: u32) -> ScenarioRules {
    asks(Measure::CompanyIndustryProfit(period), profit, version)
}

fn asks(measure: Measure, least: i32, version: u32) -> ScenarioRules {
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
        territory: Filter::All,
        conditions: vec![Condition {
            kind: 0,
            measure,
            comparison: Comparison::AtLeast,
            operand: Operand::Value(least),
            join: Fold::And,
            places: [0, 0],
            cargo: None,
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

#[test]
fn a_medal_for_industry_profit_is_judged_by_what_the_companys_own_earned() {
    let gold = Verdict::Won(kind::Medal::Gold);
    let start = |period, version| {
        let rules = asks_for(20_000, period, version);
        game().with_rules(rules).expect("rules")
    };
    for period in [Period::LifeToDate, Period::YearToDate] {
        let mut session = start(period, RULES_VERSION);
        assert!(session.can_judge(gold));
        let mut idle = session.clone();
        order(&mut session, buy(PIT));
        for session in [&mut session, &mut idle] {
            session.step_ticks(20 * TPM);
        }
        assert_eq!(idle.outcome(), Outcome::Pending, "the mine was nobody's");
        assert!(
            matches!(session.outcome(), Outcome::Medal { .. }),
            "{period:?}"
        );
        // The version before industry, 4, does not know, and says so.
        let mut older = start(period, 4);
        assert!(!older.can_judge(gold));
        order(&mut older, buy(PIT));
        older.step_ticks(20 * TPM);
        assert_eq!(older.outcome(), Outcome::Pending);
    }
}

/// A power plant makes 20 gigawatt-hours of a load, and a nuclear one six times that
/// (`0x00411399`). *France* asks for them.
#[test]
fn the_electricity_of_the_companys_plants_is_counted_where_a_map_asks_for_it() {
    let gold = Verdict::Won(kind::Medal::Gold);
    let measure = Measure::CompanyElectricity(Period::LifeToDate);
    let start = |special, version| {
        let mut map = map(12.0);
        let plant = &mut map.kinds[2];
        plant.special = special;
        // Three loads a year, and it makes nothing that is carried.
        plant.recipes[0].output = None;
        plant.recipes[0].inputs = vec![(ORE, 3.0)];
        let mut freight = Freight::new(map, 3, 1).expect("freight");
        freight.warm_up();
        let session = plain().with_prices(prices()).expect("prices");
        let session = session.with_freight(opened(freight)).expect("freight");
        let session = session.with_industry(kinds()).expect("industry");
        session
            .with_rules(asks(measure, 100, version))
            .expect("rules")
    };
    let made = |special| {
        let mut session = start(special, RULES_COUNTING_POWER);
        assert!(session.can_judge(gold));
        assert_eq!(
            rules_for(&asks(measure, 100, 0).rules),
            RULES_COUNTING_POWER
        );
        order(&mut session, build("Smithy", BESIDE));
        session.step_ticks(12 * TPM);
        let years = [true, false].map(|year| session.electricity(year).expect("counted"));
        assert_eq!(years[0], 0, "a new year");
        let again = Session::replay(
            start(special, RULES_COUNTING_POWER),
            session.orders(),
            12 * TPM,
        );
        assert_eq!(again.unwrap().state_digest(), session.state_digest());
        // One that is sold makes nothing more for the company, and what it made stays.
        let mut sold = session.clone();
        order(&mut sold, sell(FIRST));
        sold.step_ticks(6 * TPM);
        assert_eq!(sold.electricity(false), Some(years[1]));
        session.step_ticks(36 * TPM);
        let won = matches!(session.outcome(), Outcome::Medal { .. });
        assert!(won, "{:?}", session.electricity(false));
        years[1]
    };
    let (coal, nuclear) = (made(Special::Electric), made(Special::Nuclear));
    // Three loads of the year, by what the price makes it burn: a dear fuel puts a nuclear one
    // off less.
    assert!((30..=75).contains(&coal), "{coal}");
    assert!(
        (6.0..7.5).contains(&(nuclear as f64 / coal as f64)),
        "{nuclear} and {coal}"
    );
    let older = start(Special::Electric, RULES_VERSION);
    assert!(!older.can_judge(gold) && older.electricity(false).is_none());
    assert_eq!(
        rules_for(&asks_for(0, Period::LifeToDate, 0).rules),
        RULES_VERSION
    );
}

#[test]
fn a_freight_state_with_books_goes_on_from_its_text() {
    let mut session = game();
    order(&mut session, buy(PIT));
    session.step_ticks(TPM * 5);
    let mut one = session.freight().unwrap().clone();
    let map = one.map().clone();
    let state = one.state();
    assert!(state.contains("\nbooks 0 1 "), "the mine's, and owned");
    let mut again = engine::freight::Freight::resume(map, &state).expect("resumed");
    assert_eq!(again.state(), state);
    for freight in [&mut one, &mut again] {
        freight.advance_month();
    }
    assert_eq!(again.state(), one.state());
    assert_eq!(again.take_profits(), one.take_profits());
}

/// The mine of [`game`] with an upgrade for $130,000, 65 % of its base.
fn game_with_upgrades(paid: bool) -> Session {
    let mut rules = kinds();
    rules.types[0].upgrade = Some(130_000);
    let session = match paid {
        true => plain().with_prices(prices()).expect("prices"),
        false => plain(),
    };
    let session = session.with_freight(opening(6.0)).expect("freight");
    session.with_industry(rules).expect("industry")
}

fn upgrade(works: usize) -> SessionOrder {
    SessionOrder::UpgradeIndustry { works }
}

#[test]
fn an_upgrade_doubles_what_an_industry_of_ones_own_makes_and_stands_in_the_books() {
    let mut session = game_with_upgrades(true);
    let mut plain = session.clone();
    assert_eq!(
        refused(&mut session, upgrade(PIT)).name(),
        "IndustryNotOwned"
    );
    assert_eq!(refused(&mut session, upgrade(99)).name(), "UnknownIndustry");
    for one in [&mut session, &mut plain] {
        order(one, buy(PIT));
    }
    let (before, paid) = (session.assets(), session.assets().industry);
    assert_eq!(session.check_upgrade_industry(PIT), Ok(130_000));
    order(&mut session, upgrade(PIT));
    let after = session.assets();
    assert_eq!(after.cash, before.cash - 130_000.0);
    assert_eq!(after.industry, paid + 130_000.0);
    assert_eq!(after.book_value(), before.book_value());
    assert_ne!(session.state_digest(), plain.state_digest());
    let one = session.industry(PIT).unwrap();
    assert!(one.upgraded);
    assert_eq!(one.trade.capacity, 12.0);
    assert_eq!(
        refused(&mut session, upgrade(PIT)).name(),
        "IndustryAlreadyUpgraded"
    );

    // Over a year it makes twice as much, and costs more to keep.
    for one in [&mut session, &mut plain] {
        one.step_ticks(12 * TPM);
    }
    let books = |session: &Session| session.industry(PIT).unwrap().books;
    let (large, small) = (books(&session), books(&plain));
    assert!(
        large.revenue[1] > 1.5 * small.revenue[1],
        "{large:?} {small:?}"
    );
    assert!(large.overhead[1] > small.overhead[1]);

    // A sale brings half of all that was paid.
    let half = (paid + 130_000.0) / 2.0;
    assert_eq!(session.check_sell_industry(PIT), Ok(half as i64));

    // The same orders come to the same state.
    let mut again = game_with_upgrades(true);
    order(&mut again, buy(PIT));
    order(&mut again, upgrade(PIT));
    again.step_ticks(5);
    again.step_ticks(12 * TPM - 5);
    assert_eq!(again.state_digest(), session.state_digest());
}

#[test]
fn an_upgrade_may_overdraw_a_little_and_a_type_may_have_none() {
    // One without an upgrade.
    let mut session = game();
    order(&mut session, buy(PIT));
    assert_eq!(
        refused(&mut session, upgrade(PIT)).name(),
        "IndustryNoUpgrade"
    );

    // Its cash is brought to just the price less $500, and then a dollar less.
    for (short, fits) in [(500.0, true), (501.0, false)] {
        let mut rules = kinds();
        rules.types[0].upgrade = Some(130_000);
        let session = plain().with_prices(prices()).expect("prices");
        let session = session.with_freight(opening(6.0)).expect("freight");
        let mut session = session.with_industry(rules.clone()).expect("industry");
        order(&mut session, buy(PIT));
        let cost = (session.player().cash + short) as i64;
        rules.types[0].upgrade = Some(cost);
        let session = plain().with_prices(prices()).expect("prices");
        let session = session.with_freight(opening(6.0)).expect("freight");
        let mut session = session.with_industry(rules).expect("industry");
        order(&mut session, buy(PIT));
        if fits {
            order(&mut session, upgrade(PIT));
            assert_eq!(session.player().cash, -500.0);
        } else {
            let refusal = refused(&mut session, upgrade(PIT));
            assert_eq!(refusal.name(), "IndustryTooExpensive");
        }
    }

    // It is free in a sandbox.
    let mut session = game_with_upgrades(false);
    order(&mut session, buy(PIT));
    assert_eq!(session.check_upgrade_industry(PIT), Ok(0));
    order(&mut session, upgrade(PIT));
    assert!(session.industry(PIT).unwrap().upgraded);
}
