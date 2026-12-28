//! The scene as faces: **declared geometry** (milestone 10 claim C1).
//!
//! Everything here is the 3D view's own model of what the scene holds,
//! not the original's: the terrain is the scene's heights as two triangles
//! a cell on the decoded sampler's diagonal; track is draped on the ground
//! (its rails, its drafts and its far line are [`crate::track`]'s);
//! a footprint or a train is a box. The constants are declared and are
//! recorded in `docs/evidence/raster3d-v1.md`.
//!
//! **Winding.** A face is listed so that it is seen from the side its
//! outward normal points to: for a face over the ground, with the ground on
//! its left as the loop is walked... concretely, a loop over `(x, z)` with
//! a positive twice-signed area is seen from above, and a wall built from
//! an edge of that loop, bottom to bottom to top to top, is seen from
//! outside. [`Camera3::facing`] and the rasteriser's back-face test use
//! the same sign.

use client_core::scene::{
    Beside, FixedPoint, GradeBand, Item, Model, Scene, TerrainLayer, CELL_UNITS, FIXED_PER_UNIT,
    HEIGHT_FIXED_PER_UNIT, PLAYER_TRACK_HALF_WIDTH,
};
use raster2d::palette;
use raster2d::Rgb;

use crate::painted::{Painted, Sheet, EDGE};
use crate::raster::{level, shaded, sunlit, Placed, Solid, Strips, Target, Tints};
use crate::{track, Camera3, Textured};

/// The top of the track — the rails at the close zooms, the strip at the
/// middle one — lies this far above the ground, in world units: a host
/// stands a vehicle's wheels here.
pub const TRACK_LIFT: i64 = 2;
/// The centre line of a player path lies this far above the track.
pub const CENTRE_LINE_LIFT: i64 = 1;
/// Half the width of that line.
pub const CENTRE_LINE_HALF_WIDTH: f64 = 2.0;
/// How high a building's volume stands over the highest ground under it.
pub const BUILDING_HEIGHT: i64 = 30;
/// How high a station's volume stands.
pub const STATION_HEIGHT: i64 = 36;
/// How high a vehicle's body is, and how far above the ground it rides.
pub const VEHICLE_HEIGHT: i64 = 14;
pub const VEHICLE_LIFT: i64 = 1;
/// How far a volume's base goes into the ground under it.
pub const VOLUME_SINK: i64 = 8;
/// How far the map's edge walls reach below the lowest ground.
pub const SKIRT_DEPTH: i64 = 60;
/// A draped ribbon follows the ground at most this far apart.
pub const DRAP_STEP: f64 = 46.0;
/// A block of the terrain mesh is at least this many pixels on a side, up
/// to [`MAX_BLOCK_CELLS`] cells.
pub const BLOCK_PIXELS: i64 = 16;
pub const MAX_BLOCK_CELLS: usize = 8;

/// A world cell in fixed point, and a height unit in fixed point.
pub(crate) const CELL: i64 = CELL_UNITS * FIXED_PER_UNIT;
pub(crate) const H: i64 = HEIGHT_FIXED_PER_UNIT;

const SKIRT: Rgb = [40, 44, 52];
const CENTRE_LINE: Rgb = [252, 236, 150];

/// A world point in fixed point, at a height.
type Point = [i64; 3];

/// The terrain height at a fixed-point world point, through the engine's
/// sampler (the decoded diagonal split); 0 off the grid.
pub(crate) fn ground(terrain: &TerrainLayer, x: i64, z: i64) -> i64 {
    let (rows, cols) = (terrain.rows as i64, terrain.cols as i64);
    if rows < 2 || cols < 2 {
        return 0;
    }
    let (col, row) = (x.div_euclid(CELL), z.div_euclid(CELL));
    if row < 0 || col < 0 || row >= rows - 1 || col >= cols - 1 {
        return 0;
    }
    let (u, v) = (x.rem_euclid(CELL), z.rem_euclid(CELL));
    let at = |r: i64, c: i64| terrain.heights[(r * cols + c) as usize];
    let start = at(row, col);
    let (side, end) = if u >= v {
        (at(row, col + 1), at(row + 1, col + 1))
    } else {
        (at(row + 1, col), at(row + 1, col + 1))
    };
    let (big, small) = if u >= v { (u, v) } else { (v, u) };
    (i128::from(start)
        + (i128::from(big) * i128::from(side - start) + i128::from(small) * i128::from(end - side))
            / i128::from(CELL)) as i64
}

/// The outward normal of a face in the builder's winding.
fn outward(a: Point, b: Point, c: Point) -> [i128; 3] {
    let u: [i128; 3] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]].map(i128::from);
    let v: [i128; 3] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]].map(i128::from);
    [
        -(u[1] * v[2] - u[2] * v[1]),
        -(u[2] * v[0] - u[0] * v[2]),
        -(u[0] * v[1] - u[1] * v[0]),
    ]
}

/// Whether the triangle turned to the camera, by its projected corners.
fn turned(a: crate::Vertex, b: crate::Vertex, c: crate::Vertex) -> bool {
    let area = i128::from(b.sx - a.sx) * i128::from(c.sy - a.sy)
        - i128::from(b.sy - a.sy) * i128::from(c.sx - a.sx);
    area < 0
}

/// Draws a lit face, if it is turned to the camera.
fn face(target: &mut Target, camera: &Camera3, corners: [Point; 3], base: Rgb) {
    if target.solids.is_some() {
        let normal = outward(corners[0], corners[1], corners[2]);
        flat(target, camera, corners, shaded(base, normal));
        return;
    }
    let projected = corners.map(|point| camera.project(point));
    if !turned(projected[0], projected[1], projected[2]) {
        return;
    }
    let colour = shaded(base, outward(corners[0], corners[1], corners[2]));
    target.triangle(projected, colour);
}

/// Draws a face of one colour whatever its slope (water, and what is
/// shaded by the ground it lies on).
pub(crate) fn flat(target: &mut Target, camera: &Camera3, corners: [Point; 3], colour: Rgb) {
    let sieve = target.sieve;
    if let Some(solids) = &mut target.solids {
        solids.push(Solid {
            corners,
            colour,
            sieve,
        });
        return;
    }
    let projected = corners.map(|point| camera.project(point));
    if turned(projected[0], projected[1], projected[2]) {
        target.triangle(projected, colour);
    }
}

pub(crate) fn quad(target: &mut Target, camera: &Camera3, corners: [Point; 4], base: Rgb) {
    face(target, camera, [corners[0], corners[1], corners[2]], base);
    face(target, camera, [corners[0], corners[2], corners[3]], base);
}

/// A solid's two colours: its roof and its walls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Colours {
    pub roof: Rgb,
    pub wall: Rgb,
}

impl Colours {
    /// The same colour for the roof and the walls.
    const fn plain(colour: Rgb) -> Colours {
        Colours {
            roof: colour,
            wall: colour,
        }
    }
}

/// A solid with a roof over the loop `top` and walls down to the heights
/// `bottom`, each under its corner of the roof.
pub(crate) fn prism(
    target: &mut Target,
    camera: &Camera3,
    top: [Point; 4],
    bottom: [i64; 4],
    colours: Colours,
) {
    quad(target, camera, top, colours.roof);
    for index in 0..4 {
        let (p, q) = (top[index], top[(index + 1) % 4]);
        let base_p = [p[0], bottom[index], p[2]];
        let base_q = [q[0], bottom[(index + 1) % 4], q[2]];
        quad(target, camera, [base_p, base_q, q, p], colours.wall);
    }
}

/// Turns the loop `corners`, with their `heights`, so that a face over it
/// is seen from above. `false` when the loop lies on a line.
fn upward(corners: &mut [FixedPoint; 4], heights: &mut [i64; 4]) -> bool {
    let mut area = 0i128;
    for index in 0..4 {
        let (p, q) = (corners[index], corners[(index + 1) % 4]);
        area += i128::from(p[0]) * i128::from(q[1]) - i128::from(q[0]) * i128::from(p[1]);
    }
    if area == 0 {
        return false;
    }
    if area < 0 {
        corners.reverse();
        heights.reverse();
    }
    true
}

fn distance(a: FixedPoint, b: FixedPoint) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    ((dx * dx + dz * dz) as f64).sqrt()
}

fn fixed(x: f64, z: f64) -> FixedPoint {
    [
        (x * FIXED_PER_UNIT as f64).round() as i64,
        (z * FIXED_PER_UNIT as f64).round() as i64,
    ]
}

/// Draws the quad as a ribbon lying on the ground `lift` units above it,
/// following the ground along its long sides at most [`DRAP_STEP`] apart.
/// The quad's corners are `c0 → c1` along one side and `c3 → c2` along the
/// other, both the same way, as the scene's bands are.
fn draped(
    target: &mut Target,
    camera: &Camera3,
    terrain: &TerrainLayer,
    band: [FixedPoint; 4],
    lift: i64,
    colour: Rgb,
) {
    let mut corners = band;
    let mut heights = [0; 4];
    if !upward(&mut corners, &mut heights) {
        return;
    }
    let longest = distance(corners[0], corners[1]).max(distance(corners[3], corners[2]));
    let steps = ((longest / FIXED_PER_UNIT as f64) / DRAP_STEP)
        .ceil()
        .max(1.0) as usize;
    let between = |from: FixedPoint, to: FixedPoint, part: f64| {
        fixed(
            from[0] as f64 / FIXED_PER_UNIT as f64
                + (to[0] - from[0]) as f64 / FIXED_PER_UNIT as f64 * part,
            from[1] as f64 / FIXED_PER_UNIT as f64
                + (to[1] - from[1]) as f64 / FIXED_PER_UNIT as f64 * part,
        )
    };
    for step in 0..steps {
        let (start, end) = (step as f64 / steps as f64, (step + 1) as f64 / steps as f64);
        let (left_start, left_end) = (
            if step == 0 {
                corners[0]
            } else {
                between(corners[0], corners[1], start)
            },
            if step + 1 == steps {
                corners[1]
            } else {
                between(corners[0], corners[1], end)
            },
        );
        let (right_start, right_end) = (
            if step == 0 {
                corners[3]
            } else {
                between(corners[3], corners[2], start)
            },
            if step + 1 == steps {
                corners[2]
            } else {
                between(corners[3], corners[2], end)
            },
        );
        let lifted = [left_start, left_end, right_end, right_start].map(|point| {
            [
                point[0],
                ground(terrain, point[0], point[1]) + lift * H,
                point[1],
            ]
        });
        quad(target, camera, lifted, colour);
    }
}

/// The band around the segment `a → b` of half width `half`, in the
/// scene's corner order; `None` for a zero-length segment.
fn band(a: FixedPoint, b: FixedPoint, half: f64) -> Option<[FixedPoint; 4]> {
    let (ax, az) = (
        a[0] as f64 / FIXED_PER_UNIT as f64,
        a[1] as f64 / FIXED_PER_UNIT as f64,
    );
    let (bx, bz) = (
        b[0] as f64 / FIXED_PER_UNIT as f64,
        b[1] as f64 / FIXED_PER_UNIT as f64,
    );
    let length = ((bx - ax) * (bx - ax) + (bz - az) * (bz - az)).sqrt();
    if length == 0.0 || !length.is_finite() {
        return None;
    }
    let (along_x, along_z) = ((bx - ax) / length, (bz - az) / length);
    let (side_x, side_z) = (-along_z * half, along_x * half);
    Some([
        fixed(ax + side_x, az + side_z),
        fixed(bx + side_x, bz + side_z),
        fixed(bx - side_x, bz - side_z),
        fixed(ax - side_x, az - side_z),
    ])
}

/// Draws a box over the ground quad: its base at the height `bottoms` gives for
/// each corner, its roof `height` units above that.
fn volume(
    target: &mut Target,
    camera: &Camera3,
    over: [FixedPoint; 4],
    bottoms: [i64; 4],
    height: i64,
    colours: Colours,
) {
    let (mut corners, mut bottoms) = (over, bottoms);
    if !upward(&mut corners, &mut bottoms) {
        return;
    }
    let top = std::array::from_fn(|index| {
        let [x, z] = corners[index];
        [x, bottoms[index] + height * H, z]
    });
    prism(target, camera, top, bottoms, colours);
}

pub(crate) fn grade_colour(grade: GradeBand) -> Rgb {
    match grade {
        GradeBand::Green => palette::GRADE_GREEN,
        GradeBand::Yellow => palette::GRADE_YELLOW,
        GradeBand::Red => palette::GRADE_RED,
    }
}

/// The terrain mesh's block size in cells: one cell from the Game zoom in,
/// larger blocks at the far zooms, so a block is at least [`BLOCK_PIXELS`]
/// pixels on a side wherever that is reached within [`MAX_BLOCK_CELLS`].
pub(crate) fn block_step(camera: &Camera3) -> usize {
    if camera.reach().is_some() {
        // The card draws every cell.
        return 1;
    }
    let mut step = 1;
    while step < MAX_BLOCK_CELLS && (camera.px_per_cell() * step as i64) < BLOCK_PIXELS {
        step *= 2;
    }
    step
}

/// The grid lines of a terrain side `count` vertices long, every `step`,
/// always ending with the last one.
fn lines(count: usize, step: usize) -> Vec<usize> {
    let mut lines: Vec<usize> = (0..count).step_by(step).collect();
    if lines.last() != Some(&(count - 1)) {
        lines.push(count - 1);
    }
    lines
}

/// The ground rectangle the frame can show: the least and greatest `x` and
/// `z` over its corners' rays at the lowest and the highest terrain
/// heights. A block outside it cannot draw a pixel.
pub(crate) fn visible(terrain: &TerrainLayer, camera: &Camera3) -> (f64, f64, f64, f64) {
    if let Some(reach) = camera.reach() {
        let [x, z] = camera.centre.map(|at| at as f64 / FIXED_PER_UNIT as f64);
        return (x - reach, x + reach, z - reach, z + reach);
    }
    let highest = (terrain.heights.iter().copied().max().unwrap_or(0).max(0)) as f64 / H as f64;
    let (width, height) = (f64::from(camera.width()), f64::from(camera.height()));
    let mut bounds = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for (px, py) in [(0.0, 0.0), (width, 0.0), (0.0, height), (width, height)] {
        for height_above in [0.0, highest] {
            let [gx, gz] = camera.ground(px, py, height_above);
            bounds.0 = bounds.0.min(gx);
            bounds.1 = bounds.1.max(gx);
            bounds.2 = bounds.2.min(gz);
            bounds.3 = bounds.3.max(gz);
        }
    }
    bounds
}

/// A wall of the map's edge from `p` to `q` along the border, from the
/// ground down to `base`. The border is walked as the loop over the whole
/// map is, so the wall is seen from outside the map.
fn skirt_wall(target: &mut Target, camera: &Camera3, [p, q]: [Point; 2], base: i64, colour: Rgb) {
    quad(
        target,
        camera,
        [[p[0], base, p[2]], [q[0], base, q[2]], q, p],
        colour,
    );
}

fn draw_terrain(
    target: &mut Target,
    camera: &Camera3,
    terrain: &TerrainLayer,
    ground: Option<&Painted>,
    tints: &[Rgb],
) {
    let (rows, cols) = (terrain.rows, terrain.cols);
    if rows < 2
        || cols < 2
        || terrain.heights.len() != rows * cols
        || terrain.water.len() != rows * cols
    {
        return;
    }
    let step = block_step(camera);
    let sheet = ground.map(|ground| ground.sheet(camera.px_per_cell()));
    let row_lines = lines(rows, step);
    let col_lines = lines(cols, step);
    let (x_low, x_high, z_low, z_high) = visible(terrain, camera);
    let slack = CELL as f64 * (step as f64 + 1.0);
    let (x_low, x_high, z_low, z_high) =
        (x_low - slack, x_high + slack, z_low - slack, z_high + slack);
    let point = |col: usize, row: usize| {
        let index = row * cols + col;
        [col as i64 * CELL, terrain.heights[index], row as i64 * CELL]
    };
    // The corners of a line of blocks as they are seen, each found once.
    let on_line = |row: usize, sheet: &Sheet| -> Vec<Option<Textured>> {
        let seen = |&col: &usize| {
            let across = col as f64 * CELL_UNITS as f64;
            let reach = step as f64 * CELL_UNITS as f64;
            (x_low - reach..=x_high + reach).contains(&across).then(|| {
                let [u, v] = sheet.place(row, col);
                let vertex = camera.project(point(col, row));
                Textured { vertex, u, v }
            })
        };
        col_lines.iter().map(seen).collect()
    };
    let mut lower: Option<(usize, Vec<Option<Textured>>)> = None;
    for r in 0..row_lines.len() - 1 {
        let (r0, r1) = (row_lines[r], row_lines[r + 1]);
        if (r0 as f64 * CELL_UNITS as f64) > z_high || (r1 as f64 * CELL_UNITS as f64) < z_low {
            continue;
        }
        if let Some(sheet) = &sheet {
            let south = match lower.take() {
                Some((row, line)) if row == r0 => line,
                _ => on_line(r0, sheet),
            };
            let north = on_line(r1, sheet);
            for (south, north) in south.windows(2).zip(north.windows(2)) {
                let ([Some(a), Some(b)], [Some(d), Some(e)]) = (south, north) else {
                    continue;
                };
                target.painted([*a, *b, *e]);
                target.painted([*a, *e, *d]);
            }
            lower = Some((r1, north));
            continue;
        }
        for c in 0..col_lines.len() - 1 {
            let (c0, c1) = (col_lines[c], col_lines[c + 1]);
            if (c0 as f64 * CELL_UNITS as f64) > x_high || (c1 as f64 * CELL_UNITS as f64) < x_low {
                continue;
            }
            let (a, b, e, d) = (point(c0, r0), point(c1, r0), point(c1, r1), point(c0, r1));
            // The sampler's two triangles: (r, c)–(r, c+1)–(r+1, c+1) and
            // (r, c)–(r+1, c+1)–(r+1, c), water as the 2D view draws them.
            let wet = terrain.wet_over([r0, r1], [c0, c1]);
            // Of a block the colour of the cell in its middle, as its water.
            let cell = (r0 + r1 - 1) / 2 * cols + (c0 + c1 - 1) / 2;
            let land = tints.get(cell).copied().unwrap_or(palette::LAND);
            if wet[0] {
                flat(target, camera, [a, b, e], palette::WATER);
            } else {
                face(target, camera, [a, b, e], land);
            }
            if wet[1] {
                flat(target, camera, [a, e, d], palette::WATER);
            } else {
                face(target, camera, [a, e, d], land);
            }
        }
    }
    // The map's edge walls, on the same lines.
    let edge = if ground.is_some() { EDGE } else { SKIRT };
    let lowest = terrain.heights.iter().copied().min().unwrap_or(0) - SKIRT_DEPTH * H;
    let height_at = |col: usize, row: usize| terrain.heights[row * cols + col];
    if z_low <= 0.0 {
        for c in 0..col_lines.len() - 1 {
            let (c0, c1) = (col_lines[c], col_lines[c + 1]);
            skirt_wall(
                target,
                camera,
                [
                    [c0 as i64 * CELL, height_at(c0, 0), 0],
                    [c1 as i64 * CELL, height_at(c1, 0), 0],
                ],
                lowest,
                edge,
            );
        }
    }
    let east = (cols - 1) as i64 * CELL;
    if x_high >= east as f64 {
        for r in 0..row_lines.len() - 1 {
            let (r0, r1) = (row_lines[r], row_lines[r + 1]);
            skirt_wall(
                target,
                camera,
                [
                    [east, height_at(cols - 1, r0), r0 as i64 * CELL],
                    [east, height_at(cols - 1, r1), r1 as i64 * CELL],
                ],
                lowest,
                edge,
            );
        }
    }
    let north = (rows - 1) as i64 * CELL;
    if z_high >= north as f64 {
        for c in 0..col_lines.len() - 1 {
            let (c0, c1) = (col_lines[c], col_lines[c + 1]);
            skirt_wall(
                target,
                camera,
                [
                    [c1 as i64 * CELL, height_at(c1, rows - 1), north],
                    [c0 as i64 * CELL, height_at(c0, rows - 1), north],
                ],
                lowest,
                edge,
            );
        }
    }
    if x_low <= 0.0 {
        for r in 0..row_lines.len() - 1 {
            let (r0, r1) = (row_lines[r], row_lines[r + 1]);
            skirt_wall(
                target,
                camera,
                [
                    [0, height_at(0, r1), r1 as i64 * CELL],
                    [0, height_at(0, r0), r0 as i64 * CELL],
                ],
                lowest,
                edge,
            );
        }
    }
}

fn draw_items<'a>(
    target: &mut Target<'a>,
    camera: &Camera3,
    terrain: &TerrainLayer,
    scene: &'a Scene,
) {
    // What a placed model stands beside is not drawn as declared geometry.
    let beside: Vec<Beside> = scene
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Model { beside, .. } => Some(*beside),
            _ => None,
        })
        .collect();
    // At the middle zoom built track is a strip of its own width.
    let strips = !track::draws_built(camera);
    for item in &scene.items {
        target.sieve = match item {
            Item::Train { id, .. }
            | Item::Model {
                beside: Beside::Train { id },
                ..
            } => scene.aside.contains(id),
            _ => false,
        };
        match item {
            Item::SavedPiece { quad, .. } if strips => {
                draped(
                    target,
                    camera,
                    terrain,
                    *quad,
                    TRACK_LIFT,
                    palette::SAVED_TRACK,
                );
            }
            Item::PlayerTrack {
                centre,
                grades,
                draft: false,
                raised,
                double,
                ..
            } if strips && !(raised.is_empty() && double.is_empty()) => {
                // What is off the ground is drawn with the track.
                for (index, from, to) in track::on_ground(centre, raised, double) {
                    // The grades leave a leg of no length out.
                    let kept = centre[..=index].windows(2).filter(|leg| leg[0] != leg[1]);
                    let colour = grades
                        .get(kept.count())
                        .map_or(palette::PLAYER_TRACK, |grade| grade_colour(*grade));
                    for (half, lift, colour) in [
                        (PLAYER_TRACK_HALF_WIDTH, TRACK_LIFT, colour),
                        (
                            CENTRE_LINE_HALF_WIDTH,
                            TRACK_LIFT + CENTRE_LINE_LIFT,
                            CENTRE_LINE,
                        ),
                    ] {
                        if let Some(strip) = band(from, to, half) {
                            draped(target, camera, terrain, strip, lift, colour);
                        }
                    }
                }
            }
            Item::PlayerTrack {
                centre,
                band: bands,
                grades,
                draft: false,
                ..
            } if strips => {
                for (index, quad) in bands.iter().enumerate() {
                    let colour = grades
                        .get(index)
                        .map(|grade| grade_colour(*grade))
                        .unwrap_or(palette::PLAYER_TRACK);
                    draped(target, camera, terrain, *quad, TRACK_LIFT, colour);
                }
                for pair in centre.windows(2) {
                    if let Some(line) = band(pair[0], pair[1], CENTRE_LINE_HALF_WIDTH) {
                        draped(
                            target,
                            camera,
                            terrain,
                            line,
                            TRACK_LIFT + CENTRE_LINE_LIFT,
                            CENTRE_LINE,
                        );
                    }
                }
            }
            Item::Footprint {
                slot,
                kind,
                corners,
                ..
            } => {
                if beside.contains(&Beside::Footprint { slot: *slot }) {
                    continue;
                }
                let mut corners = *corners;
                let mut heights = [0; 4];
                if !upward(&mut corners, &mut heights) {
                    continue;
                }
                let grounds = corners.map(|point| ground(terrain, point[0], point[1]));
                let tall = match kind {
                    client_core::scene::BuildingKind::Station => STATION_HEIGHT,
                    client_core::scene::BuildingKind::Building => BUILDING_HEIGHT,
                } * H;
                let base = grounds.iter().copied().min().unwrap_or(0) - VOLUME_SINK * H;
                let roof_height = grounds.iter().copied().max().unwrap_or(0) + tall;
                let roof = corners.map(|point| [point[0], roof_height, point[1]]);
                let colours = match kind {
                    client_core::scene::BuildingKind::Station => Colours {
                        roof: palette::STATION_MARKER,
                        wall: palette::FOOTPRINT,
                    },
                    client_core::scene::BuildingKind::Building => Colours {
                        roof: palette::FOOTPRINT_HATCH,
                        wall: palette::FOOTPRINT,
                    },
                };
                prism(target, camera, roof, [base; 4], colours);
            }
            Item::Train {
                id,
                vehicles,
                raised,
                ..
            } => {
                if beside.contains(&Beside::Train { id: *id }) {
                    continue;
                }
                for (index, quads) in vehicles.iter().enumerate() {
                    // The locomotive is the first vehicle of a train.
                    let colours = if index == 0 {
                        Colours::plain(palette::LOCOMOTIVE)
                    } else {
                        Colours::plain(palette::CAR)
                    };
                    for (part, quad) in quads.iter().enumerate() {
                        let track = raised.get(index).and_then(|quads| quads.get(part));
                        // The quad runs from its back to its front and back.
                        let on = match track.copied().flatten() {
                            Some([back, front]) => [back, front, front, back],
                            None => quad.map(|point| ground(terrain, point[0], point[1])),
                        };
                        volume(
                            target,
                            camera,
                            *quad,
                            on.map(|height| height + VEHICLE_LIFT * H),
                            VEHICLE_HEIGHT,
                            colours,
                        );
                    }
                }
            }
            Item::Model {
                model, positions, ..
            } => draw_model(target, model, positions),
            // Drawn with the track.
            Item::SavedPiece { .. } | Item::PlayerTrack { .. } => {}
        }
    }
    target.sieve = false;
}

/// Draws a placed model: each of its faces as seen from the side its
/// winding turns to, shaded by its own slope and textured from the model's
/// texture.
fn draw_model<'a>(target: &mut Target<'a>, model: &'a Model, positions: &'a [[i64; 3]]) {
    target.model(Placed {
        positions,
        faces: &model.faces,
        uv: &model.uv,
        texture: &model.texture,
        light: if target.sun {
            |[a, b, c]| sunlit(outward(a, b, c))
        } else {
            |[a, b, c]| level(outward(a, b, c))
        },
    });
}

/// Draws the scene: the terrain and its edge walls, then the items in the
/// scene's order, each a solid against the depth buffer. A scene without a
/// terrain has its items on height zero. With a painted ground of the
/// terrain's size the terrain is drawn from it.
pub(crate) fn draw<'a>(
    target: &mut Target<'a>,
    scene: &'a Scene,
    camera: &Camera3,
    ground: Option<&Painted>,
) {
    let none = no_terrain();
    let terrain = scene.terrain.as_ref().unwrap_or(&none);
    draw_terrain(target, camera, terrain, ground, &scene.tints);
    track::draw(target, camera, terrain, block_step(camera), scene, None);
    draw_items(target, camera, terrain, scene);
}

/// What of a scene is wanted as faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Laid {
    /// The track, with its drafts and the bridges no model stands for.
    Track,
    /// The footprints and the trains.
    Boxes,
}

/// The track, or the footprints and the trains, of a scene as faces in the world:
/// all that is no model and not the ground, as `camera`, which has a lens, has
/// it laid out: by its zoom, and by where it looks, but not by its turn. With `strips` the
/// track is laid with the original's sheet, and tinted if that has tints.
pub(crate) fn solids(
    scene: &Scene,
    what: Laid,
    terrain: Option<&TerrainLayer>,
    camera: &Camera3,
    strips: Option<Option<Tints>>,
) -> (Vec<Solid>, Strips) {
    let none = no_terrain();
    let terrain = terrain.unwrap_or(&none);
    let mut target = Target::new(camera.width(), camera.height(), true);
    target.solids = Some(Vec::new());
    target.strips = strips.map(|_| Strips::default());
    let tints = strips.flatten();
    match what {
        // Through a lens no track is a strip, which `draw_items` has.
        Laid::Track => {
            let step = block_step(camera);
            track::draw(&mut target, camera, terrain, step, scene, tints);
        }
        Laid::Boxes => draw_items(&mut target, camera, terrain, scene),
    }
    (
        target.solids.unwrap_or_default(),
        target.strips.unwrap_or_default(),
    )
}

fn no_terrain() -> TerrainLayer {
    TerrainLayer {
        rows: 0,
        cols: 0,
        heights: Vec::new(),
        water: Vec::new(),
        by_cell: false,
    }
}

/// Draws a scene's items alone, over ground and track drawn before.
pub(crate) fn draw_over<'a>(
    target: &mut Target<'a>,
    terrain: Option<&TerrainLayer>,
    scene: &'a Scene,
    camera: &Camera3,
) {
    let none = no_terrain();
    draw_items(target, camera, terrain.unwrap_or(&none), scene);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terrain_lines_always_end_with_the_last_vertex() {
        assert_eq!(lines(6, 1), [0, 1, 2, 3, 4, 5]);
        assert_eq!(lines(6, 2), [0, 2, 4, 5]);
        assert_eq!(lines(7, 2), [0, 2, 4, 6]);
        assert_eq!(lines(5, 8), [0, 4]);
    }

    #[test]
    fn the_ground_follows_the_sampler_and_is_zero_off_the_map() {
        // A 2 × 2 cell grid rising one unit per cell eastward and
        // northward, in 1/16 units.
        let terrain = TerrainLayer {
            rows: 3,
            cols: 3,
            heights: vec![0, 16, 32, 16, 32, 48, 32, 48, 64],
            water: vec![false; 9],
            by_cell: false,
        };
        let cell = CELL_UNITS * FIXED_PER_UNIT;
        assert_eq!(ground(&terrain, 0, 0), 0);
        assert_eq!(ground(&terrain, cell, cell), 32);
        // Half a cell east and a quarter north is on the upper triangle:
        // a + 1/2 (b − a) + 1/4 (e − b); the mirror point is on the lower
        // one and, on this symmetric grid, as high.
        assert_eq!(
            ground(&terrain, cell / 2, cell / 4),
            12,
            "the upper triangle"
        );
        assert_eq!(
            ground(&terrain, cell / 4, cell / 2),
            12,
            "the lower triangle"
        );
        assert_eq!(
            ground(&terrain, cell / 4, 0),
            4,
            "a quarter east along the south edge"
        );
        // Just past the last cell the grid ends.
        assert_eq!(ground(&terrain, 2 * cell, 0), 0);
        assert_eq!(ground(&terrain, -1, 0), 0);
    }
}
