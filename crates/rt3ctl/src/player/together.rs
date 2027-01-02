//! The bot and a person play one company together (#776): the bot proposes, the person takes,
//! changes or refuses, gives orders of their own, and lets it go on.
//!
//! The month is a list of steps (`month.rs`). Before a step the bot does it by itself on a copy
//! of all it knows. What that ordered is the first choice, and where nothing was ordered nothing
//! is asked. Who takes the first choice gets that very copy, so that a game in which every first
//! choice is taken is the bot's own game, order for order.
//!
//! Beside it stand choices of another kind, each tried on a copy too: what the game would refuse
//! is not shown. All forecasts are the bot's own.

use std::collections::{BTreeMap, BTreeSet};

use engine::money::Deal;
use engine::session::{Asked, Outcome, Session, SessionOrder, StationSize};
use engine::track::WorldPoint;

use super::choices::Weighed;
use super::month::{Month, Step};
use super::shunned::{self, Shunned, Shuns};
use super::stops::Stop;
use super::{mirrored, Plan, Player, Style, SUSPENSION_YEAR};
use crate::goal::{goal_to_play, What};

/// So long what was refused is not proposed again, in months; and so long where a medal hangs on it
/// or it is a loan, which another day may want: *declared*.
const A_YEAR: u32 = 12;
const A_QUARTER: u32 = 3;
/// What brings more, or costs less, is another choice only from so much on: *declared*.
const MORE: f64 = 1.15;
const LESS: f64 = 0.7;
/// Besides waiting so many choices are shown.
const MOST_CHOICES: usize = 4;
/// What was left to wait so many times in a row rests for so many months, unless its price or what it
/// brings is another by more than so much: *declared*.
const WAITS: u32 = 2;
const RESTS: u32 = 6;
const ANOTHER: f64 = 0.2;
/// What costs more than this part of the cash there is, is a large thing: *declared*.
const LARGE: f64 = 0.25;
/// So many of a kind are tried on a copy before it is given up.
const TRIES: usize = 3;
/// The most trains that one answer buys, and the most other ends that are named for a train.
pub(super) const TRAINS_AT_ONCE: usize = 4;
pub(super) const OTHER_ENDS: usize = 8;

/// What a proposal is about, for who decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Area {
    /// New lines, each with its first train, stations at industry, second tracks and wires.
    Lines,
    /// Further trains on lines that stand, and what becomes of the trains there are.
    Trains,
    /// Towers and sheds, and idle track that is taken down.
    Service,
    Industry,
    Money,
    /// Other companies.
    Companies,
    /// What the medal asks for beyond money, rights, and what the map offers.
    Goal,
    /// What the map asks.
    MapQuestion,
}

impl Area {
    pub const ALL: [Area; 8] = [
        Area::Lines,
        Area::Trains,
        Area::Service,
        Area::Industry,
        Area::Money,
        Area::Companies,
        Area::Goal,
        Area::MapQuestion,
    ];

    /// The area of an order, whatever it is given for.
    pub(super) fn of(order: &SessionOrder) -> Option<Area> {
        Some(match order {
            SessionOrder::BuildTrackPath(_)
            | SessionOrder::LayTrack { .. }
            | SessionOrder::DoubleTrack { .. }
            | SessionOrder::Electrify { .. }
            | SessionOrder::BuildStation { .. }
            | SessionOrder::BuildTracksideStation { .. }
            | SessionOrder::BuildStationOnTrack { .. }
            | SessionOrder::EnlargeStation { .. }
            | SessionOrder::TakeDownBuilding { .. } => Area::Lines,
            SessionOrder::BuyTrain { .. }
            | SessionOrder::AssignSchedule { .. }
            | SessionOrder::RetireTrain { .. }
            | SessionOrder::ReplaceLocomotive { .. }
            | SessionOrder::ChooseCargo { .. }
            | SessionOrder::SetPriority { .. } => Area::Trains,
            SessionOrder::BuildService { .. }
            | SessionOrder::TakeDownTrack { .. }
            | SessionOrder::TakeDownStation { .. }
            | SessionOrder::TakeDownService { .. } => Area::Service,
            SessionOrder::BuyIndustry { .. }
            | SessionOrder::BuildIndustry { .. }
            | SessionOrder::SellIndustry { .. }
            | SessionOrder::UpgradeIndustry { .. } => Area::Industry,
            SessionOrder::BuyAccess { .. } => Area::Goal,
            SessionOrder::Deal(
                Deal::OfferMerger { .. }
                | Deal::BuySharesOf { .. }
                | Deal::SellSharesOf { .. }
                | Deal::BuyRailway { .. }
                | Deal::TakeOver { .. },
            ) => Area::Companies,
            SessionOrder::Deal(_) => Area::Money,
            _ => return None,
        })
    }

    pub(super) fn word(self) -> &'static str {
        match self {
            Area::Lines => "lines",
            Area::Trains => "trains",
            Area::Service => "service",
            Area::Industry => "industry",
            Area::Money => "money",
            Area::Companies => "companies",
            Area::Goal => "goal",
            Area::MapQuestion => "map",
        }
    }

    pub(super) fn of_word(word: &str) -> Option<Area> {
        Area::ALL.into_iter().find(|one| one.word() == word)
    }
}

/// Who decides in an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// The bot, without a word.
    Bot,
    /// The bot proposes, and the player answers.
    Ask,
    /// The player alone: the bot does nothing there. A question of the map is asked all the same.
    Me,
}

/// How much is asked, over all areas that are asked about at all. What is not asked the bot does by
/// itself, and says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Asks {
    /// The large things: a new line, the first industry, one that is built or sold, rights, another
    /// company, a loan, going bankrupt, what the map asks, and what costs more than a quarter of the
    /// cash there is, other industries among it. Where the
    /// month's money goes is one question.
    #[default]
    LargeThings,
    Everything,
    /// What the medal asks for beyond money and what the map asks; and the large things while the
    /// company has no cash left.
    TheMedal,
}

impl Asks {
    pub(super) const ALL: [(Asks, &'static str); 3] = [
        (Asks::LargeThings, "large"),
        (Asks::Everything, "everything"),
        (Asks::TheMedal, "medal"),
    ];
}

/// Which proposal an answer is for. A place is never used twice in a month, so that an answer
/// cannot land on another question.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id {
    pub month: u32,
    pub place: u32,
    pub about: String,
}

/// Something to decide.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub id: Id,
    pub area: Area,
    pub title: String,
    /// The first is what the bot would do by itself, and the second is to wait, but where the map
    /// asks. Others come after them, and none changes its place.
    pub choices: Vec<Choice>,
    /// Others may come still: [`Together::more`] looks for the next.
    pub more: bool,
    /// The year and the month, 1 for January, from which on it may be proposed again after a No.
    /// `None` where No is no answer: to a question of the map.
    pub no_until: Option<(i32, u32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// What the bot would do by itself.
    Own,
    MostProfit,
    Cheapest,
    ForTheMedal,
    /// The next best for its price, where nothing of the others is to be had.
    NextBest,
    /// The best new line, and the best industry, where nothing of the others is one: also where the
    /// bot would not think it worth its price.
    ALine,
    AnIndustry,
    /// Nothing now. It may be proposed again next month.
    Wait,
    /// An answer to a question of the map, 1 for its first. None of them is the bot's proposal: it
    /// weighs none. Alone it gives the first.
    Answer(usize),
}

/// A train as it would be bought.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainOf {
    pub locomotive: String,
    pub cars: usize,
    /// What it should carry, the dearest first.
    pub carries: Vec<String>,
    /// How many of them.
    pub trains: usize,
}

/// One of several things that can be done.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub kind: Kind,
    /// A few words for a row of a list: *Lyon - Marseille*.
    pub name: String,
    pub words: String,
    /// The same where it is several things: a line for each, such as what becomes of each train.
    pub lines: Vec<String>,
    /// One sentence or two.
    pub why: String,
    /// What it takes from the company's cash today. A loan that goes with it is not taken off. For an offer for another company what that costs
    /// if it is taken.
    pub price: f64,
    /// What it should bring in a year, by the bot's forecast: **after** all that running it costs
    /// (fuel, the upkeep of trains, track and stations, an industry's own costs), and **before**
    /// interest, dividends and what the locomotive loses in worth. So it is on one scale for
    /// every kind but a loan, where it is the interest, and less than nothing. For a line or a train it is the mean of ten years, for what lies there is
    /// fetched once and prices come together; for an industry it is what it earned of late.
    pub a_year: Option<f64>,
    /// The price by that.
    pub years_back: Option<f64>,
    /// What it does for the medal.
    pub medal: Option<String>,
    pub train: Option<TrainOf>,
    /// The two places that a line or a train joins, and the place of anything else.
    pub ends: Option<[(String, WorldPoint); 2]>,
    pub place: Option<WorldPoint>,
    /// What kind of industry it is about: *Steel Mill*.
    pub industry: Option<String>,
    /// As they were given on a copy, without what was taken back again.
    pub orders: Vec<SessionOrder>,
    /// Every single change that can be asked for.
    pub nudges: Vec<Nudge>,
}

/// A change of a choice.
#[derive(Debug, Clone, PartialEq)]
pub enum Nudge {
    Locomotive(String),
    Cars(usize),
    /// This alone is what the train takes; `None` for what gains most.
    Cargo(Option<String>),
    /// How many trains.
    Trains(usize),
    /// The size of the stations that are built for it.
    Stations(StationSize),
    SecondTrack(bool),
    /// The two places, by their names.
    Ends([String; 2]),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Take(usize),
    Changed(usize, Vec<Nudge>),
    /// None of these, and none of them again until [`Proposal::no_until`].
    No,
}

/// Why an answer or a change was not taken. Nothing was changed by it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// That question is not open any more.
    Gone,
    NoSuchChoice,
    /// It cannot be had like that, and why.
    CannotBe(String),
}

/// What is to be done until the player is asked again.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Turn {
    /// For the game, in this order. What the bot built to look and took back is among them.
    pub orders: Vec<SessionOrder>,
    /// What the bot did by itself, in the areas where nobody is asked: a line for each.
    pub did: Vec<String>,
    /// What it has to say and is no deed, such as that it saves for the medal.
    pub says: Vec<String>,
    /// What is asked now.
    pub proposal: Option<Proposal>,
    /// The bot has not thought to the end of this month yet: after an answer its orders come at
    /// once, and [`Together::go_on`] on the same day brings what comes next. Where this is not so
    /// and nothing is asked, the clock can run.
    pub goes_on: bool,
}

/// What a bot knows of the person beside it. Empty for one that plays alone.
#[derive(Debug, Clone, Default)]
pub(super) struct Beside {
    /// The trains that the person looks after.
    pub trains: BTreeSet<usize>,
    /// What they do alone, and the bot never.
    pub mine: BTreeSet<Area>,
    /// It builds to look, or buys the train that a new line comes with.
    pub looks: bool,
    pub comes_with: bool,
    /// What they do not want.
    pub refused: Shuns,
    /// The answers they gave to questions of the map, and those that were answered without them.
    pub said: BTreeMap<usize, usize>,
    pub asked: Vec<Question>,
    /// What the line that is reckoned or built now has to be like.
    pub wish: Option<Wish>,
    /// What was done last.
    pub did: Option<Deed>,
    /// What was offered for another company, and what it costs if it is taken.
    pub offered: Option<(String, f64)>,
}

/// What the map asks.
#[derive(Debug, Clone)]
pub(super) struct Question {
    event: usize,
    title: String,
    answers: Vec<String>,
}

impl Question {
    pub fn of(asked: Asked) -> Question {
        let words = |text: &Vec<u8>| {
            let letters: String = text.iter().map(|one| char::from(*one)).collect();
            letters.trim().to_string()
        };
        let answers = asked.event.answers.iter().take(asked.answers);
        Question {
            event: asked.event.id,
            title: words(&asked.event.text),
            answers: answers.map(words).collect(),
        }
    }
}

/// How a line or a train was changed from what the bot would do.
#[derive(Debug, Clone, Default)]
pub(super) struct Wish {
    pub locomotive: Option<String>,
    pub cars: Option<usize>,
    pub cargo: Option<String>,
    pub more_trains: usize,
    pub size: Option<StationSize>,
    pub second: bool,
}

/// What a deed is about: its sort, and the two places or the industry.
type Matter = (u8, [usize; 2]);

/// Something that can be put in the bot's place.
#[derive(Debug, Clone)]
pub(super) enum Deed {
    Line(Plan, Wish),
    Stop(Stop),
    Works(usize),
}

impl Deed {
    pub fn line(plan: Plan, cargo: Option<String>) -> Deed {
        let wish = Wish {
            cargo,
            ..Wish::default()
        };
        Deed::Line(plan, wish)
    }

    fn area(&self) -> Area {
        match self {
            Deed::Line(plan, _) if plan.joined => Area::Trains,
            Deed::Line(..) | Deed::Stop(_) => Area::Lines,
            Deed::Works(_) => Area::Industry,
        }
    }

    /// Two of the same kind are the same where this is.
    fn what(&self) -> Matter {
        match self {
            Deed::Line(plan, _) => {
                let [a, b] = plan.ends;
                (0, [a.min(b), a.max(b)])
            }
            Deed::Stop(stop) => (1, [stop.works, 0]),
            Deed::Works(works) => (2, [*works, 0]),
        }
    }
}

/// A step as the bot or the player would have it, with all that is known after it.
struct Tried {
    bot: Player,
    month: Month,
    next: Option<Step>,
    orders: Vec<SessionOrder>,
}

/// Where something is tried from: the bot as it stands before a step.
#[derive(Clone, Copy)]
struct Scene<'a> {
    bot: &'a Player,
    month: &'a Month,
    step: Step,
}

/// The same, kept.
struct Moment {
    bot: Player,
    month: Month,
    step: Step,
}

impl Moment {
    fn scene(&self) -> Scene<'_> {
        Scene {
            bot: &self.bot,
            month: &self.month,
            step: self.step,
        }
    }
}

/// Where a month's money goes, all steps of it, as the bot does them.
struct Pot {
    own: Tried,
    /// What was done in each step that ordered something.
    parts: Vec<Choice>,
    deeds: Vec<Deed>,
    /// The weightiest of them, by its place among the parts, and how all stood before it.
    main: Option<(usize, Deed, Moment)>,
}

/// Another choice beside the first.
type Other = (Kind, Deed, Choice);

/// The kinds of other choices, in the order in which they are looked for.
const OTHERS: [Kind; 6] = [
    Kind::ForTheMedal,
    Kind::MostProfit,
    Kind::ALine,
    Kind::AnIndustry,
    Kind::Cheapest,
    Kind::NextBest,
];

/// The search for other choices, as far as it has come.
struct Rest {
    /// The place in [`OTHERS`] of the kind that is next.
    next: usize,
    /// What the bot itself would do, and the figures of the weightiest of it.
    own: Vec<Deed>,
    first: Choice,
    /// All that is worth it, once that was weighed.
    weighed: Option<Vec<Weighed>>,
    /// What is there already, and what could not be had, whatever kind it was tried for.
    known: BTreeSet<Matter>,
}

/// What is asked now.
pub(super) struct Open {
    pub(super) proposal: Proposal,
    /// For each choice what would be done; `None` for the first, and for waiting.
    deeds: Vec<Option<Deed>>,
    /// The step as the bot would do it. `None` for a question of the map that is open already.
    own: Option<Tried>,
    /// What is still to be looked for.
    rest: Option<Rest>,
    /// It is about where the month's money goes: what the first choice does, and what of it can be
    /// changed.
    pot: Option<Pot>,
    /// It is a question of the map.
    event: Option<usize>,
    /// What was taken before the map's question came up, and what that was an answer to.
    then: Option<(Box<Open>, Answer)>,
}

/// Something that was left to wait, as it stood then.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Waited {
    pub times: u32,
    pub until: u32,
    pub price: f64,
    pub a_year: f64,
}

/// The bot beside a person. It belongs to the thread that made it.
pub struct Together {
    pub(super) bot: Player,
    pub(super) month: Month,
    /// What comes next this month; `None` when its work is done.
    pub(super) step: Option<Step>,
    pub(super) open: Option<Open>,
    pub(super) who: BTreeMap<Area, Who>,
    pub(super) asks: Asks,
    /// What was refused, and until which month; and steps that were.
    pub(super) no: Vec<(Shunned, u32)>,
    pub(super) no_steps: BTreeMap<Step, u32>,
    /// How many questions there were this month.
    pub(super) asked: u32,
    /// How many orders of the bot's session the game has.
    pub(super) given: usize,
    /// The tick at which the month turns, and the year it is in until then.
    pub(super) turns_at: u64,
    pub(super) year: i32,
    /// The railway is not the bot's alone.
    pub(super) handed: bool,
    pub(super) begun: bool,
    /// It read the accounts on the last day of this month.
    pub(super) learned: bool,
    /// What was left to wait.
    pub(super) waited: BTreeMap<String, Waited>,
    /// The month in which it said last that it saves for the medal; none while it does not.
    pub(super) saves: Option<u32>,
    /// What it has to say besides, since it told last.
    pub(super) says: Vec<String>,
    /// What it did without a word since it told last.
    pub(super) did: Vec<String>,
}

impl Together {
    /// Begins on any day of a game. The trains that are there are the bot's to look after, as in a
    /// game that is handed over, until [`Together::mine`] says otherwise; those that the player buys
    /// or sends from then on are the player's.
    pub fn begin(game: &Session) -> Result<Together, &'static str> {
        if let Some(why) = super::why_not(game) {
            return Err(why);
        }
        let session = game.clone();
        let handed = !session.orders().is_empty() || session.tick() > 0;
        let whole = u64::from(session.rules().ticks_per_month);
        let month = match handed {
            true => mirrored::to_the_month(&session),
            false => whole,
        };
        let (given, turns_at) = (session.orders().len(), session.tick() + month);
        let bot = Player::in_use(session, Style::default());
        Ok(Together {
            year: bot.year(),
            given,
            turns_at,
            handed,
            ..Together::of(bot)
        })
    }

    /// One with nothing known.
    pub(super) fn of(bot: Player) -> Together {
        let mut who: BTreeMap<Area, Who> = Area::ALL.map(|area| (area, Who::Ask)).into();
        who.insert(Area::Service, Who::Bot);
        Together {
            bot,
            month: Month::default(),
            step: Some(Step::Start),
            open: None,
            who,
            asks: Asks::default(),
            no: Vec::new(),
            no_steps: BTreeMap::new(),
            asked: 0,
            given: 0,
            turns_at: 0,
            year: 0,
            handed: false,
            begun: false,
            learned: false,
            waited: BTreeMap::new(),
            saves: None,
            says: Vec::new(),
            did: Vec::new(),
        }
    }

    /// How many questions are open: one, or the map's and the one that it came up in.
    pub(super) fn open_questions(&self) -> u32 {
        self.open.as_ref().map_or(0, |open| {
            let waits = open
                .then
                .as_ref()
                .is_some_and(|(step, _)| step.proposal.id.place > 0);
            1 + u32::from(waits)
        })
    }

    /// Who decides in an area from the next question on.
    pub fn who(&mut self, area: Area, who: Who) {
        self.who.insert(area, who);
        self.tell_whose();
        // What is asked now was weighed without that.
        self.open = None;
    }

    /// Lets the bot know what the player does alone.
    pub(super) fn tell_whose(&mut self) {
        let mine = self.who.iter().filter(|(_, who)| **who == Who::Me);
        // A question of the map has to be answered.
        let mine = mine.filter(|(area, _)| **area != Area::MapQuestion);
        self.bot.beside.mine = mine.map(|(area, _)| *area).collect();
    }

    /// How much is asked from the next question on, in the areas where [`Who::Ask`] stands.
    pub fn asks(&mut self, asks: Asks) {
        self.asks = asks;
        // What is asked now may be none any more, or a part of another.
        self.open = None;
    }

    /// Says whether the player looks after a train, or the bot.
    pub fn mine(&mut self, train: usize, mine: bool) {
        if mine {
            self.bot.beside.trains.insert(train);
            self.bot.services.retain(|one| one.train != train);
        } else if self.bot.beside.trains.remove(&train) {
            self.bot.take_over_trains();
        }
        // What is asked now was weighed without that.
        self.open = None;
    }

    /// Goes on from where the game is now, to the next question or to the end of the month's work.
    /// It is to be called on the first day of each month, when the map asks something, and after
    /// orders that the player gave.
    pub fn go_on(&mut self, game: &Session) -> Turn {
        self.follow(game);
        self.think()
    }

    /// The state of the bot's own copy, which is that of the game once all of a turn's orders are in.
    pub fn digest(&self) -> [u8; 32] {
        self.bot.session.state_digest()
    }

    /// What a change would make of a choice. It decides nothing.
    pub fn nudge(&self, id: &Id, choice: usize, nudges: &[Nudge]) -> Result<Choice, Refused> {
        let open = self.open_for(id)?;
        let kind = open.proposal.choices.get(choice);
        let kind = kind.ok_or(Refused::NoSuchChoice)?.kind;
        let scene = self.scene_of(open, choice);
        let deed = changed(scene, open, choice, nudges)?;
        let tried = try_deed(scene, &deed).map_err(Refused::CannotBe)?;
        let changed = describe_deed(scene, kind, &tried);
        Ok(match open.pot.as_ref().filter(|_| choice == 0) {
            Some(pot) => {
                let before = pot.main.as_ref().map_or(0, |one| one.0);
                let mut parts = pot.parts[..before].to_vec();
                parts.push(changed);
                all_in_one(&parts, before)
            }
            None => changed,
        })
    }

    /// Looks for one more choice of the question that is open, and gives the question again with it.
    /// What is there already stays as it is, in its place. Nobody needs to wait for it to answer.
    pub fn more(&mut self, id: &Id) -> Result<Proposal, Refused> {
        self.open_for(id)?;
        let mut open = self.open.take().expect("it was there");
        if let Some(mut rest) = open.rest.take() {
            let scene = match open.pot.is_some() {
                true => self.scene(Step::Grow(0)),
                false => self.scene(self.step.expect("a question is of a step")),
            };
            if let Some((_, deed, choice)) = rest.find(scene, &open) {
                open.proposal.choices.push(choice);
                open.deeds.push(Some(deed));
            }
            if rest.next < OTHERS.len() {
                open.rest = Some(rest);
            }
        }
        open.proposal.more = open.rest.is_some();
        let proposal = open.proposal.clone();
        self.open = Some(open);
        Ok(proposal)
    }

    /// The question that is open with all of its choices.
    pub fn whole(&mut self, mut proposal: Proposal) -> Proposal {
        while proposal.more {
            match self.more(&proposal.id) {
                Ok(next) => proposal = next,
                Err(_) => proposal.more = false,
            }
        }
        proposal
    }

    /// Answers the question that is open. What was taken comes at once; for the next question
    /// [`Together::go_on`] is called on the same day, where [`Turn::goes_on`] says so. Who lets the
    /// clock run instead does without the rest of this month.
    pub fn answer(&mut self, game: &Session, id: &Id, answer: Answer) -> Result<Turn, Refused> {
        self.open_for(id)?;
        self.follow(game);
        // Orders that were given meanwhile put another question in its place.
        let open = self.open.take_if(|open| open.proposal.id == *id);
        let Some(open) = open else {
            return Err(Refused::Gone);
        };
        if let Err((open, why)) = self.decide(open, answer) {
            self.open = Some(*open);
            return Err(why);
        }
        if self.open.is_none() {
            // Where the month turned and the map asked at once, it begins only now.
            self.run_to(self.bot.session.tick());
        }
        Ok(self.turn())
    }

    fn open_for(&self, id: &Id) -> Result<&Open, Refused> {
        let open = self.open.as_ref().filter(|open| open.proposal.id == *id);
        open.ok_or(Refused::Gone)
    }

    // ---- following the game ------------------------------------------------

    /// Brings the bot's own game to where the game is, by its log of orders, and learns on the way
    /// what the bot learns as months go by.
    fn follow(&mut self, game: &Session) {
        let log = game.orders();
        let known = self.bot.session.orders();
        if log.len() < known.len() || log[..known.len()] != *known {
            // The game did not go on from there: it is as it is, whoever made it so.
            self.bot.session = game.clone();
            self.found_something();
        } else {
            let mut own = false;
            for one in &log[known.len()..] {
                self.run_to(one.at_tick);
                let before: Vec<usize> = self.bot.session.trains().iter().map(|t| t.id).collect();
                if self.bot.session.apply(one.order.clone()).is_err() {
                    self.bot.session = game.clone();
                    own = true;
                    break;
                }
                match one.order {
                    SessionOrder::AnswerChoice { .. } => continue,
                    SessionOrder::BuyTrain { .. } => {
                        let trains = self.bot.session.trains();
                        let new = trains.iter().map(|train| train.id);
                        let new = new.filter(|train| !before.contains(train));
                        self.bot.beside.trains.extend(new);
                    }
                    SessionOrder::AssignSchedule { train, .. } => {
                        self.bot.beside.trains.insert(train);
                    }
                    _ => {}
                }
                own = true;
            }
            if own {
                self.found_something();
            }
        }
        self.run_to(game.tick());
        self.given = self.bot.session.orders().len();
        if self.bot.session.asked().is_some()
            && !matches!(&self.open, Some(open) if open.event.is_some() && open.then.is_none())
        {
            self.open = None;
        }
    }

    /// The player did something: what is theirs is left to them, and what was weighed before is
    /// weighed anew.
    fn found_something(&mut self) {
        self.open = None;
        self.handed = true;
        let bot = &mut self.bot;
        let trains: BTreeSet<usize> = bot.session.trains().iter().map(|one| one.id).collect();
        bot.beside.trains.retain(|one| trains.contains(one));
        let theirs = std::mem::take(&mut bot.beside.trains);
        bot.services
            .retain(|one| trains.contains(&one.train) && !theirs.contains(&one.train));
        bot.beside.trains = theirs;
        if self.begun {
            bot.forget_lost_stations();
            bot.know_its_stations();
            bot.know_its_land();
            bot.wires.borrow_mut().clear();
        }
    }

    /// Lets the bot's own game run to a tick. As when it plays alone it reads its accounts at the
    /// last tick of a month and at the first of the next.
    fn run_to(&mut self, tick: u64) {
        let whole = u64::from(self.bot.session.rules().ticks_per_month);
        loop {
            for end in [self.turns_at - 1, self.turns_at] {
                self.step_to(tick.min(end));
                let session = &self.bot.session;
                // Nothing is read on a day on which the map waits for an answer.
                if session.asked().is_some() || session.tick() < end {
                    return;
                }
                if !self.learned {
                    self.learned = true;
                    self.bot.read_accounts();
                    self.bot.learn();
                }
            }
            self.turns_at += whole;
            self.learned = false;
            self.bot.read_accounts();
            self.bot.read_receipts();
            self.begin_month();
        }
    }

    fn step_to(&mut self, tick: u64) {
        let session = &mut self.bot.session;
        let left = tick.saturating_sub(session.tick());
        if left > 0 {
            session.step_ticks(left);
        }
    }

    fn begin_month(&mut self) {
        self.open = None;
        self.asked = 0;
        self.bot.beside.said.clear();
        let now = self.bot.month();
        self.no.retain(|(_, until)| *until > now);
        self.no_steps.retain(|_, until| *until > now);
        let all = self.no.iter().map(|(one, _)| one.clone());
        self.bot.beside.refused = Shuns(all.collect());
        self.step = Some(Step::Turn);
    }

    /// Whether the game is over for the bot.
    fn over(&self) -> bool {
        let session = &self.bot.session;
        session.finished()
            || session.outcome() != Outcome::Pending
            || session.company_lost().is_some()
    }

    // ---- thinking ----------------------------------------------------------

    /// Goes on from step to step until something has to be asked.
    fn think(&mut self) -> Turn {
        while self.open.is_none() {
            if self.ask_what_is_open() {
                break;
            }
            // The day's reading waited for the answer.
            self.run_to(self.bot.session.tick());
            let Some(step) = self.step else {
                break;
            };
            // Once a month it looks whether the game is over, as when it plays alone.
            if self.over() && matches!(step, Step::Handed | Step::Engines) {
                self.step = None;
                break;
            }
            self.work_on(step);
        }
        self.turn()
    }

    /// What was ordered since the last time, and what is asked.
    fn turn(&mut self) -> Turn {
        let orders = self.bot.session.orders();
        let orders = orders[self.given..].iter().map(|one| one.order.clone());
        let orders: Vec<SessionOrder> = orders.collect();
        self.given += orders.len();
        Turn {
            orders,
            did: std::mem::take(&mut self.did),
            says: std::mem::take(&mut self.says),
            proposal: self.open.as_ref().map(|open| open.proposal.clone()),
            goes_on: self.open.is_none()
                && (self.step.is_some() || self.bot.session.asked().is_some()),
        }
    }

    fn work_on(&mut self, step: Step) {
        match step {
            Step::Start => {
                self.begun = true;
                self.bot.start(self.handed);
            }
            Step::Turn => {
                let year = std::mem::replace(&mut self.year, self.bot.year());
                if self.bot.year() == SUSPENSION_YEAR as i32 && year < self.bot.year() {
                    self.bot.look_at_the_sea();
                }
                self.bot.look_again(year);
            }
            _ => {}
        }
        if matches!(step, Step::Start | Step::Turn) {
            let first = match self.handed {
                true => Step::Handed,
                false => Step::Engines,
            };
            self.month = Month::default();
            self.step = Some(first);
            return;
        }
        if step == Step::Close {
            self.tell_of_saving();
        }
        let Some(area) = step.area(&self.month) else {
            self.step = self.bot.take_step(step, &mut self.month);
            return;
        };
        let who = |area: Area| self.who[&area];
        // What the bot does without a word is no part of a question.
        let in_one = [Area::Money, Area::Lines, Area::Trains, Area::Industry];
        let in_one = in_one.iter().all(|area| who(*area) != Who::Bot);
        if step == Step::Borrow && self.asks != Asks::Everything && in_one {
            let pot = self.try_pot();
            let lines: Vec<Choice> = pot.parts.clone();
            let main = pot.main.as_ref().map_or(0, |one| one.0);
            let asked = !lines.is_empty() && self.is_asked(area, &all_in_one(&lines, main));
            match asked {
                true => self.ask_of_the_money(pot),
                false => self.do_it(step, area, pot.own, lines),
            }
            return;
        }
        let refused = self.no_steps.contains_key(&step);
        // Money is put into lines, trains or industry: the one may be the bot's where the other is not.
        let passed = who(area) == Who::Me && !matches!(step, Step::Grow(_));
        if passed || refused {
            self.step = self.bot.pass_over(step, &mut self.month, false);
            return;
        }
        let scene = self.scene(step);
        let own = try_step(scene);
        let area = match (&own.bot.beside.did, step) {
            (Some(deed), Step::Grow(_)) => deed.area(),
            _ => area,
        };
        let first = (!own.orders.is_empty()).then(|| describe(scene, &own));
        let asked =
            who(area) == Who::Ask && first.as_ref().is_some_and(|one| self.is_asked(area, one));
        match asked {
            true => self.ask(step, area, own),
            false => self.do_it(step, area, own, first.into_iter().collect()),
        }
    }

    /// Whether something that the bot would do is asked, by how much is.
    fn is_asked(&self, area: Area, what: &Choice) -> bool {
        let cash = self.bot.cash();
        let large = || {
            let dear = what.price > LARGE * cash.max(0.0) && what.price > 0.0;
            dear || what.orders.iter().any(is_large) || self.is_its_first_industry(what)
        };
        match self.asks {
            Asks::Everything => true,
            Asks::LargeThings => large(),
            Asks::TheMedal => area == Area::Goal || (cash < 0.0 && large()),
        }
    }

    /// An industry is a large thing by its price, and the company's first whatever it costs.
    fn is_its_first_industry(&self, what: &Choice) -> bool {
        let buys = |one: &SessionOrder| matches!(one, SessionOrder::BuyIndustry { .. });
        let has = || (self.bot.session.industries().iter()).any(|one| one.owned.is_some());
        what.orders.iter().any(buys) && !has()
    }

    /// Does what the bot would do without asking, unless the map asks something because of it.
    fn do_it(&mut self, step: Step, area: Area, own: Tried, told: Vec<Choice>) {
        self.did.extend(told.iter().map(|one| one.words.clone()));
        // Nobody has said what is to be answered.
        let event = own.bot.beside.asked.first().cloned();
        let Some(event) = event.filter(|_| self.who[&Area::MapQuestion] != Who::Bot) else {
            self.take(own);
            return;
        };
        let id = Id {
            month: 0,
            place: 0,
            about: String::new(),
        };
        let first = Choice {
            kind: Kind::Own,
            ..wait()
        };
        let proposal = Proposal {
            id,
            area,
            title: step.title().to_string(),
            choices: vec![told.into_iter().next().unwrap_or(first)],
            more: false,
            no_until: None,
        };
        let open = Open {
            proposal,
            deeds: vec![None],
            own: Some(own),
            rest: None,
            pot: None,
            event: None,
            then: None,
        };
        self.ask_the_map(event, Some((Box::new(open), Answer::Take(0))));
    }

    fn scene(&self, step: Step) -> Scene<'_> {
        Scene {
            bot: &self.bot,
            month: &self.month,
            step,
        }
    }

    /// Where a choice is tried from. What is done in place of a month's money is done in place of
    /// the first growing, without the bot's loan; only what the bot itself would do most of all is
    /// changed where it stands.
    fn scene_of<'a>(&'a self, open: &'a Open, choice: usize) -> Scene<'a> {
        let main = open.pot.as_ref().map(|pot| pot.main.as_ref());
        match main {
            None => self.scene(self.step.expect("a question is of a step")),
            Some(Some((_, _, moment))) if choice == 0 => moment.scene(),
            Some(_) => self.scene(Step::Grow(0)),
        }
    }

    /// All that the bot would do with the month's money, on a copy.
    fn try_pot(&self) -> Pot {
        let mut bot = self.bot.clone();
        bot.beside.asked.clear();
        let mut pot = Pot {
            own: Tried {
                bot,
                month: self.month.clone(),
                next: Some(Step::Borrow),
                orders: Vec::new(),
            },
            parts: Vec::new(),
            deeds: Vec::new(),
            main: None,
        };
        while let Some(step) = pot.own.next.filter(|step| step.takes_money()) {
            let mine = step
                .area(&pot.own.month)
                .is_some_and(|area| self.who[&area] == Who::Me);
            if self.no_steps.contains_key(&step) || (mine && !matches!(step, Step::Grow(_))) {
                let Tried { bot, month, .. } = &mut pot.own;
                pot.own.next = bot.pass_over(step, month, false);
                continue;
            }
            let asked = pot.own.bot.beside.asked.clone();
            let before = Moment {
                bot: pot.own.bot.clone(),
                month: pot.own.month.clone(),
                step,
            };
            let mut tried = try_step(before.scene());
            if !tried.orders.is_empty() {
                let part = describe(before.scene(), &tried);
                let did = tried.bot.beside.did.clone().filter(|_| step.has_choices());
                if let Some(deed) = did {
                    let weight = |deed: &Deed| match deed {
                        Deed::Line(plan, _) if !plan.joined => 3,
                        Deed::Works(_) => 2,
                        Deed::Stop(_) => 1,
                        Deed::Line(..) => 0,
                    };
                    let known = pot.main.as_ref().map(|one| weight(&one.1));
                    if known.is_none_or(|known| weight(&deed) > known) {
                        pot.main = Some((pot.parts.len(), deed.clone(), before));
                    }
                    pot.deeds.push(deed);
                }
                pot.parts.push(part);
            }
            // What the map asked in an earlier step is not forgotten.
            let now = std::mem::replace(&mut tried.bot.beside.asked, asked);
            tried.bot.beside.asked.extend(now);
            pot.own.orders.append(&mut tried.orders);
            tried.orders = std::mem::take(&mut pot.own.orders);
            pot.own = tried;
        }
        // A loan is told with what is done then, and not with what it was reckoned by: with the money
        // there something else can be the best.
        let done = pot.main.as_ref().map(|one| pot.parts[one.0].clone());
        for part in &mut pot.parts {
            if part.orders.iter().any(is_a_loan) && !part.lines.is_empty() {
                tell_loan(part, done.as_ref());
                if done.is_none() {
                    part.why += &self.put_by(0.0);
                }
            }
        }
        let loan = |one: &Choice| one.orders.iter().any(is_a_loan);
        if let (true, Some(main)) = (pot.parts.iter().any(loan), &pot.main) {
            let price = pot.parts.iter().filter(|one| !loan(one));
            let price = price.map(|one| one.price).sum();
            pot.parts[main.0].why += &self.put_by(price);
        }
        pot
    }

    /// Lets the month's money be.
    fn pass_over_the_pot(&mut self) {
        while let Some(step) = self.step.filter(|step| step.takes_money()) {
            self.step = self.bot.pass_over(step, &mut self.month, false);
        }
    }

    /// Why it borrows for something that the cash would pay for.
    fn put_by(&self, price: f64) -> String {
        let cash = self.bot.cash();
        if cash <= price.max(0.0) {
            return String::new();
        }
        let kept = (cash - self.bot.spare()) / 1e3;
        format!(
            " There is ${:.0}K in the bank, but the bot wants to keep ${kept:.0}K of its own there, \
             for a quarter of a year's upkeep, wages, interest and dividends. So it borrows.",
            cash / 1e3
        )
    }

    /// Says that money is kept together for the medal, once nothing was laid or bought for so many
    /// months: then, and once a year after it.
    fn tell_of_saving(&mut self) {
        const QUIET: u64 = 6;
        let cash = self.bot.cash();
        let lacks = self.month.goal.wants.iter().filter(|want| !want.done);
        let sum = lacks.filter_map(|want| match want.what {
            What::Cash(sum) => Some(sum as f64),
            _ => None,
        });
        let asked = sum.fold(self.month.saving, f64::max);
        let spends = |one: &&engine::session::TimedOrder| {
            matches!(
                one.order,
                SessionOrder::BuildTrackPath(_)
                    | SessionOrder::LayTrack { .. }
                    | SessionOrder::DoubleTrack { .. }
                    | SessionOrder::BuyTrain { .. }
                    | SessionOrder::BuyIndustry { .. }
                    | SessionOrder::BuildIndustry { .. }
            )
        };
        let session = &self.bot.session;
        let last = session.orders().iter().rev().find(spends);
        let whole = u64::from(session.rules().ticks_per_month);
        let quiet = last.is_some_and(|last| last.at_tick + QUIET * whole <= session.tick());
        // Who has next to nothing does not save, but is poor.
        if !quiet || asked <= 0.0 || cash >= asked || cash < asked / 10.0 {
            return;
        }
        let now = self.bot.month();
        if self.saves.is_some_and(|last| now < last + A_YEAR) {
            return;
        }
        self.saves = Some(now);
        let millions = |sum: f64| format!("${:.1}M", sum.max(0.0) / 1e6);
        let earned = self.bot.session.books().and_then(|books| books.profit(1));
        let pace = earned.filter(|earned| *earned > 0.0).map(|earned| {
            let years = ((asked - cash) / earned).ceil();
            (years < 40.0).then(|| {
                // Last year's profit, with nothing paid for track: so it is the earliest.
                let year = self.bot.year() + years as i32;
                format!(", with last year's profit not before {year}")
            })
        });
        let pace = pace.flatten().unwrap_or_default();
        let (have, asked) = (millions(cash), millions(asked));
        self.says.push(format!(
            "The bot keeps money together for the medal: {have} of {asked} so far{pace}"
        ));
    }

    fn take(&mut self, tried: Tried) {
        self.bot = tried.bot;
        self.month = tried.month;
        self.step = tried.next;
    }

    /// The year and the month so many months from now.
    fn in_months(&self, months: u32) -> Option<(i32, u32)> {
        let date = self.bot.session.date()?;
        let month = u32::from(date.month) - 1 + months;
        Some((date.year as i32 + (month / 12) as i32, month % 12 + 1))
    }

    fn id(&mut self, about: String) -> Id {
        self.asked += 1;
        Id {
            month: self.bot.month(),
            place: self.asked,
            about,
        }
    }

    fn ask(&mut self, step: Step, area: Area, mut own: Tried) {
        let scene = self.scene(step);
        let mut first = describe(scene, &own);
        if step == Step::Borrow {
            let pot = self.try_pot();
            let done = pot.main.as_ref().map(|one| &pot.parts[one.0]);
            tell_loan(&mut first, done);
            first.why += &self.put_by(done.map_or(0.0, |done| done.price));
            // A No to the loan is one to what would be done with it.
            if let Some((_, deed, _)) = pot.main {
                own.bot.beside.did = Some(deed);
            }
        }
        if self.rests(step, &first) {
            self.step = self.bot.pass_over(step, &mut self.month, false);
            return;
        }
        let did = own.bot.beside.did.clone().filter(|_| step.has_choices());
        let rest = did
            .as_ref()
            .map(|did| Rest::of(vec![did.clone()], first.clone()));
        if let Some(deed) = &did {
            first.nudges = scene.bot.nudges_of(deed, scene.month);
        }
        self.open_with(step, area, step.title(), (first, did, rest), (own, None));
    }

    /// Asks where the month's money goes: all that the bot would do with it, or one other thing.
    fn ask_of_the_money(&mut self, mut pot: Pot) {
        let place = pot.main.as_ref().map_or(0, |one| one.0);
        let mut first = all_in_one(&pot.parts, place);
        if self.rests(Step::Borrow, &first) {
            self.pass_over_the_pot();
            return;
        }
        let mut rest = None;
        let mut did = None;
        if let Some((place, deed, moment)) = &pot.main {
            rest = Some(Rest::of(pot.deeds.clone(), pot.parts[*place].clone()));
            first.nudges = moment.bot.nudges_of(deed, &moment.month);
            did = Some(deed.clone());
        }
        let own = Tried {
            bot: pot.own.bot.clone(),
            month: pot.own.month.clone(),
            next: pot.own.next,
            orders: std::mem::take(&mut pot.own.orders),
        };
        let only_a_loan = pot.main.is_none() && first.orders.iter().all(is_a_loan);
        let title = match only_a_loan {
            true => Step::Borrow.title(),
            false => "Where to put this month's money",
        };
        self.open_with(
            Step::Borrow,
            Area::Lines,
            title,
            (first, did, rest),
            (own, Some(pot)),
        );
    }

    fn open_with(
        &mut self,
        step: Step,
        area: Area,
        title: &str,
        (first, did, rest): (Choice, Option<Deed>, Option<Rest>),
        (own, pot): (Tried, Option<Pot>),
    ) {
        let choices = vec![first, wait()];
        let loan = choices[0].orders.iter().any(is_a_loan);
        let months = no_for(step, loan, pot.is_some());
        let proposal = Proposal {
            id: self.id(format!("{title}: {}", choices[0].words)),
            area,
            title: title.to_string(),
            choices,
            more: rest.is_some(),
            no_until: self.in_months(months),
        };
        self.open = Some(Open {
            proposal,
            deeds: vec![did, None],
            own: Some(own),
            rest,
            pot,
            event: None,
            then: None,
        });
    }

    /// Asks what the map asks now, where the clock stands still for it.
    fn ask_what_is_open(&mut self) -> bool {
        let Some(event) = self.bot.session.asked().map(Question::of) else {
            return false;
        };
        if self.who[&Area::MapQuestion] == Who::Bot {
            self.bot.answer();
            return false;
        }
        self.ask_the_map(event, None);
        true
    }

    fn ask_the_map(&mut self, asked: Question, then: Option<(Box<Open>, Answer)>) {
        let Question {
            event,
            title,
            answers,
        } = asked;
        let choice = |(nth, text): (usize, &String)| Choice {
            kind: Kind::Answer(nth + 1),
            name: text.clone(),
            words: text.clone(),
            ..wait()
        };
        let mut choices: Vec<Choice> = answers.iter().enumerate().map(choice).collect();
        for one in &mut choices {
            one.why = "The bot does not weigh this: it knows no more of it than what stands here."
                .to_string();
        }
        let proposal = Proposal {
            id: self.id(format!("question {event}")),
            area: Area::MapQuestion,
            title,
            choices,
            more: false,
            no_until: None,
        };
        self.open = Some(Open {
            proposal,
            deeds: Vec::new(),
            own: None,
            rest: None,
            pot: None,
            event: Some(event),
            then,
        });
    }

    // ---- deciding ----------------------------------------------------------

    fn decide(&mut self, open: Open, answer: Answer) -> Result<(), (Box<Open>, Refused)> {
        if let Some(event) = open.event {
            let count = open.proposal.choices.len();
            let nth = match answer {
                Answer::Take(nth) if nth < count => nth + 1,
                _ => return Err((Box::new(open), Refused::NoSuchChoice)),
            };
            let Some((mut waited, taken)) = open.then else {
                let answer = SessionOrder::AnswerChoice { event, answer: nth };
                let done = self.bot.submit(answer);
                done.expect("an answer of the open question");
                return Ok(());
            };
            self.bot.beside.said.insert(event, nth);
            let step = self.step.expect("a question is of a step");
            // What was taken can be had still: nothing but the answer is another.
            let in_one = waited.pot.is_some();
            waited.own = Some(match in_one {
                true => {
                    let mut pot = self.try_pot();
                    let orders = std::mem::take(&mut pot.own.orders);
                    let own = Tried {
                        bot: pot.own.bot.clone(),
                        month: pot.own.month.clone(),
                        next: pot.own.next,
                        orders,
                    };
                    waited.pot = Some(pot);
                    own
                }
                false => try_step(self.scene(step)),
            });
            return match self.decide(*waited, taken) {
                // With that answer it cannot be had any more: then it is left out.
                Err(_) => {
                    match in_one {
                        true => self.pass_over_the_pot(),
                        false => self.step = self.bot.pass_over(step, &mut self.month, false),
                    }
                    Ok(())
                }
                done => done,
            };
        }
        let step = self.step.expect("a question is of a step");
        let waits = |nth: usize| {
            let choice = open.proposal.choices.get(nth);
            choice.map(|choice| choice.kind == Kind::Wait)
        };
        let tried = match &answer {
            Answer::No => {
                self.refuse(step, &open);
                // It is weighed anew without them.
                return Ok(());
            }
            Answer::Take(nth) | Answer::Changed(nth, _) => match waits(*nth) {
                None => return Err((Box::new(open), Refused::NoSuchChoice)),
                Some(true) => {
                    let of = open.pot.as_ref().map_or(step, |_| Step::Borrow);
                    self.let_wait(of, &open.proposal.choices[0]);
                    match open.pot.is_some() {
                        true => self.pass_over_the_pot(),
                        false => self.step = self.bot.pass_over(step, &mut self.month, false),
                    }
                    return Ok(());
                }
                Some(false) => match &answer {
                    Answer::Take(0) => Ok(None),
                    Answer::Changed(_, nudges) if !nudges.is_empty() => {
                        let scene = self.scene_of(&open, *nth);
                        let deed = changed(scene, &open, *nth, nudges);
                        deed.and_then(|deed| try_deed(scene, &deed).map_err(Refused::CannotBe))
                            .map(Some)
                    }
                    _ => match open.deeds.get(*nth) {
                        Some(Some(deed)) if *nth > 0 => {
                            let tried = try_deed(self.scene_of(&open, *nth), deed);
                            tried.map(Some).map_err(Refused::CannotBe)
                        }
                        _ => Ok(None),
                    },
                },
            },
        };
        let tried = match tried {
            Ok(tried) => tried,
            Err(why) => return Err((Box::new(open), why)),
        };
        let own = open.own.as_ref().expect("the step was tried");
        let asked = &tried.as_ref().unwrap_or(own).bot.beside.asked;
        if let (Some(event), true) = (asked.first(), self.who[&Area::MapQuestion] != Who::Bot) {
            let event = event.clone();
            self.ask_the_map(event, Some((Box::new(open), answer)));
            return Ok(());
        }
        let of = open.pot.as_ref().map_or(step, |_| Step::Borrow);
        self.waited
            .remove(&what_waits(of, &open.proposal.choices[0]));
        let (other, in_one) = (tried.is_some(), open.pot.is_some());
        self.take(tried.or(open.own).expect("the step was tried"));
        if other && in_one {
            // No more of the month's money than what was shown. To ask about the rest won no more
            // medals (`docs/evidence/together-v1.md`).
            self.pass_over_the_pot();
        }
        Ok(())
    }

    /// Whether something was left to wait again and again, and stands now as it stood then.
    fn rests(&self, step: Step, first: &Choice) -> bool {
        let known = self.waited.get(&what_waits(step, first));
        known.is_some_and(|known| {
            let same = |was: f64, is: f64| (is - was).abs() <= ANOTHER * was.abs();
            known.times >= WAITS
                && self.bot.month() < known.until
                && same(known.price, first.price)
                && same(known.a_year, first.a_year.unwrap_or(0.0))
        })
    }

    fn let_wait(&mut self, step: Step, first: &Choice) {
        let until = self.bot.month() + RESTS;
        let what = what_waits(step, first);
        let times = self.waited.get(&what).map_or(0, |known| known.times);
        let waited = Waited {
            times: times + 1,
            until,
            price: first.price,
            a_year: first.a_year.unwrap_or(0.0),
        };
        self.waited.insert(what, waited);
    }

    /// Writes down what is not wanted for a year: what was shown, or else the step.
    fn refuse(&mut self, step: Step, open: &Open) {
        let loan = open.proposal.choices[0].orders.iter().any(is_a_loan);
        let until = self.bot.month() + no_for(step, loan, open.pot.is_some());
        let mut shown: Vec<&Deed> = open.deeds.iter().flatten().collect();
        match &open.pot {
            Some(pot) => shown.extend(&pot.deeds),
            // Without the loan the line that it was for is not wanted either.
            None if step == Step::Borrow => {
                let own = open.own.as_ref();
                shown.extend(own.and_then(|own| own.bot.beside.did.as_ref()));
            }
            None => {}
        }
        if shown.is_empty() || loan {
            self.no_steps.insert(step, until);
        }
        // A station that the bot would build this month stands on its copy alone.
        let towns = match &open.own {
            Some(own) if own.bot.towns.len() > self.bot.towns.len() => &own.bot.towns,
            _ => &self.bot.towns,
        };
        for deed in shown {
            let what = match deed {
                Deed::Line(plan, _) => {
                    let names = plan
                        .ends
                        .map(|town| towns.get(town).map(|one| one.name.clone()));
                    match names {
                        [Some(a), Some(b)] => Some(Shunned::Line([a, b])),
                        _ => None,
                    }
                }
                Deed::Stop(stop) => Some(Shunned::Place(stop.at)),
                Deed::Works(works) => {
                    let works = self.bot.session.industry(*works);
                    works.map(|one| Shunned::Industry(one.at))
                }
            };
            self.no.extend(what.map(|what| (what, until)));
        }
        let all = self.no.iter().map(|(one, _)| one.clone());
        self.bot.beside.refused = Shuns(all.collect());
    }
}

/// A step as the bot does it, on a copy.
fn try_step(scene: Scene) -> Tried {
    let (mut bot, mut month) = (scene.bot.clone(), scene.month.clone());
    bot.beside.asked.clear();
    bot.beside.did = None;
    bot.beside.offered = None;
    let known = bot.session.orders().len();
    let next = bot.take_step(scene.step, &mut month);
    let orders = stayed(&bot.session, known);
    Tried {
        bot,
        month,
        next,
        orders,
    }
}

/// Something else in the place of a step, on a copy; or why that cannot be.
fn try_deed(scene: Scene, deed: &Deed) -> Result<Tried, String> {
    let (mut bot, mut month) = (scene.bot.clone(), scene.month.clone());
    bot.beside.asked.clear();
    bot.beside.did = None;
    bot.beside.offered = None;
    let known = bot.session.orders().len();
    bot.carry_out_deed(deed, scene.step, &month)?;
    let orders = stayed(&bot.session, known);
    let next = bot.pass_over(scene.step, &mut month, true);
    Ok(Tried {
        bot,
        month,
        next,
        orders,
    })
}

impl Rest {
    fn of(own: Vec<Deed>, first: Choice) -> Rest {
        Rest {
            next: 0,
            known: own.iter().map(Deed::what).collect(),
            own,
            first,
            weighed: None,
        }
    }

    /// Looks on, kind by kind, until something is found that can be had: each of another kind, and
    /// each tried. Where money can go into a line or into industry, one of each is among the choices
    /// if there is any.
    fn find(&mut self, scene: Scene, open: &Open) -> Option<Other> {
        while let Some(kind) = OTHERS.get(self.next).copied() {
            self.next += 1;
            let there: Vec<&Deed> = open.deeds.iter().skip(1).flatten().collect();
            let Some(found) = self.find_one(kind, scene, &there) else {
                continue;
            };
            self.known.insert(found.1.what());
            // Two farms by the same town are told by the same name, and are no two choices.
            let choices = &open.proposal.choices;
            let twin = |one: &Choice| {
                let of = |one: &Choice| {
                    let place = one.place.filter(|_| one.train.is_none())?;
                    Some(scene.bot.beside_a_town(one.industry.as_ref()?, place))
                };
                one.name == found.2.name || (of(one).is_some() && of(one) == of(&found.2))
            };
            if !choices.iter().any(twin) {
                return Some(found);
            }
        }
        None
    }

    fn find_one(&mut self, kind: Kind, scene: Scene, there: &[&Deed]) -> Option<Other> {
        let is_line = |one: &Deed| matches!(one, Deed::Line(plan, _) if !plan.joined);
        let is_industry = |one: &Deed| matches!(one, Deed::Works(_));
        let has = |is: &dyn Fn(&Deed) -> bool, more: Option<&Deed>| {
            self.own
                .iter()
                .chain(there.iter().copied())
                .chain(more)
                .any(is)
        };
        let count = 1 + there.len();
        // Room is kept for a line and for industry.
        let fits = |one: &Deed| {
            let lacks = [has(&is_line, Some(one)), has(&is_industry, Some(one))];
            let lacks = lacks.iter().filter(|has| !**has).count();
            count + 1 + lacks <= MOST_CHOICES
        };
        let weighed = self
            .weighed
            .get_or_insert_with(|| scene.bot.weighed(scene.step, scene.month));
        let (price, a_year) = (self.first.price, self.first.a_year.unwrap_or(0.0));
        type Rank<'a> = &'a dyn Fn(&Weighed) -> Option<f64>;
        let ranked = |all: &[Weighed], rank: Rank<'_>| {
            let all = all
                .iter()
                .filter_map(|one| Some((one.0.clone(), rank(one)?)));
            all.collect::<Vec<_>>()
        };
        let rate = |(_, cost, net): &Weighed| Some(net / cost.max(1.0));
        let all = match kind {
            Kind::ForTheMedal => scene.bot.for_the_medal(scene.month, weighed),
            Kind::MostProfit => ranked(weighed, &|(_, _, net)| {
                (*net > MORE * a_year.max(0.0)).then_some(*net)
            }),
            Kind::Cheapest if count < MOST_CHOICES => ranked(weighed, &|(_, cost, _)| {
                (*cost < LESS * price && *cost > 0.0).then_some(-cost)
            }),
            Kind::NextBest if there.is_empty() => ranked(weighed, &rate),
            Kind::ALine if !has(&is_line, None) => Vec::new(),
            Kind::AnIndustry if !has(&is_industry, None) => Vec::new(),
            _ => return None,
        };
        if matches!(kind, Kind::ALine | Kind::AnIndustry) {
            // Also of what is put by for the medal: then it is said.
            let most = scene.bot.spare();
            let any = scene.bot.any_of(kind, scene.month);
            // A way is often longer than it looked: then one that costs far less is tried too.
            let mut one = [1.0, LESS].into_iter().find_map(|part| {
                let all = any.iter().filter(|one| one.1 <= part * most);
                let all = all.map(|(deed, cost, net)| (deed.clone(), net / cost.max(1.0)));
                best_of(scene, kind, all.collect(), &mut self.known, |_| true)
            })?;
            one.2.why = beside(kind, &one.2, &self.first);
            if one.2.price > most - scene.month.saving {
                one.2.why += " It takes some of what is put by for the medal.";
            }
            return Some(one);
        }
        let all: Vec<(Deed, f64)> = all.into_iter().filter(|one| fits(&one.0)).collect();
        let medal = self.first.medal.clone();
        best_of(scene, kind, all, &mut self.known, |choice| match kind {
            // With the lists of its stations open it can be less than it looked.
            Kind::MostProfit => choice.a_year.unwrap_or(0.0) > MORE * a_year.max(0.0),
            Kind::Cheapest => choice.price < LESS * price && choice.a_year > Some(0.0),
            Kind::NextBest => choice.a_year > Some(0.0),
            _ => choice.medal.is_some() && choice.medal != medal,
        })
    }
}

/// The best of some, by their numbers, that can be had and for which `holds` says so; none of those
/// that are known, to which goes what cannot be had.
fn best_of(
    scene: Scene,
    kind: Kind,
    mut all: Vec<(Deed, f64)>,
    known: &mut BTreeSet<Matter>,
    holds: impl Fn(&Choice) -> bool,
) -> Option<Other> {
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.retain(|(deed, _)| !known.contains(&deed.what()));
    all.into_iter().take(TRIES).find_map(|(deed, _)| {
        let deed = scene.bot.with_a_fitting_train(deed);
        let Ok(tried) = try_deed(scene, &deed) else {
            known.insert(deed.what());
            return None;
        };
        let mut choice = describe_deed(scene, kind, &tried);
        if !holds(&choice) {
            return None;
        }
        choice.nudges = scene.bot.nudges_of(&deed, scene.month);
        Some((kind, deed, choice))
    })
}

/// A choice as it is with some changes.
fn changed(scene: Scene, open: &Open, choice: usize, nudges: &[Nudge]) -> Result<Deed, Refused> {
    let deed = open.deeds.get(choice).ok_or(Refused::NoSuchChoice)?;
    let cannot = || Refused::CannotBe("Nothing of this can be changed.".to_string());
    let deed = deed.as_ref().ok_or_else(cannot)?;
    scene.bot.changed(deed, nudges).map_err(Refused::CannotBe)
}

fn describe_deed(scene: Scene, kind: Kind, tried: &Tried) -> Choice {
    let mut choice = describe(scene, tried);
    choice.kind = kind;
    let what = match kind {
        _ if choice.industry.is_some() && choice.train.is_none() => return choice,
        Kind::MostProfit => "It should bring the most in a year.",
        Kind::Cheapest => "It costs the least of what is worth it.",
        Kind::ForTheMedal => "It brings the medal nearest.",
        Kind::NextBest => "The next best for its price.",
        _ => return choice,
    };
    choice.why = format!("{what}{}", loses(&choice));
    choice
}

/// What was tried, in words and numbers.
fn describe(scene: Scene, tried: &Tried) -> Choice {
    let (before, after, step) = (scene.bot, &tried.bot, scene.step);
    let price = before.cash() - after.cash();
    let mut choice = Choice {
        kind: Kind::Own,
        name: step.title().to_string(),
        price,
        medal: medal(scene.bot, &tried.bot),
        orders: tried.orders.clone(),
        ..wait()
    };
    let did = after.beside.did.as_ref();
    let did = did.filter(|_| matches!(step, Step::Grow(_) | Step::Industry(_)));
    let Some(deed) = did else {
        choice.lines = before.lines_of(step, after, &tried.orders);
        choice.words = step.summary(&choice.lines, &tried.orders);
        choice.name = step.name(&choice.lines, &tried.orders);
        choice.why = before.why_step(step, &scene.month.goal, &tried.orders);
        // The vote was held on the copy, and its end is not told.
        if let Some((words, sum)) = &after.beside.offered {
            let borrowed = choice.lines.iter().find(|line| line.starts_with("Borrow "));
            let borrowed = borrowed.map(|line| format!("{line}. "));
            choice.words = borrowed.unwrap_or_default() + words;
            choice.lines = vec![choice.words.clone()];
            choice.price = *sum;
            choice.medal = None;
            let offers =
                |one: &SessionOrder| matches!(one, SessionOrder::Deal(Deal::OfferMerger { .. }));
            let end = choice.orders.iter().position(offers);
            choice.orders.truncate(end.map_or(0, |end| end + 1));
        }
        // How far the price of a share goes up with each lot that is bought shows as they are
        // bought: one is told, and that there may be more.
        let buys = |one: &SessionOrder| {
            matches!(
                one,
                SessionOrder::Deal(Deal::BuyShares(_) | Deal::BuySharesOf { .. })
            )
        };
        if let Some(first) = choice.orders.iter().position(buys) {
            let mut nth = 0;
            choice.orders.retain(|one| {
                nth += 1;
                !buys(one) || nth == first + 1
            });
        }
        if step == Step::Borrow {
            if let Ok(bond) = before.session.quote(Deal::IssueBond) {
                choice.name = format!("A loan, ${}K", bond.sum / 1_000);
                choice.a_year = Some(-(bond.sum as f64) * bond.rate);
            }
        }
        return choice;
    };
    let name = |town: usize| after.towns[town].name.clone();
    let ends = |ends: [usize; 2]| Some(ends.map(|town| (name(town), after.towns[town].at)));
    let a_year = match deed {
        Deed::Line(plan, wish) => {
            let [a, b] = plan.ends.map(name);
            let trains = 1 + wish.more_trains;
            let with = match trains {
                1 => "a train".to_string(),
                more => format!("{more} trains"),
            };
            choice.words = match plan.joined {
                true => format!("Another {} from {a} to {b}", &with[2..]),
                false => format!("A line from {a} to {b}, and {with}"),
            };
            choice.ends = ends(plan.ends);
            choice.train = Some(after.train_of(plan, wish.cargo.as_deref(), trains));
            choice.name = match plan.joined {
                true => format!("Another train, {a} - {b}"),
                false => format!("{a} - {b}"),
            };
            // With all of its trains, each reckoned after the one before it.
            plan.net
        }
        Deed::Stop(stop) => {
            let (other, cargo) = (name(stop.plan.ends[0]), stop.cargo.to_lowercase());
            choice.words = match stop.out {
                true => format!(
                    "A station at the {}, and a train with {cargo} to {other}",
                    stop.name
                ),
                false => format!(
                    "A station at the {}, and a train with {cargo} from {other}",
                    stop.name
                ),
            };
            choice.ends = ends(stop.plan.ends);
            choice.place = Some(stop.at);
            choice.name = begun_large(&stop.name);
            let works = before.session.industry(stop.works);
            choice.industry = works.map(|one| one.label);
            let mut train = after.train_of(&stop.plan, None, 1);
            train.carries.retain(|one| *one != stop.cargo);
            train.carries.insert(0, stop.cargo.clone());
            choice.train = Some(train);
            stop.net
        }
        Deed::Works(works) => {
            // As it was before it was bought: nobody sells it a second time.
            let one = before.session.industry(*works);
            let Some(one) = one else {
                return choice;
            };
            let what = before.name_of_industry(&one);
            choice.words = format!("Buy the {what}");
            choice.place = Some(one.at);
            choice.name = begun_large(&what);
            choice.industry = Some(one.label.clone());
            before.expected(&one)
        }
    };
    if !matches!(deed, Deed::Works(_)) {
        // What the map gives for a line as it is laid is no part of its price: nobody knows it
        // before.
        let trains = match deed {
            Deed::Line(_, wish) => 1 + wish.more_trains,
            _ => 1,
        };
        let plan = match deed {
            Deed::Line(plan, _) => plan,
            Deed::Stop(stop) => &stop.plan,
            Deed::Works(_) => unreachable!("no works"),
        };
        let books = after.stands_for() - before.stands_for() + plan.price * trains as f64;
        choice.price = price.max(books);
    }
    let price = choice.price;
    choice.a_year = Some(a_year);
    choice.years_back = (a_year > 0.0).then_some(price / a_year);
    choice.why = match deed {
        Deed::Works(works) => before.why_industry(*works, after),
        _ => {
            let known = before.decisions.len().min(after.decisions.len());
            let next = after.decisions[known..]
                .iter()
                .find_map(crate::diary::next_to);
            let next = next.map_or(String::new(), |next| format!(" {next}"));
            let loses = loses(&choice);
            format!("By the bot's reckoning the best use of the money now.{loses}{next}")
        }
    };
    choice
}

/// What it does for the medal at once, by the conditions as the window shows them.
fn medal(was: &Player, is: &Player) -> Option<String> {
    let of = |bot: &Player| goal_to_play(&bot.session).unwrap_or_default();
    let (before, after) = (of(was), of(is));
    let same = before.wants.len() == after.wants.len();
    let steps = before.steps.iter().zip(&after.steps).filter(|_| same);
    let done: Vec<String> = steps
        .filter(|(old, new)| !old.1 && new.1)
        .map(|(_, new)| new.0.clone())
        .collect();
    if !done.is_empty() {
        return Some(format!("It does what the medal asks: {}", done.join("; ")));
    }
    let towns = |bot: &Player| bot.session.cities_connected() as i64;
    let miles = |bot: &Player| bot.session.track_pieces(None) as i64 / 2;
    before.wants.iter().filter(|want| !want.done).find_map(|want| {
        let (what, more, asked) = match want.what {
            What::Towns(count) => ("towns", towns(is) - towns(was), count),
            What::Track(count) => ("miles of track", miles(is) - miles(was), count),
            What::IndustryProfit(_) => {
                let Some(Deed::Works(works)) = is.beside.did else {
                    return None;
                };
                let one = was.session.industry(works)?;
                let a_year = was.expected(&one) / 1e3;
                return Some(format!("About ${a_year:.0}K a year for the profit of industry that the medal asks for"));
            }
            _ => return None,
        };
        (more > 0).then(|| format!("{more} of the {asked} {what} that the medal asks for"))
    })
}

/// For how many months a No holds.
fn no_for(step: Step, loan: bool, in_one: bool) -> u32 {
    match step {
        Step::Rights | Step::Offers | Step::Goal(_) => A_QUARTER,
        Step::Borrow if loan || !in_one => A_QUARTER,
        _ => A_YEAR,
    }
}

fn is_a_loan(order: &SessionOrder) -> bool {
    matches!(order, SessionOrder::Deal(Deal::IssueBond))
}

/// Says of a loan what is done with it: the weightiest thing of its month, if there is one.
fn tell_loan(loan: &mut Choice, done: Option<&Choice>) {
    let what = done.map(|done| {
        let mut letters = done.words.chars();
        let first = letters.next().map(|one| one.to_lowercase().to_string());
        let words = first.unwrap_or_default() + letters.as_str();
        // *Buy the oil well near Sherman* is what it is for, and not what it is.
        words
            .strip_prefix("buy ")
            .map_or(words.clone(), str::to_string)
    });
    if let Some(what) = what {
        loan.words += &format!(", for {what}");
    } else {
        loan.why =
            "It reckons that what it can pay for with it brings more than twice the interest. \
                    Nothing is bought with it this month yet."
                .to_string();
    }
    loan.lines = vec![loan.words.clone()];
}

/// What is asked whatever it costs, where the large things are.
fn is_large(order: &SessionOrder) -> bool {
    is_a_loan(order)
        || matches!(
            order,
            SessionOrder::BuildTrackPath(_)
                | SessionOrder::LayTrack { .. }
                | SessionOrder::BuildIndustry { .. }
                | SessionOrder::SellIndustry { .. }
                | SessionOrder::BuyAccess { .. }
                | SessionOrder::Deal(Deal::OfferMerger { .. } | Deal::Bankruptcy)
        )
}

/// Several things that are done one after the other as one choice, told by the weightiest of them.
/// A loan among them is told, but not taken off the price.
fn all_in_one(parts: &[Choice], main: usize) -> Choice {
    let Some(first) = parts.get(main) else {
        return wait();
    };
    if parts.len() == 1 {
        return first.clone();
    }
    let lines = |one: &Choice| match one.lines.is_empty() {
        true => vec![one.words.clone()],
        false => one.lines.clone(),
    };
    let loan = |one: &&Choice| one.orders.iter().any(is_a_loan);
    let others = || parts.iter().filter(|one| !loan(one));
    let price: f64 = others().map(|one| one.price).sum();
    let a_year = others().filter_map(|one| one.a_year);
    let a_year = (others().any(|one| one.a_year.is_some())).then(|| a_year.sum::<f64>());
    let pays = a_year.filter(|a_year| *a_year > 0.0 && price > 0.0);
    let more = others().count().saturating_sub(1);
    // What costs more than the thing that gives it its name is named too.
    let dearest = parts.iter().filter(|one| !loan(one));
    let dearest = dearest.max_by(|a, b| a.price.total_cmp(&b.price));
    let beside = dearest.filter(|one| one.price > first.price && one.name != first.name);
    Choice {
        name: match (beside, more) {
            (_, 0) => first.name.clone(),
            (None, _) => format!("{}, and {more} more", first.name),
            (Some(one), 1) => format!("{}; {}", first.name, one.name),
            (Some(one), _) => format!("{}; {}; and {} more", first.name, one.name, more - 1),
        },
        words: {
            let rest: Vec<&Choice> = others().filter(|one| one.name != first.name).collect();
            let words = match (rest.as_slice(), beside) {
                ([], _) => first.words.clone(),
                ([one], _) => format!("{}. {}", first.words, one.words),
                ([_, rest @ ..], Some(one)) => {
                    format!("{}. {}. And {} more", first.words, one.words, rest.len())
                }
                (rest, None) => format!("{}, and {} more things", first.words, rest.len()),
            };
            let borrowed = parts.iter().filter(loan).map(|one| one.name.as_str());
            let borrowed: Vec<&str> = borrowed.collect();
            match borrowed.as_slice() {
                [one] if others().count() > 0 => {
                    format!(
                        "{words}, with {} borrowed",
                        one.trim_start_matches("A loan, ")
                    )
                }
                _ => words,
            }
        },
        lines: parts.iter().flat_map(lines).collect(),
        price: match others().count() {
            0 => first.price,
            _ => price,
        },
        a_year: a_year.or(first.a_year),
        years_back: pays.map(|a_year| price / a_year),
        medal: parts.iter().find_map(|one| one.medal.clone()),
        orders: parts.iter().flat_map(|one| one.orders.clone()).collect(),
        ..first.clone()
    }
}

/// The orders since then that were not taken back again. The answers to what the map asked are no
/// orders of a step.
fn stayed(session: &Session, known: usize) -> Vec<SessionOrder> {
    let orders = session.orders().get(known..).unwrap_or_default();
    let stays = shunned::undone(orders);
    let stays = orders.iter().zip(stays).filter(|(_, stays)| *stays);
    stays
        .map(|(one, _)| one.order.clone())
        .filter(|one| !matches!(one, SessionOrder::AnswerChoice { .. }))
        .collect()
}

/// That it loses money, where it does.
fn loses(choice: &Choice) -> String {
    match choice.a_year {
        Some(a_year) if a_year < 0.0 => {
            format!(" By itself it loses ${:.0}K a year.", -a_year / 1e3)
        }
        _ => String::new(),
    }
}

/// Why a line stands beside industry, or industry beside lines.
fn beside(kind: Kind, choice: &Choice, first: &Choice) -> String {
    let part = |choice: &Choice| match choice.price > 0.0 {
        true => choice.a_year.unwrap_or(0.0) / choice.price,
        false => 0.0,
    };
    let (here, there) = (part(choice), part(first));
    let than = match here < there {
        true => format!(
            "it brings {:.0}% of its price a year, and the bot's own choice {:.0}%",
            100.0 * here.max(0.0),
            100.0 * there
        ),
        false => format!("it should bring {:.0}% of its price a year", 100.0 * here),
    };
    match kind {
        _ if here < 0.0 => format!("A line, if you want one.{}", loses(choice)),
        Kind::ALine => format!("A line, if you want one: {than}."),
        _ => format!("Industry, if you want it. {}", choice.why),
    }
}

/// A line of the diary, which tells what was done, for what is still to be decided.
pub(super) fn to_be_done(line: &str) -> String {
    const WORDS: [(&str, &str); 13] = [
        ("laid ", "Lay "),
        ("bought ", "Buy "),
        ("built ", "Build "),
        ("sold ", "Sell "),
        ("hung ", "Hang "),
        ("took ", "Take "),
        ("gave up ", "Give up "),
        ("borrowed ", "Borrow "),
        ("repaid ", "Repay "),
        ("set ", "Set "),
        ("declared ", "Declare "),
        ("Dispatch ", "Send "),
        (
            "the company bought shares back",
            "The company buys shares back",
        ),
    ];
    for (was, is) in WORDS {
        if let Some(rest) = line.strip_prefix(was) {
            return is.to_string() + &rest.replace(" %", "%");
        }
    }
    begun_large(line)
}

/// By what it is known that the same is proposed again: its words without the numbers in them.
fn what_waits(step: Step, first: &Choice) -> String {
    let letters = first.words.chars();
    let words: String = letters
        .filter(|one| one.is_alphabetic() || *one == ' ')
        .collect();
    format!("{}: {words}", step.title())
}

pub(super) fn begun_large(line: &str) -> String {
    let mut letters = line.chars();
    let first = letters.next().map(|one| one.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

fn wait() -> Choice {
    Choice {
        kind: Kind::Wait,
        name: "Wait".to_string(),
        words: "Wait".to_string(),
        lines: Vec::new(),
        why: "Nothing of this now. The bot goes on with the rest, and may ask again next month."
            .to_string(),
        price: 0.0,
        a_year: None,
        years_back: None,
        medal: None,
        train: None,
        ends: None,
        place: None,
        industry: None,
        orders: Vec::new(),
        nudges: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_cmd::new_map_session;

    /// A game with the bot beside it. Every order of the bot has to be taken.
    struct Game {
        session: Session,
        bot: Together,
    }

    fn begun(map: &str, seed: u64) -> Option<Game> {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return None;
        };
        let session = new_map_session(&root, map, 1_200, seed, true).unwrap();
        let mut bot = Together::begin(&session).unwrap();
        bot.asks(Asks::Everything);
        Some(Game { session, bot })
    }

    impl Game {
        fn give(&mut self, turn: Turn) -> Option<Proposal> {
            for order in turn.orders {
                self.session.apply(order).unwrap();
            }
            assert_eq!(self.bot.digest(), self.session.state_digest());
            turn.proposal.map(|one| self.bot.whole(one))
        }

        fn go_on(&mut self) -> Option<Proposal> {
            let turn = self.bot.go_on(&self.session);
            self.give(turn)
        }

        fn say(&mut self, asked: &Proposal, answer: Answer) -> Option<Proposal> {
            let turn = self.bot.answer(&self.session, &asked.id, answer).unwrap();
            let goes_on = turn.goes_on;
            match self.give(turn) {
                None if goes_on => self.go_on(),
                next => next,
            }
        }

        /// To the next day on which the bot goes on.
        fn run_on(&mut self) {
            let month = u64::from(self.session.rules().ticks_per_month);
            self.session.step_ticks(month - self.session.tick() % month);
        }

        /// Takes every first choice until one is asked that `wanted` takes.
        fn until(&mut self, wanted: impl Fn(&Proposal) -> bool) -> Proposal {
            for _ in 0..240 {
                let mut asked = self.go_on();
                while let Some(one) = asked {
                    if wanted(&one) {
                        return one;
                    }
                    asked = self.say(&one, Answer::Take(0));
                }
                self.run_on();
            }
            panic!("it was never asked");
        }
    }

    fn lays(one: &Proposal) -> bool {
        let first = &one.choices[0];
        first.train.is_some() && first.words.starts_with("A line")
    }

    /// Who takes every first choice plays the bot's own game, order for order.
    #[test]
    fn every_first_choice_is_the_bots_own_game() {
        let Some(mut game) = begun("Ireland", 441) else {
            return;
        };
        let start = game.session.clone();
        let (mut months, mut asked) = (0, 0);
        let (alone, _) = super::super::bot(start, "Ireland", 441, &mut |_, _| {
            months += 1;
            months < 48
        })
        .unwrap();
        for _ in 0..48 {
            let mut next = game.go_on();
            while let Some(one) = next {
                asked += 1;
                // The first is the bot's own, and the last is to wait.
                assert_eq!(one.choices[0].kind, Kind::Own);
                assert_eq!(one.choices[1].kind, Kind::Wait);
                assert!(!one.choices[0].orders.is_empty() && !one.choices[0].words.is_empty());
                next = game.say(&one, Answer::Take(0));
            }
            game.run_on();
        }
        // Its last look, at the first day of the month after, is before any question.
        game.bot.follow(&game.session.clone());
        game.bot.work_on(Step::Turn);
        assert!(asked > 10, "{asked}");
        assert_eq!(alone.orders(), game.bot.bot.session.orders());
        assert_eq!(alone.state_digest(), game.bot.digest());
    }

    /// What was refused is not proposed again for a year, and the month is thought on without it.
    #[test]
    fn a_no_holds_for_a_year() {
        let Some(mut game) = begun("Ireland", 441) else {
            return;
        };
        let asked = game.until(lays);
        let refused: Vec<[String; 2]> = (asked.choices.iter())
            .filter_map(|one| Some(one.ends.clone()?.map(|(name, _)| name)))
            .collect();
        assert!(!refused.is_empty());
        let orders = game.session.orders().len();
        let mut next = game.say(&asked, Answer::No);
        assert_eq!(stayed(&game.session, orders), []);
        for month in 0..14 {
            while let Some(one) = next {
                let ends = one.choices.iter().filter_map(|one| one.ends.clone());
                let mut ends = ends.map(|ends| ends.map(|(name, _)| name));
                let again = ends.any(|[a, b]| {
                    refused.contains(&[a.clone(), b.clone()]) || refused.contains(&[b, a])
                });
                assert!(!again || month >= 12, "after {month} months: {one:?}");
                next = game.say(&one, Answer::Take(0));
            }
            game.run_on();
            next = game.go_on();
        }
    }

    /// A change is reckoned and tried before it is taken, and taken as it was shown.
    #[test]
    fn a_nudge_gives_what_it_shows() {
        let Some(mut game) = begun("Ireland", 441) else {
            return;
        };
        let asked = game.until(lays);
        let first = &asked.choices[0];
        let had = first.train.clone().unwrap();
        let cars = if had.cars == 3 { 5 } else { 3 };
        let nudges = vec![Nudge::Cars(cars), Nudge::Trains(2)];
        assert!(nudges.iter().all(|one| first.nudges.contains(one)));
        let before = game.bot.digest();
        let shown = game.bot.nudge(&asked.id, 0, &nudges).unwrap();
        assert_eq!(before, game.bot.digest(), "it decides nothing");
        let train = shown.train.clone().unwrap();
        assert_eq!((train.cars, train.trains), (cars, 2));
        assert_ne!(shown.price, first.price);
        // What cannot be is refused with a reason, and the question stays open.
        let none = [Nudge::Locomotive("No such locomotive".to_string())];
        let refused = game.bot.nudge(&asked.id, 0, &none);
        assert!(matches!(refused, Err(Refused::CannotBe(_))), "{refused:?}");
        let cash = game.session.player().cash;
        let known = game.session.orders().len();
        let turn = game
            .bot
            .answer(&game.session, &asked.id, Answer::Changed(0, nudges));
        let turn = turn.unwrap();
        for order in turn.orders {
            game.session.apply(order).unwrap();
        }
        assert_eq!(stayed(&game.session, known), shown.orders);
        assert!((cash - game.session.player().cash - shown.price).abs() < 1.0);
        let trains = game.session.trains();
        let new = trains.iter().filter(|one| one.consist.car_count() == cars);
        assert_eq!(new.count(), 2);
    }

    /// An answer does not land on another question, and a question that is gone changes nothing.
    #[test]
    fn an_answer_to_a_question_that_is_gone_is_refused() {
        let Some(mut game) = begun("Ireland", 441) else {
            return;
        };
        let asked = game.until(lays);
        // The player sets the dividend meanwhile.
        let order = SessionOrder::Deal(Deal::SetDividend(10));
        game.session.apply(order).unwrap();
        let gone = game.bot.answer(&game.session, &asked.id, Answer::Take(0));
        assert_eq!(gone, Err(Refused::Gone));
        assert_eq!(game.bot.digest(), game.session.state_digest());
        let next = game.go_on().expect("it is asked anew");
        assert_ne!(next.id, asked.id);
        let gone = game.bot.nudge(&asked.id, 0, &[Nudge::Cars(3)]);
        assert_eq!(gone, Err(Refused::Gone));
        // Nor does an answer count twice.
        game.say(&next, Answer::Take(0));
        let twice = game.bot.answer(&game.session, &next.id, Answer::Take(0));
        assert_eq!(twice, Err(Refused::Gone));
        let none = game.go_on().map(|one| (one.choices.len(), one.id));
        if let Some((count, id)) = none {
            let none = game.bot.answer(&game.session, &id, Answer::Take(count));
            assert_eq!(none, Err(Refused::NoSuchChoice));
        }
    }

    /// A train that the player bought and sent is theirs: the bot sees it and leaves it alone, until
    /// it is given to the bot. Of a line that it runs on the bot says nothing either.
    #[test]
    fn what_the_player_does_stays_theirs() {
        let Some(mut game) = begun("Ireland", 441) else {
            return;
        };
        let asked = game.until(|one| one.choices[0].words.starts_with("Another train"));
        game.say(&asked, Answer::Take(0));
        let trains = game.session.trains();
        let like = trains.last().unwrap();
        let stops = like.route.unwrap().1.stops.iter();
        let stops: Vec<usize> = stops.map(|one| one.station.slot).collect();
        let buy = SessionOrder::BuyTrain {
            locomotive: like.consist.locomotive.clone(),
            cars: like.consist.cars.clone(),
        };
        drop(trains);
        // In the middle of a month.
        game.session.step_ticks(7);
        game.session.apply(buy).unwrap();
        let train = game.session.trains().last().unwrap().id;
        let send = SessionOrder::AssignSchedule {
            train,
            stops,
            dwell_ticks: 5,
        };
        game.session.apply(send).unwrap();
        let known = game.session.orders().len();
        for _ in 0..30 {
            let mut next = game.go_on();
            while let Some(one) = next {
                next = game.say(&one, Answer::Take(0));
            }
            game.run_on();
        }
        let touches = |order: &SessionOrder| match order {
            SessionOrder::AssignSchedule { train: one, .. }
            | SessionOrder::RetireTrain { train: one }
            | SessionOrder::ChooseCargo { train: one, .. } => *one == train,
            _ => false,
        };
        let later = game.session.orders()[known..].iter();
        assert_eq!(later.filter(|one| touches(&one.order)).count(), 0);
        let looks_after = |game: &Game| {
            let services = game.bot.bot.services.iter();
            services.filter(|one| one.train == train).count()
        };
        assert_eq!(looks_after(&game), 0);
        game.bot.mine(train, false);
        assert_eq!(looks_after(&game), 1);
    }

    /// What the map asks is a question of its own, and the player's answer is given.
    #[test]
    fn a_question_of_the_map_is_asked() {
        let Some(mut game) = begun("Central Pacific", 442) else {
            return;
        };
        let asked = game.until(|one| one.area == Area::MapQuestion);
        assert!(asked.choices.len() > 1 && !asked.title.is_empty());
        let last = asked.choices.len();
        assert_eq!(asked.choices[last - 1].kind, Kind::Answer(last));
        game.say(&asked, Answer::Take(last - 1));
        let orders = game.session.orders().iter();
        let mut given = orders.filter_map(|one| match one.order {
            SessionOrder::AnswerChoice { answer, .. } => Some(answer),
            _ => None,
        });
        assert_eq!(given.next_back(), Some(last));
    }

    /// A game that is closed in the middle of a month comes back to the same question, with who
    /// decides and what was refused; and a memory of another version is not read.
    #[test]
    fn it_comes_back_to_the_same_question() {
        let Some(mut game) = begun("Ireland", 441) else {
            return;
        };
        game.bot.who(Area::Money, Who::Bot);
        let asked = game.until(lays);
        game.say(&asked, Answer::No);
        let next = game.until(lays);
        let kept = game.bot.keep();
        let kept = serde_json::from_str(&kept.to_string()).unwrap();
        let mut again = Together::again(&game.session, &kept).unwrap();
        let turn = again.go_on(&game.session);
        // The first choice and to wait come at once, and the others one by one, each after those
        // that are there.
        let mut asked_again = turn.proposal.unwrap();
        assert_eq!((turn.orders.len(), asked_again.choices.len()), (0, 2));
        assert!(asked_again.more);
        while asked_again.more {
            let more = again.more(&asked_again.id).unwrap();
            let known = asked_again.choices.len();
            assert_eq!(more.choices[..known], asked_again.choices[..]);
            asked_again = more;
        }
        assert_eq!(asked_again, next);
        assert_eq!(again.who, game.bot.who);
        assert_eq!(
            (&again.no, &again.no_steps),
            (&game.bot.no, &game.bot.no_steps)
        );
        // And from there on both play the same; also where the game is closed between an answer and
        // what comes after it.
        let mut asked = Some(next);
        let mut between = 0;
        for _ in 0..20 {
            let Some(one) = asked else { break };
            let mine = game.bot.answer(&game.session, &one.id, Answer::Take(0));
            let mine = mine.unwrap();
            let theirs = again.answer(&game.session, &one.id, Answer::Take(0));
            assert_eq!(Ok(&mine), theirs.as_ref());
            assert!(!mine.orders.is_empty(), "what was taken comes at once");
            let goes_on = mine.goes_on;
            asked = game.give(mine);
            if goes_on {
                assert_eq!(asked, None);
                let kept = serde_json::from_str(&again.keep().to_string()).unwrap();
                again = Together::again(&game.session, &kept).unwrap();
                let turn = again.go_on(&game.session);
                let theirs = turn.proposal.map(|one| again.whole(one));
                asked = game.go_on();
                assert_eq!(asked, theirs);
                between += 1;
            }
        }
        assert!(between > 0);
        let mut other: serde_json::Value = kept;
        other["together"] = serde_json::json!(0);
        assert!(Together::again(&game.session, &other).is_none());
    }

    /// A loan is asked for with what it is for. Without it the line is not laid either, for three
    /// months, and then it may be asked again.
    #[test]
    fn a_no_to_a_loan_is_one_to_its_line() {
        let Some(mut game) = begun("Texas Tea", 463) else {
            return;
        };
        let asked = game.until(|one| one.area == Area::Money && one.title == "A loan");
        let first = &asked.choices[0];
        assert!(first.words.starts_with("Borrow $500K at "), "{first:?}");
        assert!(first.words.contains(", for "), "{}", first.words);
        assert!(first.price < 0.0, "it brings money: {}", first.price);
        let own = game.bot.open.as_ref().unwrap().own.as_ref().unwrap();
        let what = own.bot.beside.did.as_ref().unwrap().what();
        let (year, month) = asked.no_until.unwrap();
        let mut next = game.say(&asked, Answer::No);
        let date = |game: &Game| {
            let date = game.session.date().unwrap();
            (date.year as i32, u32::from(date.month))
        };
        while date(&game) < (year, month) {
            while let Some(one) = next {
                assert_ne!(one.title, "A loan");
                let open = game.bot.open.as_ref().unwrap();
                let mut deeds = open.deeds.iter().flatten();
                assert!(!deeds.any(|deed| deed.what() == what), "{one:?}");
                next = game.say(&one, Answer::Take(0));
            }
            game.run_on();
            if date(&game) < (year, month) {
                next = game.go_on();
            }
        }
    }

    /// Where nobody is asked the bot says what it did.
    #[test]
    fn it_tells_what_it_did_by_itself() {
        let Some(mut game) = begun("Ireland", 441) else {
            return;
        };
        for area in Area::ALL {
            game.bot.who(area, Who::Bot);
        }
        game.bot.who(Area::Money, Who::Me);
        let mut told = Vec::new();
        for _ in 0..24 {
            let turn = game.bot.go_on(&game.session);
            told.extend(turn.did.clone());
            assert_eq!(game.give(turn), None);
            game.run_on();
        }
        assert!(
            told.iter().any(|one| one.starts_with("Buy the ")),
            "{told:?}"
        );
        let money = |one: &engine::session::TimedOrder| matches!(one.order, SessionOrder::Deal(_));
        assert!(
            !game.session.orders().iter().any(money),
            "that is the player's"
        );
    }

    /// A second track is laid with the line, and shown as it is given.
    #[test]
    fn a_line_can_have_two_tracks() {
        let Some(mut game) = begun("Russia", 461) else {
            return;
        };
        let asked = game.until(lays);
        let two = [Nudge::SecondTrack(true)];
        assert!(asked.choices[0].nudges.contains(&two[0]));
        let shown = game.bot.nudge(&asked.id, 0, &two);
        match shown {
            Ok(shown) => {
                let doubles = |one: &SessionOrder| matches!(one, SessionOrder::DoubleTrack { .. });
                assert!(shown.orders.iter().any(doubles));
                assert!(shown.price > asked.choices[0].price);
                assert!(shown.a_year < asked.choices[0].a_year, "its upkeep counts");
            }
            // The money that is there on the first day is not always enough.
            Err(why) => panic!("{why:?}"),
        }
    }

    /// What is proposed does not depend on dice that have not fallen. They do fall later, and the vote
    /// on an offer for a company falls on the copy: that one is not told.
    #[test]
    fn a_copy_tells_nothing_of_dice_that_have_not_fallen() {
        use engine::with_other_dice;
        let Some(mut game) = begun("Britain", 462) else {
            return;
        };
        let mut offers = 0;
        for _ in 0..30 {
            let mut next = game.go_on();
            while let Some(asked) = next {
                let kept = game.bot.keep();
                let mut votes = BTreeSet::new();
                for other in 1..4 {
                    let (again, vote) = with_other_dice(other, || {
                        let mut again = Together::again(&game.session, &kept).unwrap();
                        let turn = again.go_on(&game.session);
                        let again_asked = turn.proposal.map(|one| again.whole(one));
                        let open = again.open.as_ref().unwrap();
                        let own = open.own.as_ref().map(|own| own.bot.session.state_digest());
                        (again_asked, own)
                    });
                    assert_eq!(again.as_ref(), Some(&asked));
                    votes.insert(vote);
                }
                let first = &asked.choices[0];
                if first.words.contains("Offer $") {
                    for word in ["in vain", "Buy ", "bought "] {
                        assert!(!first.words.contains(word), "{}", first.words);
                    }
                    // Here the dice did fall on the copy.
                    assert!(votes.len() > 1);
                    offers += 1;
                }
                next = game.say(&asked, Answer::Take(0));
            }
            // The check can fail: a month goes otherwise with other dice.
            let run = |other| {
                let mut session = game.session.clone();
                with_other_dice(other, || session.step_ticks(30));
                session.state_digest()
            };
            assert_ne!(run(0), run(1));
            game.run_on();
        }
        assert!(offers > 0);
    }

    /// It is a railway game: where the bot would buy industry, the best line that can be paid stands
    /// beside it, with its own figures.
    #[test]
    fn a_line_stands_beside_industry() {
        let Some(mut game) = begun("British Isles", 465) else {
            return;
        };
        let asked = game.go_on().unwrap();
        assert!(asked.choices[0].industry.is_some(), "{asked:?}");
        let line = asked.choices.iter().find(|one| one.kind == Kind::ALine);
        let line = line.expect("a line");
        assert!(line.a_year.is_some() && line.train.is_some() && !line.orders.is_empty());
        assert!(
            line.why.starts_with("A line, if you want one"),
            "{}",
            line.why
        );
        assert!(asked.choices.len() <= MOST_CHOICES + 1);
        let nth = asked.choices.iter().position(|one| one.kind == Kind::ALine);
        game.say(&asked, Answer::Take(nth.unwrap()));
        assert_eq!(game.session.trains().len(), 1);
    }

    /// What was left to wait twice in a row rests for half a year, unless it stands otherwise.
    #[test]
    fn what_waits_again_rests() {
        let Some(mut game) = begun("British Isles", 465) else {
            return;
        };
        let mut times: BTreeMap<String, Vec<(u32, f64, f64)>> = BTreeMap::new();
        let mut rested = 0;
        for month in 0..30 {
            let mut next = game.go_on();
            while let Some(asked) = next {
                let first = &asked.choices[0];
                let figures = (month, first.price, first.a_year.unwrap_or(0.0));
                let letters = first.words.chars().filter(|one| !one.is_numeric());
                let what = asked.title.clone() + &letters.collect::<String>();
                let all = times.entry(what).or_default();
                if let [.., before, last] = all.as_slice() {
                    let same = |was: f64, is: f64| (is - was).abs() <= ANOTHER * was.abs();
                    let same = same(last.1, figures.1) && same(last.2, figures.2);
                    let twice = last.0 > before.0;
                    assert!(
                        !(same && twice) || month >= last.0 + RESTS,
                        "{first:?} {all:?}"
                    );
                    rested += usize::from(month >= last.0 + RESTS);
                }
                all.push(figures);
                next = game.say(&asked, Answer::Take(1));
            }
            game.run_on();
        }
        assert!(rested > 0, "{times:?}");
    }

    /// However much is asked, who takes every first choice plays the bot's own game; and the large
    /// things are far fewer questions, where the month's money is one.
    #[test]
    fn how_much_is_asked_changes_no_first_choice() {
        let Some(game) = begun("British Isles", 465) else {
            return;
        };
        let start = game.session.clone();
        let mut ends = Vec::new();
        for (asks, _) in Asks::ALL {
            let session = start.clone();
            let mut bot = Together::begin(&session).unwrap();
            assert_eq!(bot.asks, Asks::LargeThings, "the first at every start");
            bot.asks(asks);
            let mut game = Game { session, bot };
            let (mut asked, mut did) = (0, 0);
            for _ in 0..60 {
                let turn = game.bot.go_on(&game.session);
                did += turn.did.len();
                let mut next = game.give(turn);
                while let Some(one) = next {
                    asked += 1;
                    if asks == Asks::LargeThings {
                        let cash = game.session.player().cash;
                        let first = &one.choices[0];
                        let large = first.orders.iter().any(is_large);
                        let question = one.area == Area::MapQuestion;
                        let buys =
                            |one: &SessionOrder| matches!(one, SessionOrder::BuyIndustry { .. });
                        let owns = |one: &engine::session::IndustryView| one.owned.is_some();
                        let has = game.session.industries().iter().any(owns);
                        let large = large || (!has && first.orders.iter().any(buys));
                        assert!(large || question || first.price > LARGE * cash, "{first:?}");
                    }
                    let turn = game.bot.answer(&game.session, &one.id, Answer::Take(0));
                    let turn = turn.unwrap();
                    did += turn.did.len();
                    let goes_on = turn.goes_on;
                    next = game.give(turn);
                    if goes_on {
                        let turn = game.bot.go_on(&game.session);
                        did += turn.did.len();
                        next = game.give(turn);
                    }
                }
                game.run_on();
            }
            ends.push((game.session.state_digest(), asked, did));
        }
        let [large, all, medal] = [ends[0], ends[1], ends[2]];
        assert!(large.0 == all.0 && all.0 == medal.0);
        assert!(large.1 * 2 < all.1 && medal.1 < large.1, "{ends:?}");
        assert!(large.2 > all.2, "what is not asked is told");
    }

    /// Of a month's money that is one question nothing is spent but what was shown.
    #[test]
    fn another_choice_spends_no_more_than_it_shows() {
        let Some(mut game) = begun("British Isles", 465) else {
            return;
        };
        game.bot.asks(Asks::LargeThings);
        let asked = game.go_on().unwrap();
        let first = &asked.choices[0];
        assert!(first.lines.len() > 1 || first.orders.len() > 1, "{first:?}");
        let nth = asked.choices.iter().position(|one| one.kind == Kind::ALine);
        let nth = nth.expect("a line");
        let (line, known) = (asked.choices[nth].clone(), game.session.orders().len());
        let next = game.say(&asked, Answer::Take(nth));
        assert_eq!(next, None);
        let given = stayed(&game.session, known);
        let large = |all: &[SessionOrder]| all.iter().filter(|one| is_large(one)).count();
        assert_eq!(given[..line.orders.len()], line.orders[..]);
        assert_eq!(large(&given), large(&line.orders));
    }

    /// What the player does alone the bot never does, whatever it would be for; and it does it where
    /// it may, so that this can fail.
    #[test]
    fn what_the_player_does_alone_the_bot_never_does() {
        let played = |map: &str, seed: u64, months: u32, mine: Option<Area>, rest: Who| {
            let mut game = begun(map, seed)?;
            game.bot.asks(Asks::LargeThings);
            for area in Area::ALL {
                game.bot.who(area, rest);
            }
            if let Some(mine) = mine {
                game.bot.who(mine, Who::Me);
            }
            let has = game.session.orders().len();
            for _ in 0..months {
                let mut next = game.go_on();
                while let Some(one) = next {
                    for choice in one.choices.iter().filter(|_| mine.is_some()) {
                        let all = choice.orders.iter().filter_map(Area::of);
                        // A new line comes with its train.
                        let mut all = all.filter(|area| *area != Area::Trains);
                        assert!(!all.any(|area| Some(area) == mine), "{mine:?}: {choice:?}");
                    }
                    next = game.say(&one, Answer::Take(0));
                }
                game.run_on();
            }
            Some(stayed(&game.session, has))
        };
        let areas = [
            (Area::Lines, "British Isles", 465, 62),
            (Area::Industry, "British Isles", 465, 62),
            (Area::Money, "British Isles", 465, 62),
            (Area::Trains, "British Isles", 465, 62),
            (Area::Service, "British Isles", 465, 62),
            (Area::Companies, "Britain", 462, 26),
            (Area::Goal, "Alternate USA", 465, 14),
        ];
        let is = |one: &&SessionOrder, area: Area| Area::of(one) == Some(area);
        for (area, map, seed, months) in areas {
            let Some(all) = played(map, seed, months, None, Who::Bot) else {
                return;
            };
            assert!(all.iter().any(|one| is(&one, area)), "{area:?} on {map}");
            for rest in [Who::Bot, Who::Ask] {
                let all = played(map, seed, months, Some(area), rest).unwrap();
                let count = all.iter().filter(|one| is(one, area)).count();
                if area != Area::Trains {
                    assert_eq!(count, 0, "{area:?} {rest:?}: {all:?}");
                    continue;
                }
                // The first train of each new line or station, and no more.
                let buys = |one: &&SessionOrder| matches!(one, SessionOrder::BuyTrain { .. });
                let begins = |one: &&SessionOrder| {
                    matches!(
                        one,
                        SessionOrder::BuildTrackPath(_)
                            | SessionOrder::LayTrack { .. }
                            | SessionOrder::BuildStationOnTrack { .. }
                    )
                };
                let bought = all.iter().filter(buys).count();
                assert!(bought > 0 && bought <= all.iter().filter(begins).count());
                let gives_up = |one: &SessionOrder| matches!(one, SessionOrder::RetireTrain { .. });
                assert!(!all.iter().any(gives_up));
            }
        }
    }

    /// A No can be said to a month in which a station would be built and a second train sent there:
    /// that station stands on the bot's copy alone.
    #[test]
    fn a_no_to_a_train_from_a_station_that_does_not_stand_yet() {
        let mut met = 0;
        for (map, seed) in [("Dutchlantis", 465), ("South East USA", 301)] {
            let Some(mut game) = begun(map, seed) else {
                return;
            };
            game.bot.asks(Asks::LargeThings);
            for _ in 0..90 {
                let mut next = game.go_on();
                while let Some(one) = next {
                    let open = game.bot.open.as_ref().unwrap();
                    let known = game.bot.bot.towns.len();
                    let new = |deed: &Deed| matches!(deed, Deed::Line(plan, _) if plan.ends.iter().any(|end| *end >= known));
                    let new = open
                        .pot
                        .as_ref()
                        .is_some_and(|pot| pot.deeds.iter().any(new));
                    met += usize::from(new);
                    let answer = if new { Answer::No } else { Answer::Take(0) };
                    next = game.say(&one, answer);
                }
                game.run_on();
            }
        }
        assert!(met > 0, "no such month was met");
    }

    /// Towers and sheds are service, also on a railway that a person had a hand in: they are built
    /// without a word where service is the bot's, and never asked about as trains.
    #[test]
    fn towers_and_sheds_are_service() {
        let Some(mut game) = begun("British Isles", 465) else {
            return;
        };
        let mut served = 0;
        for month in 0..72 {
            if month == 50 {
                // From here on the railway is not the bot's alone.
                let order = SessionOrder::Deal(Deal::SetDividend(10));
                game.session.apply(order).unwrap();
            }
            let known = game.session.orders().len();
            let mut next = game.go_on();
            while let Some(one) = next {
                let builds = |one: &SessionOrder| matches!(one, SessionOrder::BuildService { .. });
                assert!(!one.choices[0].orders.iter().any(builds), "{one:?}");
                next = game.say(&one, Answer::Take(0));
            }
            let builds = |one: &&SessionOrder| matches!(one, SessionOrder::BuildService { .. });
            let built = stayed(&game.session, known).iter().filter(builds).count();
            served += if month > 50 { built } else { 0 };
            game.run_on();
        }
        assert!(served > 0);
    }

    /// Where the map asks as the month turns, the month's work comes after the answer and is not
    /// lost: the game stays the bot's own.
    #[test]
    fn a_month_that_begins_with_a_question_is_worked_on() {
        let Some(mut game) = begun("Texas Tea", 465) else {
            return;
        };
        game.bot.asks(Asks::LargeThings);
        let start = game.session.clone();
        let whole = u64::from(game.session.rules().ticks_per_month);
        let mut met = false;
        let mut months = 0;
        while !met && months < 360 {
            let mut next = game.go_on();
            while let Some(one) = next {
                let clock = one.area == Area::MapQuestion && game.session.asked().is_some();
                let turns = clock && game.session.tick().is_multiple_of(whole);
                let turn = game.bot.answer(&game.session, &one.id, Answer::Take(0));
                let turn = turn.unwrap();
                met |= turns;
                assert!(!turns || turn.goes_on, "the month begins after it");
                let goes_on = turn.goes_on;
                next = game.give(turn);
                if goes_on {
                    next = game.go_on();
                }
            }
            game.run_on();
            months = (game.session.tick() / whole) as usize;
        }
        assert!(met, "no month began with a question");
        let mut count = 0;
        let told = &mut |_: &Session, _: &crate::diary::Diary| {
            count += 1;
            count < months
        };
        let (alone, _) = super::super::bot(start, "Texas Tea", 465, told).unwrap();
        game.bot.follow(&game.session.clone());
        if game.bot.step == Some(Step::Turn) {
            game.bot.work_on(Step::Turn);
        }
        assert_eq!(alone.state_digest(), game.bot.digest());
    }
}
