//! How the company lays its track (#427, `docs/evidence/building-structures-v1.md`): what a
//! path costs in one way or another, a second track beside one that is there, a wire over it,
//! and how many pieces a scenario lets the company lay.

use rt3_kit::trade::BuildBars;
use std::collections::BTreeSet;

use rt3_kit::events::scenario::Operation;

use super::*;
use crate::laying::Laying;
use crate::standing::{Count, Layout};
use crate::track::{Pieces, Stretch, TrackWorld};

/// The version of the rule that limits track a new game of a map that has it starts with.
pub const TRACK_LIMIT_VERSION: u32 = 1;

/// The version of what a scenario keeps the player's company from building
/// (`docs/evidence/build-bars-v1.md`): 1 its building and its trains, 2 that
/// it replaces no locomotive and retires no train as well. A game has the first that covers what its map bars.
pub const BUILD_BARS_VERSION: u32 = 2;

/// The version that a game with these bars has.
pub fn build_bars_version(bars: BuildBars) -> u32 {
    1 + u32::from(bars.replacing || bars.retiring)
}
/// What a company may lay when it is founded where track is limited (`0x00428420`).
pub(super) const AT_THE_FOUNDING: usize = 50;

/// A piece that gets a second track, with the path it is on.
type OnPath = (usize, crate::track::Second);

/// Why no second track was laid, in the order the session checks.
#[derive(Debug, Clone, PartialEq)]
pub enum DoubleRefusal {
    /// The order names no track.
    NothingNamed,
    /// It names a piece the company does not have.
    UnknownTrack,
    /// All of it has two tracks, or lies on wooden bridges, which take one.
    NothingSingle {
        wood: bool,
    },
    /// The company has no rights in a territory some of it lies in.
    NoRights(NoRights),
    /// The scenario lets the company lay fewer pieces.
    NoTrackLeft {
        needed: usize,
        left: usize,
    },
    TooExpensive(Shortfall),
    /// The scenario lets nobody lay track.
    Barred,
}

impl DoubleRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            DoubleRefusal::NothingNamed => "NothingToDouble",
            DoubleRefusal::UnknownTrack => "UnknownTrack",
            DoubleRefusal::NothingSingle { .. } => "NothingSingle",
            DoubleRefusal::NoRights(_) => "NoRights",
            DoubleRefusal::NoTrackLeft { .. } => "NoTrackLeft",
            DoubleRefusal::Barred => "TrackBarred",
            DoubleRefusal::TooExpensive(_) => "DoubleTooExpensive",
        }
    }
}

/// Why no wire was hung, in the order the session checks.
#[derive(Debug, Clone, PartialEq)]
pub enum WireRefusal {
    /// The scenario lets nobody lay track.
    Barred,
    /// Electric track comes only in a later year.
    NotYet {
        since: u32,
    },
    /// The order names no track.
    NothingNamed,
    /// It names a piece the company does not have.
    UnknownTrack,
    /// All of it has a wire.
    NothingBare,
    TooExpensive(Shortfall),
}

impl WireRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            WireRefusal::Barred => "TrackBarred",
            WireRefusal::NotYet { .. } => "WireNotYet",
            WireRefusal::NothingNamed => "NothingToWire",
            WireRefusal::UnknownTrack => "UnknownTrack",
            WireRefusal::NothingBare => "NothingBare",
            WireRefusal::TooExpensive(_) => "WireTooExpensive",
        }
    }
}

/// What a wire over track that is there comes to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wired {
    /// The pieces of track that get it, whole bridges and tunnels among them.
    pub track: Vec<Stretch>,
    pub pieces: usize,
    pub cost: f64,
    /// What the railway costs to keep in a year, before and after.
    pub upkeep: [f64; 2],
}

/// What a second track comes to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doubled {
    /// The pieces of track that get it, whole bridges and tunnels among them.
    pub track: Vec<Stretch>,
    pub pieces: usize,
    /// How many of those named keep one, on wooden bridges.
    pub on_wood: usize,
    pub cost: f64,
    /// What the railway costs to keep in a year, before and after.
    pub upkeep: [f64; 2],
    /// Its miles of track as the original counts them, before and after.
    pub miles: [usize; 2],
}

/// Sets or raises the pieces a company may still lay, where that is limited.
pub(super) fn change_left(left: &mut Option<usize>, value: i32, operation: Operation) {
    if let Some(left) = left {
        let before = match operation {
            Operation::Add => i64::try_from(*left).unwrap_or(i64::MAX),
            _ => 0,
        };
        let sum = before.saturating_add(i64::from(value)).max(0);
        *left = usize::try_from(sum).unwrap_or(usize::MAX);
    }
}

impl Session {
    /// Lets a scenario limit how much track is laid, a boot input: on a map start, before
    /// any order, or `None`. What is left follows from its events.
    pub fn with_track_limit(mut self) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty() || self.tick != 0 || self.events.is_none() {
            return None;
        }
        self.track_left = Some(AT_THE_FOUNDING);
        self.boot_digest.take();
        if self.scenario.is_some() {
            // An event of the founding sets it.
            self.outcome = Outcome::Pending;
            self.start_rules();
        }
        Some(self)
    }

    /// Lets a scenario keep the player's company from building, a boot input: on a map start
    /// or a save, before any order, or `None`.
    pub fn with_build_bars(mut self, bars: BuildBars) -> Option<Session> {
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.build_bars = bars;
        self.boot_digest.take();
        Some(self)
    }

    /// What the scenario keeps the player's company from building, as its map says.
    pub fn build_bars(&self) -> BuildBars {
        self.build_bars
    }

    /// The same as it is now: track apart from its own is barred once the company owns some
    /// (`0x00495660`). Another company has its own bars; its builder puts both stations of a
    /// line before the track between them, and each of its lines joins the last.
    pub fn bars_now(&self) -> BuildBars {
        if self.guest.is_some() {
            return BuildBars::default();
        }
        let owns = || !self.stations.is_empty() || self.track_pieces(None) > 0;
        BuildBars {
            apart: self.build_bars.apart && owns(),
            ..self.build_bars
        }
    }

    /// How many pieces of track the scenario still lets the company lay, a double one
    /// twice. `None` where it does not limit that.
    pub fn track_left(&self) -> Option<usize> {
        self.track_left
    }

    pub(super) fn restart_track_limit(&mut self) {
        self.track_left = self.track_left.map(|_| AT_THE_FOUNDING);
        // A company that stands on the map has what its record says.
        let first = self.track_left_at_first();
        if let (Some(left), Some(first)) = (&mut self.track_left, first) {
            *left = usize::try_from(first).unwrap_or(0);
            self.track_owed = i32::try_from(*left).unwrap_or(0) - first;
        }
    }

    /// An event sets or raises what is left (`0x00431b20`, effect 16).
    pub(super) fn change_track_left(&mut self, value: i32, operation: Operation) {
        let owed = std::mem::take(&mut self.track_owed);
        let value = match operation {
            Operation::Add => value.saturating_sub(owed),
            _ => value,
        };
        change_left(&mut self.track_left, value, operation);
    }

    /// Takes what an order laid from what is left, and gives back what it took away
    /// (`0x00493cf0`, `0x004941a0`): `before` is what there was.
    pub(super) fn count_what_is_laid(&mut self, before: Option<usize>) {
        let Some((left, before)) = self.track_left.zip(before) else {
            return;
        };
        let now = self.track_pieces(None);
        self.track_left = Some((left + before).saturating_sub(now));
    }

    /// The world track is validated against where it is laid in some way.
    pub fn track_world_for(&self, laying: Laying) -> SessionTrackWorld<'_> {
        SessionTrackWorld {
            laying,
            ..self.track_world()
        }
    }

    /// What a path costs the company that is laid in some way: 0 in a sandbox.
    pub fn track_cost_for(&self, points: &[WorldPoint], laying: Laying) -> f64 {
        let world = self.track_world_for(laying);
        world
            .funds
            .map_or(0.0, |funds| crate::bridge::cost(points, &funds, &world))
    }

    /// The order that lays a path in some way. One that makes no use of any is the plain
    /// one.
    pub fn order_for(&self, path: crate::track::BuildTrackPath, laying: Laying) -> SessionOrder {
        let laying = laying.used(&path.points, &self.track_world());
        if laying == Laying::default() {
            return SessionOrder::BuildTrackPath(path);
        }
        SessionOrder::LayTrack { path, laying }
    }

    /// Checks a `DoubleTrack` as [`Session::apply`] would, without applying it: what it
    /// comes to. The order is tried on a copy.
    pub fn check_double(&self, stretches: &[Stretch]) -> Result<Doubled, DoubleRefusal> {
        self.seconds_named(stretches)?;
        self.clone().double(stretches)
    }

    /// The pieces that get a second track, if nothing refuses it.
    fn seconds_named(
        &self,
        stretches: &[Stretch],
    ) -> Result<(Pieces, BTreeSet<usize>, Vec<OnPath>), DoubleRefusal> {
        if self.bars_now().track {
            return Err(DoubleRefusal::Barred);
        }
        if stretches.is_empty() {
            return Err(DoubleRefusal::NothingNamed);
        }
        let pieces = self.pieces();
        let named = pieces.of(stretches).ok_or(DoubleRefusal::UnknownTrack)?;
        let world = self.track_world();
        let found = self.network.seconds_for(&pieces, &named, &world);
        if found.is_empty() {
            let single = |piece: &usize| {
                let (path, piece) = pieces.place(*piece);
                self.network.layouts(path)[piece] == Layout::Single
            };
            let wood = named.iter().any(single);
            return Err(DoubleRefusal::NothingSingle { wood });
        }
        let middle = |(path, piece): &OnPath| {
            let points = &self.network.paths()[*path];
            let ends = crate::bridge::vertex_distances(points);
            crate::bridge::point_at(points, &ends, (piece.from + piece.to) / 2.0)
        };
        if self.rights().is_some_and(|rights| !rights.everywhere()) {
            if let Some(none) = found.iter().find_map(|one| world.no_rights(middle(one))) {
                return Err(DoubleRefusal::NoRights(none));
            }
        }
        let needed = found.len();
        if let Some(left) = self.track_left.filter(|left| *left < needed) {
            return Err(DoubleRefusal::NoTrackLeft { needed, left });
        }
        if self.prices.is_some() {
            let cost = found.iter().map(|(_, one)| one.paid).sum();
            afford(cost, self.player.cash).map_err(DoubleRefusal::TooExpensive)?;
        }
        Ok((pieces, named, found))
    }

    /// Lays it. No train loses its way to it.
    pub(super) fn double(&mut self, stretches: &[Stretch]) -> Result<Doubled, DoubleRefusal> {
        let (pieces, named, found) = self.seconds_named(stretches)?;
        let before = (self.yearly_upkeep(), self.track_pieces(None) / 2);
        let cost: f64 = found.iter().map(|(_, one)| one.paid).sum();
        let gets = self.pieces_at(&pieces, &found);
        self.network.record_second(found);
        self.player.cash -= cost;
        self.cleared.push(ClearedRoute {
            paid: cost,
            route: None,
            train: None,
            stops: None,
            aboard: Aboard::default(),
        });
        self.follow_double();
        self.count_track();
        let single = |piece: &&usize| {
            let (path, piece) = pieces.place(**piece);
            self.network.layouts(path)[piece] == Layout::Single
        };
        let on_wood = named.iter().filter(single).count();
        Ok(Doubled {
            pieces: gets.len(),
            track: pieces.stretches(&gets),
            on_wood,
            cost,
            upkeep: [before.0, self.yearly_upkeep()],
            miles: [before.1, self.track_pieces(None) / 2],
        })
    }

    /// Whether electric track can be laid: from 1904 on, in a game with the original's prices
    /// of track.
    pub fn wire_is_known(&self) -> bool {
        self.wire_year().is_ok()
    }

    fn wire_year(&self) -> Result<(), WireRefusal> {
        let since = crate::laying::WIRE_YEAR;
        let world = self.track_world();
        let known = world
            .bridge_year()
            .filter(|_| world.piece_factors().is_some());
        match known.is_some_and(|year| year >= since) {
            true => Ok(()),
            false => Err(WireRefusal::NotYet { since }),
        }
    }

    /// The company's track as lines of pieces: what stood as the game began, and all it laid
    /// and hung since.
    pub fn own_lines(&self) -> Vec<crate::standing::Line> {
        self.network.lines(&self.track_world())
    }

    /// All of the company's track, as an order names it.
    pub fn all_track(&self) -> Vec<Stretch> {
        let pieces = self.pieces();
        pieces.stretches(&(0..pieces.count()).collect())
    }

    /// Checks an `Electrify` as [`Session::apply`] would, without applying it: what it comes
    /// to. The order is tried on a copy.
    pub fn check_wire(&self, stretches: &[Stretch]) -> Result<Wired, WireRefusal> {
        self.wires_named(stretches)?;
        self.clone().electrify(stretches)
    }

    /// The pieces that get a wire, if nothing refuses it.
    fn wires_named(&self, stretches: &[Stretch]) -> Result<(Pieces, Vec<OnPath>), WireRefusal> {
        if self.bars_now().track {
            return Err(WireRefusal::Barred);
        }
        self.wire_year()?;
        if stretches.is_empty() {
            return Err(WireRefusal::NothingNamed);
        }
        let pieces = self.pieces();
        let named = pieces.of(stretches).ok_or(WireRefusal::UnknownTrack)?;
        let found = (self.network).wires_for(&pieces, &named, &self.track_world());
        if found.is_empty() {
            return Err(WireRefusal::NothingBare);
        }
        if self.prices.is_some() {
            let cost = found.iter().map(|(_, one)| one.paid).sum();
            afford(cost, self.player.cash).map_err(WireRefusal::TooExpensive)?;
        }
        Ok((pieces, found))
    }

    /// Hangs it. No train loses its way to it.
    pub(super) fn electrify(&mut self, stretches: &[Stretch]) -> Result<Wired, WireRefusal> {
        let (pieces, found) = self.wires_named(stretches)?;
        let before = self.yearly_upkeep();
        let cost: f64 = found.iter().map(|(_, one)| one.paid).sum();
        let gets = self.pieces_at(&pieces, &found);
        self.network.record_wire(found);
        self.player.cash -= cost;
        self.cleared.push(ClearedRoute {
            paid: cost,
            route: None,
            train: None,
            stops: None,
            aboard: Aboard::default(),
        });
        Ok(Wired {
            pieces: gets.len(),
            track: pieces.stretches(&gets),
            cost,
            upkeep: [before, self.yearly_upkeep()],
        })
    }

    /// The numbers of some pieces, by where they lie.
    fn pieces_at(&self, pieces: &Pieces, found: &[OnPath]) -> BTreeSet<usize> {
        let number = |(path, one): &OnPath| {
            let ends = self.network.piece_ends_of(*path);
            let middle = (one.from + one.to) / 2.0;
            let piece = ends[1..].partition_point(|end| *end < middle);
            pieces.number(*path, piece)
        };
        found.iter().map(number).collect()
    }

    /// The pieces of the company's track by kind, those that stood as the game began and
    /// those it laid: all, or those whose middle lies in a territory. Its own bridges are
    /// not told apart.
    pub fn track_count(&self, territory: Option<i32>) -> Count {
        let mut count = self.standing_count(territory);
        let stood = self.network.standing_lines().map_or(0, |lines| lines.len());
        let map = self.territories();
        if territory.is_some() && map.is_none() {
            return count;
        }
        for path in stood..self.network.paths().len() {
            let points = &self.network.paths()[path];
            let laid = self.network.laid(path);
            let plain = laid.is_plain();
            let within = territory.map(|territory| {
                let map = map.expect("checked");
                let middles = crate::territory::piece_middles(points);
                let within = middles
                    .into_iter()
                    .map(move |at| map.counted_at(at) == Some(territory));
                within.collect::<Vec<bool>>()
            });
            let all = || crate::track::pieces_of(points);
            if plain {
                count.pieces += match &within {
                    Some(within) => within.iter().filter(|within| **within).count(),
                    None => all(),
                };
                continue;
            }
            let (layouts, wires) = (self.network.layouts(path), self.network.wires(path));
            for (piece, layout) in layouts.iter().enumerate() {
                if within
                    .as_ref()
                    .is_some_and(|within| within.get(piece) != Some(&true))
                {
                    continue;
                }
                count.pieces += 1;
                count.double += usize::from(*layout == Layout::Double);
                count.transition += usize::from(*layout == Layout::Transition);
                count.electric += usize::from(wires[piece]);
                let part = (piece as f64 + 0.5) / layouts.len() as f64;
                match laid.deck_at(crate::track::path_length(points) * part) {
                    Some(crate::bridge::BridgeKind::Tunnel) => count.tunnel += 1,
                    Some(_) => count.overpass += 1,
                    None => {}
                }
            }
        }
        count
    }
}
