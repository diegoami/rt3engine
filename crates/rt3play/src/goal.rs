//! What a scenario asks for, as the window shows it: the towns to join next,
//! the medals in words and how each condition stands. Read from the session's
//! objective (*Go West!*) or from the map's own rules
//! (`docs/evidence/scenario-rules-v1.md`).

use engine::rules::{Standing, Verdict};
use engine::session::Session;
use engine::track::distance;
use rt3_kit::events::kind::{Haul, Measure, Medal};
use rt3_kit::events::scenario::{Comparison, Operand};

/// A scenario's goal as it stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Goal {
    /// Every town it names, in its order.
    pub cities: Vec<String>,
    /// The two towns to join next, or the last ones joined.
    pub pair: Vec<String>,
    /// What to do, in a sentence without its stop.
    pub objective: String,
    /// A line for each medal that can be won.
    pub medals: Vec<String>,
    /// Which medals this version cannot judge, in a sentence.
    pub unjudged: Option<String>,
    /// The conditions of the medal within reach and whether each holds; empty
    /// for an objective, whose steps the guide has.
    pub steps: Vec<(String, bool)>,
}

/// Two towns to join, and whether they are.
type Line = ([String; 2], bool);

const MEDALS: [(Medal, &str); 3] = [
    (Medal::Gold, "Gold"),
    (Medal::Silver, "Silver"),
    (Medal::Bronze, "Bronze"),
];

/// The goal of a session, or `None` for one that has none to show.
pub fn goal(session: &Session) -> Option<Goal> {
    if let Some(objective) = session.objective() {
        let [from, to] = &objective.cities;
        return Some(Goal {
            cities: objective.cities.to_vec(),
            pair: objective.cities.to_vec(),
            objective: format!("Connect {from} and {to}"),
            medals: vec![
                format!("Gold by {}", objective.gold),
                format!("Silver by {}", objective.silver),
                format!("Bronze by {}", objective.bronze),
            ],
            unjudged: None,
            steps: Vec::new(),
        });
    }
    let scenario = session.scenario_rules()?;
    let start = session.scenario_start()?.year as i32;
    let offered = scenario.rules.verdicts();
    // A line between two towns, by name, and whether it is there. Some medals
    // count their lines in a variable; then those are the lines.
    let lines = |standing: &[Standing]| -> Vec<Line> {
        let mut found: Vec<Line> = Vec::new();
        for one in standing {
            if !matches!(one.condition.measure, Measure::CityToCity { .. }) {
                continue;
            }
            let name = |id: i32| scenario.cities.get(&id).cloned();
            let [from, to] = one.condition.places.map(name);
            let (Some(from), Some(to)) = (from, to) else {
                continue;
            };
            if !found
                .iter()
                .any(|(towns, _)| *towns == [from.clone(), to.clone()])
            {
                found.push(([from, to], one.holds == Some(true)));
            }
        }
        found
    };
    let mut medals = Vec::new();
    let mut unjudged: Vec<&str> = Vec::new();
    // The best medal that can be judged and whose date has not passed.
    let mut within: Option<(Vec<Line>, Vec<Sum>)> = None;
    for (medal, name) in MEDALS {
        let verdict = Verdict::Won(medal);
        if !offered.contains(&verdict) {
            continue;
        }
        if !session.can_judge(verdict) {
            unjudged.push(name);
            continue;
        }
        let standing = session.standing(verdict);
        let asked = lines(&standing);
        let when = standing
            .iter()
            .find_map(|one| deadline(one, start))
            .map(|(words, _)| format!(" {words}"))
            .unwrap_or_default();
        let sums: Vec<Sum> = standing.iter().filter_map(sum).collect();
        let money: String = sums.iter().map(|sum| format!(", {}", sum.asked)).collect();
        medals.push((format!("{name}{when}{money}"), asked.clone()));
        let year = session.date().map_or(start, |date| date.year as i32);
        let passed = standing
            .iter()
            .filter_map(|one| deadline(one, start))
            .any(|(_, last)| year > last);
        if within.is_none() && !passed && !(asked.is_empty() && sums.is_empty()) {
            within = Some((asked, sums));
        }
    }
    let (within, sums) = within.unwrap_or_default();
    // A medal that takes the lines the objective names needs no list of its own.
    let same = |asked: &[Line]| {
        asked.len() == within.len()
            && asked
                .iter()
                .all(|(towns, _)| within.iter().any(|(other, _)| other == towns))
    };
    let medals: Vec<String> = medals
        .into_iter()
        .map(|(words, asked)| match connect(&asked) {
            _ if same(&asked) => words,
            lines if lines.is_empty() => words,
            lines => format!("{words}: {lines}"),
        })
        .collect();
    let unjudged = (!unjudged.is_empty())
        .then(|| format!("{} cannot be won in this version.", unjudged.join(" and ")));
    let mut cities: Vec<String> = Vec::new();
    for name in within.iter().flat_map(|(towns, _)| towns) {
        if !cities.contains(name) {
            cities.push(name.clone());
        }
    }
    // The shortest line that is not there yet comes next.
    let at = |name: &String| {
        let mut places = session.places().iter();
        places.find(|place| &place.name == name).map(|p| p.at)
    };
    let away = |[from, to]: &[String; 2]| match (at(from), at(to)) {
        (Some(from), Some(to)) => distance(from, to),
        _ => f64::INFINITY,
    };
    let pair = within
        .iter()
        .filter(|(_, done)| !done)
        .min_by(|(a, _), (b, _)| away(a).total_cmp(&away(b)))
        .or(within.last())
        .map(|(towns, _)| towns.to_vec())
        .unwrap_or_default();
    Some(Goal {
        cities,
        pair,
        objective: match connect(&within) {
            words if words.is_empty() => {
                let asked = sums.iter().find(|sum| !sum.done).or(sums.last());
                asked.map_or("Read the conditions".to_string(), |sum| sum.order.clone())
            }
            words => format!("Connect {words}"),
        },
        medals,
        unjudged,
        steps: within
            .iter()
            .map(|([from, to], done)| (format!("{from} to {to}"), *done))
            .chain(sums.into_iter().map(|sum| (sum.step, sum.done)))
            .collect(),
    })
}

/// Something a medal asks an amount of, and how much of it is there.
struct Sum {
    /// As the medal's line says it: `book value $30M`.
    asked: String,
    /// As an order: `Haul 50 loads of clothing`.
    order: String,
    /// How it stands: `Book value $2,720K of $30M`.
    step: String,
    done: bool,
}

fn sum(one: &Standing) -> Option<Sum> {
    let Operand::Value(target) = one.condition.operand else {
        return None;
    };
    if one.condition.comparison != Comparison::AtLeast {
        return None;
    }
    let (target, now) = (i64::from(target), one.value.unwrap_or(0));
    let money = |what: &str| Sum {
        asked: format!("{what} {}", dollars(target)),
        order: format!("Reach a {what} of {}", dollars(target)),
        step: format!(
            "{} {} of {}",
            crate::host::capital(what),
            dollars(now),
            dollars(target)
        ),
        done: one.holds == Some(true),
    };
    Some(match one.condition.measure {
        // Loads and towns may be counted behind a variable, as lines are.
        Measure::Loads(Haul::Game | Haul::Company, _)
        | Measure::CargoLoads(Haul::Game | Haul::Company, _, _) => {
            let cargo = one.condition.cargo.as_deref();
            let cargo = cargo.map(|name| String::from_utf8_lossy(name).to_lowercase());
            let of = cargo.map_or(String::new(), |cargo| format!(" of {cargo}"));
            Sum {
                asked: format!("{target} loads{of}"),
                order: format!("Haul {target} loads{of}"),
                step: format!("{now} of {target} loads{of}"),
                done: one.holds == Some(true),
            }
        }
        Measure::CompanyCitiesConnected => Sum {
            asked: format!("{target} towns joined"),
            order: format!("Join {target} towns"),
            step: format!("{now} of {target} towns joined"),
            done: one.holds == Some(true),
        },
        _ if !one.direct => return None,
        Measure::CompanyBookValue => money("book value"),
        Measure::CompanyCash => money("company cash"),
        Measure::CompanyRevenue(_) => money("revenue"),
        Measure::CompanyProfit(_) => money("profit"),
        _ => return None,
    })
}

/// Dollars in few letters: `$30M`, `$2,720K`.
fn dollars(sum: i64) -> String {
    if sum >= 1_000_000 && sum % 1_000_000 == 0 {
        format!("${}M", sum / 1_000_000)
    } else {
        crate::host::money(sum as f64)
    }
}

/// Lines between towns in words: `A to B, C and D` where all start in one town.
fn connect(lines: &[Line]) -> String {
    let list = |names: Vec<String>| match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    };
    match lines {
        [] => String::new(),
        [([from, to], _)] => format!("{from} and {to}"),
        [([hub, _], _), ..] if lines.iter().all(|([from, _], _)| from == hub) => format!(
            "{hub} to {}",
            list(lines.iter().map(|([_, to], _)| to.clone()).collect())
        ),
        _ => list(
            lines
                .iter()
                .map(|([from, to], _)| format!("{from} to {to}"))
                .collect(),
        ),
    }
}

/// A condition on the year in words, and the last year it can hold in.
fn deadline(one: &Standing, start: i32) -> Option<(String, i32)> {
    if !one.direct {
        return None;
    }
    let Operand::Value(value) = one.condition.operand else {
        return None;
    };
    let year = match one.condition.measure {
        Measure::CurrentYear => value,
        Measure::YearsElapsed => start.checked_add(value)?,
        _ => return None,
    };
    Some(match one.condition.effective_comparison() {
        Comparison::AtMost => (format!("by {year}"), year),
        Comparison::Less => (format!("before {year}"), year - 1),
        Comparison::Equal => (format!("in {year}"), year),
        Comparison::AtLeast => (format!("from {year}"), i32::MAX),
        Comparison::Greater => (format!("after {year}"), i32::MAX),
        _ => return None,
    })
}
