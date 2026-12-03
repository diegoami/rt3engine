//! The track tool and its draft validation (design section 4, *Tool state
//! machine*, *Supported topology* and *Laying track*).
//!
//! Everything here is the engine's **declared** model, not the original's:
//! the original's grade, curvature and snapping rules are not recovered
//! (gaps G4 and G8). The thresholds are declared constants.

use engine::orders::{BUILD_STEP_UNITS, MAX_TRACK_LENGTH, MIN_TRACK_LENGTH};

use crate::input::{distance, Gesture};
use crate::WorldPoint;

/// Declared: a click this close to a snap target, in logical pixels, snaps.
pub const SNAP_RADIUS_PX: f64 = 16.0;
/// Declared: the sharpest turn allowed at a vertex, in degrees.
pub const MAX_TURN_DEGREES: f64 = 45.0;
/// Declared: the steepest grade allowed between consecutive samples.
pub const MAX_GRADE: f64 = 0.05;
/// Declared: grades up to this are drawn green; above it yellow, and red
/// above [`MAX_GRADE`].
pub const EASY_GRADE: f64 = 0.02;

/// Where a provenance label comes from (design, *Provenance labels*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// Corroborated by independent evidence (C1).
    Corroborated,
    /// The engine's declared choice, drawn with the `declared` tag.
    Declared,
}

/// A building footprint polygon in world units, for the crossing check.
#[derive(Debug, Clone, PartialEq)]
pub struct Footprint {
    pub slot: usize,
    pub building_type: String,
    pub provenance: Provenance,
    /// Corners in order around the polygon.
    pub polygon: Vec<WorldPoint>,
}

/// What a point near a click can be, as the world reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    /// A piece of degree one at the end of chain `chain`.
    ChainEnd { piece: usize, chain: usize },
    /// A piece inside chain `chain`; not a target, but an end there is
    /// refused (`JunctionUnsupported`).
    InteriorPiece { piece: usize, chain: usize },
    /// Connection point `point` (0 or 1) of a station with no attached
    /// track.
    StationPoint { station: usize, point: u8 },
}

/// A point the tool can snap to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapTarget {
    pub at: WorldPoint,
    pub kind: TargetKind,
}

/// What the track tool needs to know about the world. The host builds it
/// from the session and the decoded map.
pub trait TrackWorld {
    /// Chain ends, interior pieces and the connection points of unattached
    /// stations, as of the session's current state.
    fn targets(&self) -> Vec<SnapTarget>;
    /// Whether a point lies on the decoded terrain grid.
    fn inside_map(&self, at: WorldPoint) -> bool;
    /// Whether a point is water by the declared point rule.
    fn is_water(&self, at: WorldPoint) -> bool;
    /// The terrain height at a point on the map.
    fn height(&self, at: WorldPoint) -> f64;
    /// The building footprints to keep track out of.
    fn footprints(&self) -> Vec<Footprint>;
}

/// How an end of a committed path joins the existing network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// The end of chain `chain` at `piece`.
    ChainEnd { piece: usize, chain: usize },
    /// Connection point `point` of station `station`.
    Station { station: usize, point: u8 },
    /// End `end` (0 start, 1 end) of path `path`, the tool's `path`-th
    /// committed path; the next path starts from the last one's end.
    CommittedEnd { path: usize, end: u8 },
}

/// The order draft for one committed polyline (design section 4: the
/// declared world-space path order).
#[derive(Debug, Clone, PartialEq)]
pub struct BuildTrackPath {
    /// The vertices, start first, in world units.
    pub points: Vec<WorldPoint>,
    /// How the start and the end join the network; `None` is a free end.
    pub joins: [Option<Join>; 2],
}

/// A named reason a draft is refused (design section 4, validation table).
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    OutsideMap {
        point: usize,
    },
    InWater {
        point: usize,
    },
    CrossesFootprint {
        slot: usize,
        building_type: String,
        provenance: Provenance,
        segment: usize,
    },
    TooSteep {
        segment: usize,
        grade: f64,
    },
    TooSharp {
        vertex: usize,
        degrees: f64,
    },
    TooShort {
        length: f64,
    },
    TooLong {
        length: f64,
    },
    SelfOverlap {
        segments: [usize; 2],
    },
    Unconnected,
    JunctionUnsupported {
        contact: Contact,
    },
    LoopUnsupported,
}

impl Refusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            Refusal::OutsideMap { .. } => "OutsideMap",
            Refusal::InWater { .. } => "InWater",
            Refusal::CrossesFootprint { .. } => "CrossesFootprint",
            Refusal::TooSteep { .. } => "TooSteep",
            Refusal::TooSharp { .. } => "TooSharp",
            Refusal::TooShort { .. } => "TooShort",
            Refusal::TooLong { .. } => "TooLong",
            Refusal::SelfOverlap { .. } => "SelfOverlap",
            Refusal::Unconnected => "Unconnected",
            Refusal::JunctionUnsupported { .. } => "JunctionUnsupported",
            Refusal::LoopUnsupported => "LoopUnsupported",
        }
    }
}

/// What a gesture produced.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Order(BuildTrackPath),
    Refused(Refusal),
}

/// A point on the network that is not an end: joining there would make a
/// junction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    /// A world piece inside a chain, or a world chain end a committed path
    /// extended.
    Piece { piece: usize, chain: usize },
    /// An end of a committed path that is no longer a chain end: a later
    /// path continued from it.
    Committed { path: usize, end: u8 },
    /// A point between the ends of a committed path, on `segment`.
    Path { path: usize, segment: usize },
}

/// How a draft end touches the network: a join, an interior contact, or
/// free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Free,
    Join(Join),
    Interior(Contact),
}

/// The grade colour band of a segment (colour is never the only channel:
/// the percentage is shown too).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradeBand {
    Green,
    Yellow,
    Red,
}

/// The band for a grade (rise over run, unsigned).
pub fn grade_band(grade: f64) -> GradeBand {
    if grade > MAX_GRADE {
        GradeBand::Red
    } else if grade > EASY_GRADE {
        GradeBand::Yellow
    } else {
        GradeBand::Green
    }
}

/// A draft being laid: its vertices and how its start touches the network.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub points: Vec<WorldPoint>,
    pub start: End,
}

/// A chain: one from the world, or one a committed path belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ChainRef {
    World(usize),
    Committed(usize),
}

/// The track tool: idle (no draft) or drafting.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackTool {
    draft: Option<Draft>,
    /// Absorb the `Click{2}` that completes a snap click's pair.
    absorb_double: bool,
    /// Chain references by group: each committed path merges the groups of
    /// the chains its ends join.
    groups: Vec<(ChainRef, usize)>,
    /// Stations a commit attached, with the group of their chain.
    attached: Vec<(usize, usize)>,
    /// World chain ends a commit extended: interior now.
    extended: Vec<usize>,
    /// Ends of committed paths that are still chain ends: point, path, end.
    live_ends: Vec<(WorldPoint, usize, u8)>,
    /// Ends of committed paths a later path continued from: interior now.
    consumed_ends: Vec<(WorldPoint, usize, u8)>,
    /// The points of each committed path, by commit index.
    paths: Vec<Vec<WorldPoint>>,
    commits: usize,
}

impl TrackTool {
    /// The draft, if drafting.
    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    /// Drops the draft (`Esc`, Cancel, or leaving the tool).
    pub fn cancel(&mut self) {
        self.draft = None;
        self.absorb_double = false;
    }

    /// The refusal the draft would get if it ended at `pointer` now: the
    /// rubber band's live preview. `None` when it would be accepted.
    pub fn preview(
        &self,
        pointer: WorldPoint,
        world: &dyn TrackWorld,
        world_per_px: f64,
    ) -> Option<Refusal> {
        let draft = self.draft.as_ref()?;
        let (at, end) = self.snap(pointer, world, world_per_px);
        let mut points = draft.points.clone();
        points.push(at);
        self.validate(&points, [draft.start, end], world).err()
    }

    /// Acts on one gesture.
    pub fn gesture(
        &mut self,
        gesture: Gesture,
        world: &dyn TrackWorld,
        world_per_px: f64,
    ) -> Option<Outcome> {
        match gesture {
            Gesture::Cancel => {
                self.cancel();
                None
            }
            // A commit keeps the absorption: a pending second click still
            // belongs to the click before it.
            Gesture::Commit => self.commit_draft(world),
            Gesture::Click { count: 2, .. } if self.absorb_double => {
                self.absorb_double = false;
                None
            }
            Gesture::Click { count: 2, .. } => self.commit_draft(world),
            Gesture::Click { world: at, .. } => {
                self.absorb_double = false;
                let (at, end) = self.snap(at, world, world_per_px);
                let outcome = self.click(at, end, world);
                // A click that commits or is refused has acted for its pair:
                // the second click of a double click is absorbed, so it does
                // not commit the draft as it stands.
                self.absorb_double = outcome.is_some();
                outcome
            }
        }
    }

    fn click(&mut self, at: WorldPoint, end: End, world: &dyn TrackWorld) -> Option<Outcome> {
        let Some(draft) = self.draft.as_ref() else {
            return self.start(at, end, world);
        };
        if end == End::Free {
            // A second click exactly on the last vertex adds nothing.
            if draft.points.last() == Some(&at) {
                return None;
            }
            // A bend: the draft so far must stay valid, or the click is
            // refused and the draft is unchanged.
            let mut points = draft.points.clone();
            points.push(at);
            // The refusal named is the whole draft's first failing rule with
            // this point as its end, as the preview shows: it fails too,
            // since it checks every rule the prefix does.
            if validate_prefix(&points, world).is_err() {
                let refusal = self
                    .validate(&points, [draft.start, End::Free], world)
                    .expect_err("the whole draft checks every prefix rule");
                return Some(Outcome::Refused(refusal));
            }
            self.draft.as_mut().unwrap().points = points;
            return None;
        }
        // A click on a target (or an interior contact) commits at once with
        // that end.
        let mut points = draft.points.clone();
        points.push(at);
        self.commit(points, end, world)
    }

    /// Starts a draft. A start outside the map, in water or on an interior
    /// contact can never become a valid path, so it is refused at once and
    /// the tool stays idle.
    fn start(&mut self, at: WorldPoint, end: End, world: &dyn TrackWorld) -> Option<Outcome> {
        let refusal = if !world.inside_map(at) {
            Some(Refusal::OutsideMap { point: 0 })
        } else if world.is_water(at) {
            Some(Refusal::InWater { point: 0 })
        } else if let End::Interior(contact) = end {
            Some(Refusal::JunctionUnsupported { contact })
        } else {
            None
        };
        if let Some(refusal) = refusal {
            return Some(Outcome::Refused(refusal));
        }
        self.draft = Some(Draft {
            points: vec![at],
            start: end,
        });
        None
    }

    fn commit_draft(&mut self, world: &dyn TrackWorld) -> Option<Outcome> {
        let draft = self.draft.as_ref()?;
        if draft.points.len() < 2 {
            return None;
        }
        let points = draft.points.clone();
        self.commit(points, End::Free, world)
    }

    fn commit(
        &mut self,
        points: Vec<WorldPoint>,
        end: End,
        world: &dyn TrackWorld,
    ) -> Option<Outcome> {
        let start = self.draft.as_ref()?.start;
        if let Err(refusal) = self.validate(&points, [start, end], world) {
            return Some(Outcome::Refused(refusal));
        }
        let join = |end: End| match end {
            End::Join(join) => Some(join),
            _ => None,
        };
        let path = BuildTrackPath {
            points: points.clone(),
            joins: [join(start), join(end)],
        };
        self.record(&path);
        // The end becomes the next start (design, tool state machine). A
        // free end or a station point is still a chain end, so the next path
        // continues the chain. An end that joined a chain end or a committed
        // end is interior now: the next draft starts on that contact, and the
        // validator refuses any commit from it as a junction.
        let start = match path.joins[1] {
            None | Some(Join::Station { .. }) => End::Join(Join::CommittedEnd {
                path: self.commits - 1,
                end: 1,
            }),
            Some(Join::ChainEnd { piece, chain }) => End::Interior(Contact::Piece { piece, chain }),
            Some(Join::CommittedEnd { path, end }) => {
                End::Interior(Contact::Committed { path, end })
            }
        };
        self.draft = Some(Draft {
            points: vec![*points.last().unwrap()],
            start,
        });
        Some(Outcome::Order(path))
    }

    /// Snaps a click: the nearest legal target within the snap radius;
    /// failing that, the nearest interior contact (so that a refusal can
    /// name it); failing that, the point itself, free.
    fn snap(&self, at: WorldPoint, world: &dyn TrackWorld, world_per_px: f64) -> (WorldPoint, End) {
        let radius = SNAP_RADIUS_PX * world_per_px;
        let mut legal: Vec<(WorldPoint, End)> = Vec::new();
        let mut interior: Vec<(WorldPoint, End)> = Vec::new();
        for target in world.targets() {
            match target.kind {
                TargetKind::ChainEnd { piece, chain } if self.extended.contains(&piece) => {
                    interior.push((target.at, End::Interior(Contact::Piece { piece, chain })))
                }
                TargetKind::ChainEnd { piece, chain } => {
                    legal.push((target.at, End::Join(Join::ChainEnd { piece, chain })))
                }
                TargetKind::InteriorPiece { piece, chain } => {
                    interior.push((target.at, End::Interior(Contact::Piece { piece, chain })))
                }
                TargetKind::StationPoint { station, .. }
                    if self.attached.iter().any(|(s, _)| *s == station) => {}
                TargetKind::StationPoint { station, point } => {
                    legal.push((target.at, End::Join(Join::Station { station, point })))
                }
            }
        }
        for (point, path, end) in &self.live_ends {
            legal.push((
                *point,
                End::Join(Join::CommittedEnd {
                    path: *path,
                    end: *end,
                }),
            ));
        }
        for (point, path, end) in &self.consumed_ends {
            interior.push((
                *point,
                End::Interior(Contact::Committed {
                    path: *path,
                    end: *end,
                }),
            ));
        }
        // Every point along a committed path is a contact; its ends are
        // listed above and win at equal distance.
        for (path, points) in self.paths.iter().enumerate() {
            for (segment, pair) in points.windows(2).enumerate() {
                interior.push((
                    nearest_on_segment(at, pair[0], pair[1]),
                    End::Interior(Contact::Path { path, segment }),
                ));
            }
        }
        let nearest = |candidates: &[(WorldPoint, End)]| {
            candidates
                .iter()
                .map(|(target, end)| (distance(at, *target), *target, *end))
                .filter(|(d, _, _)| *d <= radius)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, target, end)| (target, end))
        };
        nearest(&legal)
            .or_else(|| nearest(&interior))
            .unwrap_or((at, End::Free))
    }

    /// Validates a whole draft. The first failing rule, in the design's
    /// table order, is the refusal.
    pub fn validate(
        &self,
        points: &[WorldPoint],
        ends: [End; 2],
        world: &dyn TrackWorld,
    ) -> Result<(), Refusal> {
        if points.len() < 2 {
            return Err(Refusal::TooShort { length: 0.0 });
        }
        validate_geometry(points, world, true)?;
        let joined = |end: End| matches!(end, End::Join(_));
        if !joined(ends[0]) && !joined(ends[1]) {
            return Err(Refusal::Unconnected);
        }
        for end in ends {
            if let End::Interior(contact) = end {
                return Err(Refusal::JunctionUnsupported { contact });
            }
        }
        if let [End::Join(Join::Station { station: a, .. }), End::Join(Join::Station { station: b, .. })] =
            ends
        {
            if a == b {
                return Err(Refusal::LoopUnsupported);
            }
        }
        let (a, b) = (self.group_of(ends[0]), self.group_of(ends[1]));
        if a.is_some() && a == b {
            return Err(Refusal::LoopUnsupported);
        }
        Ok(())
    }

    fn find(&self, chain: ChainRef) -> Option<usize> {
        self.groups
            .iter()
            .find(|(c, _)| *c == chain)
            .map(|(_, g)| *g)
    }

    /// The chain group an end belongs to, if it touches a chain. A world
    /// chain no commit touched has its own group, distinct from every
    /// recorded one.
    fn group_of(&self, end: End) -> Option<usize> {
        match end {
            End::Join(Join::ChainEnd { chain, .. }) => Some(
                self.find(ChainRef::World(chain))
                    .unwrap_or(usize::MAX - chain),
            ),
            End::Join(Join::Station { station, .. }) => self
                .attached
                .iter()
                .find(|(s, _)| *s == station)
                .map(|(_, g)| *g),
            End::Join(Join::CommittedEnd { path, .. }) => self.find(ChainRef::Committed(path)),
            End::Free | End::Interior(_) => None,
        }
    }

    /// Records a committed path: it and the chains its ends touch become
    /// one group; its ends become chain ends unless they continue one.
    fn record(&mut self, path: &BuildTrackPath) {
        let index = self.commits;
        self.commits += 1;
        // Group ids are commit indices: unique, and apart from the ids of
        // untouched world chains (`usize::MAX - chain`).
        let group = index;
        let touched: Vec<usize> = path
            .joins
            .iter()
            .flatten()
            .filter_map(|join| self.group_of(End::Join(*join)))
            .collect();
        for old in touched {
            for entry in self.groups.iter_mut() {
                if entry.1 == old {
                    entry.1 = group;
                }
            }
            for entry in self.attached.iter_mut() {
                if entry.1 == old {
                    entry.1 = group;
                }
            }
        }
        self.groups.push((ChainRef::Committed(index), group));
        self.paths.push(path.points.clone());
        let last = path.points.len() - 1;
        for (end, join) in path.joins.iter().enumerate() {
            let at = path.points[if end == 0 { 0 } else { last }];
            match join {
                Some(Join::ChainEnd { piece, chain }) => {
                    self.extended.push(*piece);
                    if self.find(ChainRef::World(*chain)).is_none() {
                        self.groups.push((ChainRef::World(*chain), group));
                    }
                }
                Some(Join::CommittedEnd { path, end }) => {
                    if let Some(found) = self
                        .live_ends
                        .iter()
                        .position(|(_, p, e)| (*p, *e) == (*path, *end))
                    {
                        let consumed = self.live_ends.remove(found);
                        self.consumed_ends.push(consumed);
                    }
                }
                // The station is attached; its point stays the chain's end.
                Some(Join::Station { station, .. }) => {
                    self.attached.push((*station, group));
                    self.live_ends.push((at, index, end as u8));
                }
                None => self.live_ends.push((at, index, end as u8)),
            }
        }
    }
}

/// The rules a draft must already meet while it is being laid: every rule
/// except the end in water, the minimum length and topology, which only a
/// commit can settle.
fn validate_prefix(points: &[WorldPoint], world: &dyn TrackWorld) -> Result<(), Refusal> {
    validate_geometry(points, world, false)
}

/// The geometric rules, in the design's table order: map, water, buildings,
/// grade, turns, length, self-overlap.
/// With `full`, the end in water and the minimum length are checked too.
fn validate_geometry(
    points: &[WorldPoint],
    world: &dyn TrackWorld,
    full: bool,
) -> Result<(), Refusal> {
    if let Some(point) = points.iter().position(|p| !world.inside_map(*p)) {
        return Err(Refusal::OutsideMap { point });
    }
    let ends: &[usize] = if full { &[0, points.len() - 1] } else { &[0] };
    for &point in ends {
        if world.is_water(points[point]) {
            return Err(Refusal::InWater { point });
        }
    }
    let footprints = world.footprints();
    for (segment, pair) in points.windows(2).enumerate() {
        for footprint in &footprints {
            if segment_crosses_polygon(pair[0], pair[1], &footprint.polygon) {
                return Err(Refusal::CrossesFootprint {
                    slot: footprint.slot,
                    building_type: footprint.building_type.clone(),
                    provenance: footprint.provenance,
                    segment,
                });
            }
        }
    }
    for (segment, pair) in points.windows(2).enumerate() {
        let grade = steepest_grade(pair[0], pair[1], world);
        if grade > MAX_GRADE {
            return Err(Refusal::TooSteep { segment, grade });
        }
    }
    for (index, triple) in points.windows(3).enumerate() {
        let degrees = turn_degrees(triple[0], triple[1], triple[2]);
        if degrees > MAX_TURN_DEGREES {
            return Err(Refusal::TooSharp {
                vertex: index + 1,
                degrees,
            });
        }
    }
    let length: f64 = points.windows(2).map(|p| distance(p[0], p[1])).sum();
    if full && length < MIN_TRACK_LENGTH {
        return Err(Refusal::TooShort { length });
    }
    if length > MAX_TRACK_LENGTH {
        return Err(Refusal::TooLong { length });
    }
    let segments = points.len().saturating_sub(1);
    for i in 0..segments {
        for j in i + 2..segments {
            if segments_intersect(points[i], points[i + 1], points[j], points[j + 1]) {
                return Err(Refusal::SelfOverlap { segments: [i, j] });
            }
        }
    }
    Ok(())
}

/// The steepest grade between consecutive samples along a segment, sampled
/// at most `BUILD_STEP_UNITS` apart.
pub fn steepest_grade(a: WorldPoint, b: WorldPoint, world: &dyn TrackWorld) -> f64 {
    let length = distance(a, b);
    let steps = (length / BUILD_STEP_UNITS).ceil().max(1.0) as usize;
    let at = |i: usize| {
        let t = i as f64 / steps as f64;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    let run = length / steps as f64;
    if run == 0.0 {
        return 0.0;
    }
    (0..steps)
        .map(|i| (world.height(at(i + 1)) - world.height(at(i))).abs() / run)
        .fold(0.0, f64::max)
}

/// The turn at `b` between `a→b` and `b→c`, in degrees (0 is straight on).
pub fn turn_degrees(a: WorldPoint, b: WorldPoint, c: WorldPoint) -> f64 {
    let u = [b[0] - a[0], b[1] - a[1]];
    let v = [c[0] - b[0], c[1] - b[1]];
    let cross = u[0] * v[1] - u[1] * v[0];
    let dot = u[0] * v[0] + u[1] * v[1];
    cross.atan2(dot).abs().to_degrees()
}

fn orientation(a: WorldPoint, b: WorldPoint, c: WorldPoint) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn on_segment(a: WorldPoint, b: WorldPoint, p: WorldPoint) -> bool {
    p[0] >= a[0].min(b[0])
        && p[0] <= a[0].max(b[0])
        && p[1] >= a[1].min(b[1])
        && p[1] <= a[1].max(b[1])
}

/// Whether two closed segments share a point (touching counts).
pub fn segments_intersect(a: WorldPoint, b: WorldPoint, c: WorldPoint, d: WorldPoint) -> bool {
    let (o1, o2) = (orientation(a, b, c), orientation(a, b, d));
    let (o3, o4) = (orientation(c, d, a), orientation(c, d, b));
    if ((o1 > 0.0 && o2 < 0.0) || (o1 < 0.0 && o2 > 0.0))
        && ((o3 > 0.0 && o4 < 0.0) || (o3 < 0.0 && o4 > 0.0))
    {
        return true;
    }
    (o1 == 0.0 && on_segment(a, b, c))
        || (o2 == 0.0 && on_segment(a, b, d))
        || (o3 == 0.0 && on_segment(c, d, a))
        || (o4 == 0.0 && on_segment(c, d, b))
}

/// The point of segment `a→b` nearest to `p`.
pub fn nearest_on_segment(p: WorldPoint, a: WorldPoint, b: WorldPoint) -> WorldPoint {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length2 = d[0] * d[0] + d[1] * d[1];
    if length2 == 0.0 {
        return a;
    }
    let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).clamp(0.0, 1.0);
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

/// Whether a point lies inside a polygon (even-odd rule).
pub fn inside_polygon(p: WorldPoint, polygon: &[WorldPoint]) -> bool {
    let mut inside = false;
    let n = polygon.len();
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if p[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether a segment touches a polygon: crosses or touches an edge, or lies
/// inside it.
pub fn segment_crosses_polygon(a: WorldPoint, b: WorldPoint, polygon: &[WorldPoint]) -> bool {
    let n = polygon.len();
    (0..n).any(|i| segments_intersect(a, b, polygon[i], polygon[(i + 1) % n]))
        || inside_polygon(a, polygon)
        || inside_polygon(b, polygon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_intersect_handles_points_and_collinear_segments() {
        let (a, b) = ([0.0, 0.0], [10.0, 0.0]);
        // A point segment on, at the end of, and off a segment.
        assert!(segments_intersect(a, b, [5.0, 0.0], [5.0, 0.0]));
        assert!(segments_intersect(a, b, b, b));
        assert!(!segments_intersect(a, b, [5.0, 1.0], [5.0, 1.0]));
        // Two coincident points, and two distinct ones.
        assert!(segments_intersect(a, a, a, a));
        assert!(!segments_intersect(a, a, b, b));
        // Collinear overlapping, touching end to end, and apart.
        assert!(segments_intersect(a, b, [5.0, 0.0], [15.0, 0.0]));
        assert!(segments_intersect(a, b, b, [20.0, 0.0]));
        assert!(!segments_intersect(a, b, [11.0, 0.0], [20.0, 0.0]));
        // Crossing and parallel.
        assert!(segments_intersect(a, b, [5.0, -5.0], [5.0, 5.0]));
        assert!(!segments_intersect(a, b, [0.0, 1.0], [10.0, 1.0]));
    }
}
