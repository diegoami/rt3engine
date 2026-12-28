//! What the window lets be heard (#731): the music, from the player's own copy of the
//! original. How it was read and what it was held against: `docs/evidence/sound-v1.md`.
//!
//! It belongs to the window and not to a game, for the music goes on from the start screen
//! into a game and out of it again.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use sound::device::{Loudspeaker, Status};
use sound::mix::{self, Mixer};
use sound::{Clip, Desk, Play, Voice};

use self::around::{Country, Once, Site, Weather};
use crate::chrome::Chrome;
use crate::clock::Speed;
use crate::SessionHost;

use self::effects::{Ear, Heard};
use self::nature::{Land, Nature, Place};
use self::speech::{Story, Teller};
use self::trains::{Listener, Running, Sounding, Voices, Yard};

pub mod around;
pub mod effects;
pub mod nature;
pub mod speech;
pub mod trains;

/// How loud the original has its music at full: 0.24 of what is set (`0x00531d30`), and 0.32
/// of that (`0x00557d90`). In the running game 0.0758 was measured.
const MUSIC: f32 = 0.24 * 0.32;
/// And its spoken words: 0.8 of what is set (`0x004b8e60`), and the same of that.
const SPEECH: f32 = 0.8 * 0.32;
/// The piece while no game is open (`0x00468580`). In a game it does not come.
const FIRST: &str = "Shuffle Train Blues";
/// None of the last so many comes again at once, in a game.
const LAST: usize = 4;
/// The next piece is read when so much is left of the one that plays, in milliseconds.
const READ_BEFORE: f64 = 15_000.0;

/// So long the music fades when a game begins or ends, in seconds: by 0.12 of it three
/// times a second (`0x00531fd0`), and so it was measured.
const FADES: f32 = 2.8;

/// Which piece is next.
#[derive(Debug, Default)]
struct Choice {
    last: VecDeque<usize>,
}

impl Choice {
    /// The place of the next among the pieces, of which those that are `broken` are none. `chance`
    /// gives a number below another.
    fn next(
        &mut self,
        in_game: bool,
        names: &[String],
        broken: &[usize],
        chance: &mut dyn FnMut(usize) -> usize,
    ) -> Option<usize> {
        let first = names.iter().position(|name| name == FIRST);
        let good = |at: &usize| !broken.contains(at);
        if !in_game {
            if let Some(first) = first.filter(good) {
                return Some(first);
            }
        }
        let others = || (0..names.len()).filter(good);
        let mut free: Vec<usize> = others()
            .filter(|at| Some(*at) != first && !self.last.contains(at))
            .collect();
        // Of a few pieces the oldest comes again.
        while free.is_empty() && self.last.pop_back().is_some() {
            free = others()
                .filter(|at| Some(*at) != first && !self.last.contains(at))
                .collect();
        }
        let next = match free.is_empty() {
            true => others().next()?,
            false => free[chance(free.len()) % free.len()],
        };
        self.last.push_front(next);
        self.last.truncate(LAST);
        Some(next)
    }
}

/// A piece that is read on a thread of its own.
struct Reading {
    piece: usize,
    comes: Receiver<Option<Clip>>,
}

/// What sounds on and on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Loop {
    Train(usize),
    Works(usize),
    Rain,
    Nature(usize),
}

/// The spoken words: read on a thread of their own, and then so loud.
#[derive(Default)]
enum Words {
    #[default]
    None,
    Read(Option<Receiver<Option<Clip>>>),
    Spoken(Voice, u32),
}

struct Playing {
    piece: usize,
    voice: Voice,
    /// How long it lasts and how much of it was heard, in milliseconds.
    lasts: f64,
    heard: f64,
}

/// How the window's sound stands, for its menu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Told {
    /// The piece that plays.
    pub piece: Option<String>,
    /// Whether all is silent by the player's own wish.
    pub silenced: bool,
    /// Where it is heard, or why not, a sentence each.
    pub how: Vec<String>,
}

/// Where the sound goes.
enum Out {
    Speaker(Loudspeaker),
    /// Into a film, which has its own time.
    Film(Thin),
}

impl Out {
    fn status(&self) -> Status {
        match self {
            Out::Speaker(speaker) => speaker.status(),
            Out::Film(_) => Status::Plays("a film".to_string()),
        }
    }

    /// What a thread has read. A film waits for it, so that it is always the same film.
    fn take<T>(&self, comes: &Receiver<T>) -> Result<T, TryRecvError> {
        match self {
            Out::Speaker(_) => comes.try_recv(),
            Out::Film(_) => comes.recv().map_err(|_| TryRecvError::Disconnected),
        }
    }
}

/// A film goes by faster than a game: of its short sounds only some are kept. Each has the
/// time in milliseconds at which another one of its kind may come.
#[derive(Debug, Default)]
struct Thin {
    now: u64,
    next: HashMap<&'static str, u64>,
}

/// So many milliseconds a film keeps between two sounds of a kind, and so many rings of money
/// at a time.
const APART: [(&str, u64); 4] = [
    ("whistle", 4_000),
    ("ching", 1_500),
    ("train_", 3_000),
    ("rnd_", 2_000),
];
const OTHERS_APART: u64 = 700;
const FILM_RINGS: usize = 2;
/// It goes near to each new train as that leaves, and so much of its whistle is enough.
const FILM_WHISTLES: f32 = 0.5;
/// So many trains and buildings a film lets be heard at a time.
const FILM_LOOPS: usize = 5;

impl Thin {
    fn keeps(&mut self, file: &str) -> bool {
        let known = APART.iter().find(|(kind, _)| file.starts_with(kind));
        let (kind, apart) = known.copied().unwrap_or(("", OTHERS_APART));
        // Thunder follows what is seen.
        if file.starts_with("wea_") {
            return true;
        }
        let next = self.next.entry(kind).or_insert(0);
        let keeps = self.now >= *next;
        if keeps {
            *next = self.now + apart;
        }
        keeps
    }
}

pub struct Sounds {
    desk: Desk,
    out: Out,
    /// Nothing more begins.
    over: bool,
    root: Option<PathBuf>,
    pieces: Vec<PathBuf>,
    names: Vec<String>,
    broken: Vec<usize>,
    choice: Choice,
    ready: Option<(usize, Arc<Clip>)>,
    reading: Option<Reading>,
    playing: Option<Playing>,
    /// The short sounds, by their names in small letters.
    short: HashMap<String, Arc<Clip>>,
    short_come: Option<Receiver<HashMap<String, Arc<Clip>>>>,
    types: HashMap<String, Voices>,
    yard: Yard,
    /// The buildings that sound, and what they were asked for with.
    sites: (Option<(usize, usize)>, Vec<Site>),
    country: Country,
    nature: Nature,
    /// The sounds that go on, and how loud all of them are.
    loops: BTreeMap<Loop, (Voice, Sounding)>,
    loops_at: Option<f32>,
    teller: Teller,
    words: Words,
    silenced: bool,
    in_game: bool,
    /// The piece fades, for another to follow.
    fades: bool,
    /// How loud the music is now, in percent.
    music: Option<u32>,
    said: Option<String>,
    seed: u64,
    now_ms: Option<u64>,
}

impl Sounds {
    pub fn open() -> Sounds {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let (desk, mixer) = mix::pair();
        let seed = since.map_or(1, |all| all.as_nanos() as u64);
        Sounds::on(desk, Out::Speaker(Loudspeaker::open(mixer)), seed)
    }

    /// The sound of a film, and the mixer that gives it. With the same `seed` it is the same.
    pub fn for_film(seed: u64) -> (Sounds, Mixer) {
        let (desk, mixer) = mix::pair();
        (Sounds::on(desk, Out::Film(Thin::default()), seed), mixer)
    }

    fn on(desk: Desk, out: Out, seed: u64) -> Sounds {
        Sounds {
            desk,
            out,
            over: false,
            root: None,
            pieces: Vec::new(),
            names: Vec::new(),
            broken: Vec::new(),
            choice: Choice::default(),
            ready: None,
            reading: None,
            playing: None,
            short: HashMap::new(),
            short_come: None,
            types: HashMap::new(),
            yard: Yard::default(),
            sites: (None, Vec::new()),
            country: Country::default(),
            nature: Nature::default(),
            loops: BTreeMap::new(),
            loops_at: None,
            teller: Teller::default(),
            words: Words::None,
            silenced: false,
            in_game: false,
            fades: false,
            music: None,
            said: None,
            seed: seed | 1,
            now_ms: None,
        }
    }

    /// Takes the pieces of an installation. The same one again changes nothing.
    pub fn from(&mut self, root: Option<&Path>) {
        let Some(root) = root.filter(|root| self.root.as_deref() != Some(root)) else {
            return;
        };
        self.root = Some(root.to_path_buf());
        self.read_short(root);
        self.types = trains::read(root);
        let all = std::fs::read_dir(root.join("Data").join("Music"));
        let all = all
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path());
        let is_mp3 = |path: &PathBuf| {
            let ending = path.extension().and_then(|ending| ending.to_str());
            ending.is_some_and(|ending| ending.eq_ignore_ascii_case("mp3"))
        };
        let mut pieces: Vec<PathBuf> = all.filter(is_mp3).collect();
        pieces.sort();
        let name = |path: &PathBuf| {
            let stem = path.file_stem().unwrap_or_default();
            stem.to_string_lossy().into_owned()
        };
        let names: Vec<String> = pieces.iter().map(name).collect();
        // Another installation has the same music; what plays goes on.
        if names != self.names {
            (self.ready, self.reading, self.broken) = (None, None, Vec::new());
            self.choice.last.clear();
            self.stop();
        }
        (self.pieces, self.names) = (pieces, names);
    }

    /// A game begins or ends: the piece fades, and another follows.
    pub fn in_game(&mut self, is: bool) {
        if std::mem::replace(&mut self.in_game, is) != is {
            (self.ready, self.reading) = (None, None);
            self.no_loops();
            self.hush();
            self.sites = (None, Vec::new());
            (self.yard, self.country) = (Yard::default(), Country::default());
            self.nature = Nature::default();
            self.teller = Teller::default();
            if let Some(playing) = &self.playing {
                self.desk.fade(playing.voice, FADES);
                self.fades = true;
            }
        }
    }

    /// Lets all be heard that there is to hear of a window now.
    pub fn hear(
        &mut self,
        ear: &mut Ear,
        (chrome, host): (&Chrome, &SessionHost),
        clock: (bool, Speed),
        now_ms: u64,
    ) {
        let set = chrome.options();
        if let Out::Film(thin) = &mut self.out {
            thin.now = now_ms;
        }
        let heard = ear.hear(chrome, host, clock);
        self.play(&heard, set.sounds);
        self.sites(host.sites_key(), || host.sites());
        let (trains, weather) = (host.running(), host.weather_heard());
        let listener = host.listener();
        let country = (host.land(), host.heard_from(&listener));
        self.world(&trains, weather, country, &listener, now_ms, set.sounds);
        self.tell(&host.story(), set.speech);
    }

    /// Lets all but the spoken words fade away over so many seconds, for good.
    pub fn fade_out(&mut self, seconds: f32) {
        self.over = true;
        if let Some(playing) = self.playing.take() {
            self.desk.fade(playing.voice, seconds);
        }
        for (_, (voice, _)) in std::mem::take(&mut self.loops) {
            self.desk.fade(voice, seconds);
        }
    }

    /// Whether somebody speaks, or is about to.
    pub fn speaks(&self) -> bool {
        !matches!(self.words, Words::None)
    }

    /// Reads the short sounds on a thread of its own.
    fn read_short(&mut self, root: &Path) {
        let folder = root.join("Data").join("Sound");
        let (gives, comes) = mpsc::channel();
        let made = std::thread::Builder::new()
            .name("sounds".to_string())
            .spawn(move || {
                let archives = effects::ARCHIVES.iter();
                let all = archives.flat_map(|name| effects::read(&folder.join(name)));
                let _ = gives.send(all.collect());
            });
        self.short_come = made.ok().map(|_| comes);
    }

    fn no_loops(&mut self) {
        for (_, (voice, _)) in std::mem::take(&mut self.loops) {
            self.desk.end(voice);
        }
    }

    /// The buildings of a game that sound, which are asked for when `key` is another one.
    pub fn sites(&mut self, key: (usize, usize), sites: impl FnOnce() -> Vec<Site>) {
        if self.sites.0.replace(key) != Some(key) {
            self.sites.1 = sites();
        }
    }

    /// Lets the world of a game be heard where the view is, so loud in percent of the
    /// original's at full.
    pub fn world(
        &mut self,
        trains: &[Running],
        weather: Weather,
        (land, place): (&Land, Place),
        ear: &Listener,
        now_ms: u64,
        percent: u32,
    ) {
        let trains = self.yard.hear(trains, ear, &self.types);
        let seed = &mut self.seed;
        let chance = &mut |below: usize| chance(seed, below);
        let sites = &self.sites.1;
        let around = self.country.hear(sites, weather, ear, now_ms, chance);
        let (country, creature) = self.nature.hear(land, ear, place, now_ms, chance);
        if !matches!(self.out.status(), Status::Plays(_)) || percent == 0 || self.over {
            return self.no_loops();
        }
        let share = percent.min(100) as f32 / 100.0;
        let most = match self.out {
            Out::Speaker(_) => usize::MAX,
            Out::Film(_) => FILM_LOOPS,
        };
        let chugs = trains.chugs.into_iter().take(most);
        let steady = around.steady.into_iter().take(most);
        let loops = (chugs.map(|(id, one)| (Loop::Train(id), one)))
            .chain(steady.map(|(id, one)| (Loop::Works(id), one)))
            .chain(
                country
                    .into_iter()
                    .map(|(nth, one)| (Loop::Nature(nth), one)),
            )
            .chain(around.rain.map(|one| (Loop::Rain, one)));
        self.go_round(loops.collect(), share);
        if self.silenced {
            return;
        }
        let whistles = trains.once.into_iter().map(|sounding| Once {
            sounding,
            after: 0.0,
            hertz: None,
        });
        for one in whistles.chain(around.once).chain(creature) {
            let Some(clip) = self.short.get(&*one.sounding.file) else {
                continue;
            };
            let mut share = share;
            if let Out::Film(thin) = &mut self.out {
                if !thin.keeps(&one.sounding.file) {
                    continue;
                }
                if one.sounding.file.starts_with("whistle") {
                    share *= FILM_WHISTLES;
                }
            }
            let hertz = one.hertz.map(|hertz| hertz / clip.rate() as f32);
            let play = Play {
                loud: one.sounding.loud.map(|ear| ear * share),
                speed: hertz.unwrap_or(one.sounding.speed),
                after: one.after,
                ..Play::default()
            };
            self.desk.begin(clip, play);
        }
    }

    /// Lets these go on, begins those of them that are new, and ends all others.
    fn go_round(&mut self, now: BTreeMap<Loop, Sounding>, share: f32) {
        let play = |one: &Sounding| Play {
            loud: one.loud.map(|ear| ear * share),
            speed: one.speed,
            again: true,
            ..Play::default()
        };
        let louder = self.loops_at.replace(share) != Some(share);
        let gone = self.loops.keys().filter(|one| !now.contains_key(one));
        for one in gone.copied().collect::<Vec<Loop>>() {
            if let Some((voice, _)) = self.loops.remove(&one) {
                self.desk.end(voice);
            }
        }
        for (which, now) in now {
            if let Some((voice, was)) = self.loops.get_mut(&which) {
                if was.file == now.file && self.desk.sounds(*voice) {
                    // The mixer is told of what one could hear.
                    if louder || !was.is_like(&now) {
                        self.desk.change(*voice, play(&now));
                        *was = now;
                    }
                    continue;
                }
                self.desk.end(*voice);
                self.loops.remove(&which);
            }
            let clip = self.short.get(&*now.file);
            if let Some(voice) = clip.and_then(|clip| self.desk.begin(clip, play(&now))) {
                self.loops.insert(which, (voice, now));
            }
        }
    }

    /// Lets the words be spoken that a game has to say now, so loud in percent of the
    /// original's at full. The music waits for them.
    pub fn tell(&mut self, story: &Story, percent: u32) {
        let seed = &mut self.seed;
        let chance = &mut |below: usize| chance(seed, below);
        let next = self.teller.next(story);
        let plays = matches!(self.out.status(), Status::Plays(_));
        if percent == 0 || self.silenced || !plays {
            if percent == 0 {
                self.hush();
            }
        } else if let Some(moment) = next {
            let root = self.root.as_deref();
            let file = root.and_then(|root| speech::file(root, &story.map, moment, chance));
            if let Some(file) = file {
                self.hush();
                self.words = Words::Read(read_piece(file));
            }
        }
        let loud = Play {
            loud: [percent.min(100) as f32 / 100.0 * SPEECH; 2],
            ..Play::default()
        };
        self.words = match std::mem::take(&mut self.words) {
            Words::Read(Some(comes)) => match self.out.take(&comes) {
                Ok(Some(clip)) => match self.desk.begin(&Arc::new(clip), loud) {
                    Some(voice) => Words::Spoken(voice, percent),
                    None => Words::None,
                },
                Err(TryRecvError::Empty) => Words::Read(Some(comes)),
                _ => Words::None,
            },
            Words::Spoken(voice, _) if !self.desk.sounds(voice) => Words::None,
            Words::Spoken(voice, was) => {
                if was != percent {
                    self.desk.change(voice, loud);
                }
                Words::Spoken(voice, percent)
            }
            _ => Words::None,
        };
    }

    fn hush(&mut self) {
        if let Words::Spoken(voice, _) = std::mem::take(&mut self.words) {
            self.desk.end(voice);
        }
    }

    /// Begins short sounds, so loud in percent of the original's at full.
    pub fn play(&mut self, heard: &[Heard], percent: u32) {
        if let Some(short) = self
            .short_come
            .as_ref()
            .and_then(|comes| self.out.take(comes).ok())
        {
            (self.short, self.short_come) = (short, None);
        }
        let plays = matches!(self.out.status(), Status::Plays(_));
        if self.silenced || percent == 0 || !plays || self.over {
            return;
        }
        let thinned: Vec<Heard>;
        let heard = match &mut self.out {
            Out::Speaker(_) => heard,
            Out::Film(thin) => {
                let kept = heard.iter().filter(|one| thin.keeps(one.effect.kind()));
                thinned = kept.map(|one| one.with_rings(FILM_RINGS)).collect();
                &thinned
            }
        };
        for (one, after) in effects::timed(heard, &mut |below| chance(&mut self.seed, below)) {
            let Some(clip) = self.short.get(one.effect.file()) else {
                continue;
            };
            let share = percent.min(100) as f32 / 100.0;
            let loud = one.effect.loud(one.across).map(|ear| ear * share);
            self.desk.begin(
                clip,
                Play {
                    loud,
                    after,
                    ..Play::default()
                },
            );
        }
    }

    fn stop(&mut self) {
        if let Some(playing) = self.playing.take() {
            self.desk.end(playing.voice);
        }
    }

    /// Ends the piece that plays; another one begins.
    pub fn next_piece(&mut self) {
        self.stop();
    }

    /// Silences all, or brings it back.
    pub fn silence(&mut self) {
        self.silenced = !self.silenced;
        self.desk.hold(self.silenced);
    }

    /// What began just now, to be said once.
    pub fn take_said(&mut self) -> Option<String> {
        self.said.take()
    }

    pub fn told(&self) -> Told {
        let how = match self.out.status() {
            Status::Silent(why) => why,
            _ if self.root.is_none() => "No copy of the original was found to play from.".into(),
            _ if self.names.is_empty() => "The original's folder Data/Music has no piece.".into(),
            Status::Opening => "The loudspeaker is being opened.".into(),
            Status::Plays(name) => format!("It is heard on: {name}."),
        };
        let mut how: Vec<String> = how
            .split_inclusive(". ")
            .map(|one| one.trim_end().into())
            .collect();
        how.retain(|one: &String| !one.is_empty());
        let piece = self
            .playing
            .as_ref()
            .map(|one| self.names[one.piece].clone());
        Told {
            piece,
            silenced: self.silenced,
            how,
        }
    }

    /// Goes on with the window, whose music is to be so loud, in percent of the original's at
    /// full.
    pub fn poll(&mut self, now_ms: u64, music: u32) {
        let heard = matches!(self.out.status(), Status::Plays(_));
        // It waits while somebody speaks.
        let speaks = !matches!(self.words, Words::None);
        self.go_on(now_ms, if speaks { 0 } else { music }, heard);
    }

    /// The same, where `heard` says whether there is a loudspeaker.
    fn go_on(&mut self, now_ms: u64, music: u32, heard: bool) {
        self.desk.tidy();
        // Another game counts its time anew.
        let before = self.now_ms.replace(now_ms).unwrap_or(now_ms);
        let passed = now_ms.saturating_sub(before) as f64;
        if self.music.replace(music) != Some(music) {
            if let Some(playing) = self.playing.as_ref().filter(|_| !self.fades) {
                self.desk.change(playing.voice, loud(music));
            }
        }
        if let Some(playing) = &mut self.playing {
            if !self.desk.sounds(playing.voice) {
                self.playing = None;
            } else if heard && music > 0 && !self.silenced {
                playing.heard += passed;
            }
        }
        self.take_what_was_read();
        // Nothing is read for nobody.
        if !heard || music == 0 || self.silenced || self.over {
            return;
        }
        let left = |playing: &Playing| playing.lasts - playing.heard;
        let soon = self
            .playing
            .as_ref()
            .is_none_or(|one| left(one) < READ_BEFORE);
        let soon = soon || self.fades;
        if soon && self.ready.is_none() && self.reading.is_none() {
            self.read_next();
        }
        if self.playing.is_none() {
            if let Some((piece, clip)) = self.ready.take() {
                self.begin(piece, &clip, music);
            }
        }
    }

    fn begin(&mut self, piece: usize, clip: &Arc<Clip>, music: u32) {
        let Some(voice) = self.desk.begin(clip, loud(music)) else {
            return;
        };
        self.said = Some(format!("Now playing: {}", self.names[piece]));
        self.fades = false;
        self.playing = Some(Playing {
            piece,
            voice,
            lasts: clip.seconds() * 1_000.0,
            heard: 0.0,
        });
    }

    fn take_what_was_read(&mut self) {
        let Some(reading) = &self.reading else {
            return;
        };
        let read = match self.out.take(&reading.comes) {
            Err(TryRecvError::Empty) => return,
            Ok(Some(clip)) => Some(Arc::new(clip)),
            Ok(None) | Err(TryRecvError::Disconnected) => None,
        };
        let piece = reading.piece;
        self.reading = None;
        match read {
            Some(clip) => self.ready = Some((piece, clip)),
            // One that cannot be read is left out from now on.
            None => self.broken.push(piece),
        }
    }

    fn read_next(&mut self) {
        let seed = &mut self.seed;
        let mut chance = |below| chance(seed, below);
        let next = self
            .choice
            .next(self.in_game, &self.names, &self.broken, &mut chance);
        let Some(piece) = next else {
            return;
        };
        let comes = read_piece(self.pieces[piece].clone());
        self.reading = comes.map(|comes| Reading { piece, comes });
    }
}

/// Reads a piece on a thread of its own.
fn read_piece(path: PathBuf) -> Option<Receiver<Option<Clip>>> {
    let (gives, comes) = mpsc::channel();
    let made = std::thread::Builder::new()
        .name("music".to_string())
        .spawn(move || {
            let bytes = std::fs::read(path).ok();
            let clip = bytes.and_then(|bytes| Clip::mp3(&bytes).ok());
            // Nobody waits any more where the window was closed.
            let _ = gives.send(clip);
        });
    made.ok().map(|_| comes)
}

/// A number below another. Xorshift: good enough for the order of the pieces.
fn chance(seed: &mut u64, below: usize) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % below.max(1) as u64) as usize
}

fn loud(music: u32) -> Play {
    Play {
        loud: [MUSIC * music.min(100) as f32 / 100.0; 2],
        waits: music == 0,
        ..Play::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(count: usize) -> Vec<String> {
        let mut names: Vec<String> = (0..count).map(|nth| format!("piece {nth}")).collect();
        names.insert(count / 2, FIRST.to_string());
        names
    }

    #[test]
    fn a_game_has_all_but_one_piece_and_none_of_the_last_four_comes_again() {
        let (names, mut choice, mut turn) = (names(35), Choice::default(), 7usize);
        let mut chance = |below: usize| {
            turn = turn.wrapping_mul(31).wrapping_add(11) % 1_000_003;
            turn % below
        };
        let mut next = |in_game| {
            choice
                .next(in_game, &names, &[3], &mut chance)
                .expect("one")
        };
        assert_eq!(names[next(false)], FIRST);
        assert_eq!(names[next(false)], FIRST, "again and again");
        let all: Vec<usize> = (0..500).map(|nth| next(nth > 0)).collect();
        assert_eq!(names[all[0]], FIRST);
        for (at, piece) in all.iter().enumerate().skip(1) {
            assert!(
                *piece != all[0] && *piece != 3,
                "the first, and a broken one"
            );
            assert!(!all[at.saturating_sub(4).max(1)..at].contains(piece));
        }
        let kinds: std::collections::BTreeSet<_> = all.iter().collect();
        assert_eq!(kinds.len(), 35, "all others come");
    }

    #[test]
    fn a_few_pieces_come_again_and_none_is_silence() {
        for count in 0..6 {
            let (mut names, mut choice) = (names(count), Choice::default());
            for with_first in [true, false] {
                names.retain(|name| with_first || name != FIRST);
                for _ in 0..20 {
                    let next = choice.next(true, &names, &[], &mut |_| 0);
                    assert_eq!(next.is_some(), !names.is_empty(), "{count}");
                }
            }
        }
    }

    /// A window with no copy, one with a broken file alone, and one whose music is off, are
    /// silent and go on.
    #[test]
    fn a_film_keeps_some_of_the_sounds_of_a_kind() {
        let mut thin = Thin::default();
        let mut keeps = |now, file| {
            thin.now = now;
            thin.keeps(file)
        };
        assert!(keeps(0, "whistle_diesel_01") && keeps(0, "ching"));
        assert!(!keeps(3_900, "whistle_big_steam_01"), "of any train");
        assert!(keeps(4_000, "whistle_big_steam_01"));
        assert!(keeps(4_000, "wea_thunder_01") && keeps(4_000, "wea_thunder_02"));
        assert!(keeps(4_000, "laytrack3") && !keeps(4_100, "int_build"));
    }

    #[test]
    fn what_cannot_be_played_is_left_out() {
        let dir = std::env::temp_dir().join(format!("rt3play-music-{}", std::process::id()));
        let music = dir.join("Data").join("Music");
        std::fs::create_dir_all(&music).expect("a folder");
        std::fs::write(music.join("Broken.mp3"), [0x55; 3_000]).expect("written");
        std::fs::write(music.join("words.txt"), "no music").expect("written");
        let (desk, mixer) = mix::pair();
        let mut sounds = Sounds::on(desk, Out::Speaker(Loudspeaker::open(mixer)), 1);
        sounds.go_on(0, 100, true);
        assert_eq!(sounds.told().piece, None);
        sounds.from(Some(&dir));
        assert_eq!(sounds.names, ["Broken"]);
        sounds.go_on(10, 0, true);
        assert!(sounds.reading.is_none(), "nothing is read for nobody");
        let begun = std::time::Instant::now();
        while sounds.broken.is_empty() && begun.elapsed().as_secs() < 20 {
            sounds.go_on(20, 100, true);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(sounds.broken, [0]);
        sounds.go_on(30, 100, true);
        assert!(sounds.reading.is_none() && sounds.playing.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The pieces of the original follow each other without a pause, as loud as there. With
    /// `RT3_SOUND_OUT` it writes a minute of what the mixer gives: private, for it is the
    /// original's music.
    #[test]
    fn the_originals_music_plays_on() {
        let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping the music");
            return;
        };
        let (desk, mut mixer) = mix::pair();
        let mut sounds = Sounds::on(desk, Out::Speaker(Loudspeaker::open(mix::pair().1)), 5);
        sounds.from(Some(&home));
        assert_eq!(sounds.names.len(), 36);
        let wait = |sounds: &mut Sounds, now_ms: u64| {
            let begun = std::time::Instant::now();
            while sounds.reading.is_some() && begun.elapsed().as_secs() < 60 {
                std::thread::sleep(std::time::Duration::from_millis(2));
                sounds.go_on(now_ms, 100, true);
            }
        };
        const RATE: u32 = 48_000;
        let mut part = vec![0.0; RATE as usize / 50 * 2];
        let (mut out, mut said, mut silent) = (Vec::new(), Vec::new(), 0);
        // Twenty milliseconds at a time: a game begins after 40 seconds, and the piece fades.
        for turn in 0..50 * 70 {
            sounds.in_game(turn >= 50 * 40);
            sounds.go_on(turn * 20, 100, true);
            wait(&mut sounds, turn * 20);
            mixer.fill(&mut part, RATE, 2);
            said.extend(sounds.take_said().map(|words| (turn / 50, words)));
            silent += usize::from(turn > 0 && sounds.playing.is_none());
            out.extend_from_slice(&part);
        }
        assert_eq!(said[0], (0, format!("Now playing: {FIRST}")));
        assert!(said.len() == 2 && said[1].0 == 42, "{said:?}");
        assert!(silent <= 1, "{silent} turns without a piece");
        let most = out.iter().fold(0.0f32, |most, one| most.max(one.abs()));
        assert!((0.05..0.08).contains(&most), "{most}");
        if let Some(path) = std::env::var_os("RT3_SOUND_OUT") {
            let minute = &out[..RATE as usize * 2 * 60];
            let bytes = minute.iter().map(|one| (one * 32_767.0) as i16);
            let bytes: Vec<u8> = bytes.flat_map(i16::to_le_bytes).collect();
            std::fs::write(path, bytes).expect("written");
        }
        assert!(!said[1].1.ends_with(FIRST));
        // Off, it waits where it is; on again, it goes on.
        sounds.go_on(70_000, 0, true);
        for _ in 0..10 {
            mixer.fill(&mut part, RATE, 2);
        }
        assert!(part.iter().all(|one| *one == 0.0));
        sounds.go_on(70_020, 50, true);
        for _ in 0..10 {
            mixer.fill(&mut part, RATE, 2);
        }
        assert!(part.iter().any(|one| *one != 0.0) && sounds.playing.is_some());
        sounds.silence();
        mixer.fill(&mut part, RATE, 2);
        assert!(part.iter().all(|one| *one == 0.0) && sounds.told().silenced);
    }
}
