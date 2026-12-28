//! Another company beside the player's, over the mine and the town of the other train tests:
//! its books, its railway, who holds its shares, and a game with it. No one file of tests uses
//! all of it.
#![allow(dead_code)]

use std::collections::BTreeMap;

use engine::market::{Market, Model};
use engine::money::{Opening, MONEY_VERSION};
use engine::pull::{Car, Engine, Stock};
use engine::rivals::Rivals;
use engine::rules::Rules;
use engine::session::{CompanyNews, RivalView, ScenarioRules, Session, Voice, RULES_VERSION};
use engine::standing::{Railway, Railways};
use engine::territory::{Territories, Territory};
use rt3_kit::companies::{Finance, Founding, Line, MONTH_MINUTES};
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory as Filter, Tested, Trigger,
};
use rt3_kit::money::Bars;
use rt3_kit::rivals::{self as kit, Company, Rival};
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;

use crate::old_line::*;
use crate::ore::*;

pub const YEAR: u64 = 12 * TPM;
pub const OTHERS: u32 = 2;

/// The books of a company of 1835 with so much cash and the old line in them.
pub fn books(cash: f64) -> Finance {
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
pub fn others(cash: f64) -> kit::Rivals {
    kit::Rivals {
        player_company: 3,
        companies: vec![Company {
            id: OTHERS,
            name: "Old Line".to_string(),
            books: books(cash),
            chairman: None,
            leans: 0.0,
        }],
        players: vec![Rival {
            id: 2,
            name: "A Holder".to_string(),
            cash: 20_000,
            held: vec![(OTHERS, 3_000)],
            character: 0,
        }],
        bars: kit::Bars::default(),
        ..kit::Rivals::default()
    }
}

/// The same run by that player.
pub fn chaired(cash: f64) -> kit::Rivals {
    let mut all = others(cash);
    all.companies[0].chairman = Some(2);
    all
}

pub fn market() -> Market {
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

pub fn stock() -> Stock {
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
        extras: Default::default(),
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
pub fn lands() -> Territories {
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

pub fn old_railway() -> Railway {
    Railway {
        company: OTHERS,
        ..old_line()
    }
}

/// A game with the map's events in which the railway is another's. Without `rivals` that
/// one does nothing.
pub fn begun(rivals: Option<kit::Rivals>, railway: Railway, events: Vec<ScenarioEvent>) -> Session {
    let rivals = rivals.map(|rivals| Rivals::new(rivals).expect("one is there"));
    begun_beside(rivals, railway, events)
}

pub fn begun_beside(
    rivals: Option<Rivals>,
    railway: Railway,
    events: Vec<ScenarioEvent>,
) -> Session {
    let bars = Bars::default();
    begun_with((100_000, bars), rivals, railways_of(railway), events)
}

pub fn railways_of(other: Railway) -> Railways {
    Railways {
        others: vec![other],
        ..Railways::default()
    }
}

/// The same by a player with so much money on a map with some bars, and such railways.
pub fn begun_with(
    purse: (i64, Bars),
    rivals: Option<Rivals>,
    railways: Railways,
    events: Vec<ScenarioEvent>,
) -> Session {
    begun_from(boot(), purse, rivals, railways, events)
}

/// The same from a start of one's own.
pub fn begun_from(
    boot: Session,
    purse: (i64, Bars),
    rivals: Option<Rivals>,
    railways: Railways,
    events: Vec<ScenarioEvent>,
) -> Session {
    begun_by(MONEY_VERSION, boot, purse, rivals, railways, events)
}

/// The same by the rules of money of a version.
pub fn begun_by(
    version: u32,
    boot: Session,
    (cash, bars): (i64, Bars),
    rivals: Option<Rivals>,
    railways: Railways,
    events: Vec<ScenarioEvent>,
) -> Session {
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
        cash,
        company: None,
        railway: false,
        bars,
    };
    boot.with_pull(stock())
        .and_then(|session| session.with_territories(lands()))
        .and_then(|session| session.with_market(market()))
        .and_then(Session::with_events)
        .and_then(|session| session.with_money_of(money, version))
        .and_then(|session| session.with_railways(railways))
        .and_then(|session| match rivals {
            Some(rivals) => session.with_rivals(rivals),
            None => Some(session),
        })
        .and_then(|session| session.with_rules(rules))
        .expect("a game")
}

pub fn game(rivals: kit::Rivals) -> Session {
    begun(Some(rivals), old_railway(), Vec::new())
}

pub fn only(session: &Session) -> RivalView<'_> {
    let mut all = session.rivals();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

pub fn told(session: &Session) -> Vec<CompanyNews> {
    let news = session.news().iter();
    news.filter_map(|said| match said.voice {
        Voice::Company(news) => Some(news),
        _ => None,
    })
    .collect()
}

pub fn event(id: usize, trigger: Trigger, if_: Vec<Condition>, does: Vec<Effect>) -> ScenarioEvent {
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

pub fn asks(measure: Measure, comparison: Comparison, value: i32) -> Condition {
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

pub fn effect(action: Action, value: i32) -> Effect {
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
