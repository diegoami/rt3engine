//! Towns that gain and lose buildings (#494, `docs/evidence/town-change-v1.md`), over
//! authored ground: what goes is counted nowhere any more, what comes is part of the game.

mod old_line;
mod ore;

use std::collections::BTreeMap;

use engine::carriage::Opening;
use engine::freight::{
    growth, settle, sizes, Changed, Class, Draw, Freight, FreightMap, Ground, Grower, Land, Model,
    Placed, Plan, Recipe, Settlement, Town, Trait, Wider, Year, TOWNS_NAMED_VERSION, TOWNS_VERSION,
};
use engine::industry::{IndustryRefusal, IndustryRules, IndustryType};
use engine::prices::{LocomotivePrice, Prices};
use engine::rules::Rules;
use engine::session::{ScenarioRules, Session, SessionOrder, RULES_VERSION};
use engine::standing::{Railway, Railways};
use engine::track::WorldPoint;
use old_line::{old_line, Z};
use ore::*;
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Site, Target, Territory, Tested, Trigger,
};

/// The kinds of the authored map.
const PIT: usize = 0;
const HOUSE: usize = 1;
const SMITHY: usize = 2;

fn land() -> Land {
    Land {
        cols: COLS,
        rows: ROWS,
        heights: vec![10.0; COLS * ROWS],
        classes: vec![0; COLS * ROWS],
    }
}

/// One town over the whole map, that builds pits, smithies and houses.
fn plan(density: f64, seed: u64) -> Plan {
    let of = |class, most| Trait {
        class,
        at_shore: false,
        first_year: 1800,
        allowed: true,
        most,
        weights: [0; 5],
    };
    let model = |kind, size| Model {
        kind,
        size,
        styles: 1,
        outside: false,
    };
    let town = Town {
        id: 0,
        name: "Market".to_string(),
        region: false,
        x: 30.0,
        z: 20.0,
        reach: 18.0,
        size: 100.0,
        style: 0,
        industries: vec![(PIT, 1.0), (SMITHY, 1.0)],
    };
    let rules = Settlement {
        towns: vec![town],
        owners: vec![0; 150],
        traits: vec![
            of(Class::Industry, 99),
            of(Class::House, 0),
            of(Class::Industry, 99),
        ],
        models: vec![model(PIT, 1), model(HOUSE, 1), model(SMITHY, 1)],
        economy: 2,
        density,
        year: 1839,
        campaign: false,
    };
    Plan {
        land: land(),
        sizes: vec![100.0],
        rules,
        growth: [0.0; 5],
        slow: false,
        moneyless: false,
        fixed: 0,
        seed,
    }
}

/// A free town: no company, no track.
fn alone<T>(then: impl FnOnce(&Wider) -> T) -> T {
    then(&Wider {
        by_company: &|_| false,
        owned: &|_| false,
        clear: &|_, _| true,
    })
}

fn placed(kind: usize, x: f64, z: f64) -> Placed {
    Placed {
        kind,
        x,
        z,
        size: 1,
        town: 0,
    }
}

/// The map with these buildings, whose town wants none.
fn standing(buildings: Vec<Placed>) -> Freight {
    let map = FreightMap {
        buildings,
        ..map(6.0)
    };
    let mut freight = Freight::new(map, 3, 0).expect("freight");
    freight.plan_towns(plan(0.0, 5));
    freight
}

/// Months go by, in no time, until one building went and the others stayed.
fn let_go(freight: &mut Freight, building: usize) {
    assert!(freight.let_towns_change(1));
    let owned = |other: usize| other != building;
    for _ in 0..100_000 {
        freight.change_towns(&Wider {
            by_company: &|_| false,
            owned: &owned,
            clear: &|_, _| true,
        });
        if freight.is_gone(building) {
            assert_eq!(
                freight.standing().count(),
                freight.map().buildings.len() - 1,
                "it alone went"
            );
            return;
        }
    }
    panic!("it never went");
}

const MID: (f64, f64) = (30.0, 20.0);

#[test]
fn a_mine_that_went_makes_nothing_and_asks_for_nothing() {
    let mut freight = standing(vec![placed(PIT, MID.0, MID.1), placed(SMITHY, 10.0, 10.0)]);
    freight.advance_month();
    let made = freight.flow(ORE).made;
    assert!(made > 0.0);
    let smithy = freight.map().ground.cell_at(10.0, 10.0).unwrap();
    assert!(freight.demand(smithy, ORE) > 0.0);
    let mut other = freight.clone();
    let_go(&mut freight, 0);
    freight.advance_quarters(12 * 112);
    // What stood there is still in the ground's stock, and no more is made.
    assert_eq!(freight.flow(ORE).made, made);

    // Its demand fades where nothing renews it.
    let mut kept = other.clone();
    let_go(&mut other, 1);
    for freight in [&mut kept, &mut other] {
        freight.advance_quarters(24 * 112);
    }
    let [kept, gone] = [kept, other].map(|freight| freight.demand(smithy, ORE));
    assert!(kept > 1.0 && gone < 0.1, "{kept} and {gone}");
}

#[test]
fn what_went_is_no_load_for_a_station_and_no_reason_to_choose_a_town() {
    let mut freight = standing(vec![placed(PIT, MID.0, MID.1), placed(PIT, 10.0, 10.0)]);
    freight.advance_month();
    let about = |freight: &Freight| freight.loads_about(&[[MID.0, MID.1]], 4.0)[0];
    assert!(about(&freight) > 0.0);
    let_go(&mut freight, 0);
    assert_eq!(about(&freight), 0.0);
}

#[test]
fn a_port_that_went_lands_nothing() {
    let used = |gone: bool| {
        let mut map = map(12.0);
        // A strait of two coarse cells across the map, and a port at either shore.
        let classes = (0..COLS * ROWS).map(|cell| u8::from((24..32).contains(&(cell % COLS))));
        let strait = Land {
            classes: classes.collect(),
            heights: vec![0.0; COLS * ROWS],
            ..land()
        };
        map.ground = Ground::new(&strait).expect("ground");
        map.kinds[SMITHY].port = true;
        map.kinds[SMITHY].recipes.clear();
        map.buildings = vec![
            placed(PIT, 18.0, 20.0),
            placed(HOUSE, 38.0, 20.0),
            placed(SMITHY, 26.0, 20.0),
            placed(SMITHY, 30.0, 20.0),
        ];
        let mut freight = Freight::new(map, 5, 0).expect("freight");
        freight.plan_towns(plan(0.0, 5));
        if gone {
            let_go(&mut freight, 3);
        }
        for _ in 0..60 {
            freight.advance_month();
        }
        freight.flow(ORE).used
    };
    assert_eq!(used(true), 0.0);
    assert!(used(false) > 1.0, "{}", used(false));
}

#[test]
fn an_upgraded_factory_that_went_is_no_upgrade() {
    let mut map = map(0.0);
    map.kinds[SMITHY].upgradeable = true;
    map.kinds[HOUSE].recipes = vec![Recipe {
        output: None,
        inputs: vec![(TOOLS, 6.0)],
        years: (1800, 9999),
    }];
    map.buildings = vec![placed(HOUSE, MID.0, MID.1), placed(SMITHY, MID.0, MID.1)];
    let mut freight = Freight::new(map, 1, 0).expect("freight");
    freight.plan_towns(plan(0.0, 5));
    let cell = freight.map().ground.cell_at(MID.0, MID.1).unwrap();
    for _ in 0..240 {
        freight.add_stock(cell, ORE, 12.0 - freight.stock(cell, ORE));
        freight.advance_month();
    }
    assert_eq!(freight.upgrades(), 1);
    let_go(&mut freight, 1);
    assert_eq!(freight.upgrades(), 0);
}

/// Three buildings far from each other: the first sends, the third is where they go, and
/// the second is a post office beside the first.
fn travelling() -> Freight {
    let mut map = map(0.0);
    for name in ["Passengers", "Troops"] {
        let mut cargo = map.cargo[2].clone();
        cargo.name = name.to_string();
        map.cargo.push(cargo);
    }
    for kind in &mut map.kinds {
        kind.industry = false;
        kind.recipes.clear();
    }
    map.buildings = vec![
        placed(PIT, 6.0, 10.0),
        placed(HOUSE, 7.0, 10.0),
        placed(SMITHY, 50.0, 10.0),
    ];
    let draw = |wants, sends, post| Draw {
        wants,
        sends,
        post,
        inn: None,
    };
    let draws = vec![
        draw([0.0; 3], [40.0; 3], false),
        draw([0.0; 3], [0.0; 3], true),
        draw([1.0; 3], [0.0; 3], false),
    ];
    let mut freight = Freight::new(map, 1, 0).expect("freight");
    freight.let_travel(draws, 1);
    freight.open_stop(0, 6.0, 10.0).expect("a station");
    freight.plan_towns(plan(0.0, 5));
    freight
}

#[test]
fn nobody_sets_out_from_a_house_that_went_nor_to_one() {
    for (gone, sends) in [(0, false), (1, true), (2, false)] {
        let mut freight = travelling();
        let_go(&mut freight, gone);
        freight.advance_quarters(12 * 112);
        assert_eq!(!freight.parties().is_empty(), sends, "without {gone}");
    }
}

#[test]
fn a_post_office_that_went_keeps_no_mail() {
    let waiting = |gone: Option<usize>| {
        let mut freight = travelling();
        if let Some(gone) = gone {
            let_go(&mut freight, gone);
        }
        freight.advance_quarters(4 * 12 * 112);
        freight.parties().iter().filter(|one| one.kind == 1).count()
    };
    let (with, without) = (waiting(None), waiting(Some(1)));
    assert!(with > without * 3 / 2, "{with} and {without}");
}

fn smithies(count: usize) -> Vec<Placed> {
    let at = |index: usize| ((index % 10 * 5 + 6) as f64, (index / 10 * 5 + 6) as f64);
    let one = |index| placed(SMITHY, at(index).0, at(index).1);
    (0..count).map(one).collect()
}

fn years(freight: &mut Freight, years: usize) -> Changed {
    let mut all = Changed::default();
    for _ in 0..years * 12 {
        let one = alone(|wider| freight.change_towns(wider));
        all.gone.extend(one.gone);
        all.come.extend(one.come);
    }
    all
}

#[test]
fn a_town_goes_a_ninth_of_the_way_to_what_it_wants_in_a_year() {
    // It wants 0.92 × 5 × density of industry and 20 × density of houses.
    let mut freight = standing(Vec::new());
    freight.plan_towns(plan(10.0, 5));
    assert!(freight.let_towns_change(1));
    let first = years(&mut freight, 1).come.len();
    // 246 are lacking: a twelfth of a ninth each month, and 0.7 % of 246 a year.
    assert!((22..=32).contains(&first), "{first}");
    years(&mut freight, 59);
    let of = |kind: usize| {
        let all = freight.standing();
        all.filter(|(_, one)| (one.kind == HOUSE) == (kind == HOUSE))
            .count()
    };
    assert!((185..=212).contains(&of(HOUSE)), "{}", of(HOUSE));
    assert!((40..=48).contains(&of(SMITHY)), "{}", of(SMITHY));
    // Where nothing is wanted all goes in time, and nothing comes.
    let mut freight = standing(smithies(40));
    freight.let_towns_change(1);
    let changed = years(&mut freight, 9);
    assert!(changed.come.is_empty());
    assert!((18..=32).contains(&changed.gone.len()), "{changed:?}");
}

#[test]
fn the_maps_own_buildings_and_owned_ones_stay_and_a_company_built_one_does_not_count() {
    let mut freight = standing(smithies(40));
    freight.plan_towns(Plan {
        fixed: 10,
        ..plan(0.0, 5)
    });
    freight.let_towns_change(1);
    for _ in 0..12 * 200 {
        freight.change_towns(&Wider {
            by_company: &|_| false,
            owned: &|building| building >= 35,
            clear: &|_, _| true,
        });
    }
    let left: Vec<usize> = freight.standing().map(|(index, _)| index).collect();
    assert_eq!(
        left,
        [(0..10).collect::<Vec<_>>(), vec![35, 36, 37, 38, 39]].concat()
    );

    // Forty that a company built are none of the town's, which wants 23 itself.
    let come = |by_company: bool| {
        let mut freight = standing(smithies(40));
        freight.plan_towns(plan(5.0, 5));
        freight.let_towns_change(1);
        let mut come = 0;
        for _ in 0..12 * 20 {
            let changed = freight.change_towns(&Wider {
                by_company: &|building| by_company && building < 40,
                owned: &|building| by_company && building < 40,
                clear: &|kind, _| kind != HOUSE,
            });
            come += changed.come.len();
        }
        come
    };
    let (none, all) = (come(true), come(false));
    assert!(none >= 17 && all <= 8, "{none} and {all}");
}

#[test]
fn a_newcomer_keeps_its_distance_and_stands_where_it_may() {
    let mut freight = standing(smithies(20));
    freight.plan_towns(plan(3.0, 5));
    freight.let_towns_change(1);
    let clear = |_: usize, at: [f64; 2]| at[0] > 30.0;
    for _ in 0..12 * 30 {
        freight.change_towns(&Wider {
            by_company: &|_| false,
            owned: &|_| false,
            clear: &clear,
        });
    }
    let new: Vec<Placed> = freight.map().buildings[20..].to_vec();
    assert!(new.len() > 20);
    assert!(new.iter().all(|one| one.x > 30.0));
    let all: Vec<&Placed> = freight.standing().map(|(_, one)| one).collect();
    for (index, one) in all.iter().enumerate() {
        for other in &all[..index] {
            assert!((one.x - other.x).hypot(one.z - other.z) >= 0.5);
        }
    }
}

#[test]
fn a_scenario_with_slow_dates_keeps_its_buildings() {
    let mut freight = standing(smithies(40));
    let slow = Plan {
        slow: true,
        ..plan(10.0, 5)
    };
    freight.plan_towns(slow);
    freight.let_towns_change(1);
    let before = freight.state();
    assert_eq!(years(&mut freight, 20), Changed::default());
    assert_eq!(freight.state(), before);
}

#[test]
fn the_map_gets_denser_by_the_decade_of_the_game() {
    let growth = [0.01, 0.02, 0.03, 0.04, 0.05];
    let mut freight = Freight::new(map(0.0), 1, 3).expect("freight");
    freight.plan_towns(Plan {
        growth,
        ..plan(1.0, 5)
    });
    freight.warm_up();
    assert_eq!(freight.density(), None);
    freight.let_towns_change(1);
    let mut density = 1.01_f32 * 1.01 * 1.01;
    assert!((freight.density().unwrap() - density).abs() < 1e-6);
    // The tenth new year is the first of the second decade.
    for (year, decade) in [(1, 0), (9, 0), (10, 1), (19, 1), (39, 3), (40, 4), (99, 4)] {
        freight.towns_year(year, true);
        density *= 1.0 + growth[decade];
        assert!(
            (freight.density().unwrap() - density).abs() < 1e-5,
            "{year}"
        );
    }
}

#[test]
fn a_state_with_changed_towns_goes_on_to_the_bit() {
    let start = FreightMap {
        buildings: smithies(40),
        ..map(6.0)
    };
    let mut freight = Freight::new(start, 3, 0).expect("freight");
    // It loses some and gains others.
    freight.plan_towns(plan(2.0, 5));
    let plain = freight.state();
    freight.let_towns_change(1);
    assert_ne!(freight.state(), plain, "it is another game");
    freight.advance_month();
    let changed = years(&mut freight, 6);
    assert!(!changed.gone.is_empty() && !changed.come.is_empty());
    let state = freight.state();
    let map = freight.map().clone();
    let read = |plan| Freight::resume_changing(map.clone(), None, plan, &state);
    let mut again = read(Some(plan(2.0, 5))).expect("resumes");
    assert!(again.state() == state);
    for one in [&mut freight, &mut again] {
        years(one, 6);
        one.advance_month();
    }
    assert!(again.state() == freight.state());
    assert!(read(None).is_err(), "a game without the towns' step");
}

#[test]
fn the_sizes_are_those_the_opening_builds_by() {
    let plan = plan(1.0, 0);
    let ground = map(0.0).ground;
    let one = |seed| sizes(&plan.land, &ground, &plan.rules, seed, None)[0];
    assert!((78.0..=122.0).contains(&one(1)));
    assert_ne!(one(1), one(2));
    // Larger towns open with more.
    let count = |seed| {
        let kinds = map(0.0).kinds;
        settle(&plan.land, &ground, &kinds, &plan.rules, Vec::new(), seed).len()
    };
    let mut both: Vec<(f64, usize)> = (1..40).map(|seed| (one(seed), count(seed))).collect();
    both.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(both[38].1 > both[0].1 + 4, "{both:?}");
}

// Whole games.

fn kinds() -> IndustryRules {
    let kind = |name: &str| IndustryType {
        name: name.to_string(),
        label: name.to_string(),
        cost: 45_000,
        base: 40_000,
        upgrade: None,
        first_year: 1800,
        offered: true,
        can_build: true,
        can_buy: true,
        model: name.to_string(),
        half: [92.0, 92.0],
    };
    IndustryRules {
        types: vec![kind("Mine"), kind("Smithy")],
        ..IndustryRules::default()
    }
}

fn opening_of(buildings: Vec<Placed>, plan: Plan) -> Opening {
    let map = FreightMap {
        buildings,
        ..map(6.0)
    };
    let mut freight = Freight::new(map, 3, 1).expect("freight");
    freight.plan_towns(plan);
    freight.warm_up();
    opened(freight)
}

fn before(opening: Opening) -> Session {
    let engine = LocomotivePrice {
        name: "Quick".to_string(),
        price: 10_000.0,
        upkeep: 0.0,
    };
    plain()
        .with_prices(Prices::new(50_000.0, vec![engine]))
        .and_then(|session| session.with_freight(opening))
        .and_then(|session| session.with_industry(kinds()))
        .expect("a game")
}

fn begun(opening: Opening) -> Session {
    let session = before(opening).with_towns_of(TOWNS_VERSION);
    session.expect("its towns change")
}

fn years_of(session: &mut Session, years: u64) {
    session.step_ticks(years * 12 * TPM);
}

fn went(session: &Session) -> Vec<usize> {
    let freight = session.freight().expect("freight");
    let all = 0..freight.map().buildings.len();
    all.filter(|building| freight.is_gone(*building)).collect()
}

#[test]
fn a_game_takes_the_step_at_its_start_alone_and_with_a_plan() {
    let opening = || opening_of(smithies(40), plan(0.0, 5));
    let plain = before(opening());
    assert!(!plain.towns_change());
    // The next after the one that only names towns otherwise.
    assert!(plain.clone().with_towns_of(TOWNS_NAMED_VERSION).is_some());
    assert!(plain
        .clone()
        .with_towns_of(TOWNS_NAMED_VERSION + 1)
        .is_none());
    let mut late = plain.clone();
    late.step_ticks(1);
    assert!(late.with_towns_of(TOWNS_VERSION).is_none());
    let none = before(ore::opening(6.0));
    assert!(none.with_towns_of(TOWNS_VERSION).is_none());
    let changing = begun(opening());
    assert!(changing.towns_change());
    assert_ne!(plain.state_digest(), changing.state_digest());

    // Without it nothing goes, and its digest knows nothing of a plan.
    let mut plain = plain;
    years_of(&mut plain, 5);
    assert!(went(&plain).is_empty());
    let bare = FreightMap {
        buildings: smithies(40),
        ..map(6.0)
    };
    let mut bare = Freight::new(bare, 3, 1).expect("freight");
    bare.warm_up();
    let mut bare = before(opened(bare));
    years_of(&mut bare, 5);
    assert_eq!(plain.state_digest(), bare.state_digest());
}

#[test]
fn an_industry_that_went_is_not_for_sale_nor_in_the_way_and_an_owned_one_stays() {
    let boot = begun(opening_of(smithies(40), plan(0.0, 5)));
    let mut session = boot.clone();
    let mine = 17;
    order(&mut session, SessionOrder::BuyIndustry { works: mine });
    years_of(&mut session, 10);
    let went = went(&session);
    assert!(went.len() > 10 && !went.contains(&mine));
    let listed: Vec<usize> = session.industries().iter().map(|one| one.works).collect();
    assert_eq!(listed.len() + went.len(), 40);
    let gone = went[0];
    assert!(!listed.contains(&gone) && session.industry(gone).is_none());
    let refused = session.check_buy_industry(gone).unwrap_err();
    assert_eq!(refused.name(), "UnknownIndustry");
    let stood: WorldPoint = {
        let all = smithies(40);
        [all[gone].x * 92.0, all[gone].z * 92.0]
    };
    let stands = smithies(40)[listed[0]].clone();
    let there = session.check_build_industry("Smithy", [stands.x * 92.0, stands.z * 92.0], 0.0);
    assert!(matches!(there, Err(IndustryRefusal::InTheWay { .. })));
    assert_eq!(
        session.check_build_industry("Smithy", stood, 0.0),
        Ok(45_000)
    );
    // What the company builds itself stays too, on the ground of the one that went.
    let build = SessionOrder::BuildIndustry {
        kind: "Smithy".to_string(),
        at: stood,
        heading: 0.0,
    };
    order(&mut session, build);
    years_of(&mut session, 60);
    let freight = session.freight().unwrap();
    let left: Vec<usize> = freight.standing().map(|(index, _)| index).collect();
    drop(freight);
    assert_eq!(left, [mine, 40]);
    replays(&boot, &session);
}

/// The game goes on alike from its orders alone, and starts again alike.
fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_line(), session.state_line());
    let mut fresh = session.clone();
    fresh.reset();
    assert_eq!(fresh.state_line(), boot.state_line());
    let years = 3 * 12 * TPM;
    fresh.step_ticks(years);
    let mut boot = boot.clone();
    boot.step_ticks(years);
    assert_eq!(fresh.state_line(), boot.state_line());
}

#[test]
fn nothing_new_stands_on_a_line_or_within_a_cell_of_it() {
    let mut session = begun(opening_of(Vec::new(), plan(6.0, 5)));
    railway(&mut session);
    let boot = session.clone();
    years_of(&mut session, 30);
    let freight = session.freight().unwrap();
    let new: Vec<Placed> = freight.standing().map(|(_, one)| one.clone()).collect();
    drop(freight);
    assert!(new.len() > 80, "{}", new.len());
    let on_the_line = |one: &&Placed| (10.0..27.0).contains(&one.x);
    // The nearest may stand its own half and a cell away, and some do stand close.
    for (kind, half) in [(HOUSE, 0.5), (SMITHY, 1.0)] {
        let of = new.iter().filter(|one| one.kind == kind);
        let away = of
            .filter(on_the_line)
            .map(|one| (one.z - MINE_AT[1] / 92.0).abs());
        let nearest = away.fold(f64::INFINITY, f64::min);
        assert!(nearest >= half + 1.0 - 1e-9, "{kind}: {nearest}");
        assert!(nearest < half + 3.0, "{kind}: {nearest}");
    }
    // The same months cut in two are the same months.
    let mut halves = boot;
    halves.step_ticks(1_000);
    halves.step_ticks(30 * 12 * TPM - 1_000);
    assert_eq!(halves.state_line(), session.state_line());
}

/// An event that puts so many smithies on one cell each year.
fn builds(count: u8, x: u16, y: u16) -> ScenarioRules {
    let none = || EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects: Vec::new(),
    };
    let smithies = Effect {
        kind: 0,
        action: Action::AddBuilding(4),
        value: 0,
        operation: Operation::Build,
        lasts: None,
        site: Some(Site {
            count,
            x,
            y,
            radius: 0,
        }),
        name: Some(b"smithy".to_vec()),
    };
    let event = ScenarioEvent {
        id: 1,
        name: Vec::new(),
        text: b"Built.".to_vec(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Newspaper,
        trigger: Trigger::YearBeginning,
        mode: Mode::SinglePlayer,
        once: false,
        companies: Tested::All,
        players: Tested::All,
        territory: Territory::None,
        conditions: vec![Condition {
            kind: 0,
            measure: Measure::Always,
            comparison: Comparison::Equal,
            operand: Operand::Value(0),
            join: Fold::And,
            places: [0, 0],
            cargo: None,
        }],
        effects: [
            EffectList {
                target: Target::Game,
                effects: vec![smithies],
                ..none()
            },
            none(),
            none(),
            none(),
        ],
    };
    ScenarioRules {
        version: RULES_VERSION,
        rules: Rules::new(Scenario {
            events: vec![event],
            end_offset: 0,
        }),
        cities: BTreeMap::new(),
        territories: Vec::new(),
    }
}

#[test]
fn an_event_builds_where_a_building_went() {
    // Houses so close that nothing fits between them.
    let at = |index: usize| 28.6 + index as f64 * 0.7;
    let carpet = (0..25).map(|index| placed(HOUSE, at(index % 5), at(index / 5) - 10.0));
    let opening = opening_of(carpet.collect(), plan(0.0, 5));
    let put_up = |towns: bool| {
        let session = before(opening.clone());
        let session = match towns {
            true => session.with_towns_of(TOWNS_VERSION).expect("change"),
            false => session,
        };
        let mut session = session
            .with_events()
            .and_then(|session| session.with_rules(builds(1, 30, 20)))
            .expect("events");
        years_of(&mut session, 12);
        let freight = session.freight().unwrap();
        freight.map().buildings.len() - 25
    };
    assert_eq!(put_up(false), 0);
    assert!(
        put_up(true) > 0,
        "the rules start the game anew and leave it the step"
    );
}

/// Of another company: its line lies in the middle of the map, and two smithies are its own.
fn with_another(opening: Opening) -> Session {
    let owned = [3, 21].map(|works| {
        let one = &smithies(40)[works];
        ([one.x * 92.0, one.z * 92.0], 40_000.0)
    });
    let another = Railway {
        company: 2,
        trains: Vec::new(),
        works: owned.to_vec(),
        ..old_line()
    };
    let railways = Railways {
        others: vec![another],
        ..Railways::default()
    };
    let session = begun(opening).with_trains().expect("trains");
    let session = session.with_railways(railways);
    session.expect("another stands there")
}

#[test]
fn what_another_company_owns_stays() {
    let mut session = with_another(opening_of(smithies(40), plan(0.0, 5)));
    years_of(&mut session, 60);
    let freight = session.freight().unwrap();
    let left: Vec<usize> = freight.standing().map(|(index, _)| index).collect();
    assert_eq!(left, [3, 21]);
}

#[test]
fn nothing_new_stands_on_the_line_of_another_company() {
    let mut session = with_another(opening_of(Vec::new(), plan(6.0, 5)));
    years_of(&mut session, 30);
    let freight = session.freight().unwrap();
    // The tunnel is no obstacle, and the rest is, as for a company that builds.
    let beside = |one: &&Placed| {
        let x = one.x * 92.0;
        (700.0..1_900.0).contains(&x) || (2_300.0..2_700.0).contains(&x)
    };
    let new: Vec<Placed> = freight.standing().map(|(_, one)| one.clone()).collect();
    let away = |one: &Placed| (one.z * 92.0 - Z).abs();
    let nearest = new.iter().filter(beside).map(away);
    let nearest = nearest.fold(f64::INFINITY, f64::min);
    assert!((138.0..300.0).contains(&nearest), "{nearest}");
}

// Sizes by the year.

/// The two halves of the map: the mine's is a region, the other a town.
fn halves() -> Plan {
    let plain = plan(0.0, 5);
    let town = &plain.rules.towns[0];
    let west = Town {
        id: 7,
        name: "West".to_string(),
        region: true,
        x: 10.0,
        ..town.clone()
    };
    let rules = Settlement {
        towns: vec![town.clone(), west],
        owners: (0..150)
            .map(|cell| if cell % 15 < 5 { 7 } else { 0 })
            .collect(),
        ..plain.rules.clone()
    };
    Plan {
        rules,
        sizes: vec![100.0, 80.0],
        slow: true,
        ..plain
    }
}

fn sizes_of(session: &Session) -> Vec<f64> {
    let freight = session.freight().expect("freight");
    freight.town_sizes().expect("they change").to_vec()
}

/// A line from the mine to the market with a train on it, by a version of the step.
fn served(plan: Plan, version: u32) -> Session {
    let opening = opening_of(map(24.0).buildings, plan);
    let session = before(opening).with_towns_of(version);
    let mut session = session.expect("its towns change");
    railway(&mut session);
    train(&mut session, 2, &[MINE, TOWN]);
    session
}

#[test]
fn a_load_counts_in_full_for_the_town_it_comes_from_and_the_one_it_comes_to() {
    let mut session = served(halves(), TOWNS_VERSION);
    let hauls = |session: &Session| {
        let freight = session.freight().expect("freight");
        let hauled = freight.town_hauls().expect("counted");
        [hauled[0], hauled[1]]
    };
    let mut paid = 0.0;
    while paid == 0.0 {
        assert!(session.tick() < 11 * TPM, "a load is paid for in the year");
        assert_eq!(hauls(&session).map(|one| one.loads), [0.0, 0.0]);
        session.step();
        paid = session.player().revenue;
    }
    session.step_ticks(11 * TPM - session.tick());
    let [market, west] = hauls(&session);
    assert_eq!(market, west);
    assert!(market.loads > 0.0);
    assert!((market.dollars - session.player().revenue).abs() < 1.0);
    session.step_ticks(TPM + 1);
    let [market, _] = hauls(&session);
    assert!(
        market.dollars < session.player().revenue / 2.0,
        "a new year"
    );
}

#[test]
fn a_year_changes_the_sizes_by_its_own_books() {
    let mut session = served(halves(), TOWNS_VERSION);
    session.step_ticks(12 * TPM - 1);
    assert_eq!(sizes_of(&session), [100.0, 80.0]);
    let hauled = {
        let freight = session.freight().unwrap();
        freight.town_hauls().unwrap().to_vec()
    };
    session.step_ticks(2);
    // The mine alone makes something, and stands in the town by its own record.
    let books = {
        let freight = session.freight().unwrap();
        *freight.books(0).expect("the mine's")
    };
    let of = |took: f64, earned: f64, hauled, size, industries| Grower {
        size,
        year: Year {
            took,
            earned,
            hauled,
        },
        industries,
    };
    let revenue = f64::from(books.revenue[1]);
    let town = of(revenue, books.profit(1), hauled[0], 100.0, 1);
    let west = of(0.0, 0.0, hauled[1], 80.0, 0);
    let grown = [growth(&[town], false)[0], growth(&[west], true)[0]];
    let expected = [100.0 * (1.0 + grown[0]), 80.0 * (1.0 + grown[1])];
    assert_eq!(sizes_of(&session), expected);
    session.step_ticks(30 * TPM);
    replays(&begun(opening_of(map(24.0).buildings, halves())), &session);
}

#[test]
fn a_town_whose_industry_does_better_grows_and_one_without_never_shrinks() {
    // Smithies without ore lose money; the mine earns.
    let mut plan = halves();
    plan.rules.towns.push(Town {
        id: 9,
        name: "Idle".to_string(),
        ..plan.rules.towns[0].clone()
    });
    plan.sizes.push(100.0);
    let mut buildings = map(24.0).buildings;
    for index in 0..3 {
        buildings.push(Placed {
            town: 9,
            ..placed(SMITHY, 40.0 + 4.0 * f64::from(index), 30.0)
        });
    }
    let session = before(opening_of(buildings, plan)).with_towns_of(TOWNS_VERSION);
    let mut session = session.expect("its towns change");
    let mut last = sizes_of(&session);
    for _ in 0..5 {
        years_of(&mut session, 1);
        session.step();
        let now = sizes_of(&session);
        assert!(now[1] >= last[1], "no industry");
        assert!(now[0] >= last[0] && now[2] <= last[2], "{last:?} {now:?}");
        last = now;
    }
    assert!(last[0] > 100.0 && last[2] < 100.0, "{last:?}");
}

#[test]
fn sizes_stay_without_money_and_by_the_older_rules() {
    let still = Plan {
        moneyless: true,
        ..halves()
    };
    let mut moneyless = served(still, TOWNS_VERSION);
    years_of(&mut moneyless, 3);
    assert_eq!(sizes_of(&moneyless), [100.0, 80.0]);

    let opening = opening_of(map(24.0).buildings, halves());
    let sandbox = plain().with_freight(opening);
    let sandbox = sandbox.and_then(|session| session.with_industry(kinds()));
    let sandbox = sandbox.and_then(|session| session.with_towns_of(TOWNS_VERSION));
    let mut sandbox = sandbox.expect("a sandbox");
    years_of(&mut sandbox, 3);
    assert_eq!(sizes_of(&sandbox), [100.0, 80.0]);

    let mut older = served(halves(), 1);
    let newer = served(halves(), TOWNS_VERSION);
    assert_ne!(older.state_digest(), newer.state_digest());
    years_of(&mut older, 3);
    let freight = older.freight().unwrap();
    assert!(freight.town_sizes().is_none() && freight.town_hauls().is_none());
    let state = freight.state();
    assert!(!state.contains("\nsizes ") && state.contains("\ntowns "));
}

#[test]
fn a_larger_town_builds_more_and_a_state_cut_in_a_year_goes_on() {
    let mut freight = standing(smithies(40));
    freight.plan_towns(plan(2.0, 5));
    freight.let_towns_change(TOWNS_VERSION);
    freight.count_haul(Some(0), None, 3.0, 50_000.0);
    freight.advance_month();
    let state = freight.state();
    let read = |state: &str| {
        let map = freight.map().clone();
        Freight::resume_changing(map, None, Some(plan(2.0, 5)), state)
    };
    let mut again = read(&state).expect("resumes");
    assert!(again.state() == state);
    assert_eq!(again.town_hauls().unwrap()[0].dollars, 50_000.0);
    let line = state
        .lines()
        .find(|line| line.starts_with("sizes "))
        .unwrap();
    assert!(read(&state.replace(line, &format!("{line} 0"))).is_err());
    let mut on = freight.clone();
    for one in [&mut on, &mut again] {
        for _ in 0..12 {
            one.advance_month();
        }
        one.towns_year(1, true);
    }
    assert!(on.state() == again.state());
    assert_eq!(on.town_hauls().unwrap()[0].loads, 0.0);

    // The size of the state is what the step builds by, not that of the plan.
    let built = |size: f64| {
        let bits = |value: f64| format!("{:016x}", value.to_bits());
        let line_of = |size| format!("sizes {} {} {}", bits(size), bits(0.0), bits(0.0));
        let mut one = read(&state.replace(line, &line_of(size))).expect("resumes");
        years(&mut one, 30);
        let houses = one.standing().filter(|(_, placed)| placed.kind == HOUSE);
        houses.count()
    };
    assert!(built(300.0) > built(100.0) + 5);
}
