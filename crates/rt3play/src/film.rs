//! A film of a kept game: it is played again from its first order in the window's own
//! picture, and the view goes to what is built. Nothing is written to the pair.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use client_core::view::ZoomLevel;
use engine::money::Deal;
use engine::session::{Session, SessionOrder, TimedOrder};
use engine::track::WorldPoint;
use raster2d::Frame;
use rt3_kit::profile::Profile;
use rt3ctl::session_cmd::{Choice, Recording};

use crate::chrome::Chrome;
use crate::skin::Skin;
use crate::store::{host_of, Drawn};
use crate::{window, Projection, SessionHost};

/// Pictures a second.
pub const RATE: u32 = 30;
/// Pictures of the end, with what the game came to.
const LAST: u32 = 5 * RATE;
/// How much of its way to where it goes the view makes with a picture.
const EASE: f64 = 0.15;
/// Words stay for so many pictures before lesser ones take their place.
const READ: u32 = RATE;
/// Pictures from one ride beside a train to the next, and of a ride.
const BETWEEN_RIDES: u32 = 12 * RATE;
const RIDE: u32 = 4 * RATE;
/// Pictures of one tick on a ride, so that wheels are seen to turn.
const SLOW: u32 = 8;

/// What is filmed, and how.
pub struct Film {
    pub checkpoint: PathBuf,
    pub log: PathBuf,
    /// The installation, else the profile's variable.
    pub path: Option<PathBuf>,
    pub profile: Option<Profile>,
    pub width: u32,
    pub height: u32,
    /// Ticks from one picture to the next; a month has 30.
    pub ticks: u64,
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
    let kept = Recording::read(film.checkpoint, film.log, film.path, choice)
        .map_err(|refusal| refusal.to_string())?;
    let skin = Rc::new(Skin::of(kept.root.as_deref(), false));
    let drawn = Drawn {
        track: kept.track,
        stations: kept.stations,
        root: kept.root,
    };
    let size = (film.width, film.height);
    let (chrome, mut host) = stage(kept.start, drawn, skin, size, Projection::ThreeD)?;

    let taken_back = taken_back(&kept.orders);
    let start = host.view().centre();
    host.look_closely(start, ZoomLevel::Region);
    let mut reel = Reel {
        wanted: host.view().centre(),
        host,
        chrome,
        frames: 0,
        said: 0,
        ride: None,
        rode: 0,
        out,
    };
    reel.hold(2 * RATE)?;
    let orders = kept.orders.len();
    for (index, one) in kept.orders.into_iter().enumerate() {
        reel.go_to(one.at_tick, film.ticks)?;
        let shown = (!taken_back.contains(&index))
            .then(|| caption(&one.order, reel.host.session()))
            .flatten();
        reel.host.show_order(one.order)?;
        if let Some(caption) = shown {
            reel.say(caption)?;
        }
    }
    reel.go_to(kept.end, film.ticks)?;
    if reel.host.session().state_digest() != kept.digest {
        return Err("the film does not end where the kept game does".to_string());
    }
    reel.end_ride();
    let state = reel.host.chrome_state(false);
    let (title, outcome) = (state.outcome_title, state.outcome);
    reel.chrome
        .set_outcome(title.as_deref(), outcome.as_deref());
    reel.hold(LAST)?;
    Ok(Filmed {
        frames: reel.frames,
        orders,
        outcome: outcome.unwrap_or_default(),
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

struct Reel<'a> {
    host: SessionHost,
    chrome: Chrome,
    /// Where the view goes.
    wanted: WorldPoint,
    frames: u32,
    /// The picture the last words came with.
    said: u32,
    /// The train the view rides beside, and until which picture; and when it last did.
    ride: Option<(usize, u32)>,
    rode: u32,
    out: &'a mut dyn FnMut(&Frame) -> Result<(), String>,
}

impl Reel<'_> {
    /// The film's own time in milliseconds.
    fn now(&self) -> u64 {
        u64::from(self.frames) * 1_000 / u64::from(RATE)
    }

    fn hold(&mut self, frames: u32) -> Result<(), String> {
        (0..frames).try_for_each(|_| self.picture())
    }

    /// Says what was built, and gives it the time to be seen where nobody rides on.
    fn say(&mut self, caption: Caption) -> Result<(), String> {
        let Caption { words, at, held } = caption;
        if held == 0 && self.frames < self.said + READ {
            return Ok(());
        }
        self.chrome.announce(&words, self.now());
        self.said = self.frames;
        self.wanted = at.unwrap_or(self.wanted);
        match self.ride {
            None => self.hold(held),
            Some(_) => Ok(()),
        }
    }

    /// Lets the game run to a tick, with a picture every so many.
    fn go_to(&mut self, tick: u64, ticks: u64) -> Result<(), String> {
        while self.host.session().tick() < tick {
            self.begin_ride();
            let now = self.host.session().tick();
            let step = if self.ride.is_some() { 1 } else { ticks.max(1) };
            let next = (now + step).min(tick);
            // The map's news stops the clock at each; there is none to read it here.
            while self.host.session().tick() < next {
                let before = self.host.session().tick();
                self.host.advance(next - before);
                if self.host.session().tick() == before {
                    return Err(format!("the recorded game stops at tick {before}"));
                }
            }
            if self.ride.is_none() {
                self.picture()?;
                continue;
            }
            for part in 1..=SLOW {
                self.host.set_between(f64::from(part) / f64::from(SLOW));
                self.picture()?;
            }
            if self.ride.is_some_and(|(_, end)| self.frames >= end) {
                self.end_ride();
            }
        }
        Ok(())
    }

    /// Goes to the newest train that runs, if it is time for one.
    fn begin_ride(&mut self) {
        if self.ride.is_some() || self.frames < self.rode + BETWEEN_RIDES {
            return;
        }
        let trains = self.host.session().trains();
        let mut runs = trains.iter().rev().filter(|train| train.route.is_some());
        let found = runs.find_map(|train| Some((train.id, self.host.place_of_train(train.id)?)));
        if let Some((train, at)) = found {
            self.ride = Some((train, self.frames + RIDE));
            self.host.look_closely(at, ZoomLevel::Detail);
        }
    }

    fn end_ride(&mut self) {
        if self.ride.take().is_some() {
            self.rode = self.frames;
            self.host.set_between(1.0);
            self.host.look_closely(self.wanted, ZoomLevel::Region);
        }
    }

    fn picture(&mut self) -> Result<(), String> {
        let ridden = self
            .ride
            .and_then(|(train, _)| self.host.place_of_train(train));
        match (self.ride, ridden) {
            (_, Some(at)) => self.host.look_at_ground(at),
            // It waits between two trips.
            (Some(_), None) => {}
            (None, None) => {
                let centre = self.host.view().centre();
                let near = |axis: usize| centre[axis] + (self.wanted[axis] - centre[axis]) * EASE;
                self.host.look_at([near(0), near(1)]);
            }
        }
        self.chrome.tick(self.now());
        self.chrome
            .set_railway(self.host.railway(), self.host.inspected());
        let state = self.host.chrome_state(false);
        let world = self.host.frame().map_err(|error| error.to_string())?;
        self.frames += 1;
        (self.out)(&self.chrome.compose(&world, &state))
    }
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

/// What is said of an order as it is carried out, where it is, and how many pictures the
/// clock stands for it.
pub(crate) struct Caption {
    pub words: String,
    pub at: Option<WorldPoint>,
    pub held: u32,
}

pub(crate) fn caption(order: &SessionOrder, session: &Session) -> Option<Caption> {
    let town = |at: WorldPoint| {
        let far = |place: &WorldPoint| (place[0] - at[0]).hypot(place[1] - at[1]);
        let places = session.places().iter();
        let near = places.min_by(|a, b| far(&a.at).total_cmp(&far(&b.at)));
        near.map_or_else(|| "nowhere".to_string(), |place| place.name.clone())
    };
    let said = |words: String| {
        let (at, held) = (None, 0);
        Some(Caption { words, at, held })
    };
    let there = |at: WorldPoint, words: String| {
        let (at, held) = (Some(at), 0);
        Some(Caption { words, at, held })
    };
    match order {
        SessionOrder::BuildTrackPath(path) | SessionOrder::LayTrack { path, .. } => {
            let (from, to) = (*path.points.first()?, *path.points.last()?);
            let middle = path.points[path.points.len() / 2];
            let (from, to) = (town(from), town(to));
            let words = match from == to {
                true => format!("Track at {to}"),
                false => format!("Track from {from} to {to}"),
            };
            let (at, held) = (Some(middle), READ);
            Some(Caption { words, at, held })
        }
        SessionOrder::BuildIndustry { kind, at, .. } => {
            there(*at, format!("A new {kind} near {}", town(*at)))
        }
        SessionOrder::BuyIndustry { works } => {
            let industries = session.industries();
            let one = industries.iter().find(|one| one.works == *works)?;
            let words = format!("Buys the {} near {}", one.label, town(one.at));
            there(one.at, words)
        }
        SessionOrder::BuyTrain { locomotive, cars } => said(format!(
            "Buys a train: {} with {} cars",
            locomotive.trim_end_matches(" Loco"),
            cars.len()
        )),
        SessionOrder::BuildService { serves, at, .. } => there(
            *at,
            format!("A service {} near {}", serves.name(), town(*at)),
        ),
        SessionOrder::BuyAccess { .. } => said("Buys the right to build in a territory".into()),
        SessionOrder::Deal(Deal::IssueBond) => said("Borrows money with a bond".into()),
        SessionOrder::Deal(Deal::OfferMerger { .. }) => {
            said("Offers to buy another company".into())
        }
        _ => None,
    }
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
