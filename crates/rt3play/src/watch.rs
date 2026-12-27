//! Watching a game that is played by its orders and not by hand (#653): the window plays
//! them forward from the first one, says what is done and why, and goes to what is built.
//! One can pause, go slower and faster, take the view by hand and give it back, and look at
//! everything; nothing gives an order. The pair is only read.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use client_core::view::ZoomLevel;
use engine::session::TimedOrder;
use engine::track::{distance, WorldPoint};
use rt3_kit::profile::Profile;
use rt3ctl::diary::{self, Diary, Entry};
use rt3ctl::session_cmd::Recording;
use rt3ctl::share::{self, Shared, Unpacked};

use crate::chrome::{Chrome, ChromeState, Control, Viewing, Watching};
use crate::clock::{SessionClock, Speed};
use crate::film::{caption, stage, taken_back};
use crate::launch::{run_of, Play};
use crate::live::Feed;
use crate::skin::Skin;
use crate::store::Drawn;
use crate::{edition, window, HostKey, Poll, SessionHost};

/// How long a tick lasts at normal speed, in milliseconds: a month takes two seconds.
pub const TICK_MS: u64 = 64;
/// How long the map is seen before the first order.
const OPENING_MS: u64 = 2_000;
/// How long the game stands still for the first line and for every other, and how long words
/// stay before lesser ones take their place.
const FIRST_MS: u64 = 3_000;
const SEE_MS: u64 = 1_500;
const READ_MS: u64 = 1_500;
/// From one ride beside a train to the next, a ride, and a tick on it.
const BETWEEN_RIDES_MS: u64 = 12_000;
const RIDE_MS: u64 = 4_000;
const RIDE_TICK_MS: u64 = 250;
/// How much of its way to where it goes the view makes in a thirtieth of a second.
const EASE: f64 = 0.15;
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

/// A ride beside a train: which, until when, and when its last tick was.
#[derive(Debug, Clone, Copy)]
struct Ride {
    train: usize,
    end: u64,
    ticked: u64,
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
    /// The game stands still until then, for something to be seen.
    still: u64,
    line: String,
    said: Option<u64>,
    /// The lines that were shown so far.
    lines: usize,
    /// Where the view goes, and whether the player has it in hand.
    wanted: WorldPoint,
    by_hand: bool,
    ride: Option<Ride>,
    rode: u64,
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
    let drawn = Drawn {
        track: kept.track,
        stations: kept.stations,
        root: kept.root.filter(|_| !play.boxes),
    };
    let size = (play.width, play.height);
    let (chrome, mut host) = stage(kept.start, drawn, skin, size, play.projection)?;
    let wanted = host.view().centre();
    host.look_closely(wanted, ZoomLevel::Region);
    let watch = Watch {
        name: "a kept game".to_string(),
        shown,
        orders: kept.orders,
        diary,
        known: kept.end,
        end: Some(kept.digest),
        ..Watch::from(host.view().centre())
    };
    let watch = Watch {
        tries: taken_back(&watch.orders),
        ..watch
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
    let wanted = host.view().centre();
    host.look_closely(wanted, ZoomLevel::Region);
    Watch {
        name: format!("the bot, game {seed}"),
        feed: Some(Feed::of(host.session().clone(), map, seed)),
        kept: Some(checkpoint),
        ..Watch::from(host.view().centre())
    }
}

impl Watch {
    /// Nothing is played yet, and the view is at `wanted`.
    fn from(wanted: WorldPoint) -> Watch {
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
            still: 0,
            line: "The game begins.".to_string(),
            said: None,
            lines: 0,
            wanted,
            by_hand: false,
            ride: None,
            rode: 0,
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
        watch.by_hand = false;
        host.look_closely(watch.wanted, ZoomLevel::Region);
    } else if *host.view() != view || host.following() {
        watch.by_hand = true;
        watch.ride = None;
    }
    chrome.tick(poll.t_ms);
    watch.listen();
    let between = watch.go_on(host, clock, poll.t_ms);
    host.set_between(between);
    if watch.by_hand {
        host.follow();
    }
    chrome.pass_news(host.news(chrome.wants_status()), poll.t_ms);
    let pace = match (watch.over, clock.paused()) {
        (true, _) => "it is over",
        (_, true) => "paused",
        _ if watch.waits(host) => "waiting for its next move",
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
    }));
    let mut state = window::tell(chrome, host, clock);
    // What to do next is not for one who watches.
    state.guide.next = format!("You are watching {}: {pace}", watch.name);
    state.message = None;
    state
}

/// The middle between two towns, by their names.
fn between(ends: &[String; 2], host: &SessionHost) -> Option<WorldPoint> {
    let places = host.session().places();
    let at = |name: &String| Some(places.iter().find(|place| &place.name == name)?.at);
    let (a, b) = (at(&ends[0])?, at(&ends[1])?);
    Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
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
        self.failure.clone().unwrap_or_else(|| self.line.clone())
    }

    /// Lets the game go on to `now`, and the view after it. How far the trains are between
    /// two ticks.
    fn go_on(&mut self, host: &mut SessionHost, clock: &mut SessionClock, now: u64) -> f64 {
        let past = now - self.last.unwrap_or(now).min(now);
        if self.last.replace(now).is_none() {
            (self.still, self.rode) = (now + OPENING_MS, now);
        }
        let due = clock.due(now).min(MOST_TICKS);
        let runs = !clock.paused() && !self.over && self.failure.is_none();
        let mut between = clock.between(now);
        if !runs {
            // A ride waits too, and does not make up for it.
            if let Some(ride) = &mut self.ride {
                (ride.ticked, ride.end) = (ride.ticked + past, ride.end + past);
                between = ride.between(now);
            }
            if self.over || self.failure.is_some() {
                between = 1.0;
            }
        } else if now >= self.still {
            self.begin_ride(host, clock.speed(), now);
            let due = match &mut self.ride {
                None => due,
                Some(ride) => {
                    let due = (now - ride.ticked.min(now)) / RIDE_TICK_MS;
                    ride.ticked += due * RIDE_TICK_MS;
                    due.min(MOST_TICKS)
                }
            };
            if let Err(why) = self.advance(host, due, clock.speed(), now) {
                self.failure = Some(why);
            }
            if let Some(ride) = self.ride {
                between = ride.between(now);
                if now >= ride.end || self.over {
                    self.end_ride(host, now);
                    between = 1.0;
                }
            }
        } else {
            between = 1.0;
        }
        self.look(host, past);
        between
    }

    /// Steps the game by so many ticks, with the orders that fall in them. It stops before,
    /// where something is to be seen.
    fn advance(
        &mut self,
        host: &mut SessionHost,
        ticks: u64,
        speed: Speed,
        now: u64,
    ) -> Result<(), String> {
        let last = (host.session().tick() + ticks).min(self.known);
        loop {
            while let Some(one) = self.orders.get(self.next) {
                let tick = host.session().tick();
                if one.at_tick > tick || now < self.still {
                    break;
                }
                let order = one.order.clone();
                self.carry_out(host, order, speed, now)?;
            }
            let tick = host.session().tick();
            if now < self.still || tick >= last {
                break;
            }
            let order = self.orders.get(self.next).map_or(last, |one| one.at_tick);
            // The map's news stops the clock at each; whoever played has read it.
            host.advance(order.min(last) - tick);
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

    fn carry_out(
        &mut self,
        host: &mut SessionHost,
        order: engine::session::SessionOrder,
        speed: Speed,
        now: u64,
    ) -> Result<(), String> {
        let shown = (!self.tries.contains(&self.next))
            .then(|| caption(&order, host.session()))
            .flatten();
        host.show_order(order)?;
        self.next += 1;
        let place = shown.as_ref().and_then(|caption| caption.at);
        if let Some(caption) = shown {
            let built = caption.held > 0;
            if built {
                self.wanted = place.unwrap_or(self.wanted);
            }
            if self.diary.is_empty() {
                self.say(format!("{}.", caption.words), built, place, now);
            }
            if built && self.ride.is_none() {
                let long = if self.lines == 0 { FIRST_MS } else { SEE_MS };
                self.lines += 1;
                self.still = now
                    + match speed {
                        Speed::VeryFast => 0,
                        Speed::Fast => long / 2,
                        _ => long,
                    };
            }
        }
        while let Some(entry) = self.diary.get(self.told) {
            if entry.after > self.next {
                break;
            }
            let of_line = entry.ends.as_ref().and_then(|ends| between(ends, host));
            let (words, weighty) = (entry.words.clone(), entry.weighty);
            self.told += 1;
            self.say(words, weighty, of_line.or(place), now);
        }
        Ok(())
    }

    /// Says what was done and goes where it was, unless it is a small thing and the last
    /// words are still read.
    fn say(&mut self, words: String, weighty: bool, place: Option<WorldPoint>, now: u64) {
        let read = self.said.is_none_or(|said| now >= said + READ_MS);
        if weighty || read {
            self.line = words;
            self.wanted = place.unwrap_or(self.wanted);
            self.said = weighty.then_some(now).or(self.said);
        }
    }

    /// Goes to the newest train that runs, if it is time for one. Who goes fast wants to
    /// see the game and not a train.
    fn begin_ride(&mut self, host: &mut SessionHost, speed: Speed, now: u64) {
        let fast = matches!(speed, Speed::Fast | Speed::VeryFast);
        if self.by_hand || self.ride.is_some() || fast || now < self.rode + BETWEEN_RIDES_MS {
            return;
        }
        let trains = host.session().trains();
        let mut runs = trains.iter().rev().filter(|train| train.route.is_some());
        let found = runs.find_map(|train| Some((train.id, host.place_of_train(train.id)?)));
        if let Some((train, at)) = found {
            let (end, ticked) = (now + RIDE_MS, now);
            self.ride = Some(Ride { train, end, ticked });
            host.look_closely(at, ZoomLevel::Detail);
        }
    }

    fn end_ride(&mut self, host: &mut SessionHost, now: u64) {
        self.ride = None;
        self.rode = now;
        host.look_closely(self.wanted, ZoomLevel::Region);
    }

    /// Moves the view, unless the player has it.
    fn look(&self, host: &mut SessionHost, past: u64) {
        if self.by_hand {
            return;
        }
        match self.ride {
            Some(ride) => {
                // Between two trips there is no train to see.
                if let Some(at) = host.place_of_train(ride.train) {
                    host.look_at_ground(at);
                }
            }
            None => {
                let centre = host.view().centre();
                if distance(centre, self.wanted) < 1.0 {
                    return;
                }
                let part = 1.0 - (1.0 - EASE).powf(past as f64 * 30.0 / 1_000.0);
                let near = |axis: usize| centre[axis] + (self.wanted[axis] - centre[axis]) * part;
                host.look_at([near(0), near(1)]);
            }
        }
    }
}

impl Ride {
    fn between(&self, now: u64) -> f64 {
        let part = now.saturating_sub(self.ticked) as f64 / RIDE_TICK_MS as f64;
        part.min(1.0)
    }
}
