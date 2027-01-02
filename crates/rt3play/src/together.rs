//! Playing together with the bot (#776): the bot thinks on a thread of its own, what it asks
//! goes into the plan of the month, and what the player answers goes back. Its orders are given
//! to the game as the player's own are.
//!
//! A partner is whoever implements [`Partner`]: the bot ([`Together`]), or one that a test
//! makes up.

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

use client_core::Tool;
use engine::session::{ScenarioDate, Session, SessionOrder};
use rt3ctl::player;
use rt3ctl::player::together::{
    Answer, Area, Choice, Id, Kind, Nudge, Proposal, Refused, Together, TrainOf, Turn, Who,
};

use crate::chrome::{Chrome, Control, List, PlanDo, PlanOption, PlanView};
use crate::clock::SessionClock;
use crate::host::money;
use crate::host::planned::Planned;
use crate::options::{Asks, Decides};
use crate::railway::BankPage;
use crate::SessionHost;

/// Who plays beside the player.
pub trait Partner {
    /// On the first of each month, and after the player's own orders.
    fn go_on(&mut self, session: &Session) -> Turn;
    /// What a changed choice comes to. Decides nothing.
    fn nudge(&self, id: &Id, choice: usize, nudges: &[Nudge]) -> Result<Choice, Refused>;
    fn answer(&mut self, session: &Session, id: &Id, answer: Answer) -> Result<Turn, Refused>;
    /// Whether it can be told how much it asks ([`crate::options::Asks`]).
    const LEVELS: bool = false;
    /// How much it asks from the next question on, and who decides in each area.
    fn decide(&mut self, _asks: Asks, _areas: [Decides; 5]) {}
    /// What it has to know again when the game is opened the next time, as text.
    fn keep(&self) -> Option<String> {
        None
    }
}

impl Partner for Together {
    fn go_on(&mut self, session: &Session) -> Turn {
        Together::go_on(self, session)
    }

    fn nudge(&self, id: &Id, choice: usize, nudges: &[Nudge]) -> Result<Choice, Refused> {
        Together::nudge(self, id, choice, nudges)
    }

    fn answer(&mut self, session: &Session, id: &Id, answer: Answer) -> Result<Turn, Refused> {
        Together::answer(self, session, id, answer)
    }

    fn decide(&mut self, _asks: Asks, areas: [Decides; 5]) {
        let all = [
            Area::Lines,
            Area::Trains,
            Area::Industry,
            Area::Money,
            Area::Companies,
        ];
        for (area, who) in all.into_iter().zip(areas) {
            let who = match who {
                Decides::Bot => Who::Bot,
                Decides::Ask => Who::Ask,
                Decides::Me => Who::Me,
            };
            Together::who(self, area, who);
        }
    }

    fn keep(&self) -> Option<String> {
        Some(Together::keep(self).to_string())
    }
}

enum Ask {
    GoOn(Box<Session>),
    Nudge(Id, usize, Vec<Nudge>),
    Answer(Box<Session>, Id, Answer),
    Keep,
    Decide(Asks, [Decides; 5]),
}

enum Told {
    Turn(Result<Turn, Refused>),
    Choice(usize, Box<Result<Choice, Refused>>),
    Kept(Option<String>),
}

/// What is paid back in more years than these is no good business.
const LATE: f64 = 15.0;

/// The knobs of a choice, in the order they stand in, by what they change.
const KNOBS: [&str; 7] = [
    "Locomotive",
    "Cars",
    "Carries",
    "Trains",
    "Stations",
    "Second track",
    "Between",
];

/// Which knob a change turns.
fn knob_of(nudge: &Nudge) -> usize {
    match nudge {
        Nudge::Locomotive(_) => 0,
        Nudge::Cars(_) => 1,
        Nudge::Cargo(_) => 2,
        Nudge::Trains(_) => 3,
        Nudge::Stations(_) => 4,
        Nudge::SecondTrack(_) => 5,
        Nudge::Ends(_) => 6,
    }
}

fn words_of(nudge: &Nudge, host: &SessionHost) -> String {
    match nudge {
        Nudge::Locomotive(name) => host.engine_title(name),
        Nudge::Cars(many) | Nudge::Trains(many) => many.to_string(),
        Nudge::Cargo(None) => "What pays best".to_string(),
        Nudge::Cargo(Some(cargo)) => cargo.clone(),
        Nudge::Stations(size) => format!("{size:?}"),
        Nudge::SecondTrack(two) => if *two { "Yes" } else { "No" }.to_string(),
        Nudge::Ends([from, to]) => format!("{from} - {to}"),
    }
}

/// How a choice is now, of each thing that can be changed of it.
fn as_it_is(choice: &Choice) -> Vec<Nudge> {
    let mut now = Vec::new();
    if let Some(train) = &choice.train {
        now.push(Nudge::Locomotive(train.locomotive.clone()));
        now.push(Nudge::Cars(train.cars));
        now.push(Nudge::Trains(train.trains));
        now.push(Nudge::Cargo(None));
    }
    // A second track is laid in an order of its own.
    let second = |order: &SessionOrder| matches!(order, SessionOrder::DoubleTrack { .. });
    if choice.orders.iter().any(second) {
        now.push(Nudge::SecondTrack(true));
    }
    for order in &choice.orders {
        match order {
            SessionOrder::BuildTracksideStation { size, .. } => now.push(Nudge::Stations(*size)),
            SessionOrder::LayTrack { laying, .. } => now.push(Nudge::SecondTrack(laying.double)),
            SessionOrder::BuildTrackPath(_) => now.push(Nudge::SecondTrack(false)),
            _ => {}
        }
    }
    if let Some([(from, _), (to, _)]) = &choice.ends {
        now.push(Nudge::Ends([from.clone(), to.clone()]));
    }
    now
}

/// A proposal as the player has changed it so far.
#[derive(Debug, Clone)]
struct Open {
    proposal: Proposal,
    /// The choices that were changed: what each is now, and what was asked for it.
    changed: BTreeMap<usize, (Choice, Vec<Nudge>)>,
    /// What the knobs of a choice stand at, where that is not reckoned yet.
    wanted: BTreeMap<usize, Vec<Nudge>>,
    /// What is being reckoned.
    sent: Option<(usize, Vec<Nudge>)>,
}

impl Open {
    /// The values of a knob, the one now among them, and its place there.
    fn values(&self, nth: usize, knob: usize) -> Option<(Vec<Nudge>, usize)> {
        let choice = self.proposal.choices.get(nth)?;
        let all = choice.nudges.iter().filter(|one| knob_of(one) == knob);
        let mut all: Vec<Nudge> = all.cloned().collect();
        if all.is_empty() {
            return None;
        }
        let first = as_it_is(choice)
            .into_iter()
            .find(|one| knob_of(one) == knob)?;
        if !all.contains(&first) {
            all.insert(0, first.clone());
        }
        if let Nudge::Cars(_) | Nudge::Trains(_) = first {
            all.sort_by_key(|one| match one {
                Nudge::Cars(many) | Nudge::Trains(many) => *many,
                _ => 0,
            });
        }
        let changed = self.nudges(nth).iter().find(|one| knob_of(one) == knob);
        let now = changed.unwrap_or(&first);
        let at = all.iter().position(|one| one == now)?;
        Some((all, at))
    }

    /// What was changed of a choice, reckoned or not.
    fn nudges(&self, nth: usize) -> &[Nudge] {
        let done = self.changed.get(&nth).map(|(_, asked)| asked);
        self.wanted.get(&nth).or(done).map_or(&[], Vec::as_slice)
    }

    /// The knobs that a choice has, by their places in [`KNOBS`].
    fn knobs(&self, nth: usize) -> Vec<usize> {
        let all = 0..KNOBS.len();
        all.filter(|knob| self.values(nth, *knob).is_some())
            .collect()
    }

    fn now(&self, nth: usize) -> Option<&Choice> {
        let changed = self.changed.get(&nth).map(|(choice, _)| choice);
        changed.or(self.proposal.choices.get(nth))
    }
}

/// The bot beside the player, for as long as they play together.
pub struct Beside {
    ask: Sender<Ask>,
    told: Receiver<Told>,
    /// Something was asked and is not answered yet.
    waits: bool,
    open: Option<Open>,
    /// The month that it has looked at.
    month: Option<u32>,
    /// How many orders there were when it last looked.
    orders: usize,
    /// It decides the rest of this month.
    takes_all: bool,
    /// What it did by itself this month.
    did: Vec<String>,
    /// Which of the month's decisions it is.
    nth: usize,
    /// The choice that is bright on the map.
    drawn: Option<usize>,
    /// The choices lie too far from each other for one view, and the one that is looked at.
    apart: bool,
    seen: Option<usize>,
    /// What it has to know again, to be written beside the game.
    kept: Option<String>,
    /// It can be told how much it asks, and what it was told last.
    levels: bool,
    decided: Option<(Asks, [Decides; 5])>,
}

impl Beside {
    /// Has the partner that `make` makes think on a thread of its own, where it stays.
    pub fn with<P: Partner>(make: impl FnOnce() -> P + Send + 'static) -> Beside {
        let (ask, asked) = channel::<Ask>();
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let mut partner = make();
            for one in asked {
                let answer = match one {
                    Ask::Decide(asks, areas) => {
                        partner.decide(asks, areas);
                        continue;
                    }
                    Ask::GoOn(session) => Told::Turn(Ok(partner.go_on(&session))),
                    Ask::Nudge(id, nth, nudges) => {
                        Told::Choice(nth, Box::new(partner.nudge(&id, nth, &nudges)))
                    }
                    Ask::Keep => Told::Kept(partner.keep()),
                    Ask::Answer(session, id, answer) => {
                        Told::Turn(partner.answer(&session, &id, answer))
                    }
                };
                if tell.send(answer).is_err() {
                    return;
                }
            }
        });
        Beside {
            ask,
            told,
            waits: false,
            open: None,
            month: None,
            orders: 0,
            takes_all: false,
            did: Vec::new(),
            nth: 0,
            drawn: None,
            apart: false,
            seen: None,
            kept: None,
            levels: P::LEVELS,
            decided: None,
        }
    }

    /// Has the bot play beside the player from where the game is, with what it knew when that
    /// was closed, or says why it cannot.
    pub fn of_the_bot(session: &Session, kept: Option<&str>) -> Result<Beside, &'static str> {
        if let Some(why) = player::why_not(session) {
            return Err(why);
        }
        let (session, kept) = (session.clone(), kept.map(str::to_string));
        Ok(Beside::with(move || {
            // What another version wrote, or beside another game, is not read.
            let known = kept.and_then(|text| text.parse().ok());
            let again = known.and_then(|known| Together::again(&session, &known));
            again.unwrap_or_else(|| Together::begin(&session).expect("it was asked whether it can"))
        }))
    }

    /// What it has to know again, once after each of its turns.
    pub fn take_kept(&mut self) -> Option<String> {
        self.kept.take()
    }

    /// Whether a change is being reckoned.
    pub fn reckons(&self) -> bool {
        let open = self.open.as_ref();
        open.is_some_and(|open| open.sent.is_some())
    }

    /// Whether it thinks.
    pub fn thinks(&self) -> bool {
        self.waits
    }

    /// Goes on with what there is: takes what the bot said, gives it what the player answered,
    /// and has it look at each new month. Call it after each poll of the window.
    pub fn step(
        &mut self,
        chrome: &mut Chrome,
        host: &mut SessionHost,
        clock: &mut SessionClock,
        now_ms: u64,
    ) {
        chrome.play_together(true);
        chrome.tell_levels(self.levels);
        let options = chrome.options();
        let decided = Some((options.asks, options.decides));
        if self.decided != decided {
            self.decided = decided;
            let _ = self.ask.send(Ask::Decide(options.asks, options.decides));
        }
        match self.told.try_recv() {
            Ok(Told::Kept(kept)) => self.kept = kept,
            Ok(Told::Turn(turn)) => self.take_turn(turn, chrome, host, now_ms),
            Ok(Told::Choice(nth, choice)) => self.take_choice(nth, *choice, chrome, host, now_ms),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                if self.waits {
                    chrome.announce_news("The bot has stopped. You play on alone.", now_ms);
                }
                self.waits = false;
                self.show(None, chrome, host);
                chrome.bot_thinks(false);
                return;
            }
        }
        if let Some(what) = chrome.take_plan_answer() {
            self.answer(what, chrome, host, clock, now_ms);
        }
        // What the map asks is asked in the plan too, on any day.
        let asked = host.session().asked().is_some();
        let known = self.open.as_ref().is_some_and(|open| {
            let all = &open.proposal.choices;
            all.iter().any(|one| matches!(one.kind, Kind::Answer(_)))
        });
        if asked && !known && !self.waits && !chrome.waits_for_the_player() {
            self.show(None, chrome, host);
            self.look_again(host);
        }
        let month = host.session().month();
        if self.month != Some(month) && !self.waits && !chrome.waits_for_the_player() {
            // A proposal of the last month that the game has overtaken goes by itself.
            self.show(None, chrome, host);
            (self.month, self.takes_all, self.nth) = (Some(month), false, 0);
            self.did.clear();
            self.look_again(host);
        }
        // Whoever builds while it asks plays, and it waits.
        if self.open.is_some() && !self.waits && host.session().orders().len() > self.orders {
            chrome.player_builds();
        }
        host.leave_room(chrome.beside_the_plan());
        let hand = chrome.plan_in_hand();
        if self.apart && self.open.is_some() && hand != self.seen {
            host.look_over_planned(chrome.beside_the_plan(), hand);
            self.seen = hand;
        }
        if chrome.planned() != self.drawn {
            self.draw_on_the_map(chrome, host);
        }
        chrome.bot_thinks(self.waits);
        chrome.bot_did(&self.did);
    }

    fn send(&mut self, ask: Ask) {
        self.waits = self.ask.send(ask).is_ok();
    }

    fn look_again(&mut self, host: &SessionHost) {
        self.orders = host.session().orders().len();
        self.send(Ask::GoOn(Box::new(host.session().clone())));
    }

    /// Gives the game its orders, and shows what it asks then.
    fn take_turn(
        &mut self,
        turn: Result<Turn, Refused>,
        chrome: &mut Chrome,
        host: &mut SessionHost,
        now_ms: u64,
    ) {
        self.waits = false;
        self.open = None;
        let turn = match turn {
            Ok(turn) => turn,
            Err(Refused::CannotBe(why)) => {
                chrome.announce_news(&why, now_ms);
                return self.look_again(host);
            }
            Err(_) => return self.look_again(host),
        };
        for order in turn.orders {
            if let Err(why) = host.obey(order) {
                chrome.announce_news(&format!("The bot could not go on: {why}"), now_ms);
                break;
            }
        }
        host.read_log();
        self.did.extend(turn.did);
        // All of its orders are in the game now.
        let _ = self.ask.send(Ask::Keep);
        self.orders = host.session().orders().len();
        let open = turn.proposal.map(|proposal| Open {
            proposal,
            changed: BTreeMap::new(),
            wanted: BTreeMap::new(),
            sent: None,
        });
        if open.is_some() {
            self.nth += 1;
        }
        if let (true, Some(open)) = (self.takes_all, &open) {
            let id = open.proposal.id.clone();
            self.did
                .extend(open.proposal.choices.first().map(|one| one.words.clone()));
            let session = Box::new(host.session().clone());
            return self.send(Ask::Answer(session, id, Answer::Take(0)));
        }
        self.show(open, chrome, host);
        // All of them in one view, or else the one in hand, and then each that is taken in hand.
        let free = chrome.beside_the_plan();
        self.apart = self.open.is_some() && !host.look_over_planned(free, None);
        self.seen = None;
    }

    fn take_choice(
        &mut self,
        nth: usize,
        choice: Result<Choice, Refused>,
        chrome: &mut Chrome,
        host: &mut SessionHost,
        now_ms: u64,
    ) {
        let Some(open) = &mut self.open else {
            return;
        };
        let Some((_, asked)) = open.sent.take() else {
            return;
        };
        let last = open.wanted.get(&nth).is_none_or(|wanted| *wanted == asked);
        match choice {
            Ok(choice) => {
                open.changed.insert(nth, (choice, asked));
            }
            Err(Refused::CannotBe(why)) if last => chrome.announce_news(&why, now_ms),
            Err(Refused::CannotBe(_)) => {}
            Err(_) => return self.look_again(host),
        }
        if last {
            // Where it could not be had the knob goes back to what was reckoned.
            open.wanted.remove(&nth);
        }
        self.reckon();
        self.refresh(chrome, host);
    }

    /// Has the next change reckoned, if one waits: of a knob that is turned quickly only where
    /// it came to rest.
    fn reckon(&mut self) {
        let Some(open) = self.open.as_mut().filter(|open| open.sent.is_none()) else {
            return;
        };
        let Some((nth, wanted)) = open.wanted.first_key_value() else {
            return;
        };
        let (nth, wanted) = (*nth, wanted.clone());
        open.sent = Some((nth, wanted.clone()));
        let id = open.proposal.id.clone();
        if self.ask.send(Ask::Nudge(id, nth, wanted)).is_err() {
            open.sent = None;
        }
    }

    fn answer(
        &mut self,
        what: PlanDo,
        chrome: &mut Chrome,
        host: &mut SessionHost,
        clock: &mut SessionClock,
        now_ms: u64,
    ) {
        if self.waits {
            return;
        }
        if what == PlanDo::GoOn {
            // It asks the same decision again, and not one more.
            self.nth = self.nth.saturating_sub(1);
            self.open = None;
            self.show(None, chrome, host);
            return self.look_again(host);
        }
        let Some(nth) = chrome.plan_in_hand() else {
            return;
        };
        let Some(open) = self.open.clone() else {
            return;
        };
        let answer = match what {
            PlanDo::Take => match open.nudges(nth) {
                [] => Answer::Take(nth),
                changed => Answer::Changed(nth, changed.to_vec()),
            },
            PlanDo::None => {
                if let Some(until) = until(&open.proposal) {
                    chrome.announce(&format!("Not again before {until}"), now_ms);
                }
                Answer::No
            }
            PlanDo::TakeAll => {
                self.takes_all = true;
                self.did
                    .extend(open.proposal.choices.first().map(|one| one.words.clone()));
                Answer::Take(0)
            }
            PlanDo::Less(row) | PlanDo::More(row) => {
                let by = if matches!(what, PlanDo::More(_)) {
                    1
                } else {
                    -1
                };
                self.turn_knob(&open, nth, row, by);
                return self.refresh(chrome, host);
            }
            PlanDo::Myself => {
                let tool = match open.proposal.area {
                    Area::Industry => Control::List(List::Industry),
                    Area::Money | Area::Companies => Control::Bank(BankPage::Company),
                    Area::Trains => Control::Tool(Tool::Train),
                    _ => Control::Tool(Tool::Station),
                };
                return tool.apply(host, clock, chrome, now_ms);
            }
            _ => return,
        };
        let session = Box::new(host.session().clone());
        self.send(Ask::Answer(session, open.proposal.id, answer));
    }

    /// Asks what a choice comes to with one of its knobs turned.
    fn turn_knob(&mut self, open: &Open, nth: usize, row: usize, by: isize) {
        let Some(knob) = open.knobs(nth).get(row).copied() else {
            return;
        };
        let Some((values, at)) = open.values(nth, knob) else {
            return;
        };
        let Some(wanted) = at.checked_add_signed(by).and_then(|at| values.get(at)) else {
            return;
        };
        let mut asked = open.nudges(nth).to_vec();
        asked.retain(|one| knob_of(one) != knob);
        asked.push(wanted.clone());
        if let Some(open) = &mut self.open {
            open.wanted.insert(nth, asked);
        }
        self.reckon();
    }

    /// Shows a proposal, or none.
    fn show(&mut self, open: Option<Open>, chrome: &mut Chrome, host: &mut SessionHost) {
        let had = self.open.is_some() || chrome.planned().is_some();
        self.open = open;
        if self.open.is_none() && !had {
            return;
        }
        chrome.set_plan(self.view(host));
        self.draw_on_the_map(chrome, host);
    }

    /// The same one with other figures: what is in hand stays there.
    fn refresh(&mut self, chrome: &mut Chrome, host: &mut SessionHost) {
        if let Some(view) = self.view(host) {
            chrome.renew_plan(view);
        }
        self.draw_on_the_map(chrome, host);
    }

    fn draw_on_the_map(&mut self, chrome: &Chrome, host: &mut SessionHost) {
        self.drawn = chrome.planned();
        let all = self.open.as_ref().map_or(Vec::new(), |open| {
            let all = 0..open.proposal.choices.len();
            all.filter_map(|nth| open.now(nth))
                .map(on_the_map)
                .collect()
        });
        host.show_planned(all, chrome.planned());
    }

    fn view(&self, host: &SessionHost) -> Option<PlanView> {
        let open = self.open.as_ref()?;
        let session = host.session();
        let goal = host.goal();
        let last = goal.and_then(|goal| goal.last_year.or(goal.decided).or(goal.lost));
        let left = last.zip(session.date());
        let left = left.map_or(LATE, |(last, date)| {
            LATE.min(f64::from(last - date.year as i32))
        });
        let all = 0..open.proposal.choices.len();
        let options = all.filter_map(|nth| {
            let (first, now) = (open.proposal.choices.get(nth)?, open.now(nth)?);
            let knobs = open.knobs(nth).into_iter().filter_map(|knob| {
                let (values, at) = open.values(nth, knob)?;
                Some([KNOBS[knob].to_string(), words_of(&values[at], host)])
            });
            let changed = open.changed.contains_key(&nth);
            let reckons = open.wanted.contains_key(&nth);
            Some(PlanOption {
                what: now.name.clone(),
                full: now.words.clone(),
                lines: now.lines.clone(),
                reckons,
                figures: figures(now),
                late: now.years_back.is_some_and(|years| years > left),
                before: figures(first).filter(|_| changed),
                medal: now.medal.clone().unwrap_or_default(),
                why: now.why.clone(),
                of_the_bot: nth == 0,
                answers: matches!(now.kind, Kind::Answer(_)),
                train: now.train.as_ref().map(|train| {
                    let title = host.engine_title(&train.locomotive);
                    let (name, cars) = (train.locomotive.clone(), cars_of(train));
                    (name, title, cars, train.trains)
                }),
                building: {
                    let bought = now.place.and_then(|at| host.works_named(at));
                    let bought = bought.or_else(|| {
                        let label = now.industry.as_ref()?;
                        Some([label.replace(' ', ""), label.clone()])
                    });
                    bought.filter(|_| now.industry.is_some())
                },
                knobs: knobs.collect(),
            })
        });
        Some(PlanView {
            when: session
                .date()
                .map_or_else(String::new, |date| date.to_string()),
            ask: match open.proposal.area {
                Area::MapQuestion => open.proposal.title.clone(),
                _ => {
                    let title = &open.proposal.title;
                    let end = if title.ends_with(['.', '?', '!']) {
                        ""
                    } else {
                        "."
                    };
                    let cash = money(session.player().cash);
                    format!("{title}{end} You have {cash}.")
                }
            },
            nth: self.nth,
            cash: money(session.player().cash),
            no_until: until(&open.proposal),
            note: without_a_line(&open.proposal),
            options: options.collect(),
        })
    }
}

/// Says so where money could go into a line too, and none is among the choices.
fn without_a_line(proposal: &Proposal) -> String {
    let all = &proposal.choices;
    let could = all
        .iter()
        .any(|one| one.train.is_some() || one.industry.is_some());
    let lays = all.iter().any(|one| !on_the_map(one).lines.is_empty());
    match could && !lays {
        true => "The bot found no line that this money can pay for.".to_string(),
        false => String::new(),
    }
}

/// The first month in which a proposal may come again after a No.
fn until(proposal: &Proposal) -> Option<String> {
    let (year, month) = proposal.no_until?;
    let (year, month) = (u32::try_from(year).ok()?, u8::try_from(month).ok()?);
    Some(ScenarioDate { year, month }.to_string())
}

/// As many cars as the train has, of what it carries in turn.
fn cars_of(train: &TrainOf) -> Vec<String> {
    let all = train.carries.iter().cycle().take(train.cars);
    let mut all: Vec<String> = all.cloned().collect();
    all.sort_by_key(|one| train.carries.iter().position(|own| own == one));
    all
}

fn figures(choice: &Choice) -> Option<[String; 3]> {
    if matches!(choice.kind, Kind::Wait | Kind::Answer(_)) {
        return None;
    }
    let none = || "-".to_string();
    let years = choice
        .years_back
        .map_or_else(none, |years| match years.round().max(1.0) as i64 {
            1 => "1 year".to_string(),
            many => format!("{many} years"),
        });
    Some([
        // What brings money has its sign.
        match choice.price < 0.0 {
            true => format!("+{}", money(-choice.price)),
            false => money(choice.price),
        },
        choice.a_year.map_or_else(none, |sum| {
            // A forecast is no more exact than that.
            let thousands = (sum / 1_000.0).round();
            match thousands {
                t if t.abs() >= 10.0 => money(t * 1_000.0),
                t if t < 0.0 => format!("-${}K", -t),
                t => format!("${}K", t.abs()),
            }
        }),
        years,
    ])
}

/// What a choice would build, by its own orders.
fn on_the_map(choice: &Choice) -> Planned {
    let mut planned = Planned {
        building: choice.place,
        ..Planned::default()
    };
    for order in &choice.orders {
        match order {
            SessionOrder::LayTrack { path, .. } | SessionOrder::BuildTrackPath(path) => {
                planned.lines.push(path.points.clone());
            }
            SessionOrder::BuildTracksideStation { at, .. }
            | SessionOrder::BuildStationOnTrack { at, .. } => planned.stations.push(*at),
            _ => {}
        }
    }
    if let (true, Some(ends)) = (planned.lines.is_empty(), &choice.ends) {
        planned.lines.push(ends.iter().map(|(_, at)| *at).collect());
    }
    planned
}
