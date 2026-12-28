//! What hangs together where companies join each other's track (#711,
//! `docs/evidence/shared-track-v1.md`).

use super::{BuiltStation, Session};
use crate::track::{shared::is_on, ChainPoint, Join};

/// The rules by which track joins another company's, by their number in a game's boot. Trains
/// do not run over it yet, and nobody is paid; so no new game has it.
pub const SHARED_TRACK_VERSION: u32 = 1;

/// All track of a map by what hangs together: two parts with one number do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Together {
    /// The number of each of the company's own chains.
    pub own: Vec<usize>,
    /// That of each line of each other railway, as [`Session::others`] has them.
    pub others: Vec<Vec<usize>>,
}

impl Session {
    /// Lets track join another company's, a boot input: before any order, in a game with
    /// other companies' railways, or `None`.
    pub fn with_shared_track(mut self) -> Option<Session> {
        if !self.orders.is_empty() || self.tick != 0 || self.fleet.is_none() {
            return None;
        }
        self.shared_track = true;
        self.boot_digest.take();
        Some(self)
    }

    /// Whether track may join another company's.
    pub fn shares_track(&self) -> bool {
        self.shared_track
    }

    /// What of all track hangs together.
    pub fn together(&self) -> Together {
        let chains = self.chains();
        let others = self.others();
        let first: Vec<usize> = others
            .iter()
            .scan(chains.len(), |next, one| {
                let first = *next;
                *next += one.lines.len();
                Some(first)
            })
            .collect();
        let count = chains.len() + others.iter().map(|one| one.lines.len()).sum::<usize>();
        let mut root: Vec<usize> = (0..count).collect();
        let mut join = |a: usize, b: usize| {
            let (a, b) = (root[a], root[b]);
            for one in root.iter_mut().filter(|one| **one == a.max(b)) {
                *one = a.min(b);
            }
        };
        for (railway, first) in others.iter().zip(&first) {
            for (index, line) in railway.lines.iter().enumerate() {
                for onto in line.onto.into_iter().flatten() {
                    join(first + index, first + onto);
                }
                // One that goes on where another ends.
                let ends = |line: &crate::standing::Line| {
                    let points = line.points();
                    [points[0], points[points.len() - 1]]
                };
                for (other, before) in railway.lines[..index].iter().enumerate() {
                    if ends(line).iter().any(|at| ends(before).contains(at)) {
                        join(first + index, first + other);
                    }
                }
            }
        }
        for (path, joins) in self.network.joins().iter().enumerate() {
            let points = &self.network.paths()[path];
            for (end, named) in joins.iter().enumerate() {
                let Some(Join::Another { company }) = named else {
                    continue;
                };
                let vertex = if end == 0 { 0 } else { points.len() - 1 };
                let own = ChainPoint::Built { path, vertex };
                let own = chains
                    .iter()
                    .position(|chain| chain.position(own).is_some());
                let theirs = others.iter().position(|one| one.company == *company);
                let (Some(own), Some(theirs)) = (own, theirs) else {
                    continue;
                };
                let lines = &others[theirs].lines;
                if let Some(line) = lines.iter().position(|line| is_on(line, points[vertex])) {
                    join(own, first[theirs] + line);
                }
            }
        }
        let own = root[..chains.len()].to_vec();
        let lines = others.iter().zip(&first);
        let others = lines.map(|(one, first)| root[*first..first + one.lines.len()].to_vec());
        Together {
            own,
            others: others.collect(),
        }
    }

    /// Whether a station of the company's of the one kind hangs together with another of its
    /// stations, of the other kind, over anybody's track (`0x004815d0`).
    pub(super) fn joined_over_all(
        &self,
        from: impl Fn(&BuiltStation) -> bool,
        to: impl Fn(&BuiltStation) -> bool,
    ) -> bool {
        let together = self.together().own;
        let places = self.station_places();
        let parts = |of: &dyn Fn(&BuiltStation) -> bool| -> Vec<(usize, usize)> {
            let stations = self.stations.iter().filter(|station| of(station));
            stations
                .filter_map(|station| {
                    let place = places.iter().find(|place| place.station == station.id)?;
                    Some((station.id, together[place.chain]))
                })
                .collect()
        };
        let to = parts(&to);
        let mut from = parts(&from).into_iter();
        from.any(|(a, part)| to.iter().any(|(b, other)| a != *b && part == *other))
    }
}
