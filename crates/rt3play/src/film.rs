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
use crate::store::{host_of, Drawn};
use crate::{watch, window, Poll, Projection, SessionHost};

/// Pictures a second.
pub const RATE: u32 = 30;
/// Pictures of the end, with what the game came to.
const LAST: u32 = 9 * RATE;
/// Ticks in a month.
const MONTH: u64 = 30;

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
}

/// What a film shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filmed {
    pub frames: u32,
    pub orders: usize,
    /// How the game stands at its end.
    pub outcome: String,
}

/// Plays the pair again and gives each picture to `out`. An error if it does not come to the
/// very state that was kept.
pub fn film(
    film: Film,
    out: &mut dyn FnMut(&Frame) -> Result<(), String>,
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
        out(&chrome.compose(&world, &state))?;
        frames += 1;
        let passed = end.is_some_and(|end| host.session().tick() >= end) && watch.rests();
        if passed && !watch.over() {
            // The game stands while its last picture stays.
            clock.set_paused(true, poll.t_ms);
        }
        if passed || watch.over() {
            let until = *last.get_or_insert(frames + LAST);
            if frames >= until {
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
