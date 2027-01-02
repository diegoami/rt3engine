//! A scripted player (#387): it plays a scenario from its first day to its
//! medal or its loss by a simple, fixed strategy, so that it can be told what a
//! railway earns and which medals are within reach
//! (`docs/evidence/scenario-plays-v1.md`).
//!
//! It knows what the window shows and orders what the window can order:
//!
//! - the towns, the goal and its rights ([`goal`]), the date, the company's money;
//! - where a station may stand, and what each cargo is worth at a station that is
//!   built. It learns a town's prices as a person can: it builds a station there,
//!   reads its list and takes it back, which costs nothing;
//! - what a line would cost before it is laid (the Route button's way);
//! - what each train brought on its last trips;
//! - who waits at a station for which town, and what they pay (#399);
//! - what an industry earned and costs, and what can be built (#393,
//!   `player/works.rs`).
//!
//! Where the map gives its company a railway (#420) it takes that over: its stations are
//! the stations of their towns, its trains are judged, sent elsewhere and renewed by the
//! same rules as those it bought, and what is laid is laid on. What of that railway no train
//! uses it takes down where that saves more than it costs (#425, `player/idle.rs`).
//!
//! Where its trains wait for each other it lays a second track (#427, `player/double.rs`), and
//! where the map limits how much track is laid it lays none such and keeps to the limit.
//!
//! It buys what the window sells: in a game with the locomotives of the date the
//! one that should bring most on the line it is for, in an older one the one kind
//! ([`first_train`]). A [`Style`] with another asks what that would come to.
//!
//! The strategy, in short: lay the line that should pay its cost back soonest,
//! put a train on it, repeat with what comes in; put more trains on track that
//! has goods left; tell a train that is sent for a cargo to take nothing else where that
//! is loaded; send trains that earn little elsewhere; keep money for what
//! the goal asks as its date comes near; borrow for a line that brings twice the interest,
//! and repay when nothing is left to build; put its own money into shares (#403,
//! `player/bank.rs`); buy other companies that pay, or all of them where the goal asks for
//! that (#433, `player/buyout.rs`); buy industry with what no line wants, and
//! build what the goal asks for where too little is made; stop building where cash is the goal
//! and a line could not pay for itself in time.

mod bank;
mod branch;
mod buyout;
mod choices;
mod double;
mod first;
mod handed;
mod idle;
mod joined;
pub(crate) mod kept;
mod makers;
pub(crate) mod mirrored;
mod month;
mod places;
mod services;
pub mod shunned;
mod sight;
mod stops;
mod telling;
pub mod together;
mod together_kept;
mod wire;
mod works;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

use crate::session_cmd::{new_map_session, route_order};
use engine::bridge::{PIECE, SUSPENSION_YEAR};
use engine::carriage::{CargoChoice, Goods};
use engine::market::Offer;
use engine::money::Loss;
use engine::prices::Prices;
use engine::pull::{mean_age, older, Slopes};
use engine::rules::{Standing, Verdict};
use engine::session::{Outcome, Refusal, Session, SessionOrder, StationSize, TimedOrder};
use engine::territory::Way;
use engine::track::{distance, TrackWorld, STATION_TRACK_HALF_LENGTH, TERRAIN_CELL_UNITS};
use rt3_kit::events::kind::{Action, Measure, Period, TrainClass};
use rt3_kit::events::scenario::{Comparison, EffectList, Operand};

use crate::diary::Diary;
use crate::goal::{goal_to_play, Goal, Want, What};
use crate::offers::offers;
use engine::schedule::Consist;
pub use handed::why_not;
use serde_json::{json, Value};
use sight::Sight;
pub(crate) use sight::{BOT_OTHERS, BOT_VERSION};
use std::time::{Duration, Instant};
use together::Area;

/// Read-only inputs for additional monthly policies. No RNG state or hidden events.
pub struct Observation {
    pub month: u32,
    pub cash: f64,
    pub personal_cash: Option<i64>,
    pub share_price: Option<i64>,
    pub objective: String,
    pub towns: Vec<String>,
}
/// Return ordinary player orders. The engine validates them in their given order.
pub trait Controller {
    fn orders(&mut self, view: &Observation) -> Vec<SessionOrder>;
}

/// Example controller that makes a small purchase using personal savings.
pub struct Investor;
impl Controller for Investor {
    fn orders(&mut self, view: &Observation) -> Vec<SessionOrder> {
        match (view.personal_cash, view.share_price) {
            (Some(cash), Some(price)) if price > 0 && cash / 2000 >= price => {
                vec![SessionOrder::Deal(engine::money::Deal::BuyShares(1000))]
            }
            _ => vec![],
        }
    }
}
#[derive(Default)]
pub struct Options<'a> {
    pub controller: Option<&'a mut dyn Controller>,
    pub ordinary: bool,
    pub trace: bool,
    /// Legacy research only. Inspect hidden choice costs as in play_scenarios.
    pub research_choices: bool,
    /// Who is told after every month that was played, with the diary so far; the play ends
    /// where it answers no.
    pub told: Option<Listener<'a>>,
    /// What another game refused and it leaves alone.
    pub shunned: Vec<shunned::Shunned>,
    /// The bot is made anew each month from what it wrote down: a trial of that.
    pub anew: bool,
    /// It plays by the mirror: it thinks on a copy of the game as it stands on the last day of
    /// each month, as a save would have it, and its orders are carried over (`mirrored.rs`).
    pub mirrored: bool,
    /// It goes on with a railway that a person built, from any day of a month (`handed.rs`).
    pub handed: bool,
}

/// Looks on while a game is played, and changes nothing of it.
pub type Listener<'a> = &'a mut dyn FnMut(&Session, &[Value]) -> bool;

const TICKS_A_YEAR: f64 = 360.0;
/// The ticks a train stands at a stop, as the window's trains do.
const DWELL: u64 = 5;
/// The longest a play is watched, in months: past every date the maps name.
const MONTHS: u32 = 1_200;
/// The years before a goal's date in which it is worked on with all there is.
const NEAR: f64 = 8.9;
/// The age from which a locomotive may be replaced by a better one.
const RENEWED: i32 = 8;

/// The most trains one person looks after, declared.
pub const MOST_TRAINS: usize = 60;
/// What a further train on track that is there should bring in a year.
const WORTH_A_TRAIN: f64 = 40_000.0;
/// The years a locomotive is kept in its plans, and the numbers of cars it weighs, in a
/// game where locomotives differ in pull.
const YEARS_KEPT: i32 = 10;
const TRAINS_OF: [usize; 3] = [4, 6, 8];
/// The minutes of a year.
const MINUTES_A_YEAR: f64 = 12.0 * 40_320.0;

/// What the player buys, where it is not what the window sells at its price.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Style {
    /// This locomotive alone, while it is on sale; in an older game whatever it is.
    pub locomotive: Option<String>,
    /// Another number of cars.
    pub cars: Option<usize>,
    /// Another price of a unit of track than the engine declares.
    pub track: Option<f64>,
    /// Fewer trains, or more, than [`MOST_TRAINS`] to look after.
    pub trains: Option<usize>,
}

/// The company at the end of a year.
#[derive(Debug, Clone, PartialEq)]
pub struct Year {
    pub year: i32,
    pub cash: f64,
    pub book_value: f64,
    pub trains: usize,
    pub stations: usize,
    /// Brought in this year.
    pub loads: f64,
    /// Of trains and of industry.
    pub revenue: f64,
    /// Of the revenue, what passengers, mail and troops paid.
    pub express: f64,
    /// Of the revenue, what the company's industry earned.
    pub industry: f64,
    /// Running costs and upkeep of this year.
    pub costs: f64,
    /// Paid for track, stations and trains this year.
    pub built: f64,
    /// Owed on bonds, the price of a share, and what the player is worth; 0 in a game
    /// without them.
    pub debt: f64,
    pub share_price: i64,
    pub net_worth: i64,
    /// Miles of track, and the mean speeds in miles an hour since the founding of all
    /// that was hauled, of passengers, mail and troops, and of goods.
    pub miles: usize,
    pub speeds: [f64; 3],
}

/// A whole play.
#[derive(Debug)]
pub struct Play {
    pub map: String,
    pub seed: u64,
    pub start: i32,
    pub years: Vec<Year>,
    pub outcome: Outcome,
    /// How each condition of the medal it went for stood in the last month.
    pub steps: Vec<(String, bool)>,
    /// The loads of each cargo and the dollars they were paid, over the whole play.
    pub goods: BTreeMap<String, (f64, f64)>,
    /// The part of all its trains' time spent waiting for another train to pass.
    pub waiting: f64,
    /// What it did, for a reader.
    pub diary: Vec<String>,
    pub decisions: Vec<Value>,
    /// The stations it put at industry, and what its trains hauled for some.
    pub stops: Value,
    pub simulation: Duration,
    pub session: Session,
}

impl Play {
    /// How it ended, in words. It ends with the company, and is lost then, though the scenario
    /// would go on (`money` 6): `lost its company in January 1881`.
    pub fn ended(&self) -> String {
        match (self.outcome, self.session.company_lost_on()) {
            (Outcome::Pending, Some(date)) => format!("lost its company in {date}"),
            (outcome, _) => outcome.describe(),
        }
    }

    pub fn orders(&self) -> &[TimedOrder] {
        self.session.orders()
    }
}

/// Passengers, mail or troops of a town that want to go to another.
#[derive(Debug, Clone)]
struct Heading {
    cargo: String,
    to: usize,
    loads: f64,
    /// Dollars a load for the whole way.
    fare: f64,
}

/// A town as the player knows it.
#[derive(Debug, Clone)]
struct Town {
    name: String,
    at: [f64; 2],
    /// Its goods when they were looked at last, and who waited there for a train.
    goods: Vec<Goods>,
    travellers: Vec<Heading>,
    /// The player's station, by its id.
    station: Option<usize>,
    /// No station can stand here.
    shut: bool,
    /// The territory whose rights it takes, and their price.
    closed: Option<(i32, f64)>,
    /// The loads of each cargo that industry in reach of its station makes in a year.
    made: Vec<(String, f64)>,
    /// It is no town but a station at an industry by the bot's own track (`stops.rs`): which.
    works: Option<usize>,
}

/// A train and where it was sent.
#[derive(Debug, Clone)]
struct Service {
    train: usize,
    ends: [usize; 2],
    since: u64,
    earned: Vec<(u64, f64)>,
    /// By the train's own account: when it was read, and what had come in and been paid for
    /// the train since the reading before.
    account: Vec<(u64, f64, f64)>,
    /// The account of the year as it stood then.
    stood: (f64, f64),
    /// It was sent here because it left too little elsewhere.
    moved: bool,
    /// What its plan said it would bring in a year, before any cost.
    hoped: f64,
    /// It hauls a cargo the goal asks for, and so many loads a year of it, as far
    /// as was seen. Where that is loaded it takes nothing else, in a game where a
    /// train can be told so.
    asked: Option<(String, f64)>,
}

/// The land of a place that lies in open water, in [`Player::lands`].
const SEA: usize = usize::MAX;

/// Something to build or buy.
#[derive(Debug, Clone, Copy)]
struct Plan {
    ends: [usize; 2],
    /// What it should cost.
    cost: f64,
    /// What it should bring in a year, all of its costs taken off, and before that.
    net: f64,
    gross: f64,
    /// What it should haul in a year of the cargo that is asked for.
    loads: f64,
    /// The two are on the same track already.
    joined: bool,
    /// The locomotive that is best for it, among those on sale, with how many cars, and its
    /// price.
    engine: usize,
    cars: usize,
    price: f64,
}

impl Plan {
    fn return_per_dollar(&self) -> f64 {
        self.net / self.cost
    }
}

/// What the company has to grow with in a month.
#[derive(Debug, Clone, Copy)]
struct Room {
    most: f64,
    /// What is put by for the goal's work, and may be used by what brings it back in time.
    lent: f64,
    /// The years that are left.
    left: f64,
    /// The goal asks for cash.
    cash: bool,
    /// With all the trains that one person looks after: the one that has to go for another, and
    /// what it brought.
    least: Option<(usize, f64)>,
}

impl Room {
    fn least_brought(&self) -> f64 {
        self.least.map_or(0.0, |(_, brought)| brought.max(0.0))
    }

    /// Whether what a plan costs is there and comes back in time.
    fn in_time(&self, plan: &Plan) -> bool {
        let gain = plan.net / plan.cost;
        let back = plan.net * (self.left - 0.5) * 0.5 > plan.cost;
        if plan.cost > self.most && !back {
            return false;
        }
        if plan.joined && plan.net < WORTH_A_TRAIN {
            return false;
        }
        match self.cash {
            true => gain > 0.12 && back,
            false => gain > 0.12 && self.left > 1.5,
        }
    }
}

/// Capture the best unchosen plan using the same ordering as the selection.
fn best_investment(
    plans: impl Iterator<Item = Plan>,
    record_alternative: bool,
) -> (Option<Plan>, Option<Plan>) {
    let compare = |a: &Plan, b: &Plan| a.return_per_dollar().total_cmp(&b.return_per_dollar());
    let mut alternative = None;
    let best = plans.max_by(|a, b| {
        let ordering = compare(a, b);
        if record_alternative {
            let other = if ordering.is_gt() { b } else { a };
            if alternative.is_none_or(|prior| !compare(other, &prior).is_lt()) {
                alternative = Some(*other);
            }
        }
        ordering
    });
    (best, alternative)
}

/// A line between two towns that is not laid, with its slopes and its length.
type Lie = Rc<(Slopes, f64)>;
/// A train over such a line: the towns, the locomotive and its age, the cars and the bits
/// of what each weighs.
type Trip = ([usize; 2], String, i32, usize, u64);

/// How the trains on sale this month would go over the lines between towns, by the place of
/// the locomotive in the list and of the number of cars: one look a line in place of one a
/// train. All comes from [`Player::runs`], and is empty where that was not asked yet.
#[derive(Clone, Default)]
struct Rows {
    /// The locomotives on sale, the numbers of cars and the bits of what each weighs.
    of: (Vec<String>, Vec<usize>, u64),
    lines: HashMap<[usize; 2], Vec<Option<(f64, f64)>>>,
}

#[derive(Clone)]
struct Player {
    session: Session,
    /// What went before this session, where the game goes on from one save to the next.
    past: kept::Past,
    /// The session is of a save, which tells nothing of single trips.
    of_a_save: bool,
    /// What it reckons where a person sees nothing; none for one that sees all.
    sight: Option<Sight>,
    style: Style,
    /// Whether every line begins at track of its own, and a station comes with the line that
    /// leads to it (`joined.rs`).
    binds: bool,
    /// Whether it looks at several places for a station: where houses stand in the way of
    /// track (`places.rs`).
    looks_further: bool,
    /// Which of the places for a station it takes, for the towns where it is not the nearest.
    place: BTreeMap<usize, usize>,
    /// Whether something was refused for its price since the last try of a line began.
    short_of_money: bool,
    /// It looks for trains for lines that a person laid, which may be of any length.
    finishes: bool,
    /// How many builds the line laid last was, to take it back.
    with_line: usize,
    /// Whether a line that is not kept takes its new stations with it: version 10
    /// (`docs/evidence/bot-stations-v1.md`).
    leaves_nothing: bool,
    /// Whether a new line may leave its own track anywhere (`branch.rs`): version 11.
    branches_off: bool,
    /// Whether it puts stations at industry by its own track (`stops.rs`): version 12.
    stops_at_works: bool,
    /// Whether it reckons with what industry makes, and not with what lies there alone
    /// (`makers.rs`): version 13.
    knows_makers: bool,
    /// Whether it reckons that prices come together where trains run: version 14.
    gains_fade: bool,
    /// Whether it compares the places for a station by one search to all of them (`places.rs`).
    looks_outward: bool,
    /// The first line of all, for the record.
    first_line: Option<first::First>,
    /// Every new line with what it was to bring and what came, for the record.
    lines: Vec<first::Line>,
    /// Nobody who travels counts in what is reckoned now.
    goods_alone: bool,
    /// The industries as their cards were read last, and when that was.
    makers: (u64, Vec<makers::Maker>),
    /// Those it could build, and the month it looked in.
    stops: (Option<u32>, Vec<stops::Stop>),
    /// What those that it built brought, and what its trains haul for industry: for the record.
    told_stops: Vec<stops::Told>,
    haul: stops::Haul,
    /// The game, and how many decisions were told, before houses were taken down for the last
    /// line, where that may have to be taken back.
    before_houses: Option<(Rc<Session>, usize)>,
    /// The same before whatever is tried now, where an undo may be refused.
    before_trial: Option<(Rc<Session>, usize)>,
    /// What is on sale this month.
    offers: Vec<Offer>,
    /// What track has cost, and the straight distance it was laid over.
    laid: [f64; 2],
    towns: Vec<Town>,
    services: Vec<Service>,
    /// What another game refused; nothing in a game of its own.
    shuns: shunned::Shuns,
    /// Where the stations stood that it wrote of, for those that an event took away.
    stood: BTreeMap<usize, [f64; 2]>,
    /// Pairs of towns that no line was found for.
    apart: BTreeSet<[usize; 2]>,
    /// The month in which the whole map was searched for a way between two towns, for the look
    /// in haste had found none.
    searched: BTreeMap<[usize; 2], u32>,
    /// The month in which it last tried to make room for a station at a town that is full.
    made_room: BTreeMap<usize, u32>,
    /// What a line of those cost that was laid and taken back for its price alone.
    dear: BTreeMap<[usize; 2], f64>,
    /// Pairs a line was not laid between for want of track the map lets it lay, and how much
    /// there was then.
    short: BTreeMap<[usize; 2], usize>,
    /// How many pieces of track it keeps for a line the goal asks for.
    kept_back: usize,
    /// What track the map still let it lay as its last month's work was done, and how much
    /// more it was given since the start.
    let_lay: (Option<usize>, usize),
    /// Where trains waited for another in the last year, one for each month's look, and in
    /// which month.
    waits: Vec<(u32, [f64; 2])>,
    /// The land each town lies on, as the map shows it.
    lands: Vec<usize>,
    /// The rights it had when it last looked round.
    held: Vec<bool>,
    /// The date of the goal is near, and it no longer looks for cheaper ways.
    hurries: bool,
    diary: Vec<String>,
    trace: bool,
    visible_only: bool,
    /// The opt-in objective player plans from the public objective pane.
    visible_objectives: bool,
    feed_existing_factories: bool,
    preferred_answer: Option<String>,
    decisions: Vec<Value>,
    simulation: Duration,
    trips_seen: u64,
    start: i32,
    goods: BTreeMap<String, (f64, f64)>,
    /// How many loads of each kind the goal counts had come a year ago, by the
    /// condition's place in the goal.
    came: BTreeMap<usize, Vec<f64>>,
    /// Trains seen waiting and trains seen, once a month.
    seen: [u64; 2],
    /// What stations and track had cost at the last year's end.
    stood_at: f64,
    /// The works it built, the cargo of the goal each is for, and since when; and
    /// the towns with no room for more.
    works: Vec<(usize, String, u64)>,
    full: BTreeSet<usize>,
    /// The towns whose works make for the goal, and the territory it counts in.
    kept: BTreeMap<usize, i32>,
    /// The straight lines between towns that were looked at, and how trains would go over
    /// them.
    lies: RefCell<BTreeMap<[usize; 2], Lie>>,
    runs: RefCell<HashMap<Trip, (f64, f64)>>,
    rows: RefCell<Rows>,
    /// Between which towns an electric locomotive can run, as the track was when it was
    /// looked at.
    wires: RefCell<BTreeMap<[usize; 2], bool>>,
    /// What of the railway the map had no train used at the last two quarters' ends, the
    /// older one first.
    idle: [BTreeSet<idle::Thing>; 2],
    /// The lines that a person laid for which it looked for a train, each once.
    tried_lines: BTreeSet<[usize; 2]>,
    /// What it knows of somebody who plays along (`together.rs`); nothing when it plays alone.
    beside: together::Beside,
}

/// Plays a scenario of the installation from its first day.
pub fn play(root: &Path, map: &str, seed: u64, style: &Style) -> Result<Play, String> {
    let mut session = new_map_session(root, map, MONTHS, seed, true)?;
    if style.track.is_some() && session.market().is_some() {
        return Err(format!(
            "{map} has the original's prices of track, not one a unit"
        ));
    }
    if let (Some(track), Some(prices)) = (style.track, session.prices().cloned()) {
        let track_per_unit = track;
        let prices = Prices {
            track_per_unit,
            ..prices
        };
        session = session
            .with_prices(prices)
            .ok_or("this price of track cannot be used")?;
    }
    play_on(session, map, seed, style)
}

/// Plays a game from where it is, which its maker names. It needs costs, goods and
/// several trains.
pub fn play_on(session: Session, map: &str, seed: u64, style: &Style) -> Result<Play, String> {
    controlled(
        session,
        map,
        seed,
        style,
        Options {
            research_choices: true,
            ..Options::default()
        },
    )
}
pub fn controlled(
    session: Session,
    map: &str,
    seed: u64,
    style: &Style,
    options: Options<'_>,
) -> Result<Play, String> {
    controlled_with_objectives(session, map, seed, style, options, Planning::Scripted, None)
}

/// The bot's first months from where a game is: the game after them, and what it wrote.
pub(crate) fn bot_for(session: Session, months: u32) -> Result<(Session, Vec<Value>), String> {
    let mut left = months;
    let mut told = |_: &Session, _: &[Value]| {
        left = left.saturating_sub(1);
        left > 0
    };
    let options = Options {
        trace: true,
        told: Some(&mut told),
        ..Options::default()
    };
    let (style, how) = (Style::default(), Planning::Objective);
    let play = controlled_with_objectives(session, "a save", 0, &style, options, how, None)?;
    Ok((play.session, play.decisions))
}

/// Plays a new game as `experiment run --controller objective` does: by what a person sees in
/// the window. A game that has begun already it goes on with. `told` looks on after every
/// month, and stops the play with a no. The game at its end, and the whole diary.
pub fn bot(
    session: Session,
    map: &str,
    seed: u64,
    told: &mut dyn FnMut(&Session, &Diary) -> bool,
) -> Result<(Session, Diary), String> {
    let handed = !session.orders().is_empty() || session.tick() > 0;
    let mut diary = Diary::default();
    let mut listen = |session: &Session, written: &[Value]| {
        diary.go_on(written);
        told(session, &diary)
    };
    let options = Options {
        trace: true,
        told: Some(&mut listen),
        handed,
        ..Options::default()
    };
    let style = Style::default();
    let play = controlled_with_objectives(
        session,
        map,
        seed,
        &style,
        options,
        Planning::Objective,
        None,
    )?;
    diary.go_on(&play.decisions);
    Ok((play.session, diary))
}

pub(crate) enum Planning {
    Scripted,
    /// By what a person sees in the original's windows: the bot whose wins count.
    Objective,
    /// The same bot with all the session has, as it was at first; for comparison alone.
    ObjectiveSeeing,
    /// Another version of it, by its number: one that was in use before, or that is on trial.
    ObjectiveOf(u32),
    Freight,
}

pub(crate) fn controlled_with_objectives(
    session: Session,
    map: &str,
    seed: u64,
    style: &Style,
    options: Options<'_>,
    planning: Planning,
    preferred_answer: Option<&str>,
) -> Result<Play, String> {
    if options.controller.is_none()
        && (!session.has_freight() || session.prices().is_none() || !session.has_several_trains())
    {
        return Err(format!(
            "{map} has no goods, prices or second train; the player needs them"
        ));
    }
    if options.ordinary
        && (session.prices().is_none()
            || session.personal_standings().len() < 2
            || session.net_worth().is_none())
    {
        return Err(
            "unsupported: ordinary games require costs, personal finances and rival players".into(),
        );
    }
    let start = session.date().map_or(0, |date| date.year as i32);
    let mut player = Player::new(session, style.clone(), start);
    player.trace = options.trace;
    player.shuns = shunned::Shuns(options.shunned.clone());
    player.visible_only = !options.research_choices;
    player.visible_objectives = !matches!(planning, Planning::Scripted);
    // Where no station can be built to look, every one of them reckons as a person does.
    let version = match planning {
        Planning::Objective => BOT_VERSION,
        Planning::ObjectiveOf(version) => version,
        _ => 0,
    };
    if version > 0 || player.binds {
        player.sight = Some(Sight::new(player.towns.len()));
    }
    player.feed_existing_factories = matches!(planning, Planning::Freight);
    player.play_as(version);
    player.preferred_answer = preferred_answer.map(str::to_owned);
    let (years, steps) = match options.mirrored {
        true => player.run_mirrored(),
        false => player.run(options),
    };
    let stops = player.record_of_stops();
    Ok(Play {
        map: map.to_string(),
        seed,
        start,
        years,
        outcome: player.session.outcome(),
        steps,
        goods: player.goods,
        waiting: player.seen[0] as f64 / player.seen[1].max(1) as f64,
        stops,
        diary: player.diary,
        decisions: player.decisions,
        simulation: player.simulation,
        session: player.session,
    })
}

/// The year the scenario ends in by what the window says of its medals: the one it goes for,
/// else the first year another names, for then it is decided as well. `None` where no medal
/// names a year that is still to come.
fn end_shown(goal: &Goal, year: i32) -> Option<i32> {
    let decided = goal.decided.filter(|decided| *decided >= year);
    goal.first_year.or(goal.last_year).or(decided)
}

/// How much longer than it should be a line can come out, for the track kept for it.
const LONGER: f64 = 1.15;
/// So many years before the date a line that the map's limit holds up should stand: the trains
/// that the goal asks for beside it take their time.
const READY: f64 = 3.0;

/// What has to be kept of the track the map lets the player lay for a line of so many pieces,
/// `left` years before it is wanted, where the map gives `a_year` more: what will not come in
/// time.
fn held_for(pieces: usize, a_year: f64, left: f64) -> usize {
    let comes = a_year * (left - READY).max(0.0);
    (pieces as f64 * LONGER - comes).max(0.0).round() as usize
}

/// The largest region that is taken for one place, in cells of the map.
const SMALL_REGION: usize = 400;

/// The small territories that hold no town, with their middles.
fn regions(session: &Session) -> Vec<(String, [f64; 2])> {
    let Some(map) = session.territories() else {
        return Vec::new();
    };
    let middle = |cell: usize| (cell as f64 + 0.5) * TERRAIN_CELL_UNITS;
    let mut sizes: BTreeMap<i32, usize> = BTreeMap::new();
    let (cols, rows) = map.size();
    for (col, row) in (0..rows).flat_map(|row| (0..cols).map(move |col| (col, row))) {
        if let Some(id) = map.counted_at([middle(col), middle(row)]) {
            *sizes.entry(id).or_default() += 1;
        }
    }
    let empty = |id: i32| {
        !session
            .places()
            .iter()
            .any(|one| map.counted_at(one.at) == Some(id))
    };
    let small = sizes
        .into_iter()
        .filter(|(_, cells)| *cells <= SMALL_REGION);
    small
        .filter(|(id, _)| empty(*id))
        .filter_map(|(id, _)| Some((map.get(id)?.name.clone(), map.middle(id)?)))
        .collect()
}

/// So much of a cargo that gains so many dollars a load by a trip.
#[derive(Debug, Clone, PartialEq)]
struct Lot<'a> {
    cargo: &'a str,
    gain: f64,
    loads: f64,
    /// So many more come in a year, that nobody fetches yet.
    a_year: f64,
    /// So many industry in reach makes in a year, where that is known.
    made: f64,
    /// What part of its gain a load has left from the second year on.
    lasts: f64,
}

impl Lot<'_> {
    /// How many come in a year for a train that calls so often: what lies there each time, but no
    /// more than is made (`docs/evidence/bot-yield-v1.md`). Where nobody makes it, as before.
    fn comes(&self, trips: f64) -> f64 {
        self.a_year.max(self.made.min(self.loads * trips))
    }
}

/// *Measured*: a year after the first train ran between two stations a load of goods gains half of
/// what it gained on the first day, over 4,341 gains on 34 maps, and less after that; but other
/// goods come to gain meanwhile (`docs/evidence/bot-yield-v1.md`).
const LASTS: f64 = 0.5;

/// The weeks of a year.
const WEEKS_A_YEAR: f64 = 48.0;
/// The part of a pile of goods that spoils in a year.
const SPOILS: f64 = 0.3;

/// How much of a cargo comes in a year to a place where so much lies and nobody fetches it: as
/// much as is lost. Passengers wait 72 weeks, mail 62 and troops 102 (`express-v1.md`), and
/// goods spoil.
fn comes_a_year(cargo: &str, lies: f64) -> f64 {
    let part = match cargo {
        "Passengers" => WEEKS_A_YEAR / 72.0,
        "Mail" => WEEKS_A_YEAR / 62.0,
        "Troops" => WEEKS_A_YEAR / 102.0,
        _ => SPOILS,
    };
    lies * part
}

/// What so many cars haul in a year of what there is, the dearest first, once others have
/// taken theirs before them.
fn haul(lots: &[Lot<'_>], there: impl Fn(&Lot<'_>) -> f64, before: f64, cars: f64) -> f64 {
    let mut lots: Vec<&Lot> = lots.iter().collect();
    lots.sort_by(|a, b| b.gain.total_cmp(&a.gain).then(a.cargo.cmp(b.cargo)));
    let (mut before, mut cars, mut value) = (before, cars, 0.0);
    for lot in lots {
        let mut left = there(lot);
        let theirs = left.min(before);
        before -= theirs;
        left -= theirs;
        let taken = left.min(cars);
        cars -= taken;
        value += taken * lot.gain;
    }
    value
}

/// The goods at one place that are worth more at another.
fn lots<'a>(from: &'a [Goods], to: &[Goods]) -> Vec<Lot<'a>> {
    let there: BTreeMap<&str, i32> = to
        .iter()
        .map(|one| (one.cargo.as_str(), one.price))
        .collect();
    let gains = from.iter().filter_map(|one| {
        let gain = f64::from(there.get(one.cargo.as_str())? - one.price);
        (gain > 1_500.0 && one.loads >= 0.5).then_some(Lot {
            cargo: &one.cargo,
            gain,
            loads: one.loads,
            a_year: comes_a_year(&one.cargo, one.loads),
            made: 0.0,
            lasts: 1.0,
        })
    });
    gains.collect()
}

/// At which end more of a cargo waits, if any does.
fn source_of(waits: &[Vec<Lot>; 2], cargo: &str) -> Option<usize> {
    let found = [0, 1].map(|end| {
        let lot = waits[end].iter().find(|lot: &&Lot| lot.cargo == cargo);
        lot.map_or(0.0, |lot| lot.loads)
    });
    let source = usize::from(found[1] > found[0]);
    (found[source] > 0.0).then_some(source)
}

/// What a train of so many cars takes on of what there is, and what it gains, before
/// the easy level's factor: the dearest gains first, as the loading does it.
fn load(mut found: Vec<Lot>, cars: usize, asked: Option<&str>) -> (f64, f64) {
    let (mut value, mut loads) = (0.0, 0.0);
    for _ in 0..cars {
        let worth = |one: &Lot| one.gain * one.loads.min(1.0);
        let best = found.iter_mut().filter(|one| one.loads >= 0.5);
        let best = best.max_by(|a, b| worth(a).total_cmp(&worth(b)).then(b.cargo.cmp(a.cargo)));
        let Some(best) = best else {
            break;
        };
        let taken = best.loads.min(1.0);
        value += best.gain * taken;
        best.loads -= taken;
        if asked == Some(best.cargo) {
            loads += taken;
        }
    }
    (value, loads)
}

/// Makes the stations of a railway that is taken over those of their towns, the first of each,
/// and its trains services, but for those that are known: each as if it ran between the two
/// of its stops that lie furthest apart.
fn taken_over(session: &Session, towns: &mut [Town], known: &BTreeSet<usize>) -> Vec<Service> {
    for station in session.built_stations() {
        let served = towns
            .iter_mut()
            .find(|town| station.serves.first() == Some(&town.name));
        if let Some(town) = served {
            town.station.get_or_insert(station.id);
        }
    }
    let trains = session.trains().into_iter();
    let new = trains.filter(|train| !known.contains(&train.id));
    let services = new.filter_map(|train| {
        let stops = &train.route?.1.stops;
        let called: BTreeSet<usize> = (stops.iter())
            .filter_map(|stop| {
                let mut all = towns.iter();
                all.position(|town| town.station == Some(stop.station.slot))
            })
            .collect();
        let pairs = called
            .iter()
            .flat_map(|a| called.iter().map(move |b| [*a, *b]));
        let away = |[a, b]: &[usize; 2]| distance(towns[*a].at, towns[*b].at);
        let ends = pairs
            .filter(|[a, b]| a < b)
            .max_by(|a, b| away(a).total_cmp(&away(b)))?;
        Some(Service {
            train: train.id,
            ends,
            since: 0,
            earned: Vec::new(),
            account: Vec::new(),
            stood: (0.0, 0.0),
            moved: false,
            hoped: 0.0,
            asked: None,
        })
    });
    services.collect()
}

/// The trips that a session tells of; none for one of a save.
fn told_of_trips(session: &Session, of_a_save: bool) -> &[engine::session::TripReceipt] {
    match of_a_save {
        true => &[],
        false => session.trip_receipts(),
    }
}

impl Player {
    fn new(session: Session, style: Style, start: i32) -> Player {
        let town = |name: &str, at| Town {
            name: name.to_string(),
            at,
            goods: Vec::new(),
            travellers: Vec::new(),
            station: None,
            shut: false,
            closed: None,
            works: None,
            made: Vec::new(),
        };
        let places = session.places().iter();
        let mut towns: Vec<Town> = places.map(|place| town(&place.name, place.at)).collect();
        // A small region without a town, which the map outlines, is a place too.
        for (name, at) in regions(&session) {
            towns.push(town(&name, at));
        }
        // The railway the company starts with: the first station of each town, and the
        // trains, each as if it ran between the two of its stops that lie furthest apart.
        let services = taken_over(&session, &mut towns, &BTreeSet::new());
        Player {
            past: kept::Past::default(),
            of_a_save: false,
            sight: None,
            binds: session.build_bars().apart,
            looks_further: session.has_obstacles(),
            place: BTreeMap::new(),
            short_of_money: false,
            finishes: false,
            with_line: 1,
            leaves_nothing: false,
            branches_off: false,
            stops_at_works: false,
            knows_makers: false,
            gains_fade: false,
            looks_outward: false,
            first_line: None,
            lines: Vec::new(),
            goods_alone: false,
            makers: (0, Vec::new()),
            stops: (None, Vec::new()),
            told_stops: Vec::new(),
            haul: stops::Haul::default(),
            before_houses: None,
            before_trial: None,
            offers: Vec::new(),
            laid: [0.0; 2],
            session,
            style,
            towns,
            services,
            shuns: shunned::Shuns::default(),
            stood: BTreeMap::new(),
            apart: BTreeSet::new(),
            searched: BTreeMap::new(),
            made_room: BTreeMap::new(),
            dear: BTreeMap::new(),
            short: BTreeMap::new(),
            kept_back: 0,
            let_lay: (None, 0),
            waits: Vec::new(),
            lands: Vec::new(),
            held: Vec::new(),
            hurries: false,
            diary: Vec::new(),
            trace: false,
            visible_only: false,
            visible_objectives: false,
            feed_existing_factories: false,
            preferred_answer: None,
            decisions: Vec::new(),
            simulation: Duration::ZERO,
            trips_seen: 0,
            start,
            goods: BTreeMap::new(),
            came: BTreeMap::new(),
            seen: [0; 2],
            stood_at: 0.0,
            works: Vec::new(),
            full: BTreeSet::new(),
            kept: BTreeMap::new(),
            lies: RefCell::default(),
            runs: RefCell::default(),
            rows: RefCell::default(),
            wires: RefCell::default(),
            idle: Default::default(),
            tried_lines: BTreeSet::new(),
            beside: together::Beside::default(),
        }
    }

    /// The bot that is in use, as [`bot`] plays it.
    fn in_use(session: Session, style: Style) -> Player {
        let start = session.date().map_or(0, |date| date.year as i32);
        let mut player = Player::new(session, style, start);
        player.sight = Some(Sight::new(player.towns.len()));
        player.become_the_one_in_use();
        player
    }

    fn become_the_one_in_use(&mut self) {
        self.trace = true;
        self.visible_only = true;
        self.visible_objectives = true;
        self.play_as(BOT_VERSION);
    }

    /// The company by year, and how the goal stood in the last month before it
    /// was decided.
    fn run(&mut self, mut options: Options<'_>) -> (Vec<Year>, Vec<(String, bool)>) {
        let scripted = options.controller.is_none();
        match scripted {
            true => self.start(options.handed),
            false => self.answer(),
        }
        // One that is handed over begins on any day, and its months turn with the game's.
        let whole = u64::from(self.session.rules().ticks_per_month);
        let mut left = whole;
        if options.handed {
            left = mirrored::to_the_month(&self.session);
        }
        let mut years: Vec<Year> = Vec::new();
        let mut at = self.sums();
        let mut steps = Vec::new();
        while !self.session.finished()
            && (if options.ordinary {
                self.session.company_lost().is_none()
            } else {
                // Its play ends with its company too: it founds no other yet.
                self.session.outcome() == Outcome::Pending && self.session.company_lost().is_none()
            })
        {
            if let Some(policy) = options.controller.as_deref_mut() {
                let view = Observation {
                    month: self.session.month(),
                    cash: self.cash(),
                    personal_cash: self.session.purse().map(|p| p.cash),
                    share_price: self.session.share_price(),
                    objective: goal_to_play(&self.session).unwrap_or_default().objective,
                    towns: self
                        .session
                        .places()
                        .iter()
                        .map(|p| p.name.clone())
                        .collect(),
                };
                for order in policy.orders(&view) {
                    if !matches!(
                        order,
                        SessionOrder::SetHorizon { .. } | SessionOrder::AnswerChoice { .. }
                    ) {
                        let _ = self.order(order);
                    }
                }
            } else {
                if options.handed {
                    self.look_at_what_is_handed();
                    self.send_who_stands();
                    self.serve_what_is_handed();
                    self.finish_the_lines();
                }
                self.work_a_month(options.ordinary);
                if options.anew {
                    self.begin_anew();
                }
            }
            let year = self.year();
            self.wait(left.saturating_sub(1));
            left = whole;
            if let Some(goal) = goal_to_play(&self.session) {
                steps = goal.steps;
            }
            // A year's account ends with the year.
            if scripted {
                self.read_accounts();
                self.learn();
            }
            self.wait(1);
            if scripted {
                self.read_accounts();
                self.read_receipts();
                if self.year() == SUSPENSION_YEAR as i32 && year < self.year() {
                    self.look_at_the_sea();
                }
                self.look_again(year);
            }
            if self.year() != year
                || self.session.finished()
                || (!options.ordinary && self.session.outcome() != Outcome::Pending)
                || self.session.company_lost().is_some()
            {
                let now = self.sums();
                years.push(self.close(year, at, now));
                at = now;
            }
            if let Some(told) = options.told.as_deref_mut() {
                if !told(&self.session, &self.decisions) {
                    break;
                }
            }
        }
        if let Some(loss) = self.session.company_lost() {
            self.note(match loss {
                Loss::WoundUp => "its creditors wound the company up".to_string(),
                Loss::Dismissed => "its shareholders dismissed the player".to_string(),
            });
        }
        (years, steps)
    }

    /// The first look of all, at a game or at what is handed over.
    fn start(&mut self, handed: bool) {
        self.answer();
        if handed {
            self.know_its_stations();
        }
        self.look_round();
        self.look_at_the_sea();
        if handed {
            self.take_it_over();
        }
    }

    /// Puts a bot in its place that knows what it wrote down and no more. Only what it was told
    /// to be, and what it wrote for others, goes with it.
    fn begin_anew(&mut self) {
        let kept = serde_json::from_str(&self.keep().to_string()).expect("it was just written");
        let again = Player::again(self.session.clone(), self.style.clone(), &kept, true);
        self.become_it(again.expect("its own memory"));
    }

    fn become_it(&mut self, mut again: Player) {
        again.trace = self.trace;
        again.visible_only = self.visible_only;
        again.visible_objectives = self.visible_objectives;
        again.feed_existing_factories = self.feed_existing_factories;
        again.leaves_nothing = self.leaves_nothing;
        again.branches_off = self.branches_off;
        again.stops_at_works = self.stops_at_works;
        again.knows_makers = self.knows_makers;
        again.gains_fade = self.gains_fade;
        again.looks_outward = self.looks_outward;
        again.first_line = self.first_line.take();
        again.lines = std::mem::take(&mut self.lines);
        again.stops = std::mem::take(&mut self.stops);
        again.told_stops = std::mem::take(&mut self.told_stops);
        again.haul = std::mem::take(&mut self.haul);
        again.preferred_answer = self.preferred_answer.take();
        again.shuns = std::mem::take(&mut self.shuns);
        again.diary = std::mem::take(&mut self.diary);
        again.decisions = std::mem::take(&mut self.decisions);
        again.simulation = self.simulation;
        again.tried_lines = std::mem::take(&mut self.tried_lines);
        again.beside = std::mem::take(&mut self.beside);
        *self = again;
    }

    /// Makes what a merger brought the player's own.
    fn take_over_trains(&mut self) {
        let known = self.services.iter().map(|one| one.train);
        let known = known.chain(self.beside.trains.iter().copied()).collect();
        let mut new = taken_over(&self.session, &mut self.towns, &known);
        for one in &mut new {
            one.since = self.now();
        }
        self.services.append(&mut new);
        self.look_at_stations();
        self.apart.clear();
    }

    /// Gives an order, and answers what the map asks because of it.
    fn order(&mut self, order: SessionOrder) -> Result<(), Refusal> {
        if self.shuns.order(&order, &self.session) || !self.may_order(&order) {
            return Err(Refusal::NoCompany);
        }
        let done = self.submit(order);
        self.short_of_money |= matches!(
            done,
            Err(Refusal::Track(engine::track::Refusal::TooExpensive(_))
                | Refusal::Station(engine::track::StationRefusal::TooExpensive(_)))
        );
        self.answer();
        done
    }

    fn submit(&mut self, order: SessionOrder) -> Result<(), Refusal> {
        if !self.trace {
            return self.session.apply(order);
        }
        let action = crate::session_cmd::order_json(&order);
        let before = self.cash();
        let done = self.session.apply(order);
        self.decisions.push(json!({"tick":self.session.tick(),"date":self.session.date().map(|d| d.to_string()),"action":action,"seq":done.is_ok().then(||self.session.orders().len()),"refused":done.as_ref().err().map(|e|e.name()),"cash_before":before,"cash_after":self.cash()}));
        done
    }

    /// Lets the clock run, and answers what the map asks on the way.
    fn wait(&mut self, ticks: u64) {
        let end = self.session.tick() + ticks;
        while self.session.tick() < end && !self.session.finished() {
            let start = Instant::now();
            self.session.step_ticks(end - self.session.tick());
            self.simulation += start.elapsed();
            self.answer();
        }
    }

    /// Competitive play uses displayed answers. The research example has its legacy rule.
    fn answer(&mut self) {
        while let Some(asked) = self.session.asked() {
            let event = asked.event;
            let shown = event.answers.iter().take(asked.answers).map(Vec::as_slice);
            let preferred = self
                .preferred_answer
                .as_deref()
                .and_then(|words| find_answer(shown, words));
            let said = self.beside.said.get(&event.id).copied();
            let answer = if let Some(said) = said {
                said
            } else if self.visible_only {
                preferred.unwrap_or(1)
            } else {
                let costs = |list: &EffectList| {
                    let mut effects = list.effects.iter();
                    effects.any(|one| one.action == Action::CompanyCash && one.value < 0)
                };
                let mut lists = event.effects.iter().take(asked.answers);
                lists.position(|list| !costs(list)).unwrap_or(0) + 1
            };
            let question = said.is_none().then(|| together::Question::of(asked));
            let (event, answers) = (event.id, asked.answers);
            self.beside.asked.extend(question);
            let order = SessionOrder::AnswerChoice { event, answer };
            self.submit(order).expect("an answer of the open question");
            let why = if self.visible_only && preferred.is_some() {
                " matching the displayed answer preference"
            } else {
                ""
            };
            self.note(format!(
                "answered question {event}: {answer} of {answers}{why}"
            ));
        }
    }

    /// The ticks and the months the bot has played, over all the sessions of its game.
    fn now(&self) -> u64 {
        self.past.ticks + self.session.tick()
    }

    fn month(&self) -> u32 {
        self.past.months + self.session.month()
    }

    fn year(&self) -> i32 {
        self.session
            .date()
            .map_or(self.start, |date| date.year as i32)
    }

    /// Loads, revenue, costs, what was paid for assets, and the profit of industry, to
    /// date.
    fn sums(&self) -> [f64; 5] {
        let player = self.session.player();
        let loads = self.session.hauled(None, Period::LifeToDate);
        let assets = self.session.assets();
        let built = assets.book_value() - assets.cash;
        let industry = self.session.industry_profit(false).unwrap_or(0.0);
        [
            loads.unwrap_or(0.0),
            player.revenue,
            player.costs,
            built,
            industry,
        ]
    }

    fn close(&self, year: i32, from: [f64; 5], to: [f64; 5]) -> Year {
        let session = &self.session;
        let takings = session.takings();
        let lines = takings.iter().filter(|one| one.year == year);
        let express = lines.flat_map(|one| &one.lines);
        let express = express.filter(|line| session.is_express(&line.cargo));
        let classes = [TrainClass::All, TrainClass::Express, TrainClass::Freight];
        Year {
            express: express.map(|line| line.dollars).sum(),
            year,
            cash: session.player().cash,
            book_value: session.assets().book_value(),
            trains: session.trains().len(),
            stations: session.built_stations().len(),
            loads: to[0] - from[0],
            revenue: to[1] - from[1],
            costs: to[2] - from[2],
            built: to[3] - from[3],
            industry: to[4] - from[4],
            debt: session.assets().bonds,
            share_price: session.share_price().unwrap_or(0),
            net_worth: session.net_worth().unwrap_or(0),
            miles: session.track_pieces(None) / 2,
            speeds: classes.map(|class| {
                let kept = session.speed(class, Period::LifeToDate);
                kept.unwrap_or(0.0)
            }),
        }
    }

    fn cash(&self) -> f64 {
        self.session.player().cash
    }

    /// What is left in hand for the upkeep.
    fn spare(&self) -> f64 {
        self.cash() - 30_000.0 - (self.session.yearly_upkeep() + self.dues()) / 4.0
    }

    fn note(&mut self, words: String) {
        let date = self
            .session
            .date()
            .map_or(String::new(), |date| date.to_string());
        if self.trace {
            self.decisions.push(json!({"tick":self.session.tick(),"date":date,"after_seq":self.session.orders().len(),"note":words,"cash":self.cash()}));
        }
        self.diary.push(format!("{date}: {words}"));
    }

    fn route_forecast(&self, plan: &Plan) -> Value {
        json!({
            "route": plan.ends.map(|n| &self.towns[n].name),
            "estimated_cost": plan.cost,
            "expected_net": plan.net,
            "return_rate": plan.return_per_dollar(),
            "uses_existing_track": plan.joined,
        })
    }

    /// Looks at what is on sale: the list of the train window, or the one kind an
    /// older game sells, or the one it was told to buy.
    fn look_at_engines(&mut self) {
        let one_kind = |name: &str| {
            let price = self.session.prices().and_then(|all| all.locomotive(name));
            Offer {
                name: name.to_string(),
                title: name.to_string(),
                power: rt3_kit::typed::Power::Steam,
                top_speed: 25.0,
                price: price.map_or(0.0, |one| one.price),
                upkeep: price.map_or(0.0, |one| one.upkeep),
                until: u32::MAX,
            }
        };
        let mut offers = self.session.on_sale().unwrap_or_default();
        if let Some(name) = &self.style.locomotive {
            if offers.iter().any(|offer| offer.name == *name) {
                offers.retain(|offer| offer.name == *name);
            } else if self.session.market().is_none() {
                offers = vec![one_kind(name)];
            }
        }
        if offers.is_empty() {
            offers = vec![one_kind(&first_train(&self.session).locomotive)];
        }
        self.offers = offers;
    }

    /// What a unit of the straight way between two towns should cost in track. With
    /// one price a unit that is known. Else the player goes by what its own lines
    /// cost, and before it has any by one and a half times the price of level
    /// ground.
    fn track_per_unit(&self, way: f64) -> f64 {
        let prices = self.session.prices().expect("a game with costs");
        if self.session.market().is_none() {
            return prices.track_per_unit * way;
        }
        let [dollars, distance] = self.laid;
        let guess = self.session.track_per_unit() * 1.5 * way;
        let trust = 5_000.0;
        (dollars + guess * trust) / (distance + trust)
    }

    fn most_trains(&self) -> usize {
        self.style.trains.unwrap_or(MOST_TRAINS)
    }

    fn cars(&self) -> usize {
        self.style
            .cars
            .unwrap_or(first_train(&self.session).cars.len())
    }

    // ---- looking ---------------------------------------------------------

    /// The largest station a town should have, by its houses, that the company can pay for
    /// and that costs no more than what is to spare. Small in a game begun before stations
    /// had to be served by towers: those are played as they were.
    fn size_for(&self, town: usize, spare: f64) -> StationSize {
        let most = match self.session.has_services() {
            true => self.session.size_for_town(self.towns[town].at),
            false => None,
        };
        let wish = self.beside.wish.as_ref().and_then(|wish| wish.size);
        let most = wish.or(most).unwrap_or_default();
        let can = |size: &StationSize| {
            let price = self.session.station_price(*size).unwrap_or(0.0);
            *size <= most && price <= spare.min(self.session.player().cash)
        };
        let found = StationSize::ALL.into_iter().rev().find(can);
        found.unwrap_or_default()
    }

    /// What the station costs that a town should have.
    fn station_at(&self, town: usize) -> f64 {
        let size = self.size_for(town, f64::INFINITY);
        self.session.station_price(size).unwrap_or(0.0)
    }

    /// Builds a station at a town. `false` where none can stand.
    fn build_station(&mut self, town: usize, spare: f64) -> bool {
        if self.towns[town].station.is_some() {
            return true;
        }
        let Some((at, heading)) = self.site(town) else {
            return false;
        };
        let size = self.size_for(town, spare);
        let order = SessionOrder::BuildTracksideStation { at, heading, size };
        if self.order(order).is_err() {
            return false;
        }
        let id = self
            .session
            .built_stations()
            .last()
            .expect("it was built")
            .id;
        self.towns[town].station = Some(id);
        self.read_lists(town, id);
        true
    }

    fn read_lists(&mut self, town: usize, id: usize) {
        self.towns[town].goods = self.session.goods(id);
        self.read_makers(town, id);
        self.count_houses(town, id);
        let headings = self.told_of(id).into_iter().filter_map(|one| {
            Some(Heading {
                to: self.town(&one.to).filter(|to| *to != town)?,
                cargo: one.cargo,
                loads: one.loads,
                fare: one.fare,
            })
        });
        let mut headings: Vec<Heading> = headings.collect();
        headings.extend(self.travellers_by_the_map(town));
        self.towns[town].travellers = headings;
    }

    /// Takes back the last thing built. `false` where that is refused, and then nothing more is to
    /// be taken back: while a train is still on a way that a new line made the longer one, no
    /// build at all can be. Then all since [`Player::try_from_here`] was a trial on a copy, and
    /// the game is as it was.
    fn undo(&mut self) -> bool {
        let done = self.order(SessionOrder::RemoveLastBuild).is_ok();
        if !done {
            if let Some((before, told)) = &self.before_trial {
                assert_eq!(
                    self.session.tick(),
                    before.tick(),
                    "no day passes on a copy"
                );
                self.session = before.as_ref().clone();
                self.decisions.truncate(*told);
            }
        }
        self.forget_lost_stations();
        done
    }

    /// Something is tried now that may have to be taken back.
    fn try_from_here(&mut self) {
        let trial = || (Rc::new(self.session.clone()), self.decisions.len());
        self.before_trial = self.branches_off.then(trial);
    }

    /// Forgets the stations of towns that do not stand any more.
    fn forget_lost_stations(&mut self) {
        let stations = self.session.built_stations();
        for town in &mut self.towns {
            let there = |id: usize| stations.iter().any(|station| station.id == id);
            town.station = town.station.filter(|id| there(*id));
        }
    }

    /// Looks at the goods of every town that is open: a station is built, its
    /// list read, and the station taken back.
    fn look_round(&mut self) {
        // It builds only to look.
        self.beside.looks = true;
        self.look_at_every_town();
        self.beside.looks = false;
    }

    fn look_at_every_town(&mut self) {
        self.try_from_here();
        for town in 0..self.towns.len() {
            let known = &self.towns[town];
            if known.station.is_some() || !known.goods.is_empty() || known.works.is_some() {
                continue;
            }
            let rights = self.session.rights();
            let lacks = rights.and_then(|rights| rights.lacking(self.towns[town].at));
            self.towns[town].closed = lacks.map(|none| {
                let price = none.price.map_or(f64::INFINITY, |price| price as f64);
                (none.territory, price)
            });
            if self.towns[town].closed.is_some() {
                continue;
            }
            if self.binds {
                self.towns[town].shut = !self.look_from_afar(town);
            } else if self.build_station(town, f64::INFINITY) {
                self.undo();
                self.towns[town].shut = false;
            } else {
                self.towns[town].shut = true;
            }
        }
        self.held = self.access();
        let open = self
            .towns
            .iter()
            .filter(|town| !town.goods.is_empty())
            .count();
        self.note(format!("looked at {open} of {} towns", self.towns.len()));
    }

    fn access(&self) -> Vec<bool> {
        let rights = self.session.rights();
        rights.map_or_else(Vec::new, |rights| rights.access.to_vec())
    }

    /// Prices move: at the end of a year in which nothing was built the player looks
    /// round again.
    fn look_again(&mut self, year: i32) {
        let built = self.session.assets();
        let built = built.stations + built.track;
        if self.year() == year || self.services.len() >= self.most_trains() {
            return;
        }
        if self.stood_at == built {
            for town in self.towns.iter_mut().filter(|town| town.station.is_none()) {
                town.goods.clear();
            }
            self.look_round();
        }
        self.stood_at = built;
    }

    /// Which towns lie on the same land. Open water parts them until the year it
    /// can be bridged in.
    fn look_at_the_sea(&mut self) {
        let world = self.session.track_world();
        let bridged = world
            .bridge_year()
            .is_some_and(|year| year >= SUSPENSION_YEAR);
        if bridged {
            self.lands = vec![0; self.towns.len()];
            self.apart.clear();
            return;
        }
        let grid = &self.session.world().terrain;
        let (cols, rows) = (grid.cols, grid.rows);
        let middle = |cell: usize| {
            [cell % cols, cell / cols].map(|cell| (cell as f64 + 0.5) * TERRAIN_CELL_UNITS)
        };
        let dry = |cell: usize| {
            let at = middle(cell);
            world.inside_map(at) && !world.is_open_water(at)
        };
        let mut lands = vec![SEA; cols * rows];
        for first in 0..lands.len() {
            if lands[first] != SEA || !dry(first) {
                continue;
            }
            let mut next = vec![first];
            lands[first] = first;
            while let Some(cell) = next.pop() {
                let (col, row) = (cell % cols, cell / cols);
                for row in row.saturating_sub(1)..(row + 2).min(rows) {
                    for col in col.saturating_sub(1)..(col + 2).min(cols) {
                        let beside = row * cols + col;
                        if lands[beside] == SEA && dry(beside) {
                            lands[beside] = first;
                            next.push(beside);
                        }
                    }
                }
            }
        }
        let of = |at: [f64; 2]| {
            let [col, row] = at.map(|at| (at / TERRAIN_CELL_UNITS) as usize);
            lands[row.min(rows - 1) * cols + col.min(cols - 1)]
        };
        self.lands = self.towns.iter().map(|town| of(town.at)).collect();
    }

    /// Reads the lists of the player's own stations again.
    fn look_at_stations(&mut self) {
        for town in 0..self.towns.len() {
            if let Some(id) = self.towns[town].station {
                self.read_lists(town, id);
            }
        }
    }

    /// Reads what came in for each train and what was paid for it since the last reading, from
    /// the account the window shows of it. Its receipts come with the end of a round, which
    /// can take more than a year, and the money at every stop. What comes in at the tick in
    /// which a year ends is not seen.
    fn read_accounts(&mut self) {
        let now = self.now();
        let (mut brought, mut gross) = (Vec::new(), Vec::new());
        for train in self.session.trains() {
            let service = self.services.iter_mut().find(|one| one.train == train.id);
            let (Some(service), Some(of)) = (service, train.operating) else {
                continue;
            };
            let stands = (of.revenue, of.fuel + of.upkeep);
            // It begins anew with each year.
            let anew = stands.0 < service.stood.0 || stands.1 < service.stood.1;
            let from = if anew { (0.0, 0.0) } else { service.stood };
            let line = (now, stands.0 - from.0, stands.1 - from.1);
            service.account.push(line);
            brought.push((service.ends, line.1 - line.2));
            gross.push((service.ends, line.1));
            service.stood = stands;
        }
        let all = brought.iter().map(|one| one.1).sum();
        self.tell_first_line_of_trains(all);
        self.tell_lines_of_gross(&gross);
        for (ends, sum) in brought {
            self.tell_of_stops(ends, sum);
        }
    }

    /// Whether trains are judged by their account and forecast by what comes in a year. A game
    /// kept from before trains left a stop at once is played as it was.
    fn by_account(&self) -> bool {
        self.session.has_pull() && self.session.trains_leave_at_once()
    }

    /// What came in for a train in the last year and what was paid for it, by its account.
    fn accounted(&self, service: &Service) -> Option<(f64, f64)> {
        if !self.by_account() {
            return None;
        }
        let now = self.now();
        let year = service.account.iter().rev();
        let year = year.take_while(|(at, _, _)| at + 360 > now);
        Some(year.fold((0.0, 0.0), |sum, one| (sum.0 + one.1, sum.1 + one.2)))
    }

    /// What it is told of the trips of its trains.
    fn receipts(&self) -> &[engine::session::TripReceipt] {
        told_of_trips(&self.session, self.of_a_save)
    }

    fn read_receipts(&mut self) {
        // A train that crashed is gone.
        let there: BTreeSet<usize> = self.session.trains().iter().map(|one| one.id).collect();
        let (left, lost) = std::mem::take(&mut self.services)
            .into_iter()
            .partition(|one| there.contains(&one.train));
        self.services = left;
        for one in lost {
            self.note(format!("train {} crashed", one.train));
        }
        for trip in told_of_trips(&self.session, self.of_a_save) {
            if trip.trip <= self.trips_seen {
                continue;
            }
            for line in &trip.cargo {
                let sum = self.goods.entry(line.cargo.clone()).or_default();
                sum.0 += line.loads;
                sum.1 += line.dollars;
            }
            let service = self.services.iter_mut().find(|one| one.train == trip.train);
            if let Some(service) = service {
                service
                    .earned
                    .push((self.past.ticks + trip.arrived_tick, trip.net()));
            }
        }
        let trains = self.session.trains();
        self.seen[0] += trains.iter().filter(|train| train.waiting).count() as u64;
        self.seen[1] += trains.len() as u64;
        let last = self.receipts().last();
        self.trips_seen = last.map_or(self.trips_seen, |trip| trip.trip);
        self.count_works_loads();
        self.tell_lines_of_trains();
    }

    /// What a train brought in the last year.
    fn brought(&self, service: &Service) -> f64 {
        if let Some((came, _)) = self.accounted(service) {
            return came;
        }
        let now = self.now();
        let year = service.earned.iter().rev();
        year.take_while(|(at, _)| at + 360 > now)
            .map(|(_, net)| net)
            .sum()
    }

    /// What it left of that, once its keep and its fuel are paid: an old locomotive takes a
    /// lot. What a train brought where every one costs the same to keep.
    fn left_over(&self, service: &Service) -> f64 {
        if let Some((came, paid)) = self.accounted(service) {
            return came - paid;
        }
        let trains = self.session.trains();
        let train = trains.iter().find(|one| one.id == service.train);
        let keeps = train.and_then(|train| {
            let (name, age) = (&train.consist.locomotive, self.year() - train.haul?.bought);
            let upkeep = self.session.prices()?.locomotive(name)?.upkeep;
            let length = self.away(service.ends) * 1.3;
            let cars = train.consist.car_count();
            let (minutes, fuel) = self.goes(service.ends, length, name, age, cars);
            Some(upkeep * older(age, 1.0) + fuel * MINUTES_A_YEAR / minutes)
        });
        self.brought(service) - keeps.unwrap_or(0.0)
    }

    // ---- weighing --------------------------------------------------------

    /// The stretch of track each town's station is on.
    fn chains(&self) -> Vec<Option<usize>> {
        let places = self.session.station_places();
        self.towns
            .iter()
            .map(|town| {
                let id = town.station?;
                places
                    .iter()
                    .find(|place| place.station == id)
                    .map(|place| place.chain)
            })
            .collect()
    }

    /// What a train between two towns should bring: the first round trip's gain,
    /// as often as it can go in a year. The goods run short after a time, which
    /// `lasting` allows for.
    fn plan(&self, ends: [usize; 2], chains: &[Option<usize>], asked: Option<&str>) -> Plan {
        self.look_at_rows();
        self.plan_with(ends, chains, asked, self.true_part())
    }

    /// The same for a way of a length that is known.
    fn plan_over(&self, ends: [usize; 2], chains: &[Option<usize>], length: f64) -> Plan {
        self.look_at_rows();
        self.plan_by(ends, chains, None, self.true_part(), Some(length))
    }

    /// The same where it is known what part of its plans came true, for a look at many.
    fn plan_with(
        &self,
        ends: [usize; 2],
        chains: &[Option<usize>],
        asked: Option<&str>,
        true_part: f64,
    ) -> Plan {
        self.plan_by(ends, chains, asked, true_part, None)
    }

    fn plan_by(
        &self,
        ends: [usize; 2],
        chains: &[Option<usize>],
        asked: Option<&str>,
        true_part: f64,
        length: Option<f64>,
    ) -> Plan {
        let [a, b] = ends.map(|town| &self.towns[town]);
        // What waits at each end is the same for every train.
        let mut waits = [
            self.lots(ends, chains),
            self.lots([ends[1], ends[0]], chains),
        ];
        // Where the cargo that is asked for is, the train takes that alone.
        if let Some(cargo) = asked.filter(|_| self.session.has_express()) {
            if let Some(source) = source_of(&waits, cargo) {
                waits[source].retain(|lot| lot.cargo == cargo);
            }
        }
        let joined = chains[ends[0]].is_some() && chains[ends[0]] == chains[ends[1]];
        let usual = distance(a.at, b.at) * if joined { 1.3 } else { 1.15 };
        let length = length.unwrap_or(usual);
        let same = |one: &&Service| one.ends == ends || one.ends == [ends[1], ends[0]];
        let beside = self.services.iter().filter(same).count() as u32;
        let lasting = 0.5 * engine::exact::times(0.6, beside);
        let waits = &waits;
        let prices = self.session.prices().expect("a game with costs");
        let fixed = self.fixed(ends, joined);
        // The locomotive that should bring most, a tenth of its price a year, and how many
        // cars it does so with.
        // What the game's level multiplies a gain by.
        let pays = self.session.freight_pays();
        let of = |(place, cars): (usize, usize)| {
            let [(there, loads_there), (back, loads_back)] =
                [0, 1].map(|end| load(waits[end].clone(), cars, asked));
            let offers = self.offers.iter().enumerate();
            let offers = offers.filter(|(_, offer)| self.can_run(offer, ends));
            let wish = self.beside.wish.as_ref();
            let wish = wish.and_then(|wish| wish.locomotive.as_deref());
            let offers =
                offers.filter(move |(_, offer)| wish.is_none_or(|name| name == offer.name));
            offers.map(move |(engine, _)| {
                let (trips, costs) = self.trips_by(ends, length, engine, (place, cars));
                let gains = if self.by_account() {
                    let [first, later] = self.brings(ends, waits, cars, trips);
                    // Over the years a locomotive is kept.
                    (first + later * f64::from(YEARS_KEPT - 1)) / f64::from(YEARS_KEPT)
                } else {
                    (there + back) * trips * lasting
                };
                let brings = gains * pays * true_part - costs;
                let loads = (loads_there + loads_back) * trips * lasting;
                (engine, cars, brings, loads, costs)
            })
        };
        let trains = self.trains_of().into_iter().enumerate().flat_map(of);
        type Train = (usize, usize, f64, f64, f64);
        let kept = |one: &Train| one.2 - self.offers[one.0].price * 0.1;
        let best = trains.max_by(|a, b| {
            let first = |one: &Train| (one.1, one.0);
            kept(a).total_cmp(&kept(b)).then(first(b).cmp(&first(a)))
        });
        // Where nothing on sale can run there is no plan worth anything.
        let (engine, cars, brings, loads, costs) = best.unwrap_or_else(|| {
            let (_, costs) = self.trips(ends, length, &self.offers[0], 0);
            (0, 0, f64::NEG_INFINITY, 0.0, costs)
        });
        let price = self.offers[engine].price;
        Plan {
            gross: brings + costs,
            ends,
            cost: fixed + price,
            net: brings - fixed * prices.upkeep_per_year,
            loads,
            joined,
            engine,
            cars,
            price,
        }
    }

    /// What a further train brings between two places before any cost and the terms of the
    /// game: in its first year, with what lies there, and in every later one. What lies at a
    /// station is what its trains leave behind, but for those of the last year, which have
    /// not had their part of it yet.
    fn brings(&self, ends: [usize; 2], waits: &[Vec<Lot>; 2], cars: usize, trips: f64) -> [f64; 2] {
        let now = self.now();
        let same = |one: &&Service| one.ends == ends || one.ends == [ends[1], ends[0]];
        let new = self.services.iter().filter(same);
        let new = new.filter(|one| one.since + 360 > now).count() as f64;
        let hauls = trips * cars as f64;
        let of = |waits: &[Vec<Lot>; 2], there: &dyn Fn(&Lot) -> f64| -> f64 {
            let each = waits
                .iter()
                .map(|lots| haul(lots, there, new * hauls, hauls));
            each.sum()
        };
        let first = of(waits, &|lot| lot.loads + lot.comes(trips));
        if !self.gains_fade {
            return [first, of(waits, &|lot| lot.comes(trips))];
        }
        // From the second year on a load gains less, and other goods may be the dearest then.
        let later = [0, 1].map(|end| {
            let lots = waits[end].iter().cloned();
            let lots = lots.map(|mut lot| {
                lot.gain *= lot.lasts;
                lot
            });
            lots.collect::<Vec<Lot>>()
        });
        [first, of(&later, &|lot| lot.comes(trips))]
    }

    /// What the track and the stations of a line between two towns should cost.
    fn fixed(&self, ends: [usize; 2], joined: bool) -> f64 {
        if joined {
            return 0.0;
        }
        let without = |town: &&usize| self.towns[**town].station.is_none();
        let new = ends.iter().filter(without);
        let stations: f64 = new.map(|town| self.station_at(*town)).sum();
        stations + self.away(ends) * self.track_per_unit(1.15)
    }

    /// Whether a locomotive can run between two towns: an electric one needs a wire.
    fn can_run(&self, offer: &Offer, ends: [usize; 2]) -> bool {
        if offer.power != rt3_kit::typed::Power::Electric {
            return true;
        }
        let [Some(a), Some(b)] = ends.map(|town| self.towns[town].station) else {
            return false;
        };
        // What has a wire keeps it; it is asked again when more is hung.
        let mut known = self.wires.borrow_mut();
        *known
            .entry(ends)
            .or_insert_with(|| self.session.is_wired([a, b]))
    }

    /// The part of what was hoped of its trains that they did bring, of those that had a
    /// year: goods run short as more trains fetch them. It believes its plans as if three
    /// trains more had come up to them.
    fn true_part(&self) -> f64 {
        if !self.session.has_pull() {
            return 1.0;
        }
        let now = self.now();
        let tried = self.services.iter();
        let tried = tried.filter(|one| one.asked.is_none() && one.since + 540 < now);
        let (mut hoped, mut brought, mut count) = (0.0, 0.0, 0.0);
        for one in tried.filter(|one| one.hoped > 0.0) {
            hoped += one.hoped;
            brought += self.brought(one);
            count += 1.0;
        }
        if count == 0.0 {
            return 1.0;
        }
        let trust = 3.0 * hoped / count;
        ((brought + trust) / (hoped + trust)).clamp(0.2, 1.0)
    }

    /// The numbers of cars it thinks about.
    fn trains_of(&self) -> Vec<usize> {
        if let Some(cars) = self.beside.wish.as_ref().and_then(|wish| wish.cars) {
            return vec![cars];
        }
        if self.session.has_pull() && self.style.cars.is_none() {
            TRAINS_OF.to_vec()
        } else {
            vec![self.cars()]
        }
    }

    /// How many round trips a year a train that is bought now should make over a line of a
    /// length between two towns, and what it costs in that year.
    fn trips(&self, ends: [usize; 2], length: f64, offer: &Offer, cars: usize) -> (f64, f64) {
        if !self.session.has_pull() {
            let trips = TICKS_A_YEAR / self.round(length, offer.top_speed);
            return (trips, offer.upkeep);
        }
        let (minutes, fuel) = self.goes(ends, length, &offer.name, YEARS_KEPT / 2, cars);
        let trips = MINUTES_A_YEAR / minutes;
        (trips, offer.upkeep * mean_age(YEARS_KEPT) + fuel * trips)
    }

    /// The same of a train on sale, by the places of its locomotive and of its number of
    /// cars.
    fn trips_by(
        &self,
        ends: [usize; 2],
        length: f64,
        engine: usize,
        (place, cars): (usize, usize),
    ) -> (f64, f64) {
        let offer = &self.offers[engine];
        if !self.session.has_pull() {
            return self.trips(ends, length, offer, cars);
        }
        let key = [ends[0].min(ends[1]), ends[0].max(ends[1])];
        let at = place * self.offers.len() + engine;
        let known = self.rows.borrow().lines.get(&key).and_then(|row| row[at]);
        let run = known.unwrap_or_else(|| {
            let run = self.runs_over(key, &offer.name, YEARS_KEPT / 2, cars);
            let mut rows = self.rows.borrow_mut();
            let all = rows.of.0.len() * rows.of.1.len();
            rows.lines.entry(key).or_insert_with(|| vec![None; all])[at] = Some(run);
            run
        });
        let (minutes, fuel) = self.there_and_back(ends, length, run, cars);
        let trips = MINUTES_A_YEAR / minutes;
        (trips, offer.upkeep * mean_age(YEARS_KEPT) + fuel * trips)
    }

    /// Empties the rows where other trains are on sale than they are of.
    fn look_at_rows(&self) {
        let names = self.offers.iter().map(|offer| &offer.name);
        let (weight, cars) = (self.car_weight().to_bits(), self.trains_of());
        let of = &mut self.rows.borrow_mut();
        if !names.eq(&of.of.0) || (&cars, weight) != (&of.of.1, of.of.2) {
            let names = self.offers.iter().map(|offer| offer.name.clone());
            **of = Rows {
                of: (names.collect(), cars, weight),
                lines: HashMap::new(),
            };
        }
    }

    /// Whether it was asked how every train on sale goes between two towns. What it was told
    /// once it goes by for good, so a line is not left out before it was asked.
    fn knows(&self, [a, b]: [usize; 2]) -> bool {
        let rows = self.rows.borrow();
        let row = rows.lines.get(&[a.min(b), a.max(b)]);
        !self.session.has_pull() || row.is_some_and(|row| row.iter().all(Option::is_some))
    }

    /// What it takes a loaded car to weigh.
    fn car_weight(&self) -> f64 {
        let [goods, people] = self.session.usual_cars().unwrap_or([10.0; 2]);
        (goods + people) / 2.0
    }

    /// The minutes of a round trip of a train over a line of a length between two towns, if
    /// the ground is as between them straight across, and its fuel.
    fn goes(&self, ends: [usize; 2], length: f64, name: &str, age: i32, cars: usize) -> (f64, f64) {
        let key = [ends[0].min(ends[1]), ends[0].max(ends[1])];
        let run = self.runs_over(key, name, age, cars);
        self.there_and_back(ends, length, run, cars)
    }

    /// The minutes of a train from one town straight to another and its fuel, as they were
    /// when this was first asked.
    fn runs_over(&self, key: [usize; 2], name: &str, age: i32, cars: usize) -> (f64, f64) {
        let weight = self.car_weight();
        let trip = (key, name.to_string(), age, cars, weight.to_bits());
        let known = self.runs.borrow().get(&trip).copied();
        known.unwrap_or_else(|| {
            if let Some(run) = self.run_guessed(key, name, cars) {
                self.runs.borrow_mut().insert(trip, run);
                return run;
            }
            let line = key.map(|town| self.towns[town].at);
            let mut lies = self.lies.borrow_mut();
            let lie = lies.entry(key).or_insert_with(|| {
                Rc::new(self.session.slopes_over(&line).expect("a game with slopes"))
            });
            let run = self.session.would_run(name, age, &vec![weight; cars], lie);
            let run = run.unwrap_or((MINUTES_A_YEAR, 0.0));
            self.runs.borrow_mut().insert(trip, run);
            run
        })
    }

    /// A round trip over a line of a length, with its stops, from a run straight across.
    fn there_and_back(
        &self,
        ends: [usize; 2],
        length: f64,
        (minutes, fuel): (f64, f64),
        cars: usize,
    ) -> (f64, f64) {
        let more = length / self.away(ends).max(1.0);
        let stands = self.session.work_at_a_stop(cars as f64, cars);
        (2.0 * (minutes * more + stands), 2.0 * fuel * more)
    }

    /// What a train from one town finds for another: the goods that gain, and those who
    /// want to go there or on from there, for the part of their way that it is.
    fn lots(&self, [from, to]: [usize; 2], chains: &[Option<usize>]) -> Vec<Lot<'_>> {
        let mut found = lots(&self.towns[from].goods, &self.towns[to].goods);
        let here = &self.towns[from];
        for lot in &mut found {
            let made = here.made.iter().find(|one| one.0 == lot.cargo);
            lot.made = made.map_or(0.0, |one| one.1);
            if self.gains_fade {
                lot.lasts = LASTS;
            }
        }
        if self.goods_alone {
            return found;
        }
        let mut kinds: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
        for one in &here.travellers {
            let end = one.to;
            let onward = end != to;
            if onward && (chains[to].is_none() || chains[to] != chains[end]) {
                continue;
            }
            let (leg, rest) = (self.away([from, to]), self.away([to, end]));
            if onward && rest >= self.away([from, end]) {
                continue;
            }
            let part = leg / (leg + rest).max(1.0);
            let sum = kinds.entry(one.cargo.as_str()).or_default();
            sum.0 += one.loads;
            sum.1 += one.loads * one.fare * part / self.session.freight_pays();
        }
        let kinds = kinds.into_iter().filter(|(_, (loads, _))| *loads >= 0.5);
        found.extend(kinds.map(|(cargo, (loads, sum))| Lot {
            cargo,
            gain: sum / loads,
            loads,
            a_year: comes_a_year(cargo, loads),
            made: 0.0,
            lasts: 1.0,
        }));
        found
    }

    /// The end of a line where more of a cargo waits that gains by the way to the other.
    fn source(&self, ends: [usize; 2], chains: &[Option<usize>], cargo: &str) -> Option<usize> {
        let waits = [
            self.lots(ends, chains),
            self.lots([ends[1], ends[0]], chains),
        ];
        source_of(&waits, cargo).map(|source| ends[source])
    }

    /// The ticks a train takes there and back: it gathers and loses 2 units a
    /// tick in each, up to its best speed.
    fn round(&self, length: f64, speed: f64) -> f64 {
        // Units a tick for a mile an hour.
        let fast = 128.0 / 25.0 * speed;
        let way = if length < fast * fast / 2.0 {
            2.0 * (length / 2.0).sqrt()
        } else {
            length / fast + fast / 2.0
        };
        2.0 * (way + DWELL as f64)
    }

    /// Whether the player may lay or run between two towns at all.
    fn open(&self, ends: [usize; 2]) -> bool {
        self.joins_its_own(ends) && self.may_join(ends)
    }

    /// The same whatever is there to join on to.
    fn may_join(&self, ends: [usize; 2]) -> bool {
        let key = [ends[0].min(ends[1]), ends[0].max(ends[1])];
        let one_land = self.lands[ends[0]] == self.lands[ends[1]];
        self.is_let_lay(ends)
            && one_land
            && !ends.iter().any(|town| self.towns[*town].shut)
            && !self.apart.contains(&key)
    }

    /// Whether the company has the rights at both.
    fn allowed(&self, ends: [usize; 2]) -> bool {
        // A stop at an industry whose station was taken away is no place any more.
        let there = |town: &Town| town.works.is_none() || town.station.is_some();
        ends.iter()
            .all(|town| self.towns[*town].closed.is_none() && there(&self.towns[*town]))
    }

    /// Every plan of a line or a train, within `most` dollars.
    fn plans(&self, most: f64, asked: Option<&str>, at: Option<(Way, i32)>) -> Vec<Plan> {
        self.plans_between(&self.chains(), most, asked, at, |_, _| true)
    }

    /// The same of the pairs of towns that will do: by the two, and whether they are joined.
    fn plans_between(
        &self,
        chains: &[Option<usize>],
        most: f64,
        asked: Option<&str>,
        at: Option<(Way, i32)>,
        will_do: impl Fn([usize; 2], bool) -> bool,
    ) -> Vec<Plan> {
        // Every plan is of a train.
        if self.session.build_bars().trains {
            return Vec::new();
        }
        self.look_at_rows();
        let true_part = self.true_part();
        let land = self.session.territories();
        let counts = |town: usize, id: i32| {
            land.and_then(|map| map.counted_at(self.towns[town].at)) == Some(id)
        };
        let count = self.towns.len();
        // What the goal asks for is fetched from anywhere.
        let anywhere = asked.is_some() || self.finishes;
        let farthest = if anywhere { 60_000.0 } else { 15_000.0 };
        let mut plans = Vec::new();
        for a in 0..count {
            for b in a + 1..count {
                let away = distance(self.towns[a].at, self.towns[b].at);
                if !self.open([a, b])
                    || !self.allowed([a, b])
                    || self.refuses([a, b])
                    || !(1_000.0..farthest).contains(&away)
                {
                    continue;
                }
                if at.is_some_and(|(_, id)| counts(a, id) == counts(b, id)) {
                    continue;
                }
                if asked.is_none() && self.takes_away([a, b]) {
                    continue;
                }
                let joined = chains[a].is_some() && chains[a] == chains[b];
                if !self.may_plan(joined) {
                    continue;
                }
                // What a line the goal asks for takes comes first.
                let left = self.session.track_left();
                let short = |left| self.pieces_for([a, b]) + self.kept_back > left;
                let lacks = !joined && (left.is_some_and(short) || self.lacks_track([a, b]));
                let out = lacks || self.fixed([a, b], joined) > most || !will_do([a, b], joined);
                if out && self.knows([a, b]) {
                    continue;
                }
                let plan = self.plan_with([a, b], chains, asked, true_part);
                if !out && plan.cost <= most {
                    plans.push(plan);
                }
            }
        }
        plans
    }

    /// Counts what the map gave it to lay since its last month's work.
    fn note_what_it_may_lay(&mut self) {
        if let (Some(before), Some(now)) = (self.let_lay.0, self.session.track_left()) {
            self.let_lay.1 += now.saturating_sub(before);
        }
    }

    /// How much of the track it may lay now it has to keep for a line of so many pieces
    /// that is wanted `left` years from now ([`held_for`]), going by what the map gave it so
    /// far.
    fn to_keep(&self, pieces: usize, left: f64) -> usize {
        let years = f64::from(self.month()) / 12.0;
        if self.session.track_left().is_none() || years < 1.0 {
            return 0;
        }
        held_for(pieces, self.let_lay.1 as f64 / years, left)
    }

    /// Whether the map lets the player lay less track than a line between two towns should
    /// take, or than it took when it was last tried.
    fn lacks_track(&self, ends: [usize; 2]) -> bool {
        let Some(left) = self.session.track_left() else {
            return false;
        };
        let key = [ends[0].min(ends[1]), ends[0].max(ends[1])];
        let tried = self.short.get(&key).copied().unwrap_or(0);
        self.pieces_for(ends).max(tried + 1) > left
    }

    /// How many pieces of track a line between two towns should take, with what new
    /// stations bring along.
    fn pieces_for(&self, ends: [usize; 2]) -> usize {
        let stations = ends
            .iter()
            .filter(|town| self.towns[**town].station.is_none());
        let own = stations.count() as f64 * 2.0 * STATION_TRACK_HALF_LENGTH;
        ((self.away(ends) * 1.15 + own) / PIECE).ceil() as usize
    }

    // ---- acting ----------------------------------------------------------

    /// What its stations and track cost.
    fn stands_for(&self) -> f64 {
        let assets = self.session.assets();
        assets.stations + assets.track
    }

    /// Joins two towns by track, with stations where there are none, at the places that are
    /// set for them. What it cost, or `None`, and then nothing is changed. `most` is all it
    /// may cost.
    fn lay_once(&mut self, ends: [usize; 2], most: f64) -> Option<f64> {
        if self.visible_objectives {
            // Scenario events can transfer a station between planning and construction.
            let owned = self.session.built_stations();
            let mut lost_station = false;
            for town in ends {
                let station = &mut self.towns[town].station;
                if station.is_some_and(|id| !owned.iter().any(|one| one.id == id)) {
                    *station = None;
                    lost_station = true;
                }
            }
            if lost_station {
                return None;
            }
        }
        // By the books: the map can pay a reward for a line as it is laid.
        let before = self.stands_for();
        let away = self.away(ends);
        if self.binds {
            return self.lay_on(ends, most);
        }
        self.with_line = 1;
        let mut built = 0;
        let mut good = true;
        // Whether it was the map's limit to track that refused it.
        let mut wanting = false;
        // What it cost, where that alone was in the way.
        let mut dear = None;
        let new = ends
            .iter()
            .filter(|town| self.towns[**town].station.is_none());
        let track = away * self.track_per_unit(1.2);
        let spare = (most - track) / new.count().max(1) as f64;
        for town in ends {
            let had = self.towns[town].station.is_some();
            good = good && self.build_station(town, spare);
            built += usize::from(good && !had);
        }
        if good {
            let number = |town: usize| {
                let id = self.towns[town].station?;
                let stations = self.session.built_stations();
                stations
                    .iter()
                    .position(|one| one.id == id)
                    .map(|at| at + 1)
            };
            let [Some(from), Some(to)] = ends.map(number) else {
                // An event took a station away since it was built (#619).
                for _ in 0..built {
                    if !self.undo() {
                        break;
                    }
                }
                let there = self.session.built_stations().iter();
                let there: BTreeSet<usize> = there.map(|one| one.id).collect();
                for town in ends {
                    let station = &mut self.towns[town].station;
                    *station = station.filter(|id| there.contains(id));
                }
                return None;
            };
            let order = match self.branches_off {
                true => self.order_between(ends),
                false => route_order(&self.session, from, to).ok(),
            };
            if let Some(order) = order {
                let asked = self.stands_for();
                let laid = self.order(order);
                wanting = matches!(
                    laid,
                    Err(Refusal::Track(engine::track::Refusal::NoTrackLeft { .. }))
                );
                if laid.is_ok() {
                    let now = self.stands_for();
                    // A line that is taken back taught what track costs too.
                    self.laid[0] += now - asked;
                    self.laid[1] += away;
                    if now - before <= most {
                        if self.leaves_nothing {
                            self.with_line = built + 1;
                        }
                        return Some(now - before);
                    }
                    dear = Some(now - before);
                    built += 1;
                }
            }
        }
        for _ in 0..built {
            if !self.undo() {
                break;
            }
        }
        self.not_laid(ends, wanting, dear);
        None
    }

    /// Takes back what was built with the last line that was laid.
    fn take_line_back(&mut self) {
        // Houses that were taken down for it do not come back: then all of it was a trial on a
        // copy (`places.rs`).
        if let Some((before, told)) = self.before_houses.take() {
            assert_eq!(
                self.session.tick(),
                before.tick(),
                "no day passes on a copy"
            );
            self.session = Rc::unwrap_or_clone(before);
            self.decisions.truncate(told);
            self.forget_lost_stations();
            return;
        }
        for _ in 0..self.with_line {
            if !self.undo() {
                break;
            }
        }
    }

    /// Remembers that no line could be laid between two towns: that the map let it lay too
    /// little, or what it cost where that alone was in the way.
    fn not_laid(&mut self, ends: [usize; 2], wanting: bool, dear: Option<f64>) {
        let key = [ends[0].min(ends[1]), ends[0].max(ends[1])];
        match self.session.track_left().filter(|_| wanting) {
            // It is tried again when there is more.
            Some(left) => {
                self.short.insert(key, left);
            }
            None => {
                self.apart.insert(key);
                match dear {
                    Some(cost) => self.dear.insert(key, cost),
                    None => self.dear.remove(&key),
                };
            }
        }
    }

    /// Opens the lines again that were only too dear, and that it can pay for now.
    fn look_at_the_dear(&mut self) {
        let most = self.spare();
        let apart = &mut self.apart;
        self.dear.retain(|line, cost| {
            let still = *cost > most;
            if !still {
                apart.remove(line);
            }
            still
        });
    }

    /// Buys a train with one of the locomotives on sale and sends it between two
    /// towns.
    fn run_train(&mut self, plan: &Plan, asked: Option<(String, f64)>) -> bool {
        let ends = plan.ends;
        let first = first_train(&self.session);
        let order = SessionOrder::BuyTrain {
            locomotive: self.offers[plan.engine].name.clone(),
            cars: vec![first.cars[0].clone(); plan.cars],
        };
        if self.order(order).is_err() {
            return false;
        }
        let train = self.session.trains().last().expect("it was bought").id;
        self.services.push(Service {
            train,
            ends,
            since: self.now(),
            earned: Vec::new(),
            account: Vec::new(),
            stood: (0.0, 0.0),
            moved: false,
            // What it said without what it knew better by then.
            hoped: plan.gross / self.true_part(),
            asked: asked.clone(),
        });
        let sent = self.send(self.services.len() - 1, ends);
        if let Some((cargo, _)) = asked.filter(|_| sent) {
            self.tell(train, ends, &cargo);
        }
        sent
    }

    /// The train that a new line comes with.
    fn run_the_first(&mut self, plan: &Plan) -> bool {
        self.beside.comes_with = true;
        let sent = self.run_train(plan, None);
        self.beside.comes_with = false;
        sent
    }

    /// Tells a train to take a cargo alone where it is found, and anything on its way
    /// back.
    fn tell(&mut self, train: usize, ends: [usize; 2], cargo: &str) {
        if !self.session.has_express() {
            return;
        }
        let source = self.source(ends, &self.chains(), cargo);
        let Some(station) = source.and_then(|town| self.towns[town].station) else {
            return;
        };
        let _ = self.order(SessionOrder::ChooseCargo {
            train,
            station: Some(station),
            cargo: CargoChoice::Named(vec![cargo.to_string()]),
        });
    }

    /// What the goal asked for is there: its trains take again what gains most.
    fn let_go(&mut self, cargo: &str) {
        let mut free = Vec::new();
        for service in &mut self.services {
            if service.asked.as_ref().is_some_and(|asked| asked.0 == cargo) {
                service.asked = None;
                free.push(service.train);
            }
        }
        if !self.session.has_express() {
            return;
        }
        for train in free {
            let _ = self.order(SessionOrder::ChooseCargo {
                train,
                station: None,
                cargo: CargoChoice::AsItComes,
            });
        }
    }

    fn send(&mut self, service: usize, ends: [usize; 2]) -> bool {
        // It starts where the dearer load is.
        let chains = self.chains();
        let gain =
            |from: usize, to: usize| load(self.lots([from, to], &chains), self.cars(), None).0;
        let ends = if gain(ends[0], ends[1]) >= gain(ends[1], ends[0]) {
            ends
        } else {
            [ends[1], ends[0]]
        };
        let stops = ends.map(|town| self.towns[town].station);
        let [Some(a), Some(b)] = stops else {
            return false;
        };
        let order = SessionOrder::AssignSchedule {
            train: self.services[service].train,
            stops: vec![a, b],
            dwell_ticks: DWELL,
        };
        if self.order(order).is_err() {
            return false;
        }
        let now = self.now();
        let service = &mut self.services[service];
        service.ends = ends;
        service.since = now;
        service.earned.clear();
        service.account.clear();
        let number = service.train;
        if self.trace {
            self.note(format!(
                "Dispatch train {} from {} to {}",
                number, self.towns[ends[0]].name, self.towns[ends[1]].name
            ));
        }
        true
    }

    /// Carries a plan out; `false` when it could not be, or when the goods that
    /// are there now make it a bad one.
    fn carry_out(
        &mut self,
        plan: Plan,
        asked: Option<&str>,
        worth: impl Fn(&Plan) -> bool,
    ) -> bool {
        let names = plan
            .ends
            .map(|town| self.towns[town].name.clone())
            .join(" to ");
        let price = plan.price;
        let before = self.cash();
        let mut train = plan;
        if !self.may_plan(plan.joined) {
            return false;
        }
        if !plan.joined {
            let most = (plan.cost - price) * 1.5;
            let Some(cost) = self.lay(plan.ends, most.min(self.spare() - price)) else {
                return false;
            };
            // The lists of both stations are open now.
            let chains = self.chains();
            let seen = self.plan(plan.ends, &chains, None);
            let upkeep = self
                .session
                .prices()
                .map_or(0.0, |prices| prices.upkeep_per_year);
            let seen = Plan {
                cost: cost + seen.price,
                net: seen.net - cost * upkeep,
                loads: plan.loads,
                ..seen
            };
            train = seen;
            if !worth(&seen) {
                // Up to version 8 the track alone is taken back, and the stations wait for
                // another line, where they can stand without one.
                self.take_line_back();
                return false;
            }
            self.note(format!("laid {names} for ${:.0}K", cost / 1_000.0));
        }
        let asked = asked.map(|cargo| (cargo.to_string(), plan.loads));
        let cargo = asked.as_ref().map(|one| one.0.clone());
        // A new line comes with its train.
        self.beside.comes_with = !plan.joined;
        let sent = self.run_train(&train, asked);
        self.beside.comes_with = false;
        self.beside.did = Some(together::Deed::line(
            Plan {
                joined: plan.joined,
                ..train
            },
            cargo,
        ));
        if sent && !plan.joined {
            self.tell_of_first_line(&train, before);
            self.tell_of_line(&train);
        }
        if plan.joined {
            self.note(format!("another train from {names}"));
        }
        sent
    }

    /// The years to the date the medal is given on, or could be given last. One that is given
    /// from a year on can still be had after it, until the scenario is lost.
    fn years_left(&self, goal: &Goal) -> f64 {
        let end = if self.visible_objectives {
            end_shown(goal, self.year())
        } else {
            let first = goal.first_year.filter(|first| self.year() < *first);
            let last = first.or(goal.last_year);
            last.or_else(|| self.lost_after()).or(goal.first_year)
        };
        let end = end.unwrap_or(self.start + 30) + 1;
        let month = f64::from(self.month() % 12) / 12.0;
        f64::from(end - self.year()) - month
    }

    /// The last year before the scenario is lost, where the map names one.
    fn lost_after(&self) -> Option<i32> {
        let standing = self.session.standing(Verdict::Lost);
        let year = |one: &Standing| {
            let Operand::Value(value) = one.condition.operand else {
                return None;
            };
            let first = match one.condition.measure {
                Measure::CurrentYear => value,
                Measure::YearsElapsed => self.start + value,
                _ => return None,
            };
            match one.condition.effective_comparison() {
                Comparison::AtLeast | Comparison::Equal => Some(first - 1),
                Comparison::Greater => Some(first),
                _ => None,
            }
        };
        // A year at the very start only says that the scenario has begun.
        let years = standing.iter().filter(|one| one.direct).filter_map(year);
        years.filter(|year| *year > self.start + 4).min()
    }

    fn buy_rights(&mut self, goal: &Goal, left: f64) {
        // Those a line needs are bought with it.
        let lines = |want: &Want| matches!(want.what, What::Line(_) | What::Joined { .. });
        if goal.wants.iter().any(|want| lines(want) && !want.done) {
            return;
        }
        for none in &goal.rights {
            let Some(price) = none.price.map(|price| price as f64) else {
                continue;
            };
            if price > self.spare() || (price > 0.4 * self.cash() && left > 12.0) {
                continue;
            }
            self.buy_right(none.territory);
        }
    }

    fn buy_right(&mut self, territory: i32) {
        let order = SessionOrder::BuyAccess { territory };
        if self.order(order).is_ok() {
            let name = self
                .session
                .territories()
                .and_then(|map| map.get(territory));
            let name = name.map_or(String::new(), |one| one.name.clone());
            self.note(format!("bought the rights in {name}"));
            self.apart.clear();
            self.look_round();
        }
    }

    /// Joins the towns for whose line somebody has promised it a right it lacks, or at least as
    /// much money as the line costs, before all else ([`offers`]). What is to be kept for them.
    fn work_on_offers(&mut self) -> f64 {
        if !self.visible_objectives {
            return 0.0;
        }
        let mut keep = 0.0;
        for offer in offers(&self.session) {
            let ends = offer.towns.each_ref().map(|name| self.town(name));
            let [Some(a), Some(b)] = ends else {
                continue;
            };
            let rights = self.session.rights();
            let lacks = |id: &i32| rights.is_some_and(|all| all.lacking_in(*id).is_some());
            let opens = offer.rights.iter().any(lacks);
            let chains = self.chains();
            let Some(way) = self.way(a, b) else {
                continue;
            };
            let hops = self.led_from_its_own(self.hops(&way, &chains), [a, b], &chains);
            let rest = self.rest_of(&hops, &chains);
            if !rest.is_finite() || !(opens || offer.cash >= rest) {
                continue;
            }
            // As a line whose date is near: with all it has.
            let hurries = self.hurries;
            keep += self.work_on_line([a, b], NEAR);
            self.hurries = hurries;
        }
        keep
    }

    /// Does what one condition of the goal asks beyond money, and says how many dollars are to be
    /// kept for it.
    fn work_for_the_goal(&mut self, goal: &Goal, index: usize, left: f64) -> f64 {
        let want = &goal.wants[index];
        let lays = matches!(
            want.what,
            What::Line(_) | What::Joined { .. } | What::Towns(_) | What::Track(_)
        );
        if lays && self.leaves(Area::Lines) {
            return 0.0;
        }
        if want.done {
            self.release(goal, index);
            return 0.0;
        }
        match &want.what {
            What::Line(towns) => {
                let ends = towns.each_ref().map(|name| self.town(name));
                match ends {
                    [Some(a), Some(b)] => self.work_on_line([a, b], left),
                    _ => 0.0,
                }
            }
            What::Joined { place, territory } => {
                let ends = self.joining(place, *territory);
                ends.map_or(0.0, |ends| self.work_on_line(ends, left))
            }
            What::Towns(count) => self.work_on_towns(*count, left),
            What::Track(miles) => self.work_on_track(*miles, left),
            What::Loads {
                count,
                now,
                cargo: Some(cargo),
                at,
            } if !self.earns_first(left) => {
                self.work_on_loads(index, [*count, *now], cargo, *at, left)
            }
            _ => 0.0,
        }
    }

    /// The railway earns before it hauls for the goal, unless there is no time for that.
    fn earns_first(&self, left: f64) -> bool {
        self.month() < 36 && left > 12.0
    }

    /// Lets the trains for a cargo go once no part of the goal asks for it any more.
    fn release(&mut self, goal: &Goal, index: usize) {
        let asks = |want: &Want| match &want.what {
            What::Loads { cargo, .. } => cargo.clone(),
            _ => None,
        };
        let Some(cargo) = asks(&goal.wants[index]).filter(|_| self.session.has_express()) else {
            return;
        };
        let mut others = goal.wants.iter().filter(|want| !want.done);
        if !others.any(|want| asks(want).as_ref() == Some(&cargo)) {
            self.let_go(&cargo);
        }
    }

    fn town(&self, name: &str) -> Option<usize> {
        self.towns.iter().position(|town| town.name == name)
    }

    /// Two towns that join a town or a territory with another place in a
    /// territory.
    fn joining(&self, place: &str, territory: i32) -> Option<[usize; 2]> {
        let map = self.session.territories()?;
        let within = |town: &usize| map.counted_at(self.towns[*town].at) == Some(territory);
        let named = |town: &usize| {
            let own = map
                .counted_at(self.towns[*town].at)
                .and_then(|id| map.get(id));
            own.is_some_and(|own| own.name == place)
        };
        let all = 0..self.towns.len();
        let from: Vec<usize> = match self.town(place) {
            Some(town) => vec![town],
            None => all.clone().filter(named).collect(),
        };
        let to: Vec<usize> = all.filter(within).collect();
        let pairs = from.iter().flat_map(|a| to.iter().map(move |b| [*a, *b]));
        pairs
            .filter(|[a, b]| a != b && !self.towns[*a].shut && !self.towns[*b].shut)
            .min_by(|a, b| self.away(*a).total_cmp(&self.away(*b)))
    }

    fn away(&self, ends: [usize; 2]) -> f64 {
        distance(self.towns[ends[0]].at, self.towns[ends[1]].at)
    }

    /// What a hop between two towns would cost, by the straight line.
    fn hop_cost(&self, ends: [usize; 2], chains: &[Option<usize>]) -> f64 {
        if chains[ends[0]].is_some() && chains[ends[0]] == chains[ends[1]] {
            return 0.0;
        }
        let new = ends
            .iter()
            .filter(|town| self.towns[**town].station.is_none());
        let stations: f64 = new.map(|town| self.station_at(*town)).sum();
        let track = self.away(ends) * self.track_per_unit(1.2);
        track + stations + self.rights_cost(ends)
    }

    /// What the hops of a line that are still to be laid cost together, with the rights at the
    /// town where they begin: a hop counts those of the town it goes to alone.
    fn rest_of(&self, hops: &[[usize; 2]], chains: &[Option<usize>]) -> f64 {
        let first = hops.first().and_then(|hop| self.towns[hop[0]].closed);
        let hops = hops.iter().map(|hop| self.hop_cost(*hop, chains));
        first.map_or(0.0, |right| right.1) + hops.sum::<f64>()
    }

    /// The price of the rights a hop from the first of two towns to the second
    /// asks for beside those the first has asked for.
    fn rights_cost(&self, ends: [usize; 2]) -> f64 {
        let [from, to] = ends.map(|town| self.towns[town].closed);
        match to {
            Some(right) if from != Some(right) => right.1,
            _ => 0.0,
        }
    }

    /// The towns to go through from one to another, in hops that are lines of
    /// their own: what is there already costs nothing.
    fn way(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let count = self.towns.len();
        let chains = self.chains();
        let mut cost = vec![f64::INFINITY; count];
        let mut back = vec![usize::MAX; count];
        let mut done = vec![false; count];
        cost[from] = 0.0;
        while let Some(at) = (0..count)
            .filter(|town| !done[*town] && cost[*town].is_finite())
            .min_by(|a, b| cost[*a].total_cmp(&cost[*b]))
        {
            if at == to {
                break;
            }
            done[at] = true;
            for next in 0..count {
                if next == at || !self.may_join([at, next]) {
                    continue;
                }
                let hop = self.hop_cost([at, next], &chains);
                // A long hop leaves a chance to earn by the way.
                let away = self.away([at, next]);
                let hop = if hop == 0.0 {
                    1.0
                } else {
                    hop * (1.0 + away / 30_000.0)
                };
                if cost[at] + hop < cost[next] {
                    cost[next] = cost[at] + hop;
                    back[next] = at;
                }
            }
        }
        if !cost[to].is_finite() {
            return None;
        }
        let mut way = vec![to];
        while way.last() != Some(&from) {
            way.push(back[*way.last().expect("not empty")]);
        }
        way.reverse();
        Some(way)
    }

    /// Lays the next hop of a line that is asked for when it can be paid for in
    /// good time: at once when the rest of it is cheap or the date is near.
    fn work_on_line(&mut self, ends: [usize; 2], left: f64) -> f64 {
        let near = left < 9.0;
        if near && !std::mem::replace(&mut self.hurries, true) {
            // What was too dear is looked at again.
            self.apart.clear();
        }
        if near {
            self.look_at_the_dear();
        }
        let kept = self.kept_back;
        for _ in 0..12 {
            self.kept_back = kept;
            let Some(way) = self.way(ends[0], ends[1]) else {
                return 0.0;
            };
            let chains = self.chains();
            let hops = self.led_from_its_own(self.hops(&way, &chains), ends, &chains);
            // The first that can be laid now.
            let next = hops.iter().find(|hop| self.joins_its_own(**hop));
            let Some(hop) = next.or(hops.first()) else {
                return 0.0;
            };
            if self.refuses(*hop) {
                return 0.0;
            }
            let rest = self.rest_of(&hops, &chains);
            // A right that is not for sale: as where no way is found, nothing is saved for it.
            if !rest.is_finite() {
                return 0.0;
            }
            // What is left of the track the map lets it lay is kept for the line first.
            let wants = hops.iter().map(|hop| self.pieces_for(*hop)).sum::<usize>();
            if self.lacks_track(*hop) {
                self.kept_back += wants;
                return 0.0;
            }
            self.kept_back += self.to_keep(wants, left);
            if self.spare() < rest * if near { 1.1 } else { 3.0 } {
                // What it cannot come to in time is not saved for: the railway would only
                // run down for it.
                let comes = self.visible_objectives || self.comes_to(rest * 1.1, left);
                let comes = near && comes;
                return if comes { rest * 1.2 } else { 0.0 };
            }
            let names = hop.map(|town| self.towns[town].name.clone()).join(" to ");
            let closed = hop.map(|town| self.towns[town].closed);
            for (territory, _) in closed.into_iter().flatten() {
                self.buy_right(territory);
            }
            // While there is time it looks for a cheaper way round.
            let most = match near {
                true => self.spare(),
                false => (1.5 * self.hop_cost(*hop, &chains)).min(self.spare() / 2.0),
            };
            if let Some(cost) = self.lay(*hop, most) {
                self.note(format!(
                    "laid {names} for the goal, ${:.0}K",
                    cost / 1_000.0
                ));
                let chains = self.chains();
                let plan = self.plan(*hop, &chains, None);
                if plan.net > 10_000.0 {
                    self.run_the_first(&plan);
                }
            }
        }
        0.0
    }

    /// Whether it has so much to spend by the date, going by what it earned last year.
    fn comes_to(&self, sum: f64, left: f64) -> bool {
        let earned = self.session.books().and_then(|books| books.profit(1));
        self.spare() + earned.unwrap_or(0.0).max(0.0) * left >= sum
    }

    /// Joins the town that is cheapest to join, when towns are counted.
    fn work_on_towns(&mut self, count: i64, left: f64) -> f64 {
        for _ in 0..6 {
            let missing = count - self.session.cities_connected() as i64;
            if missing <= 0 {
                break;
            }
            let chains = self.chains();
            let all = self.towns.len();
            let hop = (0..all)
                .flat_map(|a| (a + 1..all).map(move |b| [a, b]))
                .filter(|pair| self.allowed(*pair))
                .filter(|pair| self.open(*pair) && pair.iter().any(|town| chains[*town].is_none()))
                .filter(|pair| !self.lacks_track(*pair))
                .map(|pair| {
                    let new = pair.iter().filter(|town| chains[**town].is_none()).count();
                    (self.hop_cost(pair, &chains) / new as f64, pair)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((each, hop)) = hop else {
                return 0.0;
            };
            let rest = each * missing as f64;
            let near = left < 9.0;
            let most = self.spare();
            if most < rest * if near { 1.1 } else { 3.0 } && !(near && most > 2.0 * each) {
                return if near { rest * 1.2 } else { 0.0 };
            }
            let names = hop.map(|town| self.towns[town].name.clone()).join(" to ");
            if let Some(cost) = self.lay(hop, most) {
                self.note(format!(
                    "laid {names} to join a town, ${:.0}K",
                    cost / 1_000.0
                ));
                let chains = self.chains();
                let plan = self.plan(hop, &chains, None);
                if plan.net > 10_000.0 {
                    self.run_the_first(&plan);
                }
            }
        }
        0.0
    }

    /// Lays lines where miles of track are counted: to towns that have none, the longest
    /// for its cost first, and when there are no more to a station in open country. Once
    /// all that is missing can be paid for three times over, or the date is near.
    fn work_on_track(&mut self, miles: i64, left: f64) -> f64 {
        let near = left < 9.0;
        for _ in 0..6 {
            let missing = (2 * miles) as f64 - self.session.track_pieces(None) as f64;
            if missing <= 0.0 {
                break;
            }
            let missing = missing * PIECE;
            let chains = self.chains();
            let all = self.towns.len();
            let hop = (0..all)
                .flat_map(|a| (a + 1..all).map(move |b| [a, b]))
                .filter(|pair| self.allowed(*pair) && self.open(*pair))
                .filter(|pair| pair.iter().any(|town| chains[*town].is_none()))
                .filter(|pair| !self.lacks_track(*pair))
                .map(|pair| (self.hop_cost(pair, &chains) / self.away(pair), pair))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let each = match hop {
                Some((each, _)) => each,
                None => self.track_per_unit(1.2),
            };
            let (rest, most) = (each * missing, self.spare());
            if most < rest * if near { 1.1 } else { 3.0 } {
                return if near { rest * 1.2 } else { 0.0 };
            }
            let Some((_, hop)) = hop else {
                let long = missing.clamp(3_000.0, 12_000.0);
                let ways = [long, long / 2.0, long / 4.0];
                if !ways
                    .iter()
                    .any(|away| self.lay_into_the_country(*away, most))
                {
                    break;
                }
                continue;
            };
            let names = hop.map(|town| self.towns[town].name.clone()).join(" to ");
            if let Some(cost) = self.lay(hop, most) {
                let cost = cost / 1_000.0;
                self.note(format!("laid {names} for its miles, ${cost:.0}K"));
                let plan = self.plan(hop, &self.chains(), None);
                if plan.net > 10_000.0 {
                    self.run_the_first(&plan);
                }
            }
        }
        0.0
    }

    /// Lays a line of about so many units to a new station where nobody lives. `false`
    /// where none can be laid.
    fn lay_into_the_country(&mut self, away: f64, most: f64) -> bool {
        let stations: Vec<[f64; 2]> = (self.session.built_stations().iter())
            .map(|one| one.at)
            .collect();
        let round = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];
        let places = (stations.iter().enumerate()).flat_map(|(from, at)| {
            round.map(|way| (from, [at[0] + way[0] * away, at[1] + way[1] * away]))
        });
        let lonely = |at: [f64; 2]| {
            let near = |other: &[f64; 2]| distance(*other, at) < away * 0.7;
            !stations.iter().any(near)
        };
        let places: Vec<(usize, [f64; 2])> = places.filter(|(_, at)| lonely(*at)).collect();
        for (from, at) in places {
            if self.binds {
                if self.lay_on_to_country(from + 1, at, most) {
                    return true;
                }
                continue;
            }
            self.try_from_here();
            let before = self.stands_for();
            let order = SessionOrder::BuildTracksideStation {
                at,
                heading: 0.0,
                size: Default::default(),
            };
            if self.session.check_trackside_station(at, 0.0).is_err() || self.order(order).is_err()
            {
                continue;
            }
            let last = self.session.built_stations().len();
            let laid = route_order(&self.session, from + 1, last).map(|order| self.order(order));
            let done = matches!(laid, Ok(Ok(())));
            let cost = self.stands_for() - before;
            if done && cost <= most {
                self.note(format!(
                    "laid track into the country, ${:.0}K",
                    cost / 1_000.0
                ));
                return true;
            }
            for _ in 0..1 + usize::from(done) {
                if !self.undo() {
                    break;
                }
            }
        }
        false
    }

    fn note_what_came(&mut self, index: usize, now: i64) {
        self.came.entry(index).or_default().push(now as f64);
    }

    /// Puts trains where the cargo that is asked for goes, until enough of it
    /// should arrive in time: what came in the last year, and what the trains
    /// sent since should bring.
    fn work_on_loads(
        &mut self,
        index: usize,
        [count, now]: [i64; 2],
        cargo: &str,
        at: Option<(Way, i32)>,
        left: f64,
    ) -> f64 {
        self.note_what_came(index, now);
        let came = &self.came[&index];
        let year = came.len().saturating_sub(13);
        let last_year = now as f64 - came[year];
        let tick = self.now();
        let mine = |one: &&Service| one.asked.as_ref().is_some_and(|asked| asked.0 == cargo);
        let young = self
            .services
            .iter()
            .filter(mine)
            .filter(|one| one.since + 540 > tick);
        let expected: f64 = young.filter_map(|one| Some(one.asked.as_ref()?.1)).sum();
        let rate = last_year + 0.6 * expected;
        if rate * (left - 1.0).max(0.5) > (count - now) as f64 * 1.1 {
            return 0.0;
        }
        // What comes is not enough: more of it has to be made.
        let mut keep = 0.0;
        if self.month() > 24 {
            let asked = (count - now) as f64 / (left - 1.0).max(1.0);
            keep = self.build_for_the_goal(cargo, at, asked - rate, left);
        }
        // Past what one person looks after, a train for the goal takes the place of
        // the one that brings least.
        let full = self.services.len() >= self.most_trains() * 4 / 3;
        let least = self.least().filter(|_| full);
        if full && least.is_none() {
            return keep;
        }
        let score = |plan: &Plan| (plan.loads * 40_000.0 + plan.net) / plan.cost.max(60_000.0);
        // One far line for it does not take all there is.
        let bearable = 0.5 * self.cash().max(1_500_000.0);
        let good = |plan: &Plan| plan.loads > 0.3 && plan.cost < bearable;
        let best = |most: f64| {
            let plans = self.plans(most, Some(cargo), at).into_iter();
            plans
                .filter(good)
                .max_by(|a, b| score(a).total_cmp(&score(b)))
        };
        let best = best(self.spare()).or_else(|| {
            // It saves for the best there is.
            if let Some(plan) = best(f64::INFINITY) {
                keep += 1.1 * plan.cost;
            }
            None
        });
        if let Some(plan) = best {
            let first = self.session.orders().len() + 1;
            let done = self.carry_out(plan, Some(cargo), |_| true);
            if self.trace {
                self.decisions.push(json!({
                    "tick": self.session.tick(),
                    "first_seq": first,
                    "after_seq": self.session.orders().len(),
                    "line": plan.ends.map(|n| &self.towns[n].name),
                    "asked": cargo,
                }));
            }
            if let Some((train, _)) = least.filter(|_| done) {
                self.retire(train);
            }
        }
        keep
    }

    /// Buys a new locomotive in place of an old one where what it saves in upkeep and
    /// fuel, and half of what it brings by being quicker, pay a seventh of its price a
    /// year.
    fn renew(&mut self, left: f64) {
        if left < 5.0 {
            return;
        }
        let year = self.year();
        for index in (0..self.services.len()).rev() {
            let service = self.services[index].clone();
            let trains = self.session.trains();
            let Some(train) = trains.iter().find(|one| one.id == service.train) else {
                continue;
            };
            let Some(haul) = train.haul else {
                continue;
            };
            let (age, cars) = (year - haul.bought, train.consist.car_count());
            if age < RENEWED {
                continue;
            }
            let name = train.consist.locomotive.clone();
            let best = {
                let saves = self.saves_with(&service, &name, age, cars);
                let offers = self.offers.iter().enumerate();
                offers
                    .filter(|(_, offer)| self.can_run(offer, service.ends))
                    .map(|(engine, offer)| (engine, saves(offer)))
                    .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
            };
            let Some((engine, _)) = best.filter(|(_, saves)| *saves > 0.0) else {
                continue;
            };
            let price = self.offers[engine].price;
            if price > 0.5 * self.spare() {
                continue;
            }
            let plan = Plan {
                ends: service.ends,
                cost: price,
                net: 0.0,
                gross: service.hoped,
                loads: 0.0,
                joined: true,
                engine,
                cars,
                price,
            };
            if self.run_train(&plan, service.asked.clone()) {
                self.retire(service.train);
            }
        }
    }

    /// What a train would save or bring more in a year with another locomotive, its price
    /// spread over seven, than with its own, so many years old.
    fn saves_with<'a>(
        &'a self,
        service: &'a Service,
        name: &str,
        age: i32,
        cars: usize,
    ) -> impl Fn(&Offer) -> f64 + 'a {
        let prices = self.session.prices().expect("a game with costs");
        let upkeep = prices.locomotive(name).map_or(0.0, |one| one.upkeep);
        let length = self.away(service.ends) * 1.3;
        let (minutes, fuel) = self.goes(service.ends, length, name, age, cars);
        let kept = upkeep * older(age, 1.0) + fuel * MINUTES_A_YEAR / minutes;
        let brought = self.brought(service);
        move |offer| {
            let (trips, costs) = self.trips(service.ends, length, offer, cars);
            let quicker = trips * minutes / MINUTES_A_YEAR - 1.0;
            // What more trips would bring runs short, and fewer bring so much less.
            let trade = brought * quicker * if quicker > 0.0 { 0.5 } else { 1.0 };
            kept - costs + trade - offer.price / 7.0
        }
    }

    fn retire(&mut self, train: usize) {
        if self.leaves(Area::Trains) {
            return;
        }
        self.services.retain(|one| one.train != train);
        let _ = self.order(SessionOrder::RetireTrain { train });
    }

    /// What may be spent to grow, and what has to come of it; `None` where nothing can. `keep`
    /// dollars are kept for the goal.
    fn room_to_grow(&self, goal: &Goal, left: f64, keep: f64) -> Option<Room> {
        let wanted = |test: &dyn Fn(&What) -> Option<i64>| {
            goal.wants
                .iter()
                .find_map(|want| Some((test(&want.what)?, want.done)))
        };
        let cash = wanted(&|what| match what {
            What::Cash(sum) => Some(*sum),
            _ => None,
        });
        // What is put by for the goal's work may be used by what brings it back in time
        // (docs/evidence/bot-date-v1.md).
        let lent = if self.visible_objectives { keep } else { 0.0 };
        // Cash that has to be there on the day is not spent on the last days.
        let keep = match cash {
            Some((sum, true)) if left < 4.0 => keep + sum as f64,
            _ => keep,
        };
        let most = self.spare() - keep;
        // With all the trains one person looks after, a new line takes the place
        // of the train that earns least.
        let full = self.services.len() >= self.most_trains();
        let least = self.least().filter(|_| full && !self.leaves(Area::Trains));
        (!full || least.is_some()).then_some(Room {
            most,
            lent,
            left,
            cash: cash.is_some(),
            least,
        })
    }

    /// Every line and further train that is worth it.
    fn growing_plans(&self, room: Room) -> Vec<Plan> {
        let trains = self.services.len() as f64;
        let most_trains = self.track_length() / 1_500.0;
        let (full, least_brought) = (room.least.is_some(), room.least_brought());
        let plans = self.plans(room.most + room.lent, None, None).into_iter();
        let plans = plans.filter(|plan| room.in_time(plan));
        let plans = plans.filter(|plan| !plan.joined || trains < most_trains);
        let plans = plans.filter(|plan| !full || !plan.joined && plan.net > 2.5 * least_brought);
        plans.collect()
    }

    /// The best thing to put money into, if there is one. `keep` dollars are
    /// kept for the goal.
    fn grow(&mut self, goal: &Goal, left: f64, keep: f64) -> bool {
        let Some(room) = self.room_to_grow(goal, left, keep) else {
            return false;
        };
        let (most, least, least_brought) = (room.most, room.least, room.least_brought());
        let full = least.is_some();
        let in_time = move |plan: &Plan| room.in_time(plan);
        let plans = self.growing_plans(room).into_iter();
        let (best, alternative) = best_investment(plans, self.trace && self.visible_objectives);
        let line = best.as_ref().map_or(0.0, Plan::return_per_dollar);
        if self.stop_at_works(line, most, left, full.then_some(least_brought)) {
            if let Some((train, _)) = least {
                self.retire(train);
            }
            return true;
        }
        if self.buy_what_beats(line, goal, left, most) {
            return true;
        }
        let Some(plan) = best else {
            return false;
        };
        let first = self.session.orders().len() + 1;
        let told = self.diary.len();
        let done = self.carry_out(plan, None, in_time);
        if self.trace && !done && self.diary.len() > told {
            // The line is laid, but no train went on it yet: why it was laid is told all the same.
            self.decisions.push(json!({
                "tick": self.session.tick(),
                "first_seq": first,
                "after_seq": self.session.orders().len(),
                "line": plan.ends.map(|n| &self.towns[n].name),
                "expected_net": plan.net,
                "estimated_cost": plan.cost,
                "forecast_alternative":
                    alternative.as_ref().map(|plan| self.route_forecast(plan)),
            }));
        }
        if done && self.trace {
            let mut decision = json!({
                "date": self.session.date().map(|date| date.to_string()),
                "tick": self.session.tick(),
                "first_seq": first,
                "after_seq": self.session.orders().len(),
                "route": plan.ends.map(|n| &self.towns[n].name),
                "objective": goal.objective,
                "reason": "Highest expected annual return per dollar among eligible plans",
                "estimated_cost": plan.cost,
                "expected_net": plan.net,
                "budget": most,
            });
            if self.visible_objectives {
                decision["forecast_alternative"] =
                    json!(alternative.as_ref().map(|plan| self.route_forecast(plan)));
            }
            self.decisions.push(decision);
        }
        if let Some((train, _)) = least.filter(|_| done) {
            self.retire(train);
            return false;
        }
        done || !plan.joined
    }

    /// The train that brought least in its last year, of those that had one and
    /// are not sent for the goal, and what it brought and left.
    fn least(&self) -> Option<(usize, f64)> {
        let now = self.now();
        let services = self.services.iter();
        services
            .filter(|one| one.asked.is_none() && one.since + 540 < now)
            .map(|one| (one.train, self.left_over(one)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn track_length(&self) -> f64 {
        let paths = self.session.network().paths().iter();
        paths.map(|path| engine::track::path_length(path)).sum()
    }

    /// Sends a train that earned little in a year to where more waits, or gives
    /// it up.
    fn move_poor_trains(&mut self, left: f64) {
        let now = self.now();
        let trains = self.services.len().max(1) as f64;
        let mean = self
            .services
            .iter()
            .map(|one| self.left_over(one))
            .sum::<f64>()
            / trains;
        let least = (0.4 * mean).max(20_000.0);
        let poor: Vec<usize> = (0..self.services.len())
            .filter(|index| {
                let one = &self.services[*index];
                one.asked.is_none() && one.since + 540 < now && self.left_over(one) < least
            })
            .collect();
        for index in poor.into_iter().rev() {
            let chains = self.chains();
            let from = chains[self.services[index].ends[0]];
            let along = |[a, _]: [usize; 2], joined| joined && chains[a] == from;
            let plans = self.plans_between(&chains, f64::INFINITY, None, None, along);
            let best = plans
                .into_iter()
                .filter(|plan| plan.net > 1.5 * least)
                .max_by(|a, b| a.net.total_cmp(&b.net));
            // One that costs more than it brings, there and where it was before, is given up.
            let hopeless = self.session.has_pull()
                && self.services[index].moved
                && self.left_over(&self.services[index]) < 0.0;
            match best.filter(|_| !hopeless) {
                Some(plan) => {
                    if self.send(index, plan.ends) {
                        self.services[index].hoped = plan.gross / self.true_part();
                        self.services[index].moved = true;
                    }
                }
                None if self.left_over(&self.services[index]) < 0.3 * least && left > 1.0 => {
                    let train = self.services.remove(index).train;
                    let _ = self.order(SessionOrder::RetireTrain { train });
                }
                None => {}
            }
        }
    }
}

pub fn first_train(session: &Session) -> Consist {
    let cars = if session.has_freight() { 4 } else { 2 };
    let offers = session.on_sale().unwrap_or_default();
    let cash = match session.prices() {
        Some(_) => session.player().cash,
        None => f64::INFINITY,
    };
    let engine = session
        .sensible(&offers, cash)
        .map(|offer| offer.name.clone());
    Consist {
        locomotive: engine.unwrap_or_else(|| "Planet Loco".to_string()),
        cars: vec!["Boxcar".to_string(); cars],
    }
}

fn find_answer<'a>(answers: impl Iterator<Item = &'a [u8]>, preference: &str) -> Option<usize> {
    let mut matching = answers.enumerate().filter_map(|(index, bytes)| {
        let label: String = bytes.iter().copied().map(char::from).collect();
        label
            .to_lowercase()
            .contains(preference)
            .then_some(index + 1)
    });
    let index = matching.next()?;
    matching.next().is_none().then_some(index)
}

#[cfg(test)]
mod tests {
    use super::{
        comes_a_year, controlled_with_objectives, find_answer, goal_to_play, haul, held_for,
        new_map_session, Lot, Options, Planning, Player, Sight, Style,
    };

    #[test]
    fn a_medal_without_a_year_ends_with_the_first_that_names_one() {
        use super::{end_shown, Goal};
        let of = |first_year, last_year, decided| Goal {
            first_year,
            last_year,
            decided,
            ..Goal::default()
        };
        // Coast to Coast: a gold without a year, silver and bronze from 1915.
        assert_eq!(end_shown(&of(None, None, Some(1915)), 1895), Some(1915));
        // Its own year comes first.
        let own = of(Some(1930), Some(1930), Some(1915));
        assert_eq!(end_shown(&own, 1895), Some(1930));
        assert_eq!(
            end_shown(&of(None, Some(1909), Some(1915)), 1895),
            Some(1909)
        );
        // No medal names one, or it has passed: the player reckons with thirty years.
        assert_eq!(end_shown(&of(None, None, None), 1895), None);
        assert_eq!(end_shown(&of(None, None, Some(1915)), 1916), None);
    }

    #[test]
    fn a_pile_is_there_once_and_what_comes_is_there_each_year() {
        let lot = |cargo, gain, loads| Lot {
            cargo,
            gain,
            loads,
            a_year: comes_a_year(cargo, loads),
            made: 0.0,
            lasts: 1.0,
        };
        let lots = [lot("Milk", 10.0, 10.0), lot("Passengers", 20.0, 6.0)];
        assert_eq!(lots[0].a_year, 3.0);
        assert_eq!(lots[1].a_year, 4.0);
        // The dearest first, as far as the cars go.
        let first = |lot: &Lot| lot.loads + lot.a_year;
        assert_eq!(haul(&lots, first, 0.0, 12.0), 10.0 * 20.0 + 2.0 * 10.0);
        assert_eq!(haul(&lots, |lot| lot.a_year, 0.0, 12.0), 80.0 + 30.0);
        // A train that came before takes its part first, and leaves nothing of the later years.
        assert_eq!(haul(&lots, first, 12.0, 12.0), 11.0 * 10.0);
        assert_eq!(haul(&lots, |lot| lot.a_year, 12.0, 12.0), 0.0);
    }

    /// The script knows what the account of a train says at a month's end, though the train has
    /// not finished a round.
    #[test]
    fn a_train_is_judged_by_its_account() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            return;
        };
        let session = new_map_session(&root, "British Isles", 11, 7, true).unwrap();
        let mut player = Player::new(session, Style::default(), 1830);
        player.run(Options::default());
        let mut without_a_round = 0;
        for service in &player.services {
            let mut trains = player.session.trains().into_iter();
            let train = trains.find(|one| one.id == service.train).unwrap();
            let of = train.operating.unwrap();
            assert_eq!(service.stood, (of.revenue, of.fuel + of.upkeep));
            let came: f64 = service.account.iter().map(|one| one.1).sum();
            let rounds: f64 = service.earned.iter().map(|one| one.1).sum();
            assert!(came + 1e-6 >= rounds);
            without_a_round += usize::from(came > 0.0 && service.earned.is_empty());
        }
        assert!(without_a_round > 0);
    }

    /// *Orient Express*: the line of its medals begins in the Ottoman Empire, whose rights cost
    /// more than the line itself.
    #[test]
    fn the_rights_where_a_line_begins_are_in_its_price() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            return;
        };
        let session = new_map_session(&root, "Orient Express", 1, 7, true).unwrap();
        let mut player = Player::new(session, Style::default(), 1880);
        player.look_at_the_sea();
        player.look_round();
        let [from, to] = ["Istanbul", "Vienna"].map(|name| player.town(name).unwrap());
        let (territory, price) = player.towns[from].closed.unwrap();
        assert_eq!(price, 5_000_000.0);
        let chains = player.chains();
        let way = player.way(from, to).unwrap();
        let hops: Vec<[usize; 2]> = way.windows(2).map(|pair| [pair[0], pair[1]]).collect();
        let line: f64 = hops.iter().map(|hop| player.hop_cost(*hop, &chains)).sum();
        assert_eq!(player.rest_of(&hops, &chains), line + price);
        // From the next town on they are paid for or not asked.
        let rest = player.rest_of(&hops[1..], &chains);
        let next = player.towns[hops[1][0]].closed;
        let due = next.map_or(0.0, |right| right.1);
        let line: f64 = hops[1..]
            .iter()
            .map(|hop| player.hop_cost(*hop, &chains))
            .sum();
        assert_eq!(rest, line + due);
        assert_eq!(player.rest_of(&[], &chains), 0.0);
        // Rights that nobody sells make a line that is not saved for.
        player.towns[from].closed = Some((territory, f64::INFINITY));
        assert!(!player.rest_of(&hops, &chains).is_finite());
        player.visible_objectives = true;
        assert_eq!(player.work_on_line([from, to], 5.0), 0.0);
    }

    /// Before two places are joined the bot is told of nobody who wants to travel, as in the
    /// original (#556); it reckons them from the houses and the way.
    #[test]
    fn nobody_is_told_of_who_wants_to_travel_where_no_track_leads() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            return;
        };
        let look = |sight: bool| {
            let session = new_map_session(&root, "Ireland", 18, 13, true).unwrap();
            let mut player = Player::new(session, Style::default(), 1846);
            player.sight = sight.then(|| Sight::new(player.towns.len()));
            player.look_at_the_sea();
            let town = (0..player.towns.len())
                .find(|town| player.build_station(*town, f64::INFINITY))
                .unwrap();
            let station = player.towns[town].station.unwrap();
            (player.told_of(station).len(), player, town)
        };
        let (told, _, _) = look(false);
        assert!(told > 0);
        let (told, mut player, _) = look(true);
        assert_eq!(told, 0);
        player.undo();
        player.look_round();
        player.look_at_the_map();
        let known = player.towns.iter().filter(|town| !town.goods.is_empty());
        let heads: Vec<_> = known.flat_map(|town| &town.travellers).collect();
        assert!(!heads.is_empty());
        assert!(heads.iter().all(|one| one.cargo == "Passengers"));
        // The same of a fare for a unit of way, whoever it is.
        for (town, one) in player.towns.iter().enumerate() {
            for head in &one.travellers {
                let fare = 6.6 * player.away([town, head.to]);
                assert!((head.fare - fare).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn objective_planning_uses_no_private_loss_deadline() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            return;
        };
        let session = new_map_session(&root, "Chicago to New York", 1200, 8, true).unwrap();
        let goal = goal_to_play(&session).unwrap();
        assert_eq!((goal.first_year, goal.last_year), (None, None));

        let mut player = Player::new(session, Style::default(), 1905);
        assert_eq!(player.years_left(&goal), 26.0);
        player.visible_objectives = true;
        // The window says "Bronze from 1930".
        assert_eq!(player.years_left(&goal), 26.0);

        // Here the scenario is lost as 1956 begins, which only the map's rules say: the window
        // says "Bronze from 1956".
        let session = new_map_session(&root, "Pacific NW", 1200, 8, true).unwrap();
        let goal = super::goal_to_play(&session).unwrap();
        let mut player = Player::new(session, Style::default(), 1930);
        assert_eq!(player.years_left(&goal), 26.0);
        player.visible_objectives = true;
        assert_eq!(player.years_left(&goal), 27.0);
    }

    #[test]
    fn objective_discards_a_missing_station_before_trying_to_lay_track() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            return;
        };
        let session = new_map_session(&root, "Ireland", 18, 13, true).unwrap();
        let mut player = Player::new(session, Style::default(), 1846);
        player.visible_objectives = true;
        let town = (0..player.towns.len())
            .find(|&town| player.build_station(town, f64::INFINITY))
            .expect("a town for a station");
        let other = (0..player.towns.len()).find(|&one| one != town).unwrap();
        player
            .session
            .apply(engine::session::SessionOrder::RemoveLastBuild)
            .unwrap();
        let state = player.session.state_digest();
        let orders = player.session.orders().len();

        assert!(player.towns[town].station.is_some());
        assert_eq!(player.lay([town, other], f64::INFINITY), None);
        assert!(player.towns[town].station.is_none());
        assert_eq!(player.session.orders().len(), orders);
        assert_eq!(player.session.state_digest(), state);

        // The frozen player finds out as it is about to lay, and what it built is undone.
        player.visible_objectives = false;
        player.towns[town].station = Some(usize::MAX);
        let stations = player.session.built_stations().len();
        assert_eq!(player.lay([town, other], f64::INFINITY), None);
        assert!(player.towns[town].station.is_none());
        assert_eq!(player.session.built_stations().len(), stations);
    }

    /// Where the map binds the company's track together, towns are looked at without building,
    /// and see what a station there has; and every line joins the one before.
    #[test]
    fn every_line_joins_its_own_where_the_map_binds_track_together() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        let session = new_map_session(&root, "Crossing the Alps", 18, 7, true).unwrap();
        assert!(session.build_bars().apart);
        let mut player = Player::new(session, Style::default(), 1850);
        player.visible_objectives = true;
        let state = player.session.state_digest();
        player.look_round();
        player.look_at_the_sea();
        assert_eq!(player.session.state_digest(), state, "nothing was built");
        let seen = |town: &super::Town| !town.goods.is_empty();
        assert!(player.towns.iter().any(seen));

        // The nearest towns that a line can lead between, and what the first has.
        let count = player.towns.len();
        let pairs = (0..count).flat_map(|a| (a + 1..count).map(move |b| [a, b]));
        let mut pairs: Vec<[usize; 2]> = pairs
            .filter(|pair| player.open(*pair) && player.allowed(*pair))
            .collect();
        pairs.sort_by(|a, b| player.away(*a).total_cmp(&player.away(*b)));
        let from_afar = |player: &Player, town: usize| -> Vec<(String, f64, i32)> {
            let goods = player.towns[town].goods.iter();
            goods
                .map(|one| (one.cargo.clone(), one.loads, one.price))
                .collect()
        };
        let first = pairs[0][0];
        let told = from_afar(&player, first);
        assert!(player.build_station(first, f64::INFINITY));
        assert_eq!(from_afar(&player, first), told, "as a station there has it");
        assert!(player.undo());

        let most = player.cash();
        let laid = pairs.iter().find(|pair| player.lay(**pair, most).is_some());
        let laid = *laid.expect("a first line");
        let apart = pairs
            .iter()
            .find(|pair| pair.iter().all(|town| !laid.contains(town)));
        let apart = *apart.expect("two other towns");
        assert!(!player.open(apart), "it would join nothing");
        let orders = player.session.orders().len();
        assert_eq!(player.lay(apart, most), None);
        assert_eq!(player.session.orders().len(), orders);
        // A line that is asked for there is led to first.
        let chains = player.chains();
        let hops = player.led_from_its_own(vec![apart], apart, &chains);
        assert!(hops.len() > 1);
        assert!(player.joins_its_own(hops[0]), "{hops:?}");
        assert!(hops.contains(&apart) || hops.contains(&[apart[1], apart[0]]));
        // All of it hangs together, and a line taken back goes with its station.
        let places = player.session.station_places();
        assert!(places.len() == 2 && places[0].chain == places[1].chain);
        for _ in 0..player.with_line {
            assert!(player.undo());
        }
        assert!(player.session.built_stations().is_empty());
        assert_eq!(player.session.track_pieces(None), 0);
    }

    /// Whatever keeps a line from being laid, version 10 leaves nothing of it: no station, no
    /// track, and the money is all there again. The bot before it kept the stations of a line
    /// that was not worth it once the goods of both were seen.
    #[test]
    fn a_line_that_is_not_kept_leaves_nothing_behind() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        let mut tried = 0;
        for map in ["Japan Trembles", "Crossing the Alps", "Louisiana"] {
            let start = |leaves_nothing: bool| {
                let session = new_map_session(&root, map, 24, 7, true).unwrap();
                let year = session.date().map_or(0, |date| date.year as i32);
                let mut player = Player::new(session, Style::default(), year);
                player.visible_objectives = true;
                player.leaves_nothing = leaves_nothing;
                player.look_at_engines();
                player.look_round();
                player.look_at_the_sea();
                player
            };
            let mut player = start(true);
            let binds = player.binds;
            let count = player.towns.len();
            let pairs = (0..count).flat_map(|a| (a + 1..count).map(move |b| [a, b]));
            let mut pairs: Vec<[usize; 2]> = pairs
                .filter(|pair| player.open(*pair) && player.allowed(*pair))
                .collect();
            pairs.sort_by(|a, b| player.away(*a).total_cmp(&player.away(*b)));
            let stands = |player: &Player| {
                let session = &player.session;
                let own = player.towns.iter().map(|town| town.station);
                (
                    session.built_stations().to_vec(),
                    session.track_pieces(None),
                    own.collect::<Vec<_>>(),
                    [player.cash(), player.stands_for()].map(|sum| (sum * 100.0).round() as i64),
                )
            };
            // The first line of all, with a new station or two, and then one from a station that
            // stands: once it is there, it is not worth it.
            let refused = |player: &mut Player, ends: [usize; 2]| {
                let plan = player.plan(ends, &player.chains(), None);
                // Two stations on one line already: there a train alone would be bought.
                !plan.joined && player.carry_out(plan, None, |_| false)
            };
            let was = stands(&player);
            let first = pairs.iter().find(|pair| {
                let orders = player.session.orders().len();
                assert!(!refused(&mut player, **pair));
                assert_eq!(stands(&player), was, "{map}: {pair:?}");
                player.session.orders().len() > orders + 3
            });
            let first = *first.expect("a line that was laid and taken back");
            let mut before = start(false);
            let new = first.iter().filter(|town| was.2[**town].is_none()).count();
            assert!(!refused(&mut before, first));
            let kept = before.session.built_stations().len() - was.0.len();
            assert!(new > 0);
            assert_eq!(kept, if binds { 0 } else { new }, "{map}: version 8");

            let cost = player.lay(first, player.cash()).expect("it can be laid");
            assert!(cost > 0.0);
            let was = stands(&player);
            let next = pairs.iter().filter(|pair| {
                pair.iter().filter(|town| first.contains(town)).count() == 1 && player.open(**pair)
            });
            let next: Vec<[usize; 2]> = next.copied().take(12).collect();
            for pair in next {
                assert!(!refused(&mut player, pair));
                assert_eq!(stands(&player), was, "{map}: {pair:?} is not worth it");
                // Too dear, by a dollar and by all of it.
                player.apart.clear();
                player.dear.clear();
                if let Some(cost) = player.lay(pair, f64::INFINITY) {
                    tried += 1;
                    player.take_line_back();
                    assert_eq!(stands(&player), was, "{map}: {pair:?} is taken back");
                    for most in [cost - 1.0, 1.0] {
                        player.apart.clear();
                        // For a little less there may be a smaller station.
                        if let Some(cost) = player.lay(pair, most) {
                            assert!(cost <= most && most > 1.0);
                            player.take_line_back();
                        }
                        assert_eq!(stands(&player), was, "{map}: {pair:?} for ${most}");
                    }
                }
                player.apart.clear();
                player.dear.clear();
            }
        }
        // Not on every map is there money left for a second line.
        assert!(tried > 3, "{tried} lines from a station that stands");
    }

    /// Where houses stand in the way of track, the places of the stations are those with the
    /// cheapest way between them: no line is lost by that and some are won, and all together
    /// cost less.
    #[test]
    fn a_line_is_laid_between_the_places_with_the_cheapest_way() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        let session = new_map_session(&root, "Eastern Canada", 18, 7, true).unwrap();
        assert!(session.has_obstacles());
        let mut player = Player::new(session, Style::default(), 1850);
        player.visible_objectives = true;
        player.look_round();
        player.look_at_the_sea();
        let count = player.towns.len();
        let pairs = (0..count).flat_map(|a| (a + 1..count).map(move |b| [a, b]));
        let mut pairs: Vec<[usize; 2]> = pairs
            .filter(|pair| player.open(*pair) && player.allowed(*pair))
            .collect();
        pairs.sort_by(|a, b| player.away(*a).total_cmp(&player.away(*b)));
        // The company begins with a station here.
        let start = player.session.built_stations().len();
        let mut spent = [0.0; 2];
        for pair in pairs.into_iter().take(12) {
            let ways = [(false, false), (true, false), (true, true)];
            let [nearest, cheapest, outward] = ways.map(|(further, outward)| {
                (player.looks_further, player.looks_outward) = (further, outward);
                let cost = player.lay(pair, f64::INFINITY);
                assert!(player.place.is_empty());
                assert_eq!(player.open(pair), cost.is_some());
                let built = if cost.is_some() {
                    player.with_line + 2
                } else {
                    0
                };
                let stations = player.session.built_stations().len();
                assert!(stations <= start + 2 * built.min(1), "{pair:?}");
                for _ in 0..built {
                    player.undo();
                }
                assert_eq!(player.session.built_stations().len(), start);
                player.apart.clear();
                cost
            });
            assert!(cheapest.is_some() || nearest.is_none(), "{pair:?} is lost");
            assert!(outward.is_some() || cheapest.is_none(), "{pair:?} is lost");
            if let (Some(nearest), Some(cheapest)) = (nearest, cheapest) {
                spent[0] += nearest;
                spent[1] += cheapest;
            }
        }
        assert!(spent[1] < 0.99 * spent[0] && spent[1] > 0.0, "{spent:?}");
    }

    /// Where a town is full, houses go for the station: it is all tried on a copy of the game
    /// on which no day passes, and where the line is not laid the game is as it was.
    #[test]
    fn houses_go_for_a_station_only_with_the_line() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        let session = new_map_session(&root, "Louisiana", 18, 7, true).unwrap();
        let mut player = Player::new(session, Style::default(), 1850);
        player.visible_objectives = true;
        player.trace = true;
        player.look_round();
        let named = |name: &str| {
            let mut towns = player.towns.iter();
            towns.position(|town| town.name == name).expect("a town")
        };
        let ends = [named("New Orleans"), named("Baton Rouge")];
        let (tick, start) = (player.session.tick(), player.session.state_digest());
        let told = (player.session.orders().len(), player.decisions.len());

        // The houses can be paid, and the line cannot.
        let little = player.lay_where_houses_go(ends, &ends[..1], 100_000.0);
        assert_eq!(little, None);
        assert_eq!(player.session.state_digest(), start);
        let now = (player.session.orders().len(), player.decisions.len());
        assert_eq!(now, told);
        assert!(ends
            .iter()
            .all(|town| player.towns[*town].station.is_none()));

        let cash = player.cash();
        player.apart.clear();
        let cost = player.lay_where_houses_go(ends, &ends[..1], cash);
        assert_eq!(player.session.tick(), tick);
        assert_eq!(cost, Some(cash - player.cash()));
        let orders = &player.session.orders()[told.0..];
        let gone = |one: &engine::session::TimedOrder| {
            let order = &one.order;
            matches!(
                order,
                engine::session::SessionOrder::TakeDownBuilding { .. }
            )
        };
        let houses = orders.iter().take_while(|one| gone(one)).count();
        assert!((1..=4).contains(&houses), "{houses} houses");
        assert_eq!(orders.iter().filter(|one| gone(one)).count(), houses);
        assert_eq!(player.session.built_stations().len(), 2);

        // Houses do not come back by an undo: version 10, which takes all of a line back that
        // it does not keep, has the game again as it was.
        player.take_line_back();
        assert_eq!(player.session.built_stations().len(), 2, "version 8");
        let session = new_map_session(&root, "Louisiana", 18, 7, true).unwrap();
        let mut player = Player::new(session, Style::default(), 1850);
        player.visible_objectives = true;
        player.leaves_nothing = true;
        player.look_round();
        assert_eq!(player.session.state_digest(), start);
        let laid = player.lay_where_houses_go(ends, &ends[..1], cash);
        assert_eq!(laid, cost);
        player.take_line_back();
        assert_eq!(player.session.state_digest(), start);
        assert!(ends
            .iter()
            .all(|town| player.towns[*town].station.is_none()));
    }

    /// *California Island* opens two towns and tells the player that their line opens the rest,
    /// whose right costs $100M. The bot does what is offered first.
    #[test]
    fn what_a_map_offers_for_a_line_is_done_first() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        let session = new_map_session(&root, "California Island", 18, 7, true).unwrap();
        let mut player = Player::new(session, Style::default(), 2050);
        player.visible_objectives = true;
        player.look_at_engines();
        player.look_round();
        player.look_at_the_sea();
        let closed = |player: &Player| {
            let towns = player.towns.iter();
            towns.filter(|town| town.closed.is_some()).count()
        };
        assert!(closed(&player) > 15);
        let offered = crate::offers::offers(&player.session);
        assert_eq!(offered.len(), 1, "{offered:?}");
        assert_eq!(offered[0].towns, ["Santa Rosa", "Winnefred"]);
        assert!(offered[0].cash == 1e6 && offered[0].rights.len() == 1);
        assert_eq!(player.work_on_offers(), 0.0, "it could be paid");
        assert!(player.session.cities_joined("Santa Rosa", "Winnefred"));
        assert!(crate::offers::offers(&player.session).is_empty());
        player.wait(30);
        player.look_round();
        assert_eq!(closed(&player), 0, "the map keeps its word");
    }

    /// From 1904 on there are electric locomotives, and track with a wire for them. The bot hangs
    /// it over all it has once that is worth it, and buys such locomotives then.
    #[test]
    fn a_wire_is_hung_where_electric_locomotives_are_worth_it() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        // Of *Chicago to New York* 7 to 18, the first of which stood here, version 14 hangs none: its
        // railway there is longer, and the wire would bring less than its upkeep. On *Italy* it
        // does so in five starts of six (`docs/evidence/bot-yield-v1.md`).
        let session = new_map_session(&root, "Italy", 1_200, 321, true).unwrap();
        assert!(session.wire_is_known() && !session.has_wire());
        let mut electric = 0;
        let mut look = |session: &engine::session::Session, _: &crate::diary::Diary| {
            let market = session.market().expect("a market");
            let trains = session.trains();
            let under_it = trains
                .iter()
                .filter(|train| market.is_electric(&train.consist.locomotive));
            electric = under_it.count();
            electric == 0 && session.date().is_some_and(|date| date.year < 1960)
        };
        // Whoever looks on ends the game with a no: that is no fault.
        let (session, _) = super::bot(session, "Italy", 321, &mut look).unwrap();
        assert!(
            session.has_wire() && electric > 0,
            "{electric} electric trains"
        );
    }

    #[test]
    fn objective_trace_preserves_route_and_financing_orders() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            return;
        };
        // Long enough that it weighs one route against another and sells a bond: in its first
        // years here it can seldom pay for two.
        let play = |seed, trace| {
            controlled_with_objectives(
                new_map_session(&root, "Ireland", 48, seed, true).unwrap(),
                "Ireland",
                seed,
                &Style::default(),
                Options {
                    trace,
                    ..Options::default()
                },
                Planning::Objective,
                None,
            )
            .unwrap()
        };
        let weighs = |row: &&super::Value| {
            row["route"].is_array() && row["forecast_alternative"].is_object()
        };
        let borrows = |row: &&super::Value| row["borrow_quote"].is_object();
        // The first start that shows both: which that is changes with the bot and the rules.
        let shows = |play: &super::Play| {
            let rows = || play.decisions.iter();
            rows().any(|row| weighs(&row)) && rows().any(|row| borrows(&row))
        };
        let mut starts = (7..40).map(|seed| (seed, play(seed, true)));
        let (seed, traced) = starts.find(|(_, play)| shows(play)).unwrap();
        let plain = play(seed, false);
        assert_eq!(traced.orders(), plain.orders());
        assert_eq!(traced.session.state_digest(), plain.session.state_digest());
        let route = traced.decisions.iter().find(weighs).unwrap();
        assert!(route["forecast_alternative"]["estimated_cost"].is_number());
        assert!(route["objective"].is_string());
        assert!(route["first_seq"].as_u64().unwrap() <= route["after_seq"].as_u64().unwrap());
        let bond = traced.decisions.iter().find(borrows).unwrap();
        let seq = bond["first_seq"].as_u64().unwrap();
        assert!(traced
            .decisions
            .iter()
            .any(|row| row["seq"] == seq && row["action"].get("issue-bond").is_some()));
        assert!(
            bond["return_rate"].as_f64().unwrap()
                > bond["borrow_quote"]["minimum_return_rate"]
                    .as_f64()
                    .unwrap()
        );
    }

    #[test]
    fn track_is_kept_for_a_line_only_where_the_map_gives_too_little_in_time() {
        // 900 pieces, and 100 more come each year: there is time until it is short.
        assert_eq!(held_for(900, 100.0, 20.0), 0);
        assert_eq!(held_for(900, 100.0, 9.0), 435);
        assert_eq!(held_for(900, 100.0, 3.0), 1_035);
        assert_eq!(held_for(900, 100.0, 0.5), 1_035);
        assert_eq!(held_for(0, 100.0, 1.0), 0);
        assert_eq!(held_for(100, 0.0, 30.0), 115);
    }

    #[test]
    fn answer_preference_matches_only_a_unique_displayed_label() {
        let answers: [&[u8]; 3] = [b"Keep the old plan", b"Carry letters", b"Carry grain"];
        assert_eq!(find_answer(answers.into_iter(), "letters"), Some(2));
        assert_eq!(find_answer(answers.into_iter(), "carry"), None);
        assert_eq!(find_answer(answers.into_iter(), "charter"), None);
    }
}
