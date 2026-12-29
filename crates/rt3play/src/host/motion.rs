//! How the camera moves by hand (`docs/evidence/camera-motion-v1.md`). As in the original the
//! view runs after where the player sent it, by a part of the way that is left, and a held key
//! moves it evenly. All of it goes by time: the same at any number of pictures a second.
//!
//! [`ViewState`](client_core::view::ViewState) says where the view goes, in its own steps, and
//! the lean how far the picture is from that yet. In the 2D view nothing turns, and the picture
//! of the processor has zooms of its own, which it goes between at once.

use client_core::input::InputEvent;
use client_core::view::{DEFAULT_PITCH, DEFAULT_YAW, PITCH_DEGREES, YAW_STEPS};
use engine::track::WorldPoint;

use super::SessionHost;
use crate::{Ground, HostKey, Projection};

/// How many degrees a pixel of a drag turns the view (measured: 60.9 for 200).
pub const TURN_A_PIXEL: f64 = 0.305;
/// How many a held key turns it in a second (measured: 119.5).
pub const TURN_A_SECOND: f64 = 120.0;
/// How many one press of the key does (measured).
pub const TURN_A_PRESS: f64 = 2.5;
/// How many powers of two a held key zooms in a second (measured: 2.75 times in 0.6).
const ZOOM_A_SECOND: f64 = 2.4;
/// Declared: how many degrees a second a held key raises the view, which the original does
/// along its way in and out alone.
const RAISE_A_SECOND: f64 = 60.0;
/// Declared: the part of the window's width that a held arrow goes in a second, as the edge
/// does, and how many pixels one press.
const WIDTHS_A_SECOND: f64 = 0.5;
const PAN_A_PRESS: f64 = 32.0;
/// The part of what is left after a time is e to the minus of it through this, in milliseconds
/// (measured: 0.7 after a picture of 17.6, and 0.62 after one of 14 for the wheel).
const RUNS_AFTER: f64 = 49.0;
const ZOOMS_AFTER: f64 = 30.0;
/// So little is no way any more: thousandths of a degree or of a pixel.
const NOTHING: f64 = 1e-3;
/// A picture that took longer than this lets a held key move the view no further, in
/// milliseconds.
const LONGEST: f64 = 250.0;
/// The degrees of one step of the turn.
const STEP: f64 = 360.0 / YAW_STEPS as f64;

/// What is left of a way after a time in milliseconds, with a goal that goes on by so much a
/// millisecond, and how much of it was gone.
fn after(left: f64, goes: f64, ms: f64, slowness: f64) -> (f64, f64) {
    let went = ms.min(LONGEST);
    let part = (-went / slowness).exp();
    let now = left * part + goes * slowness * (1.0 - part);
    let mut now = now * (-(ms - went) / slowness).exp();
    if goes == 0.0 && now.abs() < NOTHING {
        now = 0.0;
    }
    (now, left + goes * went - now)
}

/// What is left to go, and which keys are down.
#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    /// Degrees of the turn and of the raising.
    turn: f64,
    raise: f64,
    /// Pixels of the picture's content, across and down.
    pan: [f64; 2],
    zoom: Option<Zooming>,
    /// The ground that a turn goes about, and the view's centre as it was left.
    about: Option<(WorldPoint, WorldPoint)>,
    held: Vec<HostKey>,
    /// Those that were down at the last poll.
    before: Vec<HostKey>,
}

/// A zoom on its way.
#[derive(Debug, Clone, Copy)]
struct Zooming {
    /// Powers of two that are left.
    left: f64,
    /// What it goes about, and the ground there that stays on its pixel.
    anchor: WorldPoint,
    hit: Option<raster3d::Hit>,
    slowness: f64,
}

impl Motion {
    /// Which way a pair of keys goes: 1 for the first.
    fn way(&self, [more, less]: [HostKey; 2]) -> f64 {
        let down = |key| f64::from(u8::from(self.held.contains(&key)));
        down(more) - down(less)
    }

    fn stop(&mut self) {
        (self.turn, self.raise, self.pan, self.zoom) = (0.0, 0.0, [0.0; 2], None);
    }
}

impl SessionHost {
    /// Tells which keys are down now, before a poll. Those that move the view do it evenly for
    /// as long as they are, and their repeats do nothing.
    pub fn hold(&mut self, keys: &[HostKey]) {
        self.motion.held = keys.to_vec();
    }

    /// Whether the view is still on its way.
    pub fn is_moving(&self) -> bool {
        let Motion {
            turn, raise, pan, ..
        } = self.motion;
        [turn, raise, pan[0], pan[1]] != [0.0; 4] || self.motion.zoom.is_some()
    }

    /// Lets the view rest where it is.
    pub(super) fn stop_moving(&mut self) {
        self.motion.stop();
    }

    /// All that says where the view looks now.
    pub(crate) fn looks(&self) -> (client_core::view::ViewState, f64, [f64; 2]) {
        (*self.view(), self.lens, self.lean)
    }

    /// Sends the view so many degrees on and up. The height stops at its ends.
    pub(super) fn send_turning(&mut self, turn: f64, raise: f64) {
        self.motion.turn += turn;
        let now = self.pitch_degrees();
        let goal = now + self.motion.raise;
        let ends = [PITCH_DEGREES[0], PITCH_DEGREES[PITCH_DEGREES.len() - 1]].map(f64::from);
        // A watcher may have left it beyond them.
        let to = (goal + raise).clamp(ends[0].min(now), ends[1].max(now));
        self.motion.raise = to - now;
        self.name_the_steps();
    }

    /// How far down the view looks now by the scale of its steps, in degrees.
    pub fn pitch_degrees(&self) -> f64 {
        f64::from(PITCH_DEGREES[usize::from(self.view().pitch())]) + self.lean[1]
    }

    /// Which way it looks now, in degrees.
    pub fn yaw_degrees(&self) -> f64 {
        (f64::from(self.view().yaw()) * STEP + self.lean[0]).rem_euclid(360.0)
    }

    /// Lets the view's own steps be those next to where it goes, and the lean the rest.
    fn name_the_steps(&mut self) {
        let steps = ((self.lean[0] + self.motion.turn) / STEP).round();
        let goal = self.pitch_degrees() + self.motion.raise;
        let away = |step: &usize| (f64::from(PITCH_DEGREES[*step]) - goal).abs();
        let next = (0..PITCH_DEGREES.len()).min_by(|a, b| away(a).total_cmp(&away(b)));
        let next = next.expect("there are some") as i32;
        let pitch = next - i32::from(self.view().pitch());
        if steps == 0.0 && pitch == 0 {
            return;
        }
        let now = self.pitch_degrees();
        self.turn_steps(steps as i32, pitch);
        self.lean[0] -= steps * STEP;
        self.lean[1] = now - f64::from(PITCH_DEGREES[next as usize]);
    }

    fn turn_steps(&mut self, yaw: i32, pitch: i32) {
        let world = self.session.track_world_for(self.laid_as);
        self.core.input(InputEvent::Turn { yaw, pitch }, &world);
    }

    /// Sends the view on by whole steps, from step to step where it stands between two.
    pub(super) fn send_a_step(&mut self, yaw: i32, up: i32) {
        let to = f64::from(yaw) * STEP;
        let goal = self.pitch_degrees() + self.motion.raise;
        let mut steps = PITCH_DEGREES.map(f64::from).into_iter();
        let next = match up {
            1.. => steps.find(|step| *step > goal + 0.5),
            0 => None,
            _ => steps.rev().find(|step| *step < goal - 0.5),
        };
        self.send_turning(to, next.map_or(0.0, |next| next - goal));
    }

    /// Puts the view back to the usual turn and height, at once.
    pub(super) fn set_upright(&mut self) {
        self.stop_moving();
        self.lean = [0.0; 2];
        let (yaw, pitch) = (self.view().yaw(), self.view().pitch());
        let by = |to: u8, from: u8| i32::from(to) - i32::from(from);
        self.turn_steps(by(DEFAULT_YAW, yaw), by(DEFAULT_PITCH, pitch));
    }

    /// Sends the zoom of the view in perspective on, about the ground at `anchor`.
    pub(super) fn send_zoom(&mut self, by: f64, anchor: WorldPoint) {
        self.send_zoom_at(by, anchor, ZOOMS_AFTER);
    }

    /// Turns the view by a drag of so many pixels across, and moves it along the original's
    /// path by those down, height, distance and tilt together. The picture of the processor,
    /// whose zooms are few, it tilts.
    pub(super) fn drag_turning(&mut self, across: f64, down: f64) {
        // The world turns with the hand, and the hand pulls the view up.
        let up = if self.in_perspective() { 0.0 } else { down };
        self.send_turning(-across * TURN_A_PIXEL, up * TURN_A_PIXEL);
        if down == 0.0 || !self.in_perspective() {
            return;
        }
        let left = self.motion.zoom.map_or(0.0, |zoom| zoom.left);
        let goal = self.zoom() + left;
        let cell = client_core::scene::CELL_UNITS as f64;
        let whole = raster3d::FOCAL_HEIGHTS * f64::from(self.height) * cell;
        let away = raster3d::dragged(whole / goal.exp2(), down);
        self.send_zoom_at((whole / away).log2() - goal, self.middle(), RUNS_AFTER);
    }

    fn send_zoom_at(&mut self, by: f64, anchor: WorldPoint, slowness: f64) {
        let [most, least] = self.zoom_ends();
        let now = self.zoom();
        let left = self.motion.zoom.map_or(0.0, |zoom| zoom.left);
        let to = (now + left + by).clamp(least, most);
        let hit = self.kept_by(anchor).map(|(_, hit)| hit);
        self.motion.zoom = Some(Zooming {
            left: to - now,
            anchor,
            hit,
            slowness,
        });
    }

    /// Whether a key moves the view, and what a press of it sends on. The repeats of one that
    /// is held say nothing new.
    pub(super) fn send_by(&mut self, key: HostKey) -> bool {
        let press = |motion: &mut Motion, across: f64, down: f64| {
            motion.pan[0] += across * PAN_A_PRESS;
            motion.pan[1] += down * PAN_A_PRESS;
        };
        let turns = matches!(
            key,
            HostKey::TurnLeft | HostKey::TurnRight | HostKey::TiltUp | HostKey::TiltDown
        );
        let pans = matches!(
            key,
            HostKey::Left | HostKey::Right | HostKey::Up | HostKey::Down
        );
        // The picture of the processor has zooms of its own, by presses and their repeats.
        let zooms = matches!(key, HostKey::Plus | HostKey::Minus) && self.in_perspective();
        if !(turns || pans || zooms) {
            return false;
        }
        if self.motion.held.contains(&key) && self.motion.before.contains(&key) {
            return true;
        }
        let step = raster3d::WHEEL_STEP.log2();
        match key {
            HostKey::Plus => self.send_zoom(step, self.middle()),
            HostKey::Minus => self.send_zoom(-step, self.middle()),
            HostKey::TurnLeft => self.send_turning(-TURN_A_PRESS, 0.0),
            HostKey::TurnRight => self.send_turning(TURN_A_PRESS, 0.0),
            HostKey::TiltDown => self.send_turning(0.0, -TURN_A_PRESS),
            HostKey::TiltUp => self.send_turning(0.0, TURN_A_PRESS),
            // An arrow moves the view that way, so the content the other.
            HostKey::Left => press(&mut self.motion, 1.0, 0.0),
            HostKey::Right => press(&mut self.motion, -1.0, 0.0),
            HostKey::Up => press(&mut self.motion, 0.0, 1.0),
            _ => press(&mut self.motion, 0.0, -1.0),
        }
        if pans {
            self.following = false;
        }
        true
    }

    /// Moves the view on by so many milliseconds.
    pub(super) fn move_on(&mut self, ms: u64) {
        let ms = ms as f64;
        let way = |keys| self.motion.way(keys);
        let turns = way([HostKey::TurnRight, HostKey::TurnLeft]) * TURN_A_SECOND / 1_000.0;
        let mut rises = way([HostKey::TiltUp, HostKey::TiltDown]) * RAISE_A_SECOND / 1_000.0;
        let across = self.wide() * WIDTHS_A_SECOND / 1_000.0;
        let pans = [
            way([HostKey::Left, HostKey::Right]) * across,
            way([HostKey::Up, HostKey::Down]) * across,
        ];
        let nearer = way([HostKey::Plus, HostKey::Minus]);
        self.motion.before = self.motion.held.clone();
        if ms == 0.0 {
            return;
        }
        // At an end of the height a held key raises it no more.
        let goal = self.pitch_degrees() + self.motion.raise + rises * ms.min(LONGEST);
        let ends = [PITCH_DEGREES[0], PITCH_DEGREES[PITCH_DEGREES.len() - 1]].map(f64::from);
        if rises != 0.0 && !(ends[0]..=ends[1]).contains(&goal) {
            self.send_turning(0.0, rises * ms.min(LONGEST));
            rises = 0.0;
        }
        self.pan_on(pans, ms);
        if nearer != 0.0 && self.in_perspective() {
            let by = nearer * ZOOM_A_SECOND * ms.min(LONGEST) / 1_000.0;
            self.send_zoom(by, self.middle());
        }
        let (turn, turned) = after(self.motion.turn, turns, ms, RUNS_AFTER);
        let (raise, raised) = after(self.motion.raise, rises, ms, RUNS_AFTER);
        if turned != 0.0 || raised != 0.0 {
            // Without a lens the view turns about a point under the ground in its middle.
            let kept = self.over_the_middle();
            self.lean = [self.lean[0] + turned, self.lean[1] + raised];
            (self.motion.turn, self.motion.raise) = (turn, raise);
            self.name_the_steps();
            self.keep_in_the_middle(kept);
        }
        if let Some(zoom) = self.motion.zoom {
            let (left, gone) = after(zoom.left, 0.0, ms, zoom.slowness);
            self.motion.zoom = (left != 0.0).then_some(Zooming { left, ..zoom });
            if self.in_perspective() {
                self.zoom_through_lens(gone, zoom.anchor, zoom.hit);
            }
        }
    }

    /// Moves the content on by its pixels.
    fn pan_on(&mut self, goes: [f64; 2], ms: f64) {
        let ways = [0, 1].map(|axis| after(self.motion.pan[axis], goes[axis], ms, RUNS_AFTER));
        self.motion.pan = ways.map(|way| way.0);
        let [dx, dy] = ways.map(|way| way.1);
        if (dx, dy) == (0.0, 0.0) {
            return;
        }
        let by = self.ground().map(|ground| ground.drag(dx, dy));
        if let Ok((dx_world, dz_world)) = by {
            self.input(InputEvent::Pan { dx_world, dz_world });
        }
    }

    /// The ground in the middle of the picture, where a turn would move it.
    fn over_the_middle(&self) -> Option<WorldPoint> {
        if self.projection() != Projection::ThreeD || self.in_perspective() {
            return None;
        }
        // The same for as long as the view does nothing but turn.
        let about = self.motion.about;
        if let Some((at, _)) = about.filter(|(_, left)| *left == self.view().centre()) {
            return Some(at);
        }
        let (w, h) = (f64::from(self.width) / 2.0, f64::from(self.height) / 2.0);
        self.ground().ok()?.world(w, h)
    }

    fn keep_in_the_middle(&mut self, kept: Option<WorldPoint>) {
        let (w, h) = (f64::from(self.width) / 2.0, f64::from(self.height) / 2.0);
        let Some((x, y)) = kept.and_then(|at| self.screen(at)) else {
            return;
        };
        let by = self.ground().map(|ground| ground.drag(w - x, h - y));
        if let Ok((dx_world, dz_world)) = by {
            self.input(InputEvent::Pan { dx_world, dz_world });
        }
        self.motion.about = kept.map(|at| (at, self.view().centre()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_way_is_gone_at_any_number_of_pictures() {
        let gone = |pictures: usize| {
            let ms = 240.0 / pictures as f64;
            let (mut left, mut all) = (18.0, 0.0);
            for _ in 0..pictures {
                let (rest, gone) = after(left, 0.12, ms, RUNS_AFTER);
                (left, all) = (rest, all + gone);
            }
            (left, all)
        };
        let (left, all) = gone(1);
        for pictures in [3, 14, 60] {
            let (rest, way) = gone(pictures);
            assert!((rest - left).abs() < 1e-9 && (way - all).abs() < 1e-9);
        }
    }

    /// A pull of 60 pixels at once, as the original's camera was read after each picture:
    /// 5.5, 3.85, 2.7 and 1.89 degrees.
    #[test]
    fn it_runs_after_the_hand_as_the_originals() {
        let mut left = 60.0 * TURN_A_PIXEL;
        for seen in [5.5, 3.85, 2.7, 1.89, 1.32, 0.92] {
            let (rest, gone) = after(left, 0.0, 17.6, RUNS_AFTER);
            assert!((gone - seen).abs() < 0.1, "{gone} and {seen}");
            left = rest;
        }
    }
}
