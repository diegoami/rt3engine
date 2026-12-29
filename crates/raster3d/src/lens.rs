//! The camera with a lens: the same view, seen in perspective as the original
//! shows it, for a renderer on the graphics card (`docs/evidence/gpu3d-v1.md`).
//!
//! A camera with a lens looks at the same ground point through the same turn
//! and tilt, from so far away that a cell at that point is as many pixels wide
//! as the zoom says. [`Camera3::pixel`], [`Camera3::pick`], [`Camera3::ground`]
//! and the rest answer for what it shows. The point it turns about lies on the
//! ground, not at height zero.
//!
//! The rasteriser of this crate draws without a lens only.

use client_core::scene::{TerrainLayer, CELL_UNITS, FIXED_PER_UNIT};
use client_core::WorldPoint;

use crate::angles::{ANGLE_UNIT, DEFAULT_PITCH, PITCH_DEGREES};
use crate::pick::{ground_at, surface, Hit};
use crate::raster::COORDINATE_LIMIT;
use crate::{Camera3, Vertex, SUB};

/// The focal length in heights of the picture: the original's own projection
/// has 1.1852 to half of it (measured, 80 degrees from top to bottom).
pub const FOCAL_HEIGHTS: f64 = 1.1852 / 2.0;
/// Nothing nearer to the eye than this is seen: the original's own.
pub const NEAR: f64 = 8.0;
/// How far above the ground under it the eye stays (declared).
const CLEARANCE: f64 = 30.0;
/// Where a ray that never comes down is said to meet the ground.
const FAR: f64 = 1.0e7;

/// How far down the original looks from how far off, in degrees and world units:
/// the wheel moves its camera along this, and so does a drag that raises it
/// (measured, `docs/evidence/camera-path-v1.md`). From nearer than the first
/// it is the first, and from farther than the last the last.
const PATH: [(f64, f64); 12] = [
    (36.0, 5.7),
    (131.0, 18.8),
    (462.0, 27.4),
    (998.0, 34.5),
    (1548.0, 39.4),
    (2388.0, 45.1),
    (3420.0, 50.4),
    (4639.0, 55.5),
    (6183.0, 60.8),
    (8295.0, 66.8),
    (11190.0, 73.6),
    (16500.0, 84.3),
];
/// The nearest and the farthest it goes.
pub const DISTANCES: [f64; 2] = [36.0, 33_700.0];
/// How much farther or nearer one step of the wheel takes it, about: its own
/// steps are from 1.33 to 1.7 times.
pub const WHEEL_STEP: f64 = 1.4;
/// How far off the original is after every 50 pixels of a drag that lowers it, from its
/// farthest to its nearest (measured, `docs/evidence/camera-motion-v1.md`).
const DRAGGED: [f64; 16] = [
    33_700.0, 25_329.9, 19_147.6, 14_520.2, 11_051.5, 8_443.6, 6_485.3, 5_010.6, 3_868.9, 2_893.3,
    2_058.5, 1_364.5, 812.8, 403.8, 140.1, 36.0,
];
const DRAGGED_BY: f64 = 50.0;

/// How far off a drag of so many pixels brings the camera on its path, from `away`: farther by
/// one down the picture, nearer by one up.
pub fn dragged(away: f64, pixels: f64) -> f64 {
    let away = away.clamp(DISTANCES[0], DISTANCES[1]);
    let last = DRAGGED.len() - 1;
    let next = DRAGGED.partition_point(|far| *far > away).clamp(1, last);
    let (from, to) = (DRAGGED[next - 1], DRAGGED[next]);
    let at = (next - 1) as f64 + (from / away).ln() / (from / to).ln();
    let at = (at - pixels / DRAGGED_BY).clamp(0.0, last as f64);
    let next = (at.floor() as usize).min(last - 1);
    let (from, to) = (DRAGGED[next], DRAGGED[next + 1]);
    from * (to / from).powf(at - next as f64)
}

/// The flattest and the steepest with the player's own tilt.
const TILTS: [f64; 2] = [5.7, 84.3];

/// The tilt of the original's path at a distance.
fn tilt(away: f64) -> f64 {
    let next = PATH.partition_point(|(far, _)| *far < away);
    let (Some(from), Some(to)) = (PATH.get(next.wrapping_sub(1)), PATH.get(next)) else {
        return if next == 0 {
            PATH[0].1
        } else {
            PATH[PATH.len() - 1].1
        };
    };
    // Its steps are even in the distance's logarithm.
    let part = (away / from.0).ln() / (to.0 / from.0).ln();
    from.1 + (to.1 - from.1) * part
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lens {
    eye: [f64; 3],
    /// In pixels.
    focal: f64,
    /// The height the view turns about.
    pivot: f64,
    /// Pixels a world unit at the point in the middle.
    scale: f64,
    /// How far from the middle things are laid out for it.
    reach: f64,
}

/// What a renderer needs of a camera with a lens: its place and its axes in the
/// world, `x` east, `y` up, `z` north.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sighted {
    pub eye: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub forward: [f64; 3],
    /// The focal length in pixels.
    pub focal: f64,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn along(from: [f64; 3], way: [f64; 3], by: f64) -> [f64; 3] {
    std::array::from_fn(|axis| from[axis] + way[axis] * by)
}

/// The height the view turns about: that of the country round a point, so that
/// the picture does not jump with each hillock the view passes.
fn country(terrain: &TerrainLayer, at: WorldPoint, about: f64) -> f64 {
    let cell = CELL_UNITS as f64;
    let end = |count: usize| (count.max(2) - 1) as f64 * cell - 1.0;
    let ends = [end(terrain.cols), end(terrain.rows)];
    let mut sum = 0.0;
    for east in -2..=2 {
        for north in -2..=2 {
            let by = [f64::from(east), f64::from(north)].map(|step| step * about / 2.0);
            let near = [0, 1].map(|axis| (at[axis] + by[axis]).clamp(0.0, ends[axis]));
            sum += ground_at(terrain, near[0], near[1]).unwrap_or(0.0);
        }
    }
    sum / 25.0
}

impl Camera3 {
    /// The same view through a lens, `by` times as large as its zoom says,
    /// over `terrain`. It is tilted as the original is from there; a pitch preset
    /// other than the usual one is so much flatter or steeper.
    pub fn with_lens(self, by: f64, terrain: Option<&TerrainLayer>) -> Camera3 {
        let scale = self.px_per_cell as f64 * by / CELL_UNITS as f64;
        let focal = FOCAL_HEIGHTS * f64::from(self.height);
        let away = focal / scale;
        let degrees = |preset: u8| f64::from(PITCH_DEGREES[usize::from(preset)]);
        let own = degrees(self.pitch) - degrees(DEFAULT_PITCH) + self.raise;
        let down = (tilt(away) + own).clamp(TILTS[0], TILTS[1]).to_radians();
        let fixed = |value: f64| (value * ANGLE_UNIT).round() as i64;
        let (sin_pitch, cos_pitch) = (fixed(down.sin()), fixed(down.cos()));
        let tilted = Camera3 {
            sin_pitch,
            cos_pitch,
            ..self
        };
        let [.., forward] = tilted.axes();
        let centre = self
            .centre
            .map(|value| value as f64 / FIXED_PER_UNIT as f64);
        let back = |by: f64| [centre[0] - forward[0] * by, centre[1] - forward[2] * by];
        let pivot = terrain.map_or(0.0, |terrain| {
            let height = country(terrain, centre, away / 6.0);
            // The eye stays over the ground, and so does its way in.
            let least = (1..=4).filter_map(|quarter| {
                let by = away * f64::from(quarter) / 4.0;
                let [x, z] = back(by);
                let ground = ground_at(terrain, x, z)?;
                Some(ground + CLEARANCE * f64::from(quarter) / 4.0 + forward[1] * by)
            });
            least.fold(height, f64::max)
        });
        let eye = along([centre[0], pivot, centre[1]], forward, -away);
        let lens = Lens {
            eye,
            focal,
            pivot,
            scale,
            reach: f64::INFINITY,
        };
        Camera3 {
            lens: Some(lens),
            ..tilted
        }
    }

    /// The same view turned by so many degrees between the steps of the yaw, and looking so
    /// many degrees steeper down, through a lens that it is given after this too.
    pub fn leaning(self, [turn, raise]: [f64; 2]) -> Camera3 {
        if turn == 0.0 && raise == 0.0 {
            return self;
        }
        let part = |value: i64| value as f64 / ANGLE_UNIT;
        let yaw = part(self.sin_yaw).atan2(part(self.cos_yaw)) + turn.to_radians();
        let fixed = |value: f64| (value * ANGLE_UNIT).round() as i64;
        // Without a lens it looks down by its own steps, no flatter and no steeper.
        let ends = [PITCH_DEGREES[0], PITCH_DEGREES[PITCH_DEGREES.len() - 1]].map(f64::from);
        let own = f64::from(PITCH_DEGREES[usize::from(self.pitch)]) + raise;
        let down = own.clamp(ends[0], ends[1]).to_radians();
        Camera3 {
            sin_yaw: fixed(yaw.sin()),
            cos_yaw: fixed(yaw.cos()),
            sin_pitch: fixed(down.sin()),
            cos_pitch: fixed(down.cos()),
            raise,
            ..self
        }
    }

    /// Pixels a cell in the middle of the picture, for how fine things are laid
    /// out.
    pub(crate) fn detail(&self) -> f64 {
        match &self.lens {
            Some(lens) => lens.scale * CELL_UNITS as f64,
            None => self.px_per_cell as f64,
        }
    }

    /// The same, with things laid out only so far from the middle.
    pub fn reaching(self, reach: f64) -> Camera3 {
        let lens = self.lens.map(|lens| Lens { reach, ..lens });
        Camera3 { lens, ..self }
    }

    /// Where a camera with a lens is, and which way it looks.
    pub fn sighted(&self) -> Option<Sighted> {
        let lens = self.lens?;
        let [right, up, forward] = self.axes();
        Some(Sighted {
            eye: lens.eye,
            right,
            up,
            forward,
            focal: lens.focal,
        })
    }

    /// How large a thing at a point is drawn beside one in the middle of the
    /// picture: 1 without a lens, and `None` behind the eye.
    pub fn nearness(&self, point: [i64; 3]) -> Option<f64> {
        let Some(lens) = &self.lens else {
            return Some(1.0);
        };
        let point = point.map(|value| value as f64 / FIXED_PER_UNIT as f64);
        let away = dot(along(point, lens.eye, -1.0), self.axes()[2]);
        (away >= NEAR).then_some(lens.focal / away / lens.scale)
    }

    /// The height a view through a lens turns about, and a zoom about a place
    /// ([`Camera3::zoom_anchor`]) is taken at.
    pub fn turns_at(&self) -> f64 {
        self.lens.map_or(0.0, |lens| lens.pivot)
    }

    pub(crate) fn reach(&self) -> Option<f64> {
        self.lens.map(|lens| lens.reach)
    }

    /// Right, up and forward.
    fn axes(&self) -> [[f64; 3]; 3] {
        let part = |value: i64| value as f64 / ANGLE_UNIT;
        let (sin_yaw, cos_yaw) = (part(self.sin_yaw), part(self.cos_yaw));
        let (sin_pitch, cos_pitch) = (part(self.sin_pitch), part(self.cos_pitch));
        [
            [cos_yaw, 0.0, -sin_yaw],
            [sin_yaw * sin_pitch, cos_pitch, cos_yaw * sin_pitch],
            [sin_yaw * cos_pitch, -sin_pitch, cos_yaw * cos_pitch],
        ]
    }
}

impl Lens {
    pub(crate) fn scale(&self) -> f64 {
        self.scale
    }

    /// The way the ray of a pixel goes, as long as its share forward is 1.
    fn ray(&self, camera: &Camera3, x: f64, y: f64) -> [f64; 3] {
        let [right, up, forward] = camera.axes();
        let across = (x - f64::from(camera.width) / 2.0) / self.focal;
        let down = (y - f64::from(camera.height) / 2.0) / self.focal;
        along(along(forward, right, across), up, -down)
    }

    pub(crate) fn project(&self, camera: &Camera3, point: [i64; 3]) -> Vertex {
        let point = point.map(|value| value as f64 / FIXED_PER_UNIT as f64);
        let from = along(point, self.eye, -1.0);
        let [right, up, away] = camera.axes().map(|axis| dot(from, axis));
        // What is behind the eye is off the picture, to its own side.
        let away_seen = away.max(NEAR);
        let limit = COORDINATE_LIMIT as f64;
        let on = |middle: u32, by: f64| {
            let at = f64::from(middle) / 2.0 + self.focal * by / away_seen;
            (at * SUB as f64).round().clamp(-limit, limit) as i64
        };
        let behind = away < NEAR;
        Vertex {
            sx: match behind {
                true if right < 0.0 => -COORDINATE_LIMIT,
                true => COORDINATE_LIMIT,
                false => on(camera.width, right),
            },
            sy: match behind {
                true => COORDINATE_LIMIT,
                false => on(camera.height, -up),
            },
            depth: (away * 256.0) as i64,
        }
    }

    /// Where a pixel's ray is at a height; far off along it where it never is.
    pub(crate) fn ground(&self, camera: &Camera3, x: f64, y: f64, height: f64) -> WorldPoint {
        let ray = self.ray(camera, x, y);
        let level = ray[0].hypot(ray[2]).max(1e-9);
        let by = (height - self.eye[1]) / ray[1];
        let by = match by.is_finite() && by > 0.0 {
            true => by.min(FAR / level),
            false => FAR / level,
        };
        let at = along(self.eye, ray, by);
        [at[0], at[2]]
    }

    /// The first ground a pixel's ray comes to.
    pub(crate) fn pick(
        &self,
        camera: &Camera3,
        terrain: &TerrainLayer,
        x: f64,
        y: f64,
    ) -> Option<Hit> {
        let ray = self.ray(camera, x, y);
        let cell = CELL_UNITS as f64;
        // The part of the ray that is over the map.
        let (mut from, mut to) = (NEAR, FAR);
        for (axis, count) in [(0, terrain.cols), (2, terrain.rows)] {
            let end = (count - 1) as f64 * cell;
            if ray[axis].abs() < 1e-12 {
                if !(0.0..end).contains(&self.eye[axis]) {
                    return None;
                }
                continue;
            }
            let [a, b] = [0.0, end].map(|side| (side - self.eye[axis]) / ray[axis]);
            (from, to) = (from.max(a.min(b)), to.min(a.max(b)));
        }
        // Past the highest ground, or down past the lowest, there is none.
        let heights = terrain.heights.iter().copied();
        let unit = FIXED_PER_UNIT as f64;
        let highest = heights.clone().max()? as f64 / unit + 1.0;
        let lowest = heights.min()? as f64 / unit - 1.0;
        if ray[1] < 0.0 {
            from = from.max((highest - self.eye[1]) / ray[1]);
            to = to.min((lowest - self.eye[1]) / ray[1]);
        } else if ray[1] > 0.0 {
            to = to.min((highest - self.eye[1]) / ray[1]);
        }
        if from >= to {
            return None;
        }
        // The ground is flat between the cells' edges and diagonals.
        let mut breaks = vec![from, to];
        for (eye, way) in [
            (self.eye[0], ray[0]),
            (self.eye[2], ray[2]),
            (self.eye[0] - self.eye[2], ray[0] - ray[2]),
        ] {
            if way.abs() < 1e-12 {
                continue;
            }
            let [a, b] = [from, to].map(|by| (eye + by * way) / cell);
            for line in a.min(b).ceil() as i64..=a.max(b).floor() as i64 {
                let by = (line as f64 * cell - eye) / way;
                if by > from && by < to {
                    breaks.push(by);
                }
            }
        }
        breaks.sort_by(f64::total_cmp);
        let over = |by: f64| {
            let at = along(self.eye, ray, by);
            at[1] - surface(terrain, 1, at[2] / cell, at[0] / cell)
        };
        let mut before: Option<(f64, f64)> = None;
        for by in breaks {
            let gap = over(by);
            if let Some((last, was)) = before {
                if was > 0.0 && gap <= 0.0 {
                    let at = along(self.eye, ray, last + (by - last) * was / (was - gap));
                    let [x, y, z] = at;
                    return Some(Hit { x, y, z });
                }
            }
            before = Some((by, gap));
        }
        None
    }

    /// How far the ground at the middle's distance goes with the pointer.
    pub(crate) fn drag(&self, camera: &Camera3, dx: f64, dy: f64) -> (f64, f64) {
        let [right, _, forward] = camera.axes();
        let down = -forward[1];
        let (across, back) = (dx / self.scale, -dy / self.scale / down);
        let level = forward[0].hypot(forward[2]).max(1e-9);
        (
            right[0] * across + forward[0] / level * back,
            right[2] * across + forward[2] / level * back,
        )
    }

    /// Where the way from the eye to a point is at the height the view turns
    /// about: a zoom about that keeps the point on its pixel.
    pub(crate) fn anchor(&self, hit: &Hit) -> WorldPoint {
        let fall = self.eye[1] - hit.y;
        let by = (self.eye[1] - self.pivot) / fall;
        if fall <= 0.0 || !(0.0..=4.0).contains(&by) {
            return [hit.x, hit.z];
        }
        [
            self.eye[0] + (hit.x - self.eye[0]) * by,
            self.eye[2] + (hit.z - self.eye[2]) * by,
        ]
    }
}
