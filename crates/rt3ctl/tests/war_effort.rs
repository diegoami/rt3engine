//! *War Effort* by what its events do to trains that wait without stops (#575,
//! `docs/evidence/event-property-v1.md`): the first question takes one of the player's two,
//! and the locomotives of the depots are won. It needs the installation (`RT3_HOME`) and
//! skips without it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use engine::rules::Rules;
use engine::session::{ScenarioRules, Session, SessionOrder, RULES_VERSION};
use rt3_kit::events::scenario::Operand;
use rt3ctl::session_cmd::new_map_session;

const MONTH: u64 = 30;
const DEPOTS: &str = "USRA Depot Yards";

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping War Effort");
    }
    home
}

fn trains(session: &Session) -> Vec<String> {
    let trains = session.trains().into_iter();
    trains.map(|one| one.consist.locomotive.clone()).collect()
}

fn in_the_depots(session: &Session) -> Vec<String> {
    let rivals = session.rivals();
    let depots = rivals.iter().find(|one| one.name == DEPOTS).expect(DEPOTS);
    let trains = depots.trains.iter();
    trains.map(|one| one.consist.locomotive.clone()).collect()
}

fn answer(session: &mut Session, event: usize, answer: usize) {
    assert_eq!(session.asked().map(|asked| asked.event.id), Some(event));
    let order = SessionOrder::AnswerChoice { event, answer };
    session.apply(order).expect("an answer");
}

#[test]
fn the_first_question_leaves_one_of_the_two_trains() {
    let Some(home) = home() else { return };
    let new = new_map_session(&home, "War Effort", 24, 7, true).expect("a new game");
    assert_eq!(trains(&new), ["H10 282", "EP2 Bipolar"]);
    for (choice, left) in [(1, "H10 282"), (2, "EP2 Bipolar")] {
        let mut session = new.clone();
        answer(&mut session, 2, choice);
        assert_eq!(trains(&session), [left]);
        assert!(session.left_out().is_some_and(BTreeMap::is_empty));
        assert_eq!(in_the_depots(&session).len(), 3);
    }
}

/// The map's own events but for one number: event 23 asks for 35 loads at the port, and here
/// for none, so that event 11 offers the locomotive of the second depot after a week.
#[test]
fn the_locomotive_of_a_depot_is_won() {
    let Some(home) = home() else { return };
    let map = std::fs::read(home.join("maps/War Effort.gmp")).expect("the map");
    let mut scenario = rt3_kit::events::read_scenario(&map).expect("its events");
    let asks = scenario.events.iter_mut().find(|one| one.id == 23);
    let loads = &mut asks.expect("event 23").conditions[0];
    assert_eq!(loads.operand, Operand::Value(35));
    loads.operand = Operand::Value(0);
    let territories = rt3_kit::territories::read(&map).expect("its lands");
    let rules = ScenarioRules {
        version: RULES_VERSION,
        rules: Rules::new(scenario),
        cities: BTreeMap::new(),
        territories: territories.iter().map(|one| one.id()).collect(),
    };
    let new = new_map_session(&home, "War Effort", 24, 7, true).expect("a new game");
    let mut session = new.with_rules(rules).expect("before any order");
    answer(&mut session, 2, 1);
    let books = |session: &Session| session.assets().trains;
    let before = books(&session);
    while session.asked().is_none() {
        assert!(session.tick() < MONTH, "nothing is offered");
        session.step();
    }
    assert_eq!(in_the_depots(&session).len(), 3);
    answer(&mut session, 11, 1);
    assert_eq!(trains(&session), ["H10 282", "GG1"]);
    let left = in_the_depots(&session);
    assert_eq!(left.len(), 2);
    assert!(!left.contains(&"GG1".to_string()));
    // It is a gift: nothing is paid for it, and it stands at nothing in the books.
    assert_eq!(books(&session), before);
    assert!(session.trains()[1].trip.is_none(), "it waits for its stops");
    assert!(session.left_out().is_some_and(BTreeMap::is_empty));
}
