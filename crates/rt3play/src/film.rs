//! A film of a kept game: it is watched from its first order in the window's own picture, with
//! nobody at it. Nothing is written to the pair.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use engine::session::{Session, SessionOrder, TimedOrder};
use raster2d::Frame;
use rt3_kit::profile::Profile;
use rt3ctl::diary;
use rt3ctl::session_cmd::{Choice, Recording};

use crate::chrome::Chrome;
use crate::clock::SessionClock;
use crate::drawing::Renderer;
use crate::launch::Play;
use crate::skin::Skin;
use crate::sounds::effects::Ear;
use crate::sounds::Sounds;
use crate::store::{host_of, Drawn};
use crate::{watch, window, Poll, Projection, SessionHost};

/// Pictures a second.
pub const RATE: u32 = 30;
/// Pictures of the end, with what the game came to.
const LAST: u32 = 9 * RATE;
/// Ticks in a month.
const MONTH: u64 = 30;

/// Samples a second of a film's sound, for each ear.
pub const SAMPLES: u32 = 44_100;
/// So many times as loud as the game is a film, which else is quiet beside others.
const LOUDER: f32 = 2.5;
/// The sound fades at the end, in pictures.
const FADES: u32 = 3 * RATE;
/// The last picture stays at the most so long for words that are spoken.
const WORDS: u32 = 60 * RATE;

/// What is heard in a film.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Heard {
    #[default]
    All,
    WithoutMusic,
    None,
}

impl std::str::FromStr for Heard {
    type Err = String;

    fn from_str(text: &str) -> Result<Heard, String> {
        match text {
            "all" => Ok(Heard::All),
            "no-music" => Ok(Heard::WithoutMusic),
            "none" => Ok(Heard::None),
            _ => Err(format!("--film-sound is all, no-music or none, not {text}")),
        }
    }
}

/// What is filmed, and how.
pub struct Film {
    pub checkpoint: PathBuf,
    pub log: PathBuf,
    /// The installation, else the profile's variable.
    pub path: Option<PathBuf>,
    pub profile: Option<Profile>,
    pub width: u32,
    pub height: u32,
    /// Ticks from one picture to the next, where nothing is shown of near; a month has 30.
    pub ticks: u64,
    /// Only the first so many months.
    pub months: Option<u64>,
    /// Who draws the world.
    pub renderer: Renderer,
    /// The world alone, with what is told over it, and no panels.
    pub bare: bool,
    pub heard: Heard,
}

/// What a film shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filmed {
    pub frames: u32,
    pub orders: usize,
    /// How the game stands at its end.
    pub outcome: String,
}

/// Takes a picture of a film, and the sound of its time.
pub type Takes<'a> = dyn FnMut(&Frame, &[f32]) -> Result<(), String> + 'a;

/// Plays the pair again and gives each picture to `out`, with the sound of its time: left and
/// right of each moment, or nothing in a film without. An error if it does not come to the
/// very state that was kept.
pub fn film(
    film: Film,
    out: &mut Takes,
) -> Result<Filmed, String> {
    let choice = Choice {
        profile: film.profile,
        ..Choice::default()
    };
    let written = diary::beside(&film.checkpoint);
    let kept = Recording::read(film.checkpoint, film.log, film.path, choice)
        .map_err(|refusal| refusal.to_string())?;
    let skin = Rc::new(Skin::of(kept.root.as_deref(), false));
    let play = Play {
        width: film.width,
        height: film.height,
        projection: Projection::ThreeD,
        boxes: false,
        profile: film.profile.unwrap_or_default(),
    };
    let (mut chrome, mut host, watch) = watch::begin(kept, written, skin, play)?;
    println!("{}", film.renderer.draw(&mut host));
    let mut watch = watch.for_film();
    chrome.put_away(film.bare, 0);
    chrome.nobody_is_there();
    // The film's own time is the clock's.
    let tick_ms = 1_000 / (u64::from(RATE) * film.ticks.max(1));
    let mut clock = SessionClock::new(tick_ms.max(1), false);
    let end = film.months.map(|months| months * MONTH);
    let (mut frames, mut last) = (0, None);
    let (mut fades, mut faded) = (false, 0);
    let map = host.story().map;
    let seed = map
        .bytes()
        .fold(1, |sum, one| sum * 31 % 65_521 + u64::from(one));
    let (mut sounds, mut mixer) = Sounds::for_film(seed);
    if film.heard != Heard::None {
        sounds.from(host.installation());
        sounds.in_game(true);
    }
    let mut ear = Ear::default();
    let silent = film.heard == Heard::None;
    let mut moments = vec![
        0.0;
        if silent {
            0
        } else {
            (SAMPLES / RATE * 2) as usize
        }
    ];
    loop {
        let poll = Poll {
            t_ms: u64::from(frames) * 1_000 / u64::from(RATE),
            ..Poll::default()
        };
        let state = watch::poll(&mut chrome, &mut host, &mut clock, &mut watch, &poll, false);
        if let Some(why) = watch.failure() {
            return Err(why.to_string());
        }
        let world = host.frame().map_err(|error| error.to_string())?;
        if let Some(why) = host.card_failure() {
            println!("the 3D view is drawn by the processor: {why}");
        }
        if !silent {
            sounds.hear(
                &mut ear,
                (&chrome, &host),
                (clock.paused(), clock.speed()),
                poll.t_ms,
            );
            let music = match film.heard {
                Heard::All => chrome.options().music,
                _ => 0,
            };
            sounds.poll(poll.t_ms, music);
            mixer.fill(&mut moments, SAMPLES, 2);
            for moment in &mut moments {
                *moment = (*moment * LOUDER).clamp(-1.0, 1.0);
            }
        }
        out(&chrome.compose(&world, &state), &moments)?;
        frames += 1;
        let passed = end.is_some_and(|end| host.session().tick() >= end) && watch.rests();
        if passed && !watch.over() {
            // The game stands while its last picture stays.
            clock.set_paused(true, poll.t_ms);
        }
        if passed || watch.over() {
            let began = *last.get_or_insert(frames);
            // Who speaks is heard to the end.
            let speaks = sounds.speaks() && frames < began + WORDS;
            let until = match speaks {
                true => frames + FADES,
                false => began + LAST,
            };
            if !fades && !speaks && frames + FADES >= until {
                sounds.fade_out((FADES / RATE) as f32);
                (fades, faded) = (true, frames + FADES);
            }
            if fades && frames >= faded.max(until) {
                break;
            }
        }
    }
    Ok(Filmed {
        frames,
        orders: host.orders().len(),
        outcome: host.chrome_state(false).outcome.unwrap_or_default(),
    })
}

/// A window's picture of a session that is kept nowhere: its controls, and its host.
pub(crate) fn stage(
    session: Session,
    drawn: Drawn,
    skin: Rc<Skin>,
    (width, height): (u32, u32),
    projection: Projection,
) -> Result<(Chrome, SessionHost), String> {
    let mut chrome = Chrome::new(width, height).with_skin(Rc::clone(&skin));
    let viewport = chrome.viewport();
    let size = (viewport.w as u32, viewport.h as u32);
    let (host, _) = host_of(session, drawn, window::opening_view, size.0, size.1)?;
    let host = host.with_projection(projection).with_skin(skin);
    chrome.set_asked(host.goal().is_some());
    chrome.show_map(host.terrain(), &host.objective_towns());
    chrome.show_borders(host.borders());
    Ok((chrome, host))
}

/// The builds that were taken back, and what took them back: tries that a film leaves out.
pub(crate) fn taken_back(orders: &[TimedOrder]) -> BTreeSet<usize> {
    let mut standing = Vec::new();
    let mut gone = BTreeSet::new();
    for (index, one) in orders.iter().enumerate() {
        match one.order {
            SessionOrder::BuildTrackPath(_)
            | SessionOrder::LayTrack { .. }
            | SessionOrder::DoubleTrack { .. }
            | SessionOrder::Electrify { .. }
            | SessionOrder::BuildStation { .. }
            | SessionOrder::BuildTracksideStation { .. }
            | SessionOrder::BuildStationOnTrack { .. }
            | SessionOrder::BuildService { .. } => standing.push(index),
            SessionOrder::RemoveLastBuild => {
                gone.insert(index);
                gone.extend(standing.pop());
            }
            _ => {}
        }
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_that_was_taken_back_is_left_out_with_what_took_it_back() {
        let station = |x| SessionOrder::BuildTracksideStation {
            at: [x, 0.0],
            heading: 0.0,
            size: Default::default(),
        };
        let back = SessionOrder::RemoveLastBuild;
        let orders = [
            station(1.0),
            station(2.0),
            back.clone(),
            SessionOrder::RetireTrain { train: 1 },
            station(3.0),
            station(4.0),
            back.clone(),
            back,
        ];
        let orders = orders.map(|order| TimedOrder { at_tick: 0, order });
        let gone: Vec<usize> = taken_back(&orders).into_iter().collect();
        assert_eq!(gone, [1, 2, 4, 5, 6, 7]);
    }
}
