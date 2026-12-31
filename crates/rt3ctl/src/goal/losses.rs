//! The ways in which a map loses its scenario that the year alone does not tell.

use super::{connect, dollars, list, sum, Line};
use engine::rules::Standing;
use engine::session::Session;
use rt3_kit::events::kind::{Action, Measure, Owner};
use rt3_kit::events::scenario::{
    Comparison, Join, Mode, Operand, Operation, ScenarioEvent, Trigger,
};

/// One of them. A medal that is won first counts before all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loss {
    /// `as 1881 begins, without a line from Los Angeles to El Paso`.
    pub words: String,
    /// The first year it can come in, where the map names one.
    pub first: Option<i32>,
    /// How often it has come near, and how often it takes, where the map counts that.
    pub count: Option<[i64; 2]>,
    /// It comes as that year begins, whatever else there is, if no medal was won before.
    pub sure: bool,
}

const WITHOUT: &str = "without a medal";

/// In the map's order. One whose reason is not known here is said so.
pub(super) fn losses(session: &Session, start: i32) -> Vec<Loss> {
    let Some(rules) = session.scenario_rules().map(|scenario| &scenario.rules) else {
        return Vec::new();
    };
    let loses = |event: &&ScenarioEvent| {
        let mut effects = event.effects.iter().flat_map(|list| &list.effects);
        event.mode != Mode::Multiplayer
            && !session.is_shut(event)
            && effects.any(|effect| effect.action == Action::Lose)
    };
    let mut found: Vec<Loss> = Vec::new();
    for event in rules.events().iter().filter(loses) {
        let all = session.standing_of(event.id);
        let Some(all) = all.first() else { continue };
        for part in all.chunk_by(|_, next| next.condition.join != Join::Or) {
            let of_date = |one: &&Standing| from_year(one, start).is_some();
            let others: Vec<&Standing> = part.iter().filter(|one| !of_date(one)).collect();
            if others.is_empty() {
                continue;
            }
            let first = part.iter().filter_map(|one| from_year(one, start)).max();
            let mut count = None;
            let why = others.iter().map(|one| {
                let (words, counted) = why(one, session, rules.events(), start);
                count = count.or(counted);
                words
            });
            let why = why.collect::<Vec<_>>().join(" and ");
            let when = match (event.trigger, first) {
                (Trigger::YearBeginning, Some(year)) => format!("as {year} begins"),
                (Trigger::YearEnd, Some(year)) => format!("as {year} ends"),
                (_, Some(year)) => format!("from {year}"),
                (Trigger::YearBeginning, None) => "as a year begins".to_string(),
                (Trigger::YearEnd, None) => "as a year ends".to_string(),
                (_, None) => "at any time".to_string(),
            };
            let sure = why == WITHOUT && event.trigger == Trigger::YearBeginning;
            let loss = Loss {
                words: match count {
                    Some(_) => why,
                    None => format!("{when}, {why}"),
                },
                first,
                count,
                sure: sure && first.is_some(),
            };
            if !found.contains(&loss) {
                found.push(loss);
            }
        }
    }
    found
}

/// The first year that a condition on the date holds in. One year alone is its own first.
fn from_year(one: &Standing, start: i32) -> Option<i32> {
    let Operand::Value(value) = one.condition.operand else {
        return None;
    };
    let year = match one.condition.measure {
        Measure::CurrentYear => value,
        Measure::YearsElapsed => start.checked_add(value)?,
        Measure::CurrentYearMonth => value / 100,
        // The year it began in is no date that comes.
        Measure::StartYear => value,
        _ => return None,
    };
    match one.condition.effective_comparison() {
        Comparison::Greater => Some(year + 1),
        _ => Some(year),
    }
}

/// The last year that a condition on the date holds in.
pub(super) fn last_year(one: &Standing, start: i32) -> Option<i32> {
    let year = from_year(one, start)?;
    match one.condition.effective_comparison() {
        Comparison::AtMost | Comparison::Equal => Some(year),
        Comparison::Less => Some(year - 1),
        _ => None,
    }
}

type Counted = Option<[i64; 2]>;

fn why(
    one: &Standing,
    session: &Session,
    events: &[ScenarioEvent],
    start: i32,
) -> (String, Counted) {
    let Operand::Value(value) = one.condition.operand else {
        return ("for a reason of the map's".to_string(), None);
    };
    let words = match (one.condition.measure, one.condition.effective_comparison()) {
        (Measure::PlayerControlsAnyCompany, _) if value == 0 => "if you run no company".to_string(),
        (Measure::Companies, Comparison::Equal) if value == 0 => {
            "if no company is left".to_string()
        }
        (Measure::CompanyCash, Comparison::Less) => {
            format!("with less than {} in cash", dollars(i64::from(value)))
        }
        (Measure::CompanyCitiesConnected, Comparison::Less) => {
            format!("with fewer than {value} towns joined")
        }
        (Measure::Variable(owner, number), Comparison::Equal) if value == 0 => {
            return (without(session, events, owner, number), None);
        }
        (Measure::Variable(owner, number), Comparison::AtLeast) => {
            let counts = |event: &&ScenarioEvent| {
                let mut effects = event.effects[0].effects.iter();
                !event.once
                    && event.mode != Mode::Multiplayer
                    && effects.any(|effect| {
                        effect.action == Action::Variable(owner, number)
                            && effect.operation == Operation::Add
                            && effect.value == 1
                    })
            };
            let Some(event) = events.iter().find(counts) else {
                return ("for a reason of the map's".to_string(), None);
            };
            let all = session.standing_of(event.id);
            let all = all.first().map_or(&[][..], Vec::as_slice);
            let first = all.iter().filter_map(|one| from_year(one, start)).max();
            let since = first.map_or(String::new(), |year| format!(" from {year} on"));
            let others = all.iter().filter(|one| from_year(one, start).is_none());
            let others = others.map(|one| why(one, session, &[], start).0);
            let others = others.collect::<Vec<_>>().join(" and ");
            let words = format!("the {value}th time that a year{since} begins {others}");
            return (words, Some([one.value.unwrap_or(0), i64::from(value)]));
        }
        _ => "for a reason of the map's".to_string(),
    };
    (words, None)
}

/// What a variable that nothing has touched yet stands for: what would have set it.
fn without(session: &Session, events: &[ScenarioEvent], owner: Owner, number: u8) -> String {
    let sets = |event: &&ScenarioEvent| {
        let mut effects = event.effects.iter().flat_map(|list| &list.effects);
        event.mode != Mode::Multiplayer
            && effects
                .any(|effect| effect.action == Action::Variable(owner, number) && effect.value != 0)
    };
    let gives = |event: &ScenarioEvent| {
        let mut effects = event.effects.iter().flat_map(|list| &list.effects);
        effects.any(|effect| matches!(effect.action, Action::Win(_) | Action::Lose))
    };
    let mut setters = events.iter().filter(sets).peekable();
    if setters.clone().any(gives) {
        return WITHOUT.to_string();
    }
    let Some(event) = setters.next() else {
        return "for a reason of the map's".to_string();
    };
    let all = session.standing_of(event.id);
    let all = all.first().map_or(&[][..], Vec::as_slice);
    let mut asked: Vec<String> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    for one in all {
        if let Measure::CityToCity { .. } = one.condition.measure {
            let cities = session.scenario_rules().map(|scenario| &scenario.cities);
            let name = |id: i32| cities.and_then(|cities| cities.get(&id).cloned());
            if let [Some(from), Some(to)] = one.condition.places.map(name) {
                lines.push(([from, to], one.holds == Some(true)));
            }
        } else if let Some(sum) = sum(one, session, true) {
            asked.push(sum.asked);
        }
    }
    if !lines.is_empty() {
        asked.push(format!("a line between {}", connect(&lines)));
    }
    match asked.is_empty() {
        true => "for a reason of the map's".to_string(),
        false => format!("without {}", list(asked)),
    }
}

/// How often a year may end with something missing before a medal is out of reach, as the map
/// counts it: `no more than 5 years from 1967 on ending with a line missing`, how many there
/// were, and how many there may be.
pub(super) fn missed(one: &Standing, session: &Session, start: i32) -> Option<(String, [i64; 2])> {
    let (Measure::Variable(owner, number), Comparison::AtMost, Operand::Value(most)) = (
        one.condition.measure,
        one.condition.effective_comparison(),
        one.condition.operand,
    ) else {
        return None;
    };
    let events = session.scenario_rules()?.rules.events();
    let counts = |event: &&ScenarioEvent| {
        let mut effects = event.effects[0].effects.iter();
        !event.once
            && event.mode != Mode::Multiplayer
            && event.trigger == Trigger::YearEnd
            && effects.any(|effect| {
                effect.action == Action::Variable(owner, number)
                    && effect.operation == Operation::Add
            })
    };
    let event = events.iter().find(counts)?;
    let all = session.standing_of(event.id);
    let all = all.first()?;
    let first = all.iter().filter_map(|one| from_year(one, start)).max();
    let line = |one: &Standing| {
        let Measure::Variable(owner, number) = one.condition.measure else {
            return false;
        };
        let sets = |event: &&ScenarioEvent| {
            let mut effects = event.effects[0].effects.iter();
            effects.any(|effect| effect.action == Action::Variable(owner, number))
        };
        one.condition.operand == Operand::Value(0)
            && events.iter().filter(sets).all(|event| {
                let mut conditions = event.conditions.iter();
                conditions.all(|one| {
                    matches!(
                        one.measure,
                        Measure::CityToCity { .. } | Measure::TerritoryToCity { .. }
                    )
                })
            })
    };
    let mut others = all.iter().filter(|one| from_year(one, start).is_none());
    if !others.all(line) {
        return None;
    }
    let since = first.map_or(String::new(), |year| format!(" from {year} on"));
    let words = format!("no more than {most} years{since} ending with a line missing");
    Some((words, [one.value.unwrap_or(0), i64::from(most)]))
}
