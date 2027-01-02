//! The options of the plan of the month on the map (#776): the one in hand in bright bands with
//! its stations and what they reach, the others fainter, each with its number.

use client_core::view::PITCH_DEGREES;
use engine::track::WorldPoint;
use raster2d::{Frame, Rgb};

use super::SessionHost;
use crate::Ground;
use crate::{overlay, text};

/// What an option would build, where.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Planned {
    /// Its track, line by line.
    pub lines: Vec<Vec<WorldPoint>>,
    /// Its stations.
    pub stations: Vec<WorldPoint>,
    /// The buildings it is about.
    pub buildings: Vec<WorldPoint>,
    /// The number it has in the list, or `None` for its place here.
    pub number: Option<usize>,
}

/// How high the view of a plan stands over the ground, in degrees.
const FROM_ABOVE: f64 = 55.0;
const IN_HAND: Rgb = [255, 226, 96];
const OTHER: Rgb = [222, 228, 236];
const NUMBER: Rgb = [12, 14, 18];
/// How much of another option's line shows, of 256.
const FAINT: u32 = 150;

impl SessionHost {
    /// Shows these on the map, with the one in hand; nothing of the game changes.
    pub fn show_planned(&mut self, all: Vec<Planned>, in_hand: Option<usize>) {
        self.planned = (all, in_hand);
    }

    /// Tells which part of the picture the plan leaves free.
    pub fn leave_room(&mut self, room: [f64; 4]) {
        self.planned_room = Some(room);
    }

    pub fn planned(&self) -> &[Planned] {
        &self.planned.0
    }

    /// Whether all of one lies in this part of the world's picture already.
    pub fn sees_planned(&self, [x, y, w, h]: [f64; 4], nth: usize) -> bool {
        let points = self.planned.0.get(nth).map_or(Vec::new(), Planned::points);
        points.into_iter().all(|at| {
            self.screen(at)
                .is_some_and(|at| at.0 >= x && at.0 <= x + w && at.1 >= y && at.1 <= y + h)
        })
    }

    /// Moves the view so that all of them, or one, lie in this part of the world's picture, nearer or
    /// farther as that needs. Whether there is such a view.
    pub fn look_over_planned(&mut self, [x, y, w, h]: [f64; 4], only: Option<usize>) -> bool {
        self.planned_room = Some([x, y, w, h]);
        let chosen = self.planned.0.iter().enumerate();
        let chosen = chosen.filter(|(nth, _)| only.is_none_or(|only| only == *nth));
        let all: Vec<WorldPoint> = chosen.flat_map(|(_, one)| one.points()).collect();
        let Some(first) = all.first().copied() else {
            return true;
        };
        if self.in_perspective() {
            // From higher up than one looks at a train, so that lines lie beside each other.
            let preset = PITCH_DEGREES[usize::from(self.view().pitch())];
            self.set_lean([self.lean()[0], FROM_ABOVE - f64::from(preset)]);
        }
        // From near to far: the card's camera has every distance, the processor's some.
        let steps: Vec<f64> = match self.in_perspective() {
            true => (0..14).map(|step| 5.5 - 0.25 * f64::from(step)).collect(),
            false => vec![5.0, 3.0],
        };
        for zoom in steps {
            // A building alone is looked at with the towns about it.
            if all.len() == 1 && zoom > 4.0 {
                continue;
            }
            self.look_from(first, zoom);
            for _ in 0..4 {
                let seen: Vec<(f64, f64)> = all.iter().filter_map(|at| self.screen(*at)).collect();
                let side = |of: fn(&(f64, f64)) -> f64| {
                    let least = seen.iter().map(of).fold(f64::INFINITY, f64::min);
                    let most = seen.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
                    [least, most]
                };
                let ([left, right], [top, foot]) = (side(|at| at.0), side(|at| at.1));
                if left >= x && right <= x + w && top >= y && foot <= y + h {
                    return true;
                }
                let Ok(ground) = self.ground() else {
                    return false;
                };
                let now = ground.world((left + right) / 2.0, (top + foot) / 2.0);
                let wanted = ground.world(x + w / 2.0, y + h / 2.0);
                let Some((now, wanted)) = now.zip(wanted) else {
                    break;
                };
                let centre = self.view().centre();
                self.look_at([
                    centre[0] + now[0] - wanted[0],
                    centre[1] + now[1] - wanted[1],
                ]);
            }
        }
        false
    }

    pub(super) fn draw_planned(&self, frame: &mut Frame) {
        let (all, in_hand) = &self.planned;
        let others = (0..all.len()).filter(|nth| Some(*nth) != *in_hand);
        let mut taken = Vec::new();
        for nth in others.chain(*in_hand) {
            if let Some(one) = all.get(nth) {
                self.draw_option(frame, (nth, one), Some(nth) == *in_hand, &mut taken);
            }
        }
    }

    fn draw_option(
        &self,
        frame: &mut Frame,
        (nth, one): (usize, &Planned),
        in_hand: bool,
        taken: &mut Vec<(f64, f64)>,
    ) {
        let ink = if in_hand { IN_HAND } else { OTHER };
        for line in &one.lines {
            for ends in line.windows(2) {
                let (Some(from), Some(to)) = (self.screen(ends[0]), self.screen(ends[1])) else {
                    continue;
                };
                match in_hand {
                    true => overlay::band(frame, from, to, ink),
                    false => {
                        for by in [0.0, 1.0] {
                            let shifted = |(x, y): (f64, f64)| (x, y + by);
                            overlay::faint(frame, shifted(from), shifted(to), ink, FAINT);
                        }
                    }
                }
            }
        }
        for at in &one.stations {
            if in_hand {
                overlay::outline(frame, &self.ring(*at, None), ink);
            }
            if let Some(at) = self.screen(*at) {
                overlay::mark(frame, at, ink);
            }
        }
        // Its number stands in the middle of its lines, and at its buildings.
        let middle = |line: &Vec<WorldPoint>| {
            let half = crate::shots::length(line) / 2.0;
            let parts = 1..line.len();
            let mut after = parts.filter(|end| crate::shots::length(&line[..=*end]) >= half);
            let [from, to] = after.next().map(|end| [line[end - 1], line[end]])?;
            Some([(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0])
        };
        let buildings = one.buildings.iter().copied();
        let buildings = buildings.filter_map(|at| Some((self.screen(at)?, true)));
        let lines = one.lines.iter().filter_map(middle);
        let lines = lines.filter_map(|at| Some((self.screen(at)?, false)));
        let all: Vec<((f64, f64), bool)> = buildings.chain(lines).collect();
        let digit = one.number.unwrap_or(nth + 1).to_string();
        let edge = |at| self.planned_room.and_then(|room| at_the_edge(room, at));
        let mut shown: Vec<(f64, f64)> = Vec::new();
        for (at, building) in all.iter().filter(|(at, _)| edge(*at).is_none()) {
            // A building and its coin are not covered.
            let at = match building {
                true => (at.0 - 26.0, at.1 - 22.0),
                false => *at,
            };
            // A line may be laid in several pieces: one number is enough for them.
            if shown
                .iter()
                .all(|one| (one.0 - at.0).hypot(one.1 - at.1) > 50.0)
            {
                number(frame, at, ink, &digit);
                shown.push(at);
            }
        }
        // One that lies outside the free part of the view stands at its edge, with a tip that
        // points to it.
        // All of the one in hand, and of another only where nothing of it is seen.
        let away = all.iter().filter_map(|(at, _)| edge(*at));
        let most = match (in_hand, shown.is_empty()) {
            (true, _) => 4,
            (false, true) => 1,
            (false, false) => 0,
        };
        let near = |one: &(f64, f64), at: (f64, f64)| {
            (one.0 - at.0).abs() < 26.0 && (one.1 - at.1).abs() < 25.0
        };
        // A tip does not lie on a number that is shown.
        taken.extend(&shown);
        let mut own: Vec<(f64, f64)> = Vec::new();
        for (mut at, toward) in away {
            // Two things of it that lie the same way need one.
            if own.len() == most || own.iter().any(|one| near(one, at)) {
                continue;
            }
            // Several may lie that way: they stand under each other.
            while taken.iter().any(|one| near(one, at)) {
                at.1 += 25.0;
            }
            taken.push(at);
            own.push(at);
            overlay::tip(frame, at, toward, ink);
            number(frame, at, ink, &digit);
        }
    }
}

impl Planned {
    /// All that has to be seen of it.
    fn points(&self) -> Vec<WorldPoint> {
        let lines = self.lines.iter().flatten();
        let all = lines.chain(&self.stations).chain(&self.buildings);
        all.copied().collect()
    }
}

fn number(frame: &mut Frame, at: (f64, f64), ink: Rgb, digit: &str) {
    overlay::badge(frame, at, ink);
    let (x, y) = (at.0.round() as i64, at.1.round() as i64);
    let end = i64::from(frame.width);
    text::draw(frame, digit, x - 4, y - 6, 2, NUMBER, end);
}

/// Where the way from the middle of a room to a point outside it leaves the room, and in which
/// direction that is; `None` for a point within.
fn at_the_edge([x, y, w, h]: [f64; 4], at: (f64, f64)) -> Option<((f64, f64), (f64, f64))> {
    // What is just outside can be seen all the same.
    const NEAR: f64 = 30.0;
    let (middle, half) = ((x + w / 2.0, y + h / 2.0), (w / 2.0, h / 2.0));
    let away = (at.0 - middle.0, at.1 - middle.1);
    if away.0.abs() <= half.0 + NEAR && away.1.abs() <= half.1 + NEAR {
        return None;
    }
    let part = (half.0 / away.0.abs().max(1e-6)).min(half.1 / away.1.abs().max(1e-6));
    let long = away.0.hypot(away.1);
    Some((
        (middle.0 + away.0 * part, middle.1 + away.1 * part),
        (away.0 / long, away.1 / long),
    ))
}
