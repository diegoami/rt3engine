//! A scenario's own rules: evaluates the events of a map
//! ([`rt3_kit::events::read_scenario`]) as the original's evaluator does
//! (`0x004323a0`, `docs/evidence/scenario-events-v1.md`), against a table of
//! [`Facts`].
//!
//! What the facts cannot give is **unanswered**: neither true nor false. A
//! rule whose result hangs on it does not hold and is remembered, so that a
//! medal nobody can judge is never given or refused silently.
//!
//! Declared, where the original does more: a choice is reported and none of
//! its answers is applied; an effect that lasts for a time, and every effect
//! but the medals, the loss and the variables, is handed to the caller.

use std::collections::{BTreeMap, BTreeSet};

use rt3_kit::events::kind::{scope, Action, Measure, Medal, Owner};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, EffectList, Join, Mode, Operand, Operation, Scenario,
    ScenarioEvent, Target, Territory, Tested, Trigger,
};

/// A company or a player that rules are tested against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Party {
    pub id: i32,
    pub human: bool,
}

/// Whom one test of an event is about; `None` where the event asks for none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Subject {
    pub company: Option<Party>,
    pub player: Option<Party>,
    pub territory: Option<i32>,
}

/// A measure to give the present value of.
#[derive(Debug, Clone, Copy)]
pub struct Question<'a> {
    pub measure: Measure,
    /// The cargo's name, for a measure of one cargo.
    pub cargo: Option<&'a [u8]>,
    /// The city or territory ids of a connection.
    pub places: [i32; 2],
    pub subject: Subject,
}

/// What a session knows. Dates, ids and variables are the evaluator's own;
/// everything else is asked for.
pub trait Facts {
    fn start_year(&self) -> i32;
    /// The year and the month, 1 to 12, that the moment belongs to: at the end
    /// of a period the period that ends.
    fn date(&self) -> (i32, i32);
    fn companies(&self) -> Vec<Party>;
    fn players(&self) -> Vec<Party>;
    /// The player who runs a company.
    fn chairman(&self, company: i32) -> Option<Party>;
    /// The ids of the territories that hold land.
    fn territories(&self) -> Vec<i32>;
    /// The value of a measure, 1 or 0 for a yes-or-no one, or `None` when the
    /// session does not know.
    fn value(&self, question: &Question) -> Option<i64>;
}

/// How a scenario ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Won(Medal),
    Lost,
}

/// What the rules have done so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// The one-time events that have held.
    done: BTreeSet<usize>,
    /// By owner (0 game, 1 company, 2 player, 3 territory), its id and the
    /// variable's number. Absent is 0.
    variables: BTreeMap<(u8, i32, u8), i32>,
    verdict: Option<Verdict>,
    /// The events whose last test could not be answered.
    unanswered: BTreeSet<usize>,
}

impl State {
    pub fn verdict(&self) -> Option<Verdict> {
        self.verdict
    }

    /// The ids of the events whose last test could not be answered.
    pub fn unanswered(&self) -> impl Iterator<Item = usize> + '_ {
        self.unanswered.iter().copied()
    }

    /// The state as text, for a session's digest: one line a part, empty for
    /// a fresh state.
    pub fn canonical(&self) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        let list = |ids: &BTreeSet<usize>| {
            ids.iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        };
        if !self.done.is_empty() {
            writeln!(out, "done {}", list(&self.done)).unwrap();
        }
        for ((owner, id, number), value) in &self.variables {
            writeln!(out, "variable {owner} {id} {number} {value}").unwrap();
        }
        if !self.unanswered.is_empty() {
            writeln!(out, "unanswered {}", list(&self.unanswered)).unwrap();
        }
        match self.verdict {
            None => {}
            Some(Verdict::Won(medal)) => {
                writeln!(out, "won {}", medal_name(medal)).unwrap();
            }
            Some(Verdict::Lost) => out.push_str("lost\n"),
        }
        out
    }
}

/// The medal's name, as the session writes it.
pub fn medal_name(medal: Medal) -> &'static str {
    match medal {
        Medal::Gold => "gold",
        Medal::Silver => "silver",
        Medal::Bronze => "bronze",
    }
}

/// An effect the evaluator leaves to the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub action: Action,
    pub value: i32,
    pub operation: Operation,
    /// Years and months after which the original undoes it.
    pub lasts: Option<(i32, i32)>,
    pub name: Option<Vec<u8>>,
    pub subject: Subject,
}

/// An event that held.
#[derive(Debug, Clone, PartialEq)]
pub struct Fired {
    pub event: usize,
    /// It asks the player, and its effects wait for an answer.
    pub choice: bool,
    pub changes: Vec<Change>,
}

/// How one condition of a verdict stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing<'a> {
    pub condition: &'a Condition,
    /// The event it is a condition of.
    pub event: &'a ScenarioEvent,
    /// Whom it is tested for: the first the event is about, if there is any.
    pub subject: Option<Subject>,
    /// Of an event that gives the verdict, not of one that changes a variable
    /// it reads.
    pub direct: bool,
    /// The measure's present value, where the facts give it.
    pub value: Option<i64>,
    pub holds: Option<bool>,
}

/// A scenario's rules: a boot input of a session.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    events: Vec<ScenarioEvent>,
}

impl Rules {
    pub fn new(scenario: Scenario) -> Rules {
        Rules {
            events: scenario.events,
        }
    }

    /// The events, in the order they are evaluated within one moment.
    pub fn events(&self) -> &[ScenarioEvent] {
        &self.events
    }

    /// The verdicts the scenario can come to, each once.
    pub fn verdicts(&self) -> Vec<Verdict> {
        [
            Verdict::Won(Medal::Gold),
            Verdict::Won(Medal::Silver),
            Verdict::Won(Medal::Bronze),
            Verdict::Lost,
        ]
        .into_iter()
        .filter(|verdict| self.events.iter().any(|event| gives(event, *verdict)))
        .collect()
    }

    /// How each condition a verdict hangs on stands, for the subject each event
    /// tests first: those of the events that give it, then those behind its
    /// variables.
    pub fn standing(
        &self,
        verdict: Verdict,
        facts: &dyn Facts,
        state: &State,
    ) -> Vec<Standing<'_>> {
        let mut all = Vec::new();
        for event in self.behind(verdict) {
            let subject = subjects(event, facts).into_iter().next();
            let direct = gives(event, verdict);
            for condition in &event.conditions {
                all.push(Standing {
                    condition,
                    event,
                    subject,
                    direct,
                    value: subject.and_then(|subject| present(condition, facts, state, subject)),
                    holds: subject.and_then(|subject| test(condition, facts, state, subject)),
                });
            }
        }
        all
    }

    /// The events a verdict hangs on: those that give it, then those that
    /// change a variable any of them reads, and so on.
    fn behind(&self, verdict: Verdict) -> Vec<&ScenarioEvent> {
        let mut found: Vec<&ScenarioEvent> = self
            .events
            .iter()
            .filter(|event| gives(event, verdict))
            .collect();
        let mut next = 0;
        while let Some(event) = found.get(next).copied() {
            for condition in &event.conditions {
                let Measure::Variable(owner, number) = condition.measure else {
                    continue;
                };
                for other in &self.events {
                    let known = found.iter().any(|event| event.id == other.id);
                    if !known && changes(other, owner, number) {
                        found.push(other);
                    }
                }
            }
            next += 1;
        }
        found
    }

    /// Every measure a verdict hangs on: those of the events that give it, and
    /// of the events that change a variable any of them reads. The evaluator's
    /// own measures are left out.
    pub fn needs(&self, verdict: Verdict) -> Vec<Measure> {
        let mut needed: Vec<Measure> = Vec::new();
        for event in self.behind(verdict) {
            for condition in &event.conditions {
                let measure = condition.measure;
                if !own(measure) && !needed.contains(&measure) {
                    needed.push(measure);
                }
            }
        }
        needed
    }

    /// Whether everything a verdict hangs on can be answered by facts that know
    /// the measures `known` names, given the cargo of those that count one.
    pub fn answerable(
        &self,
        verdict: Verdict,
        known: impl Fn(Measure, Option<&[u8]>) -> bool,
    ) -> bool {
        self.verdicts().contains(&verdict)
            && self.comes_without_a_choice(verdict)
            && self
                .behind(verdict)
                .into_iter()
                .flat_map(|event| &event.conditions)
                .all(|condition| {
                    let ranks = matches!(
                        condition.effective_comparison(),
                        Comparison::Highest | Comparison::Lowest
                    );
                    let measure = condition.measure;
                    !ranks
                        && matches!(condition.operand, Operand::Value(_))
                        && (own(measure) || known(measure, condition.cargo.as_deref()))
                })
    }

    /// Whether some event can give the verdict when no choice is ever answered,
    /// as none is yet. An event cannot when it asks a variable for a value that
    /// only the answers of choices would give it.
    fn comes_without_a_choice(&self, verdict: Verdict) -> bool {
        let mut can: Vec<&ScenarioEvent> = Vec::new();
        loop {
            // The other lists of an event are for the answers of its choice.
            let set = |owner, number| {
                let mut effects = can.iter().flat_map(|event| &event.effects[0].effects);
                effects.any(|effect| effect.action == Action::Variable(owner, number))
            };
            let reachable = |event: &&ScenarioEvent| {
                let mut plain = event.conditions.iter().skip(1);
                // One part of an *or* is enough, which is not looked into.
                !plain.all(|one| one.join == Join::And)
                    || event.conditions.iter().all(|one| {
                        let (Measure::Variable(owner, number), Operand::Value(asked)) =
                            (one.measure, one.operand)
                        else {
                            return true;
                        };
                        let untouched = one.effective_comparison().holds(0, asked);
                        untouched != Some(false) || set(owner, number)
                    })
            };
            let next: Vec<&ScenarioEvent> = self
                .events
                .iter()
                .filter(|event| !asks(event) && event.mode != Mode::Multiplayer)
                .filter(reachable)
                .collect();
            if next.len() == can.len() {
                return can.iter().any(|event| gives(event, verdict));
            }
            can = next;
        }
    }

    /// Whether an answer to one of the scenario's choices gives the right to a
    /// territory. No choice is applied yet, so nothing would give back one that
    /// an event took.
    pub fn given_by_choice(&self, territory: i32) -> bool {
        self.events.iter().any(|event| {
            let mut effects = event.effects.iter().flat_map(|list| &list.effects);
            asks(event)
                && event.mode != Mode::Multiplayer
                && event.territory == Territory::One(territory as u32)
                && effects.any(|one| one.action == Action::TerritoryAccess && one.value != 0)
        })
    }

    /// Evaluates every event of one moment, in order, and returns those that
    /// held. After a verdict nothing is evaluated.
    pub fn evaluate(&self, trigger: Trigger, facts: &dyn Facts, state: &mut State) -> Vec<Fired> {
        let mut fired = Vec::new();
        for event in &self.events {
            if state.verdict.is_some() {
                break;
            }
            if event.trigger != trigger
                || event.mode == Mode::Multiplayer
                || event.conditions.is_empty()
                || state.done.contains(&event.id)
            {
                continue;
            }
            state.unanswered.remove(&event.id);
            for subject in subjects(event, facts) {
                match holds(event, facts, state, subject) {
                    Some(false) => {}
                    None => {
                        state.unanswered.insert(event.id);
                    }
                    Some(true) => {
                        let choice = event.display == Display::Choice;
                        let changes = if choice {
                            Vec::new()
                        } else {
                            apply(&event.effects[0], facts, state, subject)
                        };
                        fired.push(Fired {
                            event: event.id,
                            choice,
                            changes,
                        });
                        if event.once {
                            state.done.insert(event.id);
                            state.unanswered.remove(&event.id);
                            break;
                        }
                    }
                }
            }
        }
        fired
    }
}

/// Whether an event's effects wait for the answer to a choice.
fn asks(event: &ScenarioEvent) -> bool {
    event.display == Display::Choice || event.trigger == Trigger::AfterChoice
}

fn gives(event: &ScenarioEvent, verdict: Verdict) -> bool {
    let wanted = match verdict {
        Verdict::Won(medal) => Action::Win(medal),
        Verdict::Lost => Action::Lose,
    };
    event.mode != Mode::Multiplayer
        && event
            .effects
            .iter()
            .flat_map(|list| &list.effects)
            .any(|effect| effect.action == wanted)
}

fn changes(event: &ScenarioEvent, owner: Owner, number: u8) -> bool {
    event.mode != Mode::Multiplayer
        && event
            .effects
            .iter()
            .flat_map(|list| &list.effects)
            .any(|effect| effect.action == Action::Variable(owner, number))
}

/// The measures the evaluator answers itself.
fn own(measure: Measure) -> bool {
    matches!(
        measure,
        Measure::Always
            | Measure::Never
            | Measure::ForceCompanies
            | Measure::ForcePlayers
            | Measure::ForceTerritories
            | Measure::YearsElapsed
            | Measure::StartYear
            | Measure::CurrentYear
            | Measure::CurrentMonth
            | Measure::CurrentYearMonth
            | Measure::CompanyId
            | Measure::PlayerId
            | Measure::TerritoryId
            | Measure::Variable(..)
            | Measure::Multiplayer
    )
}

/// The object classes an event is tested against (`0x0042d700`): those its
/// measures read, but the first `Always` asks for all and the first `Never`
/// for none. `None` for an unknown measure.
fn classes(event: &ScenarioEvent) -> Option<u8> {
    let mut mask = 0;
    for condition in &event.conditions {
        match condition.measure {
            Measure::Always => return Some(scope::COMPANY | scope::PLAYER | scope::TERRITORY),
            Measure::Never => return Some(0),
            measure => mask |= measure.scope()?,
        }
    }
    Some(mask)
}

/// Whom an event is tested against in turn: every combination of the
/// territories, companies (the last first) and players its measures and its
/// filters call for.
fn subjects(event: &ScenarioEvent, facts: &dyn Facts) -> Vec<Subject> {
    // An unknown measure is unanswered for whomever it is asked about.
    let mask = classes(event).unwrap_or(0);
    let territories: Vec<Option<i32>> = match event.territory {
        Territory::None => vec![None],
        _ if mask & scope::TERRITORY == 0 => vec![None],
        Territory::All => facts.territories().into_iter().map(Some).collect(),
        Territory::One(id) => facts
            .territories()
            .into_iter()
            .filter(|territory| *territory == id as i32)
            .map(Some)
            .collect(),
    };
    let parties = |tested: Tested, class: u8, all: Vec<Party>| -> Vec<Option<Party>> {
        if mask & class == 0 || tested == Tested::None {
            return vec![None];
        }
        all.into_iter()
            .filter(|party| match tested {
                Tested::Human => party.human,
                Tested::Computer => !party.human,
                Tested::One | Tested::Unknown(_) => false,
                Tested::All | Tested::None => true,
            })
            .map(Some)
            .collect()
    };
    let mut companies = parties(event.companies, scope::COMPANY, facts.companies());
    companies.reverse();
    let players = parties(event.players, scope::PLAYER, facts.players());
    let mut all = Vec::new();
    for territory in territories {
        for company in &companies {
            for player in &players {
                all.push(Subject {
                    company: *company,
                    player: *player,
                    territory,
                });
            }
        }
    }
    all
}

/// Whether an event's conditions hold for a subject: folded left to right with
/// no precedence. `None` when that hangs on something not known.
fn holds(
    event: &ScenarioEvent,
    facts: &dyn Facts,
    state: &State,
    subject: Subject,
) -> Option<bool> {
    let mut all = Some(true);
    for (index, condition) in event.conditions.iter().enumerate() {
        let one = test(condition, facts, state, subject);
        all = match (index, condition.join) {
            (0, _) | (_, Join::Start) => one,
            (_, Join::And) => match (all, one) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            },
            (_, Join::Or) => match (all, one) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            },
            // The original leaves such a condition out.
            (_, Join::Unknown(_)) => all,
        };
    }
    all
}

fn test(condition: &Condition, facts: &dyn Facts, state: &State, subject: Subject) -> Option<bool> {
    match condition.measure {
        Measure::Always => return Some(true),
        Measure::Never => return Some(false),
        _ => {}
    }
    let value = present(condition, facts, state, subject)?;
    let Operand::Value(operand) = condition.operand else {
        // No shipped map compares with a present value.
        return None;
    };
    let value = value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    match condition.effective_comparison() {
        Comparison::Highest | Comparison::Lowest => None,
        comparison => comparison.holds(value, operand),
    }
}

/// The present value of a condition's measure for a subject.
fn present(
    condition: &Condition,
    facts: &dyn Facts,
    state: &State,
    subject: Subject,
) -> Option<i64> {
    let (year, month) = facts.date();
    let id = |party: Option<Party>| party.map(|party| i64::from(party.id));
    Some(match condition.measure {
        Measure::Always | Measure::Never => return None,
        Measure::ForceCompanies | Measure::ForcePlayers | Measure::ForceTerritories => 1,
        Measure::YearsElapsed => i64::from(year - facts.start_year()),
        Measure::StartYear => i64::from(facts.start_year()),
        Measure::CurrentYear => i64::from(year),
        Measure::CurrentMonth => i64::from(month),
        Measure::CurrentYearMonth => i64::from(year * 100 + month),
        Measure::Multiplayer => 0,
        Measure::CompanyId => id(subject.company)?,
        Measure::PlayerId => id(subject.player)?,
        Measure::TerritoryId => i64::from(subject.territory?),
        Measure::Variable(owner, number) => {
            let key = variable(owner, number, subject)?;
            i64::from(state.variables.get(&key).copied().unwrap_or(0))
        }
        measure => facts.value(&Question {
            measure,
            cargo: condition.cargo.as_deref(),
            places: condition.places,
            subject,
        })?,
    })
}

/// The key of a variable of the subject, or `None` when the subject has no
/// such owner.
fn variable(owner: Owner, number: u8, subject: Subject) -> Option<(u8, i32, u8)> {
    Some(match owner {
        Owner::Game => (0, 0, number),
        Owner::Company => (1, subject.company?.id, number),
        Owner::Player => (2, subject.player?.id, number),
        Owner::Territory => (3, subject.territory?, number),
    })
}

/// Applies an effect list to the subjects its target names (`0x00432130`), and
/// returns what is left to the caller.
fn apply(list: &EffectList, facts: &dyn Facts, state: &mut State, tested: Subject) -> Vec<Change> {
    let companies = |keep: fn(&Party) -> bool| -> Vec<Subject> {
        facts
            .companies()
            .into_iter()
            .rev()
            .filter(keep)
            .map(|company| Subject {
                company: Some(company),
                ..Subject::default()
            })
            .collect()
    };
    let players = |keep: fn(&Party) -> bool| -> Vec<Subject> {
        facts
            .players()
            .into_iter()
            .rev()
            .filter(keep)
            .map(|player| Subject {
                player: Some(player),
                ..Subject::default()
            })
            .collect()
    };
    let targets = match list.target {
        Target::Tested => vec![tested],
        Target::Game => vec![Subject::default()],
        Target::AllCompanies => companies(|_| true),
        Target::HumanCompanies => companies(|party| party.human),
        Target::ComputerCompanies => companies(|party| !party.human),
        Target::Territories => facts
            .territories()
            .into_iter()
            .rev()
            .filter(|id| list.territory < 1 || *id == list.territory)
            .map(|id| Subject {
                territory: Some(id),
                ..Subject::default()
            })
            .collect(),
        Target::AllPlayers => players(|_| true),
        Target::HumanPlayers => players(|party| party.human),
        Target::ComputerPlayers => players(|party| !party.human),
        Target::Unknown(_) => Vec::new(),
    };
    let mut left = Vec::new();
    for mut subject in targets {
        // An effect on a company reaches its chairman too.
        if let (Some(company), None) = (subject.company, subject.player) {
            subject.player = facts.chairman(company.id);
        }
        for effect in &list.effects {
            let verdict = match effect.action {
                Action::Win(medal) => Some(Verdict::Won(medal)),
                Action::Lose => Some(Verdict::Lost),
                _ => None,
            };
            if verdict.is_some() {
                // The first verdict stands.
                state.verdict = state.verdict.or(verdict);
                continue;
            }
            if let (Action::Variable(owner, number), None) = (effect.action, effect.lasts) {
                let Some(key) = variable(owner, number, subject) else {
                    continue;
                };
                let held = state.variables.entry(key).or_insert(0);
                match effect.operation {
                    Operation::Add => *held = held.saturating_add(effect.value),
                    Operation::Flag | Operation::Set => *held = effect.value,
                    Operation::Build | Operation::Unknown(_) => {}
                }
                continue;
            }
            left.push(Change {
                action: effect.action,
                value: effect.value,
                operation: effect.operation,
                lasts: effect.lasts,
                name: effect.name.clone(),
                subject,
            });
        }
    }
    left
}
