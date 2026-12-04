//! `raster2d`: draws a [`Scene`] into an RGBA frame with **integer
//! arithmetic only** (milestone 9 claim C4, #186; design section 1,
//! *Layers*, and section 2). The scene's fixed-point coordinates are
//! projected to 1/16-pixel steps with integer division, triangles are filled
//! with integer edge functions under explicit tie rules, and lines are
//! integer lines; no floating point is used here. The same scene therefore
//! gives the same frame, and the same [`frame_hash`], on every platform.
//!
//! Painter order (design section 2, item 8): terrain, water, track,
//! footprints, trains; the scene already orders the items within a kind.
//! What is drawn follows the design's zoom table ([`draw_rules`]). Labels
//! and overlays are later slices.
//!
//! **Range.** Subpixel coordinates are clamped to `±`[`COORDINATE_LIMIT`]
//! (about 6.9 · 10¹⁰ pixels, beyond any frame) before any arithmetic, and
//! edge functions are evaluated in 128 bits, so no input overflows; work is
//! bounded by the frame, not by the geometry.

use client_core::scenario::{MAX_FRAME_SIDE, ZOOMS};
use client_core::scene::{
    fixed_point, BuildingKind, Extent, FixedPoint, Item, Orientation, Scene, TerrainLayer,
    CELL_UNITS, FIXED_PER_UNIT,
};
use client_core::view::ZoomLevel;
use client_core::WorldPoint;

/// Subpixel steps per pixel.
pub const SUB: i64 = 16;

/// The largest subpixel coordinate magnitude used (2⁴⁰).
pub const COORDINATE_LIMIT: i64 = 1 << 40;

/// An RGB colour.
pub type Rgb = [u8; 3];

/// The declared palette.
pub mod palette {
    use super::Rgb;
    pub const BACKGROUND: Rgb = [24, 24, 24];
    pub const LAND: Rgb = [96, 140, 72];
    pub const WATER: Rgb = [56, 104, 176];
    pub const SAVED_TRACK: Rgb = [96, 72, 48];
    pub const PLAYER_TRACK: Rgb = [196, 64, 40];
    pub const FOOTPRINT: Rgb = [176, 168, 156];
    pub const FOOTPRINT_HATCH: Rgb = [208, 200, 188];
    pub const OUTLINE: Rgb = [48, 48, 48];
    pub const NOTCH: Rgb = [232, 184, 48];
    pub const STATION_MARKER: Rgb = [240, 240, 240];
    pub const BADGE_DECLARED: Rgb = [150, 150, 150];
    pub const BADGE_CONFIRMED: Rgb = [40, 170, 90];
    pub const LOCOMOTIVE: Rgb = [40, 56, 160];
    pub const CAR: Rgb = [240, 200, 48];
}

/// A camera the renderer cannot draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraError {
    /// Not one of the design's zooms ([`ZOOMS`]).
    Zoom(u32),
    /// A side of 0 or above [`MAX_FRAME_SIDE`].
    Size { width: u32, height: u32 },
}

impl std::fmt::Display for CameraError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CameraError::Zoom(k) => write!(f, "zoom {k} px per cell is not one of {ZOOMS:?}"),
            CameraError::Size { width, height } => write!(
                f,
                "frame {width} × {height} is outside 1 to {MAX_FRAME_SIDE} pixels a side"
            ),
        }
    }
}

impl std::error::Error for CameraError {}

/// Where the frame looks: the world point at its centre (fixed point), the
/// zoom in pixels per terrain cell, and its size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Camera {
    centre: FixedPoint,
    px_per_cell: i64,
    width: u32,
    height: u32,
}

impl Camera {
    /// A camera at a world centre (rounded to fixed point, within the
    /// scene's limit), at one of the design's zooms, with sides of 1 to
    /// [`MAX_FRAME_SIDE`] pixels.
    pub fn new(
        centre: WorldPoint,
        px_per_cell: u32,
        width: u32,
        height: u32,
    ) -> Result<Camera, CameraError> {
        if !ZOOMS.contains(&px_per_cell) {
            return Err(CameraError::Zoom(px_per_cell));
        }
        let side = |value: u32| (1..=MAX_FRAME_SIDE).contains(&value);
        if !side(width) || !side(height) {
            return Err(CameraError::Size { width, height });
        }
        Ok(Camera {
            centre: fixed_point(centre),
            px_per_cell: i64::from(px_per_cell),
            width,
            height,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The design's zoom level for this camera's scale.
    pub fn zoom(&self) -> ZoomLevel {
        match self.px_per_cell {
            1 | 2 => ZoomLevel::Overview,
            8 => ZoomLevel::Region,
            32 => ZoomLevel::Game,
            _ => ZoomLevel::Close,
        }
    }

    /// A world point in subpixels on the north-up screen (design section 2:
    /// `sx = (x − x₀)·k`, `sy = (z₀ − z)·k`, the centre at the frame's
    /// middle), rounded down and clamped to `±COORDINATE_LIMIT`.
    pub fn project(&self, point: FixedPoint) -> [i64; 2] {
        let denominator = i128::from(CELL_UNITS * FIXED_PER_UNIT);
        let factor = i128::from(self.px_per_cell * SUB);
        let scale = |delta: i128| (delta * factor).div_euclid(denominator);
        let clamp = |value: i128| {
            value.clamp(-i128::from(COORDINATE_LIMIT), i128::from(COORDINATE_LIMIT)) as i64
        };
        let half = |side: u32| i128::from(side) * i128::from(SUB) / 2;
        [
            clamp(scale(i128::from(point[0]) - i128::from(self.centre[0])) + half(self.width)),
            clamp(scale(i128::from(self.centre[1]) - i128::from(point[1])) + half(self.height)),
        ]
    }
}

/// An RGBA frame, row-major from the top-left, opaque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// A frame filled with `colour`.
    pub fn new(width: u32, height: u32, colour: Rgb) -> Frame {
        let pixels = width as usize * height as usize;
        let mut rgba = Vec::with_capacity(pixels * 4);
        for _ in 0..pixels {
            rgba.extend_from_slice(&[colour[0], colour[1], colour[2], 255]);
        }
        Frame {
            width,
            height,
            rgba,
        }
    }

    /// The colour at a pixel.
    pub fn pixel(&self, x: u32, y: u32) -> Rgb {
        let at = (y as usize * self.width as usize + x as usize) * 4;
        [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2]]
    }

    fn set(&mut self, x: i64, y: i64, colour: Rgb) {
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        self.rgba[at..at + 3].copy_from_slice(&colour);
    }
}

fn clamp_coordinate(point: [i64; 2]) -> [i64; 2] {
    point.map(|value| value.clamp(-COORDINATE_LIMIT, COORDINATE_LIMIT))
}

/// The edge function of `p` against the directed edge `a → b`, in 128 bits.
fn edge(a: [i64; 2], b: [i64; 2], p: [i64; 2]) -> i128 {
    let d = |i: usize, to: [i64; 2]| i128::from(to[i]) - i128::from(a[i]);
    d(0, b) * d(1, p) - d(1, b) * d(0, p)
}

/// The general tie rule for a sample exactly on an edge: it belongs to the
/// edge only for one of the two directions an edge can be traversed in. Two
/// triangles of the same winding traverse a shared edge in opposite
/// directions, so a sample on it is drawn exactly once.
fn owns_ties(a: [i64; 2], b: [i64; 2]) -> bool {
    let d = [b[0] - a[0], b[1] - a[1]];
    d[1] > 0 || (d[1] == 0 && d[0] < 0)
}

/// Fills a screen triangle (subpixel corners) whose edges `corners[k] →
/// corners[k + 1]` own the samples exactly on them as `owned[k]` says: a
/// pixel is drawn when its centre is strictly inside every edge or on an
/// owned one. The result does not depend on the winding. Coordinates are
/// clamped to `±COORDINATE_LIMIT`; a degenerate triangle draws nothing.
pub fn fill_triangle_owned(
    frame: &mut Frame,
    corners: [[i64; 2]; 3],
    owned: [bool; 3],
    shade: &dyn Fn(i64, i64) -> Option<Rgb>,
) {
    let [a, mut b, mut c] = corners.map(clamp_coordinate);
    let mut owned = owned;
    let area = edge(a, b, c);
    if area == 0 {
        return;
    }
    if area < 0 {
        // Swapping b and c reverses every edge: edge {a, b} becomes the
        // last, edge {c, a} the first.
        std::mem::swap(&mut b, &mut c);
        owned = [owned[2], owned[1], owned[0]];
    }
    let min = |i: usize| a[i].min(b[i]).min(c[i]);
    let max = |i: usize| a[i].max(b[i]).max(c[i]);
    let x0 = (min(0).div_euclid(SUB) - 1).max(0);
    let y0 = (min(1).div_euclid(SUB) - 1).max(0);
    let x1 = (max(0).div_euclid(SUB) + 1).min(i64::from(frame.width) - 1);
    let y1 = (max(1).div_euclid(SUB) + 1).min(i64::from(frame.height) - 1);
    let edges = [(a, b, owned[0]), (b, c, owned[1]), (c, a, owned[2])];
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = [x * SUB + SUB / 2, y * SUB + SUB / 2];
            let inside = edges.iter().all(|&(from, to, owns)| {
                let value = edge(from, to, p);
                value > 0 || (value == 0 && owns)
            });
            if inside {
                if let Some(colour) = shade(x, y) {
                    frame.set(x, y, colour);
                }
            }
        }
    }
}

/// Fills a screen triangle under the general tie rule, so triangles that
/// share an edge draw each pixel on it once.
pub fn fill_triangle(
    frame: &mut Frame,
    corners: [[i64; 2]; 3],
    shade: &dyn Fn(i64, i64) -> Option<Rgb>,
) {
    let [a, mut b, mut c] = corners.map(clamp_coordinate);
    if edge(a, b, c) < 0 {
        std::mem::swap(&mut b, &mut c);
    }
    let owned = [owns_ties(a, b), owns_ties(b, c), owns_ties(c, a)];
    fill_triangle_owned(frame, [a, b, c], owned, shade);
}

/// Fills a convex polygon as a fan of triangles from its first corner.
pub fn fill_convex(
    frame: &mut Frame,
    corners: &[[i64; 2]],
    shade: &dyn Fn(i64, i64) -> Option<Rgb>,
) {
    for pair in corners.windows(2).skip(1) {
        fill_triangle(frame, [corners[0], pair[0], pair[1]], shade);
    }
}

/// An integer line between two subpixel points' pixels. Step `i` (from 0
/// at `from` to `n` at `to`, `n` the longer of the pixel distances) is the
/// pixel `i` steps along the major axis and, on the minor axis, the start
/// plus `i · d / n` rounded half up. `on(i)` decides whether a step is drawn
/// (a dash pattern counted from `from`). Only the steps whose major
/// coordinate is inside the frame are visited, so the work is bounded by the
/// frame whatever the line's length.
pub fn line(
    frame: &mut Frame,
    from: [i64; 2],
    to: [i64; 2],
    colour: Rgb,
    on: &dyn Fn(i64) -> bool,
) {
    let start = clamp_coordinate(from).map(|value| value.div_euclid(SUB));
    let end = clamp_coordinate(to).map(|value| value.div_euclid(SUB));
    let d = [end[0] - start[0], end[1] - start[1]];
    let major = usize::from(d[1].abs() > d[0].abs());
    let minor = 1 - major;
    let n = d[major].abs();
    if n == 0 {
        if on(0) {
            frame.set(start[0], start[1], colour);
        }
        return;
    }
    let sign = d[major].signum();
    let limit = i64::from(if major == 0 {
        frame.width
    } else {
        frame.height
    }) - 1;
    // The steps with 0 <= start[major] + sign·i <= limit.
    let (first, last) = if sign > 0 {
        (-start[major], limit - start[major])
    } else {
        (start[major] - limit, start[major])
    };
    for i in first.max(0)..=last.min(n) {
        if !on(i) {
            continue;
        }
        let across = i128::from(start[minor])
            + (2 * i128::from(i) * i128::from(d[minor]) + i128::from(n))
                .div_euclid(2 * i128::from(n));
        let mut pixel = [0; 2];
        pixel[major] = start[major] + sign * i;
        pixel[minor] = across.clamp(-1, i128::from(i64::MAX)) as i64;
        frame.set(pixel[0], pixel[1], colour);
    }
}

fn solid(colour: Rgb) -> impl Fn(i64, i64) -> Option<Rgb> {
    move |_, _| Some(colour)
}

/// A filled square of `2·half + 1` pixels around a subpixel point.
fn square(frame: &mut Frame, at: [i64; 2], half: i64, colour: Rgb) {
    let [x, y] = clamp_coordinate(at).map(|value| value.div_euclid(SUB));
    for dy in -half..=half {
        for dx in -half..=half {
            frame.set(x + dx, y + dy, colour);
        }
    }
}

/// The declared shading of a land triangle: brighter when it faces
/// north-west. `gx` and `gz` are its height rise across one cell along
/// world `x` and `z`, in fixed-point height steps.
fn land_shade(gx: i64, gz: i64) -> Rgb {
    let level = (176 + (i128::from(gx) - i128::from(gz)) / 2).clamp(80, 255);
    palette::LAND.map(|channel| (i128::from(channel) * level / 176) as u8)
}

/// One terrain triangle as drawn: its screen corners, which of its edges own
/// their ties, whether it is water, and its land shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainTriangle {
    pub corners: [[i64; 2]; 3],
    pub owned: [bool; 3],
    pub water: bool,
    pub colour: Rgb,
}

/// The terrain's triangles, two per cell, split along `(r, c)–(r+1, c+1)`
/// as the decoded sampler splits it. Ties follow the engine's track world
/// (`SessionTrackWorld::cell` and `triangle`): a point belongs to the cell
/// whose left and bottom edges it lies on (the integer parts of its cell
/// coordinates), and a point on the diagonal (`u = v`) to the upper
/// triangle, through `(r, c + 1)`. So the upper triangle owns its bottom
/// edge and the diagonal, the lower one its left edge; the grid's outer top
/// and right edges are off the map, as the engine has them.
pub fn terrain_triangles(camera: &Camera, terrain: &TerrainLayer) -> Vec<TerrainTriangle> {
    let at = |r: usize, c: usize| r * terrain.cols + c;
    let step = CELL_UNITS * FIXED_PER_UNIT;
    let corner = |r: usize, c: usize| {
        camera.project([
            (c as i64).saturating_mul(step),
            (r as i64).saturating_mul(step),
        ])
    };
    let h = |index: usize| terrain.heights[index];
    let mut triangles = Vec::new();
    for r in 0..terrain.rows.saturating_sub(1) {
        for c in 0..terrain.cols.saturating_sub(1) {
            let (a, b, d, e) = (at(r, c), at(r, c + 1), at(r + 1, c), at(r + 1, c + 1));
            let water = |side: usize| [a, side, e].iter().any(|&index| terrain.water[index]);
            // A → B (bottom, owned), B → E (right), E → A (diagonal, owned).
            triangles.push(TerrainTriangle {
                corners: [corner(r, c), corner(r, c + 1), corner(r + 1, c + 1)],
                owned: [true, false, true],
                water: water(b),
                colour: land_shade(h(b).saturating_sub(h(a)), h(e).saturating_sub(h(b))),
            });
            // A → D (left, owned), D → E (top), E → A (the upper
            // triangle's diagonal).
            triangles.push(TerrainTriangle {
                corners: [corner(r, c), corner(r + 1, c), corner(r + 1, c + 1)],
                owned: [true, false, false],
                water: water(d),
                colour: land_shade(h(e).saturating_sub(h(d)), h(d).saturating_sub(h(a))),
            });
        }
    }
    triangles
}

fn draw_terrain(frame: &mut Frame, camera: &Camera, terrain: &TerrainLayer) {
    if terrain.rows.checked_mul(terrain.cols) != Some(terrain.heights.len())
        || terrain.water.len() != terrain.heights.len()
    {
        return;
    }
    let triangles = terrain_triangles(camera, terrain);
    for water in [false, true] {
        for triangle in triangles.iter().filter(|t| t.water == water) {
            let colour = if water {
                palette::WATER
            } else {
                triangle.colour
            };
            fill_triangle_owned(frame, triangle.corners, triangle.owned, &solid(colour));
        }
    }
}

fn outline(
    frame: &mut Frame,
    corners: &[[i64; 2]],
    colour: Rgb,
    on: &dyn Fn(i64) -> bool,
    wide: bool,
) {
    for index in 0..corners.len() {
        let (a, b) = (corners[index], corners[(index + 1) % corners.len()]);
        line(frame, a, b, colour, on);
        if wide {
            line(frame, [a[0] + SUB, a[1]], [b[0] + SUB, b[1]], colour, on);
            line(frame, [a[0], a[1] + SUB], [b[0], b[1] + SUB], colour, on);
        }
    }
}

/// What the design's zoom table draws at a level (section 2, *Zoom
/// levels*). Shaded terrain and water at every level; at Z0 the track as
/// lines; from Z1 track quads, station markers and trains as dots; from Z2
/// oriented footprints of all buildings, with their provenance styles, and
/// trains as consists (replacing the markers and dots); at Z3 also saved
/// piece boundaries and provenance badges on footprints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawRules {
    pub track_quads: bool,
    pub station_markers: bool,
    pub footprints: bool,
    pub consists: bool,
    pub train_dots: bool,
    pub piece_boundaries: bool,
    pub badges: bool,
}

/// The draw rules of a zoom level.
pub fn draw_rules(zoom: ZoomLevel) -> DrawRules {
    DrawRules {
        track_quads: zoom >= ZoomLevel::Region,
        station_markers: zoom == ZoomLevel::Region,
        footprints: zoom >= ZoomLevel::Game,
        consists: zoom >= ZoomLevel::Game,
        train_dots: zoom == ZoomLevel::Region,
        piece_boundaries: zoom == ZoomLevel::Close,
        badges: zoom == ZoomLevel::Close,
    }
}

fn badge(confirmed: bool) -> Rgb {
    if confirmed {
        palette::BADGE_CONFIRMED
    } else {
        palette::BADGE_DECLARED
    }
}

fn draw_item(frame: &mut Frame, camera: &Camera, rules: DrawRules, item: &Item) {
    let project = |points: &[FixedPoint]| -> Vec<[i64; 2]> {
        points.iter().map(|point| camera.project(*point)).collect()
    };
    match item {
        Item::SavedPiece { quad, axis, .. } => {
            if rules.track_quads {
                let quad = project(quad);
                fill_convex(frame, &quad, &solid(palette::SAVED_TRACK));
                if rules.piece_boundaries {
                    outline(frame, &quad, palette::OUTLINE, &|_| true, false);
                }
            } else {
                let axis = project(axis);
                line(frame, axis[0], axis[1], palette::SAVED_TRACK, &|_| true);
            }
        }
        Item::PlayerTrack { centre, band, .. } => {
            // Declared style: a hatched band under a centre line; the line
            // alone at Z0.
            if rules.track_quads {
                let hatch =
                    |x: i64, y: i64| ((x - y).rem_euclid(6) < 2).then_some(palette::PLAYER_TRACK);
                for quad in band {
                    fill_convex(frame, &project(quad), &hatch);
                }
            }
            let points = project(centre);
            for pair in points.windows(2) {
                line(frame, pair[0], pair[1], palette::PLAYER_TRACK, &|_| true);
            }
        }
        Item::Footprint {
            kind,
            centre,
            corners,
            notch,
            orientation,
            extent,
            ..
        } => {
            if rules.footprints {
                let corners = project(corners);
                match extent {
                    Extent::Decoded => fill_convex(frame, &corners, &solid(palette::FOOTPRINT)),
                    Extent::Declared => fill_convex(frame, &corners, &|x, y| {
                        Some(if (x + y).rem_euclid(6) < 3 {
                            palette::FOOTPRINT
                        } else {
                            palette::FOOTPRINT_HATCH
                        })
                    }),
                }
                match orientation {
                    Orientation::Corroborated => {
                        outline(frame, &corners, palette::OUTLINE, &|_| true, true);
                        fill_convex(frame, &project(notch), &solid(palette::NOTCH));
                    }
                    Orientation::Declared => {
                        outline(
                            frame,
                            &corners,
                            palette::OUTLINE,
                            &|step| step % 6 < 4,
                            false,
                        );
                    }
                }
                if rules.badges {
                    // Two badges inside the first corner, towards the
                    // centre: orientation, then extent.
                    let corner = corners[0];
                    let toward = camera.project(*centre);
                    let inset = |k: i64| {
                        [
                            corner[0] + (toward[0] - corner[0]).signum() * k * SUB,
                            corner[1] + (toward[1] - corner[1]).signum() * k * SUB,
                        ]
                    };
                    let orientation_badge = badge(*orientation == Orientation::Corroborated);
                    square(frame, inset(3), 1, orientation_badge);
                    square(frame, inset(7), 1, badge(*extent == Extent::Decoded));
                }
            } else if rules.station_markers && *kind == BuildingKind::Station {
                square(frame, camera.project(*centre), 2, palette::STATION_MARKER);
            }
        }
        Item::Train { head, vehicles, .. } => {
            if rules.consists {
                for (index, quad) in vehicles.iter().enumerate() {
                    let colour = if index == 0 {
                        palette::LOCOMOTIVE
                    } else {
                        palette::CAR
                    };
                    fill_convex(frame, &project(quad), &solid(colour));
                }
            } else if rules.train_dots {
                square(frame, camera.project(*head), 1, palette::LOCOMOTIVE);
            }
        }
    }
}

/// Draws the scene: terrain, water, then the items in the scene's order, as
/// the camera's zoom level draws them.
pub fn render(scene: &Scene, camera: &Camera) -> Frame {
    let mut frame = Frame::new(camera.width, camera.height, palette::BACKGROUND);
    if let Some(terrain) = &scene.terrain {
        draw_terrain(&mut frame, camera, terrain);
    }
    let rules = draw_rules(camera.zoom());
    for item in &scene.items {
        draw_item(&mut frame, camera, rules, item);
    }
    frame
}

/// The frame hash the C4 gates compare: SHA-256 of the header
/// `raster2d-frame 1 <width> <height>\n` followed by the RGBA bytes.
pub fn frame_hash(frame: &Frame) -> [u8; 32] {
    let mut bytes = format!("raster2d-frame 1 {} {}\n", frame.width, frame.height).into_bytes();
    bytes.extend_from_slice(&frame.rgba);
    rt3_kit::save::sha256(&bytes)
}

/// The frame hash in lower-case hex.
pub fn frame_hash_hex(frame: &Frame) -> String {
    frame_hash(frame)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// The frame as a PNG (8-bit RGBA, no interlace), its image data in stored
/// (uncompressed) deflate blocks, so writing it needs no dependency. Viewing
/// aid only: the gates hash the frame, not this file.
pub fn png(frame: &Frame) -> Vec<u8> {
    let mut raw = Vec::with_capacity(frame.rgba.len() + frame.height as usize);
    let row = frame.width as usize * 4;
    for line in frame.rgba.chunks(row) {
        raw.push(0); // filter: none
        raw.extend_from_slice(line);
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (index, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(index + 1 == blocks.len()));
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut header = Vec::new();
    header.extend_from_slice(&frame.width.to_be_bytes());
    header.extend_from_slice(&frame.height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &zlib);
    chunk(b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    type Shade<'a> = &'a dyn Fn(i64, i64) -> Option<Rgb>;

    /// How many times each pixel is drawn by `draw`.
    fn coverage(width: u32, height: u32, draw: &dyn Fn(&mut Frame, Shade<'_>)) -> Vec<u32> {
        let counts = RefCell::new(vec![0u32; (width * height) as usize]);
        let mut frame = Frame::new(width, height, [0, 0, 0]);
        draw(&mut frame, &|x, y| {
            counts.borrow_mut()[(y as u32 * width + x as u32) as usize] += 1;
            None
        });
        counts.into_inner()
    }

    #[test]
    fn shared_edges_are_drawn_once() {
        // A square split along each diagonal, with corners on pixel centres
        // so samples fall exactly on every edge; and a fan of four.
        let p = |x: i64, y: i64| [x * SUB + SUB / 2, y * SUB + SUB / 2];
        for triangles in [
            vec![[p(1, 1), p(9, 1), p(9, 9)], [p(1, 1), p(9, 9), p(1, 9)]],
            vec![[p(1, 1), p(9, 1), p(1, 9)], [p(9, 1), p(9, 9), p(1, 9)]],
            vec![
                [p(5, 5), p(1, 1), p(9, 1)],
                [p(5, 5), p(9, 1), p(9, 9)],
                [p(5, 5), p(9, 9), p(1, 9)],
                [p(5, 5), p(1, 9), p(1, 1)],
            ],
        ] {
            let counts = coverage(12, 12, &|frame, shade| {
                for corners in &triangles {
                    fill_triangle(frame, *corners, shade);
                }
            });
            assert!(counts.iter().all(|count| *count <= 1), "{counts:?}");
            for y in 2..9 {
                for x in 2..9 {
                    assert_eq!(counts[(y * 12 + x) as usize], 1, "({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn a_degenerate_triangle_draws_nothing() {
        let counts = coverage(8, 8, &|frame, shade| {
            fill_triangle(frame, [[16, 16], [64, 64], [112, 112]], shade);
        });
        assert!(counts.iter().all(|count| *count == 0));
    }

    #[test]
    fn extreme_coordinates_neither_overflow_nor_walk() {
        // Round 1 of PR 187: a triangle across the whole i64 range, and a
        // line a million pixels off the frame.
        let mut frame = Frame::new(8, 8, [0, 0, 0]);
        fill_triangle(
            &mut frame,
            [[i64::MIN, 0], [i64::MAX, 0], [0, 20]],
            &solid([1, 1, 1]),
        );
        fill_triangle(
            &mut frame,
            [[i64::MIN, i64::MIN], [i64::MAX, i64::MIN], [0, i64::MAX]],
            &solid([2, 2, 2]),
        );
        let steps = RefCell::new(0u64);
        let counted = |_: i64| {
            *steps.borrow_mut() += 1;
            true
        };
        line(
            &mut frame,
            [1_000_000 * SUB, 0],
            [2_000_000 * SUB, 0],
            [3, 3, 3],
            &counted,
        );
        assert_eq!(*steps.borrow(), 0, "a line wholly right of the frame");
        line(
            &mut frame,
            [-1_000_000 * SUB, 3 * SUB],
            [1_000_000 * SUB, 3 * SUB],
            [3, 3, 3],
            &counted,
        );
        assert_eq!(*steps.borrow(), 8, "only the frame's columns are visited");
        line(
            &mut frame,
            [i64::MIN, i64::MIN],
            [i64::MAX, i64::MAX],
            [4, 4, 4],
            &counted,
        );
        let camera = Camera::new([0.0, 0.0], 64, 8, 8).expect("camera");
        assert_eq!(
            camera.project([i64::MAX, i64::MIN]),
            [COORDINATE_LIMIT, COORDINATE_LIMIT]
        );
    }

    #[test]
    fn a_clipped_dashed_line_keeps_its_phase() {
        // The same line drawn on a wide frame and on a narrow one shows the
        // same pixels where both have them, for a shallow and a steep line.
        let dash = |step: i64| step % 6 < 4;
        let check =
            |from: [i64; 2], to: [i64; 2], shift: [i64; 2], big: [u32; 2], small: [u32; 2]| {
                let moved = |p: [i64; 2]| [p[0] + shift[0] * SUB, p[1] + shift[1] * SUB];
                let mut wide = Frame::new(big[0], big[1], [0, 0, 0]);
                line(&mut wide, moved(from), moved(to), [9, 9, 9], &dash);
                let mut narrow = Frame::new(small[0], small[1], [0, 0, 0]);
                line(&mut narrow, from, to, [9, 9, 9], &dash);
                let mut drawn = 0;
                for y in 0..small[1] {
                    for x in 0..small[0] {
                        let near = narrow.pixel(x, y);
                        let far = wide.pixel(x + shift[0] as u32, y + shift[1] as u32);
                        assert_eq!(near, far, "({x}, {y})");
                        drawn += u32::from(near == [9, 9, 9]);
                    }
                }
                assert!(drawn > 0, "the line crosses the small frame");
            };
        check(
            [-40 * SUB + 3, 2 * SUB + 5],
            [60 * SUB + 1, 9 * SUB + 2],
            [100, 0],
            [200, 12],
            [30, 12],
        );
        check(
            [2 * SUB, -40 * SUB],
            [9 * SUB, 60 * SUB],
            [0, 100],
            [12, 200],
            [12, 30],
        );
    }

    #[test]
    fn a_camera_takes_only_the_design_zooms_and_bounded_sizes() {
        assert_eq!(
            Camera::new([0.0, 0.0], 16, 8, 8),
            Err(CameraError::Zoom(16))
        );
        assert_eq!(
            Camera::new([0.0, 0.0], 32, 0, 8),
            Err(CameraError::Size {
                width: 0,
                height: 8
            })
        );
        assert_eq!(
            Camera::new([0.0, 0.0], 32, u32::MAX, u32::MAX),
            Err(CameraError::Size {
                width: u32::MAX,
                height: u32::MAX
            })
        );
        let zooms: Vec<ZoomLevel> = ZOOMS
            .iter()
            .map(|k| Camera::new([0.0, 0.0], *k, 8, 8).expect("camera").zoom())
            .collect();
        assert_eq!(
            zooms,
            [
                ZoomLevel::Overview,
                ZoomLevel::Overview,
                ZoomLevel::Region,
                ZoomLevel::Game,
                ZoomLevel::Close
            ]
        );
    }

    #[test]
    fn projection_is_integer_and_north_up_at_each_zoom() {
        for px_per_cell in ZOOMS {
            let camera = Camera::new([920.0, 920.0], px_per_cell, 100, 80).expect("camera");
            assert_eq!(camera.project(fixed_point([920.0, 920.0])), [800, 640]);
            // One cell east is px_per_cell pixels right; one north is up.
            let k = i64::from(px_per_cell) * SUB;
            assert_eq!(camera.project(fixed_point([1012.0, 920.0])), [800 + k, 640]);
            assert_eq!(camera.project(fixed_point([920.0, 1012.0])), [800, 640 - k]);
            // A point one fixed step west rounds down.
            let centre = fixed_point([920.0, 920.0]);
            assert_eq!(camera.project([centre[0] - 1, centre[1]])[0], 799);
        }
    }

    fn layer(rows: usize, cols: usize, heights: &[i64]) -> TerrainLayer {
        TerrainLayer {
            rows,
            cols,
            heights: heights.to_vec(),
            water: heights.iter().map(|height| *height == 0).collect(),
        }
    }

    #[test]
    fn every_terrain_sample_has_one_owner() {
        // A 4 × 4 grid at Z1 and Z2, framed so samples fall exactly on
        // vertical, horizontal and diagonal cell edges: each pixel inside
        // the grid's half-open extent is drawn by exactly one triangle, and
        // none outside it.
        let terrain = layer(4, 4, &[160; 16]);
        for px_per_cell in [8u32, 32] {
            let k = i64::from(px_per_cell);
            let side = (3 * k) as u32 + 8;
            let camera = Camera::new([138.0, 138.0], px_per_cell, side, side).expect("camera");
            let triangles = terrain_triangles(&camera, &terrain);
            let counts = coverage(side, side, &|frame, shade| {
                for triangle in &triangles {
                    fill_triangle_owned(frame, triangle.corners, triangle.owned, shade);
                }
            });
            let origin = camera.project([0, 0]);
            let mut on_edges = 0;
            for y in 0..i64::from(side) {
                for x in 0..i64::from(side) {
                    let sample = [x * SUB + SUB / 2, y * SUB + SUB / 2];
                    // Cell coordinates in subpixels: inside is u in
                    // [0, 3k·SUB) and v in [0, 3k·SUB), v growing upwards.
                    let u = sample[0] - origin[0];
                    let v = origin[1] - sample[1];
                    let span = 3 * k * SUB;
                    let inside = (0..span).contains(&u) && (0..span).contains(&v);
                    on_edges += i32::from(u.rem_euclid(k * SUB) == 0 || u == v);
                    assert_eq!(
                        counts[(y * i64::from(side) + x) as usize],
                        u32::from(inside),
                        "zoom {px_per_cell}, pixel ({x}, {y})"
                    );
                }
            }
            assert!(on_edges > 0, "some samples fall exactly on edges");
        }
    }

    #[test]
    fn the_diagonal_belongs_to_the_upper_triangle() {
        // Round 1 of PR 187: rows `10 0` and `10 10` make the upper triangle
        // (through the south-east vertex) water. Pixel (3, 4) samples the
        // diagonal exactly; the engine's u >= v puts that point in the upper
        // triangle, so it is water.
        let terrain = layer(2, 2, &[160, 0, 160, 160]);
        let camera = Camera::new([46.0, 46.0], 8, 8, 8).expect("camera");
        let mut frame = Frame::new(8, 8, palette::BACKGROUND);
        draw_terrain(&mut frame, &camera, &terrain);
        assert_eq!(frame.pixel(3, 4), palette::WATER);
        // Just left of the diagonal (u < v) is the lower, land triangle.
        assert_ne!(frame.pixel(2, 4), palette::WATER);
        assert_ne!(frame.pixel(2, 4), palette::BACKGROUND);
    }

    #[test]
    fn a_png_is_well_formed() {
        let frame = Frame::new(3, 2, [1, 2, 3]);
        let bytes = png(&frame);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        // IEND's CRC is a constant.
        assert_eq!(&bytes[bytes.len() - 4..], &[0xae, 0x42, 0x60, 0x82]);
        assert_eq!(crc32(b"IEND"), 0xae42_6082);
    }

    #[test]
    fn the_frame_hash_covers_size_and_pixels() {
        let a = Frame::new(4, 2, [0, 0, 0]);
        let b = Frame::new(2, 4, [0, 0, 0]);
        assert_ne!(frame_hash(&a), frame_hash(&b));
        let mut c = a.clone();
        c.set(3, 1, [0, 0, 1]);
        assert_ne!(frame_hash(&a), frame_hash(&c));
    }
}
