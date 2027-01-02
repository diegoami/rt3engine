//! What a double-clicked icon opens (P1, #337): the player's saved games,
//! and the screen that starts a new *Go West!* or continues one of them
//! with the mouse. Nothing here opens a window. The binary shows
//! [`Launcher::draw`]'s frame and hands its polls to [`Launcher::route`];
//! the tests do the same.
//!
//! A game is a checkpoint and log pair as `rt3ctl sim session init --map`
//! makes it, in the player's own directory:
//!
//! ```text
//! go-west-003.json            the checkpoint
//! go-west-003.orders.jsonl    its log
//! go-west-003.note            what the screen says about it
//! british-isles-004.gms       the original's save it was begun from, if it was (#603)
//! states/                     what the player kept under a name of their own: the same files
//!                             with that name in a .name; games are begun from it, and none
//!                             is played in it
//! go-west-003.campaign        it was begun from the campaign's page
//! campaign.txt                what was reached in such games
//! installation.txt            the game folder, remembered
//! drawing.txt                 who draws the 3D view, if it was chosen
//! community-106/              the same four of RT3 1.06
//! community-106-full/         and of 1.06 with all it adds (#458)
//! ```
//!
//! The note is a convenience: it holds the digests of the two files it
//! describes, and one that does not match them is not believed. The pair
//! is then opened to see what it is. Neither changes the pair.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::SystemTime;

use client_core::Tool;
use engine::level::Level;
use engine::session::Sandbox;
use engine::session::{Medal, Outcome, Session};
use raster2d::{Frame, Rgb};
use rt3_kit::profile::Profile;
use rt3_kit::save::sha256;
use rt3ctl::boot_cmd::BootInputs;
use rt3ctl::diary::{self, path_beside, Diary, Entry};
use rt3ctl::player;
use rt3ctl::session_cmd::{
    map_computer_player_limit, map_start_years, run_as, seed_of, Action, Choice as Run, Choices,
    Opened, Progress, Refusal, SessionCommand, SessionStore, StartYears, WorkedOut,
};

use crate::chrome::{Bar, Chrome, ChromeState, Rect, Roll};
use crate::clock::SessionClock;
use crate::drawing::{Remembered, Renderer};
use crate::log::Log;
use crate::options::{Kept, Options};
use crate::originals::{self, Look, Original};
use crate::skin::brass::{Way, START_PLATE};
use crate::skin::{Board, Face, Skin};
use crate::watch::{self, Watch};
use crate::wins::{self, Wins};
use crate::{edition, store, text, window, Poll, Projection, SessionHost};
use rt3ctl::whose::{self, Played};

pub mod campaign;

use campaign::Museum;

/// The scenario the launcher starts, by its map's name.
pub const SCENARIO: &str = "Go West!";
/// The months a new game may run: past the end of 1866, the bronze year,
/// from January 1840, with years to go on playing.
pub const MONTHS: u32 = 400;
/// How long another scenario runs: a century, past every date its rules name.
pub(crate) const LONG: u32 = 1_200;

/// A scenario the launcher offers: its map, and what the player is told of the
/// medals a game with costs cannot judge (`docs/evidence/scenario-rules-v1.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub map: &'static str,
    pub unjudged: &'static str,
    /// The same of a sandbox, which has no money and so no worth of the player's own.
    pub in_a_sandbox: &'static str,
    /// The scripted player's seed-7 result (`docs/evidence/scenario-plays-trains-3-v1.csv`).
    /// `None` where it lost or did not play.
    pub reached: Option<Medal>,
    /// The best medal in a more recent sample, how often it was won, and the sample size.
    sample: Option<(Medal, u8, u8)>,
}

impl Offer {
    const fn sampled(self, medal: Medal, wins: u8, runs: u8) -> Self {
        Self {
            sample: Some((medal, wins, runs)),
            ..self
        }
    }

    /// What the player is told of the scenario before a new game with costs. No
    /// person has played most of them. The record is of games before there were levels
    /// (#577), which paid more for a load than *Normal* does and less for track.
    fn words(&self, profile: Profile) -> String {
        if profile != Profile::Vanilla105 && self.map != SCENARIO {
            // The test player's games were of 1.05.
            return match self.unjudged {
                "" => "No test has played it with 1.06".to_string(),
                unjudged => unjudged.to_string(),
            };
        }
        if let Some((medal, wins, runs)) = self.sample {
            return format!("Test: {} in {wins}/{runs}, easier level", medal.name());
        }
        let Some(medal) = self.reached else {
            return match self.unjudged {
                _ if self.map == GOLD_OR_NOTHING => "Only gold, by a fault of the map".to_string(),
                _ if self.map == BY_ORDERS => "No building: give trains their orders".to_string(),
                _ if self.map == SCENARIO => "Track, stations and trains cost money".to_string(),
                "" => "Our test player won no medal here".to_string(),
                GOLD => "No gold here, and our test player lost".to_string(),
                GOLD_AND_SILVER => "Only bronze here, and our test player lost".to_string(),
                unjudged => format!("{unjudged}, others not reached"),
            };
        };
        match self.unjudged {
            "" => format!("A test won {}, on an easier level", medal.name()),
            GOLD => format!("No gold in this version; a test won {}", medal.name()),
            _ => format!("Only {} here; our test player won it", medal.name()),
        }
    }
}

/// The map on which nothing is built: its one train is given its stops and its goods. The bot
/// does not know how.
pub const BY_ORDERS: &str = "War Effort";

const GOLD: &str = "Gold cannot be won in this version";
const GOLD_AND_SILVER: &str = "Only bronze can be won in this version";
/// Of a sandbox alone.
const EVERY: &str = "No medal can be won in this version";

/// The scenarios, the first campaign's first one first and then those that can
/// be judged most fully. `launcher.rs` checks the list against the maps.
pub const OFFERS: [Offer; 41] = [
    offer(SCENARIO, "", None),
    offer("Eastern Canada", "", WON_GOLD),
    offer("Italy", "", WON_SILVER),
    offer("Rhodes Unfinished", "", WON_GOLD),
    offer("Louisiana", "", WON_GOLD),
    offer("Crossing the Alps", "", WON_GOLD),
    offer("Eastern China", "", WON_GOLD).sampled(Medal::Gold, 5, 6),
    offer("Ireland", "", WON_GOLD),
    offer("Argentina Opens Up", "", WON_GOLD),
    offer("Spanish Mainline", "", WON_GOLD),
    offer("Dutchlantis", "", WON_BRONZE).sampled(Medal::Bronze, 2, 6),
    offer("Coast to Coast", "", WON_GOLD),
    offer("Chicago to New York", "", WON_GOLD).sampled(Medal::Gold, 4, 6),
    offer("East Coast, USA", "", WON_GOLD),
    offer("Japan Trembles", "", WON_SILVER),
    offer("Pacific NW", "", None),
    offer("Central Pacific", "", WON_SILVER),
    offer("South East USA", "", WON_GOLD),
    offer("Russia", "", WON_GOLD),
    offer("Germany", "", WON_SILVER),
    offer("East of Mississippi", "", WON_SILVER),
    asks_for_own_money("Orient Express", GOLD, WON_SILVER),
    asks_for_own_money("Tex-Mex", GOLD, WON_BRONZE),
    asks_for_others("Germantown", GOLD, WON_GOLD),
    asks_for_own_money("South East Australia", GOLD, None),
    asks_for_own_money("Texas Tea", GOLD, WON_GOLD),
    asks_for_others("Third Republic", GOLD, WON_GOLD),
    asks_for_others("Britain", GOLD, WON_GOLD),
    asks_for_own_money("British Isles", GOLD_AND_SILVER, WON_GOLD),
    asks_for_own_money("Mississippi Valley", GOLD_AND_SILVER, WON_GOLD),
    asks_for_own_money("California Island", EVERY, WON_BRONZE),
    asks_for_own_money("New Beginnings", EVERY, WON_SILVER),
    asks_for_own_money("Poland", GOLD, None),
    offer(BY_ORDERS, "", None),
    offer("Mexico", "", None),
    asks_for_others("Southern Pacific", EVERY, None),
    offer(GOLD_OR_NOTHING, "", None),
    offer("France", "", None),
    offer("Greenland Growing", "", None),
    offer("Pacific Coastal", "", None),
    asks_for_own_money("State of Germany", GOLD_AND_SILVER, None),
];

/// Its silver, its bronze and its loss ask for the year the game *began* and never come, in
/// the original either (`docs/evidence/named-maps-v1.md`).
pub const GOLD_OR_NOTHING: &str = "Alternate USA";

const fn offer(map: &'static str, unjudged: &'static str, reached: Option<Medal>) -> Offer {
    Offer {
        map,
        unjudged,
        in_a_sandbox: unjudged,
        reached,
        sample: None,
    }
}

/// A scenario whose better medals ask for the player's own money and nothing else that is
/// not counted.
const fn asks_for_own_money(
    map: &'static str,
    in_a_sandbox: &'static str,
    reached: Option<Medal>,
) -> Offer {
    Offer {
        in_a_sandbox,
        ..offer(map, "", reached)
    }
}

/// The same of one whose best medal asks about other companies or players: a sandbox has
/// none of those either.
const fn asks_for_others(
    map: &'static str,
    in_a_sandbox: &'static str,
    reached: Option<Medal>,
) -> Offer {
    asks_for_own_money(map, in_a_sandbox, reached)
}

const WON_GOLD: Option<Medal> = Some(Medal::Gold);
const WON_SILVER: Option<Medal> = Some(Medal::Silver);
const WON_BRONZE: Option<Medal> = Some(Medal::Bronze);

/// The start of a scenario's file names: `go-west-`.
fn stem(map: &str) -> String {
    let words: Vec<String> = map
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    format!("{}-", words.join("-"))
}
pub(crate) const SEED: u64 = 7;
const LOG: &str = ".orders.jsonl";
const NOTE_FORMAT: &str = "rt3play saved game note 2";
/// The file beside the saves that remembers the installation's folder.
pub const REMEMBERED: &str = "installation.txt";

/// A new game of the bot's: what is set for it, and the number its chance is drawn from. The
/// same setup is the same game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setup {
    pub map: &'static str,
    pub level: Level,
    pub computer_players: u8,
    /// The year it begins in, else the map's.
    pub start_year: Option<u32>,
    pub seed: u64,
}

/// Another number for each game, short enough to be told.
pub fn any_seed() -> u64 {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_micros());
    (now % 99_999) as u64 + 1
}

/// Where the player's games are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelf {
    dir: PathBuf,
    /// The directory as the screen names it.
    shown: String,
    profile: Profile,
}

/// How a game of the profile is run. Vanilla's name none, so that they are
/// kept as they always were.
pub fn run_of(profile: Profile) -> Run {
    match profile {
        Profile::Vanilla105 => Run::default(),
        other => Run::of(other),
    }
}

/// What a game is, for the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub scenario: String,
    /// `January 1840`.
    pub date: String,
    /// `medal pending`, `gold medal won`, `scenario lost`.
    pub outcome: String,
    pub orders: usize,
}

impl About {
    pub fn of(session: &Session) -> About {
        About {
            scenario: {
                let name = session.world().map_name.trim_end_matches(".gmp");
                if session.prices().is_some() {
                    name.to_string()
                } else {
                    format!("{name} sandbox")
                }
            },
            date: match session.date() {
                Some(date) => date.to_string(),
                None => format!("month {}", session.month()),
            },
            outcome: match (crate::goal::goal(session), session.outcome()) {
                (None, _) => "no medal to win".to_string(),
                (_, Outcome::Pending) => "medal pending".to_string(),
                (_, Outcome::Medal { medal, .. }) => format!("{} medal won", medal.name()),
                (_, Outcome::Lost { .. }) => "scenario lost".to_string(),
            },
            orders: session.orders().len(),
        }
    }

    /// `Go West!, January 1840, medal pending`.
    pub fn words(&self) -> String {
        format!("{}, {}, {}", self.scenario, self.date, self.outcome)
    }
}

/// A saved game's files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub checkpoint: PathBuf,
    pub log: PathBuf,
    note: PathBuf,
    /// The name the player gave it, for one that was kept under one.
    title: PathBuf,
    /// The views the player kept in it.
    views: PathBuf,
    /// That the bot plays along in it, and what it has to know again.
    beside: PathBuf,
    /// The checkpoint's name without its ending.
    pub name: String,
}

impl Pair {
    fn new(dir: &Path, name: &str) -> Pair {
        Pair {
            checkpoint: dir.join(format!("{name}.json")),
            log: dir.join(format!("{name}{LOG}")),
            note: dir.join(format!("{name}.note")),
            title: dir.join(format!("{name}.name")),
            views: dir.join(format!("{name}.views")),
            beside: dir.join(format!("{name}.together")),
            name: name.to_string(),
        }
    }

    /// The digests of the pair's files as they are now.
    fn digests(&self) -> Option<[String; 2]> {
        let digest = |path: &Path| {
            let bytes = fs::read(path).ok()?;
            Some(sha256(&bytes).iter().map(|b| format!("{b:02x}")).collect())
        };
        Some([digest(&self.checkpoint)?, digest(&self.log)?])
    }

    /// The name the player gave it.
    fn titled(&self) -> Option<String> {
        let title = fs::read_to_string(&self.title).ok()?;
        Some(title.trim().to_string()).filter(|title| !title.is_empty())
    }

    /// The views that were kept in it, as [`SessionHost::views_text`] has them.
    pub fn views(&self) -> String {
        fs::read_to_string(&self.views).unwrap_or_default()
    }

    /// Keeps them. That they cannot be written is no failure of the game.
    pub fn keep_views(&self, text: &str) {
        let _ = fs::write(&self.views, text);
    }

    /// What the bot beside the player knew when the game was closed; `None` where they play
    /// alone, and empty where it begins.
    pub fn beside(&self) -> Option<String> {
        fs::read_to_string(&self.beside).ok()
    }

    /// Keeps it, or with `None` that the player plays alone. That it cannot be written is no
    /// failure of the game: the bot begins anew then.
    pub fn keep_beside(&self, text: Option<&str>) {
        let _ = match text {
            Some(text) => fs::write(&self.beside, text),
            None => fs::remove_file(&self.beside),
        };
    }

    /// Who played it.
    pub fn played(&self) -> Played {
        whose::played(&self.checkpoint)
    }

    /// Writes down what the bot and the player beside it did, and says who gave the orders.
    pub fn write_down(&self, lines: &[String], host: &SessionHost) {
        if let Err(error) = whose::append(&self.checkpoint, lines) {
            eprintln!("rt3play: the record of the game cannot be written: {error}");
        }
        self.tell_hands(host);
    }

    /// Says who gave the orders of the game, for its log.
    pub fn tell_hands(&self, host: &SessionHost) {
        host.tell_hands(whose::hands(&self.checkpoint));
    }

    /// Takes a state away whose name was given to another.
    fn take_away(&self) {
        self.forget_its_sign();
        let save = self.checkpoint.with_extension("gms");
        let diary = path_beside(&self.checkpoint);
        let record = whose::path_beside(&self.checkpoint);
        let fell = crate::fell::path_beside(&self.checkpoint);
        let files = [
            &self.title,
            &self.views,
            &self.beside,
            &record,
            &fell,
            &self.note,
            &self.checkpoint,
            &self.log,
            &save,
            &diary,
        ];
        for file in files {
            let _ = fs::remove_file(file);
        }
    }

    /// Writes down what the game is, beside its pair, as `session` was just
    /// kept there.
    pub fn note(&self, session: &Session) -> Result<(), String> {
        self.write_note(&About::of(session))
    }

    fn write_note(&self, about: &About) -> Result<(), String> {
        let [checkpoint, log] = self.digests().ok_or("the saved game cannot be read")?;
        let text = format!(
            "{NOTE_FORMAT}\n{checkpoint}\n{log}\n{}\n{}\n{}\n{}\n",
            about.scenario, about.date, about.outcome, about.orders
        );
        fs::write(&self.note, text).map_err(|error| error.to_string())
    }

    /// The note, if it describes the pair as it is.
    fn noted(&self) -> Option<About> {
        let text = fs::read_to_string(&self.note).ok()?;
        let lines: Vec<&str> = text.lines().collect();
        let &[format, checkpoint, log, scenario, date, outcome, orders] = lines.as_slice() else {
            return None;
        };
        let now = self.digests()?;
        if format != NOTE_FORMAT || [checkpoint, log] != [now[0].as_str(), now[1].as_str()] {
            return None;
        }
        Some(About {
            scenario: scenario.to_string(),
            date: date.to_string(),
            outcome: outcome.to_string(),
            orders: orders.parse().ok()?,
        })
    }

    /// What the game is: its note, else what opening it says. Opening a
    /// pair checks it and writes nothing to it.
    fn about(&self, root: Option<&Path>, profile: Profile) -> Result<About, String> {
        if let Some(about) = self.noted() {
            return Ok(about);
        }
        let root = root.ok_or("It can be read once the installation is found.")?;
        let opened = SessionStore::open_as(
            self.checkpoint.clone(),
            self.log.clone(),
            Some(root.to_path_buf()),
            run_of(profile),
        )
        .map_err(|refusal| explain(&refusal.to_string()))?;
        let about = About::of(&opened.session);
        // Best effort: without a note the pair is opened again next time.
        let _ = self.write_note(&about);
        Ok(about)
    }
}

/// A saved game on the screen: what it is, or why it cannot be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub pair: Pair,
    pub about: Result<About, String>,
    /// The number of the bot's game, for one that it began.
    pub bot: Option<u64>,
    pub played: Played,
    /// The name the player kept it under. Such a state stays as it is: going on from it makes a
    /// new game.
    pub state: Option<String>,
}

/// The folder of the states with a name, in that of the games.
const STATES: &str = "states";

impl Shelf {
    pub fn new(dir: PathBuf, shown: String) -> Shelf {
        Shelf {
            dir,
            shown,
            profile: Profile::Vanilla105,
        }
    }

    /// Where the profile's games are kept: vanilla's in the directory itself,
    /// as ever, and another's in a folder of its own there.
    pub fn of(&self, profile: Profile) -> Shelf {
        if profile == Profile::Vanilla105 {
            return self.clone();
        }
        let slash = if cfg!(windows) { '\\' } else { '/' };
        Shelf {
            dir: self.dir.join(profile.id()),
            shown: format!("{}{slash}{}", self.shown, profile.id()),
            profile,
        }
    }

    /// The player's directory: `RT3_SAVES`, else `%APPDATA%` on Windows,
    /// else `$XDG_DATA_HOME` or `~/.local/share`. `None` when none is set.
    pub fn find(windows: bool, get: impl Fn(&str) -> Option<OsString>) -> Option<Shelf> {
        let set = |name: &str| get(name).filter(|value| !value.is_empty());
        if let Some(dir) = set("RT3_SAVES").map(PathBuf::from) {
            let shown = dir.display().to_string();
            return Some(Shelf::new(dir, shown));
        }
        let under = |base: PathBuf, shown: &str| {
            let shown = if windows {
                format!("{shown}\\rt3engine\\saves")
            } else {
                format!("{shown}/rt3engine/saves")
            };
            Shelf::new(base.join("rt3engine").join("saves"), shown)
        };
        if windows {
            return set("APPDATA").map(|base| under(base.into(), "%APPDATA%"));
        }
        // A relative XDG directory is to be ignored, by its specification.
        set("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|base| base.is_absolute())
            .map(|base| under(base, "$XDG_DATA_HOME"))
            .or_else(|| {
                set("HOME")
                    .map(|home| under(PathBuf::from(home).join(".local/share"), "~/.local/share"))
            })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The folder a game lies in.
    pub fn around(checkpoint: &Path, profile: Profile) -> Shelf {
        let dir = checkpoint.parent().unwrap_or(Path::new(""));
        Shelf {
            dir: dir.to_path_buf(),
            shown: dir.display().to_string(),
            profile,
        }
    }

    /// Where the states with a name are.
    fn states(&self) -> Shelf {
        Shelf {
            dir: self.dir.join(STATES),
            shown: self.shown.clone(),
            profile: self.profile,
        }
    }

    /// The names of the states of a scenario, and the date of each.
    pub fn named_states(&self, map: &str) -> Vec<(String, String)> {
        let all = self.states_of(map).into_iter();
        all.map(|(title, pair)| {
            let date = pair.noted().map_or(String::new(), |about| about.date);
            (title, date)
        })
        .collect()
    }

    fn states_of(&self, map: &str) -> Vec<(String, Pair)> {
        let stem = stem(map);
        let pairs = self.states().pairs().into_iter();
        // Another scenario's name can begin as this one's does: what follows is a number.
        let of = |pair: &Pair| {
            let rest = pair.name.strip_prefix(&stem);
            rest.is_some_and(|rest| rest.chars().all(|one| one.is_ascii_digit()))
        };
        pairs
            .filter(of)
            .filter_map(|pair| Some((pair.titled()?, pair)))
            .collect()
    }

    /// Keeps what `session` is now under a name, beside the game in `store`, which goes on as
    /// it was. A state of the scenario that has the name already gives way, once this one is
    /// written.
    pub fn keep_state(
        &self,
        store: &SessionStore,
        session: &Session,
        title: &str,
    ) -> Result<(), String> {
        let states = self.states();
        states.make_the_folder()?;
        let map = session.world().map_name.trim_end_matches(".gmp");
        let older = self.states_of(map);
        let pair = states.next_pair(map);
        let kept = store.command();
        let branch = SessionStore::branch(
            [kept.checkpoint.clone(), kept.log.clone()],
            [pair.checkpoint.clone(), pair.log.clone()],
            session,
            kept.path.clone(),
            run_of(self.profile),
        );
        branch.map_err(|refusal| refusal.to_string())?;
        if let Err(error) = fs::write(&pair.title, format!("{title}\n")) {
            // Without its name nobody would find it.
            pair.take_away();
            return Err(error.to_string());
        }
        let _ = pair.sign_as(&kept.checkpoint);
        pair.write_as(&kept.checkpoint, session);
        let _ = pair.note(session);
        for (_, old) in older.iter().filter(|(known, _)| known == title) {
            old.take_away();
        }
        Ok(())
    }

    /// Begins a game from a state that was opened in `host`, which stays as it is.
    fn begin_from(
        &self,
        state: &Pair,
        root: &Path,
        host: &mut SessionHost,
    ) -> Result<Pair, String> {
        let map = host.session().world().map_name.clone();
        let pair = self.next_pair(map.trim_end_matches(".gmp"));
        let store = SessionStore::branch(
            [state.checkpoint.clone(), state.log.clone()],
            [pair.checkpoint.clone(), pair.log.clone()],
            host.session(),
            Some(root.to_path_buf()),
            run_of(self.profile),
        );
        host.keep_in(store.map_err(|refusal| refusal.to_string())?);
        pair.sign_as(&state.checkpoint)?;
        pair.write_as(&state.checkpoint, host.session());
        Ok(pair)
    }

    fn names(&self) -> BTreeSet<String> {
        fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect()
    }

    /// The saved games, the most recently saved first. A checkpoint without
    /// its log is listed too: it is a game that cannot be opened.
    fn pairs(&self) -> Vec<Pair> {
        self.dated().into_iter().map(|(_, pair)| pair).collect()
    }

    fn dated(&self) -> Vec<(SystemTime, Pair)> {
        let mut found: Vec<(SystemTime, Pair)> = self
            .names()
            .iter()
            .filter(|name| !name.starts_with('.'))
            .filter_map(|name| name.strip_suffix(".json"))
            .map(|name| Pair::new(&self.dir, name))
            .map(|pair| {
                let saved = fs::metadata(&pair.checkpoint)
                    .and_then(|metadata| metadata.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                (saved, pair)
            })
            .collect();
        found.sort_by(|(a, x), (b, y)| b.cmp(a).then_with(|| y.name.cmp(&x.name)));
        found
    }

    pub fn games(&self, root: Option<&Path>) -> Vec<Game> {
        let states = self.states().dated().into_iter();
        let states = states.filter_map(|(saved, pair)| Some((saved, pair.titled()?, pair)));
        let states = states.map(|(saved, title, pair)| (saved, Some(title), pair));
        let games = self.dated().into_iter();
        let games = games.map(|(saved, pair)| (saved, None, pair));
        let mut all: Vec<_> = games.chain(states).collect();
        all.sort_by_key(|(saved, ..)| std::cmp::Reverse(*saved));
        all.into_iter()
            .map(|(_, state, pair)| Game {
                state,
                played: pair.played(),
                about: pair.about(root, self.profile),
                bot: (Diary::is_beside(&pair.checkpoint)
                    && Diary::of(&pair.checkpoint).is_of_the_bots_own())
                .then(|| seed_of(&pair.checkpoint))
                .flatten(),
                pair,
            })
            .collect()
    }

    /// The files of the next new game: a number past every number in use,
    /// by any file, so that nothing that is there is ever written over.
    pub fn next_pair(&self, map: &str) -> Pair {
        let stem = stem(map);
        let last = self
            .names()
            .iter()
            .filter_map(|name| {
                let digits: String = name
                    .trim_start_matches('.')
                    .strip_prefix(stem.as_str())?
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect();
                digits.parse::<u32>().ok()
            })
            .max()
            .unwrap_or(0);
        Pair::new(&self.dir, &format!("{stem}{:03}", last.saturating_add(1)))
    }

    /// Makes a new game of a map of the installation: with costs, or a
    /// sandbox, where building is free.
    ///
    /// Without costs it is one with the map's goal, as every such game was before there were
    /// sandboxes as the original has them ([`Shelf::create_a_sandbox`]).
    pub fn create(&self, root: &Path, map: &str, costs: bool) -> Result<Pair, String> {
        self.create_with(root, map, costs, SEED, Choices::default())
    }

    /// Makes a new sandbox as the original has it: no goal, no event of the map, and any year.
    pub fn create_a_sandbox(
        &self,
        root: &Path,
        map: &str,
        start_year: Option<u32>,
        chosen: Sandbox,
    ) -> Result<Pair, String> {
        let choices = Choices {
            start_year,
            sandbox: Some(chosen),
            ..Choices::default()
        };
        self.create_with(root, map, false, SEED, choices)
    }

    fn create_with(
        &self,
        root: &Path,
        map: &str,
        costs: bool,
        seed: u64,
        choices: Choices,
    ) -> Result<Pair, String> {
        self.make_the_folder()?;
        let pair = self.next_pair(map);
        // The session's own initialization, which refuses to replace a file.
        // It says why it failed on the console only, and its exit code cannot
        // be compared, so the files it leaves tell.
        let map = map.to_string();
        // *Go West!* has fares of its own, and a sandbox no costs: neither has a level.
        let level = choices.level.unwrap_or_default();
        let level = (costs && map != SCENARIO).then_some(level);
        let action = Action::InitMapChosen {
            months: if map == SCENARIO { MONTHS } else { LONG },
            map: map.clone(),
            seed,
            costs,
            choices: Choices { level, ..choices },
        };
        let command = SessionCommand {
            checkpoint: pair.checkpoint.clone(),
            log: pair.log.clone(),
            path: Some(root.to_path_buf()),
            json: false,
            action,
        };
        if let Err(refusal) = run_as(command, run_of(self.profile)) {
            eprintln!("rt3play: {refusal}");
        }
        if !pair.checkpoint.is_file() || !pair.log.is_file() {
            return Err(format!(
                "The new game could not be made. Check that {} can be written to and that the \
                 installation's map {map} is whole.",
                self.shown
            ));
        }
        Ok(pair)
    }

    /// Makes a new game with costs that the bot plays, and opens it to be watched. It is a
    /// kept game like any other: it goes as far as it was watched.
    pub fn let_the_bot_play(
        &self,
        root: &Path,
        setup: Setup,
        skin: Rc<Skin>,
        play: Play,
    ) -> Result<Shown, String> {
        let Setup {
            map,
            level,
            computer_players,
            start_year,
            seed,
        } = setup;
        if map == SCENARIO {
            return Err(format!(
                "The bot does not play {map}: it has rules of its own."
            ));
        }
        let choices = Choices {
            computer_players,
            level: Some(level),
            start_year,
            ..Choices::default()
        };
        let pair = self.create_with(root, map, true, seed, choices)?;
        let (mut chrome, mut host) = prepare(
            pair.checkpoint.clone(),
            pair.log.clone(),
            Some(root.to_path_buf()),
            skin,
            play,
        )?;
        chrome.close_briefing();
        let watch = watch::live(&mut host, map, seed, pair.checkpoint.clone());
        Ok(Shown {
            chrome,
            host,
            watch,
            pair: Some(pair),
        })
    }

    /// Hands a player's own game to the bot, which plays on from where it stands: the other way
    /// round of [`Shelf::hand_over`], as often as one likes. The game stays the same pair. The
    /// campaign does not count it from then on, which the question before it says.
    pub fn hand_to_the_bot(
        &self,
        mut chrome: Chrome,
        mut host: SessionHost,
        pair: Pair,
    ) -> Result<Shown, NotHanded> {
        let refused = |why: String, chrome, host| NotHanded(Box::new((why, chrome, host)));
        if let Some(why) = player::why_not(host.session()) {
            return Err(refused(why.to_string(), chrome, host));
        }
        // What was half drawn is no order, and is let go of.
        host.cancel();
        // Who was asked before is not any more: the bot decides alone.
        chrome.play_together(false);
        chrome.set_plan(None);
        host.show_planned(Vec::new(), None);
        pair.keep_beside(None);
        host.select_tool(Tool::Select);
        if let Err(why) = host.save() {
            return Err(refused(
                format!("The game cannot be kept: {why}"),
                chrome,
                host,
            ));
        }
        if !campaign::counts_for_the_campaign(Played::Bot) {
            if let Err(why) = pair.leave_the_campaign() {
                return Err(refused(why, chrome, host));
            }
        }
        chrome.close_all(&mut host);
        let written = Diary::of(&pair.checkpoint);
        let mut watch = watch::go_on(&mut host, pair.checkpoint.clone(), written);
        if let Err(why) = watch.keep(&mut host) {
            host.hand_over(None);
            return Err(refused(why, chrome, host));
        }
        pair.tell_hands(&host);
        Ok(Shown {
            chrome,
            host,
            watch,
            pair: Some(pair),
        })
    }

    /// Hands a watched game to the watcher, as far as it was shown. A game of the bot's goes
    /// on as it is, without the bot; from a recording a new game is made, and the recording
    /// stays as it was. Where that fails the game can still be watched.
    pub fn hand_over(&self, root: &Path, shown: &mut Shown) -> Result<Pair, String> {
        let host = &mut shown.host;
        let pair = match (&shown.pair, shown.watch.recording()) {
            (Some(pair), _) => {
                shown.watch.hand_back(host);
                shown.watch.keep(host)?;
                host.hand_over(None);
                pair.clone()
            }
            (None, Some(recording)) => {
                self.make_the_folder()?;
                let map = host.session().world().map_name.clone();
                let pair = self.next_pair(map.trim_end_matches(".gmp"));
                let _ = whose::copy(&recording[0], &pair.checkpoint);
                let store = SessionStore::branch(
                    recording.clone(),
                    [pair.checkpoint.clone(), pair.log.clone()],
                    host.session(),
                    Some(root.to_path_buf()),
                    run_of(self.profile),
                );
                host.hand_over(Some(store.map_err(|refusal| refusal.to_string())?));
                pair
            }
            (None, None) => return Err("There is no game to take over.".to_string()),
        };
        pair.tell_hands(host);
        shown.chrome.set_watching(None);
        shown.chrome.forget_news();
        // The launcher opens a game without a note to see what it is.
        let _ = pair.note(shown.host.session());
        Ok(pair)
    }

    /// Makes a game that goes on from a save of the original that was looked into. The game
    /// has a copy of the save beside it, for it is worked out from it each time, and the
    /// original writes over its own.
    pub fn take_over(&self, root: &Path, original: &Original, look: &Look) -> Result<Pair, String> {
        self.make_the_folder()?;
        let pair = self.next_pair(&look.map);
        let copy = self.dir.join(format!("{}.gms", pair.name));
        originals::copy(original, look, &copy)?;
        let command = SessionCommand {
            checkpoint: pair.checkpoint.clone(),
            log: pair.log.clone(),
            path: Some(root.to_path_buf()),
            json: false,
            action: Action::ImportSave {
                save: copy.clone(),
                inputs: BootInputs {
                    months: LONG,
                    seed: SEED,
                    stations: Vec::new(),
                    saved_consist: false,
                    saved_route: false,
                    saved_position: false,
                    angles: Default::default(),
                },
            },
        };
        let refused = run_as(command, run_of(self.profile)).err();
        if let Some(refusal) = &refused {
            eprintln!("rt3play: {refusal}");
        }
        if !pair.checkpoint.is_file() || !pair.log.is_file() {
            // It was made here, for this game alone.
            let _ = fs::remove_file(&copy);
            return Err(format!(
                "The game could not be made. Check that {} can be written to. Your save is as \
                 it was.",
                self.shown
            ));
        }
        Ok(pair)
    }

    fn make_the_folder(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|error| {
            format!(
                "The folder for saved games, {}, cannot be made: {error}.",
                self.shown
            )
        })
    }

    /// The installation: `--path`, else `RT3_HOME`, else the folder
    /// remembered beside the saves. The first that is named is used; the
    /// error is for the player, and names what to change.
    pub fn installation(
        &self,
        explicit: Option<&Path>,
        home: Option<OsString>,
    ) -> Result<PathBuf, String> {
        let variable = self.profile.root_variable();
        let file = self.dir.join(REMEMBERED);
        let remembered = || {
            let text = fs::read_to_string(&file).ok()?;
            let line = text.trim_start_matches('\u{feff}').lines().next()?.trim();
            let line = line.trim_matches('"');
            (!line.is_empty()).then(|| PathBuf::from(line))
        };
        let home = home.filter(|value| !value.is_empty()).map(PathBuf::from);
        let (root, named) = if let Some(path) = explicit {
            (
                path.to_path_buf(),
                "The folder given with --path".to_string(),
            )
        } else if let Some(home) = home {
            (home, format!("The folder in {variable}"))
        } else if let Some(root) = remembered() {
            (root, "The remembered folder".to_string())
        } else {
            return Err(format!(
                "{} was not found. {}",
                match self.profile {
                    Profile::Vanilla105 => "Railroad Tycoon 3",
                    other => edition::name(other),
                },
                self.how_to_configure()
            ));
        };
        if !root.join("maps").join(format!("{SCENARIO}.gmp")).is_file() {
            return Err(format!(
                "{named} has no map {SCENARIO} in it. {}",
                self.how_to_configure()
            ));
        }
        let root = std::path::absolute(&root).unwrap_or(root);
        self.check(&root)
            .map_err(|why| format!("{named} {why} {}", self.how_to_configure()))?;
        // The next start from an icon has no --path and no RT3_HOME.
        if explicit.is_some() || remembered().is_none() {
            if let Some(text) = root.to_str() {
                let _ = fs::create_dir_all(&self.dir)
                    .and_then(|()| fs::write(&file, format!("{text}\n")));
            }
        }
        Ok(root)
    }

    /// Whether the folder holds this very profile, whole.
    fn check_quietly(&self, root: &Path) -> bool {
        Run::of(self.profile).installation(Some(root)).is_ok()
    }

    /// Whether the folder holds the profile, in words that go on from its name.
    /// Of vanilla's only another profile's data is refused: a part of an
    /// installation and an edited one are played as they always were.
    fn check(&self, root: &Path) -> Result<(), String> {
        let none = match self.profile {
            Profile::Vanilla105 => Run::default().refuse_another(Some(root)).err(),
            other => Run::of(other).installation(Some(root)).err(),
        };
        let Some(none) = none else { return Ok(()) };
        eprintln!("rt3play: {}", none.message);
        let found = |profile: &Profile| Run::of(*profile).installation(Some(root)).is_ok();
        let others = Profile::ALL.into_iter().filter(|one| *one != self.profile);
        let wanted = edition::name(self.profile);
        Err(match others.into_iter().find(found) {
            Some(other) => format!(
                "holds {}, not {wanted}. The button below changes the version.",
                edition::name(other)
            ),
            None if none.mismatch => format!("holds something other than {wanted} alone."),
            None => format!("is not a whole installation of {wanted}."),
        })
    }

    fn how_to_configure(&self) -> String {
        let vanilla = self.profile == Profile::Vanilla105;
        let first = if !vanilla {
            format!(
                "Start rt3play once with --profile {} --path and that game's folder",
                self.profile
            )
        } else if cfg!(windows) {
            "Drop the game's folder (the one with RT3.exe) on tools\\play.cmd".to_string()
        } else {
            "Start rt3play once with --path and the game's folder".to_string()
        };
        format!(
            "{first}, or write its path in the file {REMEMBERED} in {}, or set {}. Then \
             start again.",
            self.shown,
            self.profile.root_variable()
        )
    }
}

/// Where a program that was started looks for installations.
#[derive(Debug, Clone, Default)]
pub struct Search {
    /// The profile the program was told to begin with, else vanilla. Nothing
    /// of an earlier run is asked.
    pub profile: Option<Profile>,
    /// The folder it was given.
    pub path: Option<PathBuf>,
    /// A save of the original it was given to begin from.
    pub save: Option<PathBuf>,
    /// On Windows `%LOCALAPPDATA%`, under which it keeps what an old program writes to a
    /// folder it may not write to ([`originals::redirected`]).
    pub redirected: Option<OsString>,
    /// Who it was told is to draw the 3D view, else what is remembered.
    pub renderer: Option<Renderer>,
    /// The profiles' variables, in the order of [`Profile::ALL`].
    pub homes: [Option<OsString>; 3],
}

impl Search {
    /// The profile's installation. The folder given is that of the profile the
    /// program began with; for another it counts only if it holds that one.
    fn installation(&self, shelf: &Shelf) -> Result<PathBuf, String> {
        let own = self.profile.unwrap_or_default() == shelf.profile;
        let path = self.path.as_deref();
        let path = path.filter(|path| own || shelf.check_quietly(path));
        let place = Profile::ALL.iter().position(|one| *one == shelf.profile);
        let home = place.and_then(|place| self.homes[place].clone());
        shelf.installation(path, home)
    }
}

/// A refusal to open a pair, in words for the player.
pub fn explain(refusal: &str) -> String {
    let other = Profile::ALL.into_iter().rev().find(|profile| {
        refusal.starts_with("ProfileMismatch: this game was kept as")
            && refusal.contains(&format!("kept as {profile},"))
    });
    if let Some(other) = other {
        let place = match other {
            Profile::Vanilla105 => "the folder of saved games itself".to_string(),
            other => format!("the folder {other} beside the saved games of 1.05"),
        };
        return format!(
            "This is a game of {}. It is played in that version, from {place}. Its files were \
             left as they are.",
            edition::name(other)
        );
    }
    let words = if refusal.contains("another rt3ctl command is updating") {
        return "This game is open in another window or program. Close it there, then choose \
                Continue again."
            .to_string();
    } else if refusal.contains("kept without a profile") {
        "This is a game of RT3 1.05, and is played in that version."
    } else if refusal.starts_with("ProfileMismatch") {
        "The installation's data is not what this game was begun with. Put the earlier data back, \
         or name the folder that has it."
    } else if refusal.starts_with("CheckpointCorrupt") {
        "This game's saved file is damaged and cannot be opened."
    } else if refusal.starts_with("CheckpointVersion") {
        "This game was saved by another version of rt3engine."
    } else if refusal.starts_with("LogMismatch") && refusal.contains("sim session recover") {
        "The program stopped while an order was being saved. The command rt3ctl sim session \
         recover finishes it."
    } else if refusal.starts_with("LogMismatch") {
        "This game's list of orders is missing or was changed, so it cannot be opened."
    } else if refusal.starts_with("MapMismatch") {
        "This game was started from a file that is gone or has changed since."
    } else if refusal.starts_with("InstallMissing") {
        "The installation does not have this game's map."
    } else if refusal.contains("cannot create the lock file") {
        "The folder for saved games cannot be written to."
    } else {
        return format!("This game cannot be opened: {refusal}");
    };
    format!("{words} Its files were left as they are.")
}

/// How a chosen game is played.
#[derive(Debug, Clone, Copy)]
pub struct Play {
    pub width: u32,
    pub height: u32,
    pub projection: Projection,
    /// The declared boxes instead of the installation's models.
    pub boxes: bool,
    /// The installation profile the game is played under.
    pub profile: Profile,
}

/// Opens a pair for the window: its controls, with the session's map, and
/// its host. A fresh scenario opens with its briefing.
pub fn prepare(
    checkpoint: PathBuf,
    log: PathBuf,
    root: Option<PathBuf>,
    skin: Rc<Skin>,
    play: Play,
) -> Result<(Chrome, SessionHost), String> {
    let diary = diary::beside(&checkpoint);
    let progress = Progress::default();
    let seen = Seen::of(&progress);
    let opened = SessionStore::open_seen(checkpoint, log, root, run_of(play.profile), &progress)
        .map_err(|refusal| refusal.to_string())?;
    prepare_opened(opened, (seen.take(), diary), skin, play)
}

/// What happened in a game, read as it is worked out on another thread.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seen(Arc<Mutex<Log>>);

impl Seen {
    pub fn of(progress: &Progress) -> Seen {
        let seen = Seen::default();
        let log = Arc::clone(&seen.0);
        progress.listen(move |session| {
            log.lock()
                .unwrap_or_else(|one| one.into_inner())
                .read(session)
        });
        seen
    }

    pub fn take(&self) -> Log {
        std::mem::take(&mut self.0.lock().unwrap_or_else(|one| one.into_inner()))
    }
}

/// The same of a pair that is open, with what happened in it and what the bot wrote of that.
fn prepare_opened(
    opened: Opened,
    (log, diary): (Log, Vec<Entry>),
    skin: Rc<Skin>,
    play: Play,
) -> Result<(Chrome, SessionHost), String> {
    let mut chrome = Chrome::new(play.width, play.height).with_skin(Rc::clone(&skin));
    let viewport = chrome.viewport();
    let mut host = store::show(
        opened,
        play.boxes,
        window::opening_view,
        viewport.w as u32,
        viewport.h as u32,
    )?
    .with_projection(play.projection)
    .with_skin(skin);
    host.go_on_with_log(log, &diary);
    chrome.set_log(host.log(), 0);
    chrome.set_asked(host.goal().is_some());
    chrome.show_map(host.terrain(), &host.objective_towns());
    chrome.show_borders(host.borders());
    if host.goal().is_some() && host.orders().is_empty() {
        chrome.open_briefing();
    }
    chrome.set_news(host.news(false), 0);
    Ok((chrome, host))
}

/// A target of the launcher's screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    New,
    /// Show the list of all scenarios, and choose one for a new game, by its place among
    /// [`OFFERS`].
    Another,
    Offer(usize),
    /// The next level of difficulty for a new game with costs.
    Level,
    /// Whether the bot sits beside the player of a new game with costs.
    WithTheBot,
    FewerComputerPlayers,
    MoreComputerPlayers,
    /// A new game where building is free, as it is proposed.
    Sandbox,
    /// Choose the year and the rules of one first, on a page of its own.
    SandboxRules,
    /// What is chosen there, and the game that begins with it.
    AnyLocomotive,
    Breakdowns,
    NoGrowth,
    BeginSandbox,
    /// The year of a new game, five years earlier or later, or the one that is named.
    Earlier,
    Later,
    Year(u32),
    /// A new game that the bot plays, to be watched.
    Bot,
    /// The number of that game, which is typed: a click empties it.
    Number,
    /// Continue the chosen game.
    Continue,
    /// Watch it from its first order.
    Watch,
    /// Choose a game, by its place in the list.
    Game(usize),
    /// Show the player's games, or the original's saves.
    Games,
    Originals,
    /// Choose a save of the original, by its place in the list.
    Original(usize),
    /// Look into the chosen one, before a game begins from it.
    Look,
    /// Begin from the one that was looked into, or go back to the list.
    Begin,
    Back,
    /// Turn the list's page.
    Newer,
    Older,
    /// Change to the next installation profile.
    Edition,
    /// Have the graphics card draw the 3D view, or the processor.
    Drawing,
    /// Show the recorded games that lie beside the program, choose one, and watch it.
    Wins,
    Win(usize),
    WatchWin,
    /// Show the campaign, choose one of its maps, by its place in it, and play that.
    Campaign,
    Stage(usize),
    Play,
    Quit,
}

/// A target as it is placed and drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub target: Target,
    pub rect: Rect,
    pub label: String,
    /// The second line of a large button.
    pub detail: String,
    pub enabled: bool,
}

/// What the player started: the window has to say so, and draw it, before
/// [`Launcher::open`] does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    New {
        costs: bool,
    },
    /// A sandbox as the original has it.
    Sandbox {
        year: u32,
        chosen: Sandbox,
    },
    /// A new game of the campaign's map that is chosen on its page.
    Campaign,
    Continue(usize),
    /// Watch a game from its first order. It is only read.
    Watch(usize),
    /// Let the bot play a new game with costs, and watch it.
    Bot {
        seed: u64,
    },
    /// Look into a save of the original.
    Look(usize),
    /// Watch the recorded game that is chosen on its page.
    Win,
    /// Begin from the one that was looked into.
    Begin,
    /// Show another profile's games and installation.
    Edition(Profile),
}

/// A game opened to be watched.
pub struct Shown {
    pub chrome: Chrome,
    pub host: SessionHost,
    pub watch: Watch,
    /// Where a game of the bot's is kept.
    pub pair: Option<Pair>,
}

impl Shown {
    /// Draws it in a window of another size from now on.
    pub fn resize(&mut self, width: u32, height: u32) {
        resize(&mut self.chrome, &mut self.host, (width, height));
    }

    /// One poll of the window that shows it.
    pub fn poll(&mut self, clock: &mut SessionClock, poll: &Poll, pause: bool) -> ChromeState {
        let (chrome, host) = (&mut self.chrome, &mut self.host);
        watch::poll(chrome, host, clock, &mut self.watch, poll, pause)
    }
}

/// A game that the bot could not have, with the reason: it is the player's as it was.
pub struct NotHanded(pub Box<(String, Chrome, SessionHost)>);

/// Draws a game in a window of another size from now on.
pub fn resize(chrome: &mut Chrome, host: &mut SessionHost, (width, height): (u32, u32)) {
    chrome.resize(width, height);
    let viewport = chrome.viewport();
    host.resize(viewport.w as u32, viewport.h as u32);
}

/// A game opened for play.
pub struct Started {
    pub chrome: Chrome,
    pub host: SessionHost,
    /// The pair, for its note.
    pub pair: Pair,
}

/// A game that is worked out beside the window, from its files alone. Whoever lets go of it
/// lets the work end.
struct Working {
    pair: Pair,
    root: PathBuf,
    profile: Profile,
    progress: Arc<Progress>,
    seen: Seen,
    work: Option<JoinHandle<Result<WorkedOut, Refusal>>>,
    /// The player asked for it, and nobody else had it then.
    asked: bool,
}

impl Working {
    /// Begins one, on `one_core` of the machine or on all.
    fn on(pair: &Pair, root: &Path, profile: Profile, one_core: bool) -> Working {
        let progress = Arc::new(Progress::default());
        progress.keep_to_one_core(one_core);
        let seen = Seen::of(&progress);
        let (pair, root) = (pair.clone(), root.to_path_buf());
        let work = {
            let (pair, root, progress) = (pair.clone(), root.clone(), Arc::clone(&progress));
            std::thread::spawn(move || {
                let run = run_of(profile);
                WorkedOut::of(pair.checkpoint, pair.log, Some(root), run, &progress)
            })
        };
        Working {
            pair,
            root,
            profile,
            progress,
            seen,
            work: Some(work),
            asked: false,
        }
    }

    fn is_of(&self, pair: &Pair, root: &Path, profile: Profile) -> bool {
        (&self.pair, self.root.as_path(), self.profile) == (pair, root, profile)
    }

    /// The player waits for it now: it uses the whole machine. Whoever has the pair open is
    /// told of at once, and not after the wait.
    fn ask(&mut self) -> Result<(), String> {
        self.progress.keep_to_one_core(false);
        if !self.asked {
            SessionStore::is_free(&self.pair.checkpoint, &self.pair.log)
                .map_err(|refusal| refusal.to_string())?;
            self.asked = true;
        }
        Ok(())
    }

    /// The player went back, and may come again.
    fn wait_again(&mut self) {
        self.progress.keep_to_one_core(true);
        self.asked = false;
    }

    fn done(&self) -> bool {
        self.work.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Waits for it and keeps the game.
    fn keep(mut self) -> Result<Opened, String> {
        let work = self.work.take().ok_or("There is no such game.")?;
        // It panicked, and has said so on the console.
        let worked = work.join().map_err(|_| "The game cannot be worked out.")?;
        let opened = worked.and_then(WorkedOut::keep);
        opened.map_err(|refusal| refusal.to_string())
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        self.progress.stop();
    }
}

/// What the screen says of a save before a game begins from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub original: Original,
    /// What the game would be, or why there can be none.
    pub look: Result<Look, String>,
}

/// The launcher's screen.
pub struct Launcher {
    width: u32,
    height: u32,
    skin: Rc<Skin>,
    board: Board,
    /// The directory of all games, and the shown profile's part of it.
    all: Option<Shelf>,
    shelf: Option<Shelf>,
    search: Search,
    profile: Profile,
    root: Result<PathBuf, String>,
    games: Vec<Game>,
    /// The scenario a new game is of, by its place in [`OFFERS`].
    offer: usize,
    computer_players: u8,
    computer_player_limit: u8,
    /// The level of difficulty of a new game with costs: *Normal* as the screen opens.
    level: Level,
    /// The years the offered scenario can begin in, and the one that is chosen.
    years: Option<StartYears>,
    year: u32,
    /// The year and the rules of a new sandbox, while their page is open.
    sandbox: Option<(u32, Sandbox)>,
    /// The game Continue opens.
    chosen: Option<usize>,
    /// The number typed for the bot's next game; empty for a new one.
    number: String,
    /// The first game of the list's page.
    first: usize,
    /// The saves of the original, and whether the panel lists them.
    originals: Vec<Original>,
    of_the_original: bool,
    chosen_original: Option<usize>,
    first_original: usize,
    /// The one that was looked into, in place of the lists.
    page: Option<Page>,
    /// The recorded games beside the program, while their page is open.
    wins: Option<Wins>,
    /// The campaign, while its page is open.
    campaign: Option<Museum>,
    /// Whether the list of the scenarios is open.
    choosing: bool,
    /// The save whose page was shown as the version was changed: it is wanted in the next
    /// one too, wherever it lies.
    wanted: Option<PathBuf>,
    /// Why the last choice failed.
    failure: Option<String>,
    opening: Option<Choice>,
    /// The game that is being opened, or the one that *Continue* offers, begun early.
    working: Option<Working>,
    /// The game that was opened to be watched.
    shown: Option<Shown>,
    quitting: bool,
    /// Who is to draw the 3D view, where that was asked for or chosen.
    renderer: Option<Renderer>,
    hover: Option<Target>,
    /// What the held press began on; the outer `Some` is a held press.
    pressed: Option<Option<Target>>,
    /// While the bar is pressed: how far under the top of its plate, or beside the plate.
    rolling: Option<Option<f64>>,
    /// The bot is to sit beside the player of a new game.
    with_the_bot: bool,
}

/// The games on a page of the list.
const PAGE: usize = 5;
/// How wide a list's scrollbar is.
const BAR: i64 = 22;
/// The layout, in pixels of the 800 × 600 window: `[x, y, w, h]`. The
/// column stands between the two windows of the original's menu.
const CAMPAIGN: [i64; 4] = [222, 128, 356, 24];
const LEVEL_ALONE: [i64; 4] = [222, 155, 356, 24];
const LEVEL: [i64; 4] = [222, 155, 112, 24];
const FEWER_COMPUTER_PLAYERS: [i64; 4] = [338, 155, 60, 24];
const COMPUTER_PLAYERS: [i64; 4] = [402, 155, 112, 24];
const MORE_COMPUTER_PLAYERS: [i64; 4] = [518, 155, 60, 24];
const NEW: [i64; 4] = [222, 155, 288, 44];
const ANOTHER: [i64; 4] = [514, 155, 64, 44];
const SANDBOX: [i64; 4] = [222, 202, 134, 44];
const BOT: [i64; 4] = [360, 202, 150, 44];
const NUMBER: [i64; 4] = [514, 202, 64, 44];
/// The same row where a sandbox has a year and rules to choose, which *Go West!* has not.
const SANDBOX_ALONE: [i64; 4] = [222, 202, 106, 44];
const SANDBOX_RULES: [i64; 4] = [331, 202, 62, 44];
const BOT_BESIDE: [i64; 4] = [396, 202, 114, 44];
/// The row of a scenario's year, one lower than these.
const EARLIER: [i64; 4] = [222, 155, 60, 24];
const YEAR: [i64; 4] = [286, 155, 120, 24];
const LATER: [i64; 4] = [410, 155, 60, 24];
/// Who plays a new game: beside the level, beside the year, or in a row of its own.
const WHO_BY_LEVEL: [i64; 4] = [402, 155, 176, 24];
const WHO_BY_YEAR: [i64; 4] = [474, 155, 104, 24];
const LEVEL_BESIDE: [i64; 4] = [222, 155, 176, 24];
/// The page of a new sandbox.
const SANDBOX_EARLIER: [i64; 4] = [232, 182, 70, 26];
const SANDBOX_YEAR: [i64; 4] = [306, 182, 188, 26];
const SANDBOX_LATER: [i64; 4] = [498, 182, 70, 26];
const USUAL_YEAR: [i64; 4] = [232, 214, 166, 26];
const OWN_YEAR: [i64; 4] = [402, 214, 166, 26];
const FIRST_BOX: i64 = 254;
/// The three rules of a sandbox, in the original's sense.
pub(crate) const ANY_LOCOMOTIVE: &str = "Locomotives from any time";
pub(crate) const BREAKDOWNS: &str = "Trains break down and crash";
pub(crate) const NO_GROWTH: &str = "No new buildings, no growing towns";
/// The figures that the number of a game has at most.
const FIGURES: usize = 6;
const CONTINUE: [i64; 4] = [222, 249, 288, 44];
const WATCH: [i64; 4] = [514, 249, 64, 44];
const LOOK: [i64; 4] = [222, 249, 356, 44];
const PANEL: [i64; 4] = [222, 297, 356, 239];
const ROWS_INSET: i64 = 28;
const ROW: i64 = 22;
/// Quit, who draws, the recorded games and the version share the row that Quit once had
/// alone. The recorded games lie where its middle was: a click of habit changes nothing there.
const QUIT: [i64; 4] = [222, 542, 60, 44];
const DRAWING: [i64; 4] = [285, 542, 80, 44];
const GRAPHICS: &str = "Graphics";
const WINS: [i64; 4] = [368, 542, 88, 44];
/// The first row of the page of recorded games.
const FIRST_WIN: i64 = 176;
const EDITION: [i64; 4] = [459, 542, 119, 44];
const MARGIN: i64 = 10;
/// The scenarios stand in two columns of so many rows, from here on.
const FIRST_OFFER: i64 = 172;
const OFFER_ROW: i64 = 17;
/// Their way back stands below the board, beside Quit: the rows take all of it.
const BACK_FROM_OFFERS: [i64; 4] = [438, 542, 140, 44];
const OFFER_ROWS: usize = OFFERS.len().div_ceil(2);
/// The page of a save, over the whole column, with its two buttons.
const PAGE_OF_A_SAVE: [i64; 4] = [222, 128, 356, 408];
const BEGIN: [i64; 4] = [232, 488, 200, 40];
const BACK: [i64; 4] = [438, 488, 130, 40];
/// The words of a game that is opened, the way it has come, and the way back.
const OPENING: [i64; 4] = [222, 230, 356, 128];
const WAY: [i64; 4] = [242, 366, 316, 14];
const BACK_FROM_OPENING: [i64; 4] = [325, 396, 150, 40];

/// The first game of the page that has the chosen one, no further than the list's end.
fn page_of(chosen: Option<usize>, count: usize) -> usize {
    let page = chosen.map_or(0, |index| index / PAGE * PAGE);
    page.min(count.saturating_sub(PAGE))
}

const INK: Rgb = [238, 236, 214];
const NOTE: Rgb = [255, 222, 130];
const REFUSED: Rgb = [255, 132, 116];
const WOOD: Rgb = [64, 38, 26];
const WOOD_EDGE: Rgb = [28, 16, 10];
const FELT: Rgb = [24, 78, 48];
const FELT_DARK: Rgb = [14, 52, 32];
const FELT_PALE: Rgb = [40, 104, 66];
const BRASS: Rgb = [214, 192, 112];

/// The original's menu wood with its two windows, and its blank buttons:
/// the pressed one, and two at rest.
const BACKGROUND: (&str, usize) = ("Setup_Background.imb", 0);

impl Launcher {
    /// The screen as a started program shows it: the games and the installation
    /// of the profile it was told to begin with, else of vanilla.
    pub fn start(size: (u32, u32), all: Option<Shelf>, search: Search, boxes: bool) -> Launcher {
        let nothing = Err(String::new());
        let mut launcher = Launcher::new(size, Rc::new(Skin::plain()), None, nothing);
        let profile = search.profile.unwrap_or_default();
        let remembered = Remembered::beside(all.as_ref());
        launcher.renderer = search.renderer.or_else(|| remembered.renderer());
        launcher.all = all;
        launcher.recall_who_plays();
        launcher.search = search;
        launcher.change(profile, boxes);
        launcher.offer_the_last();
        // A save that was given is looked into at once.
        if launcher.search.save.is_some() && launcher.root.is_ok() {
            launcher.of_the_original = true;
            launcher.opening = Some(Choice::Look(0));
        }
        launcher
    }

    /// Shows a profile: its games, and its installation with its art, or why
    /// there is none. Without one the art stays, and no game can be started.
    fn change(&mut self, profile: Profile, boxes: bool) {
        self.profile = profile;
        self.shelf = self.all.as_ref().map(|all| all.of(profile));
        self.root = match &self.shelf {
            Some(shelf) => self.search.installation(shelf),
            None => Err("There is no folder for saved games.".to_string()),
        };
        if let Ok(root) = &self.root {
            self.skin = Rc::new(Skin::of(Some(root), boxes));
        }
        self.reset_computer_players();
        self.list();
    }

    /// The profile the screen shows.
    pub fn profile(&self) -> Profile {
        self.profile
    }

    /// Lays the screen out for a window of another size.
    pub fn resize(&mut self, width: u32, height: u32) {
        if (self.width, self.height) != (width, height) {
            (self.width, self.height) = (width, height);
            self.board = Board::of(width, height);
            self.skin.forget_sizes();
        }
    }

    /// The screen for the player's games of vanilla in `shelf`, or for no directory at
    /// all. Games without a note are opened to see what they are, so the
    /// caller shows something first.
    pub fn new(
        (width, height): (u32, u32),
        skin: Rc<Skin>,
        shelf: Option<Shelf>,
        root: Result<PathBuf, String>,
    ) -> Launcher {
        let mut launcher = Launcher {
            renderer: None,
            width,
            height,
            skin,
            board: Board::of(width, height),
            all: shelf.clone(),
            shelf,
            search: Search::default(),
            profile: Profile::Vanilla105,
            root,
            games: Vec::new(),
            offer: 0,
            computer_players: 0,
            computer_player_limit: 0,
            with_the_bot: false,
            level: Level::default(),
            years: None,
            year: 0,
            sandbox: None,
            chosen: None,
            first: 0,
            originals: Vec::new(),
            of_the_original: false,
            chosen_original: None,
            first_original: 0,
            page: None,
            wins: None,
            campaign: None,
            choosing: false,
            wanted: None,
            failure: None,
            opening: None,
            working: None,
            shown: None,
            number: String::new(),
            quitting: false,
            hover: None,
            pressed: None,
            rolling: None,
        };
        launcher.recall_who_plays();
        launcher.reset_computer_players();
        launcher.list();
        launcher
    }

    /// Whether the bot sits beside the player of a new game, as they set it last.
    fn recall_who_plays(&mut self) {
        let kept = Kept::beside(self.all.as_ref());
        self.with_the_bot = kept.options().with_the_bot;
    }

    /// Changes that, here and on the campaign's page alike, and keeps it beside the saves.
    fn change_who_plays(&mut self) {
        self.with_the_bot = !self.with_the_bot;
        let mut kept = Kept::beside(self.all.as_ref());
        kept.keep(Options {
            with_the_bot: self.with_the_bot,
            ..kept.options()
        });
    }

    /// A new game is offered of the scenario that was played last.
    pub fn offer_the_last(&mut self) {
        let last = self.games.iter().find_map(|game| game.about.as_ref().ok());
        let offers = || OFFERS.iter();
        let at = last.and_then(|last| {
            let played = last.scenario.trim_end_matches(" sandbox");
            offers().position(|one| one.map == played)
        });
        self.offer = at.unwrap_or(0);
        self.reset_computer_players();
    }

    /// Optional players are chosen for the current map and installation.
    fn reset_computer_players(&mut self) {
        self.computer_players = 0;
        self.computer_player_limit = self
            .shelf
            .as_ref()
            .and(self.root.as_deref().ok())
            .and_then(|root| map_computer_player_limit(root, OFFERS[self.offer].map).ok())
            .unwrap_or_default();
        let root = self.shelf.as_ref().and(self.root.as_deref().ok());
        let years = root.and_then(|root| map_start_years(root, OFFERS[self.offer].map).ok());
        self.year = years.map_or(0, |years| years.proposed);
        self.years = years;
    }

    /// The years of a new game with costs, where its map leaves a choice.
    fn open_years(&self) -> Option<StartYears> {
        self.years
            .filter(|years| self.has_level() && years.least < years.most)
    }

    /// The year that was chosen, where it is not the one the map proposes.
    fn chosen_year(&self) -> Option<u32> {
        let years = self.open_years()?;
        (self.year != years.proposed).then_some(self.year)
    }

    /// Reads the games again. The newest that can be opened is chosen, else
    /// the newest.
    fn list(&mut self) {
        let root = self.root.as_deref().ok();
        self.games = self
            .shelf
            .as_ref()
            .map(|shelf| shelf.games(root))
            .unwrap_or_default();
        self.chosen = self
            .games
            .iter()
            .position(|game| game.about.is_ok() && game.state.is_none())
            .or(self.games.iter().position(|game| game.about.is_ok()))
            .or((!self.games.is_empty()).then_some(0));
        self.first = page_of(self.chosen, self.games.len());
        self.list_originals();
    }

    /// Reads the original's saves again: the one that was given, then those of the
    /// installation.
    fn list_originals(&mut self) {
        self.page = None;
        self.originals = match self.root.as_deref() {
            Ok(root) => {
                let local = self.search.redirected.as_deref().map(Path::new);
                let other = local.and_then(|local| originals::redirected(root, local));
                originals::find(root, other.as_deref(), self.profile)
            }
            Err(_) => Vec::new(),
        };
        let named = [&self.search.save, &self.wanted].into_iter().flatten();
        for given in named.filter(|_| self.root.is_ok()) {
            self.originals.retain(|one| one.path != *given);
            self.originals.insert(0, Original::of(given, self.profile));
        }
        self.of_the_original &= !self.originals.is_empty();
        let mut all = self.originals.iter();
        self.chosen_original = all
            .position(|one| one.about.is_ok())
            .or((!self.originals.is_empty()).then_some(0));
        self.first_original = page_of(self.chosen_original, self.originals.len());
    }

    pub fn originals(&self) -> &[Original] {
        &self.originals
    }

    /// The save that was looked into, while the screen shows what is said of it.
    pub fn page(&self) -> Option<&Page> {
        self.page.as_ref()
    }

    pub fn games(&self) -> &[Game] {
        &self.games
    }

    pub fn chosen(&self) -> Option<&Game> {
        self.games.get(self.chosen?)
    }

    pub fn quitting(&self) -> bool {
        self.quitting
    }

    /// What was started and is still to be opened.
    pub fn opening(&self) -> Option<Choice> {
        self.opening
    }

    /// Window pixels of a layout rectangle: the 4:3 board in the middle.
    fn place(&self, [x, y, w, h]: [i64; 4]) -> Rect {
        let scale = self.board.w / 800.0;
        let left = (f64::from(self.width) - self.board.w) / 2.0;
        let top = (f64::from(self.height) - self.board.h) / 2.0;
        let at = |from: f64, v: i64| (from + v as f64 * scale).round() as i64;
        let (x0, y0) = (at(left, x), at(top, y));
        Rect {
            x: x0,
            y: y0,
            w: at(left, x + w) - x0,
            h: at(top, y + h) - y0,
        }
    }

    /// Whether a new game of the offered scenario has a level of difficulty: all with goods
    /// of their own do, where it costs money.
    fn has_level(&self) -> bool {
        OFFERS[self.offer].map != SCENARIO
    }

    /// Whether the bot can play the map that is proposed.
    fn bot_can(&self) -> bool {
        let map = self
            .stage()
            .map_or(OFFERS[self.offer].map, |stage| stage.map);
        !matches!(map, SCENARIO | BY_ORDERS)
    }

    /// Whether a new game begins with the bot beside the player.
    pub fn with_the_bot(&self) -> bool {
        self.with_the_bot && self.bot_can()
    }

    /// Where it is said who plays, and in how few words.
    fn who_plays(&self) -> ([i64; 4], String) {
        let with = self.with_the_bot();
        let [_, y, _, h] = YEAR;
        if self.has_level() && self.computer_player_limit == 0 {
            let words = match (self.bot_can(), with) {
                (false, _) => "The bot cannot play it",
                (true, true) => "Play with the bot: yes",
                (true, false) => "Play with the bot: no",
            };
            return (WHO_BY_LEVEL, words.to_string());
        }
        if self.open_years().is_some() {
            let words = match (self.bot_can(), with) {
                (false, _) => "No bot here",
                (true, true) => "With bot: yes",
                (true, false) => "With bot: no",
            };
            let [who_x, _, who_w, _] = WHO_BY_YEAR;
            return ([who_x, y + h + 3, who_w, h], words.to_string());
        }
        let words = match (self.bot_can(), with) {
            (false, _) => "You play alone: the bot cannot play this map",
            (true, true) => "Play with the bot: yes",
            (true, false) => "Play with the bot: no",
        };
        let rows = i64::from(self.has_level());
        let [x, y, w, h] = LEVEL_ALONE;
        ([x, y + rows * (h + 3), w, h], words.to_string())
    }

    /// Leave room above New for the level and the optional seats, below the campaign.
    fn setup_offset(&self) -> i64 {
        let rows = i64::from(self.has_level()) + i64::from(self.open_years().is_some());
        // Who plays has a row of its own where neither has room beside it.
        let beside = self.has_level() && self.computer_player_limit == 0;
        let own = !beside && self.open_years().is_none();
        let rows = rows + i64::from(own);
        rows * (LEVEL[3] + 3)
    }

    fn saved_panel(&self) -> [i64; 4] {
        let [x, y, w, h] = PANEL;
        let offset = self.setup_offset();
        [x, y + offset, w, h - offset]
    }

    /// Every target that is shown, as it is drawn and hit.
    pub fn targets(&self) -> Vec<Placed> {
        if matches!(self.opening, Some(Choice::Continue(_))) {
            // A long game takes its time, and the player may think better of it.
            return vec![Placed {
                target: Target::Back,
                rect: self.place(BACK_FROM_OPENING),
                label: "Back".to_string(),
                detail: String::new(),
                enabled: true,
            }];
        }
        if self.opening.is_some() {
            return Vec::new();
        }
        if let Some(page) = &self.page {
            return self.targets_of_a_page(page);
        }
        if let Some(wins) = &self.wins {
            return self.targets_of_the_wins(wins);
        }
        if self.campaign.is_some() {
            return self.targets_of_the_campaign();
        }
        if self.choosing {
            return self.targets_of_the_offers();
        }
        if let Some((_, chosen)) = self.sandbox {
            return self.targets_of_a_sandbox(chosen);
        }
        let ready = self.root.is_ok() && self.shelf.is_some();
        let placed = |target, rect, label: &str, detail: String, enabled| Placed {
            target,
            rect: self.place(rect),
            label: label.to_string(),
            detail,
            enabled,
        };
        let offer = OFFERS[self.offer];
        let setup = |[x, y, w, h]: [i64; 4]| [x, y + self.setup_offset(), w, h];
        let continued = match self.chosen() {
            None => "No saved game yet".to_string(),
            Some(Game {
                about: Ok(about),
                state,
                ..
            }) => match state {
                Some(title) => format!("From \"{title}\", {}", about.date),
                None => about.words(),
            },
            Some(game) => format!("{} cannot be opened", game.pair.name),
        };
        let mut targets = vec![
            placed(
                Target::New,
                setup(NEW),
                &format!("Play {}", offer.map),
                match self.with_the_bot() {
                    true => "The bot sits beside you and proposes".to_string(),
                    false => offer.words(self.profile),
                },
                ready,
            ),
            placed(
                Target::Another,
                setup(ANOTHER),
                "Other",
                "scenario".to_string(),
                ready,
            ),
            placed(
                Target::Sandbox,
                setup(if self.has_level() {
                    SANDBOX_ALONE
                } else {
                    SANDBOX
                }),
                "Play sandbox",
                match self.has_level() {
                    true => "free building",
                    false => "Building is free",
                }
                .to_string(),
                ready,
            ),
            placed(
                Target::Bot,
                setup(if self.has_level() { BOT_BESIDE } else { BOT }),
                "Watch the bot",
                match offer.map {
                    // Its one train and its own fares are not what the bot knows.
                    SCENARIO => "in another scenario".to_string(),
                    BY_ORDERS => "another map".to_string(),
                    _ => "plays it".to_string(),
                },
                ready && !matches!(offer.map, SCENARIO | BY_ORDERS),
            ),
            placed(
                Target::Number,
                setup(NUMBER),
                match self.number.as_str() {
                    "" => "any",
                    number => number,
                },
                "game no.".to_string(),
                ready && !matches!(offer.map, SCENARIO | BY_ORDERS),
            ),
            match self.of_the_original {
                false => placed(
                    Target::Continue,
                    setup(CONTINUE),
                    "Continue",
                    continued,
                    ready && self.chosen.is_some(),
                ),
                true => {
                    let one = self.chosen_original.and_then(|at| self.originals.get(at));
                    let about = one.map(|one| match &one.about {
                        Ok(about) => about.clone(),
                        Err(why) => format!("{}: {why}", one.name),
                    });
                    placed(
                        Target::Look,
                        setup(LOOK),
                        "Go on from this save",
                        about.unwrap_or_default(),
                        ready && one.is_some(),
                    )
                }
            },
        ];
        if !self.of_the_original {
            targets.push(placed(
                Target::Watch,
                setup(WATCH),
                "Watch",
                "it again".to_string(),
                ready && self.chosen.is_some(),
            ));
        }
        if self.has_level() {
            let rect = match self.computer_player_limit {
                0 => LEVEL_BESIDE,
                _ => LEVEL,
            };
            let label = format!("Level: {}", self.level.name());
            targets.push(placed(Target::Level, rect, &label, String::new(), ready));
        }
        let (rect, words) = self.who_plays();
        targets.push(placed(
            Target::WithTheBot,
            rect,
            &words,
            String::new(),
            ready && self.bot_can(),
        ));
        if self.computer_player_limit > 0 {
            targets.extend([
                placed(
                    Target::FewerComputerPlayers,
                    FEWER_COMPUTER_PLAYERS,
                    "Fewer",
                    String::new(),
                    self.computer_players > 0,
                ),
                placed(
                    Target::MoreComputerPlayers,
                    MORE_COMPUTER_PLAYERS,
                    "More",
                    String::new(),
                    self.computer_players < self.computer_player_limit,
                ),
            ]);
        }
        if self.has_level() {
            let rules = "rules".to_string();
            let rect = setup(SANDBOX_RULES);
            targets.push(placed(Target::SandboxRules, rect, "Year", rules, ready));
        }
        if let Some(years) = self.open_years() {
            let of = |[x, y, w, h]: [i64; 4]| [x, y + h + 3, w, h];
            let (earlier, later) = (of(EARLIER), of(LATER));
            let none = String::new;
            targets.extend([
                placed(
                    Target::Earlier,
                    earlier,
                    "Earlier",
                    none(),
                    self.year > years.least,
                ),
                placed(
                    Target::Later,
                    later,
                    "Later",
                    none(),
                    self.year < years.most,
                ),
            ]);
        }
        let [x, y, w, _] = self.saved_panel();
        let (first, count) = self.listed();
        let bar = self.scrollbar();
        let row_wide = w - 8 - if bar.is_some() { BAR + 4 } else { 0 };
        if self.of_the_original {
            for (row, index) in (first..count).take(PAGE).enumerate() {
                let one = &self.originals[index];
                let detail = match &one.about {
                    Ok(about) => about.clone(),
                    Err(why) => why.clone(),
                };
                let rect = [x + 4, y + ROWS_INSET + row as i64 * ROW, row_wide, ROW];
                targets.push(placed(
                    Target::Original(index),
                    rect,
                    &one.name,
                    detail,
                    true,
                ));
            }
        }
        if !self.originals.is_empty() {
            targets.push(placed(
                Target::Games,
                [x + 4, y + 4, 92, 22],
                "Saved games",
                String::new(),
                true,
            ));
            targets.push(placed(
                Target::Originals,
                [x + 100, y + 4, 118, 22],
                "Original saves",
                String::new(),
                true,
            ));
        }
        let ours = if self.of_the_original { 0 } else { count };
        for (row, index) in (first..ours).take(PAGE).enumerate() {
            let game = &self.games[index];
            let (label, detail) = match &game.about {
                Ok(about) => (
                    {
                        let title = game.state.as_ref().map(|title| format!("\"{title}\""));
                        let campaign = title.is_none() && game.pair.is_of_the_campaign();
                        let whose = match (game.bot, game.played) {
                            (Some(number), _) => Some(format!("bot {number}")),
                            (None, Played::Together) => Some("together".to_string()),
                            (None, Played::Bot) => Some("partly the bot's".to_string()),
                            (None, Played::Alone) => None,
                        };
                        let parts = [
                            title,
                            Some(about.scenario.clone()),
                            campaign.then(|| "campaign".to_string()),
                            whose,
                            Some(about.date.clone()),
                        ];
                        parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
                    },
                    about.outcome.clone(),
                ),
                Err(_) => (game.pair.name.clone(), "cannot be opened".to_string()),
            };
            let rect = [x + 4, y + ROWS_INSET + row as i64 * ROW, row_wide, ROW];
            targets.push(placed(Target::Game(index), rect, &label, detail, true));
        }
        targets.extend(self.arrows(bar));
        targets.push(placed(
            Target::Drawing,
            DRAWING,
            GRAPHICS,
            self.draws().to_string(),
            true,
        ));
        targets.push(placed(
            Target::Edition,
            EDITION,
            edition::name(self.profile),
            "change version".to_string(),
            true,
        ));
        targets.push(placed(Target::Quit, QUIT, "Quit", String::new(), true));
        targets.push(placed(
            Target::Campaign,
            CAMPAIGN,
            &self.campaign_words(),
            String::new(),
            ready,
        ));
        targets.push(placed(
            Target::Wins,
            WINS,
            "Recorded",
            "to watch".to_string(),
            self.root.is_ok(),
        ));
        targets
    }

    /// Which of [`OFFERS`] a new game would be.
    pub fn offered(&self) -> usize {
        self.offer
    }

    /// The scenarios by their names, down the one column and then the other.
    fn targets_of_the_offers(&self) -> Vec<Placed> {
        let placed = |target, rect, label: &str, detail: &str| Placed {
            target,
            rect: self.place(rect),
            label: label.to_string(),
            detail: detail.to_string(),
            enabled: true,
        };
        let mut sorted: Vec<usize> = (0..OFFERS.len()).collect();
        sorted.sort_by_key(|index| OFFERS[*index].map);
        let [x, _, w, _] = PAGE_OF_A_SAVE;
        let wide = (w - 12) / 2;
        let rows = sorted.into_iter().enumerate().map(|(nth, index)| {
            let (column, row) = ((nth / OFFER_ROWS) as i64, (nth % OFFER_ROWS) as i64);
            let rect = [
                x + 6 + column * wide,
                FIRST_OFFER + row * OFFER_ROW,
                wide,
                OFFER_ROW,
            ];
            placed(Target::Offer(index), rect, OFFERS[index].map, "")
        });
        let mut targets: Vec<Placed> = rows.collect();
        targets.push(placed(Target::Back, BACK_FROM_OFFERS, "Back", ""));
        targets.push(placed(Target::Quit, QUIT, "Quit", ""));
        targets
    }

    /// The year and the rules of the sandbox whose page is open.
    pub fn sandbox(&self) -> Option<(u32, Sandbox)> {
        self.sandbox
    }

    fn targets_of_a_sandbox(&self, chosen: Sandbox) -> Vec<Placed> {
        let year = self.sandbox.map_or(0, |(year, _)| year);
        let placed = |target, rect, label: &str, detail: &str, enabled| Placed {
            target,
            rect: self.place(rect),
            label: label.to_string(),
            detail: detail.to_string(),
            enabled,
        };
        let StartYears {
            least,
            most,
            proposed,
        } = StartYears::SANDBOX;
        let [x, _, w, _] = PAGE_OF_A_SAVE;
        let mut targets = vec![
            placed(
                Target::Earlier,
                SANDBOX_EARLIER,
                "Earlier",
                "",
                year > least,
            ),
            placed(Target::Later, SANDBOX_LATER, "Later", "", year < most),
        ];
        let named = |target, rect, year: u32, words: &str| {
            placed(target, rect, &format!("{year}: {words}"), "", true)
        };
        let usual = Target::Year(proposed);
        targets.push(named(usual, USUAL_YEAR, proposed, "as usual"));
        if let Some(own) = self.years.map(|years| years.proposed) {
            if own != proposed {
                targets.push(named(Target::Year(own), OWN_YEAR, own, "the map's"));
            }
        }
        let boxes = [
            (Target::AnyLocomotive, ANY_LOCOMOTIVE, chosen.any_locomotive),
            (Target::Breakdowns, BREAKDOWNS, chosen.breakdowns),
            (Target::NoGrowth, NO_GROWTH, chosen.no_growth),
        ];
        for (nth, (target, words, set)) in boxes.into_iter().enumerate() {
            let rect = [x + MARGIN, FIRST_BOX + nth as i64 * 26, w - 2 * MARGIN, 26];
            let state = if set { "yes" } else { "no" };
            targets.push(placed(target, rect, words, state, true));
        }
        targets.push(placed(Target::BeginSandbox, BEGIN, "Start", "", true));
        targets.push(placed(Target::Back, BACK, "Back", "", true));
        targets.push(placed(Target::Quit, QUIT, "Quit", "", true));
        targets
    }

    /// The recorded games that were found, while their page is open.
    pub fn wins(&self) -> Option<&Wins> {
        self.wins.as_ref()
    }

    fn targets_of_the_wins(&self, wins: &Wins) -> Vec<Placed> {
        let placed = |target, rect, label: &str, detail: &str| Placed {
            target,
            rect: self.place(rect),
            label: label.to_string(),
            detail: detail.to_string(),
            enabled: true,
        };
        let [x, _, w, _] = PAGE_OF_A_SAVE;
        let bar = self.scrollbar();
        let row_wide = w - 12 - if bar.is_some() { BAR + 4 } else { 0 };
        let mut targets: Vec<Placed> = (wins.shown().enumerate())
            .map(|(row, (index, one))| {
                let [label, detail] = crate::wins::row(one);
                let rect = [x + 6, FIRST_WIN + row as i64 * ROW, row_wide, ROW];
                placed(Target::Win(index), rect, &label, &detail)
            })
            .collect();
        targets.extend(self.arrows(bar));
        if wins.chosen().is_some() {
            targets.push(placed(Target::WatchWin, BEGIN, "Watch", ""));
        }
        targets.push(placed(Target::Back, BACK, "Back", ""));
        let version = edition::name(self.profile);
        targets.push(placed(Target::Edition, EDITION, version, "change version"));
        targets.push(placed(Target::Quit, QUIT, "Quit", ""));
        targets
    }

    /// Who was asked to draw the 3D view; `None` for by itself.
    pub fn renderer(&self) -> Option<Renderer> {
        self.renderer
    }

    fn draws(&self) -> &'static str {
        match self.renderer {
            Some(Renderer::Cpu) => "processor",
            _ => "automatic",
        }
    }

    /// The bar of the list that is open, where it has more games than show.
    pub fn scrollbar(&self) -> Option<Bar> {
        if let Some(wins) = &self.wins {
            let [x, _, w, _] = PAGE_OF_A_SAVE;
            let high = wins::ROWS as i64 * ROW;
            let place = self.place([x + w - 6 - BAR, FIRST_WIN, BAR, high]);
            return Bar::new(Roll::Games, &self.board, place, wins.rows());
        }
        let other = self.page.is_some() || self.campaign.is_some() || self.choosing;
        let other = other || self.sandbox.is_some();
        if other || self.opening.is_some() {
            return None;
        }
        let [x, y, w, _] = self.saved_panel();
        let (first, count) = self.listed();
        let place = [x + w - 4 - BAR, y + ROWS_INSET, BAR, PAGE as i64 * ROW];
        let place = self.place(place);
        Bar::new(Roll::Games, &self.board, place, [first, PAGE, count])
    }

    /// Its arrows that lead somewhere.
    fn arrows(&self, bar: Option<Bar>) -> Vec<Placed> {
        let Some(bar) = bar else {
            return Vec::new();
        };
        let ways = [
            (false, Target::Newer, "Newer"),
            (true, Target::Older, "Older"),
        ];
        let ways = ways.into_iter().filter(|(down, ..)| bar.leads(*down));
        // Their words are for the log: what is drawn is the arrow.
        ways.map(|(down, target, label)| Placed {
            target,
            rect: bar.arrow(down),
            label: label.to_string(),
            detail: String::new(),
            enabled: true,
        })
        .collect()
    }

    /// Shows the open list from one of its games on, no further than its end.
    fn show_from(&mut self, first: usize) {
        if let Some(wins) = &mut self.wins {
            let [_, shown, all] = wins.rows();
            return wins.show_from(first.min(all.saturating_sub(shown)));
        }
        let first = first.min(self.listed().1.saturating_sub(PAGE));
        match self.of_the_original {
            true => self.first_original = first,
            false => self.first = first,
        }
    }

    /// The first of the list's page, and how many the list has.
    fn listed(&self) -> (usize, usize) {
        match self.of_the_original {
            true => (self.first_original, self.originals.len()),
            false => (self.first, self.games.len()),
        }
    }

    fn targets_of_a_page(&self, page: &Page) -> Vec<Placed> {
        let placed = |target, rect, label: &str, detail: &str| Placed {
            target,
            rect: self.place(rect),
            label: label.to_string(),
            detail: detail.to_string(),
            enabled: true,
        };
        let mut targets = Vec::new();
        if page.look.is_ok() {
            targets.push(placed(Target::Begin, BEGIN, "Begin", ""));
        }
        targets.push(placed(Target::Back, BACK, "Back", ""));
        let version = edition::name(self.profile);
        targets.push(placed(Target::Drawing, DRAWING, GRAPHICS, self.draws()));
        targets.push(placed(Target::Edition, EDITION, version, "change version"));
        targets.push(placed(Target::Quit, QUIT, "Quit", ""));
        targets
    }

    pub fn rect_of(&self, target: Target) -> Option<Rect> {
        self.targets()
            .into_iter()
            .find(|placed| placed.target == target)
            .map(|placed| placed.rect)
    }

    /// What is held down.
    pub fn pressed(&self) -> Option<Target> {
        self.pressed.flatten()
    }

    /// The wheel, and what the pointer does to the bar's plate and beside it. Whether it is
    /// the bar's alone.
    fn roll(&mut self, poll: &Poll) -> bool {
        let Some(bar) = self.scrollbar() else {
            self.rolling = None;
            return false;
        };
        let at = poll.pointer.position;
        let at = at.map(|(x, y)| (f64::from(x), f64::from(y)));
        if poll.pointer.wheel != 0.0 {
            self.show_from(match poll.pointer.wheel > 0.0 {
                true => bar.first.saturating_sub(1),
                false => bar.first + 1,
            });
        }
        let (true, Some((x, y))) = (poll.pointer.primary, at) else {
            return self.rolling.take().is_some();
        };
        if let Some(under) = self.rolling {
            if let Some(under) = under {
                self.show_from(bar.first_at(y - under));
            }
            return true;
        }
        if self.pressed.is_some() || !bar.track().contains(x, y) {
            return false;
        }
        self.hover = None;
        self.rolling = Some(match bar.press(y) {
            Ok(first) => {
                self.show_from(first);
                None
            }
            Err(under) => Some(under),
        });
        true
    }

    /// Answers a poll of the window: a click is a press and a release over
    /// the same target. While a game is being opened nothing is clicked but the way back.
    pub fn route(&mut self, poll: &Poll) {
        if self.roll(poll) {
            return;
        }
        let targets = self.targets();
        let over = poll.pointer.position.and_then(|(x, y)| {
            targets
                .iter()
                .filter(|placed| placed.enabled)
                .find(|placed| placed.rect.contains(f64::from(x), f64::from(y)))
                .map(|placed| placed.target)
        });
        self.hover = over;
        if poll.pointer.primary {
            self.pressed.get_or_insert(over);
            return;
        }
        // A click ends over the target it began on.
        let Some(target) = self.pressed.take().flatten() else {
            return;
        };
        if over != Some(target) {
            return;
        }
        if !matches!(target, Target::Newer | Target::Older | Target::Another) {
            self.failure = None;
        }
        match target {
            Target::New => self.opening = Some(Choice::New { costs: true }),
            Target::Another => {
                self.choosing = true;
            }
            Target::Campaign => self.show_the_campaign(),
            Target::Stage(index) => {
                if let Some(museum) = &mut self.campaign {
                    museum.chosen = index;
                }
            }
            Target::Play => self.opening = Some(Choice::Campaign),
            Target::Offer(index) => {
                (self.offer, self.choosing) = (index, false);
                self.reset_computer_players();
            }
            Target::Level => {
                // The campaign has no Expert.
                let count = Level::ALL.len() - usize::from(self.campaign.is_some());
                let next = (self.level.number() as usize + 1) % count;
                self.level = Level::ALL[next];
            }
            Target::WithTheBot => self.change_who_plays(),
            Target::FewerComputerPlayers => self.computer_players -= 1,
            Target::MoreComputerPlayers => self.computer_players += 1,
            // *Go West!* keeps the kind it was released with, its goal included.
            Target::Sandbox if !self.has_level() => {
                self.opening = Some(Choice::New { costs: false });
            }
            Target::Sandbox => {
                let (year, chosen) = (StartYears::SANDBOX.proposed, Sandbox::default());
                self.opening = Some(Choice::Sandbox { year, chosen });
            }
            Target::SandboxRules => {
                self.sandbox = Some((StartYears::SANDBOX.proposed, Sandbox::default()));
            }
            Target::BeginSandbox => {
                let begins = |(year, chosen)| Choice::Sandbox { year, chosen };
                self.opening = self.sandbox.map(begins);
            }
            Target::AnyLocomotive | Target::Breakdowns | Target::NoGrowth => {
                if let Some((_, chosen)) = &mut self.sandbox {
                    let one = match target {
                        Target::AnyLocomotive => &mut chosen.any_locomotive,
                        Target::Breakdowns => &mut chosen.breakdowns,
                        _ => &mut chosen.no_growth,
                    };
                    *one = !*one;
                }
            }
            Target::Earlier | Target::Later => {
                let later = target == Target::Later;
                match (&mut self.sandbox, self.years) {
                    (Some((year, _)), _) => *year = StartYears::SANDBOX.step(*year, later),
                    (None, Some(years)) => self.year = years.step(self.year, later),
                    _ => {}
                }
            }
            Target::Year(named) => {
                if let Some((year, _)) = &mut self.sandbox {
                    *year = named;
                }
            }
            Target::Bot => {
                let seed = self.number.parse().unwrap_or_else(|_| any_seed());
                self.opening = Some(Choice::Bot { seed });
            }
            Target::Number => self.number.clear(),
            Target::Continue => self.opening = self.chosen.map(Choice::Continue),
            Target::Watch => self.opening = self.chosen.map(Choice::Watch),
            Target::Game(index) => self.chosen = Some(index),
            Target::Games => self.of_the_original = false,
            Target::Originals => self.of_the_original = true,
            Target::Original(index) => self.chosen_original = Some(index),
            Target::Look => self.opening = self.chosen_original.map(Choice::Look),
            Target::Begin => self.opening = Some(Choice::Begin),
            Target::Back if self.opening.is_some() => {
                self.opening = None;
                if let Some(working) = &mut self.working {
                    working.wait_again();
                }
            }
            Target::Wins => {
                let shelf = self.all.as_ref().map(|shelf| shelf.dir().to_path_buf());
                self.wins = Some(Wins::look(shelf));
            }
            Target::Win(index) => {
                if let Some(wins) = &mut self.wins {
                    wins.choose(index);
                }
            }
            Target::WatchWin => {
                let other = self.wins.as_ref();
                let other = other.and_then(|wins| wins.other_version(self.profile));
                match other {
                    Some(why) => self.failure = Some(why),
                    None => self.opening = Some(Choice::Win),
                }
            }
            Target::Back if self.page.is_none() => {
                (self.wins, self.campaign, self.choosing) = (None, None, false);
                self.sandbox = None;
            }
            Target::Back => (self.page, self.wanted) = (None, None),
            Target::Newer | Target::Older => {
                if let Some(bar) = self.scrollbar() {
                    self.show_from(match target {
                        Target::Newer => bar.first.saturating_sub(1),
                        _ => bar.first + 1,
                    });
                }
            }
            Target::Edition => self.opening = Some(Choice::Edition(edition::next(self.profile))),
            Target::Drawing => {
                let processor = self.renderer != Some(Renderer::Cpu);
                self.renderer = processor.then_some(Renderer::Cpu);
                Remembered::beside(self.all.as_ref()).keep(processor);
            }
            Target::Quit => self.quitting = true,
        }
    }

    /// Does what was started, once the window has shown that it is being
    /// done: `None` when nothing was, or when it failed, which the screen
    /// then explains. A pair that cannot be opened stays as it is.
    pub fn open(&mut self, play: Play) -> Option<Started> {
        self.go_on(play, true)
    }

    /// The same, but it does not wait for a game that is being worked out: call it with each
    /// frame until [`Launcher::opening`] is `None` or a game started.
    pub fn go_on_opening(&mut self, play: Play) -> Option<Started> {
        self.go_on(play, false)
    }

    /// Begins to work out the game that *Continue* offers, while the player looks at the
    /// screen: from its files alone, on one core. Call it with each frame. What was begun is
    /// let go as soon as another game is chosen.
    pub fn begin_early(&mut self) {
        if self.opening.is_some() {
            return;
        }
        let offered = self.chosen().filter(|game| game.about.is_ok());
        let offered = offered.filter(|_| !self.of_the_original && self.page.is_none());
        let offered = offered.map(|game| game.pair.clone());
        let wanted = offered.zip(self.root.as_ref().ok().cloned());
        let Some((pair, root)) = wanted else {
            self.working = None;
            return;
        };
        let begun = self.working.as_ref();
        if !begun.is_some_and(|one| one.is_of(&pair, &root, self.profile)) {
            self.working = Some(Working::on(&pair, &root, self.profile, true));
        }
    }

    /// How far the game that is opened has come, from 0 to 1, and in which year it is.
    pub fn so_far(&self) -> Option<(f64, Option<u32>)> {
        self.opening?;
        Some(self.working.as_ref()?.progress.so_far())
    }

    fn go_on(&mut self, play: Play, wait: bool) -> Option<Started> {
        let choice = self.opening?;
        if let Choice::Continue(index) = choice {
            // What is offered was perhaps begun already. Now it may use the whole machine.
            let pair = self.games.get(index).map(|game| game.pair.clone());
            if let (Some(pair), Ok(root)) = (pair, &self.root) {
                let begun = self.working.take();
                let begun = begun.filter(|one| one.is_of(&pair, root, self.profile));
                let mut one =
                    begun.unwrap_or_else(|| Working::on(&pair, root, self.profile, false));
                if let Err(refusal) = one.ask() {
                    self.failure = Some(explain(&refusal));
                    (self.opening, self.pressed) = (None, None);
                    one.wait_again();
                    self.working = Some(one);
                    return None;
                }
                let done = wait || one.done();
                self.working = Some(one);
                if !done {
                    return None;
                }
            }
        } else {
            self.working = None;
        }
        self.opening = None;
        self.pressed = None;
        if let Choice::Edition(profile) = choice {
            // The save that was looked into is looked into again, for the other version.
            let shown = self.page.take().map(|page| page.original.path);
            self.wanted = shown.or(self.wanted.take());
            self.change(profile, play.boxes);
            let mut all = self.originals.iter();
            let place = all.position(|one| Some(&one.path) == self.wanted.as_ref());
            if let Some(place) = place {
                self.of_the_original = true;
                self.opening = Some(Choice::Look(place));
            }
            return None;
        }
        if let Choice::Look(index) = choice {
            self.look_into(index);
            return None;
        }
        let play = Play {
            profile: self.profile,
            ..play
        };
        if let Choice::Watch(_) | Choice::Win | Choice::Bot { .. } = choice {
            let shown = match choice {
                Choice::Bot { seed } => self.show_the_bot(seed, play),
                Choice::Watch(index) => self.show(index, play),
                Choice::Win => self.show_the_win(play),
                _ => return None,
            };
            match shown {
                Ok(shown) => self.shown = Some(shown),
                Err(refusal) => {
                    self.list();
                    self.failure = Some(explain(&refusal));
                }
            }
            return None;
        }
        match self.begin(choice, play) {
            Ok(started) => Some(started),
            Err(failure) => {
                if matches!(
                    choice,
                    Choice::New { .. } | Choice::Sandbox { .. } | Choice::Campaign | Choice::Begin
                ) {
                    self.list();
                }
                self.failure = Some(failure);
                None
            }
        }
    }

    /// Figures that are typed on the screen make the number of the bot's next game, and
    /// `None` takes the last one back.
    pub fn type_number(&mut self, figure: Option<u8>) {
        if self.opening.is_some() || self.page.is_some() {
            return;
        }
        match figure {
            None => {
                self.number.pop();
            }
            Some(figure) if figure <= 9 && self.number.len() < FIGURES => {
                self.number.push(char::from(b'0' + figure));
            }
            Some(_) => {}
        }
    }

    /// Where games are kept, and the installation, for a watched game that is taken over.
    pub fn places(&self) -> Option<(Shelf, PathBuf)> {
        self.shelf.clone().zip(self.root.clone().ok())
    }

    /// The game that was opened to be watched, once.
    pub fn take_shown(&mut self) -> Option<Shown> {
        self.shown.take()
    }

    fn show(&self, index: usize, play: Play) -> Result<Shown, String> {
        let game = self.games.get(index).ok_or("There is no such game.")?;
        let (checkpoint, log) = (game.pair.checkpoint.clone(), game.pair.log.clone());
        let root = Some(self.root.clone()?);
        let skin = Rc::clone(&self.skin);
        let (chrome, host, watch) = watch::open(checkpoint, log, root, skin, play)?;
        let name = match (&game.about, game.bot) {
            (Ok(about), Some(number)) => format!("{}, bot {number}", about.scenario),
            (Ok(about), None) => about.scenario.clone(),
            (Err(_), _) => game.pair.name.clone(),
        };
        Ok(Shown {
            chrome,
            host,
            watch: watch.named(name),
            pair: None,
        })
    }

    fn show_the_win(&self, play: Play) -> Result<Shown, String> {
        let win = self.wins.as_ref().and_then(Wins::chosen);
        let win = win.ok_or("There is no such game.")?;
        let root = Some(self.root.clone()?);
        let (chrome, host, watch) = watch::open_any(&win.path, root, Rc::clone(&self.skin), play)?;
        let [name, _] = crate::wins::row(win);
        Ok(Shown {
            chrome,
            host,
            watch: watch.named(name),
            pair: None,
        })
    }

    fn show_the_bot(&self, seed: u64, play: Play) -> Result<Shown, String> {
        let shelf = self.shelf.as_ref();
        let shelf = shelf.ok_or("There is no folder for saved games.")?;
        let setup = Setup {
            map: OFFERS[self.offer].map,
            level: self.level,
            computer_players: self.computer_players,
            start_year: self.chosen_year(),
            seed,
        };
        shelf.let_the_bot_play(&self.root.clone()?, setup, Rc::clone(&self.skin), play)
    }

    /// Tries what a game begun from a save would be, and says it on a page of its own.
    fn look_into(&mut self, index: usize) {
        let Some(original) = self.originals.get(index).cloned() else {
            return;
        };
        self.chosen_original = Some(index);
        let look = match &self.root {
            Ok(root) => original.look(root, self.profile),
            Err(missing) => Err(missing.clone()),
        };
        self.page = Some(Page { original, look });
    }

    fn begin(&mut self, choice: Choice, play: Play) -> Result<Started, String> {
        let root = self.root.clone()?;
        let state = match choice {
            Choice::Continue(index) => self.games.get(index).is_some_and(|one| one.state.is_some()),
            _ => false,
        };
        // A state that was kept under a name is played as a game of its own.
        let own = |pair: Pair, host: &mut SessionHost| match (state, &self.shelf) {
            (true, Some(shelf)) => shelf.begin_from(&pair, &root, host),
            _ => Ok(pair),
        };
        if let (Choice::Continue(_), Some(worked)) = (choice, self.working.take()) {
            let (pair, seen) = (worked.pair.clone(), worked.seen.clone());
            let opened = worked.keep().map_err(|refusal| explain(&refusal))?;
            let known = (seen.take(), diary::beside(&pair.checkpoint));
            let (chrome, mut host) = prepare_opened(opened, known, Rc::clone(&self.skin), play)
                .map_err(|refusal| explain(&refusal))?;
            let pair = own(pair, &mut host)?;
            let _ = pair.note(host.session());
            return Ok(Started { chrome, host, pair });
        }
        let pair = match choice {
            Choice::New { costs } => {
                let choices = Choices {
                    computer_players: if costs { self.computer_players } else { 0 },
                    level: Some(self.level),
                    start_year: self.chosen_year().filter(|_| costs),
                    ..Choices::default()
                };
                let map = OFFERS[self.offer].map;
                let shelf = self.shelf.as_ref();
                let shelf = shelf.ok_or("There is no folder for saved games.")?;
                let pair = shelf.create_with(&root, map, costs, SEED, choices)?;
                if costs && self.with_the_bot() {
                    // The window finds the bot there from the first day.
                    pair.keep_beside(Some(""));
                }
                pair
            }
            Choice::Sandbox { year, chosen } => {
                let map = OFFERS[self.offer].map;
                let shelf = self.shelf.as_ref();
                let shelf = shelf.ok_or("There is no folder for saved games.")?;
                shelf.create_a_sandbox(&root, map, Some(year), chosen)?
            }
            Choice::Campaign => {
                let stage = self.stage().ok_or("There is no such map.")?;
                let shelf = self.shelf.as_ref();
                let shelf = shelf.ok_or("There is no folder for saved games.")?;
                let choices = Choices {
                    level: Some(self.level),
                    ..Choices::default()
                };
                let pair = shelf.create_with(&root, stage.map, true, SEED, choices)?;
                pair.sign_for_the_campaign()?;
                if self.with_the_bot() {
                    pair.keep_beside(Some(""));
                }
                pair
            }
            Choice::Continue(index) => self
                .games
                .get(index)
                .ok_or("There is no such game.")?
                .pair
                .clone(),
            Choice::Begin => {
                let page = self.page.as_ref();
                let looked = page.and_then(|page| Some((&page.original, page.look.as_ref().ok()?)));
                let (original, look) = looked.ok_or("There is no such save.")?;
                let shelf = self.shelf.as_ref();
                shelf
                    .ok_or("There is no folder for saved games.")?
                    .take_over(&root, original, look)?
            }
            Choice::Look(_)
            | Choice::Edition(_)
            | Choice::Watch(_)
            | Choice::Win
            | Choice::Bot { .. } => return Err("There is no such game.".to_string()),
        };
        let (chrome, mut host) = prepare(
            pair.checkpoint.clone(),
            pair.log.clone(),
            Some(root.clone()),
            Rc::clone(&self.skin),
            play,
        )
        .map_err(|refusal| explain(&refusal))?;
        let pair = own(pair, &mut host)?;
        // Best effort: without a note the next start opens the pair to see.
        let _ = pair.note(host.session());
        Ok(Started { chrome, host, pair })
    }

    /// What the panel says under the list, and in which ink.
    pub fn words(&self) -> (String, Rgb) {
        if self.shelf.is_none() {
            return (
                "There is no folder for saved games. Set RT3_SAVES to one, then start again."
                    .to_string(),
                REFUSED,
            );
        }
        if let Err(missing) = &self.root {
            return (missing.clone(), NOTE);
        }
        if let Some(failure) = &self.failure {
            return (failure.clone(), REFUSED);
        }
        if self.of_the_original {
            return (
                "These are the original's own saved games. They are only read, never changed."
                    .to_string(),
                INK,
            );
        }
        let (words, ink) = self.game_words();
        match edition::outlook(self.profile) {
            Some(caution) if ink == INK => (format!("{caution} {words}"), ink),
            _ => (words, ink),
        }
    }

    /// The same of the chosen game.
    fn game_words(&self) -> (String, Rgb) {
        match self.chosen() {
            None => (
                "A new game starts paused, with its briefing. Quitting saves it.".to_string(),
                INK,
            ),
            Some(Game {
                about: Err(why), ..
            }) => (why.clone(), REFUSED),
            Some(Game {
                state: Some(title),
                about: Ok(about),
                ..
            }) => (
                format!(
                    "You kept \"{title}\" in {}. Continue begins a new game from it, and it stays \
                     as it is.",
                    about.date
                ),
                INK,
            ),
            Some(Game {
                pair,
                about: Ok(about),
                bot,
                played,
                ..
            }) => (
                format!(
                    "{}This game has {} order{} and is kept as {}. Continue opens it paused, as it \
                     was saved. A new game never replaces it.",
                    match (bot, played) {
                        (Some(number), _) => {
                            format!("The bot began it, as its game {number}. ")
                        }
                        (None, Played::Bot) => "The bot played a part of it. ".to_string(),
                        (None, Played::Together) => {
                            "You played it together with the bot. ".to_string()
                        }
                        (None, Played::Alone) => String::new(),
                    },
                    about.orders,
                    if about.orders == 1 { "" } else { "s" },
                    pair.name
                ),
                INK,
            ),
        }
    }

    /// The screen's frame.
    pub fn draw(&self) -> Frame {
        let mut frame = Frame::new(self.width, self.height, WOOD);
        let size = Some((i64::from(self.width), i64::from(self.height)));
        if !self
            .skin
            .image(&mut frame, &self.board, BACKGROUND, (0, 0), size)
        {
            let title = self.place([200, 40, 400, 60]);
            self.centred(&mut frame, Face::Large, "rt3engine", title, NOTE);
        }
        if let Some(choice) = self.opening {
            self.draw_opening(&mut frame, choice);
            return frame;
        }
        if let Some(page) = &self.page {
            self.draw_page(&mut frame, page);
            return frame;
        }
        if let Some(wins) = &self.wins {
            self.draw_wins(&mut frame, wins);
            return frame;
        }
        if let Some(museum) = &self.campaign {
            self.draw_campaign(&mut frame, museum);
            return frame;
        }
        if self.choosing {
            self.draw_offers(&mut frame);
            return frame;
        }
        if let Some((year, chosen)) = self.sandbox {
            self.draw_sandbox(&mut frame, year, chosen);
            return frame;
        }
        if self.open_years().is_some() {
            let [x, y, w, h] = YEAR;
            let line = self.place([x, y + h + 3, w, h]);
            self.felt(&mut frame, line);
            let words = format!("Begins in {}", self.year);
            self.centred(&mut frame, Face::Body, &words, line, NOTE);
        }
        if self.computer_player_limit > 0 {
            let line = self.place(COMPUTER_PLAYERS);
            self.felt(&mut frame, line);
            let words = format!("Computer Players  {}", self.computer_players);
            self.centred(&mut frame, Face::Body, &words, line, NOTE);
        }
        let [x, y, w, h] = self.saved_panel();
        self.felt(&mut frame, self.place([x, y, w, h]));
        let (first, count) = self.listed();
        let heading = match (self.originals.is_empty(), count) {
            // Two buttons stand there.
            (false, _) => "",
            (true, 0) => "No saved games",
            (true, _) => "Saved games, newest first",
        };
        let margin = self.place([0, 0, MARGIN, 0]).w;
        let at = self.place([x + MARGIN, y + 6, w - 2 * MARGIN, ROW]);
        self.left(&mut frame, Face::Body, heading, at, NOTE);
        let (words, ink) = self.words();
        let rows = (count - first).min(PAGE) as i64;
        let top = y + ROWS_INSET + rows * ROW + MARGIN * rows.min(1);
        let mut line = self.place([x + MARGIN, top, w - 2 * MARGIN, y + h - MARGIN / 2 - top]);
        let (bottom, step) = (line.bottom(), self.skin.line(&self.board, Face::Body));
        line.h = step;
        for text in self.wrap(&words, line.w) {
            if line.bottom() > bottom {
                break;
            }
            self.left(&mut frame, Face::Body, &text, line, ink);
            line.y += step;
        }
        for placed in self.targets() {
            match placed.target {
                Target::Game(_) | Target::Original(_) => {
                    self.draw_game(&mut frame, &placed, margin)
                }
                Target::Newer | Target::Older => {}
                _ => self.draw_button(&mut frame, &placed),
            }
        }
        self.draw_bar(&mut frame);
        frame
    }

    /// The bar of the open list, with its arrows.
    fn draw_bar(&self, frame: &mut Frame) {
        let Some(bar) = self.scrollbar() else {
            return;
        };
        bar.draw(frame, &self.skin, &self.board, self.rolling.is_some());
        for (down, target) in [(false, Target::Newer), (true, Target::Older)] {
            if bar.leads(down) {
                let held = self.pressed == Some(Some(target));
                bar.draw_arrow(frame, &self.skin, &self.board, down, held);
            }
        }
    }

    /// The list that a new game's scenario is chosen from.
    fn draw_offers(&self, frame: &mut Frame) {
        let [x, y, w, _] = PAGE_OF_A_SAVE;
        self.felt(frame, self.place(PAGE_OF_A_SAVE));
        let title = self.place([x + MARGIN, y + 6, w - 2 * MARGIN, 34]);
        self.centred(frame, Face::Large, "Scenarios", title, NOTE);
        let margin = self.place([0, 0, MARGIN, 0]).w;
        for placed in self.targets_of_the_offers() {
            match placed.target {
                Target::Offer(_) => self.draw_game(frame, &placed, margin),
                _ => self.draw_button(frame, &placed),
            }
        }
    }

    /// The year and the rules of a new sandbox, and what a sandbox is.
    fn draw_sandbox(&self, frame: &mut Frame, year: u32, chosen: Sandbox) {
        let [x, y, w, _] = PAGE_OF_A_SAVE;
        self.felt(frame, self.place(PAGE_OF_A_SAVE));
        let title = self.place([x + MARGIN, y + 8, w - 2 * MARGIN, 34]);
        let map = format!("{} sandbox", OFFERS[self.offer].map);
        self.centred(frame, Face::Large, &map, title, NOTE);
        let words = format!("Begins in {year}");
        self.centred(frame, Face::Body, &words, self.place(SANDBOX_YEAR), NOTE);
        for placed in self.targets_of_a_sandbox(chosen) {
            match placed.target {
                Target::AnyLocomotive | Target::Breakdowns | Target::NoGrowth => {
                    self.draw_box(frame, &placed);
                }
                _ => self.draw_button(frame, &placed),
            }
        }
        let mut line = self.place([x + MARGIN, FIRST_BOX + 3 * 26 + 12, w - 2 * MARGIN, 0]);
        line.h = self.skin.line(&self.board, Face::Body);
        for (words, ink) in [
            (
                "Building is free, and your company is there from the first day.",
                INK,
            ),
            (
                "The map asks for nothing and tells nothing: there is no medal to win, and \
                 nothing to lose.",
                NOTE,
            ),
            (
                "The three rules can be changed in the game: Esc, Options.",
                INK,
            ),
        ] {
            for text in self.wrap(words, line.w) {
                self.left(frame, Face::Body, &text, line, ink);
                line.y += line.h;
            }
            line.y += line.h / 3;
        }
    }

    /// A box to tick, with its words beside it.
    fn draw_box(&self, frame: &mut Frame, placed: &Placed) {
        let r = placed.rect;
        let size = (r.h * 3 / 5) | 1;
        let tick = Rect {
            y: r.y + (r.h - size) / 2,
            w: size,
            h: size,
            ..r
        };
        fill(frame, tick, FELT_DARK);
        let over = self.hover == Some(placed.target);
        edge(frame, tick, if over { NOTE } else { BRASS });
        if placed.detail == "yes" {
            let in_ = (size / 4).max(2);
            let inner = Rect {
                x: tick.x + in_,
                y: tick.y + in_,
                w: size - 2 * in_,
                h: size - 2 * in_,
            };
            fill(frame, inner, BRASS);
        }
        let words = Rect {
            x: r.x + size * 3 / 2,
            w: r.w - size * 3 / 2,
            ..r
        };
        let ink = if over { NOTE } else { INK };
        self.left(frame, Face::Body, &placed.label, words, ink);
    }

    /// The recorded games, what is to be known of the chosen one, and their buttons.
    fn draw_wins(&self, frame: &mut Frame, wins: &Wins) {
        let [x, y, w, _] = PAGE_OF_A_SAVE;
        self.felt(frame, self.place(PAGE_OF_A_SAVE));
        let title = self.place([x + MARGIN, y + 8, w - 2 * MARGIN, 34]);
        self.centred(frame, Face::Large, "Recorded games", title, NOTE);
        let (words, ink) = match &self.failure {
            Some(why) => (why.clone(), REFUSED),
            None => (wins.words(), INK),
        };
        let rows = wins.shown().count() as i64;
        let top = FIRST_WIN + rows * ROW + MARGIN / 2;
        let mut line = self.place([x + MARGIN, top, w - 2 * MARGIN, 0]);
        line.h = self.skin.line(&self.board, Face::Body);
        for text in self.wrap(&words, line.w) {
            self.left(frame, Face::Body, &text, line, ink);
            line.y += line.h;
        }
        let margin = self.place([0, 0, MARGIN, 0]).w;
        for placed in self.targets_of_the_wins(wins) {
            match placed.target {
                Target::Win(_) => self.draw_game(frame, &placed, margin),
                Target::Newer | Target::Older => {}
                _ => self.draw_button(frame, &placed),
            }
        }
        self.draw_bar(frame);
    }

    /// What a game begun from a save is and is not, so that nobody finds out later.
    fn draw_page(&self, frame: &mut Frame, page: &Page) {
        let [x, y, w, _] = PAGE_OF_A_SAVE;
        self.felt(frame, self.place(PAGE_OF_A_SAVE));
        let title = match &page.look {
            Ok(look) => &look.about.scenario,
            Err(_) => &page.original.name,
        };
        let line = self.place([x + MARGIN, y + 8, w - 2 * MARGIN, 34]);
        self.centred(frame, Face::Large, title, line, NOTE);
        for (text, line, ink) in self.lines_of_a_page(page) {
            self.left(frame, Face::Body, &text, line, ink);
        }
        for placed in self.targets_of_a_page(page) {
            self.draw_button(frame, &placed);
        }
    }

    /// Its paragraphs in lines, each in its place.
    fn lines_of_a_page(&self, page: &Page) -> Vec<(String, Rect, Rgb)> {
        let [x, y, w, _] = PAGE_OF_A_SAVE;
        let mut line = self.place([x + MARGIN, y + 48, w - 2 * MARGIN, 0]);
        line.h = self.skin.line(&self.board, Face::Body);
        let paragraphs = self.words_of_a_page(page).into_iter();
        let paragraphs: Vec<_> = paragraphs
            .map(|(words, ink)| (self.wrap(&words, line.w), ink))
            .collect();
        // Half a line between two paragraphs, or less where a save has much to say.
        let count: usize = paragraphs.iter().map(|(lines, _)| lines.len()).sum();
        let gaps = paragraphs.len().saturating_sub(1).max(1) as i64;
        let free = self.place(BEGIN).y - line.y - count as i64 * line.h;
        let gap = (free / gaps).clamp(0, line.h / 2);
        let mut lines = Vec::new();
        for (texts, ink) in paragraphs {
            for text in texts {
                lines.push((text, line, ink));
                line.y += line.h;
            }
            line.y += gap;
        }
        lines
    }

    /// Whether all that a page says stands above its buttons.
    pub fn has_room_for(&self, page: &Page) -> bool {
        let last = self.lines_of_a_page(page).pop();
        last.is_none_or(|(_, line, _)| line.bottom() <= self.place(BEGIN).y)
    }

    /// The page's paragraphs.
    pub fn words_of_a_page(&self, page: &Page) -> Vec<(String, Rgb)> {
        let file = &page.original.name;
        let look = match &page.look {
            Ok(look) => look,
            Err(why) => {
                return vec![
                    (why.clone(), REFUSED),
                    ("Your save was only read. It is as it was.".to_string(), INK),
                ]
            }
        };
        let level = look.level.map(|level| format!(", level {level}"));
        let mut words = vec![
            (
                format!(
                    "{file}: {}{}, {}.",
                    look.about.date,
                    level.unwrap_or_default(),
                    look.about.outcome
                ),
                NOTE,
            ),
            (look.company.clone(), NOTE),
            (
                "You go on from there: railway, books, towns, other companies, and the \
                 scenario's goals, news and questions."
                    .to_string(),
                INK,
            ),
            (originals::LEFT_OUT.to_string(), INK),
        ];
        if !look.left.is_empty() {
            let left = look.left.join("; ");
            words.push((format!("Nor of this save: {left}."), NOTE));
        }
        if look.other_locomotive {
            words.push((
                "A locomotive that an event put on sale in 1.05 is another one in 1.06, as in \
                 the original."
                    .to_string(),
                NOTE,
            ));
        }
        if let Some(caution) = edition::caution(self.profile, Some(u32::MAX)) {
            words.push((caution.to_string(), INK));
        }
        words.push((
            format!(
                "Your save is only read. A copy, {}, is kept beside your game.",
                originals::size(look.bytes)
            ),
            INK,
        ));
        words
    }

    fn draw_opening(&self, frame: &mut Frame, choice: Choice) {
        self.felt(frame, self.place(OPENING));
        let what = match choice {
            Choice::New { costs: true } => format!("A new {}", OFFERS[self.offer].map),
            Choice::Campaign => {
                let map = self.stage().map_or("", |stage| stage.map);
                format!("The campaign: {map}")
            }
            Choice::New { costs: false } => format!("A new {} sandbox", OFFERS[self.offer].map),
            Choice::Sandbox { year, .. } => {
                format!("A new {} sandbox, {year}", OFFERS[self.offer].map)
            }
            Choice::Bot { seed } => format!("{}, game {seed} of the bot", OFFERS[self.offer].map),
            Choice::Continue(index) | Choice::Watch(index) => match self.games.get(index) {
                Some(Game {
                    about: Ok(about), ..
                }) => about.words(),
                Some(game) => game.pair.name.clone(),
                None => String::new(),
            },
            Choice::Win => {
                let win = self.wins.as_ref().and_then(Wins::chosen);
                win.map_or_else(String::new, |win| win.map.clone())
            }
            Choice::Look(index) => {
                let one = self.originals.get(index);
                one.map_or_else(String::new, |one| one.name.clone())
            }
            Choice::Begin => match self.page.as_ref().map(|page| &page.look) {
                Some(Ok(look)) => look.about.words(),
                _ => String::new(),
            },
            Choice::Edition(profile) => {
                format!("{}, {}", edition::name(profile), edition::about(profile))
            }
        };
        let large = self.place([226, 245, 348, 46]);
        let changing = matches!(choice, Choice::Edition(_));
        let title = match choice {
            _ if changing => "Changing...",
            Choice::Look(_) => "Reading...",
            _ => "Opening...",
        };
        self.centred(frame, Face::Large, title, large, NOTE);
        let small = self.place([226, 300, 348, 26]);
        let what = self.skin.cut_short(&self.board, Face::Body, &what, small.w);
        self.centred(frame, Face::Body, &what, small, INK);
        // The years before a game opens, or those it was played, are run here.
        let wait = match choice {
            Choice::New { .. } if OFFERS[self.offer].map != SCENARIO => {
                "Its towns and their trade are being prepared."
            }
            Choice::New { .. } => "Its map is being read.",
            Choice::Campaign | Choice::Sandbox { .. } => {
                "Its towns and their trade are being prepared."
            }
            Choice::Bot { .. } => "Its towns and their trade are being prepared.",
            Choice::Edition(_) => "Its game and its saves are looked for.",
            Choice::Continue(_) => "It is played again up to where you saved it.",
            Choice::Watch(_) | Choice::Win => "It is shown from its beginning.",
            Choice::Look(_) => "The save is looked into.",
            Choice::Begin => "The save is copied, its railway taken over.",
        };
        let lower = self.place([226, 322, 348, 26]);
        let Some((part, year)) = self.so_far() else {
            self.centred(frame, Face::Body, wait, lower, INK);
            return;
        };
        let words = match year {
            Some(year) => format!("Played again up to where you saved it: {year}"),
            None => wait.to_string(),
        };
        self.centred(frame, Face::Body, &words, lower, INK);
        let way = self.place(WAY);
        fill(frame, way, FELT_DARK);
        let come = (way.w as f64 * part.clamp(0.0, 1.0)) as i64;
        fill(frame, Rect { w: come, ..way }, BRASS);
        edge(frame, way, WOOD_EDGE);
        for placed in self.targets() {
            self.draw_button(frame, &placed);
        }
    }

    fn draw_game(&self, frame: &mut Frame, placed: &Placed, margin: i64) {
        let r = placed.rect;
        let (chosen, broken) = match placed.target {
            Target::Original(index) => (
                self.chosen_original == Some(index),
                self.originals[index].about.is_err(),
            ),
            Target::Game(index) => (self.chosen == Some(index), self.games[index].about.is_err()),
            Target::Win(index) => {
                let wins = self.wins.as_ref();
                (wins.is_some_and(|wins| wins.is_chosen(index)), false)
            }
            Target::Offer(index) => (self.offer == index, false),
            Target::Stage(index) => {
                let museum = self.campaign.as_ref();
                (museum.is_some_and(|one| one.chosen == index), false)
            }
            _ => return,
        };
        if chosen {
            fill(frame, r, FELT_DARK);
            edge(frame, r, NOTE);
        } else if self.hover == Some(placed.target) {
            fill(frame, r, FELT_PALE);
        }
        let ink = match (chosen, broken) {
            (_, true) => REFUSED,
            (true, _) => NOTE,
            _ => INK,
        };
        let inner = Rect {
            x: r.x + margin / 2,
            w: r.w - margin,
            ..r
        };
        self.left(frame, Face::Body, &placed.label, inner, ink);
        let w = self.skin.width(&self.board, Face::Body, &placed.detail);
        let right = Rect {
            x: inner.right() - w,
            w,
            ..r
        };
        self.left(frame, Face::Body, &placed.detail, right, ink);
    }

    fn draw_button(&self, frame: &mut Frame, placed: &Placed) {
        let r = placed.rect;
        // The list that is shown has its button down.
        let shown = match placed.target {
            Target::Games => !self.of_the_original,
            Target::Originals => self.of_the_original,
            _ => false,
        };
        let held = self.pressed == Some(Some(placed.target));
        let down = held && self.hover == Some(placed.target);
        let way = Way {
            down,
            chosen: shown,
            hovered: self.hover == Some(placed.target),
            closed: !placed.enabled,
        };
        self.skin.plate(frame, START_PLATE, r.array(), way);
        // The letters stand out where the button is as large as the original's, which is 256 of
        // these 800 pixels wide; on smaller ones they would be hard to read.
        let least = self.place([0, 0, 256, 40]);
        let large = r.h >= least.h;
        let faces: &[Face] = match (r.w >= least.w && large, large && placed.detail.is_empty()) {
            (true, _) => &[
                Face::Raised,
                Face::PlateLarge,
                Face::Plate,
                Face::PlateSmall,
            ],
            (_, true) => &[Face::PlateLarge, Face::Plate, Face::PlateSmall],
            _ => &[Face::Plate, Face::PlateSmall],
        };
        let write = |frame: &mut Frame, words: &str, room: Rect, faces: &[Face]| {
            self.skin
                .on_brass(frame, &self.board, words, room.array(), faces);
        };
        if placed.detail.is_empty() {
            write(frame, &placed.label, r, faces);
        } else {
            let upper = r.h * 3 / 5;
            write(frame, &placed.label, Rect { h: upper, ..r }, faces);
            let lower = Rect {
                y: r.y + upper - r.h / 10,
                h: r.h - upper,
                ..r
            };
            let faces = [Face::Body, Face::Small];
            let mut detail = placed.detail.as_str();
            // Of a kept game the last is said that has room: its name stands in the list.
            if matches!(placed.target, Target::Continue | Target::Look) {
                let room = [lower.w, lower.h];
                while self
                    .skin
                    .brass_face(&self.board, detail, room, &faces)
                    .is_none()
                {
                    let Some((_, rest)) = detail.split_once(", ") else {
                        break;
                    };
                    detail = rest;
                }
            }
            write(frame, detail, lower, &faces);
        }
    }

    /// A felt panel with the original's sunk edge.
    fn felt(&self, frame: &mut Frame, r: Rect) {
        fill(frame, r, FELT);
        text::rect(frame, r.x, r.y, r.w, 3, FELT_DARK);
        text::rect(frame, r.x, r.y, 3, r.h, FELT_DARK);
        text::rect(frame, r.x, r.bottom() - 2, r.w, 2, FELT_PALE);
        text::rect(frame, r.right() - 2, r.y, 2, r.h, FELT_PALE);
    }

    fn centred(&self, frame: &mut Frame, face: Face, words: &str, r: Rect, ink: Rgb) {
        let spare = r.w - self.skin.width(&self.board, face, words);
        let shifted = Rect {
            x: r.x + (spare / 2).max(0),
            w: r.w - (spare / 2).max(0),
            ..r
        };
        self.left(frame, face, words, shifted, ink);
    }

    fn left(&self, frame: &mut Frame, face: Face, words: &str, r: Rect, ink: Rgb) {
        let line = self.skin.line(&self.board, face);
        let at = (r.x, r.y + (r.h - line) / 2);
        self.skin
            .write(frame, &self.board, face, words, at, ink, r.right());
    }

    /// Words in lines no wider than `room`. A path has no spaces to break
    /// at, so a word wider than a line is broken where the line is full.
    fn wrap(&self, words: &str, room: i64) -> Vec<String> {
        let mut lines = Vec::new();
        for line in self.skin.wrap(&self.board, Face::Body, words, room) {
            let mut part = String::new();
            for letter in line.chars() {
                part.push(letter);
                if part.chars().count() > 1
                    && self.skin.width(&self.board, Face::Body, &part) > room
                {
                    part.pop();
                    lines.push(std::mem::replace(&mut part, letter.to_string()));
                }
            }
            lines.push(part);
        }
        lines
    }
}

fn fill(frame: &mut Frame, r: Rect, colour: Rgb) {
    text::rect(frame, r.x, r.y, r.w, r.h, colour);
}

fn edge(frame: &mut Frame, r: Rect, colour: Rgb) {
    text::rect(frame, r.x, r.y, r.w, 1, colour);
    text::rect(frame, r.x, r.bottom() - 1, r.w, 1, colour);
    text::rect(frame, r.x, r.y, 1, r.h, colour);
    text::rect(frame, r.right() - 1, r.y, 1, r.h, colour);
}
