//! The scene as corners for the card: each in its place in the world.

use client_core::scene::{Model, TerrainLayer, CELL_UNITS, FIXED_PER_UNIT, TEXTURE_FIXED_PER_UNIT};
use raster3d::{Rgb, Solid, Strip, EDGE, SKIRT_DEPTH};

use crate::Part;

/// A corner has its place, its normal, its place on the texture and its paint:
/// a colour and, in the last byte, the flags of the shader.
pub const CORNER_BYTES: u64 = 36;

pub const WHITE: u32 = 0x00ff_ffff;
/// The light is in the colour already.
pub const BAKED: u32 = 1 << 24;
/// Every second pixel is left out.
pub const SIEVE: u32 = 2 << 24;

pub type Place = [f32; 3];

/// Corners in the bytes the card reads.
#[derive(Debug, Clone, Default)]
pub struct Corners {
    pub bytes: Vec<u8>,
}

impl Corners {
    pub fn push(&mut self, place: Place, normal: Place, uv: [f32; 2], paint: u32) {
        for value in place.into_iter().chain(normal).chain(uv) {
            self.bytes.extend_from_slice(&value.to_le_bytes());
        }
        self.bytes.extend_from_slice(&paint.to_le_bytes());
    }

    pub fn count(&self) -> u32 {
        (self.bytes.len() as u64 / CORNER_BYTES) as u32
    }
}

fn unit(value: i64) -> f32 {
    (value as f64 / FIXED_PER_UNIT as f64) as f32
}

fn normal([a, b, c]: [Place; 3]) -> Place {
    let u: Place = std::array::from_fn(|axis| b[axis] - a[axis]);
    let v: Place = std::array::from_fn(|axis| c[axis] - a[axis]);
    // The builder's winding is seen from the other side.
    let way = [
        u[2] * v[1] - u[1] * v[2],
        u[0] * v[2] - u[2] * v[0],
        u[1] * v[0] - u[0] * v[1],
    ];
    let long = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
    way.map(|part| part / long.max(1e-6))
}

/// The corners of a model whose own are at these places.
fn model(out: &mut Corners, model: &Model, paint: u32, at: impl Fn(usize) -> Place) {
    let part = |value: i64| (value as f64 / TEXTURE_FIXED_PER_UNIT as f64) as f32;
    for (face, uv) in model.faces.iter().zip(&model.uv) {
        let places = face.map(|corner| at(corner as usize));
        let normal = normal(places);
        for side in 0..3 {
            out.push(places[side], normal, uv[side].map(part), paint);
        }
    }
}

/// A model about its own origin, which stands upright and faces the north.
pub fn shape(of: &Model) -> Corners {
    let mut out = Corners::default();
    // A model has its height last.
    model(&mut out, of, WHITE, |corner| {
        let [across, along, up] = of.positions[corner];
        [across, up, along].map(unit)
    });
    out
}

/// Faces of one colour, in their place in the world.
pub fn faces(solids: &[Solid]) -> Corners {
    let mut plain = Corners::default();
    for solid in solids {
        let places = solid.corners.map(|corner| corner.map(unit));
        let [red, green, blue] = solid.colour.map(u32::from);
        let sieve = if solid.sieve { SIEVE } else { 0 };
        let paint = red | green << 8 | blue << 16 | BAKED | sieve;
        let normal = normal(places);
        for place in places {
            plain.push(place, normal, [0.0; 2], paint);
        }
    }
    plain
}

/// Strips of track, the lower layers first: the paint says which layer it is.
pub fn strips(strips: &[Strip]) -> Corners {
    let mut out = Corners::default();
    let mut sorted: Vec<&Strip> = strips.iter().collect();
    sorted.sort_by_key(|strip| strip.layer);
    for strip in sorted {
        let places = strip.corners.map(|corner| corner.map(unit));
        let normal = normal(places);
        // The layer has two bits, a tint one, and each of its colours seven.
        let tint = strip.tint.map_or(0, |tint| {
            let [red, green, blue] = tint.map(|part| u32::from(part >> 1));
            1 << 2 | red << 3 | green << 10 | blue << 17
        });
        for (place, on) in places.into_iter().zip(strip.on) {
            out.push(place, normal, on, strip.layer as u32 | tint);
        }
    }
    out
}

/// Where a model stands, which way it faces, and in one whether it is seen through and its
/// tint, seven bits a part and one that there is one: the six numbers of one of its feet.
pub const FOOT_BYTES: u64 = 24;

pub fn foot(
    at: [f64; 3],
    along: [f64; 2],
    sieve: bool,
    tint: Option<Rgb>,
) -> [u8; FOOT_BYTES as usize] {
    let long = along[0].hypot(along[1]);
    let [x, z] = match long.is_finite() && long > 0.0 {
        true => along.map(|part| part / long),
        false => [0.0, 1.0],
    };
    let mut bytes = [0; FOOT_BYTES as usize];
    // A number of the card's is exact up to 24 bits.
    let tint = tint.map_or(0, |tint| {
        let [red, green, blue] = tint.map(|part| u32::from(part >> 1));
        1 << 1 | red << 2 | green << 9 | blue << 16
    });
    let how = f64::from(tint | u32::from(sieve));
    let numbers = [at[0], at[1], at[2], x, z, how];
    for (to, number) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(numbers) {
        *to = (number as f32).to_le_bytes();
    }
    bytes
}

/// The same of a part that moves, and how it is turned and has gone.
pub const PART_BYTES: u64 = FOOT_BYTES + 36;

pub fn part(of: &Part) -> Vec<u8> {
    // The world has the height second.
    let three = |[across, along, up]: [f32; 3]| [across, up, along];
    let numbers = [of.hub, of.turn, of.shift].map(three).concat();
    let mut bytes = foot(of.thing.at, of.thing.along, of.thing.sieve, of.thing.tint).to_vec();
    bytes.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
    bytes
}

/// How long and how deep the cut earth's picture hangs, in world units (by eye), and how
/// far down it the water ends, which only the sea has.
const EARTH: [f32; 2] = [400.0, 400.0];
const EARTH_DRY: f32 = 0.075;
/// Not quite its lower edge, where the picture would begin again.
const EARTH_END: f32 = 0.985;

fn height(terrain: &TerrainLayer, row: usize, col: usize) -> f32 {
    unit(terrain.heights[row * terrain.cols + col])
}

/// A corner of the ground.
pub fn corner(out: &mut Corners, terrain: &TerrainLayer, row: usize, col: usize) {
    let (rows, cols) = (terrain.rows, terrain.cols);
    let cell = CELL_UNITS as f32;
    let place = [
        col as f32 * cell,
        height(terrain, row, col),
        row as f32 * cell,
    ];
    let (west, east) = (col.saturating_sub(1), (col + 1).min(cols - 1));
    let (south, north) = (row.saturating_sub(1), (row + 1).min(rows - 1));
    let slope = |up: f32, cells: usize| up / (cells as f32 * cell);
    let east_up = slope(
        height(terrain, row, east) - height(terrain, row, west),
        east - west,
    );
    let north_up = slope(
        height(terrain, north, col) - height(terrain, south, col),
        north - south,
    );
    // The picture has the north row first.
    let uv = [
        col as f32 / (cols - 1) as f32,
        1.0 - row as f32 / (rows - 1) as f32,
    ];
    out.push(place, [-east_up, 1.0, -north_up], uv, WHITE);
}

/// The ground of a terrain, a corner for each of its own, and the walls of the
/// map's edge; the places in it by threes. The walls have a colour of their own, or
/// with a picture of `earth` none.
pub fn ground(terrain: &TerrainLayer, earth: bool) -> (Corners, Vec<u32>, Corners) {
    let (rows, cols) = (terrain.rows, terrain.cols);
    let cell = CELL_UNITS as f32;
    let place = |row: usize, col: usize| {
        [
            col as f32 * cell,
            height(terrain, row, col),
            row as f32 * cell,
        ]
    };
    let mut land = Corners::default();
    let mut threes = Vec::with_capacity((rows - 1) * (cols - 1) * 6);
    for row in 0..rows {
        for col in 0..cols {
            corner(&mut land, terrain, row, col);
            if row + 1 < rows && col + 1 < cols {
                let a = (row * cols + col) as u32;
                let (b, d) = (a + 1, a + cols as u32);
                threes.extend([a, b, d + 1, a, d + 1, d]);
            }
        }
    }
    let lowest = terrain.heights.iter().copied().min().unwrap_or(0);
    let base = unit(lowest) - SKIRT_DEPTH as f32;
    let mut walls = Corners::default();
    let [red, green, blue] = EDGE.map(u32::from);
    let paint = match earth {
        true => WHITE | BAKED,
        false => red | green << 8 | blue << 16 | BAKED,
    };
    // Each is seen from outside the map: from one corner of a cell at the edge to the next.
    let mut wall = |p: Place, q: Place, cell: (usize, usize)| {
        let under = |from: Place| {
            let low = if earth { from[1] - EARTH[1] } else { base };
            [from[0], low, from[2]]
        };
        let wet = terrain.wet(cell.0, cell.1).contains(&true);
        let top = if wet { 0.0 } else { EARTH_DRY };
        // One of the two is the same all along a wall.
        let uv = |at: Place, v| [(at[0] + at[2]) / EARTH[0], v];
        let four = [
            (under(p), uv(p, EARTH_END)),
            (under(q), uv(q, EARTH_END)),
            (q, uv(q, top)),
            (p, uv(p, top)),
        ];
        for (place, uv) in [0, 1, 2, 0, 2, 3].map(|at| four[at]) {
            walls.push(place, [0.0, 1.0, 0.0], uv, paint);
        }
    };
    for col in 1..cols {
        wall(place(0, col - 1), place(0, col), (0, col - 1));
        let row = rows - 1;
        wall(place(row, col), place(row, col - 1), (row - 1, col - 1));
    }
    for row in 1..rows {
        wall(place(row, 0), place(row - 1, 0), (row - 1, 0));
        let col = cols - 1;
        wall(place(row - 1, col), place(row, col), (row - 1, col - 1));
    }
    (land, threes, walls)
}

/// How far each cell is sea ([`crate::shore::sea`]) and which are river, two bytes each, a row of cells after
/// another from the south.
pub fn water(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<u8> {
    let (rows, cols) = (terrain.rows, terrain.cols);
    let cells = (0..rows - 1).flat_map(|row| (0..cols - 1).map(move |col| (row, col)));
    cells
        .zip(crate::shore::sea(terrain, rivers))
        .flat_map(|((row, col), sea)| {
            let wet = terrain.wet(row, col).contains(&true);
            let river = rivers.get(row * cols + col) == Some(&true);
            let river = if wet && river { 255 } else { 0 };
            [(sea * 255.0).round() as u8, river]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cut earth hangs all round the map from the ground's edge, and shows its water
    /// where the sea is cut, and there alone.
    #[test]
    fn the_cut_earth_hangs_from_the_edge_and_has_water_at_the_sea() {
        const SIDE: usize = 5;
        let mut terrain = TerrainLayer {
            rows: SIDE,
            cols: SIDE,
            heights: (0..SIDE * SIDE).map(|at| at as i64 * 160).collect(),
            water: vec![false; SIDE * SIDE],
            by_cell: true,
        };
        // One cell of the west side.
        terrain.water[2 * SIDE] = true;
        let (_, _, walls) = ground(&terrain, true);
        assert_eq!(walls.count(), 4 * (SIDE as u32 - 1) * 6);
        let number = |bytes: &[u8]| f32::from_le_bytes(bytes.try_into().unwrap());
        let mut wet = 0;
        for corner in walls.bytes.chunks(CORNER_BYTES as usize) {
            let part = |at: usize| number(&corner[at * 4..at * 4 + 4]);
            let (x, y, z, v) = (part(0), part(1), part(2), part(7));
            let cell = CELL_UNITS as f32;
            let far = (SIDE - 1) as f32 * cell;
            assert!(x == 0.0 || z == 0.0 || x == far || z == far);
            let at = (z / cell) as usize * SIDE + (x / cell) as usize;
            let top = unit(terrain.heights[at]);
            assert!(y == if v == EARTH_END { top - EARTH[1] } else { top });
            if v == 0.0 {
                wet += 1;
                assert!(
                    x == 0.0 && (2.0 * cell..=3.0 * cell).contains(&z),
                    "{x} {z}"
                );
            }
        }
        assert_eq!(wet, 3, "the upper corners of one wall, by threes");
    }
}
