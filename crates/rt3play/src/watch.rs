//! Watching a game that is played by its orders and not by hand (#653): the window plays
//! them forward from the first one, says what is done and why, and goes to what is built.
//! One can pause, go slower and faster, take the view by hand and give it back, and look at
//! everything; nothing gives an order. The pair is only read.

use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use client_core::view::CELL_WORLD_UNITS;
use engine::session::TimedOrder;
use engine::track::{distance, WorldPoint};
use rt3_kit::profile::Profile;
use rt3ctl::diary::{self, About, Diary, Entry};
use rt3ctl::session_cmd::Recording;
use rt3ctl::share::{self, Shared, Unpacked};

use crate::chrome::{Chrome, ChromeState, Control, Viewing, Watching};
use crate::clock::{SessionClock, Speed};
use crate::film::{stage, taken_back};
use crate::launch::{run_of, Play};
use crate::live::Feed;
use crate::shots::{self, Eye, Flight, Kind, Scene, Shot};
use crate::skin::Skin;
use crate::store::Drawn;
use crate::{edition, window, HostKey, Poll, SessionHost};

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
const RIDE_TICK_MS: u64 = 200;
const LOAD_TICK_MS: u64 = 64;
const BETWEEN_RIDES_MS: u64 = 3_000;
/// How long the view goes along with a train where nothing is built, and how long it waits
/// for one that stands.
const ALONG_MS: u64 = 14_000;
const STANDS_MS: u64 = 2_500;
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
        Speed::VerySlow | Speed::Slow | Speed::Normal => (4, 1.0, [0, 0]),
        Speed::Fast => (2, 0.7, [0, 4_000]),
        Speed::VeryFast => (1, 0.6, [6_000, 20_000]),
    }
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
    /// The bot, while it still plays.
    feed: Option<Feed>,
    /// What it wrote, and the game it is kept beside.
    written: Diary,
    kept: Option<PathBuf>,
    /// The files of a shared game, while it is shown.
    _files: Option<Unpacked>,
    /// The recording that is shown, its checkpoint and its log.
    shown: Option<[PathBuf; 2]>,
    /// The watcher wants to play it now.
    wants_it: bool,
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
    /// How many lines were shown, and the train that was ridden beside last.
    lines: usize,
    ridden: Option<usize>,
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
    let shown = Some([checkpoint.clone(), log.clone()]);
    let kept = Recording::begin(checkpoint, log, path, run_of(play.profile))
        .map_err(|refusal| refusal.to_string())?;
    let (chrome, host, watch) = begin(kept, diary, skin, play)?;
    Ok((chrome, host, Watch { shown, ..watch }))
}

/// A recording that was read, before its first order.
pub(crate) fn begin(
    kept: Recording,
    diary: Vec<Entry>,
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
        tries: taken_back(&kept.orders),
        orders: kept.orders,
        diary,
        known: kept.end,
        end: Some(kept.digest),
        ..Watch::from(&mut host)
    };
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
        name: format!("The bot, game {seed}"),
        feed: Some(Feed::of(host.session().clone(), map, seed)),
        kept: Some(checkpoint),
        ..Watch::from(host)
    }
}

impl Watch {
    /// Nothing is played yet, and the view shows what is around it from afar.
    fn from(host: &mut SessionHost) -> Watch {
        let (at, zoom) = (host.view().centre(), shots::FAR);
        host.look_from(at, zoom);
        host.set_watched(true);
        Watch {
            name: String::new(),
            feed: None,
            written: Diary::default(),
            kept: None,
            _files: None,
            shown: None,
            wants_it: false,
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
            lines: 0,
            ridden: None,
            eye: Eye { at, zoom },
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
    let view = *host.view();
    let mut world = routed.world;
    world.keys.retain(|key| {
        !matches!(
            key,
            HostKey::Undo | HostKey::Tool(_) | HostKey::RouteObjective | HostKey::TurnStation(_)
        )
    });
    host.poll(&world);
    if pause {
        clock.toggle(poll.t_ms);
    }
    let mut given_back = false;
    for control in routed.clicks {
        match control {
            Control::Watch(Viewing::Pause) => clock.toggle(poll.t_ms),
            Control::Watch(Viewing::Slower) => change(clock, -1, poll.t_ms),
            Control::Watch(Viewing::Faster) => change(clock, 1, poll.t_ms),
            Control::Watch(Viewing::Along) => given_back = true,
            Control::Watch(Viewing::TakeOver) => watch.wants_it = true,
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
    } else if *host.view() != view || host.following() {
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
        by_hand: watch.by_hand,
        film: watch.film,
    }));
    let mut state = window::tell(chrome, host, clock);
    // The world has the room that is there now.
    chrome.lay_out();
    let room = chrome.viewport();
    host.resize(room.w as u32, room.h as u32);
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
            | Control::Start
            | Control::Focus(_)
            | Control::FindGoal(_)
            | Control::Continue
            | Control::FocusTrain
            | Control::Follow
            | Control::Map(_)
            | Control::List(_)
            | Control::MapCargo(_)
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
            | Control::LeaveDeal
            | Control::Ledger
            | Control::LeaveCargo
            | Control::CargoScroll(_)
            | Control::TableScroll(_)
            | Control::Firm(_)
            | Control::FindCompany(_)
            | Control::Bank(_)
            | Control::TurnTo(_)
            | Control::CloseBank
            | Control::BankScroll(_)
            | Control::News
            | Control::NewsRow(_)
            | Control::NewsStatus
            | Control::Lasting
            | Control::NewsScroll(_)
            | Control::CloseNews
            | Control::Expand(_)
            | Control::Scroll(_)
            | Control::Closed(_)
            | Control::Only(_)
    )
}

impl Watch {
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

    /// Whether the window has come up to the bot.
    fn waits(&self, host: &SessionHost) -> bool {
        self.feed.is_some() && self.next == self.orders.len() && host.session().tick() >= self.known
    }

    /// Whether the watcher asked to take the game over, once.
    pub fn asks_for_it(&mut self) -> bool {
        std::mem::take(&mut self.wants_it)
    }

    /// The recording that is shown, for a game of its own from there.
    pub(crate) fn recording(&self) -> Option<&[PathBuf; 2]> {
        self.shown.as_ref()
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

    fn words(&self) -> String {
        let still = self.showing.as_ref().is_some_and(|showing| !showing.quiet);
        let stay = still || !self.then.is_empty() || self.over;
        let old = |said| !stay && self.time > said + WORDS_MS;
        match &self.failure {
            Some(why) => why.clone(),
            None if self.said.is_some_and(old) => String::new(),
            None => self.line.clone(),
        }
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
            ..self.eye
        };
        self.by_hand = false;
        self.eye = Eye {
            at: host.middle(),
            zoom: host.zoom(),
        };
        self.away = Some((Flight::new(self.eye, to, host.wide()), self.time));
    }

    /// Lets the game go on to `now`, and the view after it.
    fn go_on(&mut self, host: &mut SessionHost, clock: &mut SessionClock, now: u64) {
        let past = now - self.last.replace(now).unwrap_or(now).min(now);
        let due = clock.due(now).min(MOST_TICKS);
        if self.over || self.failure.is_some() {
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
                        (self.line, self.said) = (showing.shot.words.clone(), Some(time));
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
                    enough || there > RIDE_MOST_MS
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
                while next(self).is_some_and(|at| at <= tick) {
                    self.carry_out(host, &mut day)?;
                }
                self.tell(day, speed);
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
            host.advance(next(self).unwrap_or(last).min(last) - tick);
            if host.session().tick() == tick {
                return Err("The game stops here: it cannot be shown further.".to_string());
            }
        }
        let shown = host.session().tick() >= self.known && self.next == self.orders.len();
        if let Some(digest) = self.end.filter(|_| shown && !self.over) {
            self.over = true;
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
        host.show_order(order.clone())?;
        let shown = !self.tries.contains(&self.next);
        self.next += 1;
        if shown {
            let words = shots::add(day, &order, host.session(), self.next);
            if let Some(words) = words.filter(|_| self.diary.is_empty()) {
                self.say(words, false);
            }
        }
        Ok(())
    }

    /// Says what was done on a day, and chooses what is shown of it.
    fn tell(&mut self, mut day: Vec<Shot>, speed: Speed) {
        let mut taken = BTreeSet::new();
        let mut others: Vec<(String, bool)> = Vec::new();
        while let Some(entry) = self.diary.get(self.told) {
            if entry.after > self.next {
                break;
            }
            let kind = entry.about.map(|about| match about {
                About::Line => Kind::Line,
                About::Industry => Kind::Industry,
            });
            // What the player wrote of a line says more: what it costs, and why.
            let mut of = day.iter_mut().enumerate();
            let of = of.find(|(index, shot)| {
                Some(shot.kind) == kind && shot.after <= entry.after && !taken.contains(index)
            });
            let (words, weighty) = (entry.words.clone(), entry.weighty);
            self.told += 1;
            if let Some((index, shot)) = of {
                if shot.kind == Kind::Line {
                    shot.words = words;
                }
                taken.insert(index);
            } else {
                others.push((words, weighty));
            }
        }
        let (most, _, apart) = patience(speed);
        let mut day = shots::choose(day, most);
        let (time, last) = (self.time, self.shown_last);
        let late = |after: u64| last == 0 || time >= last + after;
        let first = self.lines == 0;
        let shown = |shot: &Shot| match shot.kind {
            Kind::Merger | Kind::Line => first || late(apart[0]),
            _ => late(apart[1]),
        };
        let looks = !self.by_hand && day.iter().any(shown);
        if looks {
            // What is not gone to is said when all that is has been seen.
            let named = others.into_iter().find(|(_, weighty)| *weighty);
            self.afterwards = named.map(|(words, _)| words).or(self.afterwards.take());
            day.retain(shown);
            self.then.extend(day);
            return;
        }
        if let Some(shot) = day.first() {
            self.eye.at = start_of(shot);
            others.insert(0, (shot.words.clone(), true));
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
            self.line = words;
            self.said = Some(self.time);
        }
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
            Scene::Along(way) => shots::zoom_along(way, wide),
            Scene::Beside(..) if quiet => shots::NEAR,
            Scene::Place(_) | Scene::Beside(..) => shots::BESIDE,
        };
        let to = Eye {
            at: start_of(&shot),
            zoom,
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
        self.lines += usize::from(shot.kind == Kind::Line);
        if !quiet {
            self.line.clear();
        }
        self.away = None;
        self.showing = Some(Showing {
            shot,
            began: self.time,
            flight,
            told: false,
            stays: see.max(read) as u64,
            pace: patience(speed).1,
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
                ..self.eye
            };
            self.away = Some((Flight::new(self.eye, to, host.wide()), self.time));
        }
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
                    Eye { at, ..self.eye }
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
            host.look_from(eye.at, eye.zoom);
        }
    }
}

/// Where a shot begins.
fn start_of(shot: &Shot) -> WorldPoint {
    match &shot.scene {
        Scene::Along(way) => way.first().copied().unwrap_or_default(),
        Scene::Place(at) | Scene::Beside(_, at) => *at,
    }
}

/// Whether a train is under way.
fn moves(host: &SessionHost, id: usize) -> bool {
    let trains = host.session().trains();
    let train = trains.iter().find(|train| train.id == id);
    train.is_some_and(|train| train.moved > 0.0) && host.place_of_train(id).is_some()
}
