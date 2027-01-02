//! Watching a game that is played by its orders and not by hand (#653): the window plays
//! them forward from the first one, says what is done and why, and goes to what is built.
//! One can pause, go slower and faster, take the view by hand and give it back, and look at
//! everything; nothing gives an order. The pair is only read.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use client_core::view::CELL_WORLD_UNITS;
use engine::session::{SessionOrder, TimedOrder};
use engine::track::{distance, WorldPoint};
use rt3_kit::profile::Profile;
use rt3ctl::diary::{self, About, Diary, Entry};
use rt3ctl::goal::shorter;
use rt3ctl::session_cmd::{seed_of, Recording};
use rt3ctl::share::{self, Shared, Unpacked};

use rt3ctl::whose::{self, Hands};

use crate::chrome::{Chrome, ChromeState, Control, Viewing, Watching};
use crate::clock::{SessionClock, Speed};
use crate::film::{stage, taken_back};
use crate::launch::{run_of, Play};
use crate::live::Feed;
use crate::log;
use crate::shots::{self, Eye, Flight, Kind, Scene, Shot};
use crate::skin::Skin;
use crate::store::Drawn;
use crate::{edition, window, HostKey, Poll, SessionHost};

/// How long a day stands while what was done on it is looked at, about, and how much faster
/// than usual a thing is looked at for that.
const DAY_MS: f64 = 8_000.0;
const HASTE: f64 = 0.6;
/// How long a tick lasts at normal speed, in milliseconds: a month takes two seconds.
pub const TICK_MS: u64 = 64;
/// How long the map is seen before the first order.
const OPENING_MS: u64 = 2_000;
/// How long a place is looked at, and how long a letter of what is said takes to read.
const SEE_MS: f64 = 2_500.0;
const LETTER_MS: f64 = 40.0;
/// How long the view goes along a line: at least, for each width of the view, and at most.
const LINE_MS: [f64; 3] = [2_500.0, 1_800.0, 6_500.0];
/// How long lesser words stay before others take their place.
const READ_MS: u64 = 1_500;
/// A ride beside a train once it moves, and with its loading; a tick on it, and while it loads;
/// and how long nothing is built before the view rides beside one again.
const RIDE_MS: u64 = 4_000;
const RIDE_MOST_MS: u64 = 9_000;
/// How long it waits for one that has not moved yet.
const LEAVES_MS: u64 = 4_500;
const RIDE_TICK_MS: u64 = 200;
const LOAD_TICK_MS: u64 = 64;
const BETWEEN_RIDES_MS: u64 = 3_000;
/// How long after one ride a fast film has the next: it goes along with no train otherwise.
const FILM_RIDES_MS: u64 = 16_000;
/// How long the view goes along with a train where nothing is built, and how long it waits
/// for one that stands.
const ALONG_MS: u64 = 14_000;
const STANDS_MS: u64 = 2_500;
/// The ticks of a picture while the watcher goes on to the next thing, or to the next year.
const HURRY_TICKS: u64 = 60;
/// How often the view looks at what stands before a train that it rides beside, how far on the
/// most, and how fast it turns for that, in degrees a second.
const AHEAD_MS: u64 = 1_000;
const AHEAD_MOST: f64 = 400.0;
const LEAN_A_SECOND: f64 = 24.0;
/// How long the last view of the railway takes, before its sheet.
const FINALE_MS: u64 = 3_500;
/// How often a reason that says no number is told.
const REASONS: usize = 2;
/// How much faster the game goes while there is no train to see and nothing is done.
const NOTHING: u64 = 4;
/// How long words stay when nothing else is said.
const WORDS_MS: u64 = 6_000;
/// How much of its way to a train the view makes in a thirtieth of a second.
const EASE: f64 = 0.2;
/// The most ticks one picture makes up for: a slow machine shows the game slower.
const MOST_TICKS: u64 = 32;

const SPEEDS: [Speed; 5] = [
    Speed::VerySlow,
    Speed::Slow,
    Speed::Normal,
    Speed::Fast,
    Speed::VeryFast,
];

const PACES: [&str; 5] = [
    "very slowly",
    "slowly",
    "at normal speed",
    "fast",
    "very fast",
];

/// How many things of one day are shown at a speed, how much of their time they get, and how
/// long after one the next may come: a line or a merger, and a lesser thing.
fn patience(speed: Speed) -> (usize, f64, [u64; 2]) {
    match speed {
        Speed::VerySlow | Speed::Slow | Speed::Normal => (3, 1.0, [0, 0]),
        Speed::Fast => (2, 0.7, [0, 4_000]),
        Speed::VeryFast => (1, 0.6, [6_000, 20_000]),
    }
}

/// Where the watcher goes on to at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hurry {
    /// The next thing that is worth a look.
    Next,
    /// A month of the game.
    Until(u32),
}

/// Where a train was that the view rides beside, when, and how the view is to lean for it.
#[derive(Debug, Clone, Copy)]
struct Ahead {
    time: u64,
    at: WorldPoint,
    to: [f64; 2],
}

/// A shot that is shown.
#[derive(Debug)]
struct Showing {
    shot: Shot,
    began: u64,
    flight: Flight,
    /// How long it stays after the flight, but a ride, which stays for its train.
    stays: u64,
    /// Whether its words are said, which they are as the view comes to it.
    told: bool,
    /// How much of its time it gets.
    pace: f64,
    /// When the last tick of a ride was, the train it is beside, when that began to move, and
    /// when it moved last.
    ticked: u64,
    train: Option<usize>,
    moved: Option<u64>,
    moving: u64,
    /// Nothing was done: the game goes on at its own speed.
    quiet: bool,
}

impl Showing {
    /// Time on the flight, and after it.
    fn time(&self, now: u64) -> (u64, u64) {
        let past = ((now - self.began) as f64 / self.pace) as u64;
        (
            past.min(self.flight.ms),
            past.saturating_sub(self.flight.ms),
        )
    }
}

/// A game that is watched: its orders, and how far it is shown.
#[derive(Debug)]
pub struct Watch {
    /// Who plays, as the window names it.
    name: String,
    /// It is the bot that plays, now: that is said whenever there is nothing else to say.
    bot: bool,
    /// The bot, while it still plays.
    feed: Option<Feed>,
    /// What it wrote, and the game it is kept beside.
    written: Diary,
    kept: Option<PathBuf>,
    /// The files of a shared game, while it is shown.
    _files: Option<Unpacked>,
    /// The recording that is shown, its checkpoint and its log.
    shown: Option<[PathBuf; 2]>,
    /// A person's game that the bot goes on with, and whether what is shown now is of a
    /// person, of whose orders no diary tells.
    handed: bool,
    by_a_person: bool,
    /// Who gave each order.
    hands: Hands,
    /// The watcher wants to play it now.
    wants_it: bool,
    /// And the bot is to stay beside them.
    together: bool,
    orders: Vec<TimedOrder>,
    /// The orders that were tries, and what took them back: nothing is said of them.
    tries: BTreeSet<usize>,
    diary: Vec<Entry>,
    /// The tick up to which the orders are known, and the game's state there if it ends
    /// with it.
    known: u64,
    end: Option<[u8; 32]>,
    /// The next order, and the next entry of the diary.
    next: usize,
    told: usize,
    /// The time of the poll before, once there was one.
    last: Option<u64>,
    /// The time it was not paused, in milliseconds; all that is shown goes by it.
    time: u64,
    /// How far the trains are between two ticks.
    between: f64,
    line: String,
    said: Option<u64>,
    /// What is shown now, what is shown after it, and when the last was over.
    showing: Option<Showing>,
    then: VecDeque<Shot>,
    /// What else was done, to be said when all that is shown has been seen.
    afterwards: Option<String>,
    shown_last: u64,
    /// The orders whose doings were told, while there are others still to be shown; and how
    /// many there were before the day that is played now.
    told_to: usize,
    before: usize,
    /// The day on which things are looked at, and when that began.
    stood: Option<(u64, u64)>,
    /// How many of a kind were shown, and when the last was.
    seen: BTreeMap<Kind, (usize, u64)>,
    hurry: Option<Hurry>,
    /// What was asked for that was reached once, from when that was first looked at.
    reached: Option<BTreeSet<usize>>,
    /// The words of the last answer to a question of the map.
    answer: Option<String>,
    /// How often each reason was told.
    reasons: BTreeMap<String, usize>,
    /// How many of a kind there were in all.
    done: BTreeMap<Kind, usize>,
    /// When the game was over.
    ended: Option<u64>,
    /// How many lines were shown, and the train that was ridden beside last.
    lines: usize,
    ridden: Option<usize>,
    /// What was seen last of the way before the train that is ridden beside.
    ahead: Option<Ahead>,
    /// Where the view is, unless the player has it in hand, and a flight that nothing is
    /// shown on.
    eye: Eye,
    away: Option<(Flight, u64)>,
    by_hand: bool,
    /// Nobody sits at it.
    film: bool,
    over: bool,
    failure: Option<String>,
}

/// Opens a kept game to be watched from its first order.
pub fn open(
    checkpoint: PathBuf,
    log: PathBuf,
    path: Option<PathBuf>,
    skin: Rc<Skin>,
    play: Play,
) -> Result<(Chrome, SessionHost, Watch), String> {
    let diary = diary::beside(&checkpoint);
    let hands = whose::hands(&checkpoint);
    let shown = Some([checkpoint.clone(), log.clone()]);
    let kept = Recording::begin(checkpoint, log, path, run_of(play.profile))
        .map_err(|refusal| refusal.to_string())?;
    let (chrome, host, watch) = begin(kept, (diary, hands), skin, play)?;
    Ok((chrome, host, Watch { shown, ..watch }))
}

/// A recording that was read, before its first order.
pub(crate) fn begin(
    kept: Recording,
    (diary, hands): (Vec<Entry>, Hands),
    skin: Rc<Skin>,
    play: Play,
) -> Result<(Chrome, SessionHost, Watch), String> {
    let drawn = Drawn {
        track: kept.track,
        stations: kept.stations,
        root: kept.root.filter(|_| !play.boxes),
    };
    let size = (play.width, play.height);
    let (chrome, mut host) = stage(kept.start, drawn, skin, size, play.projection)?;
    let watch = Watch {
        name: "A kept game".to_string(),
        hands: hands.clone(),
        by_a_person: diary.is_empty() || of_a_person(&diary),
        tries: taken_back(&kept.orders),
        orders: kept.orders,
        diary,
        known: kept.end,
        end: Some(kept.digest),
        ..Watch::from(&mut host)
    };
    host.tell_hands(hands);
    Ok((chrome, host, watch))
}

/// The same of a shared file, of a recording's folder or of a kept game by its `.json`, with
/// what stands against it in plain words.
pub fn open_any(
    game: &Path,
    path: Option<PathBuf>,
    skin: Rc<Skin>,
    play: Play,
) -> Result<(Chrome, SessionHost, Watch), String> {
    let shared = game
        .extension()
        .is_some_and(|ending| ending == share::ENDING);
    // A shared file has the name of its map, in one word.
    let name = game.file_stem().filter(|_| shared);
    let name = name.map(|name| name.to_string_lossy().replace('_', " "));
    let files = match shared {
        true => Some(Shared::open(game)?.unpack(&std::env::temp_dir())?),
        false => None,
    };
    let (checkpoint, log) = match &files {
        Some(files) => (files.checkpoint.clone(), files.log.clone()),
        None => share::pair_of(game),
    };
    let opened = open(checkpoint, log, path, skin, play);
    let (chrome, host, watch) = opened.map_err(|refusal| why_not(&refusal))?;
    Ok((
        chrome,
        host,
        Watch {
            _files: files,
            name: name.unwrap_or(watch.name),
            ..watch
        },
    ))
}

/// Why a game cannot be watched here, for one who may have it from somebody else.
fn why_not(refusal: &str) -> String {
    let kept_as = Profile::ALL
        .into_iter()
        .rev()
        .find(|profile| refusal.contains(&format!("kept as {profile},")))
        .or(refusal
            .contains("kept without a profile")
            .then_some(Profile::Vanilla105));
    let words = match kept_as {
        Some(profile) => format!(
            "This game was played with {}. Watch it with --profile {}.",
            edition::name(profile),
            profile.id()
        ),
        None if refusal.starts_with("ProfileMismatch") || refusal.starts_with("MapMismatch") => {
            "Your installation has other maps or tables than the one this game was played with. \
             It can only be watched with the same."
                .to_string()
        }
        None if refusal.starts_with("InstallMissing") => {
            "Your installation does not have this game's map, or was not found: name its folder \
             with --path."
                .to_string()
        }
        None if refusal.starts_with("CheckpointVersion") => {
            "This game was played with another version of rt3engine.".to_string()
        }
        None => return refusal.to_string(),
    };
    format!("{words} ({refusal})")
}

/// Lets the bot play a new game that was just made and is open in the window, which keeps it
/// as it goes on. `checkpoint` is the game's own.
pub(crate) fn live(host: &mut SessionHost, map: &str, seed: u64, checkpoint: PathBuf) -> Watch {
    Watch {
        name: format!("The bot plays, game {seed}"),
        bot: true,
        line: "The bot plays this game, and you watch.".to_string(),
        feed: Some(Feed::of(host.session().clone(), map, seed)),
        kept: Some(checkpoint),
        ..Watch::from(host)
    }
}

/// The same of a game that a person has begun, from where it stands, as they see it.
/// `written` is what was written of it before.
pub(crate) fn go_on(host: &mut SessionHost, checkpoint: PathBuf, mut written: Diary) -> Watch {
    host.stop_following();
    let eye = Eye {
        at: host.middle(),
        zoom: host.zoom(),
        lean: host.lean(),
    };
    host.leave_out(Vec::new(), None);
    let session = host.session().clone();
    let map = session
        .world()
        .map_name
        .trim_end_matches(".gmp")
        .to_string();
    let seed = seed_of(&checkpoint).unwrap_or(0);
    written.hand(&session, diary::BOT_PLAYS);
    if let Some(entry) = written.entries().last() {
        host.explain(entry);
    }
    let orders = session.orders().to_vec();
    let given = orders.len();
    Watch {
        name: "The bot plays your game".to_string(),
        bot: true,
        handed: true,
        line: "The bot plays on from here, and you watch.".to_string(),
        known: session.tick(),
        tries: taken_back(&orders),
        orders,
        next: given,
        told_to: given,
        before: given,
        feed: Some(Feed::of(session, &map, seed)),
        kept: Some(checkpoint),
        written,
        // It is no new game to look round in.
        time: OPENING_MS,
        ..Watch::seen_from(eye, host)
    }
}

impl Watch {
    /// Nothing is played yet, and the view shows what is around it from afar.
    fn from(host: &mut SessionHost) -> Watch {
        let (at, zoom) = (host.view().centre(), shots::FAR);
        host.look_from(at, zoom);
        let lean = [0.0; 2];
        Watch::seen_from(Eye { at, zoom, lean }, host)
    }

    /// The same with the view left as it is, which is from there.
    fn seen_from(eye: Eye, host: &mut SessionHost) -> Watch {
        host.set_watched(true);
        Watch {
            name: String::new(),
            bot: false,
            handed: false,
            by_a_person: false,
            hands: Hands::default(),
            feed: None,
            written: Diary::default(),
            kept: None,
            _files: None,
            shown: None,
            wants_it: false,
            together: false,
            orders: Vec::new(),
            tries: BTreeSet::new(),
            diary: Vec::new(),
            known: 0,
            end: None,
            next: 0,
            told: 0,
            last: None,
            time: 0,
            between: 1.0,
            line: "The game begins.".to_string(),
            said: None,
            showing: None,
            then: VecDeque::new(),
            afterwards: None,
            shown_last: 0,
            told_to: 0,
            before: 0,
            stood: None,
            seen: BTreeMap::new(),
            hurry: None,
            reached: None,
            answer: None,
            reasons: BTreeMap::new(),
            done: BTreeMap::new(),
            ended: None,
            lines: 0,
            ridden: None,
            ahead: None,
            eye,
            away: None,
            by_hand: false,
            film: false,
            over: false,
            failure: None,
        }
    }
}

/// One poll of a window that watches, as [`window::poll`] is one of a window that plays.
/// `pause` is whether the pause key was pressed.
pub fn poll(
    chrome: &mut Chrome,
    host: &mut SessionHost,
    clock: &mut SessionClock,
    watch: &mut Watch,
    poll: &Poll,
    pause: bool,
) -> ChromeState {
    let routed = chrome.route(poll);
    let looks = host.looks();
    let mut world = routed.world;
    world.keys.retain(|key| {
        !matches!(
            key,
            HostKey::Undo | HostKey::Tool(_) | HostKey::RouteObjective | HostKey::TurnStation(_)
        )
    });
    host.poll(&world);
    if pause && !chrome.menu_open() {
        clock.toggle(poll.t_ms);
    }
    let mut given_back = false;
    for control in routed.clicks {
        match control {
            Control::Watch(Viewing::Pause) => clock.toggle(poll.t_ms),
            Control::Watch(Viewing::Slower) => change(clock, -1, poll.t_ms),
            Control::Watch(Viewing::Faster) => change(clock, 1, poll.t_ms),
            Control::Watch(Viewing::Along) => given_back = true,
            Control::Watch(to @ (Viewing::Next | Viewing::Year)) => {
                given_back |= watch.by_hand && to == Viewing::Next;
                watch.hurry_to(match to {
                    Viewing::Year => Hurry::Until((host.session().month() / 12 + 1) * 12),
                    _ => Hurry::Next,
                });
                clock.run(clock.speed(), poll.t_ms);
            }
            Control::Watch(Viewing::TakeOver) => watch.wants_it = true,
            Control::Watch(Viewing::Together) => {
                (watch.wants_it, watch.together) = (true, true);
            }
            _ if only_looks(control) => control.apply(host, clock, chrome, poll.t_ms),
            _ => chrome.announce("You are watching: nothing can be ordered", poll.t_ms),
        }
    }
    if let Some(point) = routed.overview {
        chrome.navigate(point, host);
    }
    // Whoever moves the view has it, until it is given back.
    if given_back {
        host.stop_following();
        watch.take_back_the_view(host);
    } else if host.looks() != looks || host.is_moving() || host.following() {
        watch.by_hand = true;
        (watch.showing, watch.away) = (None, None);
        watch.then.clear();
        host.drop_lens();
        host.leave_out(Vec::new(), None);
    }
    chrome.tick(poll.t_ms);
    watch.listen();
    watch.go_on(host, clock, poll.t_ms);
    if watch.by_hand {
        host.follow();
    }
    chrome.pass_news(host.news(chrome.wants_status()), poll.t_ms);
    let pace = match (watch.over, clock.paused()) {
        (true, _) => "it is over",
        (_, true) => "paused",
        _ if watch.waits(host) => "it thinks about its next move",
        _ => {
            PACES[SPEEDS
                .iter()
                .position(|one| *one == clock.speed())
                .unwrap_or(2)]
        }
    };
    chrome.set_watching(Some(Watching {
        line: watch.words(),
        paused: clock.paused(),
        speed: clock.speed(),
        by_hand: watch.by_hand,
        film: watch.film,
    }));
    host.read_log();
    let mut state = window::tell(chrome, host, clock);
    chrome.set_log_up_to(host.log(), watch.told_orders(), poll.t_ms);
    // One who watches is told money in one form, and in few letters.
    for (step, _) in &mut state.steps {
        *step = shorter(step);
    }
    state.objective = state.objective.map(|words| shorter(&words));
    if watch.over && watch.failure.is_none() {
        // The railway is seen whole before the sheet with what it came to.
        if !watch.has_ended() {
            chrome.set_outcome(None, None);
        } else if let Some(words) = &state.outcome {
            let words = format!("{}\n{}", shorter(words), watch.came_to(host));
            chrome.set_outcome(state.outcome_title.as_deref(), Some(&words));
        }
    }
    // The world has the room that is there now.
    chrome.lay_out();
    let room = chrome.viewport();
    host.resize(room.w as u32, room.h as u32);
    host.set_captions(chrome.captions());
    // What to do next is not for one who watches.
    state.guide.next = match watch.film {
        true => watch.name.clone(),
        false => format!("{}: {pace}", watch.name),
    };
    state.message = None;
    state
}

/// The next speed, slower or faster, and the clock runs.
fn change(clock: &mut SessionClock, by: isize, now_ms: u64) {
    let at = SPEEDS.iter().position(|speed| *speed == clock.speed());
    let next = at.and_then(|at| SPEEDS.get(at.checked_add_signed(by)?));
    clock.run(next.copied().unwrap_or(clock.speed()), now_ms);
}

/// Whether a control only shows something. What is not named here gives an order, or
/// prepares one.
fn only_looks(control: Control) -> bool {
    matches!(
        control,
        Control::Tool(client_core::Tool::Select)
            | Control::Clock { .. }
            | Control::Fold(_)
            | Control::Speed(_)
            | Control::View(_)
            | Control::Camera(_)
            | Control::File
            | Control::CloseFile
            | Control::Quit
            | Control::Briefing
            | Control::Settings
            | Control::Resign
            | Control::Start
            | Control::Focus(_)
            | Control::FindNext
            | Control::FindGoal(_)
            | Control::Continue
            | Control::FocusTrain
            | Control::Follow
            | Control::Map(_)
            | Control::List(_)
            | Control::MapCargo(_)
            | Control::Overlook(_)
            | Control::Station(_)
            | Control::Train(_)
            | Control::AllTrains
            | Control::SortTrains(_)
            | Control::SortBy(_)
            | Control::SortValue(_)
            | Control::ShowTrains
            | Control::EveryTrain
            | Control::Works(_)
            | Control::OwnWorks(_)
            | Control::SortRows(_)
            | Control::TurnTrain(_)
            | Control::LeaveDeal
            | Control::Ledger
            | Control::LeaveCargo
            | Control::CargoScroll(_)
            | Control::TurnLedger(_)
            | Control::SortLedger(_)
            | Control::LedgerRow(_)
            | Control::TableScroll(_)
            | Control::Firm(_)
            | Control::FindCompany(_)
            | Control::Bank(_)
            | Control::TurnTo(_)
            | Control::CloseBank
            | Control::BankScroll(_)
            | Control::ShareCurve(_)
            | Control::Log
            | Control::Panels
            | Control::Menu(_)
            | Control::LogTopic(_)
            | Control::LogRow(_)
            | Control::LogScroll(_)
            | Control::News
            | Control::NewsRow(_)
            | Control::NewsStatus
            | Control::Lasting
            | Control::NewsScroll(_)
            | Control::Issue(_)
            | Control::CloseNews
            | Control::Expand(_)
            | Control::Scroll(_)
            | Control::Closed(_)
            | Control::Only(_)
    )
}

impl Watch {
    /// The same under the name that the bar has for it.
    pub(crate) fn named(self, name: String) -> Watch {
        Watch { name, ..self }
    }

    /// Whether the game has come to its end.
    pub fn over(&self) -> bool {
        self.over
    }

    /// Why it cannot be shown further, or does not end as it was kept.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Whether nothing is shown just now, nor to be shown next.
    pub(crate) fn rests(&self) -> bool {
        self.showing.is_none() && self.then.is_empty()
    }

    /// The same without a watcher and what is there for one.
    pub(crate) fn for_film(self) -> Watch {
        Watch { film: true, ..self }
    }

    /// Whether the player has the view in hand.
    pub fn by_hand(&self) -> bool {
        self.by_hand
    }

    /// Hears what the bot did since.
    fn listen(&mut self) {
        let Some(feed) = &self.feed else {
            return;
        };
        match feed.take() {
            Err(why) => (self.failure, self.feed) = (Some(why), None),
            Ok(all) => {
                for told in all {
                    self.orders.extend(told.orders);
                    self.diary.extend(told.diary.entries());
                    self.written.append(told.diary);
                    self.known = told.known;
                    self.end = told.end;
                    self.tries = taken_back(&self.orders);
                }
                if self.end.is_some() {
                    self.feed = None;
                }
            }
        }
    }

    /// Waits until the bot has played its game to the end.
    pub(crate) fn hear_it_out(&mut self) -> Result<(), String> {
        while self.feed.is_some() {
            self.listen();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        self.failure.clone().map_or(Ok(()), Err)
    }

    /// Whether the window has come up to the bot.
    fn waits(&self, host: &SessionHost) -> bool {
        self.feed.is_some() && self.next == self.orders.len() && host.session().tick() >= self.known
    }

    /// Whether the bot is to play on beside who takes the game over.
    pub fn stays_beside(&self) -> bool {
        self.together
    }

    /// Whether the watcher asked to take the game over, once.
    pub fn asks_for_it(&mut self) -> bool {
        std::mem::take(&mut self.wants_it)
    }

    /// The recording that is shown, for a game of its own from there.
    pub(crate) fn recording(&self) -> Option<&[PathBuf; 2]> {
        self.shown.as_ref()
    }

    /// Writes down that the watcher plays from here.
    pub(crate) fn hand_back(&mut self, host: &SessionHost) {
        self.written.hand(host.session(), diary::YOU_PLAY);
        if let Some(entry) = self.written.entries().last() {
            host.explain(entry);
        }
    }

    /// Keeps a game of the bot's as far as it was shown, with what the bot wrote of it. A
    /// recording is left as it is.
    pub fn keep(&mut self, host: &mut SessionHost) -> Result<(), String> {
        let Some(checkpoint) = &self.kept else {
            return Ok(());
        };
        host.save()?;
        let diary = self.written.save(checkpoint, host.orders().len());
        diary.map_err(|error| format!("the bot's notes: {error}"))
    }

    fn words(&mut self) -> String {
        let still = self.showing.as_ref().is_some_and(|showing| !showing.quiet);
        let stay = still || self.over;
        let old = |said| !stay && self.time > said + WORDS_MS;
        if self.said.is_some_and(old) {
            self.line.clear();
        }
        // Months can go by in which it only saves: nobody has to ask then who plays.
        let idle = self.line.is_empty() && self.bot && !self.over && !self.film;
        let line = match idle {
            true => "The bot plays. Nothing to build now: Next goes to its next move.",
            false => &self.line,
        };
        self.failure.clone().unwrap_or_else(|| line.to_string())
    }

    /// Tells the picture what is not laid yet for who looks: a line grows as the view goes
    /// along it, and those that are shown after it are not there. And from near it names the
    /// train that is ridden beside alone.
    fn show_near(&self, host: &mut SessionHost) {
        let way = |shot: &Shot| match &shot.scene {
            Scene::Along(way) => Some(way.clone()),
            _ => None,
        };
        let mut unlaid: Vec<Vec<WorldPoint>> = self.then.iter().filter_map(way).collect();
        let mut near = None;
        if let Some(showing) = &self.showing {
            let there = showing.time(self.time).1;
            if let Scene::Along(way) = &showing.shot.scene {
                let share = shots::gently(there as f64 / showing.stays.max(1) as f64);
                unlaid.extend(shots::rest(way, share));
            }
            near = Some(showing.train);
        }
        host.leave_out(unlaid, near.filter(|_| self.eye.zoom >= shots::NEAR - 1.0));
    }

    /// The view goes along again, from where the player left it.
    fn take_back_the_view(&mut self, host: &mut SessionHost) {
        if !self.by_hand {
            return;
        }
        let to = Eye {
            zoom: shots::AROUND,
            lean: [0.0; 2],
            ..self.eye
        };
        self.by_hand = false;
        self.eye = Eye {
            at: host.middle(),
            zoom: host.zoom(),
            lean: host.lean(),
        };
        self.away = Some((Flight::new(self.eye, to, host.wide()), self.time));
    }

    /// Lets the game go on to `now`, and the view after it.
    fn go_on(&mut self, host: &mut SessionHost, clock: &mut SessionClock, now: u64) {
        let past = now - self.last.replace(now).unwrap_or(now).min(now);
        let due = clock.due(now).min(MOST_TICKS);
        if self.over || self.failure.is_some() {
            self.time += past;
            host.leave_out(Vec::new(), None);
            self.between = 1.0;
        } else if !clock.paused() {
            self.time += past;
            if self.time >= OPENING_MS {
                self.play(host, clock, due, now);
            }
        }
        host.set_between(self.between);
        if !self.by_hand {
            self.look(host, past);
        }
    }

    fn play(&mut self, host: &mut SessionHost, clock: &SessionClock, due: u64, now: u64) {
        let speed = clock.speed();
        if self.hurry.is_some() {
            self.between = 1.0;
            self.go(host, HURRY_TICKS, speed);
            let there = match self.hurry {
                Some(Hurry::Until(month)) => host.session().month() >= month,
                _ => !self.then.is_empty(),
            };
            if there {
                if let (Some(Hurry::Until(_)), Some(date)) = (self.hurry, host.session().date()) {
                    (self.line, self.said) = (format!("{date}."), Some(self.time));
                }
                self.hurry = None;
            }
            return;
        }
        if self.showing.is_none() {
            self.show_next(host, speed);
        }
        let time = self.time;
        let due = match &mut self.showing {
            None => {
                self.between = clock.between(now);
                let trains = host.session().trains();
                let nothing = trains.is_empty() && !self.by_hand && self.away.is_none();
                due * if nothing { NOTHING } else { 1 }
            }
            Some(showing) => {
                self.between = 1.0;
                let (on_the_way, there) = showing.time(time);
                if !showing.told && 4 * on_the_way >= 3 * showing.flight.ms {
                    showing.told = true;
                    if !showing.quiet {
                        self.told_to = self.told_to.max(showing.shot.after);
                        let words = showing.shot.words.clone();
                        self.line = with_reason(&mut self.reasons, words);
                        self.said = Some(time);
                    }
                }
                let (trains, from) = match &showing.shot.scene {
                    Scene::Beside(trains, from) => (trains, *from),
                    // The game waits while something is looked at.
                    _ if there < showing.stays => return,
                    _ => return self.shown(host),
                };
                let flies = on_the_way < showing.flight.ms;
                if flies && !showing.quiet {
                    showing.ticked = time;
                    return;
                }
                if showing.train.is_none() {
                    // The first that leaves, and not one that began elsewhere.
                    let near = |at: WorldPoint| distance(at, from) < 6.0 * CELL_WORLD_UNITS;
                    let leaves =
                        |id: usize| moves(host, id) && host.place_of_train(id).is_some_and(near);
                    if let Some((id, words)) = trains.iter().find(|(id, _)| leaves(*id)) {
                        (showing.train, showing.moved) = (Some(*id), Some(time));
                        self.ridden = Some(*id);
                        (self.line, self.said) = (words.clone(), Some(time));
                    }
                }
                let moving = showing.train.is_some_and(|id| moves(host, id));
                if moving || flies {
                    showing.moving = time;
                }
                let over = if showing.quiet {
                    there > ALONG_MS || time > showing.moving + STANDS_MS || !self.then.is_empty()
                } else {
                    let enough = showing.moved.is_some_and(|from| time > from + RIDE_MS);
                    let stays = showing.train.is_none() && there > LEAVES_MS;
                    enough || stays || there > RIDE_MOST_MS
                };
                if over {
                    return self.shown(host);
                }
                let tick = match moving {
                    _ if showing.quiet => {
                        self.between = clock.between(now);
                        return self.go(host, due, speed);
                    }
                    true => RIDE_TICK_MS,
                    false => LOAD_TICK_MS,
                };
                let due = (time - showing.ticked) / tick;
                showing.ticked += due * tick;
                self.between = (time - showing.ticked) as f64 / tick as f64;
                due
            }
        };
        self.go(host, due, speed);
    }

    fn go(&mut self, host: &mut SessionHost, ticks: u64, speed: Speed) {
        if let Err(why) = self.advance(host, ticks, speed) {
            self.failure = Some(why);
        }
    }

    /// Steps the game by so many ticks, with the orders that fall in them. It stops where
    /// something is to be seen.
    fn advance(&mut self, host: &mut SessionHost, ticks: u64, speed: Speed) -> Result<(), String> {
        let last = (host.session().tick() + ticks).min(self.known);
        loop {
            let tick = host.session().tick();
            let next = |watch: &Watch| watch.orders.get(watch.next).map(|one| one.at_tick);
            if next(self).is_some_and(|at| at <= tick) {
                let mut day = Vec::new();
                self.before = self.next;
                while next(self).is_some_and(|at| at <= tick) {
                    self.carry_out(host, &mut day)?;
                }
                self.reach(host, &mut day);
                self.tell(day, speed, host);
                // A train that is ridden beside goes on; what was done meanwhile is shown after.
                let rides = self.showing.as_ref().is_some_and(|showing| !showing.quiet);
                if !self.then.is_empty() && !rides {
                    break;
                }
            }
            if tick >= last {
                break;
            }
            // The map's news stops the clock at each; whoever played has read it.
            let month = host.session().month();
            host.advance(next(self).unwrap_or(last).min(last) - tick);
            if host.session().month() != month {
                // What was hauled can reach a goal on any day.
                let mut day = Vec::new();
                self.before = self.next;
                self.reach(host, &mut day);
                if !day.is_empty() {
                    self.tell(day, speed, host);
                    let rides = self.showing.as_ref().is_some_and(|showing| !showing.quiet);
                    if !self.then.is_empty() && !rides {
                        break;
                    }
                }
            }
            if host.session().tick() == tick {
                return Err("The game stops here: it cannot be shown further.".to_string());
            }
        }
        let shown = host.session().tick() >= self.known && self.next == self.orders.len();
        if let Some(digest) = self.end.filter(|_| shown && !self.over) {
            self.over = true;
            self.ended = Some(self.time);
            (self.showing, self.hurry) = (None, None);
            self.then.clear();
            let to = whole(host);
            self.away = Some((Flight::new(self.eye, to, host.wide()), self.time));
            self.line = format!("The game is over: {}.", host.session().outcome().describe());
            if host.session().state_digest() != digest {
                let words = "The game ends here, but not as it was kept: it was played by other \
                             rules.";
                return Err(words.to_string());
            }
        }
        Ok(())
    }

    /// Carries out the next order.
    fn carry_out(&mut self, host: &mut SessionHost, day: &mut Vec<Shot>) -> Result<(), String> {
        let Some(one) = self.orders.get(self.next) else {
            return Ok(());
        };
        let order = one.order.clone();
        if let SessionOrder::AnswerChoice { answer, .. } = &order {
            self.answer = crate::news::answer(host.session(), *answer);
        }
        host.show_order(order.clone())?;
        host.read_log();
        let shown = !self.tries.contains(&self.next);
        self.next += 1;
        if shown {
            let words = shots::add(day, &order, host.session(), self.next);
            if let Some(words) = words.filter(|_| self.by_a_person) {
                self.say(self.with_whose(words, self.next), false);
            }
        }
        Ok(())
    }

    /// Says what was done on a day, and chooses what is shown of it.
    fn tell(&mut self, mut day: Vec<Shot>, speed: Speed, host: &SessionHost) {
        let mut taken = BTreeSet::new();
        let mut others: Vec<(String, bool)> = Vec::new();
        while let Some(entry) = self.diary.get(self.told) {
            if entry.after > self.next {
                break;
            }
            let kind = match entry.about {
                Some(About::Line) => Some(Kind::Line),
                Some(About::Industry) => Some(Kind::Industry),
                // Another train on a line that is there.
                None => entry.ends.as_ref().map(|_| Kind::Train),
            };
            // What the player wrote of a line says more: what it costs, and why.
            let mut of = day.iter_mut().enumerate();
            let of = of.find(|(index, shot)| {
                Some(shot.kind) == kind && shot.after <= entry.after && !taken.contains(index)
            });
            let (mut words, weighty) = (entry.words.clone(), entry.weighty);
            if words.starts_with(diary::ANSWERS) {
                if let Some(answer) = self.answer.take() {
                    words = format!("{}: {answer}.", diary::ANSWERS);
                }
            }
            let next = entry.next;
            host.explain(entry);
            self.told += 1;
            if let Some(bot) = entry.hands_to_the_bot() {
                self.by_a_person = !bot;
                others.push((words, true));
                continue;
            }
            if let Some((index, shot)) = of {
                if matches!(shot.kind, Kind::Line | Kind::Train) {
                    shot.words = words;
                } else if let Some(next) = next {
                    shot.weigh(next, host.session());
                }
                taken.insert(index);
            } else if kind != Some(Kind::Train) {
                // The log has the reason for a train that is not gone to.
                others.push((words, weighty));
            }
        }
        let (most, _, apart) = patience(speed);
        for shot in &day {
            *self.done.entry(shot.kind).or_default() += 1;
        }
        let day = shots::choose(day, usize::MAX);
        let (time, last) = (self.time, self.shown_last);
        let late = |after: u64| last == 0 || time >= last + after;
        let first = self.lines == 0;
        let next = self.hurry == Some(Hurry::Next);
        let skips = self.by_hand || matches!(self.hurry, Some(Hurry::Until(_)));
        let mut seen = self.seen.clone();
        // With no train to look at the view goes to all that is done.
        let no_trains = host.session().trains().is_empty();
        let rides = self.film && speed == Speed::Fast;
        let shown = |shot: &Shot| {
            // What was seen often is only named, but now and then.
            let (often, rests) = match shot.kind {
                Kind::Train if rides => (1, FILM_RIDES_MS),
                kind => shots::known(kind),
            };
            let (count, at) = seen.entry(shot.kind).or_default();
            let news = *count < often || time >= *at + rests || no_trains;
            let in_time = match shot.kind {
                Kind::Goal | Kind::Merger => true,
                Kind::Line => first || late(apart[0]),
                Kind::Train if rides => news,
                _ => news && late(apart[1]),
            };
            let shown = !skips && (in_time || next);
            if shown {
                (*count, *at) = (*count + 1, time);
            }
            shown
        };
        let (mut looked, day): (Vec<Shot>, Vec<Shot>) = day.into_iter().partition(shown);
        if !looked.is_empty() {
            // What is not gone to is said when all that is has been seen.
            let named = others.into_iter().find(|(_, weighty)| *weighty);
            self.afterwards = named.map(|(words, _)| words).or(self.afterwards.take());
            // A train is the least of a day, and what a film is of.
            let least = looked
                .iter()
                .skip(most)
                .find(|shot| shot.kind == Kind::Train);
            let train = least.filter(|_| rides).cloned();
            looked.truncate(most);
            looked.extend(train);
            for shot in &mut looked {
                if !matches!(shot.kind, Kind::Goal | Kind::Merger) {
                    shot.words = self.with_whose(std::mem::take(&mut shot.words), shot.after);
                }
            }
            if !self.waits_to_show() {
                self.told_to = self.before;
            }
            self.then.extend(looked);
            return;
        }
        if let Some(shot) = day.first() {
            if self.by_hand {
                self.eye.at = start_of(shot).unwrap_or(self.eye.at);
                others.insert(0, (shot.words.clone(), true));
            }
            // Large words over another place would seem to be about that: the corner and the
            // log tell of what is not gone to.
        }
        for (words, weighty) in others {
            self.say(words, weighty);
        }
    }

    /// Says what was done, unless it is a small thing and the last words are still read.
    fn say(&mut self, words: String, weighty: bool) {
        let since = |ms: u64| self.said.is_none_or(|said| self.time >= said + ms);
        // The words of what is looked at stay with it.
        let busy = self.showing.as_ref().is_some_and(|showing| !showing.quiet);
        if (weighty && since(READ_MS / 2) || since(READ_MS)) && !busy {
            self.line = self.with_reason(words);
            self.said = Some(self.time);
        }
    }

    /// What was done, with who did it where more than one played. `after` is how many orders
    /// there were then.
    fn with_whose(&self, words: String, after: usize) -> String {
        let whose = after.checked_sub(1).and_then(|order| self.hands.of(order));
        match whose {
            Some(whose) => {
                let end = if words.ends_with('.') { "" } else { "." };
                format!("{words}{end} {}", whose.words())
            }
            None => words,
        }
    }

    fn with_reason(&mut self, words: String) -> String {
        with_reason(&mut self.reasons, words)
    }

    /// Goes on at once to somewhere: what is shown just now is left.
    fn hurry_to(&mut self, to: Hurry) {
        if !self.over {
            (self.showing, self.away, self.hurry) = (None, None, Some(to));
            // Whoever is in a hurry does not wait for the opening either.
            self.time = self.time.max(OPENING_MS);
            // What was to be shown next is the next thing.
            self.stood = None;
            if to == Hurry::Next && !self.then.is_empty() {
                self.hurry = None;
            } else {
                self.then.clear();
            }
        }
    }

    /// Whether the last view of the railway was seen.
    fn has_ended(&self) -> bool {
        let waits = if self.by_hand { 0 } else { FINALE_MS };
        self.ended.is_none_or(|at| self.time >= at + waits)
    }

    /// What the railway came to, for the sheet at the end.
    fn came_to(&self, host: &SessionHost) -> String {
        let count = |kind: Kind| self.done.get(&kind).copied().unwrap_or(0);
        let some = |count: usize, one: &str| match count {
            1 => format!("1 {one}"),
            count => format!("{count} {one}s"),
        };
        let session = host.session();
        if self.handed {
            // What was built before was not counted here.
            let stations = some(session.built_stations().len(), "station");
            let trains = some(session.trains().len(), "train");
            return format!("The railway has {stations} and {trains}.");
        }
        let years = (session.month() / 12).max(1) as usize;
        format!(
            "In {}: {}, {}, {} at work and {} bought.",
            some(years, "year"),
            some(count(Kind::Line), "line"),
            some(session.built_stations().len(), "station"),
            some(session.trains().len(), "train"),
            match count(Kind::Industry) {
                1 => "1 industry".to_string(),
                count => format!("{count} industries"),
            },
        )
    }

    /// Adds to a day what was reached of what is asked for.
    fn reach(&mut self, host: &SessionHost, day: &mut Vec<Shot>) {
        let Some(goal) = host.goal() else {
            return;
        };
        // What is reached on one day is told at once.
        let all = log::reached(&goal, &mut self.reached);
        let mut steps: Vec<&str> = Vec::new();
        let mut rest = "";
        for words in &all {
            let (step, more) = words.split_once(". ").unwrap_or((words, ""));
            steps.push(step.strip_prefix("Reached: ").unwrap_or(step));
            rest = more;
        }
        if !steps.is_empty() {
            day.push(Shot {
                kind: Kind::Goal,
                after: self.next,
                words: format!("Reached: {}. {rest}", steps.join(", ")),
                scene: Scene::Here,
                bought: None,
            });
        }
    }

    /// Whether there is something to be shown that was not told yet.
    fn waits_to_show(&self) -> bool {
        let untold = |showing: &Showing| !showing.quiet && !showing.told;
        !self.then.is_empty() || self.showing.as_ref().is_some_and(untold)
    }

    /// The orders whose doings the corner can tell of: it waits for the view.
    fn told_orders(&self) -> usize {
        match self.waits_to_show() {
            true => self.told_to,
            false => usize::MAX,
        }
    }

    /// How much faster than usual something is looked at that takes `needs` milliseconds, so
    /// that a day does not stand for much longer than [`DAY_MS`]. `None` where there is no
    /// time left for it: the corner has it.
    fn haste(&mut self, needs: f64, kind: Kind, speed: Speed, tick: u64) -> Option<f64> {
        let began = match self.stood {
            Some((day, began)) if day == tick => began,
            _ => self.time,
        };
        self.stood = Some((tick, began));
        let slower = match speed {
            Speed::VerySlow => 3.0,
            Speed::Slow => 2.0,
            _ => 1.0,
        };
        let left = DAY_MS * slower - (self.time - began) as f64;
        let haste = (left / needs).min(1.0);
        let must = began == self.time || matches!(kind, Kind::Goal | Kind::Merger);
        (must || haste >= HASTE).then_some(haste.max(HASTE))
    }

    /// Goes to what is shown next. Where nothing was built for a while that is a train on its
    /// way; who goes fast wants to see the game and not a train.
    fn show_next(&mut self, host: &SessionHost, speed: Speed) {
        let (shot, quiet) = match self.then.pop_front() {
            Some(shot) => (shot, false),
            None => {
                let fast = matches!(speed, Speed::Fast | Speed::VeryFast);
                let quiet = self.time >= self.shown_last.max(OPENING_MS) + BETWEEN_RIDES_MS;
                if self.by_hand || fast || !quiet {
                    return;
                }
                let Some(shot) = self.train_on_its_way(host) else {
                    return;
                };
                (shot, true)
            }
        };
        let wide = host.wide();
        let zoom = match &shot.scene {
            Scene::Here => self.eye.zoom,
            Scene::Along(way) => shots::zoom_along(way, wide),
            Scene::Beside(..) if quiet => shots::NEAR,
            Scene::Place(_) | Scene::Beside(..) => shots::BESIDE,
        };
        let lean = match &shot.scene {
            Scene::Here => self.eye.lean,
            Scene::Place(at) | Scene::Beside(_, at) => host.clear_lean(*at, zoom),
            Scene::Along(_) => [0.0; 2],
        };
        let to = Eye {
            at: start_of(&shot).unwrap_or(self.eye.at),
            zoom,
            lean,
        };
        let flight = Flight::new(self.eye, to, wide);
        let [least, view, most] = LINE_MS;
        let see = match &shot.scene {
            Scene::Along(way) => {
                let views = shots::length(way) / CELL_WORLD_UNITS * zoom.exp2() / wide;
                (least + view * views).min(most)
            }
            _ => SEE_MS,
        };
        let read = shot.words.chars().count() as f64 * LETTER_MS - flight.ms as f64 / 4.0;
        let stays = see.max(read);
        let mut pace = patience(speed).1;
        // Beside a train the days go on.
        if !matches!(shot.scene, Scene::Beside(..)) {
            let needs = (flight.ms as f64 + stays) * pace;
            let tick = host.session().tick();
            match self.haste(needs, shot.kind, speed, tick) {
                Some(haste) => pace *= haste,
                None if self.then.is_empty() => return self.shown(host),
                None => return self.show_next(host, speed),
            }
        }
        self.lines += usize::from(shot.kind == Kind::Line);
        if !quiet {
            let (count, at) = self.seen.entry(shot.kind).or_default();
            (*count, *at) = (*count + 1, self.time);
        }
        if !quiet {
            self.line.clear();
        }
        self.away = None;
        self.showing = Some(Showing {
            shot,
            began: self.time,
            flight,
            told: false,
            stays: stays as u64,
            pace,
            ticked: self.time,
            train: None,
            moved: None,
            moving: self.time,
            quiet,
        });
    }

    /// The next train after the one that was ridden beside last.
    fn train_on_its_way(&self, host: &SessionHost) -> Option<Shot> {
        let trains = host.session().trains();
        let runs = |train: &usize| moves(host, *train);
        let all: Vec<usize> = trains.iter().map(|train| train.id).filter(runs).collect();
        let after = |train: &&usize| self.ridden.is_none_or(|last| **train > last);
        let train = *all.iter().find(after).or(all.first())?;
        let trains = vec![(train, String::new())];
        Some(Shot {
            kind: Kind::Train,
            after: self.next,
            words: String::new(),
            scene: Scene::Beside(trains, host.place_of_train(train)?),
            bought: None,
        })
    }

    /// The end of what is shown: the next thing follows, or the view draws back.
    fn shown(&mut self, host: &SessionHost) {
        let quiet = self.showing.take().is_some_and(|showing| showing.quiet);
        if !quiet {
            self.shown_last = self.time;
        }
        if self.then.is_empty() {
            if let Some(words) = self.afterwards.take() {
                self.say(words, true);
            }
            let to = Eye {
                zoom: shots::AROUND,
                lean: [0.0; 2],
                ..self.eye
            };
            self.away = Some((Flight::new(self.eye, to, host.wide()), self.time));
        }
    }

    /// How the view leans beside a train: it looks now and then at what the train comes to, and
    /// turns slowly to where the train is seen there.
    fn lean_beside(
        &self,
        host: &SessionHost,
        train: Option<WorldPoint>,
        past: u64,
    ) -> ([f64; 2], Option<Ahead>) {
        let (now, zoom) = (self.eye.lean, self.eye.zoom);
        let mut ahead = self.ahead;
        if let Some(at) = train {
            let last = ahead.filter(|last| self.time < last.time + 4 * AHEAD_MS);
            if last.is_none_or(|last| self.time >= last.time + AHEAD_MS) {
                // As far on as it came since, and not where it left one trip for another.
                let on = last.map_or([0.0; 2], |last| [at[0] - last.at[0], at[1] - last.at[1]]);
                let far = on[0].hypot(on[1]) > AHEAD_MOST;
                let on = if far { [0.0; 2] } else { on };
                let to = host.clear_lean_on([at[0] + on[0], at[1] + on[1]], zoom, now);
                let time = self.time;
                ahead = Some(Ahead { time, at, to });
            }
        }
        let to = ahead.map_or(now, |ahead| ahead.to);
        let most = LEAN_A_SECOND * past as f64 / 1_000.0;
        let lean = [0, 1].map(|axis| now[axis] + (to[axis] - now[axis]).clamp(-most, most));
        (lean, ahead)
    }

    /// Moves the view to where it is to be now.
    fn look(&mut self, host: &mut SessionHost, past: u64) {
        let eye = if let Some(showing) = &self.showing {
            let (on_the_way, there) = showing.time(self.time);
            match &showing.shot.scene {
                _ if on_the_way < showing.flight.ms => showing.flight.at(on_the_way),
                Scene::Along(way) => Eye {
                    at: shots::along(way, shots::gently(there as f64 / showing.stays as f64)),
                    ..self.eye
                },
                Scene::Here => self.eye,
                Scene::Place(at) => Eye {
                    at: *at,
                    ..self.eye
                },
                // Between two trips there is no train to see.
                Scene::Beside(..) => {
                    let train = showing.train.and_then(|id| host.place_of_train(id));
                    let to = train.unwrap_or(self.eye.at);
                    let part = 1.0 - (1.0 - EASE).powf(past as f64 * 30.0 / 1_000.0);
                    let at = [0, 1]
                        .map(|axis| self.eye.at[axis] + (to[axis] - self.eye.at[axis]) * part);
                    let (lean, ahead) = self.lean_beside(host, train, past);
                    self.ahead = ahead;
                    Eye {
                        at,
                        lean,
                        ..self.eye
                    }
                }
            }
        } else if let Some((flight, began)) = self.away {
            let past = self.time - began;
            if past >= flight.ms {
                self.away = None;
            }
            flight.at(past)
        } else {
            self.show_near(host);
            return;
        };
        let eye = match &self.showing {
            Some(showing) if showing.time(self.time).0 >= showing.flight.ms => Eye {
                zoom: showing.flight.at(u64::MAX).zoom,
                ..eye
            },
            _ => eye,
        };
        self.show_near(host);
        if eye != self.eye {
            self.eye = eye;
            host.set_lean(eye.lean);
            host.look_from(eye.at, eye.zoom);
        }
    }
}

/// Where a shot begins.
fn start_of(shot: &Shot) -> Option<WorldPoint> {
    match &shot.scene {
        Scene::Here => None,
        Scene::Along(way) => way.first().copied(),
        Scene::Place(at) | Scene::Beside(_, at) => Some(*at),
    }
}

/// A view of all the company's stations.
fn whole(host: &SessionHost) -> Eye {
    let stations = host.session().built_stations().iter();
    let mut ends: Option<[WorldPoint; 2]> = None;
    for at in stations.map(|station| station.at) {
        let [low, high] = ends.unwrap_or([at, at]);
        ends = Some([
            [low[0].min(at[0]), low[1].min(at[1])],
            [high[0].max(at[0]), high[1].max(at[1])],
        ]);
    }
    let Some([low, high]) = ends else {
        let (at, zoom) = (host.view().centre(), shots::FAR);
        let lean = [0.0; 2];
        return Eye { at, zoom, lean };
    };
    // It is seen aslant, and with room at its edges.
    let cells = 1.5 * distance(low, high).max(CELL_WORLD_UNITS) / CELL_WORLD_UNITS;
    Eye {
        lean: [0.0; 2],
        at: [0, 1].map(|axis| (low[axis] + high[axis]) / 2.0),
        zoom: (host.wide() / cells)
            .log2()
            .clamp(host.zoom_ends()[1], shots::NEAR - 1.0),
    }
}

/// Leaves out a reason without a number that was told often.
fn with_reason(reasons: &mut BTreeMap<String, usize>, words: String) -> String {
    let Some((what, why)) = words.split_once(". ") else {
        return words;
    };
    // A line is never without its own.
    let line = ["A new line", "Track", "Buys"];
    let line = line.iter().any(|begins| what.starts_with(begins));
    if line || why.chars().any(|letter| letter.is_ascii_digit()) {
        return words;
    }
    let told = reasons.entry(why.to_string()).or_default();
    *told += 1;
    match *told > REASONS {
        true => format!("{what}."),
        false => words,
    }
}

/// Whether a person played first, by what is written of a game.
fn of_a_person(diary: &[Entry]) -> bool {
    let mut hands = diary.iter().filter_map(Entry::hands_to_the_bot);
    hands.next() == Some(true)
}

/// Whether a train is under way.
fn moves(host: &SessionHost, id: usize) -> bool {
    let trains = host.session().trains();
    let train = trains.iter().find(|train| train.id == id);
    train.is_some_and(|train| train.moved > 0.0) && host.place_of_train(id).is_some()
}
