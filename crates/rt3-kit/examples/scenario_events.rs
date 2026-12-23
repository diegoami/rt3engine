//! Lists the rules of scenarios, or surveys the kinds they use
//! (`docs/evidence/scenario-events-v1.md`).
//!
//!     cargo run --release -p rt3-kit --example scenario_events -- [--survey] <map-or-save>...
//!
//! The listing prints event names, which are original content: read it, do not
//! commit it. The survey prints counts only. Reads files and writes nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use rt3_kit::cities;
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{Condition, Effect, Operand};
use rt3_kit::events::{read_scenario, Scenario};

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

fn city_names(bytes: &[u8]) -> BTreeMap<i32, String> {
    let cities = cities::read(bytes).map(|c| c.records).unwrap_or_default();
    cities
        .iter()
        .filter_map(|city| {
            let label = city.label_bytes()?;
            let end = label.iter().position(|b| *b == 0).unwrap_or(label.len());
            Some((city.slot as i32, latin1(&label[..end])))
        })
        .collect()
}

fn condition(c: &Condition, cities: &BTreeMap<i32, String>) -> String {
    let mut line = format!("{:?} [{}] {:?}", c.join, c.kind, c.measure);
    if let Some(cargo) = &c.cargo {
        line += &format!(" <{}>", latin1(cargo));
    }
    let city = |id: i32| match cities.get(&id) {
        Some(name) => format!("{id} {name}"),
        None => format!("{id} ?"),
    };
    match c.measure {
        Measure::CityToCity { .. } => {
            line += &format!(" <{} - {}>", city(c.places[0]), city(c.places[1]));
        }
        Measure::TerritoryToCity { .. } => line += &format!(" <{}>", city(c.places[0])),
        Measure::TerritoryToTerritory { .. } => {
            line += &format!(" <territory {}>", c.places[0]);
        }
        _ => {}
    }
    match c.operand {
        Operand::Value(value) => line + &format!(" {:?} {value}", c.effective_comparison()),
        Operand::Current(of) => line + &format!(" {:?} {of:?}", c.effective_comparison()),
    }
}

fn effect(e: &Effect) -> String {
    let mut line = format!("[{}] {:?}", e.kind, e.action);
    if let Some(name) = &e.name {
        line += &format!(" <{}>", latin1(name));
    }
    line += &format!(" {:?} {}", e.operation, e.value);
    if let Some((years, months)) = e.lasts {
        line += &format!(" for {years}y{months}m");
    }
    if let Some(site) = e.site {
        line += &format!(" at {site:?}");
    }
    line
}

fn list(scenario: &Scenario, cities: &BTreeMap<i32, String>) {
    for event in &scenario.events {
        println!(
            "#{} {:?}: {:?} {:?} {:?} once={} companies={:?} players={:?} territory={:?}",
            event.id,
            latin1(&event.name),
            event.trigger,
            event.display,
            event.mode,
            event.once,
            event.companies,
            event.players,
            event.territory,
        );
        for c in &event.conditions {
            println!("    if {}", condition(c, cities));
        }
        for (index, list) in event.effects.iter().enumerate() {
            for e in &list.effects {
                println!("    do{} {:?}: {}", index + 1, list.target, effect(e));
            }
        }
    }
}

/// The kind, with the cargo groups folded onto their first number.
fn group(kind: i32) -> i32 {
    match Measure::from_kind(kind) {
        Measure::CargoLoads(_, _, cargo) => kind - i32::from(cargo),
        _ => kind,
    }
}

fn main() -> ExitCode {
    let mut paths: Vec<_> = std::env::args().skip(1).collect();
    let survey = paths.first().is_some_and(|arg| arg == "--survey");
    if survey {
        paths.remove(0);
    }
    if paths.is_empty() {
        eprintln!("usage: scenario_events [--survey] <map-or-save>...");
        return ExitCode::FAILURE;
    }
    let mut failed = false;
    let mut kinds: BTreeMap<i32, (usize, BTreeSet<String>)> = BTreeMap::new();
    let mut actions: BTreeMap<String, usize> = BTreeMap::new();
    for path in &paths {
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        let Ok(bytes) = std::fs::read(path) else {
            eprintln!("{name}: cannot be read");
            failed = true;
            continue;
        };
        let Some(scenario) = read_scenario(&bytes) else {
            eprintln!("{name}: the event section does not fit the layout");
            failed = true;
            continue;
        };
        if !survey {
            println!("== {name}: {} events", scenario.events.len());
            list(&scenario, &city_names(&bytes));
            continue;
        }
        let mut used: BTreeSet<i32> = BTreeSet::new();
        let mut count = 0;
        for event in &scenario.events {
            for c in &event.conditions {
                count += 1;
                used.insert(group(c.kind));
                let row = kinds.entry(group(c.kind)).or_default();
                row.0 += 1;
                row.1.insert(name.clone());
            }
            for e in event.effects.iter().flat_map(|list| &list.effects) {
                let label = match e.action {
                    Action::CargoPrice(_) => "CargoPrice".into(),
                    Action::CargoProduction(_) => "CargoProduction".into(),
                    Action::LocomotiveAvailable(_) => "LocomotiveAvailable".into(),
                    Action::LocomotiveCost(_) => "LocomotiveCost".into(),
                    Action::AddBuilding(_) => "AddBuilding".into(),
                    other => format!("{other:?}"),
                };
                *actions.entry(label).or_default() += 1;
            }
        }
        let used: Vec<_> = used.iter().map(i32::to_string).collect();
        println!(
            "| {} | {} | {count} | {} |",
            name.trim_end_matches(".gmp"),
            scenario.events.len(),
            used.join(", ")
        );
    }
    for (kind, (count, maps)) in &kinds {
        let measure = match Measure::from_kind(*kind) {
            Measure::CargoLoads(haul, period, _) => format!("CargoLoads({haul:?}, {period:?})"),
            other => format!("{other:?}"),
        };
        println!("| {kind} | `{measure}` | {count} | {} |", maps.len());
    }
    for (action, count) in &actions {
        println!("effect {action}: {count}");
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
