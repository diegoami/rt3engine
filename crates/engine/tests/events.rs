//! What the events of a scenario say, ask and change (#397), with authored events:
//! each kind of effect, for good and for a time, whom it is for and when it ends;
//! a choice that stops the game, its answer as an order, what is refused before it
//! and the replay; the texts' values; what is left out and named.

mod ore;

use std::collections::BTreeMap;

use engine::industry::{IndustryRules, IndustryType};
use engine::laying::Laying;
use engine::market::{Market, Model};
use engine::prices::{LocomotivePrice, Prices};
use engine::rules::{answers, Rules, Verdict};
use engine::session::DoubleRefusal;
use engine::session::{
    ChoiceRefusal, Outcome, Refusal, ReplayError, ScenarioRules, Session, SessionOrder, Voice,
    RULES_VERSION, TRAINS_VERSION,
};
use engine::territory::{Territories, Territory};
use engine::track::{BuildTrackPath, Refusal as Track, StationRefusal, Stretch};
use ore::*;
use rt3_kit::events::kind::{Action, Belongings, Measure, Medal, Owner};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Site, Target, Territory as Filter, Tested, Trigger,
};
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;

const CASH: f64 = 1_000_000.0;

fn list(target: Target, effects: Vec<Effect>) -> EffectList {
    EffectList {
        target,
        territory: 0,
        once_per_object: false,
        effects,
    }
}

fn effect(action: Action, value: i32) -> Effect {
    Effect {
        kind: 0,
        action,
        value,
        operation: Operation::Add,
        lasts: None,
        site: None,
        name: None,
    }
}

fn set(action: Action, value: i32) -> Effect {
    Effect {
        operation: Operation::Set,
        ..effect(action, value)
    }
}

fn of(name: &str, effect: Effect) -> Effect {
    Effect {
        name: Some(name.as_bytes().to_vec()),
        ..effect
    }
}

fn lasting(years: i32, months: i32, effect: Effect) -> Effect {
    Effect {
        lasts: Some((years, months)),
        ..effect
    }
}

fn percent(what: &'static str, value: i32) -> Effect {
    effect(Action::Modifier(what), value)
}

fn when(measure: Measure, comparison: Comparison, value: i32) -> Condition {
    Condition {
        kind: 0,
        measure,
        comparison,
        operand: Operand::Value(value),
        join: Fold::And,
        places: [0, 0],
        cargo: None,
    }
}

/// An event that happens once, for the company, and says so.
fn event(id: usize, trigger: Trigger, effects: EffectList) -> ScenarioEvent {
    let none = || list(Target::Tested, Vec::new());
    ScenarioEvent {
        id,
        name: Vec::new(),
        text: format!("Event {id}.").into_bytes(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Newspaper,
        trigger,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Filter::None,
        conditions: vec![when(Measure::Always, Comparison::Equal, 0)],
        effects: [effects, none(), none(), none()],
    }
}

/// A choice between as many answers as there are lists.
fn choice(id: usize, trigger: Trigger, lists: Vec<EffectList>) -> ScenarioEvent {
    let mut one = event(id, trigger, list(Target::Tested, Vec::new()));
    one.display = Display::Choice;
    for (index, effects) in lists.into_iter().enumerate() {
        one.answers[index] = format!("Answer {}", index + 1).into_bytes();
        one.effects[index] = effects;
    }
    one
}

fn rules(events: Vec<ScenarioEvent>) -> ScenarioRules {
    ScenarioRules {
        version: RULES_VERSION,
        rules: Rules::new(Scenario {
            events,
            end_offset: 0,
        }),
        cities: BTreeMap::new(),
        territories: vec![1, 2],
    }
}

fn countries() -> Territories {
    let country = |id, name: &str, restricted| Territory {
        id,
        name: name.to_string(),
        restricted,
        price: 300_000,
        drawn_as: id,
    };
    let (cols, rows) = (COLS - 1, ROWS - 1);
    let cells = (0..rows * cols).map(|cell| if cell % cols < 40 { 1 } else { 2 });
    let countries = vec![country(1, "Home", false), country(2, "Abroad", true)];
    Territories::new(countries, cells.collect(), cols).expect("whole rows")
}

fn works() -> IndustryRules {
    let kind = |name: &str, base: i64| IndustryType {
        name: name.to_string(),
        label: name.to_string(),
        cost: base + base / 8,
        base,
        upgrade: None,
        first_year: 1800,
        offered: true,
        can_build: true,
        can_buy: true,
        model: name.to_string(),
        half: [92.0, 92.0],
    };
    IndustryRules {
        types: vec![kind("Mine", 200_000), kind("Smithy", 400_000)],
        ..IndustryRules::default()
    }
}

fn market() -> Market {
    let model = |name: &str, power, price| Model {
        name: name.to_string(),
        title: name.to_string(),
        id: format!("{name}L"),
        years: [1830, 1900],
        power,
        top_speed: 20.0,
        price,
        upkeep: 6_000.0,
        allowed: true,
        in_region: true,
    };
    Market {
        models: vec![model("Quick", Power::Steam, 10_000.0)],
        any_time: false,
        trees: Trees {
            counts: vec![0; ROWS * COLS],
            cols: COLS,
        },
    }
}

/// A whole game with costs, goods, trains, countries, industry and a market, whose
/// company starts with $1,000,000.
fn game(events: Vec<ScenarioEvent>) -> Session {
    game_by(None, events)
}

/// [`game`], by a version of 1.06's own rules.
fn game_by(community: Option<u32>, events: Vec<ScenarioEvent>) -> Session {
    game_with(community, TRAINS_VERSION, events)
}

fn game_with(community: Option<u32>, trains: u32, events: Vec<ScenarioEvent>) -> Session {
    let engine = LocomotivePrice {
        name: "Quick".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    plain()
        .with_prices(Prices::new(50_000.0, vec![engine]))
        .and_then(|session| session.with_freight(opening(6.0)))
        .and_then(|session| match community {
            Some(version) => session.with_community(version),
            None => Some(session),
        })
        .and_then(|session| session.with_trains_of(trains))
        .and_then(|session| session.with_territories(countries()))
        .and_then(|session| session.with_industry(works()))
        .and_then(|session| session.with_market(market()))
        .and_then(Session::with_events)
        .and_then(|session| session.with_rules(rules(events)))
        .expect("a game with events")
}

fn answer(event: usize, answer: usize) -> SessionOrder {
    SessionOrder::AnswerChoice { event, answer }
}

/// The game goes on alike from its orders alone, and starts again alike.
fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_line(), session.state_line());
    assert_eq!(again.news(), session.news());
    let mut fresh = session.clone();
    fresh.reset();
    assert_eq!(fresh.state_line(), boot.state_line());
}

fn price(session: &Session, cargo: &str) -> i32 {
    session.goods_at(TOWN_AT, cargo).expect("on the map").price
}

#[test]
fn cash_comes_at_once_and_counts_for_no_revenue() {
    let gift = event(
        1,
        Trigger::CompanyStarted,
        list(
            Target::HumanCompanies,
            vec![effect(Action::CompanyCash, 500_000)],
        ),
    );
    let tax = event(
        2,
        Trigger::MonthEnd,
        list(Target::Tested, vec![set(Action::CompanyCash, 40)]),
    );
    let boot = game(vec![gift, tax]);
    assert_eq!(boot.player().cash, CASH + 500_000.0);
    // However often the game is made up of its parts, it comes once.
    assert_eq!(boot.clone().with_events().unwrap().player().cash, 1.5e6);
    let mut session = boot.clone();
    session.step_ticks(TPM);
    assert_eq!(session.player().cash, 40.0);
    assert_eq!(
        (session.player().revenue, session.player().costs),
        (0.0, 0.0)
    );
    let told: Vec<_> = session.news().iter().map(|said| said.voice).collect();
    assert_eq!(told, [Voice::Event(1), Voice::Event(2)]);
    replays(&boot, &session);
}

#[test]
fn a_price_rises_for_a_time_and_falls_back_as_that_month_ends() {
    let effects = vec![
        lasting(0, 14, of("ore", effect(Action::CargoPrice(1), 50))),
        percent("all-cargo-prices", 10),
    ];
    let rise = event(1, Trigger::MonthEnd, list(Target::Game, effects));
    let boot = game(vec![rise]);
    let mut plain = game(Vec::new());
    let mut session = boot.clone();
    session.step_ticks(TPM - 1);
    plain.step_ticks(TPM - 1);
    assert_eq!(price(&session, "Ore"), price(&plain, "Ore"));
    session.step();
    plain.step();
    let near = |shown: i32, plain: i32, factor: f64| {
        (f64::from(shown) - f64::from(plain) * factor).abs() <= 1.0
    };
    assert!(near(price(&session, "Ore"), price(&plain, "Ore"), 1.65));
    assert!(near(price(&session, "Tools"), price(&plain, "Tools"), 1.1));
    // From the end of January 1840 to the end of March 1841.
    session.step_ticks(TPM * 14 - 1);
    let state = session.state_line();
    assert!(state.contains("undo 1841 3 1"), "{state}");
    assert!(state.contains("standing 0 0 price_ore 50"));
    session.step();
    let state = session.state_line();
    assert!(!state.contains("undo") && state.contains("standing 0 0 price_ore 0"));
    assert!(state.contains("standing 0 0 all-cargo-prices 10"));
    replays(&boot, &session);
}

#[test]
fn what_is_set_for_a_time_goes_back_to_nothing_as_a_month_begins() {
    let mut rise = event(
        1,
        Trigger::MonthBeginning,
        list(
            Target::Tested,
            vec![lasting(1, 0, set(Action::Variable(Owner::Company, 2), 7))],
        ),
    );
    rise.conditions = vec![when(Measure::CurrentMonth, Comparison::Equal, 3)];
    rise.companies = Tested::All;
    rise.conditions
        .push(when(Measure::ForceCompanies, Comparison::Equal, 1));
    let mut session = game(vec![rise]);
    session.step_ticks(TPM * 2);
    assert!(session.state_line().contains("variable 1 1 2 7"));
    session.step_ticks(TPM * 12 - 1);
    assert!(session.state_line().contains("variable 1 1 2 7"));
    session.step();
    assert!(session.state_line().contains("variable 1 1 2 0"));
}

/// Prices know the game's effects alone (`0x00437d20`), so one given to a company
/// does nothing there, while one of a kind that is only the game's reaches it when
/// the event is for whom it was tested.
#[test]
fn a_price_effect_is_the_games_or_nobodys() {
    let ore = || of("Ore", effect(Action::CargoPrice(1), 50));
    let at = Trigger::CompanyStarted;
    let base = price(&game(Vec::new()), "Ore");
    let own = game(vec![event(
        1,
        at,
        list(Target::HumanCompanies, vec![ore()]),
    )]);
    assert_eq!(price(&own, "Ore"), base);
    let mut once = list(Target::Tested, vec![ore()]);
    once.once_per_object = true;
    let all = game(vec![event(1, at, once)]);
    assert_eq!(price(&all, "Ore"), base * 3 / 2);
}

#[test]
fn a_companys_production_is_that_of_the_buildings_it_owns() {
    let at = Trigger::CompanyStarted;
    let made = |target, what: &'static str, own: bool| {
        let mut session = game(vec![event(1, at, list(target, vec![percent(what, 100)]))]);
        if own {
            order(&mut session, SessionOrder::BuyIndustry { works: 0 });
        }
        session.step_ticks(TPM * 6);
        let made = session.freight().expect("freight").flow(ORE).made;
        made
    };
    let mut plain = game(Vec::new());
    let before = plain.freight().unwrap().flow(ORE).made;
    plain.step_ticks(TPM * 6);
    let base = plain.freight().unwrap().flow(ORE).made - before;
    let more = |target, what, own| (made(target, what, own) - before) / base;
    let mines = "farm-mine-production";
    assert!((more(Target::Game, mines, false) - 2.0).abs() < 0.05);
    assert!((more(Target::Game, "factory-production", false) - 1.0).abs() < 0.05);
    assert!((more(Target::AllCompanies, mines, false) - 1.0).abs() < 1e-6);
    assert!((more(Target::AllCompanies, mines, true) - 2.0).abs() < 0.05);
    // Of the country the mine stands in.
    assert!((more(Target::Territories, mines, false) - 2.0).abs() < 0.05);
    let mut there = list(Target::Territories, vec![percent(mines, 100)]);
    there.territory = 2;
    let mut session = game(vec![event(1, at, there)]);
    session.step_ticks(TPM * 6);
    let abroad = session.freight().unwrap().flow(ORE).made - before;
    assert!((abroad / base - 1.0).abs() < 1e-6);
}

#[test]
fn a_freight_state_with_effects_goes_on_from_its_text() {
    let effects = vec![
        percent("all-cargo-production", 20),
        of("Tools", effect(Action::CargoPrice(2), -30)),
        set(Action::EconomyState, 4),
    ];
    let one = event(1, Trigger::CompanyStarted, list(Target::Game, effects));
    let two = event(
        2,
        Trigger::CompanyStarted,
        list(Target::Territories, vec![percent("factory-production", 5)]),
    );
    let mut session = game(vec![one, two]);
    session.step_ticks(TPM * 2);
    let mut one = session.freight().unwrap().clone();
    let state = one.state();
    assert!(state.contains("\neconomy 4\n") && state.contains("\noutput 1 2 "));
    let map = one.map().clone();
    let mut again = engine::freight::Freight::resume(map, &state).expect("resumed");
    assert_eq!(again.state(), state);
    one.advance_month();
    again.advance_month();
    assert_eq!(again.state(), one.state());
    let cut = state.replace("\nprices ", "\nprices 0 ");
    let map = one.map().clone();
    assert!(engine::freight::Freight::resume(map, &cut).is_err());
}

#[test]
fn building_running_and_rights_cost_what_events_say() {
    let effects = vec![
        percent("station-build-cost", -10),
        percent("track-cost", -50),
        percent("engine-cost", 20),
        percent("steam-engine-cost", 50),
        percent("industry-buy-build-cost", -25),
        percent("territory-access-cost", -75),
        percent("engine-maintenance", 100),
    ];
    let boot = game(vec![event(
        1,
        Trigger::CompanyStarted,
        list(Target::HumanCompanies, effects),
    )]);
    let plain = game(Vec::new());
    assert_eq!(boot.station_cost(), Some(45_000.0));
    let line = [MINE_AT, [1600.0, 1500.0]];
    let half = boot.track_cost(&line) / plain.track_cost(&line);
    assert!((half - 0.5).abs() < 0.001, "{half}");
    let offer = &boot.on_sale().unwrap()[0];
    assert_eq!((offer.price, offer.upkeep), (18_000.0, 12_000.0));
    let usual = plain.check_buy_industry(0).unwrap() as f64;
    assert_eq!(boot.check_buy_industry(0), Ok((usual * 0.75) as i64));
    let one = &boot.industries_to_build()[0];
    assert_eq!(boot.industry_cost(one), 168_750);
    assert_eq!(boot.check_access(2), Ok(75_000));

    let mut session = boot.clone();
    railway(&mut session);
    let paid = CASH - session.player().cash;
    let assets = session.assets();
    assert_eq!(assets.stations, 90_000.0);
    assert_eq!(assets.stations + assets.track, paid);
    assert_eq!(assets.book_value(), CASH);
    train(&mut session, 1, &[MINE, TOWN]);
    let built = 0.05 * paid;
    assert!((session.yearly_upkeep() - built - 12_000.0).abs() < 1e-6);
    order(
        &mut session,
        SessionOrder::BuildTracksideStation {
            at: [1700.0, 2300.0],
            heading: 0.0,
            size: Default::default(),
        },
    );
    assert_eq!(session.assets().stations, 135_000.0);
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.assets().stations, 90_000.0);
    session.step_ticks(TPM * 3);
    replays(&boot, &session);
}

#[test]
fn upkeep_of_track_and_of_stations_changes_apart_and_only_from_then_on() {
    let dear = event(
        1,
        Trigger::MonthEnd,
        list(
            Target::Game,
            vec![
                percent("track-maintenance", 100),
                percent("station-maintenance", -50),
            ],
        ),
    );
    let mut session = game(vec![dear]);
    railway(&mut session);
    let assets = session.assets();
    let before = session.yearly_upkeep();
    assert_eq!(before, 0.05 * (assets.track + assets.stations));
    session.step_ticks(TPM);
    let after = session.yearly_upkeep();
    assert_eq!(after, 0.05 * (assets.track * 2.0 + assets.stations * 0.5));
}

#[test]
fn a_train_that_runs_is_quicker_from_the_moment_an_event_makes_it_so() {
    let quick = event(
        1,
        Trigger::MonthEnd,
        list(
            Target::Tested,
            vec![percent("engine-speed", 50), percent("steam-speed", -50)],
        ),
    );
    let mut session = game(vec![quick]);
    railway(&mut session);
    train(&mut session, 1, &[MINE, TOWN]);
    let speed = |session: &Session| {
        let trains = session.trains();
        let trip = trains[0].trip.expect("it runs");
        trip.movement.cruise
    };
    session.step_ticks(5);
    let before = speed(&session);
    session.step_ticks(TPM);
    assert!((speed(&session) / before - 0.75).abs() < 1e-9);
    assert_eq!(session.on_sale().unwrap()[0].top_speed, 15.0);
    // The next trip too.
    session.step_ticks(TPM * 4);
    assert!((speed(&session) / before - 0.75).abs() < 1e-9);
}

#[test]
fn rights_are_given_and_taken_and_an_economy_set_moves_prices() {
    let mut give = event(
        1,
        Trigger::WeekEnd,
        list(
            Target::Tested,
            vec![Effect {
                operation: Operation::Flag,
                ..effect(Action::TerritoryAccess, 1)
            }],
        ),
    );
    give.territory = Filter::One(2);
    let boom = event(
        2,
        Trigger::MonthEnd,
        list(Target::Tested, vec![set(Action::EconomyState, 0)]),
    );
    let mut session = game(vec![give, boom]);
    assert_eq!(session.has_access(2), Some(false));
    session.step_ticks(TPM / 4);
    assert_eq!(session.has_access(2), Some(true));
    let track = session.track_per_unit();
    assert_eq!(session.economy_state(), Some(2));
    session.step_ticks(TPM);
    assert_eq!(session.economy_state(), Some(0));
    assert_eq!(session.freight().unwrap().economy(), 0);
    let less = session.track_per_unit() / track;
    assert!((less - 0.8).abs() < 0.001, "{less}");
}

/// Twice a year from the second on it may move, and the player is told.
#[test]
fn the_economy_moves_by_itself_and_says_so() {
    let boot = game(Vec::new());
    let mut session = boot.clone();
    session.step_ticks(TPM * 13);
    assert!(session.news().is_empty());
    session.step_ticks(TPM * 12 * 40);
    let mut state = 2;
    assert!(session.news().len() > 5);
    for said in session.news() {
        let Voice::Economy { from, to } = said.voice else {
            panic!("no event");
        };
        assert_eq!((from, from.abs_diff(to)), (state, 1));
        assert!(matches!(said.date.month, 2 | 8));
        state = to;
    }
    assert_eq!(session.economy_state(), Some(state));
    replays(&boot, &session);
}

#[test]
fn an_event_puts_up_buildings_near_its_place() {
    let smithies = Effect {
        operation: Operation::Build,
        site: Some(Site {
            count: 3,
            x: 30,
            y: 25,
            radius: 6,
        }),
        ..of("smithy", effect(Action::AddBuilding(4), 0))
    };
    let unknown = Effect {
        name: Some(b"Castle".to_vec()),
        ..smithies.clone()
    };
    let boot = game(vec![event(
        1,
        Trigger::MonthEnd,
        list(Target::Game, vec![smithies, unknown]),
    )]);
    let mut session = boot.clone();
    session.step_ticks(TPM);
    let built = session.industries().split_off(1);
    assert_eq!(built.len(), 3);
    for one in &built {
        assert_eq!((one.kind.as_str(), one.owned), ("Smithy", None));
        let away = (one.at[0] / 92.0 - 30.0).hypot(one.at[1] / 92.0 - 25.0);
        assert!(away <= 6.0, "{away}");
    }
    let said = &session.news()[0];
    let left: Vec<String> = said.left_out.iter().map(|one| one.name()).collect();
    assert_eq!(left, ["add-building Castle"]);
    session.step_ticks(TPM);
    replays(&boot, &session);
}

#[test]
fn what_the_engine_has_nothing_for_is_named_and_changes_nothing() {
    let effects = vec![
        percent("fuel-cost", 30),
        of("Mail", effect(Action::CargoProduction(3), 50)),
        effect(Action::HumanControl, 1),
        effect(Action::PlayerCash, 100_000),
        percent("track-cost", 0),
    ];
    let odd = event(1, Trigger::MonthEnd, list(Target::Tested, effects));
    let mut session = game(vec![odd]);
    session.step_ticks(TPM);
    let named = [
        "cargo-production Mail",
        "fuel-cost",
        "human-control",
        "player-cash",
    ];
    let left = session.left_out().expect("a game with events");
    assert_eq!(left.keys().collect::<Vec<_>>(), named);
    assert_eq!(session.news()[0].left_out.len(), 4);
    assert_eq!(session.player().cash, CASH);
}

/// An industry the company owns is a building like any other: what it stood at is a loss of
/// the year's industry profits (`0x0040e21f`), and nobody can buy what is gone.
#[test]
fn an_industry_that_an_event_destroys_leaves_the_books() {
    let quake = |what| {
        let all = list(
            Target::HumanCompanies,
            vec![effect(Action::Destroy(what), 1)],
        );
        let mut boot = game(vec![event(1, Trigger::MonthEnd, all)]);
        order(&mut boot, SessionOrder::BuyIndustry { works: 0 });
        boot
    };
    let mut kept = quake(Belongings::Stations);
    let mut session = quake(Belongings::Buildings);
    let paid = session.industry(0).and_then(|one| one.owned).expect("ours");
    kept.step_ticks(TPM);
    session.step_ticks(TPM);
    assert_eq!(
        (kept.industries_owned(), session.industries_owned()),
        (1, 0)
    );
    assert!(session.industry(0).is_none());
    let standing = |session: &Session| session.freight().unwrap().standing().count();
    assert_eq!(
        standing(&session) + 1,
        standing(&kept),
        "and no other building"
    );
    let profit = |session: &Session| session.industry_profit(true).expect("industry");
    assert_eq!(profit(&session), profit(&kept) - paid);
    assert_eq!(session.player().cash, kept.player().cash);
    let before = session.state_digest();
    let again = session.apply(SessionOrder::BuyIndustry { works: 0 });
    assert!(again.is_err() && session.state_digest() == before);
    session.step_ticks(TPM);
}

/// An earthquake is only seen, and the price of electric track is asked for and thrown away
/// (`docs/evidence/event-property-v1.md`): neither is called missing, and nothing differs.
#[test]
fn what_the_original_does_nothing_with_is_not_called_left_out() {
    let game_of = |effects| {
        let odd = event(1, Trigger::MonthEnd, list(Target::Game, effects));
        let mut session = game(vec![odd]);
        session.step_ticks(TPM);
        session
    };
    let quakes = (0..4).map(|strength| effect(Action::Earthquake(strength), 1));
    let mut effects: Vec<Effect> = quakes.collect();
    effects.push(percent("electric-track-cost", -30));
    let (shaken, quiet) = (game_of(effects), game_of(Vec::new()));
    assert!(shaken.left_out().is_some_and(|left| left.is_empty()));
    assert!(shaken.news()[0].left_out.is_empty());
    assert_eq!(shaken.player(), quiet.player());
    assert_eq!(shaken.industries(), quiet.industries());
}

/// Changes of an object only once: the last change is remembered, so with one kind
/// a second test does nothing, and with two both are made again.
#[test]
fn a_change_made_once_for_an_object_is_remembered_by_its_last_kind() {
    let start = |kinds: &[(i32, &'static str)]| {
        let effects = kinds.iter().map(|(kind, what)| Effect {
            kind: *kind,
            ..percent(what, 10)
        });
        let mut effects = list(Target::Game, effects.collect());
        effects.once_per_object = true;
        let mut one = event(1, Trigger::CompanyStarted, effects);
        // It is tested for two countries.
        (one.once, one.territory) = (false, Filter::All);
        game(vec![one]).state_line()
    };
    assert!(start(&[(61, "track-cost")]).contains("track-cost 10\n"));
    let both = start(&[(61, "track-cost"), (62, "graded-track-cost")]);
    assert!(both.contains(" track-cost 20\n") && both.contains("graded-track-cost 20\n"));
}

/// A choice at the founding and what follows from it: its own effects, the events
/// after a choice and the rest of the moment.
fn asking() -> Vec<ScenarioEvent> {
    let first = list(
        Target::Tested,
        vec![
            effect(Action::CompanyCash, -100_000),
            set(Action::Variable(Owner::Game, 1), 1),
        ],
    );
    let second = list(
        Target::Tested,
        vec![set(Action::Variable(Owner::Game, 1), 2)],
    );
    let ask = choice(5, Trigger::MonthEnd, vec![first, second]);
    // It stands after the choice, and only sees the first answer.
    let mut follows = event(
        6,
        Trigger::MonthEnd,
        list(Target::Tested, vec![effect(Action::CompanyCash, 7)]),
    );
    follows.conditions = vec![
        when(Measure::Variable(Owner::Game, 1), Comparison::Equal, 1),
        when(Measure::ForceCompanies, Comparison::Equal, 1),
    ];
    let mut after = event(
        7,
        Trigger::AfterChoice,
        list(Target::Tested, vec![effect(Action::CompanyCash, 11)]),
    );
    after.conditions = follows.conditions.clone();
    let begins = event(
        8,
        Trigger::MonthBeginning,
        list(Target::Tested, vec![effect(Action::CompanyCash, 13)]),
    );
    vec![ask, follows, after, begins]
}

#[test]
fn a_choice_stops_the_clock_until_it_is_answered() {
    let boot = game(asking());
    let mut session = boot.clone();
    session.step_ticks(TPM * 3);
    assert_eq!(session.tick(), TPM, "it waits where it was asked");
    let asked = session.asked().expect("a choice is open");
    assert_eq!((asked.event.id, asked.answers), (5, 2));
    assert_eq!(answers(asked.event), 2);
    assert!(!session.finished());
    session.step();
    assert_eq!(session.tick(), TPM);
    // Nothing after it has happened: not even that the month begins.
    assert_eq!(session.player().cash, CASH);
    // Two things of the clock wait behind it, and the trains' bill where it is weekly.
    for (trains, wait) in [(2, 2), (TRAINS_VERSION, 3)] {
        let mut session = game_with(None, trains, asking());
        session.step_ticks(TPM);
        let open = session.state_line();
        let asked = format!("\nasked 5 1840 1 {wait} ");
        assert!(open.contains(&asked), "{open}");
    }

    // Nothing else is done before the answer, and no wrong answer is one.
    let before = session.state_digest();
    let refused = |session: &mut Session, order| match session.apply(order) {
        Err(Refusal::Choice(refusal)) => refusal,
        other => panic!("{other:?}"),
    };
    let build = SessionOrder::BuildStation {
        at: MINE_AT,
        heading: 0.0,
    };
    let open = ChoiceRefusal::Open { event: 5 };
    assert_eq!(refused(&mut session, build), open);
    let none = ChoiceRefusal::NoSuchAnswer { answers: 2 };
    assert_eq!(refused(&mut session, answer(5, 0)), none);
    assert_eq!(refused(&mut session, answer(5, 3)), none);
    let other = ChoiceRefusal::AnotherEvent { asked: 5 };
    assert_eq!(refused(&mut session, answer(6, 1)), other);
    assert_eq!(session.state_digest(), before, "a refusal changes nothing");

    let mut other = session.clone();
    order(&mut session, answer(5, 1));
    assert_eq!(session.tick(), TPM);
    assert_eq!(session.player().cash, CASH - 100_000.0 + 7.0 + 11.0 + 13.0);
    assert_eq!(session.news()[0].answer, Some(1));
    let voices: Vec<_> = session.news().iter().map(|said| said.voice).collect();
    assert_eq!(voices, [5, 6, 7, 8].map(Voice::Event));
    order(&mut other, answer(5, 2));
    assert_eq!(other.player().cash, CASH + 13.0);

    let none = ChoiceRefusal::NoneOpen;
    assert_eq!(refused(&mut session, answer(5, 1)), none);
    session.step_ticks(TPM * 2);
    assert_eq!(session.tick(), TPM * 3);
    replays(&boot, &session);
}

/// A game kept while a choice is open opens with it, and one whose log lacks the
/// answer says why it cannot go on.
#[test]
fn a_game_kept_at_a_choice_opens_at_it() {
    let boot = game(asking());
    let mut session = boot.clone();
    order(
        &mut session,
        SessionOrder::BuildStation {
            at: MINE_AT,
            heading: 0.0,
        },
    );
    session.step_ticks(TPM * 2);
    let opened = Session::replay(boot.clone(), session.orders(), session.tick()).expect("opens");
    assert_eq!(opened.asked(), session.asked());
    assert_eq!(opened.state_digest(), session.state_digest());
    let on = |mut session: Session| {
        order(&mut session, answer(5, 2));
        session.step_ticks(TPM);
        session.state_digest()
    };
    assert_eq!(on(opened), on(session.clone()));
    let stuck = Session::replay(boot, session.orders(), TPM * 2);
    assert!(matches!(
        stuck,
        Err(ReplayError::ChoiceOpen { event: 5, .. })
    ));
}

#[test]
fn two_choices_at_the_founding_are_asked_one_after_another() {
    let nothing = || list(Target::Tested, Vec::new());
    let price = |value| {
        let mut one = percent("track-cost", value);
        one.lasts = Some((0, 2));
        list(Target::Tested, vec![one])
    };
    let first = choice(1, Trigger::CompanyStarted, vec![price(-50), nothing()]);
    let second = choice(2, Trigger::CompanyStarted, vec![nothing(), nothing()]);
    let boot = game(vec![first, second]);
    assert_eq!(boot.asked().map(|asked| asked.event.id), Some(1));
    let usual = boot.track_per_unit();
    let mut session = boot.clone();
    session.step_ticks(100);
    assert_eq!(session.tick(), 0);
    order(&mut session, answer(1, 1));
    assert_eq!(session.asked().map(|asked| asked.event.id), Some(2));
    assert!((session.track_per_unit() / usual - 0.5).abs() < 0.001);
    order(&mut session, answer(2, 2));
    assert_eq!(session.asked(), None);
    // From the first day of January to the first of March.
    session.step_ticks(TPM * 2 - 1);
    assert!((session.track_per_unit() / usual - 0.5).abs() < 0.001);
    session.step();
    assert_eq!(session.track_per_unit(), usual);
    replays(&boot, &session);
}

#[test]
fn a_medal_behind_a_choice_is_judged_and_won() {
    let gold = Verdict::Won(Medal::Gold);
    let mut win = event(
        3,
        Trigger::MonthEnd,
        list(Target::Tested, vec![effect(Action::Win(Medal::Gold), 1)]),
    );
    win.conditions = vec![when(
        Measure::Variable(Owner::Game, 1),
        Comparison::Equal,
        2,
    )];
    let mut events = asking();
    events.push(win);
    let session = plain().with_rules(rules(events.clone())).expect("rules");
    assert!(!session.can_judge(gold), "a game that asks no choice");
    let mut session = game(events);
    assert!(session.can_judge(gold));
    session.step_ticks(TPM);
    order(&mut session, answer(5, 2));
    assert!(matches!(session.outcome(), Outcome::Medal { .. }));
}

#[test]
fn a_number_at_random_is_the_same_in_a_replay_and_none_where_one_only_looks() {
    let mut lucky = event(
        1,
        Trigger::WeekEnd,
        list(Target::Tested, vec![effect(Action::CompanyCash, 1)]),
    );
    lucky.once = false;
    lucky.conditions = vec![
        when(Measure::Random(100), Comparison::AtLeast, 61),
        when(Measure::ForceCompanies, Comparison::Equal, 1),
    ];
    let boot = game(vec![lucky]);
    let mut session = boot.clone();
    session.step_ticks(TPM * 60);
    let times = session.player().cash - CASH;
    // 40 in 100 of 240 weeks.
    assert!((70.0..125.0).contains(&times), "{times}");
    replays(&boot, &session);
    let before = session.state_digest();
    session.status_page();
    session.standing(Verdict::Lost);
    assert_eq!(session.state_digest(), before);
}

#[test]
fn a_text_has_the_values_of_the_moment_after_its_effects() {
    let mut told = event(
        1,
        Trigger::MonthEnd,
        list(Target::Tested, vec![effect(Action::CompanyCash, 5)]),
    );
    told.text = b"[10124] has [10014] in [10007], [10026] and [10027~~20004].".to_vec();
    told.headline = b"[10003]".to_vec();
    let mut page = event(2, Trigger::StatusPage, list(Target::Tested, Vec::new()));
    page.display = Display::Status;
    page.text = b"Cash [10014]".to_vec();
    page.conditions = vec![when(Measure::ForceCompanies, Comparison::Equal, 1)];
    let mut session = game(vec![told, page]);
    session.step_ticks(TPM);
    let said = &session.news()[0];
    let values = [None, Some(1_000_005), Some(1840), None, Some(0), Some(1)];
    assert_eq!(said.values, values);
    assert_eq!(said.date.to_string(), "January 1840");
    // The status page is not news, and is as things are now.
    assert_eq!(session.news().len(), 1);
    let page = session.status_page();
    assert_eq!(page[0].voice, Voice::Event(2));
    assert_eq!(page[0].values, [Some(1_000_005)]);
}

/// After the medal the rules are silent, but what was for a time still ends.
#[test]
fn what_lasts_for_a_time_ends_after_the_scenario_is_decided() {
    let short = vec![
        effect(Action::Win(Medal::Gold), 1),
        lasting(0, 2, percent("track-cost", 50)),
    ];
    let win = event(1, Trigger::MonthEnd, list(Target::Tested, short));
    let later = event(
        2,
        Trigger::YearEnd,
        list(Target::Tested, vec![effect(Action::CompanyCash, 1)]),
    );
    let mut session = game(vec![win, later]);
    let usual = session.track_per_unit();
    session.step_ticks(TPM);
    assert!(session.track_per_unit() > usual * 1.4);
    session.step_ticks(TPM * 2);
    assert_eq!(session.track_per_unit(), usual);
    session.step_ticks(TPM * 12);
    assert_eq!(session.player().cash, CASH);
}

/// A company lays as many pieces of track as the map's events let it (#427, effect 16).
#[test]
fn a_map_can_limit_how_much_track_is_laid() {
    let limited = |value: Option<i32>| {
        let set_it = value.map(|value| {
            let effects = vec![set(Action::CompanyTrackPiecesBuildable, value)];
            event(0, Trigger::CompanyStarted, list(Target::Tested, effects))
        });
        let more = vec![effect(Action::CompanyTrackPiecesBuildable, 25)];
        let mut yearly = event(1, Trigger::YearEnd, list(Target::Tested, more));
        yearly.once = false;
        plain()
            .with_trains()
            .and_then(|session| session.with_events())
            .and_then(|session| session.with_track_limit())
            .and_then(|session| {
                session.with_rules(rules(set_it.into_iter().chain([yearly]).collect()))
            })
            .expect("a limited game")
    };
    // A company begins with fifty (`0x00428420`), or with what an event gives it.
    assert_eq!(limited(None).track_left(), Some(50));
    let boot = limited(Some(35));
    let mut session = boot.clone();
    assert_eq!(session.track_left(), Some(35));
    let path = |long: f64| BuildTrackPath {
        points: vec![[1_000.0, 500.0], [1_000.0 + long, 500.0]],
        joins: [None, None],
    };
    let double = Laying {
        double: true,
        ..Laying::default()
    };
    // Twenty pieces, and two for each where they are double.
    let long = 660.0;
    let refused = Refusal::Track(Track::NoTrackLeft {
        needed: 40,
        left: 35,
    });
    let order = session.order_for(path(long), double);
    assert_eq!(session.apply(order), Err(refused));
    session
        .apply(SessionOrder::BuildTrackPath(path(long)))
        .unwrap();
    assert_eq!(session.track_left(), Some(15));
    // A second track takes one more for each, and is refused where there are too few.
    let stretch = |to| {
        vec![Stretch {
            path: 0,
            from: 0,
            to,
        }]
    };
    let (needed, left) = (20, 15);
    let refused = DoubleRefusal::NoTrackLeft { needed, left };
    assert_eq!(session.check_double(&stretch(19)), Err(refused));
    let stretches = stretch(9);
    session
        .apply(SessionOrder::DoubleTrack { stretches })
        .unwrap();
    // The last of the ten is one between, which counts once.
    assert_eq!(session.track_left(), Some(6));
    // A station's own track takes some too.
    let at = [2_400.0, 1_400.0];
    let (needed, left) = (8, 6);
    let refused = StationRefusal::NoTrackLeft { needed, left };
    assert_eq!(session.check_trackside_station(at, 0.0), Err(refused));
    // What is undone or taken down is given back.
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert_eq!(session.track_left(), Some(15));
    let gone = SessionOrder::TakeDownTrack {
        stretches: stretch(4),
    };
    session.apply(gone).unwrap();
    assert_eq!(session.track_left(), Some(20));
    // The year's end brings more.
    session.step_ticks(12 * TPM);
    assert_eq!(session.track_left(), Some(45));
    let again = Session::replay(boot.clone(), session.orders(), session.tick()).unwrap();
    assert_eq!(again.state_digest(), session.state_digest());
    assert!(session.left_out().is_some_and(|left| left.is_empty()));
    // A game without the rule is another game, builds as it likes, and names the effect.
    let free = game(vec![event(
        0,
        Trigger::CompanyStarted,
        list(
            Target::Tested,
            vec![set(Action::CompanyTrackPiecesBuildable, 35)],
        ),
    )]);
    assert_eq!(free.track_left(), None);
    let left_out = free.left_out().expect("events");
    assert_eq!(left_out.get("track-pieces-buildable"), Some(&1));
}

/// What an event does as a month of 1840 begins, once for the whole game.
fn in_month(id: usize, month: i32, effect: Effect) -> ScenarioEvent {
    let effects = list(Target::Game, vec![effect]);
    let mut one = event(id, Trigger::MonthBeginning, effects);
    one.conditions = vec![when(Measure::CurrentMonth, Comparison::Equal, month)];
    one
}

/// The case that both original programs have played, month by month from January to
/// August (`docs/evidence/event-case-v1.md`): variable 1 is set for two months, 2 added
/// to, 3 set again while it is still set, and the economy is set to -1 in April.
#[test]
fn events_go_as_both_programs_played_them() {
    let variable = |number| Action::Variable(Owner::Game, number);
    let events = || {
        vec![
            in_month(1, 2, set(variable(1), 5)),
            in_month(2, 2, set(variable(2), 5)),
            in_month(3, 2, set(variable(3), 5)),
            in_month(4, 3, lasting(0, 2, set(variable(1), 9))),
            in_month(5, 3, lasting(0, 2, effect(variable(2), 4))),
            in_month(6, 3, lasting(0, 2, set(variable(3), 9))),
            in_month(7, 4, lasting(0, 2, set(variable(3), 9))),
            in_month(8, 4, set(Action::EconomyState, -1)),
        ]
    };
    let by_1_05 = [
        [0, 5, 9, 9, 0, 0, 0, 0],
        [0, 5, 9, 9, 5, 5, 5, 5],
        [0, 5, 9, 9, 0, 0, 0, 0],
        [2, 2, 2, 2, 2, 2, 2, 2],
    ];
    let by_1_06 = [
        [0, 5, 9, 9, 5, 5, 5, 5],
        [0, 5, 9, 9, 5, 5, 5, 5],
        [0, 5, 9, 9, 5, 9, 9, 9],
        [2, 2, 2, 0, 0, 0, 0, 0],
    ];
    // Version 1 had none of this yet, and keeps to it.
    for (community, expected) in [
        (None, by_1_05),
        (Some(1), by_1_05),
        (Some(2), by_1_06),
        (Some(3), by_1_06),
        (Some(4), by_1_06),
    ] {
        let boot = game_by(community, events());
        let mut session = boot.clone();
        let mut seen = [[0; 8]; 4];
        for month in 0..8 {
            if month > 0 {
                session.step_ticks(TPM);
            }
            let state = session.state_line();
            for (number, row) in seen.iter_mut().take(3).enumerate() {
                let name = format!("variable 0 0 {} ", number + 1);
                let line = state.lines().find_map(|line| line.strip_prefix(&name));
                row[month] = line.map_or(0, |value| value.parse().expect("a number"));
            }
            seen[3][month] = session.economy_state().expect("an economy") as i32;
        }
        assert_eq!(seen, expected, "{community:?}");
        replays(&boot, &session);
    }
}

/// An event holds for each of two territories, and changes the game only once. 1.05
/// takes it back twice, 1.06 as often as it was done (`0x004d60da`).
#[test]
fn what_was_held_back_is_not_taken_back_in_1_06() {
    for (community, left) in [(None, -4), (Some(1), -4), (Some(2), 0)] {
        let change = lasting(0, 2, effect(Action::Variable(Owner::Game, 1), 4));
        let mut both = in_month(1, 2, change);
        both.effects[0].once_per_object = true;
        both.once = false;
        both.territory = Filter::All;
        both.conditions
            .push(when(Measure::ForceTerritories, Comparison::Equal, 1));
        let boot = game_by(community, vec![both]);
        let mut session = boot.clone();
        session.step_ticks(TPM);
        assert!(session.state_line().contains("variable 0 0 1 4\n"));
        session.step_ticks(TPM * 2);
        let ends = format!("variable 0 0 1 {left}\n");
        assert!(session.state_line().contains(&ends), "{community:?}");
        replays(&boot, &session);
    }
}
