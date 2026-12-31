//! What a scenario asks for, as the window shows it: the towns to join next,
//! the medals in words and how each condition stands. Read from the session's
//! objective (*Go West!*) or from the map's own rules
//! (`docs/evidence/scenario-rules-v1.md`).

mod losses;
mod relations;

pub use losses::Loss;
pub use relations::{Need, Partner, Relations, Yearly};

use engine::rules::{Standing, Verdict};
use engine::session::{Outcome, Place, Session};
use engine::territory::{NoRights, Way};
use engine::track::{distance, WorldPoint};
use rt3_kit::events::kind::{Action, Haul, Measure, Medal, Period, TrainClass};
use rt3_kit::events::scenario::{
    Comparison, Condition, Join, Operand, Operation, ScenarioEvent, Trigger,
};
use rt3_kit::typed::plain_name;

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
    /// The conditions of the medal within reach, or of the one that was won, and
    /// whether each holds; empty for an objective, whose steps the guide has.
    pub steps: Vec<(String, bool)>,
    /// The rights the company lacks for what is still to do.
    pub rights: Vec<NoRights>,
    /// The territories it counts loads or lines of.
    pub regions: Vec<i32>,
    /// The same conditions as `steps`, in the same order, for one who acts on
    /// them.
    pub wants: Vec<Want>,
    /// The last year the medal within reach can be won in, where it has one.
    pub last_year: Option<i32>,
    /// The first year it is given in, where it has to be waited for.
    pub first_year: Option<i32>,
    /// The first year any of the medals can be given for good. Where the best one names no
    /// year, the scenario is decided then all the same.
    pub decided: Option<i32>,
    /// The first year in which the date alone loses it, if it is still open then.
    pub lost: Option<i32>,
    /// Every other way in which the map loses it, as long as no medal is won.
    pub losses: Vec<Loss>,
    /// Where a medal asks for a standing with many countries, which each year moves.
    pub relations: Option<Relations>,
    /// What is hauled for that standing, in place of `wants`, for one who hauls it.
    pub(crate) hauls: Vec<Want>,
}

/// A condition of the medal within reach, and how it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub what: What,
    pub done: bool,
}

/// What a condition asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// Track between stations at two towns.
    Line([String; 2]),
    /// Track between a town, or a territory by its name, and another station in
    /// a territory.
    Joined {
        place: String,
        territory: i32,
    },
    /// That many towns on the railway.
    Towns(i64),
    /// That many territories with a station that hangs together with another.
    Territories(i64),
    /// Miles of track.
    Track(i64),
    /// Miles an hour on average.
    Speed(i64),
    Cash(i64),
    BookValue(i64),
    Revenue(i64),
    Profit(i64),
    IndustryProfit(i64),
    /// Gigawatt-hours of the company's power plants.
    Electricity(i64),
    /// Square miles of barren land that trains have sown.
    Seeded(i64),
    /// The player's own cash and shares.
    NetWorth(i64),
    /// More than any other company or player has.
    Highest,
    /// No other company but the player's.
    Alone,
    /// Years that ended with something missing, and how many of them there may be.
    Missed {
        now: i64,
        most: i64,
    },
    /// Points with a country, which what is hauled in a year moves.
    Points {
        count: i64,
        now: i64,
        territory: i32,
    },
    Loads {
        count: i64,
        now: i64,
        /// Of any cargo when `None`.
        cargo: Option<String>,
        /// To or from a territory.
        at: Option<(Way, i32)>,
    },
}

impl What {
    /// Whether it is about places that can be shown on the map.
    pub fn has_places(&self) -> bool {
        match self {
            What::Line(_) | What::Joined { .. } | What::Points { .. } => true,
            What::Loads { cargo, at, .. } => cargo.is_some() || at.is_some(),
            _ => false,
        }
    }
}

/// How many places that have a cargo are shown for it.
const MOST_SOURCES: usize = 3;

/// The places a condition is about, in the order they are shown, with what to
/// say of each: the towns of a line; the territory; and for a cargo the places
/// that have most of it now, in the territory it has to come from.
pub fn places(session: &Session, what: &What) -> Vec<(WorldPoint, String)> {
    let towns = session.places();
    let map = session.territories();
    let town = |name: &String| {
        let town = towns.iter().find(|town| &town.name == name)?;
        Some((town.at, town.name.clone()))
    };
    // The territory's first town, else its middle.
    let land = |id: i32| -> Option<(WorldPoint, String)> {
        let map = map?;
        let name = &map.get(id)?.name;
        let own = towns
            .iter()
            .find(|town| map.counted_at(town.at) == Some(id));
        Some(match own {
            Some(town) if &town.name == name => (town.at, town.name.clone()),
            Some(town) => (town.at, format!("{}, in {name}", town.name)),
            None => (map.middle(id)?, name.clone()),
        })
    };
    match what {
        What::Line(ends) => ends.iter().filter_map(town).collect(),
        What::Joined { place, territory } => {
            town(place).into_iter().chain(land(*territory)).collect()
        }
        What::Points { territory, .. } => land(*territory).into_iter().collect(),
        What::Loads { cargo, at, .. } => {
            let mut found: Vec<(WorldPoint, String)> = Vec::new();
            let from = at.filter(|(way, _)| *way == Way::From).map(|(_, id)| id);
            if let Some((Way::To, id)) = at {
                found.extend(land(*id));
            }
            let Some(cargo) = cargo else {
                found.extend(from.and_then(land));
                return found;
            };
            let within = |at: WorldPoint| {
                from.is_none_or(|id| map.and_then(|map| map.counted_at(at)) == Some(id))
            };
            let named = plain_name(cargo).to_lowercase();
            let sources = session.richest(cargo, MOST_SOURCES, within).into_iter();
            found.extend(sources.filter_map(|at| {
                let goods = session.goods_at(at, cargo)?;
                let away = |town: &&Place| distance(town.at, at);
                let town = towns.iter().min_by(|a, b| away(a).total_cmp(&away(b)))?;
                let price = money(f64::from(goods.price));
                let words = format!(
                    "{:.1} loads of {named} near {}, {price} each",
                    goods.loads, town.name
                );
                Some((at, words))
            }));
            let to = matches!(at, Some((Way::To, _)));
            if found.len() == usize::from(to) {
                // It is nowhere, or not where it has to come from.
                let place = found.pop().or_else(|| from.and_then(land));
                let place = place.map(|(at, name)| match to {
                    true => (at, format!("{name}. No {named} anywhere now.")),
                    false => (at, format!("{name}: no {named} now.")),
                });
                found.extend(place);
            }
            found
        }
        _ => Vec::new(),
    }
}

/// What a medal asks: its lines, its amounts, and the first and last year it can be
/// given in.
type Asked = (Vec<Line>, Sums, [Option<i32>; 2]);

/// Two towns to join, and whether they are.
type Line = ([String; 2], bool);

const MEDALS: [(Medal, &str); 3] = [
    (Medal::Gold, "Gold"),
    (Medal::Silver, "Silver"),
    (Medal::Bronze, "Bronze"),
];

/// The goal of a session, or `None` for one that has none to show.
pub fn goal(session: &Session) -> Option<Goal> {
    goal_for(session, None)
}

/// The same for one who plays by it: where a standing with countries is asked, `wants` has the
/// loads that raise it.
pub fn goal_to_play(session: &Session) -> Option<Goal> {
    let mut goal = goal(session)?;
    if goal.relations.is_some() {
        goal.wants = std::mem::take(&mut goal.hauls);
    }
    Some(goal)
}

/// Read the same objective pane for a specified medal, even after it expires.
pub(crate) fn goal_for(session: &Session, requested: Option<Medal>) -> Option<Goal> {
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
            rights: Vec::new(),
            regions: Vec::new(),
            wants: Vec::new(),
            last_year: None,
            first_year: None,
            decided: None,
            lost: None,
            losses: Vec::new(),
            relations: None,
            hauls: Vec::new(),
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
            // One that asks for towns not to be joined is no line to lay.
            if !matches!(one.condition.measure, Measure::CityToCity { .. })
                || one.condition.operand == Operand::Value(0)
            {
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
    let mut alone: Vec<&str> = Vec::new();
    // Those that ask for the year the game began, and it began in another.
    let mut never: Vec<&str> = Vec::new();
    // The best medal that can be judged and whose date has not passed.
    let mut within: Option<Asked> = None;
    let losses = losses::losses(session, start);
    // Those that would come at the end of a year that begins with the loss.
    let mut late: Vec<&str> = Vec::new();
    let mut decided: Option<i32> = None;
    let mut partners: Option<Relations> = None;
    for (medal, name) in MEDALS {
        let verdict = Verdict::Won(medal);
        if !offered.contains(&verdict) {
            continue;
        }
        if !session.can_judge(verdict) {
            unjudged.push(name);
            continue;
        }
        let mut standing = session.standing(verdict);
        let begins = |one: &&Standing| one.direct && one.condition.measure == Measure::StartYear;
        let begins = standing.iter().filter(begins);
        if begins.clone().any(|one| one.holds == Some(false)) {
            never.push(name);
            continue;
        }
        // What an answer to one of the map's questions has shut is no goal any more.
        standing.retain(|one| one.direct || !session.is_shut(one.event));
        let asked = lines(&standing);
        let when = standing
            .iter()
            .find_map(|one| deadline(one, start))
            .map(|(words, _)| format!(" {words}"))
            .unwrap_or_default();
        let direct: Vec<Standing> = standing.iter().filter(|one| one.direct).cloned().collect();
        standing.retain(|one| one.direct || leads_there(one, &direct));
        let mut sums: Sums = Vec::new();
        let mut before = None;
        for one in &standing {
            let counts = one.direct || session.has_events() && sets_what_is_asked(one, &direct);
            if let Some((words, [now, most])) =
                losses::missed(one, session, start).filter(|_| one.direct)
            {
                let missed = Sum {
                    asked: words.clone(),
                    order: format!("Have {words}"),
                    step: format!("{now} of {most} years with a line missing"),
                    done: one.holds == Some(true),
                    territory: None,
                    haul: None,
                    what: What::Missed { now, most },
                };
                sums.push((missed, false));
                continue;
            }
            let Some(mut sum) = sum(one, session, counts) else {
                continue;
            };
            // What a variable stands for can have a last year of its own.
            let of_event = |other: &&Standing| !one.direct && other.event.id == one.event.id;
            let mut others = standing.iter().filter(of_event);
            if let Some(year) = others.find_map(|other| losses::last_year(other, start)) {
                sum.asked.push_str(&format!(" by {year}"));
                sum.step.push_str(&format!(" by {year}"));
            }
            // The same amount can be asked by several events.
            if sums.iter().all(|(other, _)| other.step != sum.step) {
                let or = one.condition.join == Join::Or && before == Some(one.event.id);
                sums.push((sum, or));
                before = Some(one.event.id);
            }
        }
        // One of them is enough.
        for at in 1..sums.len() {
            if sums[at].1 && sums[at - 1].0.done {
                sums[at].0.done = true;
            }
        }
        for at in (1..sums.len()).rev() {
            if sums[at].1 && sums[at].0.done {
                sums[at - 1].0.done = true;
            }
        }
        if sums.iter().any(|(sum, _)| sum.what == What::Alone) {
            alone.push(name);
        }
        let relations = Relations::of_a_medal(session, &direct);
        let money = match &relations {
            // What is hauled for them counts anew each year, and is told apart.
            Some(relations) => format!(", {}", relations.asked_in_words()),
            None => asks(&sums),
        };
        let from = standing.iter().filter_map(|one| deadline(one, start));
        let from = from.map(|(_, [first, _])| first).max();
        let sure = losses.iter().filter(|loss| loss.sure);
        let lost = sure.filter_map(|loss| loss.first).min();
        match lost.zip(from).is_some_and(|(lost, from)| lost <= from) {
            true => late.push(name),
            false => medals.push((format!("{name}{when}{money}"), asked.clone())),
        }
        let year = session.date().map_or(start, |date| date.year as i32);
        let years = || standing.iter().filter_map(|one| deadline(one, start));
        let first = years().map(|(_, [first, _])| first).max();
        let last = years().map(|(_, [_, last])| last).min();
        let passed = last.is_some_and(|last| year > last);
        // One that can be had until a year is none that is given at one.
        if let Some(first) = first.filter(|first| *first > i32::MIN) {
            decided = Some(decided.map_or(first, |before| before.min(first)));
        }
        // Once it is decided, the medal that was won, or the last that was missed.
        let shown = if let Some(requested) = requested {
            requested == medal
        } else {
            match session.outcome() {
                Outcome::Pending => within.is_none() && !passed,
                Outcome::Medal { medal: won, .. } => won == medal.into(),
                Outcome::Lost { .. } => true,
            }
        };
        if shown && !(asked.is_empty() && sums.is_empty()) {
            let years = [
                first.filter(|year| *year > i32::MIN),
                last.filter(|year| *year < i32::MAX),
            ];
            within = Some((asked, sums, years));
            partners = relations;
        }
    }
    let (within, sums, [first_year, last_year]) = within.unwrap_or_default();
    let mut rights: Vec<NoRights> = Vec::new();
    if let Some(held) = session.rights() {
        let place = |name: &String| {
            let mut places = session.places().iter();
            places.find(|place| &place.name == name).map(|p| p.at)
        };
        let towns = within.iter().filter(|(_, done)| !done);
        // A town to be joined to a territory can lie in another one.
        let joined = sums.iter().filter_map(|(sum, _)| match &sum.what {
            What::Joined { place, .. } if !sum.done => Some(place),
            _ => None,
        });
        let towns = towns.flat_map(|(towns, _)| towns).chain(joined);
        let towns = towns.filter_map(place);
        let lands = sums.iter().map(|(sum, _)| sum).filter(|sum| !sum.done);
        let lands = lands.filter_map(|sum| sum.territory);
        for none in lands
            .filter_map(|id| held.lacking_in(id))
            .chain(towns.filter_map(|at| held.lacking(at)))
        {
            if !rights.contains(&none) {
                rights.push(none);
            }
        }
    }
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
    let mut unjudged = (!unjudged.is_empty()).then(|| {
        // A sandbox has no money, which some medals ask for.
        let sandbox = session.prices().is_none();
        let here = if sandbox { "game" } else { "version" };
        let medals = unjudged.iter().map(|name| name.to_string());
        format!("{} cannot be won in this {here}.", list(medals.collect()))
    });
    if !alone.is_empty() {
        let medals = alone.iter().map(|name| name.to_string());
        let barred = session.bars().is_some_and(|bars| bars.merging);
        let how = match session.deals_in_others() && !barred {
            true => "your company has to buy up the others, or they have to fail.",
            false => "nobody can buy a company here, so the others have to fail.",
        };
        let hint = format!("{}: {how}", list(medals.collect()));
        unjudged = Some(match unjudged {
            Some(words) => format!("{words} {hint}"),
            None => hint,
        });
    }
    if !never.is_empty() {
        let medals = never.iter().map(|name| name.to_string());
        let why = "never come: the map asks for another year to begin in.";
        let words = format!("{} {why}", list(medals.collect()));
        unjudged = Some(match unjudged {
            Some(other) => format!("{other} {words}"),
            None => words,
        });
    }
    if let Some(year) = losses
        .iter()
        .find(|loss| loss.sure)
        .and_then(|loss| loss.first)
    {
        if !late.is_empty() {
            let medals = late.iter().map(|name| name.to_string());
            let why = format!("never come: without a medal the map is lost as {year} begins.");
            let words = format!("{} {why}", list(medals.collect()));
            unjudged = Some(match unjudged {
                Some(other) => format!("{other} {words}"),
                None => words,
            });
        }
    }
    if let Some(relations) = &partners {
        let hint = relations.hint();
        unjudged = Some(match unjudged {
            Some(other) => format!("{hint} {other}"),
            None => hint,
        });
    }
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
    let mut regions: Vec<i32> = sums.iter().filter_map(|(sum, _)| sum.territory).collect();
    regions.sort_unstable();
    regions.dedup();
    let many = within.len() + sums.len() > 4;
    let mut goal = Goal {
        cities,
        pair,
        objective: match connect(&within) {
            words if words.is_empty() => {
                let asked = sums.iter().find(|(sum, _)| !sum.done).or(sums.last());
                asked.map_or("Read the conditions".to_string(), |(sum, _)| {
                    sum.order.clone()
                })
            }
            words => format!("Connect {words}"),
        },
        medals,
        unjudged,
        wants: within
            .iter()
            .map(|(towns, done)| Want {
                what: What::Line(towns.clone()),
                done: *done,
            })
            .chain(sums.iter().map(|(sum, _)| Want {
                what: sum.what.clone(),
                done: sum.done,
            }))
            .collect(),
        last_year,
        first_year,
        decided,
        lost: lost_from(session, start),
        steps: within
            .iter()
            .map(|([from, to], done)| (format!("{from} to {to}"), *done))
            .chain(sums.into_iter().map(|(sum, or)| {
                let step = match &sum.haul {
                    // A long list stands in two columns, where there is less room.
                    Some((_, cargo, way)) if many => {
                        let short = sum.step.replace(&format!(" loads of {cargo}{way}"), "");
                        format!("{short} {cargo}{way}")
                    }
                    _ => sum.step,
                };
                let step = if or { format!("or {step}") } else { step };
                (step, sum.done)
            }))
            .collect(),
        rights,
        regions,
        losses,
        relations: None,
        hauls: Vec::new(),
    };
    if let Some(relations) = partners {
        goal.hauls = std::mem::replace(&mut goal.wants, relations.wants());
        goal.steps = relations.steps();
        goal.objective = relations.order();
        goal.relations = Some(relations);
    }
    Some(goal)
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
    /// The territory it is about.
    territory: Option<i32>,
    /// Loads of one cargo: how many, of what, and to or from where.
    haul: Option<(i64, String, String)>,
    what: What,
}

/// The sums that a medal asks, with whether each is one that will do in place of the one
/// before it.
type Sums = Vec<(Sum, bool)>;

/// What a medal takes, each part after a comma. Loads of several cargoes to one
/// place are said together: `, to Seattle 100 loads of furniture and 70 of meat`.
fn asks(sums: &[(Sum, bool)]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut told: Vec<&String> = Vec::new();
    for (sum, _) in sums {
        let Some((_, _, way)) = sum.haul.as_ref().filter(|(_, _, way)| !way.is_empty()) else {
            parts.push(sum.asked.clone());
            continue;
        };
        if told.contains(&way) {
            continue;
        }
        told.push(way);
        let same = sums
            .iter()
            .filter_map(|(sum, or)| Some((sum.haul.as_ref()?, or)));
        let same: Vec<_> = same.filter(|((_, _, other), _)| other == way).collect();
        if same.len() < 2 {
            parts.push(sum.asked.clone());
            continue;
        }
        let loads = same
            .iter()
            .enumerate()
            .map(|(index, ((count, cargo, _), _))| {
                let of = if index == 0 { "loads of" } else { "of" };
                format!("{count} {of} {cargo}")
            });
        let any = same.iter().skip(1).all(|(_, or)| **or);
        let loads: Vec<String> = loads.collect();
        let loads = if any { loads.join(" or ") } else { list(loads) };
        parts.push(format!("{} {loads}", way.trim_start()));
    }
    parts.iter().map(|part| format!(", {part}")).collect()
}

/// Whether the event of a condition behind a variable gives the variable what a
/// medal asks of it: one map counts a smaller load for bronze and a larger one
/// for gold in the same variable.
fn leads_there(one: &Standing, asked: &[Standing]) -> bool {
    let effects = one.event.effects.iter().flat_map(|list| &list.effects);
    let mut sets = effects.filter_map(|effect| match (effect.action, effect.operation) {
        (Action::Variable(owner, number), Operation::Set) => Some((owner, number, effect.value)),
        _ => None,
    });
    !sets.any(|(owner, number, value)| {
        asked.iter().any(|medal| {
            let Operand::Value(operand) = medal.condition.operand else {
                return false;
            };
            let comparison = medal.condition.effective_comparison();
            medal.condition.measure == Measure::Variable(owner, number)
                && comparison.holds(value, operand) == Some(false)
        })
    })
}

/// Whether the event of a condition changes a variable a medal asks for itself.
fn sets_what_is_asked(one: &Standing, asked: &[Standing]) -> bool {
    let mut effects = one.event.effects.iter().flat_map(|list| &list.effects);
    effects.any(|effect| {
        let Action::Variable(owner, number) = effect.action else {
            return false;
        };
        let variable = Measure::Variable(owner, number);
        asked
            .iter()
            .any(|medal| medal.condition.measure == variable)
    })
}

/// `counts` says whether an amount of money is the medal's own to ask.
fn sum(one: &Standing, session: &Session, counts: bool) -> Option<Sum> {
    let own = one.subject.and_then(|subject| subject.territory);
    let land = |id: Option<i32>| -> Option<String> {
        let name = &session.territories()?.get(id?)?.name;
        Some(name.clone())
    };
    let done = one.holds == Some(true);
    // Track between a territory and a town or another territory.
    let joined = |what: String, territory: String| Sum {
        asked: format!("{what} joined to {territory}"),
        order: format!("Join {what} to another station in {territory}"),
        step: format!("{what} joined to {territory}"),
        done,
        territory: own,
        haul: None,
        what: What::Joined {
            place: what,
            territory: own.unwrap_or(0),
        },
    };
    match one.condition.measure {
        Measure::TerritoryToCity { .. } if one.condition.operand == Operand::Value(1) => {
            let scenario = session.scenario_rules()?;
            let town = scenario.cities.get(&one.condition.places[0])?;
            return Some(joined(town.clone(), land(own)?));
        }
        Measure::TerritoryToTerritory { .. } if one.condition.operand == Operand::Value(1) => {
            let other = land(Some(one.condition.places[0]))?;
            return Some(joined(other, land(own)?));
        }
        _ => {}
    }
    let Operand::Value(target) = one.condition.operand else {
        return None;
    };
    // More than anybody else has: the number written beside it is not looked at.
    if one.condition.comparison == Comparison::Highest && counts {
        let (what, whose) = match one.condition.measure {
            Measure::CompanyBookValue => ("book value", "companies"),
            Measure::PlayerNetWorth => ("fortune", "players"),
            _ => return None,
        };
        let now = dollars(one.value.unwrap_or(0));
        return Some(Sum {
            asked: format!("the highest {what} of all {whose}"),
            order: format!("Have the highest {what} of all {whose}"),
            step: format!("Highest {what} of all {whose}: yours is {now}"),
            done,
            territory: None,
            haul: None,
            what: What::Highest,
        });
    }
    // The one company there may be is the player's: another condition asks for theirs.
    if (one.condition.measure, target) == (Measure::Companies, 1)
        && one.condition.effective_comparison() == Comparison::Equal
        && counts
    {
        let others = one.value.unwrap_or(1).saturating_sub(1);
        return Some(Sum {
            asked: "no other company".to_string(),
            order: "Be the only company left".to_string(),
            step: match others {
                0 => "No other company there".to_string(),
                1 => "No other company left: there is 1".to_string(),
                _ => format!("No other company left: there are {others}"),
            },
            done,
            territory: None,
            haul: None,
            what: What::Alone,
        });
    }
    if one.condition.comparison != Comparison::AtLeast {
        return None;
    }
    let (target, now) = (i64::from(target), one.value.unwrap_or(0));
    let money = |what: &str, wanted: What| Sum {
        asked: format!("{what} {}", dollars(target)),
        order: {
            let article = if what.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!("Reach {article} {what} of {}", dollars(target))
        },
        step: format!("{} {} of {}", capital(what), dollars(now), dollars(target)),
        done,
        territory: None,
        haul: None,
        what: wanted,
    };
    Some(match one.condition.measure {
        // Loads and towns may be counted behind a variable, as lines are.
        Measure::Loads(haul, _) | Measure::CargoLoads(haul, _, _) => {
            let (way, at) = match haul {
                Haul::Game | Haul::Company => (String::new(), None),
                Haul::ToTerritory | Haul::ToTerritoryByCompany => {
                    (format!(" to {}", land(own)?), Some((Way::To, own?)))
                }
                Haul::FromTerritory | Haul::FromTerritoryByCompany => {
                    (format!(" from {}", land(own)?), Some((Way::From, own?)))
                }
            };
            let named = one.condition.cargo.as_deref();
            let named = named.map(|name| String::from_utf8_lossy(name).into_owned());
            let cargo = named.as_ref().map(|name| plain_name(name).to_lowercase());
            let of = cargo.as_ref();
            let of = of.map_or(String::new(), |cargo| format!(" of {cargo}"));
            Sum {
                asked: format!("{target} loads{of}{way}"),
                order: format!("Haul {target} loads{of}{way}"),
                step: format!("{now} of {target} loads{of}{way}"),
                done,
                territory: at.map(|(_, territory)| territory),
                haul: cargo.map(|cargo| (target, cargo, way)),
                what: What::Loads {
                    count: target,
                    now,
                    cargo: named,
                    at,
                },
            }
        }
        Measure::CompanyCitiesConnected => Sum {
            asked: format!("{target} towns joined"),
            order: format!("Join {target} towns"),
            step: format!("{now} of {target} towns joined"),
            done,
            territory: None,
            haul: None,
            what: What::Towns(target),
        },
        _ if !counts => return None,
        Measure::CompanyTerritoriesConnected => Sum {
            asked: format!("{target} territories joined"),
            order: format!("Join {target} territories by track"),
            step: format!("{now} of {target} territories joined"),
            done,
            territory: None,
            haul: None,
            what: What::Territories(target),
        },
        Measure::CompanyTrackMiles => {
            let [target_words, now] = [target, now].map(grouped);
            Sum {
                asked: format!("{target_words} miles of track"),
                order: format!("Lay {target_words} miles of track"),
                step: format!("{now} of {target_words} miles of track"),
                done,
                territory: None,
                haul: None,
                what: What::Track(target),
            }
        }
        Measure::CompanySpeed(class, period) => {
            let what = match class {
                TrainClass::All => "average speed",
                TrainClass::Express => "average speed of passengers and mail",
                TrainClass::Freight => "average speed of freight",
            };
            // The original leaves the running year out until it is over.
            let past = match period {
                Period::LifeToDate => " in past years",
                Period::YearToDate => " this year",
            };
            Sum {
                asked: format!("{what} {target} mph"),
                order: format!("Reach an {what} of {target} mph"),
                step: format!("{} {now} of {target} mph{past}", capital(what)),
                done,
                territory: None,
                haul: None,
                what: What::Speed(target),
            }
        }
        Measure::CompanyBookValue => money("book value", What::BookValue(target)),
        Measure::CompanyCash => money("company cash", What::Cash(target)),
        Measure::CompanyRevenue(_) => money("revenue", What::Revenue(target)),
        Measure::CompanyProfit(_) => money("profit", What::Profit(target)),
        Measure::CompanyIndustryProfit(_) => money("industry profit", What::IndustryProfit(target)),
        Measure::CompanyElectricity(_) => {
            let wanted = What::Electricity(target);
            let [now, target] = [now, target].map(grouped);
            Sum {
                asked: format!("{target} GWh of electricity"),
                order: format!("Make {target} GWh of electricity in your own power plants"),
                step: format!("Electricity {now} of {target} GWh"),
                done,
                territory: None,
                haul: None,
                what: wanted,
            }
        }
        Measure::SeededArea => {
            let wanted = What::Seeded(target);
            let [now, target] = [now, target].map(grouped);
            Sum {
                asked: format!("{target} sq. miles seeded"),
                order: format!(
                    "Seed {target} square miles: a train sows the barren land it passes for the \
                     first time"
                ),
                step: format!("Seeded {now} of {target} sq. miles"),
                done,
                territory: None,
                haul: None,
                what: wanted,
            }
        }
        Measure::PlayerNetWorth => Sum {
            order: format!("Be worth {} yourself, in cash and shares", dollars(target)),
            ..money("fortune of your own", What::NetWorth(target))
        },
        _ => return None,
    })
}

/// Dollars in few letters: `$30M`, `$2,720K`.
fn dollars(sum: i64) -> String {
    if sum >= 1_000_000 && sum % 1_000_000 == 0 {
        format!("${}M", sum / 1_000_000)
    } else {
        money(sum as f64)
    }
}

/// `A, B and C`.
fn list(names: Vec<String>) -> String {
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// Lines between towns in words: `A to B, C and D` where all start in one town, and
/// `A to B and C; D to E` where some do.
fn connect(lines: &[Line]) -> String {
    let mut hubs: Vec<(&String, Vec<String>)> = Vec::new();
    for ([from, to], _) in lines {
        match hubs.iter_mut().find(|(hub, _)| *hub == from) {
            Some((_, ends)) => ends.push(to.clone()),
            None => hubs.push((from, vec![to.clone()])),
        }
    }
    match lines {
        [] => String::new(),
        [([from, to], _)] => format!("{from} and {to}"),
        _ if hubs.len() < lines.len() => {
            let hubs = hubs.into_iter();
            let parts: Vec<String> = hubs
                .map(|(hub, ends)| format!("{hub} to {}", list(ends)))
                .collect();
            parts.join("; ")
        }
        _ => list(
            lines
                .iter()
                .map(|([from, to], _)| format!("{from} to {to}"))
                .collect(),
        ),
    }
}

/// The first year in which a scenario is lost by its date, whatever else stands.
fn lost_from(session: &Session, start: i32) -> Option<i32> {
    let standing = session.standing(Verdict::Lost);
    let direct = standing.iter().filter(|one| one.direct);
    let events: Vec<&ScenarioEvent> = direct
        .map(|one| one.event)
        .filter(|event| !session.is_shut(event))
        .collect();
    let lost = |year: &i32| {
        events
            .iter()
            .any(|event| holds_by_date(event, start, *year))
    };
    (start + 1..=start + LATEST).find(lost)
}

/// How many years ahead a loss is looked for: longer than any scenario goes on.
const LATEST: i32 = 200;

/// Whether an event holds in a year by its conditions on the date alone, joined in their
/// order as the rules do: what the others say is not known.
fn holds_by_date(event: &ScenarioEvent, start: i32, year: i32) -> bool {
    let months = match event.trigger {
        Trigger::YearBeginning => 1..=1,
        Trigger::YearEnd => 12..=12,
        _ => 1..=12,
    };
    let by_date = |condition: &Condition, month: i32| {
        let Operand::Value(value) = condition.operand else {
            return None;
        };
        let now = match condition.measure {
            Measure::CurrentYear => year,
            Measure::YearsElapsed => year - start,
            Measure::CurrentYearMonth => year * 100 + month,
            _ => return None,
        };
        condition.effective_comparison().holds(now, value)
    };
    months.into_iter().any(|month| {
        let mut all = None;
        for (index, condition) in event.conditions.iter().enumerate() {
            let one = by_date(condition, month);
            all = match (index, condition.join) {
                (0, _) | (_, Join::Start) => one,
                (_, Join::And) if all == Some(false) || one == Some(false) => Some(false),
                (_, Join::Or) if all == Some(true) || one == Some(true) => Some(true),
                (_, Join::And | Join::Or) => all.and(one),
                (_, Join::Unknown(_)) => return false,
            };
        }
        all == Some(true)
    })
}

/// A condition on the year in words, and the first and last year it can hold in.
fn deadline(one: &Standing, start: i32) -> Option<(String, [i32; 2])> {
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
        Comparison::AtMost => (format!("by {year}"), [i32::MIN, year]),
        Comparison::Less => (format!("before {year}"), [i32::MIN, year - 1]),
        Comparison::Equal => (format!("in {year}"), [year, year]),
        Comparison::AtLeast => (format!("from {year}"), [year, i32::MAX]),
        Comparison::Greater => (format!("after {year}"), [year + 1, i32::MAX]),
        _ => return None,
    })
}

pub fn money(sum: f64) -> String {
    if sum < 0.0 {
        return format!("-{}", money(-sum));
    }
    let (whole, unit) = if sum.abs() >= 10_000.0 {
        ((sum / 1_000.0).round() as i64, "K")
    } else {
        (sum.round() as i64, "")
    };
    let digits = whole.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let sign = if whole < 0 { "-" } else { "" };
    format!("{sign}${grouped}{unit}")
}

/// Dollars as they are said to one who watches: `$493K` below a million, `$1.4M` from there.
pub fn few_letters(sum: f64) -> String {
    let thousands = (sum.abs() / 1_000.0).round();
    let sign = if sum < 0.0 { "-" } else { "" };
    match thousands {
        few if few < 1.0 => format!("{sign}${:.0}", sum.abs()),
        few if few < 1_000.0 => format!("{sign}${few:.0}K"),
        many => format!("{sign}${:.1}M", many / 1_000.0),
    }
}

/// `words` with each sum of thousands or millions in them as [`few_letters`] says it. A sum
/// that `of` follows is what there is of a target: it is not rounded up, so that `$29.9M of
/// $30M` is not taken for all of it. Whole millions stay as they are.
pub fn shorter(words: &str) -> String {
    let mut said = String::new();
    let mut rest = words;
    while let Some(at) = rest.find('$') {
        said.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find(|letter: char| !letter.is_ascii_digit() && letter != ',');
        let end = end.map_or(rest.len(), |end| end + 1);
        let sum = rest[1..end].replace(',', "").parse::<f64>();
        let after = &rest[end..];
        match (sum, after.strip_prefix('K')) {
            (Ok(sum), Some(after)) if sum >= 1_000.0 => {
                let sum = match after.starts_with(" of ") {
                    true => (sum / 100.0).floor() * 100.0,
                    false => sum,
                };
                said.push_str(&few_letters(sum * 1_000.0));
                rest = after;
            }
            _ => {
                said.push_str(&rest[..end]);
                rest = after;
            }
        }
    }
    said + rest
}

pub fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

pub fn grouped(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    if value < 0 {
        out.push('-');
    }
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod money_tests {
    use super::*;

    /// *Pacific Coastal* takes coal or uranium.
    #[test]
    fn loads_of_which_some_will_do_are_said_so() {
        let loads = |count: i64, cargo: &str| Sum {
            asked: format!("{count} loads of {cargo} to Cali"),
            order: String::new(),
            step: String::new(),
            done: false,
            territory: None,
            haul: Some((count, cargo.to_string(), " to Cali".to_string())),
            what: What::Alone,
        };
        let both = |or| asks(&[(loads(20, "coal"), false), (loads(10, "uranium"), or)]);
        assert_eq!(both(false), ", to Cali 20 loads of coal and 10 of uranium");
        assert_eq!(both(true), ", to Cali 20 loads of coal or 10 of uranium");
    }

    #[test]
    fn sums_are_said_in_one_form() {
        for (words, short) in [
            ("for $493K.", "for $493K."),
            ("for $1019K.", "for $1.0M."),
            ("for $1,694K, now", "for $1.7M, now"),
            ("Book value $29,980K of $30M", "Book value $29.9M of $30M"),
            ("Cash $1,200 of $2,500K", "Cash $1,200 of $2.5M"),
            ("$12 a share and $", "$12 a share and $"),
        ] {
            assert_eq!(shorter(words), short);
        }
        assert_eq!(few_letters(999_600.0), "$1.0M");
        assert_eq!(few_letters(-20_400.0), "-$20K");
        assert_eq!(few_letters(80.0), "$80");
    }
}
