//! Another company that does business (#429), made up over the mine and the town of the
//! other train tests: its trains run on its own railway by the player's rules, it has books
//! and a month's turn of its own, it can end, and events and rules know it.

mod old_line;
mod ore;

use std::collections::BTreeMap;

use engine::market::{Market, Model};
use engine::money::Opening;
use engine::pull::{Car, Engine, Stock};
use engine::rivals::Rivals;
use engine::rules::{Rules, Verdict};
use engine::session::{
    CompanyNews, Outcome, RivalView, ScenarioRules, Session, SessionOrder, Voice, RULES_VERSION,
};
use engine::standing::{Railway, Railways};
use engine::territory::{Territories, Territory};
use old_line::*;
use ore::*;
use rt3_kit::companies::{Finance, Founding, Line, MONTH_MINUTES};
use rt3_kit::events::kind::{Action, Belongings, Measure, Medal, Period};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory as Filter, Tested, Trigger,
};
use rt3_kit::money::Bars;
use rt3_kit::rivals::{self as kit, Company, Rival};
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;

const YEAR: u64 = 12 * TPM;
const OTHERS: u32 = 2;

/// The books of a company of 1835 with so much cash and the old line in them.
fn books(cash: f64) -> Finance {
    let minutes = 1835 * 12 * MONTH_MINUTES;
    let mut books = Finance::founded(OTHERS, 1835, minutes, &Founding::of(100_000));
    books.chairman = 0;
    books.set_balance(Line::Cash, cash);
    books.set_balance(Line::Track, 400_000.0);
    books.set_balance(Line::Stations, 180_000.0);
    books.set_balance(Line::Trains, 30_000.0);
    books
}

/// One company that nobody runs, and a player without money for one of their own.
fn others(cash: f64) -> kit::Rivals {
    kit::Rivals {
        player_company: 3,
        companies: vec![Company {
            id: OTHERS,
            name: "Old Line".to_string(),
            books: books(cash),
            chairman: None,
        }],
        players: vec![Rival {
            id: 2,
            name: "A Holder".to_string(),
            cash: 20_000,
            held: vec![(OTHERS, 3_000)],
            character: 0,
        }],
        bars: kit::Bars::default(),
        building: kit::Building::default(),
    }
}

/// The same run by that player.
fn chaired(cash: f64) -> kit::Rivals {
    let mut all = others(cash);
    all.companies[0].chairman = Some(2);
    all
}

fn market() -> Market {
    let model = Model {
        name: "Quick".to_string(),
        title: "Quick".to_string(),
        id: "Quick".to_string(),
        years: [1_800, 1_990],
        power: Power::Steam,
        top_speed: 40.0,
        price: 30_000.0,
        upkeep: 6_000.0,
        allowed: true,
        in_region: true,
    };
    Market {
        models: vec![model],
        any_time: false,
        trees: Trees {
            counts: vec![0; ROWS * COLS],
            cols: COLS,
        },
    }
}

fn stock() -> Stock {
    let quick = Engine {
        name: "Quick".to_string(),
        id: "Quick".to_string(),
        power: Power::Steam,
        top_speed: 40.0,
        weight: 40.0,
        free: 80.0,
        fiftieth: 4.0,
        gathers: 4,
        reliability: 5,
        fuel: 6.0,
    };
    Stock {
        engines: vec![quick],
        cars: vec![Car {
            kind: "HOPPER".to_string(),
            years: [1800, 9999],
            weight: 10.0,
        }],
        cargo: BTreeMap::from([("Ore".to_string(), "HOPPER".to_string())]),
    }
}

/// The land west of x = 1,840 and that east of it.
fn lands() -> Territories {
    let land = |id, name: &str| Territory {
        id,
        name: name.to_string(),
        restricted: false,
        price: 0,
        drawn_as: id,
    };
    let cells = (0..ROWS * COLS).map(|cell| if cell % COLS < 20 { 1 } else { 2 });
    let map = Territories::new(
        vec![land(1, "West"), land(2, "East")],
        cells.collect(),
        COLS,
    );
    map.expect("two lands")
}

fn old_railway() -> Railway {
    Railway {
        company: OTHERS,
        ..old_line()
    }
}

/// A game with the map's events in which the railway is another's. Without `rivals` that
/// one does nothing.
fn begun(rivals: Option<kit::Rivals>, railway: Railway, events: Vec<ScenarioEvent>) -> Session {
    let rivals = rivals.map(|rivals| Rivals::new(rivals).expect("one is there"));
    begun_beside(rivals, railway, events)
}

fn begun_beside(rivals: Option<Rivals>, railway: Railway, events: Vec<ScenarioEvent>) -> Session {
    let rules = ScenarioRules {
        version: RULES_VERSION,
        rules: Rules::new(Scenario {
            events,
            end_offset: 0,
        }),
        cities: BTreeMap::from([(1, "Pit".to_string()), (2, "Market".to_string())]),
        territories: vec![1, 2],
    };
    let money = Opening {
        cash: 100_000,
        company: None,
        railway: false,
        bars: Bars::default(),
    };
    boot()
        .with_pull(stock())
        .and_then(|session| session.with_territories(lands()))
        .and_then(|session| session.with_market(market()))
        .and_then(Session::with_events)
        .and_then(|session| session.with_money(money))
        .and_then(|session| {
            session.with_railways(Railways {
                others: vec![railway],
                ..Railways::default()
            })
        })
        .and_then(|session| match rivals {
            Some(rivals) => session.with_rivals(rivals),
            None => Some(session),
        })
        .and_then(|session| session.with_rules(rules))
        .expect("a game")
}

fn game(rivals: kit::Rivals) -> Session {
    begun(Some(rivals), old_railway(), Vec::new())
}

fn only(session: &Session) -> RivalView<'_> {
    let mut all = session.rivals();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

fn told(session: &Session) -> Vec<CompanyNews> {
    let news = session.news().iter();
    news.filter_map(|said| match said.voice {
        Voice::Company(news) => Some(news),
        _ => None,
    })
    .collect()
}

fn event(id: usize, trigger: Trigger, if_: Vec<Condition>, does: Vec<Effect>) -> ScenarioEvent {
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
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Filter::None,
        conditions: if_,
        effects: [list(does), list(vec![]), list(vec![]), list(vec![])],
    }
}

fn asks(measure: Measure, comparison: Comparison, value: i32) -> Condition {
    Condition {
        kind: 0,
        measure,
        comparison,
        operand: Operand::Value(value),
        join: Fold::And,
        places: [1, 2],
        cargo: None,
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

fn digest(session: &Session) -> [u8; 32] {
    session.state_digest()
}

#[test]
fn its_trains_run_on_its_own_railway_and_are_paid() {
    let mut session = game(others(100_000.0));
    let mut idle = begun(None, old_railway(), Vec::new());
    let start = only(&session);
    assert_eq!((start.trains.len(), start.stations.len()), (1, 2));
    assert_eq!(start.miles, old_line().count().pieces.div_ceil(2));
    assert_eq!((start.name, start.chairman), ("Old Line", None));
    let own = (session.player().cash, session.trains().len());
    session.step_ticks(TPM * 4);
    idle.step_ticks(TPM * 4);
    let one = only(&session);
    // It loads, is paid and burns coal, as the player's would.
    assert!(one.loads > 0.0, "it hauled something");
    let line = |line| one.books.line(line, 0).unwrap();
    assert!(line(Line::FreightRevenue) > 0.0);
    assert!(line(Line::Fuel) < 0.0 && line(Line::TrainMaintenance) < 0.0);
    assert!(line(Line::TrackMaintenance) < 0.0 && line(Line::Overhead) < 0.0);
    let trip = one.trains[0].drawn.expect("it is drawn");
    let [x, z, _] = trip.movement.position().1;
    assert!((WEST..=EAST_END[0]).contains(&x) && z == Z);
    // Nothing of it is the player's.
    assert_eq!(session.trains().len(), own.1);
    assert_eq!(session.hauled(None, Period::LifeToDate), Some(0.0));
    assert_eq!(session.player().cash, idle.player().cash);
    assert_ne!(
        session.player().cash,
        own.0,
        "their own overhead and interest"
    );
    assert!(session.built_stations().is_empty());
    // Where nobody does business it stands idle.
    assert!(idle.rivals().is_empty() && !idle.has_rivals());
}

/// The mine's ore goes to whoever's train comes first (`0x0047e9a0`): both sell from the
/// same ground.
#[test]
fn it_takes_goods_from_places_both_serve() {
    let left = |rivals: Option<kit::Rivals>| {
        let mut session = begun(rivals, old_railway(), Vec::new());
        session.step_ticks(TPM * 6);
        session.goods_at(MINE_AT, "Ore").expect("ore").loads
    };
    let (alone, shared) = (left(None), left(Some(others(100_000.0))));
    assert!(shared < alone, "{shared} of {alone}");
}

#[test]
fn it_buys_trains_for_what_its_stations_have_and_renews_old_ones() {
    let mut railway = old_railway();
    // It begins without a train: it gets one for the best way as the first month ends.
    railway.trains.clear();
    let mut session = begun(Some(others(200_000.0)), railway, Vec::new());
    assert!(only(&session).trains.is_empty());
    session.step_ticks(TPM);
    let one = only(&session);
    assert!((1..=2).contains(&one.trains.len()));
    let stops = one.trains[0].route.expect("it has a way").1.stops.len();
    assert_eq!(stops, 3, "there and back");
    let trains = one.trains.len() as f64;
    let paid = one.books.line(Line::Trains, 0).unwrap();
    assert_eq!(paid, 30_000.0 * trains);
    assert!(one.books.cash() < 200_000.0 - paid + 5_000.0);
    // One of 1805 is replaced as the first month ends, and its price is a cost.
    let mut railway = old_railway();
    railway.trains[0].bought = 1_805;
    let mut session = begun(Some(others(200_000.0)), railway, Vec::new());
    session.step_ticks(TPM);
    let one = only(&session);
    assert_eq!(one.trains[0].haul.expect("it pulls").bought, 1_840);
    assert_eq!(one.books.line(Line::MiscCosts, 0), Some(-30_000.0));
}

#[test]
fn one_that_is_overdrawn_for_a_train_borrows() {
    let mut railway = old_railway();
    railway.trains.clear();
    let mut session = begun(Some(others(-20_000.0)), railway, Vec::new());
    session.step_ticks(TPM);
    let one = only(&session);
    assert_eq!(one.books.bonds.len(), 1);
    assert!(one.books.cash() > 300_000.0);
}

/// Four years of loss end a company with a chairman, three one that nobody runs.
#[test]
fn a_company_that_fails_is_wound_up_and_its_railway_stands_idle() {
    let mut poor = others(-900_000.0);
    // The bank gives it no more, and it cannot start anew.
    poor.companies[0].books.bankruptcy_year = 1_839;
    poor.companies[0].books.yearly_overhead = 300_000;
    let mut railway = old_railway();
    railway.trains.clear();
    railway.lines.pop();
    // Without stations it can buy no train.
    railway.buildings.clear();
    let track = railway.count().pieces;
    let mut session = begun(Some(poor), railway, Vec::new());
    assert_eq!(session.others()[0].count().pieces, track);
    let mut years = 0;
    while only(&session).ended.is_none() {
        session.step_ticks(YEAR);
        years += 1;
        assert!(years < 12, "{:?}", only(&session).books.cash());
    }
    assert!(years >= 3);
    let one = only(&session);
    assert_eq!(one.ended.map(|date| date.month), Some(12));
    assert_eq!((one.trains.len(), one.share_price), (0, 0));
    assert_eq!(
        told(&session).last(),
        Some(&CompanyNews::Ended {
            company: OTHERS,
            failed: true
        })
    );
    // It is still there and in the way, and nothing more happens to its books.
    assert_eq!(session.others()[0].count().pieces, track);
    assert!(session.others_track([1_700.0, Z], 5.0).is_some());
    let cash = one.books.cash();
    session.step_ticks(TPM * 2);
    assert_eq!(only(&session).books.cash(), cash);
}

#[test]
fn an_event_ends_it_or_destroys_part_of_it() {
    let computers = |mut one: ScenarioEvent| {
        one.companies = Tested::Computer;
        one
    };
    let here = asks(Measure::CompanyId, Comparison::Equal, OTHERS as i32);
    // All of its track east of the border as the second month begins.
    let mut quake = computers(event(
        1,
        Trigger::MonthBeginning,
        vec![
            here.clone(),
            asks(Measure::ForceTerritories, Comparison::Equal, 1),
        ],
        vec![effect(Action::Destroy(Belongings::Track), 1)],
    ));
    quake.territory = Filter::One(2);
    let gift = computers(event(
        2,
        Trigger::ScenarioStart,
        vec![here.clone()],
        vec![effect(Action::CompanyCash, 50_000)],
    ));
    let end = computers(event(
        3,
        Trigger::MonthEnd,
        vec![here, asks(Measure::CurrentMonth, Comparison::Equal, 3)],
        vec![effect(Action::DeactivateCompany, 1)],
    ));
    let mut session = begun(
        Some(others(100_000.0)),
        old_railway(),
        vec![quake, gift, end],
    );
    assert_eq!(only(&session).books.cash(), 150_000.0);
    assert_eq!(session.player().cash, 1_100_000.0, "not the player's");
    let pieces = |session: &Session| session.others()[0].count();
    let before = pieces(&session);
    session.step_ticks(TPM);
    let after = pieces(&session);
    // The tunnel lies in the east, and the market with its station.
    assert!(after.pieces < before.pieces && after.tunnel == 0 && after.bridge == before.bridge);
    let one = only(&session);
    assert_eq!(one.stations.len(), 1);
    // The tower stood within two pieces of the track that went.
    assert_eq!(session.others()[0].buildings.len(), 1);
    assert!(session.others_track([2_300.0, Z], 5.0).is_none());
    assert!(session.others_track([1_000.0, Z], 5.0).is_some());
    assert!(
        session.left_out().is_some_and(BTreeMap::is_empty),
        "all of it is applied"
    );
    session.step_ticks(TPM * 2);
    assert!(only(&session).ended.is_some());
    assert_eq!(
        told(&session),
        [CompanyNews::Ended {
            company: OTHERS,
            failed: false
        }]
    );
}

/// A gold medal for the company with the highest book value, silver for the only one.
#[test]
fn rules_compare_all_companies_where_all_are_known() {
    let gold = |companies| {
        let highest = asks(Measure::CompanyBookValue, Comparison::Highest, 7);
        let win = vec![effect(Action::Win(Medal::Gold), 1)];
        let mut one = event(1, Trigger::MonthEnd, vec![highest], win);
        one.companies = companies;
        one
    };
    let alone = || {
        let count = asks(Measure::Companies, Comparison::Equal, 1);
        event(
            2,
            Trigger::YearEnd,
            vec![count],
            vec![effect(Action::Win(Medal::Silver), 1)],
        )
    };
    let by = |rivals: kit::Rivals, version| {
        let events = vec![gold(Tested::Human), alone()];
        begun_beside(Rivals::of_version(rivals, version), old_railway(), events)
    };
    let of = |rivals: kit::Rivals| by(rivals, engine::rivals::RIVALS_VERSION);
    let (first, second) = (Verdict::Won(Medal::Gold), Verdict::Won(Medal::Silver));
    // $1.1M against $0.7M: the player's is the highest, and not the only one.
    let mut session = of(others(100_000.0));
    assert!(session.can_judge(first) && session.can_judge(second));
    session.step_ticks(TPM);
    assert!(matches!(session.outcome(), Outcome::Medal { .. }));
    // Against $5.6M it is not.
    let mut session = of(others(5_000_000.0));
    session.step_ticks(YEAR);
    assert_eq!(session.outcome(), Outcome::Pending);
    let shown = session.standing(second);
    assert_eq!((shown[0].value, shown[0].holds), (Some(2), Some(false)));
    // Somebody with the money for a company of their own founds one, in a game where they do.
    let mut founder = others(100_000.0);
    founder.players[0].cash = 100_000;
    let session = of(founder.clone());
    assert!(session.can_judge(first) && session.can_judge(second));
    // In a game of the version before nobody does, and so nobody knows.
    let mut session = by(founder.clone(), 1);
    assert!(!session.can_judge(first) && !session.can_judge(second));
    session.step_ticks(YEAR);
    assert_eq!(session.outcome(), Outcome::Pending);
    // Unless the map keeps them from it.
    founder.bars.founding = true;
    assert!(by(founder, 1).can_judge(first));
}

/// What a line that asks for the highest of all players sees.
#[test]
fn players_are_compared_by_what_they_own() {
    let richest = asks(Measure::PlayerNetWorth, Comparison::Highest, 0);
    let win = vec![effect(Action::Win(Medal::Gold), 1)];
    let mut one = event(1, Trigger::MonthBeginning, vec![richest], win);
    one.players = Tested::Human;
    let run = |cash: i64| {
        let mut rivals = chaired(100_000.0);
        rivals.players[0].cash = cash;
        let mut session = begun(Some(rivals), old_railway(), vec![one.clone()]);
        assert_eq!(only(&session).chairman, Some("A Holder"));
        session.step_ticks(TPM);
        session.outcome() != Outcome::Pending
    };
    assert!(run(-100_000) && !run(5_000_000));
}

#[test]
fn a_game_with_rivals_replays_and_starts_again() {
    let mut session = game(chaired(100_000.0));
    let first = digest(&session);
    session.step_ticks(YEAR + 5);
    let track = SessionOrder::BuildTracksideStation {
        at: [1_100.0, 1_900.0],
        heading: 0.0,
    };
    order(&mut session, track);
    session.step_ticks(YEAR);
    let (end, tick) = (digest(&session), session.tick());
    assert_ne!(first, end);
    // A copy goes on alike.
    let (mut one, mut other) = (session.clone(), session.clone());
    one.step_ticks(TPM);
    for _ in 0..TPM {
        other.step();
    }
    assert_eq!(digest(&one), digest(&other));
    let orders = session.orders().to_vec();
    let again = Session::replay(game(chaired(100_000.0)), &orders, tick).expect("it replays");
    assert_eq!(digest(&again), end);
    session.reset();
    assert_eq!(digest(&session), first);
    // It is a boot input: one that stands idle, or has other books, is another game.
    let idle = begun(None, old_railway(), Vec::new());
    assert_ne!(digest(&idle), first);
    assert_ne!(digest(&game(chaired(100_001.0))), first);
}

#[test]
fn rivals_need_a_game_with_money_before_its_first_order() {
    let rivals = || Rivals::new(others(100_000.0)).expect("one is there");
    assert!(boot().with_rivals(rivals()).is_none(), "without money");
    let mut late = game(others(100_000.0));
    late.step();
    assert!(late.with_rivals(rivals()).is_none());
    let nobody = kit::Rivals::default();
    assert!(Rivals::new(nobody).is_none());
}
