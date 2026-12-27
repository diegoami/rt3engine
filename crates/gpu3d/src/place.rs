//! The scene as corners for the card: each in its place in the world.

use std::collections::HashMap;
use std::rc::Rc;

use client_core::scene::{
    Beside, Item, Model, Scene, TerrainLayer, Texture, CELL_UNITS, FIXED_PER_UNIT,
    TEXTURE_FIXED_PER_UNIT,
};
use raster3d::{Solid, EDGE, SKIRT_DEPTH};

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

/// A tree of one kind, its foot at the origin.
pub fn kind(tree: &Model) -> Corners {
    let mut out = Corners::default();
    // A model has its height last.
    model(&mut out, tree, WHITE, |corner| {
        let [across, along, up] = tree.positions[corner];
        [across, up, along].map(unit)
    });
    out
}

/// Things in the world by the texture they are drawn from; without one, for
/// what is of one colour.
pub type ByTexture = Vec<(Option<Rc<Texture>>, Corners)>;

/// The models of a scene and the faces beside them.
pub fn things(scene: &Scene, solids: &[Solid]) -> ByTexture {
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
    let mut out: ByTexture = Vec::new();
    if plain.count() > 0 {
        out.push((None, plain));
    }
    let mut known: HashMap<*const Texture, usize> = HashMap::new();
    for item in &scene.items {
        let Item::Model {
            beside,
            positions,
            model: shape,
        } = item
        else {
            continue;
        };
        let aside = matches!(beside, Beside::Train { id } if scene.aside.contains(id));
        let at = *known.entry(Rc::as_ptr(&shape.texture)).or_insert_with(|| {
            out.push((Some(Rc::clone(&shape.texture)), Corners::default()));
            out.len() - 1
        });
        let paint = if aside { WHITE | SIEVE } else { WHITE };
        model(&mut out[at].1, shape, paint, |corner| {
            positions[corner].map(unit)
        });
    }
    out
}

/// The ground of a terrain, a corner for each of its own, and the walls of the
/// map's edge; the places in it by threes.
pub fn ground(terrain: &TerrainLayer) -> (Corners, Vec<u32>, Corners) {
    let (rows, cols) = (terrain.rows, terrain.cols);
    let cell = CELL_UNITS as f32;
    let height = |row: usize, col: usize| unit(terrain.heights[row * cols + col]);
    let place = |row: usize, col: usize| [col as f32 * cell, height(row, col), row as f32 * cell];
    let mut land = Corners::default();
    let mut threes = Vec::with_capacity((rows - 1) * (cols - 1) * 6);
    for row in 0..rows {
        for col in 0..cols {
            let (west, east) = (col.saturating_sub(1), (col + 1).min(cols - 1));
            let (south, north) = (row.saturating_sub(1), (row + 1).min(rows - 1));
            let slope = |up: f32, cells: usize| up / (cells as f32 * cell);
            let east_up = slope(height(row, east) - height(row, west), east - west);
            let north_up = slope(height(north, col) - height(south, col), north - south);
            // The picture has the north row first.
            let uv = [
                col as f32 / (cols - 1) as f32,
                1.0 - row as f32 / (rows - 1) as f32,
            ];
            land.push(place(row, col), [-east_up, 1.0, -north_up], uv, WHITE);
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
    // Each is seen from outside the map.
    let mut wall = |p: Place, q: Place| {
        let (under_p, under_q) = ([p[0], base, p[2]], [q[0], base, q[2]]);
        for place in [under_p, under_q, q, under_p, q, p] {
            let paint = red | green << 8 | blue << 16 | BAKED;
            walls.push(place, [0.0, 1.0, 0.0], [0.0; 2], paint);
        }
    };
    for col in 1..cols {
        wall(place(0, col - 1), place(0, col));
        wall(place(rows - 1, col), place(rows - 1, col - 1));
    }
    for row in 1..rows {
        wall(place(row, 0), place(row - 1, 0));
        wall(place(row - 1, cols - 1), place(row, cols - 1));
    }
    (land, threes, walls)
}

/// Which cells are sea and which river, two bytes each, a row of cells after
/// another from the south.
pub fn water(terrain: &TerrainLayer, rivers: &[bool]) -> Vec<u8> {
    let (rows, cols) = (terrain.rows, terrain.cols);
    let cells = (0..rows - 1).flat_map(|row| (0..cols - 1).map(move |col| (row, col)));
    cells
        .flat_map(|(row, col)| {
            let wet = terrain.wet(row, col).contains(&true);
            let river = rivers.get(row * cols + col) == Some(&true);
            [wet && !river, wet && river].map(|is| if is { 255 } else { 0 })
        })
        .collect()
}
