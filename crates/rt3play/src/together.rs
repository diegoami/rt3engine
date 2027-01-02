//! Playing together with the bot (#776): the bot thinks on a thread of its own, what it asks
//! goes into the plan of the month, and what the player answers goes back. Its orders are given
//! to the game as the player's own are.
//!
//! A partner is whoever implements [`Partner`]: the bot ([`Together`]), or one that a test
//! makes up.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

use client_core::Tool;
use engine::money::Deal;
use engine::session::{ScenarioDate, Session, SessionOrder};
use rt3ctl::player;
use rt3ctl::player::together::{
    self as bot, Answer, Area, Choice, Id, Kind, Nudge, Proposal, Refused, Together, TrainOf, Turn,
    Who,
};
use rt3ctl::whose::{self, Whose};

use crate::chrome::{Chrome, Control, List, PlanDo, PlanOption, PlanView};
use crate::clock::SessionClock;
use crate::fell;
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
    /// Looks for one more choice of a proposal that says there may be more.
    fn more(&mut self, _: &Id) -> Result<Proposal, Refused> {
        Err(Refused::Gone)
    }
    /// Whether it can be told how much it asks ([`crate::options::Asks`]).
    const LEVELS: bool = false;
    /// How much it asks from the next question on, and who decides in each area.
    fn decide(&mut self, _asks: Asks, _areas: [Decides; 7]) {}
    /// What it has to know again when the game is opened the next time, as text.
    fn keep(&self) -> Option<String> {
        None
    }
}

/// The bot itself.
struct TheBot {
    bot: Together,
    /// How much it asks, as it knows it.
    asks: Asks,
}

impl Partner for TheBot {
    const LEVELS: bool = true;

    fn go_on(&mut self, session: &Session) -> Turn {
        self.bot.go_on(session)
    }

    fn nudge(&self, id: &Id, choice: usize, nudges: &[Nudge]) -> Result<Choice, Refused> {
        self.bot.nudge(id, choice, nudges)
    }

    fn answer(&mut self, session: &Session, id: &Id, answer: Answer) -> Result<Turn, Refused> {
        self.bot.answer(session, id, answer)
    }

    fn more(&mut self, id: &Id) -> Result<Proposal, Refused> {
        self.bot.more(id)
    }

    fn decide(&mut self, asks: Asks, areas: [Decides; 7]) {
        let all = [
            Area::Lines,
            Area::Trains,
            Area::Industry,
            Area::Money,
            Area::Companies,
            Area::Goal,
            Area::Service,
        ];
        for (area, who) in all.into_iter().zip(areas) {
            let who = match who {
                Decides::Bot => Who::Bot,
                Decides::Ask => Who::Ask,
                Decides::Me => Who::Me,
            };
            self.bot.who(area, who);
        }
        // It lets go of an open question when it is told, and one that came back with the game
        // is to stay.
        if std::mem::replace(&mut self.asks, asks) != asks {
            self.bot.asks(match asks {
                Asks::Large => bot::Asks::LargeThings,
                Asks::Everything => bot::Asks::Everything,
                Asks::Medal => bot::Asks::TheMedal,
            });
        }
    }

    fn keep(&self) -> Option<String> {
        Some(self.bot.keep().to_string())
    }
}

enum Ask {
    GoOn(Box<Session>),
    Nudge(Id, usize, Vec<Nudge>),
    Answer(Box<Session>, Id, Answer),
    Keep,
    Decide(Asks, [Decides; 7]),
}

enum Told {
    Turn(Result<Turn, Refused>),
    Choice(usize, Box<Result<Choice, Refused>>),
    Kept(Option<String>),
    /// The open proposal with one choice more.
    More(Box<Proposal>),
}

/// How the question is called where all of a month's money goes by one answer.
const MONTHS_MONEY: &str = "Where to put this month";

/// So the bot's word begins that it saves for the medal, among what it did.
const SAVES: &str = "The bot keeps money together";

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
    decided: Option<(Asks, [Decides; 7])>,
    /// Since when it thinks, and whether that is a look at the game: an answer that was given is
    /// carried out with what it thinks next, and is waited for.
    since: Option<u64>,
    looks: bool,
    /// The player did not wait: what it still thinks of is to be passed by.
    late: bool,
    /// The month that is played without it.
    without: Option<u32>,
    /// Its thread is gone.
    stopped: bool,
    /// What it said as it fell, and the file that this goes into.
    said: fell::Said,
    notes: Option<PathBuf>,
    /// The orders of the choice that the player took, until the bot has given them.
    taken: Vec<SessionOrder>,
    /// What goes into the record of the game ([`rt3ctl::whose`]).
    written: Vec<String>,
}

impl Beside {
    /// Has the partner that `make` makes think on a thread of its own, where it stays.
    pub fn with<P: Partner>(make: impl FnOnce() -> P + Send + 'static) -> Beside {
        let (ask, asked) = channel::<Ask>();
        let (tell, told) = channel();
        let said = fell::Said::default();
        let last_words = said.clone();
        std::thread::spawn(move || {
            fell::listen(last_words);
            let mut partner = make();
            // The proposal whose other choices are looked for while nothing else is to be done.
            let mut more: Option<Id> = None;
            loop {
                let next = match &more {
                    None => asked.recv().map_err(|_| TryRecvError::Disconnected),
                    Some(_) => asked.try_recv(),
                };
                let one = match (next, &more) {
                    (Ok(one), _) => one,
                    (Err(TryRecvError::Empty), Some(id)) => {
                        let found = partner.more(id);
                        more = more.filter(|_| found.as_ref().is_ok_and(|one| one.more));
                        if let Ok(found) = found {
                            if tell.send(Told::More(Box::new(found))).is_err() {
                                return;
                            }
                        }
                        continue;
                    }
                    _ => return,
                };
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
                if let Told::Turn(turn) = &answer {
                    let asks = turn.as_ref().ok().and_then(|turn| turn.proposal.as_ref());
                    more = asks.filter(|one| one.more).map(|one| one.id.clone());
                }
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
            since: None,
            looks: false,
            late: false,
            without: None,
            stopped: false,
            said,
            notes: None,
            taken: Vec::new(),
            written: Vec::new(),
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
            let again = known.and_then(|known| {
                let bot = Together::again(&session, &known)?;
                let asks = known["asks"].as_str().and_then(Asks::named);
                Some((bot, asks.unwrap_or_default()))
            });
            let (bot, asks) = again.unwrap_or_else(|| {
                let bot = Together::begin(&session).expect("it was asked whether it can");
                (bot, Asks::default())
            });
            TheBot { bot, asks }
        }))
    }

    /// What it has to know again, once after each of its turns.
    pub fn take_kept(&mut self) -> Option<String> {
        self.kept.take()
    }

    /// What is new for the record of the game, once.
    pub fn take_written(&mut self) -> Vec<String> {
        std::mem::take(&mut self.written)
    }

    /// Where it is written what brought it down, if anything does.
    pub fn with_notes(self, file: Option<PathBuf>) -> Beside {
        Beside {
            notes: file,
            ..self
        }
    }

    /// Whether it came to an end that nobody asked for.
    pub fn has_stopped(&self) -> bool {
        self.stopped
    }

    /// Whether a change is being reckoned.
    pub fn reckons(&self) -> bool {
        let open = self.open.as_ref();
        open.is_some_and(|open| open.sent.is_some())
    }

    /// Whether other choices may come still.
    pub fn more_come(&self) -> bool {
        let open = self.open.as_ref().filter(|_| !self.waits);
        open.is_some_and(|open| open.proposal.more)
    }

    /// Whether the player did not wait for what it still thinks of.
    pub fn is_late(&self) -> bool {
        self.late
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
        let others = self.decided != decided && !chrome.is_deciding();
        if others {
            self.decided = decided;
            let _ = self.ask.send(Ask::Decide(options.asks, options.decides));
        }
        match self.told.try_recv() {
            Ok(Told::Kept(kept)) => self.kept = kept,
            Ok(Told::More(proposal)) => self.take_more(*proposal, chrome, host, now_ms),
            // The game went on without that: the bot sees at its next look that it did.
            Ok(Told::Turn(_)) if self.late => self.late = false,
            Ok(Told::Turn(turn)) => self.take_turn(turn, chrome, host, now_ms),
            Ok(Told::Choice(nth, choice)) => self.take_choice(nth, *choice, chrome, host, now_ms),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                // Its thread is gone, whatever brought it down: the game is the player's, and is
                // kept as it is. Asked for again the bot begins anew.
                if !std::mem::replace(&mut self.stopped, true) {
                    eprintln!("rt3play: the bot beside the player has stopped");
                    if let Err(why) = host.save() {
                        eprintln!("rt3play: {why}");
                    }
                    let said = self.said.lock().ok().and_then(|mut said| said.take());
                    let written = self.notes.as_ref().filter(|file| {
                        let done = fell::write(file, said.as_deref(), host.session());
                        done.is_ok()
                    });
                    let name = written.and_then(|file| file.file_name()?.to_str());
                    let words = "The bot has stopped. You play on alone.";
                    let words = name.map_or(words.to_string(), |name| {
                        format!("{words} What happened is written in {name}.")
                    });
                    chrome.announce_news(&words, now_ms);
                    chrome.plays_on_alone();
                }
                self.waits = false;
                self.show(None, chrome, host);
                chrome.bot_thinks(false, None);
                chrome.bot_looked_at(None);
                return;
            }
        }
        // What is open may be asked no more, or be a part of another question.
        if others && self.open.is_some() && !self.waits {
            self.ask_anew(chrome, host);
        }
        if let Some(what) = chrome.take_plan_answer() {
            match what {
                PlanDo::Without => self.play_without(chrome, host, now_ms),
                _ => self.answer(what, chrome, host, clock, now_ms),
            }
        }
        // While it is late the months go by without it.
        if self.late && self.month != Some(host.session().month()) {
            self.month = Some(host.session().month());
            self.did.clear();
        }
        if self.late {
            self.without = self.month;
        }
        let without = self.without == self.month && self.month.is_some();
        // What the map asks is asked in the plan too, on any day.
        let asked = host.session().asked().is_some();
        let known = self.open.as_ref().is_some_and(|open| {
            let all = &open.proposal.choices;
            all.iter().any(|one| matches!(one.kind, Kind::Answer(_)))
        });
        if asked && !known && !without && !self.waits && !chrome.waits_for_the_player() {
            self.show(None, chrome, host);
            self.look_again(host);
        }
        let month = host.session().month();
        if self.month != Some(month) && !self.waits && !chrome.waits_for_the_player() {
            // A proposal of the last month that the game has overtaken goes by itself.
            self.show(None, chrome, host);
            (self.month, self.takes_all, self.nth) = (Some(month), false, 0);
            self.without = None;
            self.did.clear();
            self.look_again(host);
        }
        // Whoever builds while it asks plays, and it waits.
        chrome.plays_without(self.without == self.month && self.month.is_some());
        if self.open.is_some() && !self.waits && host.session().orders().len() > self.orders {
            chrome.player_builds();
        }
        host.leave_room(chrome.beside_the_plan());
        let hand = chrome.plan_in_hand();
        if self.apart && self.open.is_some() && hand != self.seen {
            let free = chrome.beside_the_plan();
            if !hand.is_some_and(|hand| host.sees_planned(free, hand)) {
                host.look_over_planned(free, hand);
            }
            self.seen = hand;
        }
        if chrome.planned() != self.drawn {
            self.draw_on_the_map(chrome, host);
        }
        chrome.bot_looked_at(self.month);
        self.since = self
            .since
            .filter(|_| self.waits)
            .or(self.waits.then_some(now_ms));
        let seconds = self.seconds(now_ms);
        chrome.bot_thinks(self.waits, (seconds > 0).then_some((seconds, self.looks)));
        chrome.bot_did(&self.did);
    }

    fn send(&mut self, ask: Ask) {
        self.looks = matches!(ask, Ask::GoOn(_));
        self.since = None;
        self.waits = self.ask.send(ask).is_ok();
    }

    /// For how many whole seconds it thinks.
    fn seconds(&self, now_ms: u64) -> u64 {
        let since = self.since.filter(|_| self.waits);
        since.map_or(0, |since| now_ms.saturating_sub(since) / 1_000)
    }

    /// The player waits no longer, and plays until the next month without it.
    fn play_without(&mut self, chrome: &mut Chrome, host: &mut SessionHost, now_ms: u64) {
        if !self.waits || !self.looks {
            return;
        }
        let seconds = self.seconds(now_ms);
        self.written.push(whose::without(host.session(), seconds));
        (self.waits, self.late, self.without) = (false, true, self.month);
        // What is kept of it stays as it was after its last turn: opened from there it goes
        // through the months since, as it does where the game went on with it.
        self.show(None, chrome, host);
        chrome.announce("You play this month without the bot", now_ms);
    }

    fn look_again(&mut self, host: &SessionHost) {
        self.orders = host.session().orders().len();
        self.send(Ask::GoOn(Box::new(host.session().clone())));
    }

    /// Has it ask the same decision again, and not one more.
    fn ask_anew(&mut self, chrome: &mut Chrome, host: &mut SessionHost) {
        self.nth = self.nth.saturating_sub(1);
        self.show(None, chrome, host);
        self.look_again(host);
    }

    /// Another choice has come: what is there stays as it is.
    fn take_more(
        &mut self,
        proposal: Proposal,
        chrome: &mut Chrome,
        host: &mut SessionHost,
        now_ms: u64,
    ) {
        // One that is answered already needs none.
        let open = self.open.as_mut().filter(|_| !self.waits);
        if let Some(open) = open.filter(|open| open.proposal.id == proposal.id) {
            open.proposal = proposal;
            self.refresh(chrome, host, now_ms);
        }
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
        let (known, mut whose) = (host.session().orders().len(), Vec::new());
        for order in turn.orders {
            // What was taken comes first, with what the bot built to look among it.
            let of_the_choice = self.taken.iter().position(|one| *one == order);
            let done = host.obey(order);
            // Read at once: a train that is bought is known by being the last.
            host.read_log();
            if host.session().orders().len() > known + whose.len() {
                whose.push(match of_the_choice {
                    Some(nth) => {
                        self.taken.remove(nth);
                        Whose::Taken
                    }
                    None => Whose::Bot,
                });
            }
            if let Err(why) = done {
                chrome.announce_news(&format!("The bot could not go on: {why}"), now_ms);
                break;
            }
        }
        host.read_log();
        self.taken.clear();
        if !whose.is_empty() || !turn.did.is_empty() {
            let line = whose::gave(host.session(), &whose, &turn.did);
            self.written.push(line);
        }
        // What it only says is no deed: it stands in the corner, and in the log.
        let (says, did): (Vec<_>, Vec<_>) =
            (turn.did.into_iter()).partition(|words| words.starts_with(SAVES));
        for words in says {
            host.say_in_log(&words);
        }
        self.did.extend(did);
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
        // What the map asks is the player's to answer in a month that is the bot's too.
        let of_the_map = |open: &Open| {
            let mut all = open.proposal.choices.iter();
            all.any(|one| matches!(one.kind, Kind::Answer(_)))
        };
        let left = self.takes_all && !open.as_ref().is_some_and(of_the_map);
        if let (true, Some(open)) = (left, &open) {
            let id = open.proposal.id.clone();
            self.did
                .extend(open.proposal.choices.first().map(|one| one.words.clone()));
            let session = Box::new(host.session().clone());
            self.write_down(open, &Answer::Take(0), true, chrome, host);
            return self.send(Ask::Answer(session, id, Answer::Take(0)));
        }
        let goes_on = turn.goes_on && open.is_none();
        self.show(open, chrome, host);
        if goes_on {
            // What was taken stands on the map already, while it thinks of what comes next.
            return self.look_again(host);
        }
        // All of them in one view, or else the one in hand, and then each that is taken in hand.
        let free = chrome.beside_the_plan();
        // Where others come still there is no view of all yet.
        let more = self.more_come();
        self.apart = self.open.is_some() && (more || !host.look_over_planned(free, None));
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
        self.refresh(chrome, host, now_ms);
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
            return self.ask_anew(chrome, host);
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
                return self.refresh(chrome, host, now_ms);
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
        self.write_down(&open, &answer, what == PlanDo::TakeAll, chrome, host);
        // What nobody saw is the bot's own, and this was seen.
        self.taken = match &answer {
            Answer::Take(nth) | Answer::Changed(nth, _) => {
                open.now(*nth).map_or(Vec::new(), |one| one.orders.clone())
            }
            Answer::No => Vec::new(),
        };
        let session = Box::new(host.session().clone());
        self.send(Ask::Answer(session, open.proposal.id, answer));
    }

    /// Keeps what was offered and what was said to it. `all` where the month was left to the bot.
    fn write_down(
        &mut self,
        open: &Open,
        answer: &Answer,
        all: bool,
        chrome: &Chrome,
        host: &SessionHost,
    ) {
        let asks = chrome.options().asks.words();
        let line = whose::answered(host.session(), &open.proposal, asks, answer, all);
        self.written.push(line);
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
    fn refresh(&mut self, chrome: &mut Chrome, host: &mut SessionHost, now_ms: u64) {
        if let Some(view) = self.view(host) {
            chrome.renew_plan(view, now_ms);
        }
        self.draw_on_the_map(chrome, host);
    }

    fn draw_on_the_map(&mut self, chrome: &Chrome, host: &mut SessionHost) {
        self.drawn = chrome.planned();
        let all = self.open.as_ref().map_or(Vec::new(), |open| {
            let all = 0..open.proposal.choices.len();
            let plan = chrome.plan();
            let all = all.filter_map(|nth| {
                Some(Planned {
                    number: plan.map(|plan| plan.number(nth)),
                    ..on_the_map(open.now(nth)?, host.session())
                })
            });
            all.collect()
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
        // With one question for all of a month's money the first choice is everything that the bot
        // would do with it, and any other is done in its place.
        let of_the_month = open.proposal.title.starts_with(MONTHS_MONEY);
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
                waits: now.kind == Kind::Wait,
                lead: match (nth, now.kind) {
                    (_, Kind::Wait) => String::new(),
                    (0, _) if of_the_month && now.lines.len() > 1 => match borrowed(now, session) {
                        Some(sum) => format!("All of this, with {} borrowed:", money(sum)),
                        None => "All of this:".to_string(),
                    },
                    (1.., _) if of_the_month => {
                        "This alone: no more of this month's money is spent.".to_string()
                    }
                    // A loan by itself: what comes in, and what it takes each year.
                    _ if now.price < 0.0 && borrowed(now, session).is_some() => {
                        let yearly = now.a_year.map(|sum| money(-sum)).unwrap_or_default();
                        let now = money(-now.price);
                        format!("You get {now} now, and pay {yearly} of interest each year.")
                    }
                    _ => String::new(),
                },
                reckons,
                figures: figures(now),
                late: now.years_back.is_some_and(|years| years > left),
                late_why: match (now.years_back.filter(|years| *years > left), last) {
                    (Some(_), Some(last)) if left < LATE => {
                        format!("It is not paid back before {last}, when the game is decided.")
                    }
                    (Some(_), _) => "It takes long to be paid back.".to_string(),
                    (None, _) => String::new(),
                },
                before: figures(first).filter(|_| changed),
                medal: now.medal.clone().unwrap_or_default(),
                why: now.why.clone(),
                // It weighs no answer to the map, and has none of its own.
                of_the_bot: nth == 0 && !matches!(now.kind, Kind::Answer(_)),
                answers: matches!(now.kind, Kind::Answer(_)),
                train: now.train.as_ref().map(|train| {
                    let title = host.engine_title(&train.locomotive);
                    let (name, cars) = (train.locomotive.clone(), cars_of(train));
                    (name, title, cars, train.trains)
                }),
                building: now.industry.as_ref().map(|label| {
                    let model = host.model_of_works(label).unwrap_or_default();
                    [model, label.clone()]
                }),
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
            more: open.proposal.more,
            note: without_a_line(&open.proposal, session),
            options: options.collect(),
        })
    }
}

/// Says so where money could go into a line too, and none is among the choices.
fn without_a_line(proposal: &Proposal, session: &Session) -> String {
    let all = &proposal.choices;
    let could = all
        .iter()
        .any(|one| one.train.is_some() || one.industry.is_some());
    let lays = all
        .iter()
        .any(|one| !on_the_map(one, session).lines.is_empty());
    match could && !lays && !proposal.more {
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

/// What a choice borrows.
fn borrowed(choice: &Choice, session: &Session) -> Option<f64> {
    let bond = |one: &&SessionOrder| matches!(one, SessionOrder::Deal(Deal::IssueBond));
    let many = choice.orders.iter().filter(bond).count();
    let sum = session
        .quote(Deal::IssueBond)
        .ok()
        .map(|bond| bond.sum as f64);
    sum.map(|sum| sum * many as f64).filter(|_| many > 0)
}

/// What a choice would build, by its own orders.
fn on_the_map(choice: &Choice, session: &Session) -> Planned {
    let mut planned = Planned::default();
    for order in &choice.orders {
        match order {
            SessionOrder::LayTrack { path, .. } | SessionOrder::BuildTrackPath(path) => {
                planned.lines.push(path.points.clone());
            }
            SessionOrder::BuildTracksideStation { at, .. }
            | SessionOrder::BuildStationOnTrack { at, .. } => planned.stations.push(*at),
            SessionOrder::BuyIndustry { works } => {
                let bought = session.industry(*works);
                planned.buildings.extend(bought.map(|one| one.at));
            }
            SessionOrder::BuildIndustry { at, .. } => planned.buildings.push(*at),
            _ => {}
        }
    }
    if planned.buildings.is_empty() {
        planned.buildings.extend(choice.place);
    }
    if let (true, Some(ends)) = (planned.lines.is_empty(), &choice.ends) {
        planned.lines.push(ends.iter().map(|(_, at)| *at).collect());
    }
    planned
}
