//! A scenario's own rules: evaluates the events of a map
//! ([`rt3_kit::events::read_scenario`]) as the original's evaluator does
//! (`0x004323a0`, `docs/evidence/scenario-events-v1.md`), against a table of
//! [`Facts`].
//!
//! What the facts cannot give is **unanswered**: neither true nor false. A
//! rule whose result hangs on it does not hold and is remembered, so that a
//! medal nobody can judge is never given or refused silently.
//!
//! There are two ways through a moment. [`Rules::evaluate`] is that of the games
//! made before the maps' choices were asked (#397): a choice is reported and none
//! of its answers is applied, and an effect that lasts for a time is handed to the
//! caller. A [`Course`] goes from event to event as the original does: it stops
//! where a choice is asked, goes on with the answer, and takes back what lasted for
//! a time. Every effect but the medals, the loss and the variables is the caller's.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rt3_kit::events::kind::{scope, Action, Measure, Medal, Owner};
use rt3_kit::events::progress::Progress;
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, EffectList, Join, Mode, Operand, Operation, Scenario,
    ScenarioEvent, Target, Territory, Tested, Trigger,
};
use rt3_kit::events::text::{self, Part};

use crate::effects::{place, Place};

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
    /// Whether the companies and players here are all there would be, so that they can be
    /// compared.
    fn knows_everybody(&self) -> bool {
        false
    }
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
    /// What is to be taken back of effects that last for a time, in the order they
    /// came. Only a [`Course`] has any.
    undo: Vec<Undo>,
    /// The day, the event and the kind that changed a sum or a variable of each
    /// object last, of events that change each only once.
    stamps: BTreeMap<Place, (u32, usize, i32)>,
}

/// An event the original makes to take back an effect (`0x00430b50`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Undo {
    /// Not before this year and, in a year, this month.
    year: i32,
    month: i32,
    /// As that month ends, else as it begins.
    at_end: bool,
    action: Action,
    value: i32,
    operation: Operation,
    name: Option<Vec<u8>>,
    subject: Subject,
}

/// The day a moment falls on: the year, the month from 1 and the day from 1 to 28.
/// At the end of a period it is the last day of that period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day {
    pub year: i32,
    pub month: i32,
    pub day: u32,
}

impl Day {
    fn serial(self) -> u32 {
        ((self.year * 12 + self.month) * 28) as u32 + self.day
    }
}

/// A way through the events of a moment ([`Rules::advance`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Course {
    trigger: Trigger,
    day: Day,
    /// The event it is at, and whom that is still to be tested for.
    at: usize,
    left: Option<VecDeque<Subject>>,
    /// The event at hand has said its text, or its choice was answered.
    said: bool,
    answer: Option<usize>,
    /// Whom the choice that is open is asked for.
    asked: Option<Subject>,
    /// A choice was asked: the events for the moment after one follow.
    chose: bool,
    /// What lasts for a time ends as in 1.06 ([`Course::by_1_06`]).
    restores: bool,
}

impl Course {
    pub fn new(trigger: Trigger, day: Day) -> Course {
        Course {
            trigger,
            day,
            at: 0,
            left: None,
            said: false,
            answer: None,
            asked: None,
            chose: false,
            restores: false,
        }
    }

    /// As 1.06 does it (`0x004d60be` to `0x004d6282`), what was set for a time goes
    /// back to what was there, and only what was changed is taken back.
    pub fn by_1_06(self, restores: bool) -> Course {
        Course { restores, ..self }
    }

    /// Answers the choice that is open: 0 for its first answer.
    pub fn answer(&mut self, answer: usize) {
        self.answer = Some(answer);
    }

    pub fn canonical(&self) -> String {
        let left = self.left.as_ref().map_or(0, VecDeque::len);
        format!(
            "{:?} {} {} {left} {}",
            self.trigger,
            self.day.serial(),
            self.at,
            u8::from(self.chose)
        )
    }
}

/// Where a [`Course`] came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The moment is over.
    Over,
    /// An event held.
    Held(Held),
    /// An event asks the player, and nothing goes on without an answer.
    Asks { event: usize, subject: Subject },
}

/// What an event that held does.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    /// `None` where something that lasted for a time ends.
    pub event: Option<usize>,
    pub subject: Subject,
    /// Its text is shown now: once for a moment, whomever it holds for.
    pub says: bool,
    /// The answer whose effects these are, for a choice.
    pub answer: Option<usize>,
    /// What is left to the caller, and where the original keeps those that stand.
    pub changes: Vec<(Change, Option<Place>)>,
}

/// How many answers a choice has: those before the first empty one.
pub fn answers(event: &ScenarioEvent) -> usize {
    let texts = event.answers.iter();
    texts.take_while(|text| !text.is_empty()).count()
}

/// Whether an event stops the game for an answer. One without a text or without
/// answers does not.
fn stops(event: &ScenarioEvent) -> bool {
    event.display == Display::Choice && !event.text.is_empty() && answers(event) > 0
}

impl State {
    /// How far the scenario of a save has come: which of the map's events are done, the
    /// variables by whose they are, and what ends an effect. The stamps of a day are not
    /// taken over: they tell nothing on another.
    pub(crate) fn of_a_save(
        progress: &Progress,
        verdict: Option<Verdict>,
        party: impl Fn(i32) -> Party,
    ) -> State {
        let variables = progress.sums.iter().filter_map(|sum| {
            let Action::Variable(_, number) = Action::from_kind(sum.kind) else {
                return None;
            };
            Some(((sum.holder.0, sum.holder.1, number), sum.value))
        });
        State {
            done: progress.done.iter().copied().collect(),
            variables: variables.collect(),
            verdict,
            undo: progress
                .ends
                .iter()
                .map(|end| Undo {
                    year: end.year,
                    month: end.month,
                    at_end: end.at_end,
                    action: end.effect.action,
                    value: end.effect.value,
                    operation: end.effect.operation,
                    name: end.effect.name.clone(),
                    subject: Subject {
                        company: end.company.map(&party),
                        player: end.player.map(&party),
                        territory: end.territory,
                    },
                })
                .collect(),
            ..State::default()
        }
    }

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
        for undo in &self.undo {
            let id = |party: Option<Party>| party.map_or(0, |party| party.id);
            let name = undo.name.as_deref().unwrap_or_default();
            writeln!(
                out,
                "undo {} {} {} {:?} {} {:?} {} {} {} {}",
                undo.year,
                undo.month,
                u8::from(undo.at_end),
                undo.action,
                undo.value,
                undo.operation,
                String::from_utf8_lossy(name).replace(' ', "_"),
                id(undo.subject.company),
                id(undo.subject.player),
                undo.subject.territory.unwrap_or(0),
            )
            .unwrap();
        }
        for ((owner, id), (day, event, kind)) in &self.stamps {
            writeln!(out, "stamp {owner} {id} {day} {event} {kind}").unwrap();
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

    /// The rules without some of the events, by their ids.
    pub(crate) fn without(mut self, ids: &[usize]) -> Rules {
        self.events.retain(|event| !ids.contains(&event.id));
        self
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
            let subject = players_first(subjects(event, facts)).into_iter().next();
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

    /// How each condition of an event stands, for everybody and every place it is tested for,
    /// the player first.
    pub fn standing_of(
        &self,
        id: usize,
        facts: &dyn Facts,
        state: &State,
    ) -> Vec<Vec<Standing<'_>>> {
        let Some(event) = self.event(id) else {
            return Vec::new();
        };
        let subjects = players_first(subjects(event, facts)).into_iter();
        let of = |subject: Subject| {
            let conditions = event.conditions.iter();
            let one = |condition| Standing {
                condition,
                event,
                subject: Some(subject),
                direct: false,
                value: present(condition, facts, state, subject),
                holds: test(condition, facts, state, subject),
            };
            conditions.map(one).collect()
        };
        subjects.map(of).collect()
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
    /// the measures `known` names, given the cargo of those that count one, in a
    /// game that asks no choice: one behind a choice cannot come.
    pub fn answerable(
        &self,
        verdict: Verdict,
        known: impl Fn(Measure, Option<&[u8]>) -> bool,
    ) -> bool {
        self.comes_without_a_choice(verdict) && self.answerable_by_choices(verdict, known)
    }

    /// As [`Rules::answerable`], in a game that asks its choices.
    pub fn answerable_by_choices(
        &self,
        verdict: Verdict,
        known: impl Fn(Measure, Option<&[u8]>) -> bool,
    ) -> bool {
        self.answerable_among(verdict, known, false)
    }

    /// As [`Rules::answerable_by_choices`]. Whether everybody is there who is compared
    /// where the highest or the lowest is asked for.
    pub fn answerable_among(
        &self,
        verdict: Verdict,
        known: impl Fn(Measure, Option<&[u8]>) -> bool,
        everybody: bool,
    ) -> bool {
        self.verdicts().contains(&verdict)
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
                    (!ranks || everybody)
                        && matches!(condition.operand, Operand::Value(_))
                        && (own(measure) || known(measure, condition.cargo.as_deref()))
                })
    }

    /// Whether some event can give the verdict when no choice is ever answered.
    /// An event cannot when it asks a variable for a value that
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
    /// territory. In a game that asks none, nothing would give back one that an
    /// event took.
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

    /// Goes on to the next event of a moment that does something, sets the rules'
    /// own variables and the verdict, and hands over the rest. The caller applies
    /// that before it asks again, for the next event sees it. After a verdict only
    /// what lasted for a time is taken back.
    pub fn advance(&self, course: &mut Course, facts: &dyn Facts, state: &mut State) -> Step {
        loop {
            let Some(event) = self.events.get(course.at) else {
                if let Some(held) = take_back(course, state) {
                    return Step::Held(held);
                }
                if !std::mem::take(&mut course.chose) {
                    return Step::Over;
                }
                (course.trigger, course.at) = (Trigger::AfterChoice, 0);
                continue;
            };
            if let Some(subject) = course.asked {
                if course.answer.is_none() {
                    return Step::Asks {
                        event: event.id,
                        subject,
                    };
                }
                course.asked = None;
                return self.does(event, subject, course, facts, state);
            }
            let Some(left) = &mut course.left else {
                if state.verdict.is_some()
                    || event.trigger != course.trigger
                    || event.mode == Mode::Multiplayer
                    || event.conditions.is_empty()
                    || state.done.contains(&event.id)
                {
                    course.at += 1;
                    continue;
                }
                state.unanswered.remove(&event.id);
                course.left = Some(subjects(event, facts).into());
                (course.said, course.answer) = (false, None);
                continue;
            };
            let Some(subject) = left.pop_front() else {
                (course.left, course.at) = (None, course.at + 1);
                continue;
            };
            match holds(event, facts, state, subject) {
                Some(false) => {}
                None => {
                    state.unanswered.insert(event.id);
                }
                Some(true) if stops(event) && course.answer.is_none() => {
                    (course.asked, course.chose) = (Some(subject), true);
                }
                Some(true) => return self.does(event, subject, course, facts, state),
            }
        }
    }

    /// Applies an event that held, by the answer where it was asked for one.
    fn does(
        &self,
        event: &ScenarioEvent,
        subject: Subject,
        course: &mut Course,
        facts: &dyn Facts,
        state: &mut State,
    ) -> Step {
        let answer = course.answer.filter(|_| stops(event));
        let list = &event.effects[answer.unwrap_or(0).min(3)];
        let changes = carry_out(event, list, facts, state, subject, course);
        let says = !course.said && answer.is_none() && !event.text.is_empty();
        course.said = true;
        if event.once {
            state.done.insert(event.id);
            state.unanswered.remove(&event.id);
            (course.left, course.at) = (None, course.at + 1);
        }
        Step::Held(Held {
            event: Some(event.id),
            subject,
            says: says && event.display != Display::Status,
            answer,
            changes,
        })
    }

    /// The lines of the status page as they are now: each event that writes one and
    /// holds, and whom for.
    pub fn status(&self, facts: &dyn Facts, state: &State) -> Vec<(&ScenarioEvent, Subject)> {
        let lines = self.events.iter().filter(|event| {
            event.trigger == Trigger::StatusPage
                && event.mode != Mode::Multiplayer
                && !event.text.is_empty()
        });
        lines
            .filter_map(|event| {
                let mut all = players_first(subjects(event, facts)).into_iter();
                let subject =
                    all.find(|subject| holds(event, facts, state, *subject) == Some(true));
                Some((event, subject?))
            })
            .collect()
    }

    /// The values in an event's texts for a subject, in their order: those of its
    /// text and then of its second one. `cargo` gives the name of a cargo by the
    /// number a kind has for it.
    pub fn values(
        &self,
        event: &ScenarioEvent,
        subject: Subject,
        facts: &dyn Facts,
        state: &State,
        cargo: &dyn Fn(u8) -> Option<Vec<u8>>,
    ) -> Vec<Option<i64>> {
        // A line that asks nothing of a company speaks of the player's, and one that
        // asks nothing of a player of the company's chairman (`0x00430560`).
        let mut subject = subject;
        subject.company = subject.company.or_else(|| {
            let runs = |one: &Party| facts.chairman(one.id) == subject.player;
            subject
                .player
                .and_then(|_| facts.companies().into_iter().find(runs))
        });
        let chairs = subject.company.and_then(|one| facts.chairman(one.id));
        subject.player = subject.player.or(chairs);
        let texts = [&event.text, &event.headline];
        let parts = texts.into_iter().flat_map(|one| text::parts(one));
        parts
            .filter_map(|part| match part {
                Part::Words(_) => None,
                Part::Value { measure, .. } => Some(measure),
            })
            .map(|measure| {
                let named = match measure {
                    Measure::CargoLoads(_, _, number) => Some(cargo(number)?),
                    _ => None,
                };
                worth(measure, named.as_deref(), [0; 2], facts, state, subject)
            })
            .collect()
    }

    /// Whether an event can hold no more because of a choice made: it asks a variable
    /// for a value it has not, and every event that changes that has held for the one
    /// time it does.
    pub fn is_shut(&self, event: &ScenarioEvent, facts: &dyn Facts, state: &State) -> bool {
        let all = players_first(subjects(event, facts));
        let Some(subject) = all.into_iter().next() else {
            return false;
        };
        event.conditions.iter().any(|condition| {
            let Measure::Variable(owner, number) = condition.measure else {
                return false;
            };
            let mut changing = self.events.iter().filter(|one| changes(one, owner, number));
            test(condition, facts, state, subject) == Some(false)
                && changing.all(|one| one.once && state.done.contains(&one.id))
        })
    }

    /// The event with an id.
    pub fn event(&self, id: usize) -> Option<&ScenarioEvent> {
        self.events.iter().find(|event| event.id == id)
    }
}

/// Takes back the first effect whose time is over in a moment. The original's own
/// events for it stand after the map's.
fn take_back(course: &Course, state: &mut State) -> Option<Held> {
    let at_end = match course.trigger {
        Trigger::MonthBeginning => false,
        Trigger::MonthEnd => true,
        _ => return None,
    };
    let Day { year, month, .. } = course.day;
    let index = state
        .undo
        .iter()
        .position(|undo| undo.at_end == at_end && year >= undo.year && month >= undo.month)?;
    let undo = state.undo.remove(index);
    let mut changes = Vec::new();
    let change = Change {
        action: undo.action,
        value: undo.value,
        operation: undo.operation,
        lasts: None,
        name: undo.name,
        subject: undo.subject,
    };
    keep(change, Target::Tested, None, state, &mut changes);
    Some(Held {
        event: None,
        subject: undo.subject,
        says: false,
        answer: None,
        changes,
    })
}

/// Applies an effect list to the subjects its target names, and returns what is
/// left to the caller (`0x00432130`, `0x00431b20`, `0x004315d0`).
fn carry_out(
    event: &ScenarioEvent,
    list: &EffectList,
    facts: &dyn Facts,
    state: &mut State,
    tested: Subject,
    course: &Course,
) -> Vec<(Change, Option<Place>)> {
    let day = course.day;
    let mut left = Vec::new();
    for mut subject in reached(list, facts, tested) {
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
            let change = Change {
                action: effect.action,
                value: effect.value,
                operation: effect.operation,
                lasts: effect.lasts,
                name: effect.name.clone(),
                subject,
            };
            let once = list.once_per_object;
            let stamp = once.then(|| (day.serial(), event.id % 1_000, effect.kind));
            let held = keep(change, list.target, stamp, state, &mut left);
            if course.restores && held == Kept::Nothing {
                continue;
            }
            if let Some((years, months)) = effect.lasts {
                let month = day.month + months;
                let over = (month - 1).max(0) / 12;
                state.undo.push(Undo {
                    year: day.year + years + over,
                    month: month - over * 12,
                    at_end: day.day > 13,
                    action: effect.action,
                    // What was set goes back to nothing, whatever it was before, and
                    // what was switched stays so: slips of 1.05, kept. 1.06 mended them.
                    // Of the maps' effects only variables are set for a time; anything
                    // else goes back as in 1.05 (declared).
                    value: match (effect.operation, held) {
                        (Operation::Flag, Kept::Over(before)) if course.restores => {
                            i32::from(before != 0)
                        }
                        (Operation::Set, Kept::Over(before)) if course.restores => before,
                        (Operation::Add, _) => effect.value.wrapping_neg(),
                        (Operation::Flag, _) => i32::from(effect.value != 0),
                        _ => 0,
                    },
                    operation: effect.operation,
                    name: effect.name.clone(),
                    subject,
                });
            }
        }
    }
    left
}

/// What became of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    /// There is nobody to have it, or its object had it already.
    Nothing,
    /// The caller has it.
    Handed,
    /// A variable has it now, over this value.
    Over(i32),
}

/// Keeps a variable, or hands a change on with where it is kept.
fn keep(
    change: Change,
    target: Target,
    stamp: Option<(u32, usize, i32)>,
    state: &mut State,
    left: &mut Vec<(Change, Option<Place>)>,
) -> Kept {
    let stands = matches!(
        change.action,
        Action::Variable(..)
            | Action::Modifier(_)
            | Action::CargoPrice(_)
            | Action::CargoProduction(_)
            | Action::LocomotiveAvailable(_)
            | Action::LocomotiveCost(_)
    );
    if !stands {
        left.push((change, None));
        return Kept::Handed;
    }
    let Some(place) = place(change.action, target, change.subject) else {
        return Kept::Nothing;
    };
    if let Some(stamp) = stamp {
        // Only the last change of an object is remembered, as in the original: a
        // list of two kinds changes it again for the next one the event holds for.
        if state.stamps.insert(place, stamp) == Some(stamp) {
            return Kept::Nothing;
        }
    }
    let Action::Variable(owner, number) = change.action else {
        left.push((change, Some(place)));
        return Kept::Handed;
    };
    let own = match owner {
        Owner::Game => 0,
        Owner::Company => 1,
        Owner::Player => 2,
        Owner::Territory => 3,
    };
    // A variable of another class than the object's is written where nobody reads.
    if own != place.0 {
        return Kept::Handed;
    }
    let held = state.variables.entry((own, place.1, number)).or_insert(0);
    let before = *held;
    match change.operation {
        Operation::Add => *held = held.saturating_add(change.value),
        _ => *held = change.value,
    }
    Kept::Over(before)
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

/// The same with those that are about no other company and no other player first: what the
/// person at the game is told of is theirs.
fn players_first(mut subjects: Vec<Subject>) -> Vec<Subject> {
    subjects.sort_by_key(|subject| {
        let others = |party: Option<Party>| party.is_some_and(|party| !party.human);
        others(subject.company) || others(subject.player)
    });
    subjects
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
        Comparison::Highest => extreme(condition, facts, state, subject, true),
        Comparison::Lowest => extreme(condition, facts, state, subject, false),
        comparison => comparison.holds(value, operand),
    }
}

/// Whether nobody of the subject's kind has a higher value of a measure, or a lower one: of
/// all companies where it is about one, else of all players. The number written beside it
/// is not looked at (`0x004323a0`).
fn extreme(
    condition: &Condition,
    facts: &dyn Facts,
    state: &State,
    subject: Subject,
    highest: bool,
) -> Option<bool> {
    if !facts.knows_everybody() {
        return None;
    }
    let others: Vec<Subject> = match (subject.company, subject.player, subject.territory) {
        (Some(_), _, _) => {
            let all = facts.companies().into_iter().map(Some);
            all.map(|company| Subject { company, ..subject }).collect()
        }
        // Territories are compared first in the original, and no map asks for it.
        (None, _, Some(_)) => return None,
        (None, Some(_), None) => {
            let all = facts.players().into_iter().map(Some);
            all.map(|player| Subject { player, ..subject }).collect()
        }
        (None, None, None) => return None,
    };
    let own = present(condition, facts, state, subject)?;
    let mut all = Some(true);
    for other in others {
        let value = present(condition, facts, state, other)?;
        let beats = if highest { value > own } else { value < own };
        all = all.map(|all| all && !beats);
    }
    all
}

/// The present value of a condition's measure for a subject.
fn present(
    condition: &Condition,
    facts: &dyn Facts,
    state: &State,
    subject: Subject,
) -> Option<i64> {
    let cargo = condition.cargo.as_deref();
    let places = condition.places;
    worth(condition.measure, cargo, places, facts, state, subject)
}

/// The present value of a measure for a subject.
fn worth(
    measure: Measure,
    cargo: Option<&[u8]>,
    places: [i32; 2],
    facts: &dyn Facts,
    state: &State,
    subject: Subject,
) -> Option<i64> {
    let (year, month) = facts.date();
    let id = |party: Option<Party>| party.map(|party| i64::from(party.id));
    Some(match measure {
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
            cargo,
            places,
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
    let mut left = Vec::new();
    for mut subject in reached(list, facts, tested) {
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

/// The subjects an effect list's target names.
fn reached(list: &EffectList, facts: &dyn Facts, tested: Subject) -> Vec<Subject> {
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
    match list.target {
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
    }
}
