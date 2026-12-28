//! The scene from a session (milestone 9 claim C4, slice 2, #189): the
//! world-model view a session holds, as a [`SceneInput`].
//!
//! Trains are placed by the **#149 pose contract** (`docs/m9-client-ui.md`
//! section 2, item 7). The movement model's interpolated point is not a
//! world position for a saved piece: it interpolates the legacy origin
//! tuple, whose third value is the first corner's `x`. So a train is placed
//! from its path's pieces and its [`Pose`] only (the leg and the fraction
//! along it), mapped onto world geometry:
//!
//! - a saved piece's **world centre** is its anchor `(+12, +16)` read as
//!   world `(x, z)`; a built vertex is its own world point;
//! - a leg between two saved pieces runs from the first centre through the
//!   midpoint of the edge the two quads share to the second centre;
//! - **fallback:** when the quads share no edge, a quad is not convex, or an
//!   anchor lies outside its quad, the leg is the straight segment between
//!   the centres and the train carries the reason as a badge;
//! - a leg with a built vertex is the player's straight declared segment.
//!
//! The train's head is at the leg's fraction of the leg's world length,
//! along the whole path's world centre line, so its vehicles follow the
//! centre line back across earlier legs.

use crate::scene::{
    cumulative_lengths, BuildingKind, Extent, Fallback, FootprintInput, Orientation,
    PlayerPathInput, SavedPieceInput, SceneInput, TerrainInput, TrainInput, LANE, OTHERS_TRACK,
};
use crate::WorldPoint;
use engine::bridge::{self, RailPoint, Raised};
use engine::movement::{Movement, Path, Pose};
use engine::schedule::Train;
use engine::session::{Session, BUILT_PIECE_BASE};
use engine::site::StationMark;
use engine::track::{distance, path_length, Laid, TrackWorld};
use rt3_kit::rail::track_footprint;
use rt3_kit::sparse::SparseBlobCollection;

/// The id the competitor's train is drawn with, apart from the player's
/// train ids (declared).
pub const COMPETITOR_TRAIN_ID: usize = usize::MAX;

/// The ids the trains of other companies are drawn with begin here, a stretch of them for
/// each company (declared).
const RIVALS_TRAINS: usize = 1 << 30;
const FOR_EACH: usize = 1 << 20;

/// The id a train of another company is drawn with.
pub fn rivals_train_id(company: u32, train: usize) -> usize {
    RIVALS_TRAINS + company as usize * FOR_EACH + train
}

/// The company and the number of the train that is drawn with an id, if it is another's.
pub fn rivals_train(id: usize) -> Option<(u32, usize)> {
    let own = id.checked_sub(RIVALS_TRAINS)?;
    let company = u32::try_from(own / FOR_EACH).ok()?;
    (id != COMPETITOR_TRAIN_ID).then_some((company, own % FOR_EACH))
}

/// One saved piece's measured geometry: its record's slot, its anchor (world
/// centre) and its four corners in world `(x, z)`, in stored order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedPieceGeometry {
    pub slot: usize,
    pub anchor: WorldPoint,
    pub corners: [WorldPoint; 4],
}

/// The saved pieces by graph piece index: the order of the track
/// collection's records, which is the order `TrackGraph::from_collection`
/// numbers them in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedTrack {
    pieces: Vec<SavedPieceGeometry>,
    stations: Vec<StationMark>,
}

impl SavedTrack {
    /// Saved track from pieces already in graph order.
    pub fn new(pieces: Vec<SavedPieceGeometry>) -> SavedTrack {
        SavedTrack {
            pieces,
            stations: Vec::new(),
        }
    }

    /// The same track with the save's station buildings to draw (#230).
    pub fn with_stations(mut self, stations: Vec<StationMark>) -> SavedTrack {
        self.stations = stations;
        self
    }

    /// The station buildings drawn from the save.
    pub fn stations(&self) -> &[StationMark] {
        &self.stations
    }

    /// Reads every record's footprint (`rt3_kit::rail::track_footprint`):
    /// the corners' components 0 and 2 are world `x` and `z`. `None` when a
    /// record's footprint cannot be decoded, since the graph's indices would
    /// then no longer find their quads.
    pub fn from_collection(track: &SparseBlobCollection) -> Option<SavedTrack> {
        let pieces = track
            .records
            .iter()
            .map(|record| {
                let footprint = track_footprint(record)?;
                Some(SavedPieceGeometry {
                    slot: record.slot,
                    anchor: footprint.anchor.map(f64::from),
                    corners: footprint
                        .corners
                        .map(|corner| [f64::from(corner[0]), f64::from(corner[2])]),
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(SavedTrack::new(pieces))
    }

    /// The piece at a graph index.
    pub fn piece(&self, index: usize) -> Option<&SavedPieceGeometry> {
        self.pieces.get(index)
    }

    pub fn pieces(&self) -> &[SavedPieceGeometry] {
        &self.pieces
    }
}

fn sub(a: WorldPoint, b: WorldPoint) -> WorldPoint {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: WorldPoint, b: WorldPoint) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// Whether the corners turn strictly the same way at every corner.
fn convex(corners: &[WorldPoint; 4]) -> bool {
    let turns: Vec<f64> = (0..4)
        .map(|k| {
            let [a, b, c] = [corners[k], corners[(k + 1) % 4], corners[(k + 2) % 4]];
            cross(sub(b, a), sub(c, b))
        })
        .collect();
    turns.iter().all(|t| *t > 0.0) || turns.iter().all(|t| *t < 0.0)
}

/// Whether `point` is inside a convex quad or on its boundary.
fn inside(point: WorldPoint, corners: &[WorldPoint; 4]) -> bool {
    let sides: Vec<f64> = (0..4)
        .map(|k| {
            cross(
                sub(corners[(k + 1) % 4], corners[k]),
                sub(point, corners[k]),
            )
        })
        .collect();
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

/// The midpoint of the edge two quads share, if one of `a`'s edges has
/// both its ends **equal** to one of `b`'s edges' ends (either way round).
/// Equal, not near: the save stores a shared corner as the same values in
/// both records (every leg of the populated save's route), and a tolerance
/// would hide a real gap (round 1 of PR 190).
fn shared_edge_midpoint(a: &[WorldPoint; 4], b: &[WorldPoint; 4]) -> Option<WorldPoint> {
    for i in 0..4 {
        let (p, q) = (a[i], a[(i + 1) % 4]);
        for j in 0..4 {
            let (r, s) = (b[j], b[(j + 1) % 4]);
            if (p == r && q == s) || (p == s && q == r) {
                return Some([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]);
            }
        }
    }
    None
}

/// One leg of a path in world geometry: its centre line, and the reason it
/// fell back to the straight segment, if it did.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldLeg {
    pub line: Vec<WorldPoint>,
    pub fallback: Option<Fallback>,
}

/// The world point of a path point: a saved piece's anchor, a built
/// vertex's own point. `None` for a saved index the track does not have.
fn centre(path: &Path, index: usize, saved: &SavedTrack) -> Option<WorldPoint> {
    let piece = *path.pieces.get(index)?;
    if piece >= BUILT_PIECE_BASE {
        let point = path.points.get(index)?;
        Some([point[0], point[1]])
    } else {
        Some(saved.piece(piece)?.anchor)
    }
}

/// The world geometry of leg `segment` of `path` (design section 2, item
/// 7). `None` when either end is a saved index the track does not have.
pub fn world_leg(path: &Path, segment: usize, saved: &SavedTrack) -> Option<WorldLeg> {
    let from = centre(path, segment, saved)?;
    let to = centre(path, segment + 1, saved)?;
    let pieces = [*path.pieces.get(segment)?, *path.pieces.get(segment + 1)?];
    if pieces.iter().any(|piece| *piece >= BUILT_PIECE_BASE) {
        return Some(WorldLeg {
            line: vec![from, to],
            fallback: None,
        });
    }
    let [a, b] = pieces.map(|piece| saved.piece(piece));
    let (a, b) = (a?, b?);
    let fallback = if !convex(&a.corners) || !convex(&b.corners) {
        Some(Fallback::NotConvex)
    } else if !inside(a.anchor, &a.corners) || !inside(b.anchor, &b.corners) {
        Some(Fallback::AnchorOutside)
    } else {
        None
    };
    let midpoint = match fallback {
        None => shared_edge_midpoint(&a.corners, &b.corners),
        Some(_) => None,
    };
    Some(match (fallback, midpoint) {
        (None, Some(midpoint)) => WorldLeg {
            line: vec![from, midpoint, to],
            fallback: None,
        },
        (None, None) => WorldLeg {
            line: vec![from, to],
            fallback: Some(Fallback::NoSharedEdge),
        },
        (Some(reason), _) => WorldLeg {
            line: vec![from, to],
            fallback: Some(reason),
        },
    })
}

/// A train's world placement from its path and pose: the whole path's world
/// centre line, the head's distance along it, and the head's leg's fallback.
/// `None` when the path names a saved piece the track does not have.
///
/// The head's distance is measured on the line's own
/// [`cumulative_lengths`], the sums the scene places it by: at a leg's
/// start or end (and so at the path's end) it is that vertex's distance
/// exactly, and inside a leg it is the leg's start plus the fraction of the
/// leg's length on those sums (rounds 2 to 4 of PR 190).
pub fn train_placement(
    path: &Path,
    pose: Pose,
    saved: &SavedTrack,
) -> Option<(Vec<WorldPoint>, f64, Option<Fallback>)> {
    let legs = path.pieces.len().saturating_sub(1);
    if legs == 0 {
        let point = centre(path, 0, saved)?;
        return Some((vec![point], 0.0, None));
    }
    let mut line: Vec<WorldPoint> = Vec::new();
    // The line's index of each leg's first and last point.
    let mut ends = (0, 0);
    let mut fallback = None;
    for segment in 0..legs {
        let leg = world_leg(path, segment, saved)?;
        let start = line.len().saturating_sub(1);
        let skip = usize::from(!line.is_empty());
        line.extend(leg.line.into_iter().skip(skip));
        if segment == pose.segment {
            ends = (start, line.len() - 1);
            fallback = leg.fallback;
        }
    }
    let cumulative = cumulative_lengths(&line);
    let (from, to) = (cumulative[ends.0], cumulative[ends.1]);
    let fraction = pose.fraction.clamp(0.0, 1.0);
    let head = if pose.at_end {
        cumulative[cumulative.len() - 1]
    } else if fraction >= 1.0 {
        to
    } else if fraction <= 0.0 || fraction.is_nan() {
        from
    } else {
        from + fraction * (to - from)
    };
    Some((line, head, fallback))
}

/// A saved station building as a drawn footprint of kind `Station`.
fn station_input(station: &StationMark) -> FootprintInput {
    FootprintInput {
        slot: station.slot,
        kind: BuildingKind::Station,
        centre: station.centre,
        heading: station.heading,
        half_extent: station.half_extent,
        orientation: Orientation::Declared,
        extent: Extent::Declared,
    }
}

/// Whether a building of the site is that saved station: by its slot, or, in a
/// game begun from a save, where the station has a number of the session's own,
/// by its place.
fn stands_as(footprint: &engine::track::Footprint, station: &StationMark) -> bool {
    footprint.slot == station.slot
        || engine::site::is_station(&footprint.building_type)
            && footprint_input(footprint).is_some_and(|input| {
                let [x, z] = [0, 1].map(|axis| input.centre[axis] - station.centre[axis]);
                x.hypot(z) < 1.0
            })
}

/// Read the site's declared rectangle as centre, heading and half extents.
fn footprint_input(footprint: &engine::track::Footprint) -> Option<FootprintInput> {
    let [a, b, c, d] = footprint.polygon.as_slice() else {
        return None;
    };
    let centre = [(a[0] + c[0]) / 2.0, (a[1] + c[1]) / 2.0];
    let along_x = [b[0] - a[0], b[1] - a[1]];
    let along_z = [d[0] - a[0], d[1] - a[1]];
    // Local X is (cos h, -sin h), so the heading is atan2(-x_z, x_x).
    let heading = (-along_x[1]).atan2(along_x[0]);
    Some(FootprintInput {
        slot: footprint.slot,
        kind: if engine::site::is_station(&footprint.building_type) {
            BuildingKind::Station
        } else {
            BuildingKind::Building
        },
        centre,
        heading,
        half_extent: [
            along_x[0].hypot(along_x[1]) / 2.0,
            along_z[0].hypot(along_z[1]) / 2.0,
        ],
        orientation: Orientation::Declared,
        extent: Extent::Declared,
    })
}

/// A train of the session as it is drawn.
#[derive(Debug, Clone)]
pub struct DrawnTrain<'a> {
    pub id: usize,
    pub train: &'a Train,
    /// Where its head is along its path.
    pub distance: f64,
    /// It stands at a stop or waits on the line, and others pass it: the
    /// original draws such a train half seen through.
    pub aside: bool,
    /// Where its way has two tracks about where it is. It runs on the right one (declared).
    pub double: Vec<[f64; 2]>,
    /// So many cars more, the last of them, that sow the land and hold nothing.
    pub seeders: usize,
}

/// The way about a train on which it is looked for two tracks: behind its head, which is
/// longer than any train, and ahead of it.
const ABOUT: [f64; 2] = [1_000.0, 100.0];
/// It takes so much of the way to its own track from the line of a single one.
const TO_ITS_TRACK: f64 = engine::bridge::PIECE;

/// The trains a session shows, between its last tick and the one before it:
/// `between` is 0 for where they were a tick ago and 1 for where they are. Only
/// the drawing is in between: the session is not asked to change.
pub fn drawn_trains(session: &Session, between: f64) -> Vec<DrawnTrain<'_>> {
    let several = session.has_several_trains();
    let back = 1.0 - between.clamp(0.0, 1.0);
    let place = |train: &Train, moved: f64| train.movement.distance - moved * back;
    let mut drawn: Vec<DrawnTrain> = session
        .trains()
        .into_iter()
        .filter_map(|status| {
            let train = status.drawn?;
            let distance = place(train, status.moved);
            let [behind, ahead] = ABOUT;
            let way = &train.movement.path;
            Some(DrawnTrain {
                id: status.id,
                train,
                double: session.two_tracks_on(way, distance - behind, distance + ahead),
                distance,
                aside: several && (status.waiting || train.dwelling()) && status.moved == 0.0,
                seeders: session.seeders(train.consist.cars.len()),
            })
        })
        .collect();
    let rivals = session.rivals_trains().into_iter();
    drawn.extend(rivals.filter_map(|(company, status)| {
        let train = status.drawn?;
        let distance = place(train, status.moved);
        let [behind, ahead] = ABOUT;
        let way = &train.movement.path;
        Some(DrawnTrain {
            id: rivals_train_id(company, status.id),
            train,
            double: session.two_tracks_of(company, way, distance - behind, distance + ahead),
            distance,
            aside: (status.waiting || train.dwelling()) && status.moved == 0.0,
            seeders: 0,
        })
    }));
    drawn.extend(session.competitor_train().as_ref().map(|train| DrawnTrain {
        id: COMPETITOR_TRAIN_ID,
        train,
        distance: place(train, session.competitor_moved()),
        aside: false,
        double: Vec::new(),
        seeders: 0,
    }));
    drawn
}

/// The scene input of one of those.
pub fn train_input(drawn: &DrawnTrain, saved: &SavedTrack) -> Option<TrainInput> {
    let path = &drawn.train.movement.path;
    let vehicles = 1 + drawn.train.consist.cars.len() + drawn.seeders;
    let mut placed = placed_at(
        drawn.id,
        path,
        path.pose_at(drawn.distance),
        vehicles,
        saved,
    )?;
    if let (false, Some(head)) = (drawn.double.is_empty(), placed.head_distance) {
        let (line, head) = on_its_track(&placed.centre_line, head, &drawn.double);
        (placed.centre_line, placed.head_distance) = (line, Some(head));
    }
    Some(placed)
}

/// A line that runs to the right where there are two tracks, and where a place of the old
/// one is on it.
fn on_its_track(line: &[WorldPoint], head: f64, double: &[[f64; 2]]) -> (Vec<WorldPoint>, f64) {
    let walked = cumulative_lengths(line);
    let end = walked.last().copied().unwrap_or(0.0);
    let mut places: Vec<(f64, WorldPoint)> =
        walked.iter().copied().zip(line.iter().copied()).collect();
    for [from, to] in double {
        for along in [*from, from + TO_ITS_TRACK, to - TO_ITS_TRACK, *to] {
            if along > 0.0 && along < end && !walked.contains(&along) {
                let leg = walked.partition_point(|at| *at <= along) - 1;
                let part = (along - walked[leg]) / (walked[leg + 1] - walked[leg]);
                let [a, b] = [line[leg], line[leg + 1]];
                let at = [0, 1].map(|axis| a[axis] + (b[axis] - a[axis]) * part);
                places.push((along, at));
            }
        }
    }
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    places.dedup_by(|a, b| a.0 == b.0);
    let aside = |along: f64| {
        let within = |[from, to]: &[f64; 2]| {
            let room = (along - from).min(to - along);
            (room / TO_ITS_TRACK).clamp(0.0, 1.0)
        };
        LANE * double.iter().map(within).fold(0.0, f64::max)
    };
    let right = |index: usize| {
        let before = places[index.saturating_sub(1)].1;
        let after = places[(index + 1).min(places.len() - 1)].1;
        let length = distance(before, after).max(f64::MIN_POSITIVE);
        [
            (before[1] - after[1]) / length,
            (after[0] - before[0]) / length,
        ]
    };
    let moved: Vec<WorldPoint> = (0..places.len())
        .map(|index| {
            let (along, at) = places[index];
            let (by, side) = (aside(along), right(index));
            [at[0] + side[0] * by, at[1] + side[1] * by]
        })
        .collect();
    let new = cumulative_lengths(&moved);
    let leg = places.partition_point(|(at, _)| *at <= head).max(1) - 1;
    let head = match (places.get(leg), places.get(leg + 1)) {
        (Some((from, _)), Some((to, _))) => {
            new[leg] + (new[leg + 1] - new[leg]) * (head - from) / (to - from)
        }
        _ => new[leg],
    };
    (moved, head)
}

/// The scene input of one train of `vehicles` vehicles from its movement:
/// its world centre line, its head's fraction along it, and its fallback.
/// `None` when the path names a saved piece the track does not have.
pub fn placed_train(
    id: usize,
    movement: &Movement,
    vehicles: usize,
    saved: &SavedTrack,
) -> Option<TrainInput> {
    placed_at(id, &movement.path, movement.pose(), vehicles, saved)
}

fn placed_at(
    id: usize,
    path: &Path,
    pose: Pose,
    vehicles: usize,
    saved: &SavedTrack,
) -> Option<TrainInput> {
    let (centre_line, head, fallback) = train_placement(path, pose, saved)?;
    let total = cumulative_lengths(&centre_line)
        .last()
        .copied()
        .unwrap_or(0.0);
    // The scene places the head by `head_distance`; the fraction is for
    // readers of the input (1 at the end).
    let fraction = if pose.at_end {
        1.0
    } else if total > 0.0 {
        (head / total).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some(TrainInput {
        id,
        fraction,
        head_distance: Some(head),
        centre_line,
        vehicles,
        // The declared geometry; the host that has the original's models
        // gives the trains their own lengths.
        lengths: Vec::new(),
        fallback,
    })
}

/// The steepest grade of each segment of a path, against the terrain the
/// session validates against, or the deck and the ramps of a bridge (the grade
/// bands of the drawn track).
pub fn segment_grades(points: &[WorldPoint], world: &dyn TrackWorld) -> Vec<f64> {
    bridge::grades(points, &bridge::raised(points, world), world)
}

/// A path that is not in the network yet, as the scene takes it: the track
/// tool's draft.
pub fn draft_input(
    path: usize,
    points: Vec<WorldPoint>,
    world: &dyn TrackWorld,
) -> PlayerPathInput {
    let raised = bridge::raised(&points, world);
    PlayerPathInput {
        double: Laid::of(&points, world).double().to_vec(),
        path,
        grades: bridge::grades(&points, &raised, world),
        raised,
        points,
    }
}

/// A path a line runs over: its points, what of it is off the ground and where it has two
/// tracks.
type Over<'a> = (&'a Vec<WorldPoint>, Vec<Raised>, Vec<[f64; 2]>);

/// The raised stretches of the paths a line runs over, and where they have two tracks, each
/// measured along the line. A bridge and its ramps are its own path's, whichever way the
/// line runs over that.
fn line_raised(line: &[WorldPoint], paths: &[Over]) -> (Vec<Raised>, Vec<[f64; 2]>) {
    let mut found: Vec<Raised> = Vec::new();
    let mut double: Vec<[f64; 2]> = Vec::new();
    for (path, own, two) in paths {
        if (own.is_empty() && two.is_empty()) || path.len() > line.len() {
            continue;
        }
        let place = line.windows(path.len()).enumerate().find_map(|(at, run)| {
            if run == path.as_slice() {
                Some((at, false))
            } else if run.iter().eq(path.iter().rev()) {
                Some((at, true))
            } else {
                None
            }
        });
        let Some((at, turned)) = place else {
            continue;
        };
        let (before, length) = (path_length(&line[..=at]), path_length(path));
        double.extend(two.iter().map(|[from, to]| match turned {
            true => [before + length - to, before + length - from],
            false => [before + from, before + to],
        }));
        found.extend(own.iter().map(|raised| {
            let mut points: Vec<RailPoint> = raised
                .points
                .iter()
                .map(|point| RailPoint {
                    along: before
                        + if turned {
                            length - point.along
                        } else {
                            point.along
                        },
                    ..*point
                })
                .collect();
            if turned {
                points.reverse();
            }
            Raised {
                points,
                bridge: raised.bridge,
            }
        }));
    }
    found.sort_by(|a, b| a.from().total_cmp(&b.from()));
    double.sort_by(|a, b| a[0].total_cmp(&b[0]));
    (found, double)
}

/// The lines the built track is drawn as, each with the first path in it.
/// Paths joined end to end are one line, so the bed, the sleepers and the
/// rails run on through a join, such as one with a station's own track; a
/// branch is a line of its own from the point it leaves the other. The paths
/// of a line with saved pieces are drawn each on its own, since the pieces
/// between them are drawn from the save.
fn built_lines(session: &Session) -> Vec<PlayerPathInput> {
    let paths = session.network().paths();
    let world = session.track_world();
    let input = |path: usize, points: Vec<WorldPoint>, over: &[usize]| {
        let network = session.network();
        let raised = |path: &usize| {
            let raised = network.raised(*path, &world);
            (&paths[*path], raised, network.double_track(*path))
        };
        let over: Vec<_> = over.iter().map(raised).collect();
        let (raised, double) = line_raised(&points, &over);
        PlayerPathInput {
            double,
            path,
            grades: bridge::grades(&points, &raised, &world),
            raised,
            points,
        }
    };
    let mut lines: Vec<PlayerPathInput> = Vec::new();
    for chain in session.chains() {
        for line in &chain.lines {
            if line.saved {
                let own = |path: &usize| input(*path, paths[*path].clone(), &[*path]);
                lines.extend(line.paths.iter().map(own));
            } else {
                let points = line.points.iter().map(|index| chain.points[*index].1);
                lines.push(input(line.paths[0], points.collect(), &line.paths));
            }
        }
    }
    lines.sort_by_key(|line| line.path);
    lines
}

/// The track of other companies that stands on the map: what lies on the ground as pieces
/// of saved track, which tells it from the player's, and what does not as paths of its
/// own.
fn others(session: &Session) -> (Vec<SavedPieceInput>, Vec<PlayerPathInput>) {
    use engine::standing::Carrier;
    let mut pieces = Vec::new();
    let mut paths = Vec::new();
    for line in session.others().iter().flat_map(|one| &one.lines) {
        for raised in line.raised() {
            let points: Vec<WorldPoint> = raised.points.iter().map(|point| point.at).collect();
            let start = raised.from();
            let along = |point: &RailPoint| RailPoint {
                along: point.along - start,
                ..*point
            };
            let middle = (raised.from() + raised.to()) / 2.0;
            let two = line.piece_at(middle).double;
            paths.push(PlayerPathInput {
                double: two
                    .then_some([0.0, raised.to() - start])
                    .into_iter()
                    .collect(),
                path: OTHERS_TRACK + paths.len(),
                points,
                grades: Vec::new(),
                raised: vec![Raised {
                    bridge: raised.bridge,
                    points: raised.points.iter().map(along).collect(),
                }],
            });
        }
        // Neighbours share their edge to the bit, which tells how a piece lies.
        let points = line.points();
        let edges = |aside: f64, index: usize| {
            let last = points.len() - 1;
            let (a, b) = (
                points[index.saturating_sub(1)],
                points[(index + 1).min(last)],
            );
            let length = distance(a, b);
            let side = [(a[1] - b[1]) / length, (b[0] - a[0]) / length];
            [aside - OTHERS_HALF, aside + OTHERS_HALF].map(|half| {
                [
                    points[index][0] + side[0] * half,
                    points[index][1] + side[1] * half,
                ]
            })
        };
        for (index, piece) in line.pieces().iter().enumerate() {
            if piece.carrier == Carrier::Ground {
                let tracks: &[f64] = if piece.double { &[-LANE, LANE] } else { &[0.0] };
                for aside in tracks {
                    let ([a, b], [c, d]) = (edges(*aside, index), edges(*aside, index + 1));
                    pieces.push(SavedPieceInput {
                        slot: OTHERS_TRACK + pieces.len(),
                        corners: [a, b, d, c],
                    });
                }
            }
        }
    }
    (pieces, paths)
}

/// Half the width another company's track is drawn with on the ground.
const OTHERS_HALF: f64 = 6.0;

/// The scene input of a session: the world's terrain, the saved pieces'
/// quads, the player's committed paths, and the running trains placed by
/// the pose contract. A train whose path names a saved piece `saved` does
/// not have is left out. The site's footprints also drive draft validation.
pub fn scene_input(session: &Session, saved: &SavedTrack) -> SceneInput {
    let mut input = ground_input(session, saved);
    let trains = drawn_trains(session, 1.0);
    input.trains = trains
        .iter()
        .filter_map(|drawn| train_input(drawn, saved))
        .collect();
    input
}

/// The scene input of all that stands still in a session: no trains.
pub fn ground_input(session: &Session, saved: &SavedTrack) -> SceneInput {
    SceneInput {
        terrain: Some(terrain_input(session)),
        ..standing_input(session, saved)
    }
}

/// The terrain of a session. It is the same all through it.
fn terrain_input(session: &Session) -> TerrainInput {
    let grid = &session.world().terrain;
    TerrainInput {
        rows: grid.rows,
        cols: grid.cols,
        heights: grid
            .heights
            .iter()
            .map(|height| f64::from(*height))
            .collect(),
        water: session.water_table().map(|table| {
            let cells = (0..grid.rows).flat_map(|row| (0..grid.cols).map(move |col| (row, col)));
            cells
                .map(|(row, col)| {
                    let middle = [col, row]
                        .map(|cell| (cell as f64 + 0.5) * engine::track::TERRAIN_CELL_UNITS);
                    table.is_water(middle)
                })
                .collect()
        }),
    }
}

/// [`ground_input`] without the terrain, for a host that keeps it as the scene
/// has it.
pub fn standing_input(session: &Session, saved: &SavedTrack) -> SceneInput {
    let footprints = &session.track_site().footprints;
    let (others_pieces, others_paths) = others(session);
    let mut player_track = built_lines(session);
    player_track.extend(others_paths);
    SceneInput {
        terrain: None,
        saved_track: saved
            .pieces
            .iter()
            .map(|piece| SavedPieceInput {
                slot: piece.slot,
                corners: piece.corners,
            })
            .chain(others_pieces)
            .collect(),
        player_track,
        // The session holds what is built; a host adds its tool's draft.
        draft_track: Vec::new(),
        footprints: footprints
            .iter()
            .filter_map(footprint_input)
            .chain(
                saved
                    .stations()
                    .iter()
                    .filter(|station| !footprints.iter().any(|one| stands_as(one, station)))
                    .map(station_input),
            )
            .collect(),
        trains: Vec::new(),
        aside: Vec::new(),
        models: Vec::new(),
        tints: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::local_x_axis;
    use engine::site::rectangle;
    use engine::track::{Footprint, Provenance};

    fn site_footprint(centre: WorldPoint, heading: f64, half: [f64; 2]) -> Footprint {
        Footprint {
            slot: 9,
            building_type: "Coalmine".to_string(),
            provenance: Provenance::Declared,
            polygon: rectangle(centre, heading, half),
        }
    }

    /// The scene gets back the centre, half extents and heading the engine's
    /// rectangle was made from, for headings in every quadrant.
    #[test]
    fn a_site_rectangle_reads_back_as_its_centre_heading_and_extents() {
        for heading in [0.0, 0.7, 1.9, 3.5, 5.0, 9.42477798461914, -2.0] {
            let input = footprint_input(&site_footprint([1500.0, 2500.0], heading, [30.0, 92.0]))
                .expect("a rectangle");
            assert_eq!(input.slot, 9);
            assert_eq!(input.kind, BuildingKind::Building);
            assert!((input.centre[0] - 1500.0).abs() < 1e-9);
            assert!((input.centre[1] - 2500.0).abs() < 1e-9);
            assert!((input.half_extent[0] - 30.0).abs() < 1e-9, "{heading}");
            assert!((input.half_extent[1] - 92.0).abs() < 1e-9, "{heading}");
            let (want, got) = (local_x_axis(heading), local_x_axis(input.heading));
            assert!((want[0] - got[0]).abs() < 1e-9, "{heading}");
            assert!((want[1] - got[1]).abs() < 1e-9, "{heading}");
            assert_eq!(input.orientation, Orientation::Declared);
            assert_eq!(input.extent, Extent::Declared);
        }
    }

    #[test]
    fn a_polygon_that_is_not_a_rectangle_is_not_drawn() {
        let mut footprint = site_footprint([0.0, 0.0], 0.0, [10.0, 10.0]);
        footprint.polygon.pop();
        assert_eq!(footprint_input(&footprint), None);
    }

    /// A game begun from a save has the save's station under a number of its own.
    /// It is one building, not two.
    #[test]
    fn a_saved_station_with_a_new_number_is_the_same_station() {
        let mark = StationMark {
            slot: 532,
            building_type: "VictorianStationMed".to_string(),
            centre: [1500.0, 2500.0],
            heading: 0.7,
            half_extent: [30.0, 92.0],
        };
        let mut station = site_footprint([1500.0, 2500.0], 0.7, [30.0, 92.0]);
        assert!(!stands_as(&station, &mark), "a mine is no station");
        station.building_type = "VictorianStationMed".to_string();
        assert!(stands_as(&station, &mark));
        let elsewhere = site_footprint([1500.0, 2700.0], 0.7, [30.0, 92.0]);
        assert!(!stands_as(&elsewhere, &mark));
    }
}
