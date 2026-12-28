//! The track tool and its draft validation (design section 4, *Tool state
//! machine*, *Supported topology* and *Laying track*).
//!
//! Everything here is the engine's **declared** model, not the original's:
//! the original's grade, curvature and snapping rules are not recovered
//! (gaps G4 and G8). The thresholds are declared constants.

use engine::curve::{bend, round};
use engine::freight::HALF_TRACK;
use engine::laying::Laying;
pub use engine::track::{
    grade_band, inside_polygon, nearest_on_segment, segment_crosses_polygon, segments_intersect,
    steepest_grade, turn_degrees, BuildTrackPath, Contact, End, Footprint, GradeBand, Join,
    Network, Provenance, Refusal, SnapTarget, TargetKind, TrackWorld, EASY_GRADE, MAX_TURN_DEGREES,
    RED_GRADE,
};
use engine::track::{shared, Laid, TrackSpot, DRAWN_BASE};

use engine::track::{path_length, validate_prefix};

use crate::input::{distance, Gesture};
use crate::WorldPoint;

/// Declared: a click this close to a snap target, in logical pixels, snaps.
pub const SNAP_RADIUS_PX: f64 = 16.0;

/// Declared: how finely a drag's line is followed back from the water to the shore.
const SHORE_STEP: f64 = 4.0;

/// What a gesture produced.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Order(BuildTrackPath),
    /// The same of track laid in a way of its own.
    Laid(BuildTrackPath, Laying),
    Refused(Refusal),
    /// The Station tool placed a station (milestone 10, claim C5).
    Station {
        at: WorldPoint,
        heading: f64,
    },
    /// The Station tool's placement was refused.
    StationRefused(engine::track::StationRefusal),
}

/// A draft being laid: its vertices and how its start touches the network.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub points: Vec<WorldPoint>,
    pub start: End,
}

/// The track tool: idle (no draft) or drafting.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackTool {
    draft: Option<Draft>,
    /// Absorb the `Click{2}` that completes a snap click's pair.
    absorb_double: bool,
    /// The draft is a drag's: let go over water, it ends at the shore.
    dragged: bool,
    /// The topology the tool's committed paths built.
    network: Network,
}

impl TrackTool {
    /// The draft, if drafting.
    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    /// Forgets the last committed path, after the session accepted its
    /// undo: the network is as before that commit. Returns the station that
    /// went with it.
    pub(crate) fn remove_last_commit(&mut self) -> Option<usize> {
        let network = self.network.without_last()?;
        let station = self.network.last_station();
        self.network = network;
        station
    }

    /// The committed paths' topology, the stations' own tracks among them.
    pub fn network(&self) -> &Network {
        &self.network
    }

    /// Records a station the Station tool placed on track.
    pub(crate) fn record_stand(&mut self, station: usize, spot: &TrackSpot) {
        self.network.record_stand(station, spot.path, spot.at);
    }

    /// Records the track of a station the Station tool placed.
    pub(crate) fn record_station(&mut self, station: usize, at: WorldPoint, heading: f64) {
        self.network.record_station(station, at, heading);
    }

    /// Takes `network` as the committed paths' topology and drops any draft:
    /// the tool is then in step with a session that already has that history
    /// (a resumed one).
    pub(crate) fn adopt(&mut self, network: Network) {
        self.network = network;
        self.cancel();
    }

    /// Drops the draft (`Esc`, Cancel, or leaving the tool).
    pub fn cancel(&mut self) {
        self.draft = None;
        self.absorb_double = false;
        self.dragged = false;
    }

    /// The refusal the draft would get if it ended at `pointer` now: the
    /// rubber band's live preview. `None` when it would be accepted. Before a
    /// draft it is why none may begin there: water, or for want of the rights, as
    /// the original says at the pointer.
    pub fn preview(
        &self,
        pointer: WorldPoint,
        world: &dyn TrackWorld,
        world_per_px: f64,
    ) -> Option<Refusal> {
        let (at, end) = self.reach(pointer, world, world_per_px);
        let Some(draft) = self.draft.as_ref() else {
            // The original says at the pointer that no track begins in water.
            let wet = end == End::Free && world.is_water(at);
            return match wet {
                true => Some(Refusal::InWater { point: 0 }),
                false => Self::lacking(at, end, world),
            };
        };
        let points = self.led(at, end, world);
        self.validate(&points, [draft.start, end], world).err()
    }

    /// The rights the company lacks to begin on free ground at `at`.
    fn lacking(at: WorldPoint, end: End, world: &dyn TrackWorld) -> Option<Refusal> {
        let free = end == End::Free;
        free.then(|| world.no_rights(at))?.map(Refusal::NoRights)
    }

    /// The line of [`TrackTool::course`], led round a building that a drag runs into, as the
    /// original bends one (`docs/evidence/track-laying-rules-v1.md`): past it on the side
    /// where the line stays shorter, as near as it may. Where no single bend passes, the
    /// line stays as it is and the refusal says why.
    fn led(&self, at: WorldPoint, end: End, world: &dyn TrackWorld) -> Vec<WorldPoint> {
        /// How much farther aside each try goes, and how many there are to a side.
        const STEP: f64 = 23.0;
        const TRIES: usize = 12;
        let line = self.course(at, end, world);
        let Some(draft) = self.draft.as_ref().filter(|_| self.dragged) else {
            return line;
        };
        let refusal = self.validate(&line, [draft.start, end], world).err();
        let blocked = matches!(
            refusal,
            Some(Refusal::CrossesFootprint { slot, .. }) if slot >= DRAWN_BASE
        );
        let Some((from, middle)) = blocked.then(|| self.run_into(&line, world)).flatten() else {
            return line;
        };
        let long = distance(from, at).max(1.0);
        let side = [(from[1] - at[1]) / long, (at[0] - from[0]) / long];
        for nth in 1..=TRIES {
            let past = [1.0, -1.0].map(|hand| {
                let aside = hand * nth as f64 * STEP;
                let via = [middle[0] + side[0] * aside, middle[1] + side[1] * aside];
                let mut bent = self.course(via, End::Free, world);
                bent.push(at);
                // It meets what it ends at as the straight line does.
                let whole = self.validate(&bent, [draft.start, end], world);
                whole.is_ok().then_some(bent)
            });
            let shorter = |a: &Vec<WorldPoint>, b: &Vec<WorldPoint>| {
                path_length(a).total_cmp(&path_length(b))
            };
            if let Some(bent) = past.into_iter().flatten().min_by(shorter) {
                return bent;
            }
        }
        line
    }

    /// Where a line starts and the middle of the first stretch of it that runs over buildings.
    fn run_into(
        &self,
        line: &[WorldPoint],
        world: &dyn TrackWorld,
    ) -> Option<(WorldPoint, WorldPoint)> {
        const LOOK: f64 = 8.0;
        let mut over: Option<[WorldPoint; 2]> = None;
        for leg in line.windows(2) {
            let (a, b) = (leg[0], leg[1]);
            let long = distance(a, b);
            if long <= 0.0 {
                continue;
            }
            let side = [(a[1] - b[1]) / long, (b[0] - a[0]) / long];
            for nth in 0..=(long / LOOK) as usize {
                let part = (nth as f64 * LOOK / long).min(1.0);
                let at = [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part];
                let mut across = [-HALF_TRACK, 0.0, HALF_TRACK].into_iter();
                let taken = across.any(|aside| {
                    let beside = [at[0] + side[0] * aside, at[1] + side[1] * aside];
                    world.building_at(beside).is_some()
                });
                match (&mut over, taken) {
                    (Some(over), true) => over[1] = at,
                    (None, true) => over = Some([at, at]),
                    (Some(_), false) => break,
                    (None, false) => {}
                }
            }
            if over.is_some() {
                break;
            }
        }
        let [first, last] = over?;
        Some((
            line[0],
            [(first[0] + last[0]) / 2.0, (first[1] + last[1]) / 2.0],
        ))
    }

    /// The directions in which track can lead out of an end, off another company's line as off
    /// one's own.
    fn ways_out(&self, end: End, at: WorldPoint, world: &dyn TrackWorld) -> Vec<WorldPoint> {
        match end {
            End::Join(Join::Another { company }) => shared::ways(world, company, at),
            end => self.network.ways_out(end, at),
        }
    }

    /// The draft run on to `at`, whose end there is `end`. The first stretch
    /// leaves the way the track it joins runs and bends as widely as it can;
    /// one that ends at track meets it along that. Where no bend gets there
    /// it goes straight, and the validator says that it turns too sharply.
    /// Empty without a draft.
    fn course(&self, at: WorldPoint, end: End, world: &dyn TrackWorld) -> Vec<WorldPoint> {
        let Some(draft) = self.draft.as_ref() else {
            return Vec::new();
        };
        let mut points = draft.points.clone();
        let last = *points.last().expect("a draft has its start");
        if last == at {
            return points;
        }
        // Points laid by clicks are kept where they are.
        let leaving = match points.len() {
            1 => self.ways_out(draft.start, last, world),
            _ => Vec::new(),
        };
        let some = |ways: Vec<WorldPoint>| match ways.is_empty() {
            true => vec![None],
            false => ways.into_iter().map(Some).collect(),
        };
        let (leaving, meeting) = (some(leaving), some(self.ways_out(end, at, world)));
        // At a branch the track may run along the line either way: the
        // shorter bend is meant.
        let length = |tail: &Vec<WorldPoint>| distance(last, tail[0]) + path_length(tail);
        let tail = leaving
            .iter()
            .flat_map(|out| meeting.iter().map(move |into| (*out, *into)))
            .filter_map(|(out, into)| bend(last, out, at, into))
            .min_by(|a, b| length(a).total_cmp(&length(b)));
        match tail {
            Some(tail) => points.extend(tail),
            None => points.push(at),
        }
        points
    }

    /// The line that would be laid if the draft ended at `at` now, with its
    /// corners rounded: what a host draws and measures. Empty without a draft.
    pub fn laid(&self, at: WorldPoint, end: End, world: &dyn TrackWorld) -> Vec<WorldPoint> {
        self.rounded(self.led(at, end, world), end, world)
    }

    /// A draft's line with its corners rounded where there is room, if it is
    /// still one the validator accepts.
    fn rounded(
        &self,
        points: Vec<WorldPoint>,
        end: End,
        world: &dyn TrackWorld,
    ) -> Vec<WorldPoint> {
        let Some(draft) = self.draft.as_ref().filter(|_| points.len() > 2) else {
            return points;
        };
        let smooth = round(&points, None, None, world);
        match self.validate(&smooth, [draft.start, end], world) {
            Ok(()) => smooth,
            Err(_) => points,
        }
    }

    /// Begins to lay a stretch with one drag, where a click at `at` would
    /// take the company's track or a station; `false`, and nothing changes,
    /// anywhere else and while points are being laid by clicks.
    pub(crate) fn lay_from(
        &mut self,
        at: WorldPoint,
        world: &dyn TrackWorld,
        world_per_px: f64,
    ) -> bool {
        let (at, end) = self.snap_at(at, world, world_per_px);
        let busy = self
            .draft
            .as_ref()
            .is_some_and(|draft| draft.points.len() > 1);
        // The first track of a railway may begin anywhere on land.
        let first =
            self.draft.is_none() && self.network.paths().is_empty() && world.targets().is_empty();
        let begins = matches!(end, End::Join(_)) || (first && world.inside_map(at));
        if busy || !begins || world.is_water(at) || Self::lacking(at, end, world).is_some() {
            return false;
        }
        self.absorb_double = false;
        self.draft = Some(Draft {
            points: vec![at],
            start: end,
        });
        self.dragged = true;
        true
    }

    /// Where the draft would end with the pointer at `at`. A drag lays the part of its
    /// line that is on land, as the original does: over water it ends at the shore, and
    /// so it does before open water that no bridge crosses yet
    /// (`docs/evidence/water-track-played-v1.md`). Anything else ends where
    /// [`TrackTool::snap_at`] says.
    pub fn reach(
        &self,
        at: WorldPoint,
        world: &dyn TrackWorld,
        world_per_px: f64,
    ) -> (WorldPoint, End) {
        let (at, end) = self.snap_at(at, world, world_per_px);
        match self.shore(at, end, world) {
            Some(shore) => (shore, End::Free),
            None => (at, end),
        }
    }

    /// The last point on land of a drag to `at` that water keeps from getting there;
    /// `None` where none does, or where no land is left of it.
    fn shore(&self, at: WorldPoint, end: End, world: &dyn TrackWorld) -> Option<WorldPoint> {
        let start = self.draft.as_ref().filter(|_| self.dragged)?.start;
        let kept = |points: &[WorldPoint], end| {
            let refusal = self.validate(points, [start, end], world).err();
            matches!(
                refusal,
                Some(Refusal::InWater { .. } | Refusal::OpenWater { .. })
            )
        };
        let line = self.course(at, end, world);
        if !kept(&line, end) {
            return None;
        }
        // Backwards along the line: the first dry point after each water.
        let mut wet = world.is_water(at);
        for pair in line.windows(2).rev() {
            let steps = (distance(pair[0], pair[1]) / SHORE_STEP).ceil().max(1.0) as usize;
            for step in 1..=steps {
                let t = step as f64 / steps as f64;
                let point = [0, 1].map(|i| pair[1][i] + (pair[0][i] - pair[1][i]) * t);
                let now = world.is_water(point);
                if wet && !now && point != line[0] {
                    let line = self.course(point, End::Free, world);
                    if !kept(&line, End::Free) {
                        return Some(point);
                    }
                }
                wet = now;
            }
        }
        None
    }

    /// Lets go of the drag at `at`: lays the stretch as the preview showed
    /// it, or says why not. The tool is idle after it either way, so that
    /// the next drag may begin at any end.
    pub(crate) fn lay_to(
        &mut self,
        at: WorldPoint,
        world: &dyn TrackWorld,
        world_per_px: f64,
    ) -> Option<Outcome> {
        self.draft.as_ref()?;
        let (at, end) = self.reach(at, world, world_per_px);
        let outcome = self.commit(self.led(at, end, world), end, world);
        self.cancel();
        outcome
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
                let (at, end) = self.snap_at(at, world, world_per_px);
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
            let points = self.led(at, end, world);
            // The refusal named is the whole draft's first failing rule with
            // this point as its end, as the preview shows: it fails too,
            // since it checks every rule the prefix does.
            let leads = self.network.check_leads(&points, [draft.start, End::Free]);
            if validate_prefix(&points, world).is_err() || leads.is_err() {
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
        let points = self.led(at, end, world);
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
            Self::lacking(at, end, world)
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
        let points = self.rounded(points, end, world);
        let join = |end: End| match end {
            End::Join(join) => Some(join),
            _ => None,
        };
        let path = BuildTrackPath {
            points: points.clone(),
            joins: [join(start), join(end)],
        };
        let laid = Laid::used(&points, world);
        let laying = laid.laying;
        self.network.record_laid(&path, laid);
        // The end becomes the next start (design, tool state machine). A
        // free end or a station point is still a chain end, so the next path
        // continues the chain. An end that joined the company's own track is
        // inside it now, so the next draft branches off there; one that joined
        // a saved chain's end starts on that contact, and the validator
        // refuses any commit from it as a junction.
        let start = match path.joins[1] {
            None | Some(Join::Station { .. }) => End::Join(Join::CommittedEnd {
                path: self.network.commits() - 1,
                end: 1,
            }),
            Some(Join::ChainEnd { piece, chain }) => End::Interior(Contact::Piece { piece, chain }),
            Some(Join::CommittedEnd { path, end }) => {
                let contact = Contact::Committed { path, end };
                let at = *points.last().unwrap();
                match self.network.branch_at(contact, at) {
                    Some((_, join)) => End::Join(join),
                    None => End::Interior(contact),
                }
            }
            Some(join @ (Join::Branch { .. } | Join::Another { .. })) => End::Join(join),
        };
        self.draft = Some(Draft {
            points: vec![*points.last().unwrap()],
            start,
        });
        Some(match laying == Laying::default() {
            true => Outcome::Order(path),
            false => Outcome::Laid(path, laying),
        })
    }

    /// Snaps a click: the nearest legal target within the snap radius;
    /// failing that, the nearest point of the company's own track, where a
    /// branch leaves it, or of saved track (so that a refusal can name it);
    /// failing that, the point itself, free. A contact with a
    /// station's own track counts as its nearer free end: a click anywhere
    /// on that track means the station. Another company's track is joined the same way where
    /// a game lets it be. A host's preview shows what a click
    /// at `at` would take before it is made.
    pub fn snap_at(
        &self,
        at: WorldPoint,
        world: &dyn TrackWorld,
        world_per_px: f64,
    ) -> (WorldPoint, End) {
        let radius = SNAP_RADIUS_PX * world_per_px;
        let (legal, interior) = self.network.snap_candidates(at, world);
        let nearest = |candidates: &[(WorldPoint, End)]| {
            candidates
                .iter()
                .map(|(target, end)| (distance(at, *target), *target, *end))
                .filter(|(d, _, _)| *d <= radius)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, target, end)| (target, end))
        };
        let station_end = |contact: &(WorldPoint, End)| {
            let End::Interior(Contact::Path { path, .. }) = contact.1 else {
                return None;
            };
            self.network.station_of(path)?;
            self.network
                .free_ends(path)
                .into_iter()
                .min_by(|a, b| distance(at, a.0).total_cmp(&distance(at, b.0)))
                .map(|(end, join, _)| (end, End::Join(join)))
        };
        // Another company's line, where that is nearer than one's own, in a game where track
        // may join it.
        let theirs = || {
            let own = nearest(&interior).map(|(own, _)| distance(at, own));
            let (there, join) = shared::joint_near(world, at, radius)?;
            own.is_none_or(|own| distance(at, there) < own)
                .then_some((there, End::Join(join)))
        };
        nearest(&legal)
            .or_else(theirs)
            .or_else(|| {
                nearest(&interior).map(|touched| {
                    let branch = || match touched.1 {
                        End::Interior(contact) => self.network.branch_at(contact, touched.0),
                        _ => None,
                    };
                    station_end(&touched)
                        .or_else(|| branch().map(|(at, join)| (at, End::Join(join))))
                        .unwrap_or(touched)
                })
            })
            .unwrap_or((at, End::Free))
    }

    /// Validates a whole draft against the engine's rules. The first failing
    /// rule, in the design's table order, is the refusal.
    pub fn validate(
        &self,
        points: &[WorldPoint],
        ends: [End; 2],
        world: &dyn TrackWorld,
    ) -> Result<(), Refusal> {
        self.network.validate(points, ends, world)
    }
}
