//! Playing together with the bot (#776): the bot thinks on a thread of its own, what it asks
//! goes into the plan of the month, and what the player answers goes back. Its orders are given
//! to the game as the player's own are.
//!
//! The types are those that `rt3ctl::player::together` is going to have; until then a partner
//! is whoever implements [`Partner`], which so far a test does.

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

use client_core::Tool;
use engine::session::{Session, SessionOrder, StationSize};
use engine::track::WorldPoint;

use crate::chrome::{Chrome, Control, List, PlanDo, PlanOption, PlanView};
use crate::clock::SessionClock;
use crate::host::money;
use crate::host::planned::Planned;
use crate::railway::BankPage;
use crate::SessionHost;

/// Which decision it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id {
    pub month: u32,
    pub place: u32,
    pub about: String,
}

/// What a decision is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Lines,
    Trains,
    Service,
    Industry,
    Money,
    Companies,
    Goal,
    MapQuestion,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub id: Id,
    pub area: Area,
    pub title: String,
    /// The first is what the bot would do by itself.
    pub choices: Vec<Choice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Own,
    MostProfit,
    Cheapest,
    ForTheMedal,
    Wait,
    /// An answer to a question of the map, by its place.
    Answer(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrainOf {
    pub locomotive: String,
    pub cars: usize,
    pub carries: Vec<String>,
    pub trains: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub kind: Kind,
    pub words: String,
    pub why: String,
    pub price: f64,
    pub a_year: Option<f64>,
    pub years_back: Option<f64>,
    pub medal: Option<String>,
    pub train: Option<TrainOf>,
    pub ends: Option<[(String, WorldPoint); 2]>,
    pub place: Option<WorldPoint>,
    pub orders: Vec<SessionOrder>,
    /// Every single change that can be asked for.
    pub nudges: Vec<Nudge>,
}

/// One change to a choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nudge {
    Locomotive(String),
    Cars(usize),
    /// `None` for what pays best.
    Cargo(Option<String>),
    Trains(usize),
    Stations(StationSize),
    SecondTrack(bool),
    Ends([String; 2]),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Take(usize),
    Changed(usize, Vec<Nudge>),
    No,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The game has gone on, and it is no decision any more.
    Gone,
    NoSuchChoice,
    CannotBe(String),
}

/// What the bot does now, and what it asks then. Without a proposal the month is done.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    pub orders: Vec<SessionOrder>,
    pub proposal: Option<Proposal>,
}

/// Who plays beside the player.
pub trait Partner {
    /// On the first of each month, and after the player's own orders.
    fn go_on(&mut self, session: &Session) -> Turn;
    /// What a changed choice comes to. Decides nothing.
    fn nudge(&self, id: &Id, choice: usize, nudges: &[Nudge]) -> Result<Choice, Refused>;
    fn answer(&mut self, session: &Session, id: &Id, answer: Answer) -> Result<Turn, Refused>;
}

enum Ask {
    GoOn(Box<Session>),
    Nudge(Id, usize, Vec<Nudge>),
    Answer(Box<Session>, Id, Answer),
}

enum Told {
    Turn(Result<Turn, Refused>),
    Choice(usize, Box<Result<Choice, Refused>>),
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

impl Nudge {
    fn knob(&self) -> usize {
        match self {
            Nudge::Locomotive(_) => 0,
            Nudge::Cars(_) => 1,
            Nudge::Cargo(_) => 2,
            Nudge::Trains(_) => 3,
            Nudge::Stations(_) => 4,
            Nudge::SecondTrack(_) => 5,
            Nudge::Ends(_) => 6,
        }
    }

    fn words(&self, host: &SessionHost) -> String {
        match self {
            Nudge::Locomotive(name) => host.engine_title(name),
            Nudge::Cars(many) | Nudge::Trains(many) => many.to_string(),
            Nudge::Cargo(None) => "What pays best".to_string(),
            Nudge::Cargo(Some(cargo)) => cargo.clone(),
            Nudge::Stations(size) => format!("{size:?}"),
            Nudge::SecondTrack(two) => if *two { "Yes" } else { "No" }.to_string(),
            Nudge::Ends([from, to]) => format!("{from} - {to}"),
        }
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
    /// What is being reckoned.
    asked: Vec<Nudge>,
}

impl Open {
    /// The values of a knob, the one now among them, and its place there.
    fn values(&self, nth: usize, knob: usize) -> Option<(Vec<Nudge>, usize)> {
        let choice = self.proposal.choices.get(nth)?;
        let all = choice.nudges.iter().filter(|one| one.knob() == knob);
        let mut all: Vec<Nudge> = all.cloned().collect();
        if all.is_empty() {
            return None;
        }
        let first = as_it_is(choice)
            .into_iter()
            .find(|one| one.knob() == knob)?;
        if !all.contains(&first) {
            all.insert(0, first.clone());
        }
        if let Nudge::Cars(_) | Nudge::Trains(_) = first {
            all.sort_by_key(|one| match one {
                Nudge::Cars(many) | Nudge::Trains(many) => *many,
                _ => 0,
            });
        }
        let changed = self.changed.get(&nth);
        let changed = changed.and_then(|(_, asked)| asked.iter().find(|one| one.knob() == knob));
        let now = changed.unwrap_or(&first);
        let at = all.iter().position(|one| one == now)?;
        Some((all, at))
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
                    Ask::GoOn(session) => Told::Turn(Ok(partner.go_on(&session))),
                    Ask::Nudge(id, nth, nudges) => {
                        Told::Choice(nth, Box::new(partner.nudge(&id, nth, &nudges)))
                    }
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
        }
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
        match self.told.try_recv() {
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
        let by_itself = self.open.is_none();
        self.open = None;
        let turn = match turn {
            Ok(turn) => turn,
            Err(Refused::CannotBe(why)) => {
                chrome.announce_news(&why, now_ms);
                return self.look_again(host);
            }
            Err(_) => return self.look_again(host),
        };
        let told = host.log().borrow().events().len();
        for order in turn.orders {
            if let Err(why) = host.obey(order) {
                chrome.announce_news(&format!("The bot could not go on: {why}"), now_ms);
                break;
            }
        }
        host.read_log();
        if by_itself || self.takes_all {
            let log = host.log();
            let log = log.borrow();
            let own = log.events().iter().skip(told);
            self.did.extend(own.map(|event| event.words.clone()));
        }
        self.orders = host.session().orders().len();
        let open = turn.proposal.map(|proposal| Open {
            proposal,
            changed: BTreeMap::new(),
            asked: Vec::new(),
        });
        if open.is_some() {
            self.nth += 1;
        }
        if let (true, Some(open)) = (self.takes_all, &open) {
            let id = open.proposal.id.clone();
            let session = Box::new(host.session().clone());
            return self.send(Ask::Answer(session, id, Answer::Take(0)));
        }
        let asks = open.is_some();
        self.show(open, chrome, host);
        if asks {
            let free = chrome.beside_the_plan();
            host.look_over_planned(free);
        }
    }

    fn take_choice(
        &mut self,
        nth: usize,
        choice: Result<Choice, Refused>,
        chrome: &mut Chrome,
        host: &mut SessionHost,
        now_ms: u64,
    ) {
        self.waits = false;
        let Some(open) = &mut self.open else {
            return;
        };
        match choice {
            Ok(choice) => {
                let asked = std::mem::take(&mut open.asked);
                open.changed.insert(nth, (choice, asked));
                self.refresh(chrome, host);
            }
            Err(Refused::CannotBe(why)) => chrome.announce_news(&why, now_ms),
            Err(_) => self.look_again(host),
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
            PlanDo::Take => match open.changed.get(&nth) {
                Some((_, asked)) if !asked.is_empty() => Answer::Changed(nth, asked.clone()),
                _ => Answer::Take(nth),
            },
            PlanDo::None => Answer::No,
            PlanDo::TakeAll => {
                self.takes_all = true;
                Answer::Take(0)
            }
            PlanDo::Less(row) | PlanDo::More(row) => {
                let by = if matches!(what, PlanDo::More(_)) {
                    1
                } else {
                    -1
                };
                return self.turn_knob(&open, nth, row, by);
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
        let before = open.changed.get(&nth);
        let mut asked = before.map_or(Vec::new(), |(_, asked)| asked.clone());
        asked.retain(|one| one.knob() != knob);
        asked.push(wanted.clone());
        if let Some(open) = &mut self.open {
            open.asked = asked.clone();
        }
        self.send(Ask::Nudge(open.proposal.id.clone(), nth, asked));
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
                Some([KNOBS[knob].to_string(), values[at].words(host)])
            });
            let changed = open.changed.contains_key(&nth);
            Some(PlanOption {
                what: now.words.clone(),
                figures: figures(now),
                late: now.years_back.is_some_and(|years| years > left),
                before: figures(first).filter(|_| changed),
                medal: now.medal.clone().unwrap_or_default(),
                why: now.why.clone(),
                of_the_bot: nth == 0,
                train: now.train.as_ref().map(|train| {
                    let title = host.engine_title(&train.locomotive);
                    let (name, cars) = (train.locomotive.clone(), cars_of(train));
                    (name, title, cars, train.trains)
                }),
                building: now.place.and_then(|at| host.works_named(at)),
                knobs: knobs.collect(),
            })
        });
        Some(PlanView {
            when: session
                .date()
                .map_or_else(String::new, |date| date.to_string()),
            ask: match open.proposal.area {
                Area::MapQuestion => open.proposal.title.clone(),
                _ => format!(
                    "{} You have {}.",
                    open.proposal.title,
                    money(session.player().cash)
                ),
            },
            nth: self.nth,
            cash: money(session.player().cash),
            options: options.collect(),
        })
    }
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
        money(choice.price),
        choice.a_year.map_or_else(none, money),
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
