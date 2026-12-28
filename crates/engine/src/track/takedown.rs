//! Taking track and stations off the network (#425, `docs/evidence/taking-down-v1.md`):
//! its lines in pieces, which of them hang together, and the network without some.
//!
//! A line that stood as the game began has the map's own pieces. One the player laid is
//! cut in equal pieces of the original's length or a little less, as its price and its
//! territories count it.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use super::*;

/// How far two sums of the same lengths of a line can lie apart.
const SAME_PLACE: f64 = 1e-3;

/// Pieces of track that lie one after another on a path of the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Stretch {
    pub path: usize,
    /// The first piece and the last one, by their place on the path.
    pub from: usize,
    pub to: usize,
}

/// The pieces of a network: numbered through, path after path.
#[derive(Debug, Clone, Default)]
pub struct Pieces {
    /// Where the pieces of each path begin and end along it.
    ends: Vec<Vec<f64>>,
    /// The number of each path's first piece.
    first: Vec<usize>,
    /// The pieces each one is joined to.
    beside: Vec<Vec<usize>>,
    /// The paths again, for where a piece lies.
    paths: Vec<Vec<WorldPoint>>,
}

impl Pieces {
    /// How many there are.
    pub fn count(&self) -> usize {
        self.beside.len()
    }

    /// How many a path has.
    pub fn on(&self, path: usize) -> usize {
        self.ends.get(path).map_or(0, |ends| ends.len() - 1)
    }

    /// The number of a piece of a path.
    pub fn number(&self, path: usize, piece: usize) -> usize {
        self.first[path] + piece
    }

    /// The path of a piece, and its place there.
    pub fn place(&self, number: usize) -> (usize, usize) {
        let path = self.first.partition_point(|first| *first <= number) - 1;
        (path, number - self.first[path])
    }

    /// The pieces of a list of stretches. `None` where one of them is none.
    pub fn of(&self, stretches: &[Stretch]) -> Option<BTreeSet<usize>> {
        let mut found = BTreeSet::new();
        for one in stretches {
            if one.from > one.to || one.to >= self.on(one.path) {
                return None;
            }
            found.extend((one.from..=one.to).map(|piece| self.number(one.path, piece)));
        }
        Some(found)
    }

    /// The same as stretches, as long as they can be.
    pub fn stretches(&self, pieces: &BTreeSet<usize>) -> Vec<Stretch> {
        let mut found: Vec<Stretch> = Vec::new();
        for number in pieces {
            let (path, piece) = self.place(*number);
            match found.last_mut() {
                Some(last) if last.path == path && last.to + 1 == piece => last.to = piece,
                _ => found.push(Stretch {
                    path,
                    from: piece,
                    to: piece,
                }),
            }
        }
        found
    }

    /// The line of a stretch.
    pub fn line(&self, stretch: Stretch) -> Vec<WorldPoint> {
        let ends = &self.ends[stretch.path];
        part(
            &self.paths[stretch.path],
            ends[stretch.from],
            ends[stretch.to + 1],
        )
    }

    /// The pieces at a point of a path: two where they meet.
    fn at(&self, path: usize, at: WorldPoint) -> Vec<usize> {
        let along = along(&self.paths[path], at);
        self.around(path, along)
    }

    fn around(&self, path: usize, along: f64) -> Vec<usize> {
        let legs = self.ends[path].windows(2).enumerate();
        legs.filter(|(_, leg)| (leg[0] - SAME_PLACE..=leg[1] + SAME_PLACE).contains(&along))
            .map(|(piece, _)| self.number(path, piece))
            .collect()
    }

    /// The nearest piece to a place among those `wanted` holds for, and how far off its
    /// line is.
    pub fn nearest(&self, at: WorldPoint, wanted: impl Fn(usize) -> bool) -> Option<(usize, f64)> {
        let mut best: Option<(usize, f64)> = None;
        for (path, points) in self.paths.iter().enumerate() {
            let mut walked = 0.0;
            for leg in points.windows(2) {
                let on = nearest_on_segment(at, leg[0], leg[1]);
                let away = distance(on, at);
                if best.is_none_or(|(_, least)| away < least) {
                    let along = walked + distance(leg[0], on);
                    let found = self
                        .around(path, along)
                        .into_iter()
                        .find(|one| wanted(*one));
                    if let Some(found) = found {
                        best = Some((found, away));
                    }
                }
                walked += distance(leg[0], leg[1]);
            }
        }
        best
    }

    /// The pieces on a line that runs over the network's track.
    pub(crate) fn under(&self, line: &[WorldPoint]) -> BTreeSet<usize> {
        // Places close enough to miss no piece.
        const STEP: f64 = crate::bridge::PIECE / 4.0;
        const ON: f64 = 0.01;
        let mut places: Vec<WorldPoint> = line.first().copied().into_iter().collect();
        for leg in line.windows(2) {
            let parts = (distance(leg[0], leg[1]) / STEP).ceil().max(1.0) as usize;
            places.extend((1..=parts).map(|part| {
                let share = part as f64 / parts as f64;
                [0, 1].map(|axis| leg[0][axis] + (leg[1][axis] - leg[0][axis]) * share)
            }));
        }
        let mut found = BTreeSet::new();
        for (path, points) in self.paths.iter().enumerate() {
            let bounds = |axis: usize| {
                let along = points.iter().map(|point| point[axis]);
                let low = along.clone().fold(f64::INFINITY, f64::min) - ON;
                low..=along.fold(f64::NEG_INFINITY, f64::max) + ON
            };
            let (x, z) = (bounds(0), bounds(1));
            for at in &places {
                if !x.contains(&at[0]) || !z.contains(&at[1]) {
                    continue;
                }
                if nearest_segment(points, *at).1 <= ON {
                    found.extend(self.at(path, *at));
                }
            }
        }
        found
    }

    /// The pieces that ways over the track run on, each way given by its points, which are
    /// the track's own.
    pub(crate) fn on_ways<'a>(
        &self,
        ways: impl Iterator<Item = &'a [[f64; 3]]>,
    ) -> BTreeSet<usize> {
        type Point = [u64; 2];
        // Both zeros are one place.
        let point = |x: f64, z: f64| [x, z].map(|part| (part + 0.0).to_bits());
        let mut legs: HashMap<[Point; 2], (usize, usize)> = HashMap::new();
        let along: Vec<Vec<f64>> = (self.paths.iter())
            .map(|points| crate::bridge::vertex_distances(points))
            .collect();
        for (path, points) in self.paths.iter().enumerate() {
            for (leg, pair) in points.windows(2).enumerate() {
                let [a, b] = [pair[0], pair[1]].map(|[x, z]| point(x, z));
                legs.entry([a, b]).or_insert((path, leg));
                legs.entry([b, a]).or_insert((path, leg));
            }
        }
        let mut run: BTreeSet<(usize, usize)> = BTreeSet::new();
        for way in ways {
            run.extend(way.windows(2).filter_map(|pair| {
                let ends = [pair[0], pair[1]].map(|[x, z, _]| point(x, z));
                legs.get(&ends).copied()
            }));
        }
        let mut found = BTreeSet::new();
        for (path, leg) in run {
            let (from, to) = (along[path][leg], along[path][leg + 1]);
            let ends = &self.ends[path];
            let first = ends.partition_point(|end| *end <= from + SAME_PLACE);
            let last = ends.partition_point(|end| *end < to - SAME_PLACE);
            found.extend((first.max(1)..=last.min(ends.len() - 1)).map(|end| {
                // The piece that ends there.
                self.number(path, end - 1)
            }));
        }
        found
    }

    /// The pieces no more than `steps` joints from any of `start`, with those.
    pub fn within(&self, start: &BTreeSet<usize>, steps: usize) -> BTreeSet<usize> {
        let mut found = start.clone();
        let mut edge: Vec<usize> = start.iter().copied().collect();
        for _ in 0..steps {
            let next: Vec<usize> = edge
                .iter()
                .flat_map(|piece| &self.beside[*piece])
                .copied()
                .filter(|piece| found.insert(*piece))
                .collect();
            edge = next;
        }
        found
    }

    /// The pieces from one to another by the fewest between, with both. `None` where no
    /// track joins them.
    pub fn between(&self, from: usize, to: usize) -> Option<BTreeSet<usize>> {
        let mut before: BTreeMap<usize, usize> = BTreeMap::from([(from, from)]);
        let mut open = VecDeque::from([from]);
        while let Some(piece) = open.pop_front() {
            if piece == to {
                let mut way = BTreeSet::from([to]);
                let mut at = to;
                while at != from {
                    at = before[&at];
                    way.insert(at);
                }
                return Some(way);
            }
            for next in &self.beside[piece] {
                before.entry(*next).or_insert_with(|| {
                    open.push_back(*next);
                    piece
                });
            }
        }
        None
    }

    /// The pieces a line runs on to from one: those it meets where no third does.
    fn onward(&self, piece: usize) -> Vec<usize> {
        let beside = &self.beside[piece];
        let alone = |next: &&usize| {
            let mut others = beside.iter().filter(|other| other != next);
            !others.any(|other| self.beside[**next].contains(other))
        };
        beside.iter().filter(alone).copied().collect()
    }

    /// The pieces on both sides of one as far as the line runs on without another that
    /// joins it, and without any `stop` holds for.
    pub fn line_through(&self, piece: usize, stop: impl Fn(usize) -> bool) -> BTreeSet<usize> {
        let mut found = BTreeSet::from([piece]);
        let ways = self.onward(piece);
        // Another line joins this very piece.
        if ways.len() > 2 {
            return found;
        }
        for first in ways {
            let mut next = Some(first);
            while let Some(at) = next.filter(|at| !stop(*at) && found.insert(*at)) {
                let ways = self.onward(at);
                let mut ways = ways.iter().filter(|_| ways.len() <= 2);
                next = ways.find(|next| !found.contains(next)).copied();
            }
        }
        found
    }
}

/// How far along a line the point of it nearest to `at` is.
fn along(points: &[WorldPoint], at: WorldPoint) -> f64 {
    let (segment, _) = nearest_segment(points, at);
    let on = nearest_on_segment(at, points[segment], points[segment + 1]);
    path_length(&points[..=segment]) + distance(points[segment], on)
}

/// The part of a line between two distances along it: its own points between them, and
/// one at each end.
fn part(points: &[WorldPoint], from: f64, to: f64) -> Vec<WorldPoint> {
    let ends = crate::bridge::vertex_distances(points);
    let end = |along: f64| {
        let near = ends.iter().position(|at| (at - along).abs() <= SAME_PLACE);
        near.map_or_else(
            || crate::bridge::point_at(points, &ends, along),
            |vertex| points[vertex],
        )
    };
    let inner = ends.iter().zip(points);
    let inner = inner.filter(|(at, _)| **at > from + SAME_PLACE && **at < to - SAME_PLACE);
    let mut line = vec![end(from)];
    line.extend(inner.map(|(_, point)| *point));
    line.push(end(to));
    line
}

/// What is left of a path: the pieces from one to another.
struct Kept {
    path: usize,
    from: usize,
    to: usize,
}

/// A thing built on the network that an undo can take back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BuildKind {
    Path,
    /// A second track beside some that was there.
    Second,
    /// A station with its own track, which is a path too.
    OwnTrack,
    /// A station on track that was there.
    Stand,
    /// A tower or a shed, by its place among the company's buildings.
    Service(usize),
}

/// A network without some of its pieces, and what of the old one its paths are.
pub(crate) struct Cut {
    pub network: Network,
    /// For each new path the old one and the pieces of it that it has.
    pub from: Vec<Stretch>,
}

impl Network {
    /// Where the pieces of a path begin and end along it.
    pub(super) fn piece_ends(&self, path: usize) -> Vec<f64> {
        if let Some(line) = self.standing_line(path) {
            return line.piece_ends();
        }
        let length = path_length(&self.paths[path]);
        let count = (length / crate::bridge::PIECE).ceil().max(1.0) as usize;
        let end = |piece: usize| length * piece as f64 / count as f64;
        (0..=count).map(end).collect()
    }

    /// Its pieces, and how they are joined.
    pub fn pieces(&self) -> Pieces {
        let ends: Vec<Vec<f64>> = (0..self.paths.len())
            .map(|path| self.piece_ends(path))
            .collect();
        let mut first = Vec::with_capacity(ends.len());
        let mut count = 0;
        for ends in &ends {
            first.push(count);
            count += ends.len() - 1;
        }
        let mut pieces = Pieces {
            ends,
            first,
            beside: vec![Vec::new(); count],
            paths: self.paths.clone(),
        };
        let mut joints: Vec<[usize; 2]> = Vec::new();
        for path in 0..self.paths.len() {
            let own = |piece: usize| pieces.number(path, piece);
            let last = pieces.on(path) - 1;
            joints.extend((0..last).map(|piece| [own(piece), own(piece + 1)]));
            for (end, join) in self.joins[path].iter().enumerate() {
                let (piece, at) = match end {
                    0 => (own(0), self.paths[path][0]),
                    _ => (own(last), self.paths[path][self.paths[path].len() - 1]),
                };
                match join {
                    Some(Join::CommittedEnd { path: other, end }) => {
                        let place = if *end == 0 { 0 } else { pieces.on(*other) - 1 };
                        joints.push([piece, pieces.number(*other, place)]);
                    }
                    Some(Join::Branch { path: other }) => {
                        let there = pieces.at(*other, at);
                        joints.extend(there.into_iter().map(|other| [piece, other]));
                    }
                    _ => {}
                }
            }
        }
        for [a, b] in joints {
            if a != b && !pieces.beside[a].contains(&b) {
                pieces.beside[a].push(b);
                pieces.beside[b].push(a);
            }
        }
        pieces
    }

    /// The pieces a station's trains stop at. None for a station no track reaches.
    pub fn pieces_at_station(&self, pieces: &Pieces, station: usize) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        let stand = self.stands.iter().find(|stand| stand.station == station);
        if let Some(stand) = stand {
            found.extend(pieces.at(stand.path, stand.at));
        }
        if let Some(path) = self.track_of(station) {
            // Its middle, where trains stop.
            found.extend(pieces.at(path, self.paths[path][1]));
        }
        for (path, joins) in self.joins.iter().enumerate() {
            for (end, join) in joins.iter().enumerate() {
                let own = matches!(join, Some(Join::Station { station: id, .. }) if *id == station);
                if own {
                    let piece = if end == 0 { 0 } else { pieces.on(path) - 1 };
                    found.insert(pieces.number(path, piece));
                }
            }
        }
        found
    }

    /// The pieces at a point of the line of a path.
    pub fn pieces_at(&self, pieces: &Pieces, path: usize, at: WorldPoint) -> BTreeSet<usize> {
        pieces.at(path, at).into_iter().collect()
    }

    /// `chosen` with the whole of every bridge, tunnel and overpass that any of it is on,
    /// from the foot of one ramp to that of the other (`0x004937f0`).
    pub fn with_structures(
        &self,
        pieces: &Pieces,
        chosen: &BTreeSet<usize>,
        world: &dyn TrackWorld,
    ) -> BTreeSet<usize> {
        let mut found = chosen.clone();
        let paths: BTreeSet<usize> = chosen.iter().map(|one| pieces.place(*one).0).collect();
        for path in paths {
            for [from, to] in self.off_the_ground(path, world) {
                let ends = &pieces.ends[path];
                let whole = (0..pieces.on(path))
                    .filter(|piece| {
                        ends[piece + 1] > from + SAME_PLACE && ends[*piece] < to - SAME_PLACE
                    })
                    .map(|piece| pieces.number(path, piece));
                let whole: Vec<usize> = whole.collect();
                if whole.iter().any(|piece| found.contains(piece)) {
                    found.extend(whole);
                }
            }
        }
        found
    }

    /// Where a path is off the ground: each bridge or tunnel with its ramps, from where to
    /// where along it.
    fn off_the_ground(&self, path: usize, world: &dyn TrackWorld) -> Vec<[f64; 2]> {
        let mut found: Vec<[f64; 2]> = Vec::new();
        for one in self.raised(path, world) {
            match found.last_mut() {
                Some(last) if one.from() <= last[1] + SAME_PLACE => last[1] = one.to(),
                _ => found.push([one.from(), one.to()]),
            }
        }
        found
    }

    /// How dear each piece of a path that the player laid is against one on the ground.
    pub(crate) fn dearness(
        &self,
        path: usize,
        pieces: &Pieces,
        world: &dyn TrackWorld,
    ) -> Vec<f64> {
        let raised = self.raised(path, world);
        let ends = &pieces.ends[path];
        let laying = self.laid(path).laying;
        let of = |piece: usize| {
            let middle = (ends[piece] + ends[piece + 1]) / 2.0;
            let on = raised
                .iter()
                .find(|one| one.bridge.is_some() && one.from() <= middle && middle <= one.to());
            let kind = on.and_then(|one| one.bridge);
            let times = kind.map_or(1.0, |kind| f64::from(kind.times_track()));
            match laying.doubles(kind) {
                true => times * f64::from(crate::pieces::DOUBLE),
                false => times,
            }
        };
        (0..pieces.on(path)).map(of).collect()
    }

    /// The network without `gone`. What is left of a path is a path of its own on either
    /// side of a gap; those that stood as the game began come first, as before. Where a
    /// line ran on into what is gone it has a free end. Nothing of what is left can be
    /// undone.
    pub(crate) fn without_pieces(&self, pieces: &Pieces, gone: &BTreeSet<usize>) -> Cut {
        let mut kept: Vec<Kept> = Vec::new();
        for path in 0..self.paths.len() {
            let mut run: Option<usize> = None;
            for piece in 0..=pieces.on(path) {
                let stays = piece < pieces.on(path) && !gone.contains(&pieces.number(path, piece));
                match (stays, run) {
                    (true, None) => run = Some(piece),
                    (false, Some(from)) => {
                        kept.push(Kept {
                            path,
                            from,
                            to: piece - 1,
                        });
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        let paths: Vec<Vec<WorldPoint>> = kept
            .iter()
            .map(|one| {
                if one.from == 0 && one.to + 1 == pieces.on(one.path) {
                    return self.paths[one.path].clone();
                }
                let ends = &pieces.ends[one.path];
                part(&self.paths[one.path], ends[one.from], ends[one.to + 1])
            })
            .collect();
        let laid = kept.iter().map(|one| {
            let ends = &pieces.ends[one.path];
            if one.from == 0 && one.to + 1 == pieces.on(one.path) {
                return self.laid[one.path].clone();
            }
            self.laid[one.path].part(ends[one.from], ends[one.to + 1])
        });
        let laid: Vec<Laid> = laid.collect();
        // The new path that has an end of an old one, or a point of it.
        let with_end = |path: usize, end: u8| {
            let last = pieces.on(path) - 1;
            kept.iter().position(|one| {
                one.path == path
                    && if end == 0 {
                        one.from == 0
                    } else {
                        one.to == last
                    }
            })
        };
        let with_point = |path: usize, at: WorldPoint| {
            (0..kept.len()).find(|new| kept[*new].path == path && paths[*new].contains(&at))
        };
        let mut joins: Vec<[Option<Join>; 2]> = Vec::with_capacity(kept.len());
        // The first of the lines that branched off at a place where nothing is left.
        let mut loose: Vec<(WorldPoint, usize)> = Vec::new();
        for (new, one) in kept.iter().enumerate() {
            let whole = [one.from == 0, one.to + 1 == pieces.on(one.path)];
            let at = [paths[new][0], paths[new][paths[new].len() - 1]];
            let mut own = [None; 2];
            for end in 0..2 {
                let old = self.joins[one.path][end].filter(|_| whole[end]);
                own[end] = match old {
                    Some(Join::CommittedEnd { path, end }) => {
                        with_end(path, end).map(|path| Join::CommittedEnd { path, end })
                    }
                    Some(Join::Branch { path }) => match with_point(path, at[end]) {
                        Some(path) => Some(Join::Branch { path }),
                        None => match loose.iter().find(|(place, _)| *place == at[end]) {
                            Some((_, path)) => Some(Join::Branch { path: *path }),
                            None => {
                                loose.push((at[end], new));
                                None
                            }
                        },
                    },
                    other => other,
                };
            }
            joins.push(own);
        }
        let mut network = Network {
            commits: kept.len(),
            ..Network::default()
        };
        for join in joins.iter().flatten().flatten() {
            match join {
                Join::ChainEnd { piece, .. } => network.extended.push(*piece),
                Join::Station { station, .. } => network.attached.push(*station),
                _ => {}
            }
        }
        for (new, points) in paths.iter().enumerate() {
            let last = points[points.len() - 1];
            for (end, at) in [(0u8, points[0]), (1, last)] {
                match joins[new][usize::from(end)] {
                    Some(Join::Station { .. }) => {
                        network.live_ends.push((at, new, end));
                        continue;
                    }
                    Some(_) => continue,
                    None => {}
                }
                let named =
                    |join: &Option<Join>| *join == Some(Join::CommittedEnd { path: new, end });
                if joins.iter().flatten().any(named) {
                    network.consumed_ends.push((at, new, end));
                    continue;
                }
                // Another line that branches off at the very end runs on from it.
                let branches = joins.iter().enumerate().any(|(other, joins)| {
                    joins.iter().enumerate().any(|(end, join)| {
                        let line = &paths[other];
                        let place = if end == 0 { 0 } else { line.len() - 1 };
                        *join == Some(Join::Branch { path: new }) && line[place] == at
                    })
                });
                if !branches {
                    network.live_ends.push((at, new, end));
                }
            }
        }
        for (path, station) in &self.station_tracks {
            if let Some(path) = with_point(*path, self.paths[*path][1]) {
                network.station_tracks.push((path, *station));
            }
        }
        for stand in &self.stands {
            if let Some(path) = with_point(stand.path, stand.at) {
                network.stands.push(Stand {
                    path,
                    ..stand.clone()
                });
            }
        }
        (network.paths, network.joins, network.laid) = (paths, joins, laid);
        let lines: Vec<StandingLine> = kept
            .iter()
            .filter_map(|one| {
                let line = self.standing_line(one.path)?;
                Some(line.part(one.from, one.to))
            })
            .collect();
        Cut {
            network: network.for_good(lines),
            from: kept
                .iter()
                .map(|one| Stretch {
                    path: one.path,
                    from: one.from,
                    to: one.to,
                })
                .collect(),
        }
    }

    /// The network without a station. Its track stays, as any other.
    pub(crate) fn without_station(&self, station: usize) -> Network {
        let mut network = self.clone();
        network.attached.retain(|id| *id != station);
        network.stands.retain(|stand| stand.station != station);
        network.station_tracks.retain(|(_, id)| *id != station);
        for join in network.joins.iter_mut().flatten() {
            // The end is among the free ones already.
            if matches!(join, Some(Join::Station { station: id, .. }) if *id == station) {
                *join = None;
            }
        }
        let lines = self.standing_lines();
        let lines = lines.map_or_else(Vec::new, |lines| lines.to_vec());
        network.for_good(lines)
    }

    /// What an undo could take back, oldest first.
    pub(crate) fn build_kinds(&self) -> Vec<BuildKind> {
        let kind = |build: &Build| match build {
            Build::Path(..) => BuildKind::Path,
            Build::Second(_) | Build::Wire(_) => BuildKind::Second,
            Build::Station { .. } => BuildKind::OwnTrack,
            Build::Stand { .. } => BuildKind::Stand,
            Build::Service { building, .. } => BuildKind::Service(*building),
        };
        self.builds.iter().map(kind).collect()
    }

    /// The same network with nothing on it that an undo could take back.
    pub(super) fn for_good(mut self, lines: Vec<StandingLine>) -> Network {
        (self.stood, self.builds) = (None, Vec::new());
        Network {
            stood: Some(Arc::new(Stood {
                lines: Arc::new(lines),
                alone: self.clone(),
            })),
            ..self
        }
    }

    /// Whether other track joins or branches off a path.
    pub(crate) fn is_joined(&self, path: usize) -> bool {
        let own = self.joins[path].iter().any(Option::is_some);
        let named = |join: &Join| matches!(join, Join::CommittedEnd { path: to, .. } | Join::Branch { path: to } if *to == path);
        own || self.joins.iter().flatten().flatten().any(named)
    }
}
