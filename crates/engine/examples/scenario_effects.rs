//! Counts the effects of the shipped maps' events
//! (`docs/evidence/scenario-effects-v1.md`, #397), and says which this engine can
//! apply:
//!
//! ```sh
//! cargo run --release -p engine --example scenario_effects -- "$RT3_HOME"/maps/*.gmp
//! ```
//!
//! It prints numbers and names of kinds, none of the maps' texts, and writes nothing.

use std::collections::{BTreeMap, BTreeSet};

use engine::effects::has;
use rt3_kit::events::kind::Action;
use rt3_kit::events::read_scenario;
use rt3_kit::events::scenario::{Display, Mode, Target, Trigger};

/// Passengers, mail and troops, whose prices nothing asks for, here as in the original
/// (`docs/evidence/express-v1.md`).
const EXPRESS: [&str; 3] = ["passengers", "mail", "troops"];

#[derive(Default)]
struct Row {
    times: usize,
    maps: BTreeSet<String>,
    timed: usize,
    behind_a_choice: usize,
    express: usize,
    targets: BTreeSet<String>,
}

fn family(action: Action) -> String {
    match action {
        Action::Modifier(what) => what.to_string(),
        Action::CargoPrice(_) => "a cargo's price".to_string(),
        Action::CargoProduction(_) => "a cargo's production".to_string(),
        Action::LocomotiveAvailable(_) => "a locomotive on sale".to_string(),
        Action::LocomotiveCost(_) => "a locomotive's price".to_string(),
        Action::AddBuilding(_) => "new buildings".to_string(),
        Action::Variable(owner, _) => format!("variables: {owner:?}"),
        other => format!("{other:?}"),
    }
}

fn target(target: Target) -> &'static str {
    match target {
        Target::Tested => "tested",
        Target::Game => "game",
        Target::AllCompanies | Target::HumanCompanies | Target::ComputerCompanies => "companies",
        Target::Territories => "territories",
        _ => "players",
    }
}

fn main() {
    let mut rows: BTreeMap<i32, (String, bool, Row)> = BTreeMap::new();
    let mut shown: BTreeMap<String, usize> = BTreeMap::new();
    let (mut maps, mut effects) = (0, 0);
    for path in std::env::args().skip(1) {
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
        let file = std::path::Path::new(&name);
        if let Err(error) = rt3_kit::map::GmpMap::from_bytes(file, &bytes) {
            println!("{name} is left out: {}", error.detail());
            continue;
        }
        let Some(scenario) = read_scenario(&bytes) else {
            println!("{name} is left out: its events do not read");
            continue;
        };
        maps += 1;
        for event in &scenario.events {
            if event.mode == Mode::Multiplayer {
                continue;
            }
            if !event.text.is_empty() && event.trigger != Trigger::StatusPage {
                *shown.entry(format!("{:?}", event.display)).or_default() += 1;
            }
            let choice = event.display == Display::Choice || event.trigger == Trigger::AfterChoice;
            for list in &event.effects {
                for effect in &list.effects {
                    effects += 1;
                    // The families of a name stand at their first number.
                    let first = match effect.action {
                        Action::CargoPrice(_) => 106,
                        Action::CargoProduction(_) => 180,
                        Action::LocomotiveAvailable(_) => 251,
                        Action::LocomotiveCost(_) => 352,
                        Action::AddBuilding(_) => 503,
                        Action::Variable(..) => 39 + (effect.kind - 39) / 4 * 4,
                        _ => effect.kind,
                    };
                    let (_, _, row) = rows.entry(first).or_insert_with(|| {
                        let applied = has(effect.action);
                        (family(effect.action), applied, Row::default())
                    });
                    row.times += 1;
                    row.maps.insert(name.clone());
                    row.timed += usize::from(effect.lasts.is_some());
                    row.behind_a_choice += usize::from(choice);
                    row.targets.insert(target(list.target).to_string());
                    let cargo = String::from_utf8_lossy(effect.name.as_deref().unwrap_or(b""));
                    let express = EXPRESS.contains(&cargo.to_ascii_lowercase().as_str());
                    row.express += usize::from(express);
                }
            }
        }
    }
    println!("{maps} maps, {effects} effects in games for one player");
    println!("texts: {shown:?}");
    println!("| Kind | What | Effects | Maps | For a time | By a choice | For | Applied |");
    println!("|---:|---|---:|---:|---:|---:|---|---|");
    for (kind, (what, applied, row)) in rows {
        let targets: Vec<String> = row.targets.into_iter().collect();
        let applied = match (applied, row.express) {
            (true, some) if kind == 106 && some > 0 => {
                format!("yes; {some} of passengers, mail or troops change nothing, as there")
            }
            (true, _) => "yes".to_string(),
            (false, _) => "no".to_string(),
        };
        println!(
            "| {kind} | {what} | {} | {} | {} | {} | {} | {applied} |",
            row.times,
            row.maps.len(),
            row.timed,
            row.behind_a_choice,
            targets.join(", ")
        );
    }
}
