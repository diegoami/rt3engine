//! What the map's events say, ask and change (#397,
//! `docs/evidence/scenario-effects-v1.md`).
//!
//! A moment is gone through event by event, and what one does is there for the
//! next. A choice stops it in the middle: the clock does not run and no order but
//! the answer is taken until there is one. That is part of the state, so a game
//! saved then opens with its question. The answer is an order like any other.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write;

use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{Operation, ScenarioEvent, Site, Trigger};

use super::{At, CityNews, CompanyNews, Outcome, ScenarioDate, Session, Verdict, PLAYER};
use crate::effects::{has, Concerns, Economy, LeftOut, Place, Standing, EVENTS_VERSION};
use crate::freight::CELL_UNITS;
use crate::industry::check_site;
use crate::market::Effects;
use crate::money::MoneyNews;
use crate::pieces::Factors;
use crate::rng::SplitMix64;
use crate::rules::{answers, Change, Course, Day, Held, Step, Subject};
use crate::track::SessionTrackWorld;

/// The original looks this often for a place for a building
/// (`0x00430270`).
const TRIES: usize = 200;
/// The rules' own stream of random numbers, beside those of the seed.
const DRAWS: u64 = 0x6e65_7773_2d64_7261;

/// A thing that happens at a point of the clock, in order with others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Moment {
    /// The map's events for a moment of a date, on a day of its month.
    Judge {
        trigger: Trigger,
        date: Option<ScenarioDate>,
        day: u32,
    },
    /// The economy may take a step, as a month ends.
    Economy { date: ScenarioDate },
    /// The year's sums become those of the years before.
    EndYear,
    /// The shareholders judge the year that ends, in a game with shares.
    Review { date: ScenarioDate },
    /// The charges of the month that begins, in the same.
    Charges { date: ScenarioDate },
    /// The broker looks at what the player borrowed.
    Margin,
    /// The towns gain and lose buildings, in a game where they do.
    Towns,
    /// A city may offer a bonus as a month ends, in a game where they do.
    Cities { date: ScenarioDate },
    /// The trains are billed for the week that has ended, in a game where they are.
    Trains,
}

/// The state of a game that has the map's news, choices and effects.
#[derive(Debug, Clone)]
pub(super) struct Happenings {
    /// Of the rules, a boot input.
    version: u32,
    /// The moment that a choice holds up.
    open: Option<(Course, ScenarioDate)>,
    /// What comes after it.
    moments: VecDeque<Moment>,
    draws: SplitMix64,
    pub standing: Standing,
    economy: Economy,
    /// What stations cost that were not built at the usual price.
    paid: BTreeMap<usize, f64>,
    /// What was said, oldest first. A view, like a trip's receipt: it follows from
    /// the rest and is not in the digest.
    said: Vec<Said>,
    /// What events did that this engine has nothing for, and how often. A view.
    left_out: BTreeMap<String, u32>,
}

/// What said something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voice {
    /// An event of the map, by its id.
    Event(usize),
    /// The economy went from one state to another, 0 to 4.
    Economy { from: usize, to: usize },
    /// The board, the bank or the broker did something.
    Money(MoneyNews),
    /// Something happened to another company.
    Company(CompanyNews),
    /// A town took down an industry that a station of the company's reaches, by its number.
    Closed(usize),
    /// A city offered a bonus to who connects it, or paid it.
    City(CityNews),
}

/// Something the player was told or asked.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub voice: Voice,
    /// The tick it was said at.
    pub tick: u64,
    pub date: ScenarioDate,
    /// The values in its texts then, in their order; `None` for one that is not
    /// known.
    pub values: Vec<Option<i64>>,
    /// Whom it is about.
    pub subject: Subject,
    /// The answer given to a choice, 1 for its first.
    pub answer: Option<usize>,
    /// What it did in the original and does not here.
    pub left_out: Vec<LeftOut>,
}

/// A choice that waits for an answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Asked<'a> {
    pub event: &'a ScenarioEvent,
    /// How many answers it has.
    pub answers: usize,
}

/// Why an order was refused because of a choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceRefusal {
    /// A choice is open, and nothing else is done before it is answered.
    Open { event: usize },
    /// No choice is open.
    NoneOpen,
    /// Another event asks.
    AnotherEvent { asked: usize },
    /// It has not that many answers, which are counted from 1.
    NoSuchAnswer { answers: usize },
}

impl ChoiceRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            ChoiceRefusal::Open { .. } => "ChoiceOpen",
            ChoiceRefusal::NoneOpen => "NoChoiceOpen",
            ChoiceRefusal::AnotherEvent { .. } => "AnotherChoiceOpen",
            ChoiceRefusal::NoSuchAnswer { .. } => "NoSuchAnswer",
        }
    }
}

impl Session {
    /// Gives the game the map's news, choices and effects, a boot input: on a map
    /// start, before any order, or `None`.
    pub fn with_events(self) -> Option<Session> {
        self.with_events_of(EVENTS_VERSION)
    }

    /// The same by the rules of a version, as a game kept with it goes on.
    pub fn with_events_of(mut self, version: u32) -> Option<Session> {
        self.start?;
        if !(1..=EVENTS_VERSION).contains(&version) || !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.events = Some(Box::new(self.nothing_happened(version)));
        self.boot_digest.take();
        if self.scenario.is_some() {
            self.outcome = Outcome::Pending;
            self.start_rules();
        }
        Some(self)
    }

    /// Whether the game has the map's news, choices and effects.
    pub fn has_events(&self) -> bool {
        self.events.is_some()
    }

    /// The version of the rules by which events change things, in a game where they do.
    pub fn events_version(&self) -> Option<u32> {
        self.events.as_deref().map(|events| events.version)
    }

    fn nothing_happened(&self, version: u32) -> Happenings {
        let carriage = self.carriage.as_deref();
        Happenings {
            version,
            open: None,
            moments: VecDeque::new(),
            draws: SplitMix64::new(self.rules.seed ^ DRAWS),
            standing: Standing::default(),
            economy: Economy::driven(
                carriage.map_or(2, |carriage| carriage.first_economy()),
                self.saved_economy,
            ),
            paid: BTreeMap::new(),
            said: Vec::new(),
            left_out: BTreeMap::new(),
        }
    }

    /// The game before its first event: with its first cash and the freight as it
    /// opened, which events of the founding can change.
    pub(super) fn restart_events(&mut self) {
        let Some(version) = self.events_version() else {
            return;
        };
        self.player.cash = self.rules.company.initial_cash;
        self.carriage = self
            .carriage
            .take()
            .map(|carriage| Box::new(carriage.restarted()));
        self.restart_industry();
        self.events = Some(Box::new(self.nothing_happened(version)));
    }

    /// The choice that waits for an answer. The clock stands still until it has
    /// one.
    pub fn asked(&self) -> Option<Asked<'_>> {
        let events = self.events.as_deref()?;
        events.open.as_ref()?;
        let Voice::Event(id) = events.said.last()?.voice else {
            return None;
        };
        let event = self.scenario.as_ref()?.rules.event(id)?;
        Some(Asked {
            event,
            answers: answers(event),
        })
    }

    /// What the player was told and asked so far, oldest first. An open choice is
    /// the last.
    pub fn news(&self) -> &[Said] {
        self.events.as_deref().map_or(&[], |events| &events.said)
    }

    /// The event of the map with an id, for its texts.
    pub fn event(&self, id: usize) -> Option<&ScenarioEvent> {
        self.scenario.as_ref()?.rules.event(id)
    }

    /// Whether an event of the map can hold no more because of an answer given. No
    /// event is in a game that asks nothing.
    pub fn is_shut(&self, event: &ScenarioEvent) -> bool {
        if self.events.is_none() {
            return false;
        }
        let (Some(scenario), Some(date)) = (&self.scenario, self.date()) else {
            return false;
        };
        let facts = self.facts(date, None);
        facts.is_some_and(|facts| scenario.rules.is_shut(event, &facts, &self.rules_state))
    }

    /// What events did that this engine has nothing for, by name, and how often:
    /// for a developer.
    pub fn left_out(&self) -> Option<&BTreeMap<String, u32>> {
        self.events.as_deref().map(|events| &events.left_out)
    }

    /// The state of the economy, 0 for a depression to 4 for a boom, in a game in
    /// which it moves.
    pub fn economy_state(&self) -> Option<usize> {
        self.events.as_deref().map(|events| events.economy.state)
    }

    /// What of an answer's effects this engine has nothing for.
    pub fn left_out_of(&self, event: &ScenarioEvent, answer: usize) -> Vec<LeftOut> {
        let list = answer.checked_sub(1).and_then(|at| event.effects.get(at));
        let effects = list.into_iter().flat_map(|list| &list.effects);
        let beside: Vec<Action> = effects.clone().map(|effect| effect.action).collect();
        effects
            .filter(|effect| !self.can_apply(effect.action, effect.name.as_deref(), &beside))
            .map(|effect| LeftOut {
                action: effect.action,
                name: effect.name.clone(),
            })
            .collect()
    }

    /// The lines of the map's status page, as they are now.
    pub fn status_page(&self) -> Vec<Said> {
        let (Some(scenario), Some(date)) = (&self.scenario, self.date()) else {
            return Vec::new();
        };
        if self.events.is_none() {
            return Vec::new();
        }
        let facts = self.facts(date, None);
        let Some(facts) = facts else {
            return Vec::new();
        };
        let lines = scenario.rules.status(&facts, &self.rules_state);
        lines
            .into_iter()
            .map(|(event, subject)| {
                let cargo = |number| self.cargo_named(number);
                let state = &self.rules_state;
                let values = scenario.rules.values(event, subject, &facts, state, &cargo);
                Said {
                    tick: self.tick,
                    voice: Voice::Event(event.id),
                    date,
                    values,
                    subject,
                    answer: None,
                    left_out: Vec::new(),
                }
            })
            .collect()
    }

    /// The session's facts at a date.
    fn facts<'a>(
        &'a self,
        date: ScenarioDate,
        draws: Option<&'a RefCell<SplitMix64>>,
    ) -> Option<At<'a>> {
        let scenario = self.scenario.as_deref()?;
        Some(At {
            session: self,
            version: scenario.version,
            cities: &scenario.cities,
            territories: &scenario.territories,
            start: self.start?.year,
            date,
            draws,
        })
    }

    /// The cargo a kind counts by its number: its place among the installation's by
    /// name, from 1.
    fn cargo_named(&self, number: u8) -> Option<Vec<u8>> {
        let mut names: Vec<&str> = self
            .world
            .cargo
            .iter()
            .map(|one| one.name.as_str())
            .collect();
        names.sort_by_key(|name| name.to_ascii_lowercase());
        let index = usize::from(number).checked_sub(1)?;
        names.get(index).map(|name| name.as_bytes().to_vec())
    }

    /// Checks an `AnswerChoice` as [`Session::apply`] would.
    pub fn check_answer(&self, event: usize, answer: usize) -> Result<(), ChoiceRefusal> {
        let asked = self.asked().ok_or(ChoiceRefusal::NoneOpen)?;
        if asked.event.id != event {
            return Err(ChoiceRefusal::AnotherEvent {
                asked: asked.event.id,
            });
        }
        let answers = asked.answers;
        if !(1..=answers).contains(&answer) {
            return Err(ChoiceRefusal::NoSuchAnswer { answers });
        }
        Ok(())
    }

    /// Goes on where the open choice stopped the game, with an answer that was
    /// checked.
    pub(super) fn take_answer(&mut self, answer: usize) {
        let open = self.events.as_mut().and_then(|events| {
            let said = events.said.last_mut()?;
            said.answer = Some(answer);
            events.open.take()
        });
        let Some((mut course, date)) = open else {
            return;
        };
        course.answer(answer - 1);
        self.run_course(course, date);
        self.go_on();
    }

    /// Goes through moments one after another. In a game that asks, they wait
    /// where a choice is open.
    pub(super) fn go_through(&mut self, moments: impl IntoIterator<Item = Moment>) {
        let looks = self.looks_at_events();
        let moments = moments.into_iter();
        let moments = moments.filter(|one| looks || !matches!(one, Moment::Judge { .. }));
        if let Some(events) = &mut self.events {
            events.moments.extend(moments);
            self.go_on();
            return;
        }
        for moment in moments {
            match moment {
                Moment::Judge { trigger, date, .. } => self.judge(trigger, date),
                Moment::EndYear => {
                    self.end_year();
                    self.towns_year();
                }
                Moment::Towns => self.change_towns(),
                Moment::Cities { date } => self.offer_a_bonus(date),
                Moment::Trains => self.bill_all_trains(),
                Moment::Economy { .. }
                | Moment::Review { .. }
                | Moment::Charges { .. }
                | Moment::Margin => {}
            }
        }
    }

    fn go_on(&mut self) {
        loop {
            let next = self.events.as_mut().and_then(|events| {
                let waits = events.open.is_some();
                (!waits).then(|| events.moments.pop_front()).flatten()
            });
            match next {
                None => return,
                Some(Moment::EndYear) => {
                    let into = self.end_year();
                    self.split_stakes(self.own_party().id as u32, into);
                    self.end_rivals_year();
                    self.towns_year();
                }
                Some(Moment::Towns) => self.change_towns(),
                Some(Moment::Cities { date }) => self.offer_a_bonus(date),
                Some(Moment::Trains) => self.bill_all_trains(),
                Some(Moment::Economy { date }) => self.draw_economy(date),
                Some(Moment::Review { date }) => {
                    self.review_year(date);
                    self.judge_the_player(date);
                    self.review_rivals(date);
                }
                Some(Moment::Charges { date }) => {
                    let share = self.charge_month(date);
                    self.pay_holders(self.own_party().id as u32, share);
                    self.charge_rivals(date);
                }
                Some(Moment::Margin) => {
                    self.check_margin();
                    // Where everybody deals in shares the broker sells before they do.
                    if !self.deals_in_others() {
                        self.each_rival(Session::check_margin);
                    }
                    self.rivals_turn();
                }
                Some(Moment::Judge { date: None, .. }) => {}
                Some(Moment::Judge {
                    trigger,
                    date: Some(date),
                    day,
                }) => {
                    let day = Day {
                        year: date.year as i32,
                        month: i32::from(date.month),
                        day,
                    };
                    self.run_course(
                        Course::new(trigger, day).by_1_06(self.events_by_1_06()),
                        date,
                    );
                }
            }
        }
    }

    /// How many shares of the company there are for one now.
    pub(super) fn end_year(&mut self) -> i64 {
        // The year that begins is the date's now.
        let years = self.date().zip(self.start);
        let years = years.map_or(0, |(date, start)| date.year as i32 - 1 - start.year as i32);
        if let Some(carriage) = &mut self.carriage {
            carriage.end_year(years);
        }
        if let Some(fleet) = &mut self.fleet {
            for train in fleet.all_mut() {
                train.end_year();
            }
        }
        self.end_industry_year();
        self.close_money_year()
    }

    /// Tells what happened to the money by itself.
    pub(super) fn tell_money(&mut self, news: MoneyNews) {
        // Not of another company's board and broker.
        if self.guest.is_none() {
            self.tell(Voice::Money(news));
        }
    }

    pub(super) fn tell_company(&mut self, news: CompanyNews) {
        self.tell(Voice::Company(news));
    }

    pub(super) fn tell(&mut self, voice: Voice) {
        let (Some(date), Some(events)) = (self.date(), &mut self.events) else {
            return;
        };
        events.said.push(Said {
            tick: self.tick,
            voice,
            date,
            values: Vec::new(),
            subject: Subject::default(),
            answer: None,
            left_out: Vec::new(),
        });
    }

    /// Goes from event to event until the moment is over or a choice is asked.
    fn run_course(&mut self, mut course: Course, date: ScenarioDate) {
        loop {
            let Some(events) = &self.events else {
                return;
            };
            let draws = RefCell::new(events.draws.clone());
            let mut state = std::mem::take(&mut self.rules_state);
            let (Some(scenario), Some(facts)) = (&self.scenario, self.facts(date, Some(&draws)))
            else {
                return;
            };
            let step = scenario.rules.advance(&mut course, &facts, &mut state);
            self.rules_state = state;
            if let Some(events) = &mut self.events {
                events.draws = draws.into_inner();
            }
            self.settle_outcome(date);
            match step {
                Step::Over => return,
                Step::Held(held) => {
                    let (event, subject, says) = (held.event, held.subject, held.says);
                    // The text comes after the effects (`0x004323a0`).
                    let left_out = self.take_in(held);
                    let Some(event) = event else {
                        continue;
                    };
                    if says {
                        self.say(event, subject, date);
                    }
                    self.leave_out(event, date, left_out);
                }
                Step::Asks { event, subject } => {
                    self.say(event, subject, date);
                    if let Some(events) = &mut self.events {
                        events.open = Some((course, date));
                    }
                    return;
                }
            }
        }
    }

    /// Keeps what an event says or asks, with the values in it as they are now.
    fn say(&mut self, id: usize, subject: Subject, date: ScenarioDate) {
        let said = || {
            let scenario = self.scenario.as_ref()?;
            let (event, facts) = (scenario.rules.event(id)?, self.facts(date, None)?);
            let cargo = |number| self.cargo_named(number);
            let state = &self.rules_state;
            Some(Said {
                tick: self.tick,
                voice: Voice::Event(id),
                date,
                values: (scenario.rules).values(event, subject, &facts, state, &cargo),
                subject,
                answer: None,
                left_out: Vec::new(),
            })
        };
        let said = said();
        if let Some(events) = &mut self.events {
            events.said.extend(said);
        }
    }

    /// Notes what an event did that this engine has nothing for, with what it said.
    fn leave_out(&mut self, event: usize, date: ScenarioDate, left_out: Vec<LeftOut>) {
        let Some(events) = &mut self.events else {
            return;
        };
        for one in &left_out {
            *events.left_out.entry(one.name()).or_default() += 1;
        }
        let voice = Voice::Event(event);
        let last = events.said.last_mut();
        if let Some(said) = last.filter(|said| said.voice == voice && said.date == date) {
            for one in left_out {
                if !said.left_out.contains(&one) {
                    said.left_out.push(one);
                }
            }
        }
    }

    /// The verdict of the rules becomes the outcome of the game, once.
    pub(super) fn settle_outcome(&mut self, date: ScenarioDate) {
        if self.outcome != Outcome::Pending {
            return;
        }
        self.outcome = match self.rules_state.verdict() {
            None => Outcome::Pending,
            Some(Verdict::Lost) => Outcome::Lost { date },
            Some(Verdict::Won(medal)) => Outcome::Medal {
                medal: medal.into(),
                date,
            },
        };
    }

    /// Whether this game has what an effect changes. `beside` are the effects it comes with.
    fn can_apply(&self, action: Action, name: Option<&[u8]>, beside: &[Action]) -> bool {
        let carriage = self.carriage.as_deref();
        if matches!(action, Action::Destroy(_)) {
            return self.destroys_by_the_original();
        }
        if let Action::Confiscate(what) = action {
            return self.seizes(what, beside);
        }
        if matches!(
            action,
            Action::HumanControl | Action::DeactivateCompany | Action::DeactivatePlayer
        ) {
            return self.has_seats();
        }
        has(action)
            && match action {
                Action::CompanyTrackPiecesBuildable => self.track_left.is_some(),
                Action::CargoPrice(_) | Action::CargoProduction(_) => carriage
                    .and_then(|carriage| carriage.carries(name.unwrap_or_default()))
                    .unwrap_or(false),
                Action::Modifier("all-cargo-prices" | "all-cargo-production")
                | Action::Modifier("factory-production" | "farm-mine-production") => {
                    carriage.is_some()
                }
                Action::AddBuilding(_) => {
                    let name = String::from_utf8_lossy(name.unwrap_or_default());
                    self.kind_to_put_up(&name).is_some()
                }
                Action::TerritoryAccess => self.land.is_some(),
                Action::PlayerCash
                | Action::Modifier(
                    "stock-price" | "credit-rating" | "prime-rate" | "company-overhead",
                ) => self.has_money(),
                Action::Modifier("merger-premium") => self.deals_in_others(),
                Action::Modifier(what) if crate::effects::of_pull(what) => self.has_pull(),
                Action::Modifier(what) if crate::effects::of_inns(what) => {
                    self.industry.is_some()
                        && (self.freight()).is_some_and(|freight| freight.has_express())
                }
                _ => true,
            }
    }

    /// Applies what an event that held leaves to the session. What of it this
    /// engine has nothing for, each once.
    fn take_in(&mut self, held: Held) -> Vec<LeftOut> {
        let mut left_out: Vec<LeftOut> = Vec::new();
        let before = self.economy_state();
        let mut stands = false;
        let mut sites = self.sites_of(&held).into_iter().cycle();
        let all = held.changes.iter();
        let all: Vec<(Subject, Action)> = all.map(|(one, _)| (one.subject, one.action)).collect();
        // Track, stations and trains go over at once, at the first of them.
        let mut seized: Vec<Subject> = Vec::new();
        for (change, place) in held.changes {
            if self.change_rival(&change) {
                continue;
            }
            let name = change.name.as_deref();
            let beside = all.iter().filter(|one| one.0 == change.subject);
            let beside: Vec<Action> = beside.map(|one| one.1).collect();
            if !self.can_apply(change.action, name, &beside) {
                let subject = change.subject;
                let concerned = match change.action {
                    Action::Confiscate(_)
                    | Action::DeactivateCompany
                    | Action::CompanyTrackPiecesBuildable => subject.company.is_some(),
                    Action::PlayerCash | Action::DeactivatePlayer | Action::HumanControl => {
                        subject.player.is_some()
                    }
                    _ => true,
                };
                let one = LeftOut {
                    action: change.action,
                    name: change.name.clone(),
                };
                if concerned && !left_out.contains(&one) {
                    left_out.push(one);
                }
            } else if matches!(change.action, Action::AddBuilding(_)) {
                if let (Some(site), Some(name)) = (sites.next(), name) {
                    self.put_up(&String::from_utf8_lossy(name), site);
                }
            } else if change.action == Action::HumanControl {
                self.take_seat(change.subject);
            } else if let Action::Destroy(what) = change.action {
                self.destroy(what, change.subject);
            } else if matches!(change.action, Action::Confiscate(_))
                && !seized.contains(&change.subject)
            {
                seized.push(change.subject);
                self.confiscate(&beside, change.subject);
            }
            stands |= self.take_change(&change, place);
        }
        if stands || self.economy_state() != before {
            self.let_it_stand();
        }
        left_out
    }

    /// Where an event that held builds, for each building effect of its list.
    fn sites_of(&self, held: &Held) -> Vec<Site> {
        let event = held.event.and_then(|id| self.event(id));
        let list = event.map(|event| &event.effects[held.answer.unwrap_or(0).min(3)]);
        let effects = list.into_iter().flat_map(|list| &list.effects);
        effects.filter_map(|effect| effect.site).collect()
    }

    /// The type an event names for a building, as the freight has it, and half its
    /// extents.
    fn kind_to_put_up(&self, name: &str) -> Option<(String, [f64; 2])> {
        let kind = self.carriage.as_ref()?.kind_named(name)?;
        let rules = self.industry_rules();
        let half = rules.and_then(|rules| rules.get(&kind)).map(|one| one.half);
        Some((kind, half.unwrap_or([CELL_UNITS / 2.0; 2])))
    }

    /// Puts up the buildings of an event, each near a place where it fits
    /// (`0x00430270`). Nobody owns them.
    fn put_up(&mut self, name: &str, site: Site) {
        let Some((kind, half)) = self.kind_to_put_up(name) else {
            return;
        };
        let radius = i32::from(site.radius.max(1));
        let middle = [f64::from(site.x), f64::from(site.y)];
        let (mut left, mut tries) = (site.count, 0);
        while left > 0 && tries < TRIES {
            tries += 1;
            let Some(events) = &mut self.events else {
                return;
            };
            let draws = &mut events.draws;
            let mut near = |middle: f64| {
                let drawn = draws.between(0, 20 * radius) + draws.between(0, 20 * radius);
                middle - f64::from(radius) + f64::from(drawn) / 20.0
            };
            let [x, z] = middle.map(&mut near);
            if crate::exact::hypot(x - middle[0], z - middle[1]) > f64::from(radius)
                || !self.is_free(x, z)
            {
                continue;
            }
            let at = [x * CELL_UNITS, z * CELL_UNITS];
            let world = SessionTrackWorld {
                rights: None,
                covered: None,
                ..self.track_world()
            };
            if check_site(&world, &self.network, (at, 0.0), half, &[]).is_err() {
                continue;
            }
            let carriage = self.carriage.as_ref();
            if carriage
                .and_then(|carriage| carriage.build_works(self.tick, &kind, at))
                .is_some()
            {
                (left, tries) = (left - 1, 0);
            }
        }
        self.buildings_changed();
    }

    /// Whether no building stands within half a terrain cell.
    fn is_free(&self, x: f64, z: f64) -> bool {
        self.freight().is_some_and(|freight| {
            let mut buildings = freight.standing();
            buildings.all(|(_, one)| crate::exact::hypot(one.x - x, one.z - z) >= 0.5)
        })
    }

    /// Whether events are carried out as in 1.06 (rules C and G of
    /// `docs/evidence/rules-106-v1.md`).
    fn events_by_1_06(&self) -> bool {
        self.community() >= Some(2)
    }

    /// Applies one change. Whether a standing one is another now.
    fn take_change(&mut self, change: &Change, place: Option<Place>) -> bool {
        let own = self.own_party();
        let by_1_06 = self.events_by_1_06();
        let Some(events) = &mut self.events else {
            return false;
        };
        if let Some(place) = place {
            return events.standing.take(change, place);
        }
        if change.action == Action::PlayerCash {
            if change.subject.player == Some(PLAYER) {
                self.change_purse(change.value, change.operation == Operation::Set);
            }
            return false;
        }
        let company = change.subject.company.filter(|party| *party == own);
        match (change.action, company, change.subject.territory) {
            // It is no revenue and no cost: the ledger's cash alone (`0x0042a040`).
            (Action::CompanyCash, Some(_), _) => {
                let sum = f64::from(change.value);
                match change.operation {
                    Operation::Set => self.player.cash = sum,
                    _ => self.player.cash += sum,
                }
            }
            (Action::TerritoryAccess, Some(_), Some(territory)) => {
                let land = self.land.as_mut();
                let held = land.and_then(|land| {
                    let id = usize::try_from(territory).ok()?;
                    land.access.get_mut(id)
                });
                if let Some(held) = held {
                    *held = change.value != 0;
                }
            }
            (Action::CompanyTrackPiecesBuildable, Some(_), _) => {
                self.change_track_left(change.value, change.operation);
            }
            (Action::EconomyState, ..) => {
                events.economy.set(change.value, change.operation, by_1_06);
            }
            _ => {}
        }
        false
    }

    /// Hands what stands now to whatever it changes.
    pub(super) fn let_it_stand(&mut self) {
        let Some(events) = &self.events else {
            return;
        };
        if let Some(trade) = &mut self.trade {
            trade.effects = Effects::of_standing(&events.standing);
        }
        if let Some(carriage) = &self.carriage {
            carriage.set_outside(self.tick, events.economy.state, &events.standing);
        }
        self.set_speeds();
        self.each_rival(Session::set_speeds);
    }

    /// The buildings that stand changed, or their owners: the freight learns which
    /// of the territories' effects each has.
    pub(super) fn buildings_changed(&mut self) {
        if let (Some(events), Some(carriage)) = (&self.events, &self.carriage) {
            carriage.set_outside(self.tick, events.economy.state, &events.standing);
        }
        self.cover_ground();
    }

    /// The economy takes a step up or down, or none (`0x00434aa0`), and the player
    /// is told. In a sandbox it stands still.
    fn draw_economy(&mut self, date: ScenarioDate) {
        let Some(start) = self.start else {
            return;
        };
        let months = (date.year as i32 - start.year as i32) * 12 + i32::from(date.month) - 1;
        let Some(events) = self.events.as_mut().filter(|_| self.prices.is_some()) else {
            return;
        };
        let from = events.economy.state;
        let draws = &mut events.draws;
        events
            .economy
            .draw(months, |low, high| draws.between(low, high));
        let to = events.economy.state;
        if from == to {
            return;
        }
        events.said.push(Said {
            tick: self.tick,
            voice: Voice::Economy { from, to },
            date,
            values: Vec::new(),
            subject: Subject::default(),
            answer: None,
            left_out: Vec::new(),
        });
        self.let_it_stand();
    }

    /// The factors of track, by the events and the state of the economy.
    pub(super) fn track_factors(&self) -> Option<Factors> {
        let mut factors = self.trade.as_ref()?.effects.of_track();
        factors.tunnel = self.dearness("tunnel-cost");
        if let Some(level) = self.level {
            factors.level = level.lays(self.leans());
        }
        if let Some(events) = &self.events {
            factors.overall *= events.economy.of_track();
        }
        Some(factors)
    }

    /// What events multiply a sum of the company by.
    pub(super) fn dearness(&self, key: &str) -> f64 {
        let events = self.events.as_ref();
        events.map_or(1.0, |events| events.standing.factor(key, Concerns::COMPANY))
    }

    /// The same for what is told by the kind of a locomotive too.
    pub(super) fn dearness_of(&self, what: &str, locomotive: &str) -> f64 {
        if self.events.is_none() {
            return 1.0;
        }
        let all = self.dearness(&format!("engine-{what}"));
        let market = self.market();
        let power = market.and_then(|market| market.power_of(locomotive));
        power.map_or(all, |power| all * self.dearness(&format!("{power}-{what}")))
    }

    /// What a station costs now; `None` in a sandbox.
    pub fn station_cost(&self) -> Option<f64> {
        let price = self.prices.as_ref()?.station;
        Some(match &self.events {
            None => price,
            Some(_) => (price * self.dearness("station-build-cost") + 1e-6).trunc(),
        })
    }

    /// Remembers what a station cost.
    pub(super) fn note_station(&mut self, id: usize, paid: f64) {
        if let Some(events) = &mut self.events {
            events.paid.insert(id, paid);
        }
    }

    /// A station was made larger for so much more.
    pub(super) fn note_enlarged(&mut self, id: usize, price: f64) {
        let usual = self.prices.as_ref().map_or(0.0, |prices| prices.station);
        let paid = self.station_paid(id, usual);
        self.note_station(id, paid + price);
    }

    pub(super) fn forget_station(&mut self, id: usize) {
        // An undo gives its number to the next one, but not its name.
        self.names.stations.set(id, String::new());
        if let Some(events) = &mut self.events {
            events.paid.remove(&id);
        }
    }

    /// What was paid for a station.
    pub(super) fn station_paid(&self, id: usize, usual: f64) -> f64 {
        let events = self.events.as_ref();
        let paid = events.and_then(|events| events.paid.get(&id).copied());
        paid.unwrap_or(usual)
    }

    /// The events' part of the session's digest.
    pub(super) fn write_events(&self, out: &mut String) {
        let Some(events) = &self.events else {
            return;
        };
        writeln!(out, "events {:016x}", events.draws.state).unwrap();
        if let Some((course, date)) = &events.open {
            let asks = self.asked().map_or(0, |asked| asked.event.id);
            let left = events.moments.len();
            writeln!(
                out,
                "asked {asks} {} {} {left} {}",
                date.year,
                date.month,
                course.canonical()
            )
            .unwrap();
        }
        out.push_str(&events.economy.canonical());
        out.push_str(&events.standing.canonical());
        for (id, paid) in &events.paid {
            writeln!(out, "station-paid {id} {:016x}", paid.to_bits()).unwrap();
        }
    }
}

/// Whether a game's facts have a measure since it has the map's events.
pub(super) fn drawn_or_felt(measure: Measure) -> bool {
    matches!(measure, Measure::Random(_) | Measure::EconomyState)
}
