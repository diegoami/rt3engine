//! Track that joins another company's (#711, `docs/evidence/shared-track-v1.md`), in a game
//! that has it. The original lets a player branch off any line, for the price of the track.
//!
//! A joint lies on the side of who made it: its path ends in a [`Join::Another`]. The other
//! company's line has no point for it and does not change. So what the other does with its own
//! track needs no care here, and a joint holds as long as there is a line where it is.
//!
//! Declared: a joint is refused where the other's rails are off the ground, as a branch off
//! one's own track is.

use super::*;
use crate::standing::Line;

/// The place on another company's track nearest to `near`, within `reach`, where track can
/// join it, and the join.
pub fn joint_near(
    world: &dyn TrackWorld,
    near: WorldPoint,
    reach: f64,
) -> Option<(WorldPoint, Join)> {
    if !world.shares_track() {
        return None;
    }
    let lines = world
        .others()
        .iter()
        .flat_map(|one| one.lines.iter().map(move |line| (one.company, line)));
    let (company, at, line) = lines
        .filter(|(_, line)| !line.is_far_from(&[near], reach))
        .map(|(company, line)| (company, nearest_on(line.points(), near), line))
        .filter(|(_, at, _)| distance(*at, near) <= reach)
        .min_by(|a, b| distance(a.1, near).total_cmp(&distance(b.1, near)))?;
    on_the_ground(line, at).then_some((at, Join::Another { company }))
}

/// Whether track may join that company's at exactly `at`.
pub(super) fn is_joint(world: &dyn TrackWorld, company: u32, at: WorldPoint) -> bool {
    let exact = |line: &Line| distance(nearest_on(line.points(), at), at) <= CONTACT_TOLERANCE;
    let line = line_at(world, company, at);
    world.shares_track() && line.is_some_and(|line| exact(line) && on_the_ground(line, at))
}

/// The unit directions in which track leaves that company's line at `at`: along it, either
/// way.
pub fn ways(world: &dyn TrackWorld, company: u32, at: WorldPoint) -> Vec<WorldPoint> {
    let Some(line) = line_at(world, company, at) else {
        return Vec::new();
    };
    let legs = line.points().windows(2);
    // At a point of the line two legs meet: each leads away from it.
    let touching = legs
        .filter(|leg| distance(nearest_on_segment(at, leg[0], leg[1]), at) <= CONTACT_TOLERANCE);
    let mut ways = Vec::new();
    for leg in touching {
        for to in [leg[0], leg[1]] {
            let length = distance(at, to);
            if length > 1e-3 {
                ways.push([(to[0] - at[0]) / length, (to[1] - at[1]) / length]);
            }
        }
    }
    // Where the line ends, track may go on from it.
    if let [only] = ways[..] {
        ways.push([-only[0], -only[1]]);
    }
    ways
}

/// Track leaves another's line as it does one's own: its first leg turns at most
/// [`MAX_TURN_DEGREES`] from it.
pub(super) fn check_leads(
    points: &[WorldPoint],
    ends: [End; 2],
    world: &dyn TrackWorld,
) -> Result<(), Refusal> {
    let last = points.len() - 1;
    for (end, vertex, next) in [(ends[0], 0, 1), (ends[1], last, last.saturating_sub(1))] {
        let End::Join(Join::Another { company }) = end else {
            continue;
        };
        let at = points[vertex];
        let degrees = ways(world, company, at)
            .into_iter()
            .map(|out| turn_degrees([at[0] - out[0], at[1] - out[1]], at, points[next]))
            .fold(f64::INFINITY, f64::min);
        if degrees > MAX_TURN_DEGREES + 1e-6 {
            return Err(Refusal::TooSharp { vertex, degrees });
        }
    }
    Ok(())
}

impl Network {
    /// Notes that an end of a line that stood as the game began joins a company's track.
    pub(crate) fn stand_joint(&mut self, line: usize, end: u8, company: u32) {
        let join = |network: &mut Network| {
            if network.joins[line][usize::from(end)].is_none() {
                network.joins[line][usize::from(end)] = Some(Join::Another { company });
                let own = |one: &(WorldPoint, usize, u8)| (one.1, one.2) == (line, end);
                network.live_ends.retain(|one| !own(one));
            }
        };
        join(self);
        if let Some(stood) = &self.stood {
            let mut alone = stood.alone.clone();
            join(&mut alone);
            let lines = Arc::clone(&stood.lines);
            self.stood = Some(Arc::new(Stood { lines, alone }));
        }
    }

    /// The network without the joints to a company's track that has gone where they are: an
    /// end like any other is left. As where track is taken down, no undo reaches past it.
    /// `None` where all of them hold.
    pub(crate) fn let_go(&self, company: u32, lines: &[Line]) -> Option<Network> {
        let mut network = self.clone();
        for (path, joins) in network.joins.iter_mut().enumerate() {
            let points = &self.paths[path];
            for (end, at) in [points[0], points[points.len() - 1]]
                .into_iter()
                .enumerate()
            {
                let named = joins[end] == Some(Join::Another { company });
                if named && !lines.iter().any(|line| is_on(line, at)) {
                    joins[end] = None;
                    network.live_ends.push((at, path, end as u8));
                }
            }
        }
        let stood = self
            .standing_lines()
            .map_or(Vec::new(), |lines| lines.to_vec());
        (network.joins != self.joins).then(|| network.for_good(stood))
    }
}

/// How far a joint may lie off the other's line. One that is laid is on it; in a save of the
/// original the pieces of two companies meet only about there.
pub(crate) const JOINT_REACH: f64 = 0.5;

/// Whether a joint at a place is with a line.
pub(crate) fn is_on(line: &Line, at: WorldPoint) -> bool {
    !line.is_far_from(&[at], 1.0) && distance(nearest_on(line.points(), at), at) <= JOINT_REACH
}

/// The point of a line next to a place, no farther from it than `reach`.
pub(crate) fn beside(line: &Line, at: WorldPoint, reach: f64) -> Option<WorldPoint> {
    if line.points().len() < 2 || line.is_far_from(&[at], reach) {
        return None;
    }
    let stop = nearest_on(line.points(), at);
    (distance(stop, at) <= reach).then_some(stop)
}

fn line_at(world: &dyn TrackWorld, company: u32, at: WorldPoint) -> Option<&Line> {
    let theirs = world.others().iter().filter(|one| one.company == company);
    theirs
        .flat_map(|one| &one.lines)
        .find(|line| is_on(line, at))
}

fn nearest_on(points: &[WorldPoint], at: WorldPoint) -> WorldPoint {
    let (segment, _) = nearest_segment(points, at);
    nearest_on_segment(at, points[segment], points[segment + 1])
}

fn on_the_ground(line: &Line, at: WorldPoint) -> bool {
    let points = line.points();
    let (segment, _) = nearest_segment(points, at);
    let before = path_length(&points[..=segment]);
    line.is_on_ground(before + distance(points[segment], at))
}
