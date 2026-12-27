//! The heightfield ray cast: the world point under a frame pixel, and the
//! two mappings a host needs around it (milestone 10 claim C1).
//!
//! Under an orthographic camera every ray has one direction, so the ray
//! through a pixel is fixed by the ground point under that pixel at height
//! zero. A point of the ray at height `h` has its ground point `h /
//! tan(pitch)` back toward the camera from that one, so a greater height is
//! nearer the camera, and the ray is below the terrain where `h` is less
//! than the terrain's height there. That difference is piecewise linear
//! along the ray, with its breaks where the ground line crosses a cell edge
//! or a cell's diagonal, so the cast evaluates it exactly at those breaks
//! and at both ends, from the camera outward, and takes the first passage
//! from above the ground to below it: the surface nearest the camera, the
//! one the view draws. The terrain heights it reads are the scene's
//! fixed-point ones, through the engine's own sampler, so what it returns
//! lies on the surface the 3D view draws. At the far zooms the view draws the
//! terrain in blocks of several cells by their corners alone, and the cast
//! then reads those blocks and their diagonals in place of the cells'.
//!
//! Everything here is floating point built from `+`, `−`, `×` and `÷`
//! over the camera's integer tables, so it is the same on every platform.

use client_core::scene::{TerrainLayer, CELL_UNITS, FIXED_PER_UNIT};
use client_core::WorldPoint;

use crate::angles::ANGLE_UNIT;
use crate::mesh::block_step;
use crate::Camera3;

/// A point of the terrain surface under a frame pixel, in world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// The terrain height at a world point through the engine's sampler (the
/// decoded diagonal split), or `None` off the grid.
pub fn ground_at(terrain: &TerrainLayer, x: f64, z: f64) -> Option<f64> {
    let (rows, cols) = (terrain.rows, terrain.cols);
    if rows < 2 || cols < 2 || terrain.heights.len() != rows * cols {
        return None;
    }
    let cell = CELL_UNITS as f64;
    let (col, row) = (x / cell, z / cell);
    if !row.is_finite()
        || !col.is_finite()
        || row < 0.0
        || col < 0.0
        || row >= (rows - 1) as f64
        || col >= (cols - 1) as f64
    {
        return None;
    }
    Some(surface(terrain, 1, row, col))
}

/// The two grid lines of the drawn block a place lies in, `step` cells apart or
/// fewer in a side's last block, on a side of `count` lines; two at least.
fn block(at: f64, step: usize, count: usize) -> (usize, usize) {
    let last = (count - 2) / step * step;
    let near = (at as usize / step * step).min(last);
    (near, (near + step).min(count - 1))
}

/// The surface drawn in blocks of `step` cells at a point given in cells, the
/// map's outer edges included: a
/// point on the last row or column is read in the cell before it. The grid has
/// two rows and two columns at least.
pub(crate) fn surface(terrain: &TerrainLayer, step: usize, row: f64, col: f64) -> f64 {
    let (rows, cols) = (terrain.rows, terrain.cols);
    let (row, col) = (
        row.clamp(0.0, (rows - 1) as f64),
        col.clamp(0.0, (cols - 1) as f64),
    );
    let ((r, up), (c, right)) = (block(row, step, rows), block(col, step, cols));
    let (u, v) = (
        (col - c as f64) / (right - c) as f64,
        (row - r as f64) / (up - r) as f64,
    );
    let get = |r: usize, c: usize| terrain.heights[r * cols + c] as f64 / FIXED_PER_UNIT as f64;
    let start = get(r, c);
    let (side, end) = if u >= v {
        (get(r, right), get(up, right))
    } else {
        (get(up, c), get(up, right))
    };
    start + u.max(v) * (side - start) + u.min(v) * (end - side)
}

impl Camera3 {
    /// Pixels per world unit; through a lens, in the middle of the picture.
    pub fn scale(&self) -> f64 {
        if let Some(lens) = &self.lens {
            return lens.scale();
        }
        self.px_per_cell as f64 / CELL_UNITS as f64
    }

    /// The sines and cosines of the camera's angles, as numbers.
    fn angles(&self) -> (f64, f64, f64, f64) {
        (
            self.sin_yaw as f64 / ANGLE_UNIT,
            self.cos_yaw as f64 / ANGLE_UNIT,
            self.sin_pitch as f64 / ANGLE_UNIT,
            self.cos_pitch as f64 / ANGLE_UNIT,
        )
    }

    /// The ground point at height zero under frame pixel `(x, y)`.
    fn ground_origin(&self, x: f64, y: f64) -> (f64, f64) {
        let (sin_yaw, cos_yaw, sin_pitch, _) = self.angles();
        let scale = self.scale();
        let right = (x - f64::from(self.width) / 2.0) / scale;
        let along = ((f64::from(self.height) / 2.0 - y) / scale) / sin_pitch;
        let centre = (
            self.centre[0] as f64 / FIXED_PER_UNIT as f64,
            self.centre[1] as f64 / FIXED_PER_UNIT as f64,
        );
        (
            centre.0 + right * cos_yaw + along * sin_yaw,
            centre.1 - right * sin_yaw + along * cos_yaw,
        )
    }

    /// The ground point under frame pixel `(x, y)` of a point `height`
    /// above height zero: where the pixel's ray is at that height.
    pub fn ground(&self, x: f64, y: f64, height: f64) -> WorldPoint {
        if let Some(lens) = &self.lens {
            return lens.ground(self, x, y, height);
        }
        let (sin_yaw, cos_yaw, sin_pitch, cos_pitch) = self.angles();
        let (origin_x, origin_z) = self.ground_origin(x, y);
        let back = height * (cos_pitch / sin_pitch);
        [origin_x - back * sin_yaw, origin_z - back * cos_yaw]
    }

    /// The height at which the view draws the terrain at a world point:
    /// [`ground_at`] from the Game zoom in, that of the block's two triangles at
    /// the far zooms. `None` off the grid.
    pub fn drawn_ground_at(&self, terrain: &TerrainLayer, x: f64, z: f64) -> Option<f64> {
        let cell = CELL_UNITS as f64;
        ground_at(terrain, x, z).map(|_| surface(terrain, block_step(self), z / cell, x / cell))
    }

    /// The drawn terrain point under frame pixel `(x, y)`: `None` when
    /// the pixel's ray leaves the map above the ground (it shows the
    /// background). A ray that starts under the ground is only picked once
    /// it is above it again, as the view draws the terrain's underside not
    /// at all.
    pub fn pick(&self, terrain: &TerrainLayer, x: f64, y: f64) -> Option<Hit> {
        let (rows, cols) = (terrain.rows, terrain.cols);
        if rows < 2 || cols < 2 || terrain.heights.len() != rows * cols {
            return None;
        }
        if let Some(lens) = &self.lens {
            return lens.pick(self, terrain, x, y);
        }
        let (sin_yaw, cos_yaw, sin_pitch, cos_pitch) = self.angles();
        if sin_pitch <= 0.0 {
            return None;
        }
        let (origin_x, origin_z) = self.ground_origin(x, y);
        // The ground point at height h is (origin + h * slope).
        let cotangent = cos_pitch / sin_pitch;
        let (slope_x, slope_z) = (-cotangent * sin_yaw, -cotangent * cos_yaw);
        let cell = CELL_UNITS as f64;
        let (west, south) = (0.0, 0.0);
        let (east, north) = ((cols - 1) as f64 * cell, (rows - 1) as f64 * cell);
        let lowest =
            terrain.heights.iter().copied().min().unwrap_or(0) as f64 / FIXED_PER_UNIT as f64;
        // The heights whose ground point is on the map.
        let mut low = lowest - 1.0;
        let mut high = f64::INFINITY;
        for (origin, slope, near, far) in [
            (origin_x, slope_x, west, east),
            (origin_z, slope_z, south, north),
        ] {
            if slope.abs() < 1e-12 {
                if origin < near || origin >= far {
                    return None;
                }
                continue;
            }
            let (a, b) = ((near - origin) / slope, (far - origin) / slope);
            low = low.max(a.min(b));
            high = high.min(a.max(b));
        }
        if low > high {
            return None;
        }
        // Where the ground line meets a cell edge or a diagonal: the
        // coordinate x, z and x − z are each a whole number of cells there.
        // Both ends of the on-map stretch, the camera's side first, and
        // the breaks in between.
        let step = block_step(self);
        let mut heights = vec![high, low];
        for (index, (origin, slope)) in [
            (origin_x, slope_x),
            (origin_z, slope_z),
            (origin_x - origin_z, slope_x - slope_z),
        ]
        .into_iter()
        .enumerate()
        {
            if index == 2 && step > 1 {
                // The diagonals of blocks are found block by block, below.
                break;
            }
            if slope.abs() < 1e-12 {
                continue;
            }
            let (from, to) = (origin + low * slope, origin + high * slope);
            let first = (from.min(to) / cell).ceil() as i64;
            let last = (from.max(to) / cell).floor() as i64;
            for multiple in first..=last {
                let height = (multiple as f64 * cell - origin) / slope;
                if height > low && height < high {
                    heights.push(height);
                }
            }
        }
        if step > 1 {
            // Between two neighbouring lines the ray is over one block, whose
            // diagonal it crosses once at most. A side's last block may be no
            // square, so the diagonals are no family of lines.
            heights.sort_by(|a, b| b.total_cmp(a));
            let mut diagonals = Vec::new();
            for pair in heights.windows(2) {
                let middle = (pair[0] + pair[1]) / 2.0;
                let across = |origin: f64, slope: f64, count: usize| {
                    let at = ((origin + middle * slope) / cell).clamp(0.0, (count - 1) as f64);
                    let (near, far) = block(at, step, count);
                    let wide = (far - near) as f64 * cell;
                    ((origin - near as f64 * cell) / wide, slope / wide)
                };
                let (u, by_u) = across(origin_x, slope_x, cols);
                let (v, by_v) = across(origin_z, slope_z, rows);
                let height = (v - u) / (by_u - by_v);
                if height.is_finite() && height < pair[0] && height > pair[1] {
                    diagonals.push(height);
                }
            }
            heights.extend(diagonals);
        }
        // From the camera into the scene: the nearest height first. The
        // visible surface is the first passage from above the ground to
        // below it along that way.
        heights.sort_by(|a, b| b.total_cmp(a));
        let gap_at = |height: f64| {
            let (px, pz) = (origin_x + height * slope_x, origin_z + height * slope_z);
            // Every height taken has its point on the map, its edges included:
            // where the ray comes in over the last row or column is one.
            height - surface(terrain, step, pz / cell, px / cell)
        };
        let (mut previous_height, mut previous) = (f64::INFINITY, None);
        let mut was_above = false;
        for height in heights {
            let gap = gap_at(height);
            if let Some(before) = previous {
                if was_above && gap <= 0.0 {
                    // The ray went from above the ground to below it between
                    // the two heights; the gap is linear between them.
                    let part = before / (before - gap);
                    let hit = previous_height + part * (height - previous_height);
                    return Some(Hit {
                        x: origin_x + hit * slope_x,
                        y: hit,
                        z: origin_z + hit * slope_z,
                    });
                }
            }
            was_above = gap > 0.0;
            previous = Some(gap);
            previous_height = height;
        }
        None
    }

    /// How far the view's content moves on the ground when the pointer
    /// moves `(dx, dy)` pixels, so that the ground under the pointer
    /// follows it: the inverse of the projection restricted to the ground
    /// plane.
    pub fn drag(&self, dx: f64, dy: f64) -> (f64, f64) {
        if let Some(lens) = &self.lens {
            return lens.drag(self, dx, dy);
        }
        let (sin_yaw, cos_yaw, sin_pitch, _) = self.angles();
        let right = dx / self.scale();
        let along = (-dy / self.scale()) / sin_pitch;
        (
            right * cos_yaw + along * sin_yaw,
            -right * sin_yaw + along * cos_yaw,
        )
    }

    /// The view's centre to pass to a zoom that keeps `hit` on its pixel.
    /// The view state keeps a ground point still, and the ray through the
    /// hit's pixel meets height zero one `hit.y / tan(pitch)` behind it,
    /// measured toward the camera.
    pub fn zoom_anchor(&self, hit: &Hit) -> WorldPoint {
        if let Some(lens) = &self.lens {
            return lens.anchor(hit);
        }
        let (sin_yaw, cos_yaw, sin_pitch, cos_pitch) = self.angles();
        let back = hit.y * (cos_pitch / sin_pitch);
        [hit.x + back * sin_yaw, hit.z + back * cos_yaw]
    }

    /// The view's centre that has a point of the ground in the middle.
    pub fn centred_on(&self, hit: &Hit) -> WorldPoint {
        match self.lens {
            Some(_) => [hit.x, hit.z],
            None => self.zoom_anchor(hit),
        }
    }

    /// A world point in the scene's fixed point as a frame pixel, `(x, y)`
    /// in pixels from the top-left corner; the pixel a pointer over that
    /// point is at, and the inverse of [`Camera3::pick`].
    pub fn pixel(&self, point: [i64; 3]) -> (f64, f64) {
        let vertex = self.project(point);
        (
            (vertex.sx >> 4) as f64 + (vertex.sx & 0xf) as f64 / 16.0,
            (vertex.sy >> 4) as f64 + (vertex.sy & 0xf) as f64 / 16.0,
        )
    }

    /// Whether a face listed `a → b → c` is turned to the camera, in the
    /// builder's winding.
    pub fn facing(&self, a: [i64; 3], b: [i64; 3], c: [i64; 3]) -> bool {
        let (a, b, c) = (self.project(a), self.project(b), self.project(c));
        let area = i128::from(b.sx - a.sx) * i128::from(c.sy - a.sy)
            - i128::from(b.sy - a.sy) * i128::from(c.sx - a.sx);
        area < 0
    }
}
