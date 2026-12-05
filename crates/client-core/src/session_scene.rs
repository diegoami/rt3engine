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
    Fallback, PlayerPathInput, SavedPieceInput, SceneInput, TerrainInput, TrainInput,
};
use crate::WorldPoint;
use engine::movement::{Movement, Path, Pose};
use engine::schedule::Train;
use engine::session::{Session, BUILT_PIECE_BASE};
use rt3_kit::rail::track_footprint;
use rt3_kit::sparse::SparseBlobCollection;

/// The id the competitor's train is drawn with, apart from the player's
/// train ids (declared).
pub const COMPETITOR_TRAIN_ID: usize = usize::MAX;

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
}

impl SavedTrack {
    /// Saved track from pieces already in graph order.
    pub fn new(pieces: Vec<SavedPieceGeometry>) -> SavedTrack {
        SavedTrack { pieces }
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
        Some(SavedTrack { pieces })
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

fn length(a: WorldPoint) -> f64 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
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

fn line_length(line: &[WorldPoint]) -> f64 {
    line.windows(2)
        .map(|pair| length(sub(pair[1], pair[0])))
        .sum()
}

/// A train's world placement from its path and pose: the whole path's world
/// centre line, the head's distance along it, and the head's leg's fallback.
/// `None` when the path names a saved piece the track does not have.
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
    let mut head = 0.0;
    let mut fallback = None;
    for segment in 0..legs {
        let leg = world_leg(path, segment, saved)?;
        let leg_length = line_length(&leg.line);
        if segment < pose.segment {
            head += leg_length;
        } else if segment == pose.segment {
            head += pose.fraction.clamp(0.0, 1.0) * leg_length;
            fallback = leg.fallback;
        }
        let skip = usize::from(!line.is_empty());
        line.extend(leg.line.into_iter().skip(skip));
    }
    Some((line, head, fallback))
}

fn train_input(id: usize, train: &Train, saved: &SavedTrack) -> Option<TrainInput> {
    placed_train(id, &train.movement, 1 + train.consist.cars.len(), saved)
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
    let pose = movement.pose();
    let (centre_line, head, fallback) = train_placement(&movement.path, pose, saved)?;
    let total = line_length(&centre_line);
    // At the end the head is the last centre exactly, not a sum of legs
    // divided by the line's length (round 2 of PR 190).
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
        centre_line,
        vehicles,
        fallback,
    })
}

/// The scene input of a session: the world's terrain, the saved pieces'
/// quads, the player's committed paths, and the running trains placed by
/// the pose contract. A train whose path names a saved piece `saved` does
/// not have is left out. Footprints from the save are C5 work and are not
/// included.
pub fn scene_input(session: &Session, saved: &SavedTrack) -> SceneInput {
    let grid = &session.world().terrain;
    let trains = [
        (session.player_train_id(), session.player_train()),
        (COMPETITOR_TRAIN_ID, session.competitor_train()),
    ];
    SceneInput {
        terrain: Some(TerrainInput {
            rows: grid.rows,
            cols: grid.cols,
            heights: grid
                .heights
                .iter()
                .map(|height| f64::from(*height))
                .collect(),
        }),
        saved_track: saved
            .pieces
            .iter()
            .map(|piece| SavedPieceInput {
                slot: piece.slot,
                corners: piece.corners,
            })
            .collect(),
        player_track: session
            .network()
            .paths()
            .iter()
            .enumerate()
            .map(|(path, points)| PlayerPathInput {
                path,
                points: points.clone(),
            })
            .collect(),
        footprints: Vec::new(),
        trains: trains
            .into_iter()
            .filter_map(|(id, train)| train_input(id, train.as_ref()?, saved))
            .collect(),
    }
}
