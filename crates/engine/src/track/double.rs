//! How the paths of the network are laid (#427, `docs/evidence/building-structures-v1.md`):
//! where they are double or have a wire, which tunnels and overpasses they have, and what a second track
//! beside one that is there comes to.

use std::collections::BTreeSet;

use super::*;
use crate::bridge::{self, BridgeKind};
use crate::pieces;
use crate::standing::Layout;

/// How far two sums of the same lengths of a line can lie apart.
const SAME_PLACE: f64 = 1e-3;

/// A piece beside which a second track was laid later, or over which a wire was hung, by
/// where it lies along its path, and what was paid for that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Second {
    pub from: f64,
    pub to: f64,
    pub paid: f64,
}

/// How a path of the network is laid.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Laid {
    pub laying: Laying,
    /// Its tunnels and overpasses, as they were built: what crosses it later, or no longer
    /// lies under it, changes none of them.
    decks: Vec<Deck>,
    /// Where it was laid double, along it.
    double: Vec<[f64; 2]>,
    /// The pieces that have a second track since.
    seconds: Vec<Second>,
    /// Where a wire was over it from the first, along it.
    wire: Vec<[f64; 2]>,
    /// The pieces that have a wire since.
    wired: Vec<Second>,
}

impl Laid {
    /// How a path through `points` is laid that is built now.
    pub fn of(points: &[WorldPoint], world: &dyn TrackWorld) -> Laid {
        let laying = world.laying();
        let decks = world.decks(points);
        let mut double = Vec::new();
        if laying.double {
            let mut from = 0.0;
            let raised = bridge::raised(points, world);
            // A wooden bridge has one track.
            let single = raised
                .iter()
                .filter(|one| one.bridge == Some(BridgeKind::Wood));
            let end = path_length(points);
            for [low, high] in single.map(|one| [one.from(), one.to()]).chain([[end, end]]) {
                if low > from {
                    double.push([from, low]);
                }
                from = high;
            }
        }
        Laid {
            laying,
            decks,
            double,
            seconds: Vec::new(),
            wire: match laying.electric {
                true => vec![[0.0, path_length(points)]],
                false => Vec::new(),
            },
            wired: Vec::new(),
        }
    }

    /// The same of one whose order says no more than what it makes use of
    /// ([`Laying::used`]).
    pub fn used(points: &[WorldPoint], world: &dyn TrackWorld) -> Laid {
        let laying = world.laying().used(points, world);
        Laid::of(points, &As::new(world, laying))
    }

    /// Whether it is one track that nothing but bridges over water takes off the ground.
    pub(crate) fn is_plain(&self) -> bool {
        self.decks.is_empty()
            && self.double.is_empty()
            && self.seconds.is_empty()
            && !self.has_wire()
    }

    /// Whether any of a wire is over it that the company hung.
    fn has_wire(&self) -> bool {
        !self.wire.is_empty() || !self.wired.is_empty()
    }

    fn is_wired(&self, along: f64) -> bool {
        let within = |from: f64, to: f64| from <= along && along <= to;
        self.wire.iter().any(|[from, to]| within(*from, *to))
            || self.wired.iter().any(|one| within(one.from, one.to))
    }

    /// Where a path laid so is double from the first.
    pub fn double(&self) -> &[[f64; 2]] {
        &self.double
    }

    /// The tunnel or the overpass at a distance along the path.
    pub(crate) fn deck_at(&self, along: f64) -> Option<BridgeKind> {
        let mut decks = self.decks.iter();
        let deck = decks.find(|deck| deck.from <= along && along <= deck.to);
        deck.map(|deck| deck.kind)
    }

    fn is_double(&self, along: f64) -> bool {
        let within = |from: f64, to: f64| from <= along && along <= to;
        self.double.iter().any(|[from, to]| within(*from, *to))
            || self.seconds.iter().any(|one| within(one.from, one.to))
    }

    /// How many of the pieces of a path laid so are double.
    pub(super) fn double_pieces(&self, points: &[WorldPoint]) -> usize {
        if self.double.is_empty() {
            return 0;
        }
        let (length, count) = (path_length(points), pieces_of(points));
        let middles = (0..count).map(|piece| length * (piece as f64 + 0.5) / count as f64);
        middles.filter(|middle| self.is_double(*middle)).count()
    }

    /// The part between two distances along the path.
    pub(super) fn part(&self, from: f64, to: f64) -> Laid {
        let within = |a: f64, b: f64| a >= from - SAME_PLACE && b <= to + SAME_PLACE;
        let cut = |stretches: &[[f64; 2]]| -> Vec<[f64; 2]> {
            let cut = stretches.iter().filter_map(|[a, b]| {
                let (a, b) = (a.max(from), b.min(to));
                (a < b).then_some([a - from, b - from])
            });
            cut.collect()
        };
        let decks = self.decks.iter().filter(|deck| {
            let [a, b] = deck.whole();
            within(a, b)
        });
        let later = |pieces: &[Second]| -> Vec<Second> {
            let pieces = pieces.iter().filter(|one| within(one.from, one.to));
            let moved = pieces.map(|one| Second {
                from: one.from - from,
                to: one.to - from,
                paid: one.paid,
            });
            moved.collect()
        };
        Laid {
            laying: self.laying,
            decks: decks.map(|deck| deck.moved(from)).collect(),
            double: cut(&self.double),
            seconds: later(&self.seconds),
            wire: cut(&self.wire),
            wired: later(&self.wired),
        }
    }
}

/// Stretches of a line in its order, those that meet made one.
fn joined(mut found: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    found.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut joined: Vec<[f64; 2]> = Vec::new();
    for [from, to] in found {
        match joined.last_mut() {
            Some(last) if from <= last[1] + SAME_PLACE => last[1] = last[1].max(to),
            _ => joined.push([from, to]),
        }
    }
    joined
}

impl Network {
    /// Where the pieces of a path begin and end along it.
    pub(crate) fn piece_ends_of(&self, path: usize) -> Vec<f64> {
        self.piece_ends(path)
    }

    /// How a path is laid.
    pub fn laid(&self, path: usize) -> &Laid {
        &self.laid[path]
    }

    /// The world as a path that is built finds it: what carries it stays as it was laid.
    pub(super) fn as_built<'a>(&'a self, path: usize, world: &'a dyn TrackWorld) -> As<'a> {
        let laid = &self.laid[path];
        As::built(world, laid.laying, &laid.decks)
    }

    /// The rails of a path the player laid.
    pub(crate) fn rails(
        &self,
        path: usize,
        joined: [Option<f64>; 2],
        world: &dyn TrackWorld,
    ) -> pieces::Rails {
        pieces::Rails::over(&self.paths[path], joined, &self.as_built(path, world))
    }

    /// The legs of a path the player laid that no tunnel takes under the ground.
    pub(super) fn legs_on_the_surface(&self, path: usize) -> Vec<[WorldPoint; 2]> {
        let points = &self.paths[path];
        let decks = self.laid[path].decks.iter();
        let tunnels: Vec<&Deck> = decks.filter(|one| one.kind == BridgeKind::Tunnel).collect();
        if tunnels.is_empty() {
            return points.windows(2).map(|leg| [leg[0], leg[1]]).collect();
        }
        let ends = bridge::vertex_distances(points);
        let mut legs = Vec::new();
        let mut from = 0.0;
        let end = ends[ends.len() - 1];
        for [low, high] in tunnels
            .iter()
            .map(|one| [one.from, one.to])
            .chain([[end; 2]])
        {
            if low > from {
                let line = bridge::places(&ends, from, low, f64::INFINITY).into_iter();
                let line: Vec<WorldPoint> = line
                    .map(|along| bridge::point_at(points, &ends, along))
                    .collect();
                legs.extend(line.windows(2).map(|leg| [leg[0], leg[1]]));
            }
            from = high;
        }
        legs
    }

    /// Where a path through `points` would cross the company's track or another's.
    pub(super) fn crossings(&self, points: &[WorldPoint], world: &dyn TrackWorld) -> Vec<Crossing> {
        let mut found = Vec::new();
        let ends = bridge::vertex_distances(points);
        let bounds = |points: &[WorldPoint]| {
            [0, 1].map(|axis| {
                let along = points.iter().map(|point| point[axis]);
                let low = along.clone().fold(f64::INFINITY, f64::min);
                [low, along.fold(f64::NEG_INFINITY, f64::max)]
            })
        };
        let around = bounds(points);
        let apart = |line: &[WorldPoint]| {
            let other = bounds(line);
            (0..2).any(|axis| other[axis][0] > around[axis][1] || other[axis][1] < around[axis][0])
        };
        let ground = |at: WorldPoint| world.height(at);
        // Where two legs cross, how far along the first, and the cosine between them.
        let cross = |a: &[WorldPoint], b: [WorldPoint; 2]| -> Option<(f64, WorldPoint, f64)> {
            if !segments_intersect(a[0], a[1], b[0], b[1]) {
                return None;
            }
            let u = [a[1][0] - a[0][0], a[1][1] - a[0][1]];
            let v = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
            let w = [b[0][0] - a[0][0], b[0][1] - a[0][1]];
            let area = u[0] * v[1] - u[1] * v[0];
            if area == 0.0 {
                return None;
            }
            let part = ((w[0] * v[1] - w[1] * v[0]) / area).clamp(0.0, 1.0);
            let cosine =
                (u[0] * v[0] + u[1] * v[1]) / (distance(a[0], a[1]) * distance(b[0], b[1]));
            let at = [a[0][0] + u[0] * part, a[0][1] + u[1] * part];
            Some((part, at, cosine.abs()))
        };
        let mut look = |legs: &[[WorldPoint; 2]], below: &dyn Fn(WorldPoint) -> f64| {
            for (index, own) in points.windows(2).enumerate() {
                for leg in legs {
                    if let Some((part, at, cosine)) = cross(own, *leg) {
                        found.push(Crossing {
                            along: ends[index] + (ends[index + 1] - ends[index]) * part,
                            below: below(at),
                            cosine,
                        });
                    }
                }
            }
        };
        for path in 0..self.paths.len() {
            if apart(&self.paths[path]) {
                continue;
            }
            match self.standing_line(path) {
                Some(line) => {
                    let legs: Vec<[WorldPoint; 2]> = line.surface().collect();
                    look(&legs, &|at| {
                        line.height_at(self.along(path, at)) - crate::standing::RAILS_AT
                    });
                }
                None => {
                    let raised = self.raised(path, world);
                    let height = |at: WorldPoint| {
                        let along = self.along(path, at);
                        let own = raised
                            .iter()
                            .filter(|one| one.bridge != Some(BridgeKind::Tunnel));
                        let mut heights = own.filter_map(|one| one.height(along));
                        heights.next().unwrap_or_else(|| ground(at))
                    };
                    look(&self.legs_on_the_surface(path), &height);
                }
            }
        }
        for line in world.others().iter().flat_map(|one| &one.lines) {
            if apart(line.points()) {
                continue;
            }
            let legs: Vec<[WorldPoint; 2]> = line.surface().collect();
            let height = |at: WorldPoint| {
                let (segment, _) = nearest_segment(line.points(), at);
                let before = path_length(&line.points()[..=segment]);
                let along = before + distance(line.points()[segment], at);
                line.height_at(along) - crate::standing::RAILS_AT
            };
            look(&legs, &height);
        }
        found
    }

    /// Whether any track of the network is double.
    pub(crate) fn has_double(&self) -> bool {
        let laid = |laid: &Laid| !laid.double.is_empty() || !laid.seconds.is_empty();
        let stood = || {
            let lines = self
                .standing_lines()
                .into_iter()
                .flat_map(|lines| lines.iter());
            lines
                .flat_map(|line| line.pieces())
                .any(|piece| piece.double)
        };
        self.laid.iter().any(laid) || stood()
    }

    /// Where a path has two tracks, from where to where along it, in its order.
    pub fn double_track(&self, path: usize) -> Vec<[f64; 2]> {
        let laid = &self.laid[path];
        let mut found = laid.double.clone();
        found.extend(laid.seconds.iter().map(|one| [one.from, one.to]));
        if let Some(line) = self.standing_line(path) {
            let ends = bridge::vertex_distances(line.points());
            let pieces = line.pieces().iter().zip(ends.windows(2));
            let pieces = pieces.filter(|(piece, _)| piece.double);
            found.extend(pieces.map(|(_, ends)| [ends[0], ends[1]]));
        }
        joined(found)
    }

    /// Whether the pieces of a path are single, double or between the two: a double one is
    /// that where single track joins it.
    pub fn layouts(&self, path: usize) -> Vec<Layout> {
        let ends = self.piece_ends(path);
        let laid = &self.laid[path];
        let middle = |pair: &[f64]| (pair[0] + pair[1]) / 2.0;
        let own = ends.windows(2).map(|pair| laid.is_double(middle(pair)));
        let mut double: Vec<bool> = own.collect();
        let mut stood: Vec<Option<Layout>> = vec![None; double.len()];
        if let Some(line) = self.standing_line(path) {
            let whole = line.whole_pieces().map(|(piece, _)| piece.layout);
            for (index, layout) in whole.enumerate() {
                // As the map has it, but for what was laid beside it.
                if !double[index] || layout == Layout::Double {
                    stood[index] = Some(layout);
                    double[index] = layout != Layout::Single;
                }
            }
        }
        if !double.contains(&true) {
            return vec![Layout::Single; double.len()];
        }
        let last = double.len() - 1;
        let later = !laid.seconds.is_empty();
        let beyond = [0, 1].map(|end| self.runs_on_single(path, end));
        let single = |index: usize| {
            let before = if index == 0 {
                beyond[0]
            } else {
                !double[index - 1]
            };
            let after = if index == last {
                beyond[1]
            } else {
                !double[index + 1]
            };
            before || after
        };
        (0..double.len())
            .map(|index| match (stood[index], double[index]) {
                // One between the two, with two tracks on either side since.
                (Some(Layout::Transition), _) if later && !single(index) => Layout::Double,
                (Some(layout), _) => layout,
                (None, false) => Layout::Single,
                (None, true) if single(index) => Layout::Transition,
                (None, true) => Layout::Double,
            })
            .collect()
    }

    /// Whether single track runs on from an end of a path.
    fn runs_on_single(&self, path: usize, end: u8) -> bool {
        let at_end = |path: usize, end: u8| {
            let along = if end == 0 {
                1.0
            } else {
                path_length(&self.paths[path]) - 1.0
            };
            self.is_double_at(path, along)
        };
        let points = &self.paths[path];
        let at = points[if end == 0 { 0 } else { points.len() - 1 }];
        match self.joins[path][usize::from(end)] {
            Some(Join::CommittedEnd { path: other, end }) => !at_end(other, end),
            Some(Join::Branch { path: other }) => {
                let along = self.along(other, at);
                ![-1.0, 1.0]
                    .iter()
                    .any(|step| self.is_double_at(other, along + step))
            }
            _ => {
                let named = Some(Join::CommittedEnd { path, end });
                self.joins.iter().enumerate().any(|(other, joins)| {
                    let mut ends = joins.iter().enumerate();
                    ends.any(|(own, join)| *join == named && !at_end(other, own as u8))
                })
            }
        }
    }

    /// Whether a path has two tracks at a distance along it.
    fn is_double_at(&self, path: usize, along: f64) -> bool {
        let stood = self.standing_line(path);
        stood.is_some_and(|line| line.piece_at(along).double) || self.laid[path].is_double(along)
    }

    /// The pieces of `chosen` that can be given a second track, with the whole of every
    /// stone or steel bridge, tunnel and overpass that any of them is on, and what each
    /// would cost at the company's prices. No wooden bridge takes two.
    pub(crate) fn seconds_for(
        &self,
        pieces: &Pieces,
        chosen: &BTreeSet<usize>,
        world: &dyn TrackWorld,
    ) -> Vec<(usize, Second)> {
        let mut found = Vec::new();
        let paths: BTreeSet<usize> = chosen.iter().map(|one| pieces.place(*one).0).collect();
        for path in paths {
            let ends = self.piece_ends(path);
            let raised = self.raised(path, world);
            let carrier = |piece: usize| {
                let middle = (ends[piece] + ends[piece + 1]) / 2.0;
                let on = raised.iter().position(|one| {
                    one.bridge.is_some() && one.from() <= middle && middle <= one.to()
                });
                on.map(|on| (on, raised[on].bridge))
            };
            let named = |piece: &usize| chosen.contains(&pieces.number(path, *piece));
            let whole: BTreeSet<usize> = (0..pieces.on(path))
                .filter(named)
                .filter_map(|piece| carrier(piece).map(|(on, _)| on))
                .collect();
            let layouts = self.layouts(path);
            let able: Vec<usize> = (0..pieces.on(path))
                .filter(|piece| {
                    let on = carrier(*piece);
                    let wood = on.is_some_and(|(_, kind)| kind == Some(BridgeKind::Wood));
                    let asked = named(piece) || on.is_some_and(|(on, _)| whole.contains(&on));
                    asked && layouts[*piece] == Layout::Single && !wood
                })
                .collect();
            if able.is_empty() {
                continue;
            }
            let prices = self.prices_of_seconds(path, &ends, world);
            found.extend(able.into_iter().map(|piece| {
                let second = Second {
                    from: ends[piece],
                    to: ends[piece + 1],
                    paid: prices[piece],
                };
                (path, second)
            }));
        }
        found
    }

    /// What a second track beside each piece of a path costs. Nothing in a sandbox.
    fn prices_of_seconds(&self, path: usize, ends: &[f64], world: &dyn TrackWorld) -> Vec<f64> {
        let Some(funds) = world.funds() else {
            return vec![0.0; ends.len() - 1];
        };
        match world.piece_factors() {
            Some(factors) => {
                let wired = self.wires(path);
                self.prices_by(path, world, &|piece, lies| {
                    factors.second(lies, wired[piece])
                })
            }
            // Of a price by the unit the same part.
            None => {
                let raised = self.raised(path, world);
                let price = |pair: &[f64]| {
                    let middle = (pair[0] + pair[1]) / 2.0;
                    let on = raised
                        .iter()
                        .filter(|one| one.from() <= middle && middle <= one.to())
                        .find_map(|one| one.bridge);
                    let unit = on.map_or(funds.track_per_unit, BridgeKind::per_unit);
                    (pair[1] - pair[0]) * unit * pieces::SECOND
                };
                ends.windows(2).map(price).collect()
            }
        }
    }

    /// Records a second track beside pieces that are there.
    pub(crate) fn record_second(&mut self, pieces: Vec<(usize, Second)>) {
        for (path, piece) in &pieces {
            self.laid[*path].seconds.push(*piece);
        }
        self.builds.push(Build::Second(pieces));
    }

    /// Whether the last thing built is a second track or a wire.
    pub(crate) fn ends_with_a_second(&self) -> bool {
        matches!(self.builds.last(), Some(Build::Second(_) | Build::Wire(_)))
    }

    /// What each piece of a path costs by a price for how it lies.
    fn prices_by(
        &self,
        path: usize,
        world: &dyn TrackWorld,
        price: &dyn Fn(usize, pieces::Lies) -> f64,
    ) -> Vec<f64> {
        let lies = match self.standing_line(path) {
            Some(line) => pieces::lies_standing(line, world),
            None => pieces::lies_of(&self.paths[path], &self.as_built(path, world)),
        };
        let prices = lies.into_iter().enumerate();
        prices.map(|(piece, lies)| price(piece, lies)).collect()
    }

    /// Over which pieces of a path a wire hangs.
    pub fn wires(&self, path: usize) -> Vec<bool> {
        let ends = self.piece_ends(path);
        let laid = &self.laid[path];
        let line = self.standing_line(path);
        let wired = |pair: &[f64]| {
            let middle = (pair[0] + pair[1]) / 2.0;
            line.is_some_and(|line| line.piece_at(middle).electric) || laid.is_wired(middle)
        };
        ends.windows(2).map(wired).collect()
    }

    /// Whether a wire hangs over any track of the network.
    pub(crate) fn has_wire(&self) -> bool {
        let lines = self.standing_lines().into_iter().flat_map(|all| all.iter());
        let stood = || {
            let mut pieces = lines.flat_map(|line| line.pieces());
            pieces.any(|piece| piece.electric)
        };
        self.laid.iter().any(Laid::has_wire) || stood()
    }

    /// Where a wire hangs over a path, from where to where along it, in its order.
    pub fn wire_over(&self, path: usize) -> Vec<[f64; 2]> {
        let laid = &self.laid[path];
        let mut found = laid.wire.clone();
        found.extend(laid.wired.iter().map(|one| [one.from, one.to]));
        if let Some(line) = self.standing_line(path) {
            let ends = bridge::vertex_distances(line.points());
            let pieces = line.pieces().iter().zip(ends.windows(2));
            let pieces = pieces.filter(|(piece, _)| piece.electric);
            found.extend(pieces.map(|(_, ends)| [ends[0], ends[1]]));
        }
        joined(found)
    }

    /// The pieces of `chosen` that have no wire, with the whole of every bridge, tunnel and
    /// overpass that any of them is on, and what each would cost at the company's prices
    /// (`0x00493960`).
    pub(crate) fn wires_for(
        &self,
        pieces: &Pieces,
        chosen: &BTreeSet<usize>,
        world: &dyn TrackWorld,
    ) -> Vec<(usize, Second)> {
        let mut found = Vec::new();
        let paths: BTreeSet<usize> = chosen.iter().map(|one| pieces.place(*one).0).collect();
        for path in paths {
            let (ends, raised) = (self.piece_ends(path), self.raised(path, world));
            let carrier = |piece: usize| {
                let middle = (ends[piece] + ends[piece + 1]) / 2.0;
                raised.iter().position(|one| {
                    one.bridge.is_some() && one.from() <= middle && middle <= one.to()
                })
            };
            let named = |piece: &usize| chosen.contains(&pieces.number(path, *piece));
            let whole: BTreeSet<usize> = (0..pieces.on(path))
                .filter(named)
                .filter_map(carrier)
                .collect();
            let wired = self.wires(path);
            let bare = |piece: &usize| {
                let on = carrier(*piece).is_some_and(|on| whole.contains(&on));
                (named(piece) || on) && !wired[*piece]
            };
            let bare: Vec<usize> = (0..pieces.on(path)).filter(bare).collect();
            if bare.is_empty() {
                continue;
            }
            let layouts = self.layouts(path);
            let prices = match (world.funds(), world.piece_factors()) {
                (Some(_), Some(factors)) => self.prices_by(path, world, &|piece, lies| {
                    factors.wire(lies, layouts[piece] != Layout::Single)
                }),
                _ => vec![0.0; ends.len() - 1],
            };
            found.extend(bare.into_iter().map(|piece| {
                let one = Second {
                    from: ends[piece],
                    to: ends[piece + 1],
                    paid: prices[piece],
                };
                (path, one)
            }));
        }
        found
    }

    /// Records a wire over pieces that are there.
    pub(crate) fn record_wire(&mut self, pieces: Vec<(usize, Second)>) {
        for (path, piece) in &pieces {
            self.laid[*path].wired.push(*piece);
        }
        self.builds.push(Build::Wire(pieces));
    }

    /// What was paid for second tracks and wires that no undo takes back, by path.
    pub(crate) fn settled_seconds(&self) -> f64 {
        let settled = self
            .stood
            .as_ref()
            .map_or(&[][..], |stood| &stood.alone.laid);
        settled
            .iter()
            .flat_map(|laid| laid.seconds.iter().chain(&laid.wired))
            .map(|one| one.paid)
            .sum()
    }

    /// What was paid for the second track beside each piece of a path, and for its wire.
    pub(crate) fn paid_for_seconds(&self, path: usize, pieces: &Pieces) -> Vec<f64> {
        let mut paid = vec![0.0; pieces.on(path)];
        let laid = &self.laid[path];
        if laid.seconds.is_empty() && laid.wired.is_empty() {
            return paid;
        }
        let ends = self.piece_ends(path);
        for one in laid.seconds.iter().chain(&laid.wired) {
            let middle = (one.from + one.to) / 2.0;
            let piece = ends[1..].partition_point(|end| *end < middle);
            paid[piece.min(ends.len() - 2)] += one.paid;
        }
        paid
    }
}
