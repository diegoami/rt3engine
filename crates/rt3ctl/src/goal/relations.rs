//! A medal that asks for a standing with many countries, as *Alternate USA* does (#754): each
//! year's end adds a point with a country or takes one, by what was hauled in that year alone,
//! and so many countries have to stand at so many points at once.

use super::{list, sum, Want, What};
use engine::rules::Standing;
use engine::session::Session;
use rt3_kit::events::kind::{Action, Measure, Owner};
use rt3_kit::events::scenario::{
    Comparison, Join, Mode, Operand, Operation, ScenarioEvent, Territory,
};

/// The standing that a medal asks for, and how it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Relations {
    /// The points it takes with each.
    pub points: i64,
    /// With how many countries at once, as a year ends.
    pub countries: i64,
    /// Every country that counts, in the map's order.
    pub partners: Vec<Partner>,
}

/// A country that counts.
#[derive(Debug, Clone, PartialEq)]
pub struct Partner {
    pub territory: i32,
    pub name: String,
    pub points: i64,
    /// Whether years count here yet: from the week on in which the company may build there.
    pub counts: bool,
    /// What a year's end does, by what was hauled in the year.
    pub yearly: Vec<Yearly>,
}

/// Points that a year's end gives or takes.
#[derive(Debug, Clone, PartialEq)]
pub struct Yearly {
    /// 1 or -1.
    pub points: i64,
    /// All of these are asked.
    pub needs: Vec<Need>,
    /// The first and the last year it holds in, where the map names them.
    pub years: [Option<i32>; 2],
}

/// So much to be hauled in a year, or less than so much.
#[derive(Debug, Clone, PartialEq)]
pub struct Need {
    /// `25 loads of grain to The Texhoma Republic`, or `$5,000 worth of goods to New
    /// England`.
    pub words: String,
    pub count: i64,
    /// This year's so far.
    pub now: i64,
    /// Less than `count` is what makes it hold.
    pub less: bool,
}

impl Yearly {
    /// Whether the year would count so if it ended now, leaving out whether the country counts.
    pub fn holds(&self, year: i32) -> bool {
        let [first, last] = self.years;
        first.is_none_or(|first| year >= first)
            && last.is_none_or(|last| year <= last)
            && self
                .needs
                .iter()
                .all(|need| (need.now < need.count) == need.less)
    }
}

/// The one variable that a condition reads, of its owner.
fn variable(measure: Measure, of: Owner) -> Option<u8> {
    match measure {
        Measure::Variable(owner, number) if owner == of => Some(number),
        _ => None,
    }
}

/// What an event adds to a variable each time.
fn adds(event: &ScenarioEvent, of: Owner, number: u8) -> Option<i64> {
    let mut effects = event.effects[0].effects.iter();
    let added = effects.find(|effect| {
        effect.action == Action::Variable(of, number) && effect.operation == Operation::Add
    })?;
    (!event.once && event.mode != Mode::Multiplayer).then_some(i64::from(added.value))
}

/// A year that a condition names as the first or the last one.
fn bound(one: &Standing) -> Option<[Option<i32>; 2]> {
    let (Measure::CurrentYear, Operand::Value(year)) =
        (one.condition.measure, one.condition.operand)
    else {
        return None;
    };
    match one.condition.effective_comparison() {
        Comparison::Greater => Some([Some(year + 1), None]),
        Comparison::AtLeast => Some([Some(year), None]),
        Comparison::Less => Some([None, Some(year - 1)]),
        Comparison::AtMost => Some([None, Some(year)]),
        _ => None,
    }
}

impl Relations {
    /// What the conditions of a medal ask, if it is such a one.
    pub(super) fn of_a_medal(session: &Session, direct: &[Standing]) -> Option<Relations> {
        let events = session.scenario_rules()?.rules.events();
        direct.iter().find_map(|one| {
            let number = variable(one.condition.measure, Owner::Game)?;
            let Operand::Value(countries) = one.condition.operand else {
                return None;
            };
            // Each country that stands well enough adds one as the year ends.
            let counter = events.iter().find(|event| {
                adds(event, Owner::Game, number) == Some(1) && event.territory == Territory::All
            })?;
            let of_points = |one: &&Standing| {
                variable(one.condition.measure, Owner::Territory).is_some()
                    && one.condition.comparison == Comparison::AtLeast
            };
            let mut found = Relations {
                points: 0,
                countries: i64::from(countries),
                partners: Vec::new(),
            };
            for all in session.standing_of(counter.id) {
                let own = all.iter().find(of_points)?;
                let (Operand::Value(points), Some(territory)) = (
                    own.condition.operand,
                    own.subject.and_then(|one| one.territory),
                ) else {
                    return None;
                };
                found.points = i64::from(points);
                // One that the map leaves out never counts.
                let others = all.iter().filter(|one| one.condition != own.condition);
                if others.clone().any(|one| one.holds == Some(false))
                    || found.partners.iter().any(|one| one.territory == territory)
                {
                    continue;
                }
                let of = variable(own.condition.measure, Owner::Territory)?;
                let name = &session.territories()?.get(territory)?.name;
                let (yearly, counts) = years(session, events, territory, of);
                found.partners.push(Partner {
                    territory,
                    name: name.clone(),
                    points: own.value.unwrap_or(0),
                    counts,
                    yearly,
                });
            }
            (!found.partners.is_empty()).then_some(found)
        })
    }

    /// How many countries stand where they should.
    pub fn there(&self) -> usize {
        let there = self.partners.iter().filter(|one| one.points >= self.points);
        there.count()
    }

    pub(super) fn asked_in_words(&self) -> String {
        format!(
            "{} points with each of {} countries at once",
            self.points, self.countries
        )
    }

    /// What has to be known to reach it, in two sentences.
    pub(super) fn hint(&self) -> String {
        "Loads count anew each year: enough of them add a point with a country, too few take one. \
         A country counts from when you may build there."
            .to_string()
    }

    pub(super) fn steps(&self) -> Vec<(String, bool)> {
        let step = |one: &Partner| {
            let words = format!("{} of {} points: {}", one.points, self.points, one.name);
            (words, one.points >= self.points)
        };
        self.partners.iter().map(step).collect()
    }

    pub(super) fn wants(&self) -> Vec<Want> {
        let want = |one: &Partner| Want {
            what: What::Points {
                count: self.points,
                now: one.points,
                territory: one.territory,
            },
            done: one.points >= self.points,
        };
        self.partners.iter().map(want).collect()
    }

    /// What to do next: what this year still lacks for a point, first where years count
    /// already.
    pub(super) fn order(&self) -> String {
        let short = |one: &&Partner| one.points < self.points;
        let lacking = |one: &Partner| {
            let raise = one.yearly.iter().find(|yearly| yearly.points > 0)?;
            let needs = raise.needs.iter().filter(|need| need.now < need.count);
            let needs: Vec<String> = needs.map(|need| need.words.clone()).collect();
            (!needs.is_empty()).then(|| format!("Haul {} within the year", list(needs)))
        };
        let open = self.partners.iter().filter(short).filter(|one| one.counts);
        let shut = self.partners.iter().filter(short).filter(|one| !one.counts);
        let next = open.chain(shut).find_map(lacking);
        next.unwrap_or_else(|| "Keep every country served, year by year".to_string())
    }
}

/// What each year's end does with a country, and whether years count there yet.
fn years(
    session: &Session,
    events: &[ScenarioEvent],
    territory: i32,
    of: u8,
) -> (Vec<Yearly>, bool) {
    let mut found = Vec::new();
    let mut counts = true;
    for event in events {
        let Some(points) = adds(event, Owner::Territory, of) else {
            continue;
        };
        if !matches!(event.territory, Territory::One(id) if id as i32 == territory) {
            continue;
        }
        let all = session.standing_of(event.id);
        let Some(all) = all.first() else { continue };
        let mut one = Yearly {
            points,
            needs: Vec::new(),
            years: [None, None],
        };
        for standing in all {
            if let Some([first, last]) = bound(standing) {
                one.years = [one.years[0].or(first), one.years[1].or(last)];
            } else if let Some(need) = need(standing, session) {
                one.needs.push(need);
            } else if variable(standing.condition.measure, Owner::Territory).is_some()
                && standing.condition.join != Join::Or
            {
                counts &= standing.holds != Some(false);
            }
        }
        if !one.needs.is_empty() {
            found.push(one);
        }
    }
    // What gives comes first, and the usual before what holds for some years alone.
    found.sort_by_key(|one| (-one.points, one.years[0].is_some()));
    (found, counts)
}

/// Loads or dollars that a condition asks for, or less than so many.
fn need(one: &Standing, session: &Session) -> Option<Need> {
    let Operand::Value(value) = one.condition.operand else {
        return None;
    };
    let (count, less) = match one.condition.comparison {
        Comparison::AtLeast => (i64::from(value), false),
        Comparison::Less => (i64::from(value), true),
        // None at all.
        Comparison::Equal if value == 0 => (1, true),
        _ => return None,
    };
    let now = one.value.unwrap_or(0);
    let words = match one.condition.measure {
        Measure::Loads(..) | Measure::CargoLoads(..) => {
            let mut condition = one.condition.clone();
            condition.comparison = Comparison::AtLeast;
            condition.operand = Operand::Value(count as i32);
            let asked = Standing {
                condition: &condition,
                ..one.clone()
            };
            let words = sum(&asked, session, true)?.asked;
            match count {
                1 => words.replacen("1 loads", "1 load", 1),
                _ => words,
            }
        }
        Measure::TerritoryRevenue(..) => {
            let id = one.subject?.territory?;
            let name = &session.territories()?.get(id)?.name;
            format!("${} worth of goods to {name}", super::grouped(count))
        }
        _ => return None,
    };
    Some(Need {
        words,
        count,
        now,
        less,
    })
}
