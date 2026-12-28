//! The overviews beside those of the cargoes (#653, `docs/evidence/overviews-v1.md`): how
//! steep the track is, what runs over it, who has what, and what earns, in the original's
//! colours over the world. They are worked out as they open, as a month begins and as
//! something is built, and change nothing.

use client_core::session_scene::rivals_train;
use engine::session::{Overlook, Overlooked};
use engine::track::nearest_on_segment;
use raster2d::Frame;

use super::cargomap::colour;

use super::*;
use crate::overlay;

/// How near the pointer has to be to something, in pixels.
const NEAR: f64 = 12.0;

/// An overview as it was worked out, and when: the month, the orders, and what others changed.
pub(super) struct Open {
    what: Overlook,
    when: (u32, usize, usize),
    seen: Overlooked,
}

/// A share in a word.
fn word(share: f64, words: [&'static str; 3]) -> &'static str {
    match share {
        share if share < 1.0 / 3.0 => words[0],
        share if share < 2.0 / 3.0 => words[1],
        _ => words[2],
    }
}

impl SessionHost {
    /// Tells the host which overview is open.
    pub fn read_overlook(&mut self, open: Option<Overlook>) {
        let Some(what) = open else {
            self.overlook = None;
            return;
        };
        let session = &self.session;
        let when = (
            session.month(),
            session.orders().len(),
            session.changes_by_others(),
        );
        let there = self.overlook.as_ref();
        if there.is_some_and(|open| open.what == what && open.when == when) {
            return;
        }
        let seen = session.overlook(what);
        self.overlook = Some(Open { what, when, seen });
    }

    /// Who may have something: the player's company, and the others.
    pub(super) fn holders(&self) -> Vec<(Option<u32>, String)> {
        let own = std::iter::once((None, "Your company".to_string()));
        let others = self.session.others().iter();
        own.chain(others.map(|one| (Some(one.company), one.name.clone())))
            .collect()
    }

    /// Draws it over the world: track in bands, buildings and trains as marks.
    pub(super) fn draw_overlook(&self, frame: &mut Frame) {
        let Some(Open { seen, .. }) = &self.overlook else {
            return;
        };
        let paint = |share: f64| colour(share as f32);
        for (ends, share) in &seen.track {
            if let [Some(from), Some(to)] = ends.map(|at| self.screen(at)) {
                overlay::band(frame, from, to, paint(*share));
            }
        }
        for (at, share) in &seen.places {
            if let Some(at) = self.screen(*at) {
                overlay::sign(frame, at, paint(*share));
            }
        }
        for (ends, share) in self.trains_overlooked(seen) {
            if let [Some(from), Some(to)] = ends.map(|at| self.screen(at)) {
                overlay::band(frame, from, to, paint(share));
                overlay::sign(frame, from, paint(share));
            }
        }
    }

    /// Where each train of it is.
    fn trains_overlooked(&self, seen: &Overlooked) -> Vec<([WorldPoint; 2], f64)> {
        if seen.trains.is_empty() {
            return Vec::new();
        }
        let ends = self.train_ends().into_iter();
        let ends = ends.filter_map(|(id, ends)| {
            let of = rivals_train(id).map_or((None, id), |(company, id)| (Some(company), id));
            let share = seen.trains.iter().find(|(one, _)| *one == of)?.1;
            Some((ends, share))
        });
        ends.collect()
    }

    /// What it says of what the pointer is on, else how it is read.
    pub(super) fn overlooked_here(&self) -> Option<(String, String)> {
        let Open { what, seen, .. } = self.overlook.as_ref()?;
        let near = |shares: &mut dyn Iterator<Item = (f64, f64)>| {
            let reach = NEAR * self.core.view().world_per_px();
            let near = shares.filter(|(away, _)| *away <= reach);
            near.min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, share)| share)
        };
        let track = |at: WorldPoint| {
            // What ran over a stretch stands behind the bare track.
            let all = seen.track.iter().rev();
            near(&mut all.map(|(ends, share)| {
                (
                    distance(nearest_on_segment(at, ends[0], ends[1]), at),
                    *share,
                )
            }))
        };
        let place = |at: WorldPoint| {
            near(
                &mut seen
                    .places
                    .iter()
                    .map(|(one, share)| (distance(*one, at), *share)),
            )
        };
        let train = |at: WorldPoint| {
            let all = self.trains_overlooked(seen).into_iter();
            near(&mut all.map(|(ends, share)| {
                (
                    distance(nearest_on_segment(at, ends[0], ends[1]), at),
                    share,
                )
            }))
        };
        let at = self.pointer;
        let (title, words) = match what {
            Overlook::Grade => (
                "Track grade".to_string(),
                match at.and_then(track) {
                    // As the original shows a grade: all red from 6 percent on.
                    Some(share) if share <= 0.0 => "6 % or more here: steep.".to_string(),
                    Some(share) => format!("{:.1} % here.", 6.0 * (1.0 - share)),
                    None => {
                        "Green is flat, yellow a climb, red steep: there trains crawl.".to_string()
                    }
                },
            ),
            Overlook::Traffic => (
                "Traffic".to_string(),
                match at.and_then(track) {
                    Some(1.0) => "Nothing ran here.".to_string(),
                    Some(share) => format!(
                        "{} traffic here.",
                        word(share, ["Much", "Middling", "Little"])
                    ),
                    None => {
                        "Red is the busiest, be it much or little. A second track helps where trains wait."
                            .to_string()
                    }
                },
            ),
            Overlook::Holdings(of) => {
                let holders = self.holders();
                let name = holders.iter().find(|one| one.0 == *of);
                (
                    "Holdings".to_string(),
                    format!(
                        "{}: what it has is green, and what others have is red.",
                        name.map_or("A company", |one| one.1.as_str())
                    ),
                )
            }
            Overlook::Profit => (
                "Profit".to_string(),
                match at.and_then(|at| train(at).or_else(|| place(at))) {
                    Some(share) => word(
                        share,
                        [
                            "It loses money.",
                            "It about comes out even.",
                            "It earns well.",
                        ],
                    )
                    .to_string(),
                    None => {
                        "Buildings and trains: green earn well, yellow come out even, red lose \
                             money."
                            .to_string()
                    }
                },
            ),
        };
        Some((title, words))
    }
}
