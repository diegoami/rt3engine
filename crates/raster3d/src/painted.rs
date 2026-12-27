//! The ground as a picture: the map's own painted ground
//! (`rt3_kit::ground`), lit by the terrain's slopes and with the sea and the
//! rivers on it, made once for a map and laid over the terrain
//! (`docs/evidence/ground-picture-v1.md`).
//!
//! The strengths and the colours of water are measured on the original's
//! picture at one hour of the day. The light and the shore's course are
//! declared. It is all whole numbers but for the light's square root, as the
//! rest of the view.

use client_core::scene::{TerrainLayer, CELL_UNITS};
use client_core::WorldPoint;
use raster2d::Rgb;

/// What the original shows of a pixel of the picture on level ground at its
/// noon, its brightest: so many 256ths of it, and as much more on every channel.
const STRENGTH: i64 = 243;
const LIFT: i64 = 10;
/// The original's open sea, which its lakes have too, and its rivers.
pub const SEA: Rgb = [49, 69, 96];
pub const RIVER: Rgb = [71, 95, 72];
/// What lies beyond the map, and its cut edge.
pub const SKY: Rgb = [205, 208, 222];
pub const EDGE: Rgb = [74, 66, 58];

/// The light on a slope: 256 on level ground, no less and no more than these.
const DARKEST: i64 = 128;
const BRIGHTEST: i64 = 448;
/// Toward the light: from the south west, as the models have it
/// ([`crate::raster::sunlit`]).
const LIGHT: [f64; 3] = crate::raster::SUN;
/// How much of the light has no direction.
const AMBIENT: f64 = 0.5;

/// Water begins where so many 256ths of the ground about a point are water,
/// and is whole where these are: the cells' corners are cut so.
const SHORE: [i64; 2] = [88, 116];

/// The sides of the finished picture: four pixels a cell where there is room.
const LEAST_SIDE: usize = 1024;
const MOST_SIDE: usize = 2048;

/// The fourth value of a pixel of water.
const WET: u8 = 0;

/// One size of the picture: RGB in one word each, and [`WET`] or 255.
#[derive(Debug, Clone)]
struct Level {
    side: usize,
    pixels: Vec<[u8; 4]>,
}

/// The finished ground of one map, the south row first as the terrain's.
#[derive(Debug, Clone)]
pub struct Painted {
    levels: Vec<Level>,
    rows: usize,
    cols: usize,
}

/// A value between the four corners of a square, `u` and `v` of 256 in.
fn between(corners: [i64; 4], u: i64, v: i64) -> i64 {
    let [a, b, c, d] = corners;
    let (low, high) = (a * (256 - u) + b * u, c * (256 - u) + d * u);
    (low * (256 - v) + high * v) >> 16
}

/// The vertices of the terrain as the picture needs them.
struct Vertices {
    light: Vec<i64>,
    sea: Vec<i64>,
    river: Vec<i64>,
}

impl Vertices {
    fn of(terrain: &TerrainLayer, rivers_at: &[bool]) -> Vertices {
        let (rows, cols) = (terrain.rows, terrain.cols);
        let height = |row: usize, col: usize| terrain.heights[row * cols + col];
        let level = LIGHT[1] / LIGHT.iter().map(|part| part * part).sum::<f64>().sqrt();
        let flat = AMBIENT + (1.0 - AMBIENT) * level;
        let mut all = Vertices {
            light: Vec::with_capacity(rows * cols),
            sea: Vec::with_capacity(rows * cols),
            river: Vec::with_capacity(rows * cols),
        };
        for row in 0..rows {
            for col in 0..cols {
                let (west, east) = (col.saturating_sub(1), (col + 1).min(cols - 1));
                let (south, north) = (row.saturating_sub(1), (row + 1).min(rows - 1));
                let slope = |up: i64, cells: usize| {
                    up as f64 / (cells as i64 * crate::mesh::CELL).max(1) as f64
                };
                let east_up = slope(height(row, east) - height(row, west), east - west);
                let north_up = slope(height(north, col) - height(south, col), north - south);
                let size = (east_up * east_up + north_up * north_up + 1.0).sqrt()
                    * LIGHT.iter().map(|part| part * part).sum::<f64>().sqrt();
                let toward = (-east_up * LIGHT[0] + LIGHT[1] - north_up * LIGHT[2]) / size;
                let light = (AMBIENT + (1.0 - AMBIENT) * toward.max(0.0)) / flat;
                all.light
                    .push(((light * 256.0).round() as i64).clamp(DARKEST, BRIGHTEST));
                let (mut cells, mut seas, mut rivers) = (0, 0, 0);
                for r in [row.wrapping_sub(1), row] {
                    for c in [col.wrapping_sub(1), col] {
                        if r < rows - 1 && c < cols - 1 {
                            cells += 1;
                            let wet = terrain.wet(r, c).contains(&true);
                            let river = rivers_at.get(r * cols + c) == Some(&true);
                            seas += i64::from(wet && !river);
                            rivers += i64::from(wet && river);
                        }
                    }
                }
                all.sea.push(seas * 256 / cells);
                all.river.push(rivers * 256 / cells);
            }
        }
        all
    }
}

impl Painted {
    /// The ground of `terrain` from the map's picture, `side` by `side` pixels
    /// RGBA with the north row first. `rivers` says which cells are a river's,
    /// each at the vertex it begins at; it may be empty. `None` where the
    /// picture or the terrain does not hold what it says, or the side is no
    /// power of two.
    pub fn new(
        side: usize,
        rgba: &[u8],
        terrain: &TerrainLayer,
        rivers: &[bool],
    ) -> Option<Painted> {
        let (rows, cols) = (terrain.rows, terrain.cols);
        let whole = rows >= 2
            && cols >= 2
            && terrain.heights.len() == rows * cols
            && terrain.water.len() == rows * cols
            && side.is_power_of_two()
            && rgba.len() == side * side * 4;
        if !whole {
            return None;
        }
        let vertices = Vertices::of(terrain, rivers);
        let out = (rows.max(cols) * 4)
            .next_power_of_two()
            .clamp(LEAST_SIDE.min(side), MOST_SIDE.max(side));
        // A pixel's place among `count` steps, in 256ths, from its middle.
        let place =
            |at: usize, count: usize| ((2 * at as i64 + 1) * count as i64 * 256) / (2 * out as i64);
        let columns: Vec<(usize, i64, [usize; 2], i64)> = (0..out)
            .map(|x| {
                let cell = place(x, cols - 1);
                let source = (place(x, side) - 128).clamp(0, (side as i64 - 1) * 256);
                let first = (source >> 8) as usize;
                let next = (first + 1).min(side - 1);
                (
                    (cell >> 8) as usize,
                    cell & 255,
                    [first, next],
                    source & 255,
                )
            })
            .collect();
        let row_of = |y: usize, line: &mut [[u8; 4]]| {
            let cell = place(y, rows - 1);
            let (row, v) = ((cell >> 8) as usize, cell & 255);
            let source = (place(out - 1 - y, side) - 128).clamp(0, (side as i64 - 1) * 256);
            let top = (source >> 8) as usize;
            let (tops, down) = ([top, (top + 1).min(side - 1)], source & 255);
            for (pixel, &(col, u, lefts, right)) in line.iter_mut().zip(&columns) {
                let of = |values: &[i64]| {
                    let at = row * cols + col;
                    let corners = [
                        values[at],
                        values[at + 1],
                        values[at + cols],
                        values[at + cols + 1],
                    ];
                    between(corners, u, v)
                };
                let light = of(&vertices.light);
                let share =
                    |wet: i64| ((wet - SHORE[0]) * 256 / (SHORE[1] - SHORE[0])).clamp(0, 256);
                let (sea, river) = (of(&vertices.sea), of(&vertices.river));
                let water = share(sea + river);
                let tint = if river > sea { RIVER } else { SEA };
                // The fourth value says whether it is mostly water.
                *pixel = [0, 0, 0, if water > 128 { WET } else { 255 }];
                for channel in 0..3 {
                    let texel = |y: usize, x: usize| {
                        i64::from(rgba[(tops[y] * side + lefts[x]) * 4 + channel])
                    };
                    let corners = [texel(0, 0), texel(0, 1), texel(1, 0), texel(1, 1)];
                    let paint = between(corners, right, down);
                    let land = ((paint * STRENGTH / 256 + LIFT) * light) >> 8;
                    let mixed = land * (256 - water) + i64::from(tint[channel]) * water;
                    pixel[channel] = (mixed >> 8).clamp(0, 255) as u8;
                }
            }
        };
        let mut pixels = vec![[0; 4]; out * out];
        // Each row stands alone, so the parts can be made at once.
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        let part = out.div_ceil(workers.min(16));
        std::thread::scope(|scope| {
            for (index, lines) in pixels.chunks_mut(part * out).enumerate() {
                let row_of = &row_of;
                scope.spawn(move || {
                    for (offset, line) in lines.chunks_mut(out).enumerate() {
                        row_of(index * part + offset, line);
                    }
                });
            }
        });
        let mut levels = vec![Level { side: out, pixels }];
        while levels[levels.len() - 1].side > 64 {
            let larger = &levels[levels.len() - 1];
            levels.push(half(larger));
        }
        Some(Painted { levels, rows, cols })
    }

    /// Whether a place, in world units, is drawn as water.
    pub fn wet_at(&self, at: WorldPoint) -> bool {
        let level = &self.levels[0];
        let pixel = |value: f64, count: usize| {
            let whole = (count - 1) as f64 * CELL_UNITS as f64;
            let at = value / whole * level.side as f64;
            at.clamp(0.0, level.side as f64 - 1.0) as usize
        };
        level.pixels[pixel(at[1], self.rows) * level.side + pixel(at[0], self.cols)][3] == WET
    }

    /// Whether this is the ground of a terrain of that size.
    pub(crate) fn fits(&self, terrain: &TerrainLayer) -> bool {
        (self.rows, self.cols) == (terrain.rows, terrain.cols)
    }

    /// The size to draw from where a cell is so many pixels wide: the smallest
    /// with a pixel for each of the screen's.
    pub(crate) fn sheet(&self, px_per_cell: i64) -> Sheet<'_> {
        let cells = (self.rows.max(self.cols) - 1) as i64;
        let level = (self.levels.iter().rev())
            .find(|level| level.side as i64 >= cells * px_per_cell)
            .unwrap_or(&self.levels[0]);
        Sheet {
            level,
            rows: self.rows as i64 - 1,
            cols: self.cols as i64 - 1,
        }
    }
}

fn half(larger: &Level) -> Level {
    let side = larger.side / 2;
    let at = |x: usize, y: usize| larger.pixels[y * larger.side + x];
    let pixels = (0..side * side)
        .map(|index| {
            let (x, y) = (index % side * 2, index / side * 2);
            let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            std::array::from_fn(|channel| {
                (four.iter().map(|p| u32::from(p[channel])).sum::<u32>() / 4) as u8
            })
        })
        .collect();
    Level { side, pixels }
}

/// The parts of a pixel a place on a sheet is given in.
pub(crate) const PARTS: i64 = 256;

/// One size of the ground, to draw from.
pub(crate) struct Sheet<'a> {
    level: &'a Level,
    rows: i64,
    cols: i64,
}

impl Sheet<'_> {
    /// Where a terrain vertex lies on the sheet, in [`PARTS`] of a pixel from
    /// the middle of the first one.
    pub fn place(&self, row: usize, col: usize) -> [i64; 2] {
        let side = self.level.side as i64 * PARTS;
        [
            col as i64 * side / self.cols - PARTS / 2,
            row as i64 * side / self.rows - PARTS / 2,
        ]
    }

    /// The colour at a place, mixed from the four pixels about it.
    #[inline]
    pub fn colour(&self, u: i64, v: i64) -> [u8; 4] {
        let side = self.level.side;
        let most = (side as i64 - 1) * PARTS - 1;
        let (u, v) = (u.clamp(0, most) as usize, v.clamp(0, most) as usize);
        let at = (v >> 8) * side + (u >> 8);
        let (right, down) = ((u & 255) as u64, (v & 255) as u64);
        let pixels = &self.level.pixels;
        let (low, high) = (&pixels[at..at + 2], &pixels[at + side..at + side + 2]);
        let four = [
            (low[0], (256 - right) * (256 - down)),
            (low[1], right * (256 - down)),
            (high[0], (256 - right) * down),
            (high[1], right * down),
        ];
        // Red and blue in the two halves of one word, green in another.
        let (mut ends, mut middle) = (0, 0);
        for ([red, green, blue, _], share) in four {
            ends += (u64::from(red) | u64::from(blue) << 32) * share;
            middle += u64::from(green) * share;
        }
        [
            (ends >> 16) as u8,
            (middle >> 16) as u8,
            (ends >> 48) as u8,
            255,
        ]
    }
}
