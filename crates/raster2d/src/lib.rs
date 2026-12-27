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
    fixed_point, BuildingKind, Extent, FixedPoint, GradeBand, Item, Orientation, Scene,
    TerrainLayer, CELL_UNITS, FIXED_PER_UNIT, LANE,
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
    /// The grade bands of a player path (`engine::track::grade_band`): up to
    /// the easy grade, up to the declared maximum, above it.
    /// The sides of a bridge, beside its track.
    pub const BRIDGE: Rgb = [244, 228, 196];
    pub const GRADE_GREEN: Rgb = [40, 176, 72];
    pub const GRADE_YELLOW: Rgb = [232, 200, 32];
    pub const GRADE_RED: Rgb = [208, 40, 32];
    pub const FOOTPRINT: Rgb = [176, 168, 156];
    pub const FOOTPRINT_HATCH: Rgb = [208, 200, 188];
    pub const OUTLINE: Rgb = [48, 48, 48];
    pub const NOTCH: Rgb = [232, 184, 48];
    pub const STATION_MARKER: Rgb = [240, 240, 240];
    pub const BADGE_DECLARED: Rgb = [150, 150, 150];
    pub const BADGE_CONFIRMED: Rgb = [40, 170, 90];
    pub const LOCOMOTIVE: Rgb = [40, 56, 160];
    pub const CAR: Rgb = [240, 200, 48];
    /// The fallback badge's colour, one per reason (round 1 of PR 190);
    /// its glyph names the reason too (`fallback_glyph`).
    pub const FALLBACK_NO_SHARED_EDGE: Rgb = [216, 72, 200];
    /// Behind every fallback glyph (round 4 of PR 190).
    pub const BADGE_BACKING: Rgb = [0, 0, 0];
    pub const FALLBACK_NOT_CONVEX: Rgb = [240, 112, 32];
    pub const FALLBACK_ANCHOR_OUTSIDE: Rgb = [40, 208, 224];

    pub fn fallback(reason: client_core::scene::Fallback) -> Rgb {
        use client_core::scene::Fallback;
        match reason {
            Fallback::NoSharedEdge => FALLBACK_NO_SHARED_EDGE,
            Fallback::NotConvex => FALLBACK_NOT_CONVEX,
            Fallback::AnchorOutside => FALLBACK_ANCHOR_OUTSIDE,
        }
    }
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

/// Fills a polygon, its corners given in order around it (either way), by
/// the **nonzero winding rule**, sampled at pixel centres in integers: a
/// pixel is drawn when the polygon's boundary winds around its centre.
/// Coverage depends only on the corners as a cycle, so it is the same from
/// any first corner and in either direction, and it is defined for any
/// polygon, including one that rounding to fixed point and subpixels has
/// made concave or crossed. A degenerate polygon (all corners on a line)
/// draws nothing.
///
/// **Tie rule**, the one rule for every fill: a sample exactly on an edge is
/// counted by the half-open crossing rule. An edge counts when the sample's
/// row is in `[lower end, upper end)` of the edge and the edge is strictly
/// to the sample's right. So of two adjacent polygons, whatever their
/// kinds, exactly one draws a sample in the interior of their common edge
/// (the one to its right, or below it for a horizontal edge). A sample
/// exactly on a shared corner, an edge's excluded end, may be drawn by
/// neither. Coordinates are clamped to `±COORDINATE_LIMIT`, and the edge
/// tests are 128-bit.
pub fn fill_polygon(
    frame: &mut Frame,
    corners: &[[i64; 2]],
    shade: &dyn Fn(i64, i64) -> Option<Rgb>,
) {
    if corners.len() < 3 {
        return;
    }
    let q: Vec<[i64; 2]> = corners.iter().copied().map(clamp_coordinate).collect();
    let min = |i: usize| q.iter().map(|corner| corner[i]).min().unwrap_or(0);
    let max = |i: usize| q.iter().map(|corner| corner[i]).max().unwrap_or(0);
    let x0 = (min(0).div_euclid(SUB) - 1).max(0);
    let y0 = (min(1).div_euclid(SUB) - 1).max(0);
    let x1 = (max(0).div_euclid(SUB) + 1).min(i64::from(frame.width) - 1);
    let y1 = (max(1).div_euclid(SUB) + 1).min(i64::from(frame.height) - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = [x * SUB + SUB / 2, y * SUB + SUB / 2];
            let mut winding = 0i32;
            for k in 0..q.len() {
                let (a, b) = (q[k], q[(k + 1) % q.len()]);
                // Screen y grows downwards: an edge with a[1] <= p[1] <
                // b[1] crosses the sample's row, and edge > 0 puts the
                // crossing strictly right of it; the other direction
                // mirrors both.
                if a[1] <= p[1] && p[1] < b[1] && edge(a, b, p) > 0 {
                    winding += 1;
                } else if b[1] <= p[1] && p[1] < a[1] && edge(a, b, p) < 0 {
                    winding -= 1;
                }
            }
            if winding != 0 {
                if let Some(colour) = shade(x, y) {
                    frame.set(x, y, colour);
                }
            }
        }
    }
}

/// Fills a screen triangle (subpixel corners) by [`fill_polygon`]'s rule.
pub fn fill_triangle(
    frame: &mut Frame,
    corners: [[i64; 2]; 3],
    shade: &dyn Fn(i64, i64) -> Option<Rgb>,
) {
    fill_polygon(frame, &corners, shade);
}

/// Fills a quadrilateral by [`fill_polygon`]'s rule.
pub fn fill_quad(frame: &mut Frame, quad: [[i64; 2]; 4], shade: &dyn Fn(i64, i64) -> Option<Rgb>) {
    fill_polygon(frame, &quad, shade);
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

/// Whether pixel `(dx, dy)` of a 5 × 5 fallback badge (offsets −2 to 2
/// from its centre) is drawn: the reason is named by shape as well as by
/// colour, since colour is never the only channel (design section 7; round
/// 2 of PR 190). `NoSharedEdge` is a hollow square (a gap in the middle),
/// `NotConvex` a diagonal cross, `AnchorOutside` a plus.
pub fn fallback_glyph(reason: client_core::scene::Fallback, dx: i64, dy: i64) -> bool {
    use client_core::scene::Fallback;
    match reason {
        Fallback::NoSharedEdge => dx.abs() == 2 || dy.abs() == 2,
        Fallback::NotConvex => dx.abs() == dy.abs(),
        Fallback::AnchorOutside => dx == 0 || dy == 0,
    }
}

/// Draws a fallback badge centred at `at` (subpixels): a 7 × 7 black
/// backing, then its 5 × 5 glyph in its colour. The glyph is read against
/// the backing, not against the terrain or track under it, so its contrast
/// is the same everywhere: at least 4.5:1 for each reason's colour (design
/// section 7; round 4 of PR 190).
fn fallback_badge(frame: &mut Frame, at: [i64; 2], reason: client_core::scene::Fallback) {
    let [x, y] = clamp_coordinate(at).map(|value| value.div_euclid(SUB));
    for dy in -3..=3 {
        for dx in -3..=3 {
            frame.set(x + dx, y + dy, palette::BADGE_BACKING);
        }
    }
    for dy in -2..=2 {
        for dx in -2..=2 {
            if fallback_glyph(reason, dx, dy) {
                frame.set(x + dx, y + dy, palette::fallback(reason));
            }
        }
    }
}

/// The declared shading of a land triangle: brighter when it faces
/// north-west. `gx` and `gz` are its height rise across one cell along
/// world `x` and `z`, in fixed-point height steps.
fn land_shade(gx: i64, gz: i64, land: Rgb) -> Rgb {
    let level = (176 + (i128::from(gx) - i128::from(gz)) / 2).clamp(80, 255);
    land.map(|channel| (i128::from(channel) * level / 176).min(255) as u8)
}

/// Draws the terrain pixel by pixel, each pixel taking the colour of the
/// triangle the engine's track world (`SessionTrackWorld::cell` and
/// `triangle`) puts the pixel's centre in. The centre's cell coordinates are
/// computed exactly, as integers over one common denominator, so no rounding
/// of the projection can move a sample across a cell edge or a diagonal at
/// any pan:
///
/// - the cell is the integer part of `(x / 92, z / 92)`, and a point is on
///   the map when it is in `[0, cols − 1) × [0, rows − 1)`;
/// - in the cell, with fractions `u` along `x` and `v` along `z`, the point
///   is in the upper triangle (through `(r, c + 1)`) when `u ≥ v`, else in
///   the lower one (through `(r + 1, c)`); each cell is split along
///   `(r, c)–(r + 1, c + 1)`, as the decoded sampler splits it;
/// - a triangle is water when any of its corners is, or its cell by the map's own table
///   ([`TerrainLayer::wet`]).
///
/// This is the exact form of the engine's rule: the engine divides in
/// `f64`, so at a point exactly on a cell edge or diagonal its rounding may
/// decide otherwise; the frame follows the exact rule.
fn draw_terrain(frame: &mut Frame, camera: &Camera, terrain: &TerrainLayer, tints: &[Rgb]) {
    let (rows, cols) = (terrain.rows, terrain.cols);
    if rows < 2
        || cols < 2
        || rows.checked_mul(cols) != Some(terrain.heights.len())
        || terrain.water.len() != terrain.heights.len()
    {
        return;
    }
    let at = |r: usize, c: usize| r * cols + c;
    let h = |index: usize| terrain.heights[index];
    // Per cell: (upper, lower) colours.
    let mut cells = Vec::with_capacity((rows - 1) * (cols - 1));
    for r in 0..rows - 1 {
        for c in 0..cols - 1 {
            let (a, b, d, e) = (at(r, c), at(r, c + 1), at(r + 1, c), at(r + 1, c + 1));
            let wet = terrain.wet(r, c);
            let land = tints.get(a).copied().unwrap_or(palette::LAND);
            let colour = |side: usize, shade: Rgb| {
                if wet[side] {
                    palette::WATER
                } else {
                    shade
                }
            };
            cells.push((
                colour(
                    0,
                    land_shade(h(b).saturating_sub(h(a)), h(e).saturating_sub(h(b)), land),
                ),
                colour(
                    1,
                    land_shade(h(e).saturating_sub(h(d)), h(d).saturating_sub(h(a)), land),
                ),
            ));
        }
    }
    // A sample at subpixel s along x is at world fixed
    // x₀ + (s − width·SUB/2)·cell / scale, so its cell coordinate times
    // denominator = cell·scale is x₀·scale + (s − width·SUB/2)·cell; along
    // z the screen runs the other way.
    let cell = i128::from(CELL_UNITS * FIXED_PER_UNIT);
    let scale = i128::from(camera.px_per_cell * SUB);
    let denominator = cell * scale;
    let sub = i128::from(SUB);
    let split = |numerator: i128| {
        (
            numerator.div_euclid(denominator),
            numerator.rem_euclid(denominator),
        )
    };
    let half_width = i128::from(camera.width) * sub / 2;
    let half_height = i128::from(camera.height) * sub / 2;
    let on_grid = |index: i128, count: usize| (0..count as i128 - 1).contains(&index);
    for y in 0..frame.height {
        let sample = i128::from(y) * sub + sub / 2;
        let (r, v) = split(i128::from(camera.centre[1]) * scale - (sample - half_height) * cell);
        if !on_grid(r, rows) {
            continue;
        }
        for x in 0..frame.width {
            let sample = i128::from(x) * sub + sub / 2;
            let (c, u) = split(i128::from(camera.centre[0]) * scale + (sample - half_width) * cell);
            if !on_grid(c, cols) {
                continue;
            }
            let (upper, lower) = cells[r as usize * (cols - 1) + c as usize];
            frame.set(
                i64::from(x),
                i64::from(y),
                if u >= v { upper } else { lower },
            );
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
/// levels*). Shaded terrain and water at every level; at Z0 the player's
/// track as lines and nothing else; from Z1 track quads (saved pieces and
/// the player's bands), station markers and trains as dots; from Z2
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
        piece_boundaries: zoom >= ZoomLevel::Close,
        badges: zoom >= ZoomLevel::Close,
    }
}

fn badge(confirmed: bool) -> Rgb {
    if confirmed {
        palette::BADGE_CONFIRMED
    } else {
        palette::BADGE_DECLARED
    }
}

/// The colour of a grade band and the width of its hatch out of 6 pixels:
/// the second channel, so a band is not told by colour alone.
fn grade_style(grade: GradeBand) -> (Rgb, i64) {
    match grade {
        GradeBand::Green => (palette::GRADE_GREEN, 2),
        GradeBand::Yellow => (palette::GRADE_YELLOW, 4),
        GradeBand::Red => (palette::GRADE_RED, 6),
    }
}

/// Draws the casing of a bridge along its line: a little wider than its band,
/// and never under five pixels.
fn casing(frame: &mut Frame, camera: &Camera, line: &[FixedPoint]) {
    let pixel = CELL_UNITS * FIXED_PER_UNIT / camera.px_per_cell;
    let half = (9 * FIXED_PER_UNIT).max(5 * pixel / 2);
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dz * dz).isqrt();
        if length == 0 {
            continue;
        }
        let side = [-dz * half / length, dx * half / length];
        let quad = [
            [a[0] + side[0], a[1] + side[1]],
            [b[0] + side[0], b[1] + side[1]],
            [b[0] - side[0], b[1] - side[1]],
            [a[0] - side[0], a[1] - side[1]],
        ];
        let quad = quad.map(|point| camera.project(point));
        fill_quad(frame, quad, &solid(palette::BRIDGE));
    }
}

fn draw_item(frame: &mut Frame, camera: &Camera, rules: DrawRules, item: &Item) {
    let project = |points: &[FixedPoint]| -> Vec<[i64; 2]> {
        points.iter().map(|point| camera.project(*point)).collect()
    };
    let project4 = |quad: &[FixedPoint; 4]| quad.map(|point| camera.project(point));
    match item {
        Item::SavedPiece { quad, .. } => {
            if rules.track_quads {
                let quad = project4(quad);
                fill_quad(frame, quad, &solid(palette::SAVED_TRACK));
                if rules.piece_boundaries {
                    outline(frame, &quad, palette::OUTLINE, &|_| true, false);
                }
            }
        }
        Item::PlayerTrack {
            path,
            centre,
            band,
            grades,
            raised,
            double,
            ..
        } => {
            // Another company's is of the colour of its pieces on the ground.
            let others = *path >= client_core::scene::OTHERS_TRACK;
            let plain = if others {
                palette::SAVED_TRACK
            } else {
                palette::PLAYER_TRACK
            };
            // Declared style: a hatched band under a centre line; the line
            // alone at Z0. A path with grades draws each segment in its
            // grade band: colour and, as a second channel, the hatch (a
            // thin one for green, a wide one for yellow, solid for red).
            if rules.track_quads {
                for (index, quad) in band.iter().enumerate() {
                    match grades.get(index) {
                        Some(grade) => {
                            let (colour, wide) = grade_style(*grade);
                            fill_quad(frame, project4(quad), &|x: i64, y: i64| {
                                ((x - y).rem_euclid(6) < wide).then_some(colour)
                            });
                        }
                        None => fill_quad(frame, project4(quad), &|x: i64, y: i64| {
                            ((x - y).rem_euclid(6) < 2).then_some(plain)
                        }),
                    }
                }
            }
            let points = project(centre);
            if grades.len() + 1 == points.len() {
                for (pair, grade) in points.windows(2).zip(grades) {
                    line(frame, pair[0], pair[1], grade_style(*grade).0, &|_| true);
                }
            } else {
                for pair in points.windows(2) {
                    line(frame, pair[0], pair[1], plain, &|_| true);
                }
            }
            // Two tracks have a second line on either side.
            for (from, to) in double {
                for leg in from.0..=to.0.min(centre.len().saturating_sub(2)) {
                    let (a, b) = (centre[leg], centre[leg + 1]);
                    let long = (b[0] - a[0]).pow(2) + (b[1] - a[1]).pow(2);
                    let long = long.isqrt().max(1);
                    let low = if leg == from.0 { from.1 } else { 0 };
                    let high = if leg == to.0 { to.1.min(long) } else { long };
                    if low >= high {
                        continue;
                    }
                    let pixel = CELL_UNITS * FIXED_PER_UNIT / camera.px_per_cell;
                    let aside = (LANE as i64 * FIXED_PER_UNIT).max(3 * pixel / 2);
                    let at = |along: i64, way: i64| {
                        [0, 1].map(|axis| {
                            let step = b[axis] - a[axis];
                            let across = [a[1] - b[1], b[0] - a[0]][axis];
                            a[axis] + step * along / long + way * across * aside / long
                        })
                    };
                    let colour = grades.get(leg).map_or(plain, |grade| grade_style(*grade).0);
                    for way in [-1, 1] {
                        let ends = project(&[at(low, way), at(high, way)]);
                        line(frame, ends[0], ends[1], colour, &|_| true);
                    }
                }
            }
            // A bridge has a pale casing, and on it the band of a level deck.
            for bridge in raised.iter().filter(|one| one.bridge.is_some()) {
                let deck: Vec<FixedPoint> =
                    bridge.points.iter().map(|[x, _, z]| [*x, *z]).collect();
                casing(frame, camera, &deck);
                let colour = if others {
                    plain
                } else {
                    grade_style(GradeBand::Green).0
                };
                // A tunnel is dashed.
                let tunnel = bridge.bridge == Some(client_core::scene::BridgeKind::Tunnel);
                for pair in project(&deck).windows(2) {
                    line(frame, pair[0], pair[1], colour, &|step| {
                        !tunnel || step % 8 < 4
                    });
                }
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
                let corners = project4(corners);
                match extent {
                    Extent::Decoded => fill_quad(frame, corners, &solid(palette::FOOTPRINT)),
                    Extent::Declared => fill_quad(frame, corners, &|x, y| {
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
                        fill_polygon(frame, &project(notch), &solid(palette::NOTCH));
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
                    // Two 3-pixel badges either side of the centre pixel,
                    // orientation on the left and extent on the right,
                    // painted only on pixels the footprint's own fill
                    // covers, so a badge never leaves its footprint.
                    let [cx, cy] = camera.project(*centre).map(|value| value.div_euclid(SUB));
                    let left = badge(*orientation == Orientation::Corroborated);
                    let right = badge(*extent == Extent::Decoded);
                    fill_quad(frame, corners, &|x, y| {
                        if (y - cy).abs() > 1 {
                            None
                        } else if (cx - 3..=cx - 1).contains(&x) {
                            Some(left)
                        } else if (cx + 1..=cx + 3).contains(&x) {
                            Some(right)
                        } else {
                            None
                        }
                    });
                }
            } else if rules.station_markers && *kind == BuildingKind::Station {
                square(frame, camera.project(*centre), 2, palette::STATION_MARKER);
            }
        }
        Item::Train {
            head,
            vehicles,
            fallback,
            ..
        } => {
            if rules.consists {
                for (index, vehicle) in vehicles.iter().enumerate() {
                    let colour = if index == 0 {
                        palette::LOCOMOTIVE
                    } else {
                        palette::CAR
                    };
                    for quad in vehicle {
                        fill_quad(frame, project4(quad), &solid(colour));
                    }
                }
                // A locomotive that covers no pixel of the frame (none at
                // the line's start, or one too short or thin to reach a
                // pixel centre) leaves the head dot to keep the train
                // visible (rounds 3 and 4 of PR 187).
                let drawn = std::cell::Cell::new(0u32);
                for quad in vehicles.first().into_iter().flatten() {
                    fill_quad(frame, project4(quad), &|_, _| {
                        drawn.set(drawn.get() + 1);
                        None
                    });
                }
                if drawn.get() == 0 {
                    square(frame, camera.project(*head), 1, palette::LOCOMOTIVE);
                }
                if let Some(reason) = fallback {
                    // The fallback badge (design section 2, item 7), drawn
                    // last so the consist cannot hide it.
                    let [x, y] = camera.project(*head);
                    fallback_badge(frame, [x, y - 5 * SUB], *reason);
                }
            } else if rules.train_dots {
                square(frame, camera.project(*head), 1, palette::LOCOMOTIVE);
            }
        }
        // A placed model is the 3D view's: the 2D view keeps the declared
        // geometry it stands beside, and draws nothing for the model.
        Item::Model { .. } => {}
    }
}

/// Draws the scene: terrain, water, then the items in the scene's order, as
/// the camera's zoom level draws them.
pub fn render(scene: &Scene, camera: &Camera) -> Frame {
    let mut frame = Frame::new(camera.width, camera.height, palette::BACKGROUND);
    if let Some(terrain) = &scene.terrain {
        draw_terrain(&mut frame, camera, terrain, &scene.tints);
    }
    let rules = draw_rules(camera.zoom());
    for item in &scene.items {
        draw_item(&mut frame, camera, rules, item);
    }
    frame
}

/// The committed C4 synthetic scenario (`scenarios/c4-synthetic.txt`),
/// compiled in so the gates and the offscreen command cannot miss it.
pub const C4_SCENARIO: &str = include_str!("../scenarios/c4-synthetic.txt");

/// Why a scenario could not be drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum ScenarioDrawError {
    /// The scenario text is refused by the parser.
    Parse(client_core::scenario::ScenarioError),
    /// The scenario's view is not drawable.
    View(CameraError),
}

impl std::fmt::Display for ScenarioDrawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScenarioDrawError::Parse(error) => write!(f, "scenario refused: {error}"),
            ScenarioDrawError::View(error) => write!(f, "scenario view refused: {error}"),
        }
    }
}

impl std::error::Error for ScenarioDrawError {}

/// Parses a scenario text and draws it at its own view: the offscreen path
/// the gates and `rt3ctl render` share.
pub fn render_scenario_text(text: &str) -> Result<Frame, ScenarioDrawError> {
    let scenario = client_core::scenario::parse(text).map_err(ScenarioDrawError::Parse)?;
    let view = scenario.view;
    let camera = Camera::new(view.centre, view.px_per_cell, view.width, view.height)
        .map_err(ScenarioDrawError::View)?;
    Ok(render(&client_core::scene::build(&scenario.input), &camera))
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
        // The two closer levels draw as Z3 does.
        assert_eq!(
            zooms,
            [
                ZoomLevel::Overview,
                ZoomLevel::Overview,
                ZoomLevel::Region,
                ZoomLevel::Game,
                ZoomLevel::Close,
                ZoomLevel::Close,
                ZoomLevel::Close
            ]
        );
        assert_eq!(
            draw_rules(ZoomLevel::Street),
            draw_rules(ZoomLevel::Close),
            "a closer zoom draws as Z3"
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
            // A point one fixed step west rounds down: one pixel's worth at
            // the far zooms, two or three subpixels more at the close ones.
            let centre = fixed_point([920.0, 920.0]);
            let step = (-i64::from(px_per_cell) * SUB).div_euclid(CELL_UNITS * FIXED_PER_UNIT);
            assert_eq!(camera.project([centre[0] - 1, centre[1]])[0], 800 + step);
        }
    }

    fn layer(rows: usize, cols: usize, heights: &[i64]) -> TerrainLayer {
        TerrainLayer {
            rows,
            cols,
            heights: heights.to_vec(),
            water: heights.iter().map(|height| *height == 0).collect(),
            by_cell: false,
        }
    }

    #[test]
    fn a_fractional_pan_keeps_each_sample_on_its_side() {
        // Round 2 of PR 187: a pan of one fixed-point step moved samples
        // across a diagonal and a cell edge when projection floored the
        // vertices. Pixel (3, 4) is at world (40.1875, 40.25): u < v, the
        // lower triangle, land.
        let diagonal = layer(2, 2, &[160, 0, 160, 160]);
        let camera = Camera::new([45.9375, 46.0], 8, 8, 8).expect("camera");
        let mut frame = Frame::new(8, 8, palette::BACKGROUND);
        draw_terrain(&mut frame, &camera, &diagonal, &[]);
        assert_ne!(frame.pixel(3, 4), palette::WATER);
        assert_ne!(frame.pixel(3, 4), palette::BACKGROUND);
        // Pixel (0, 4) is at world (91.9375, 40.25), in the left cell,
        // whose triangles touch the water column.
        let edge = layer(2, 3, &[0, 160, 160, 0, 160, 160]);
        let camera = Camera::new([132.1875, 46.0], 8, 8, 8).expect("camera");
        let mut frame = Frame::new(8, 8, palette::BACKGROUND);
        draw_terrain(&mut frame, &camera, &edge, &[]);
        assert_eq!(frame.pixel(0, 4), palette::WATER);
        assert_ne!(frame.pixel(1, 4), palette::WATER);
    }

    #[test]
    fn a_quad_is_filled_the_same_from_any_corner() {
        // Round 3 of PR 187: a quad with a reflex corner (here (4, 4)
        // pixels, as rounding can make a nearly flat corner) was filled
        // outside its boundary when the fan started elsewhere.
        let p = |x: i64, y: i64| [x * SUB, y * SUB];
        let quad = [p(1, 1), p(4, 4), p(11, 2), p(2, 11)];
        let reference = coverage(12, 12, &|frame, shade| fill_quad(frame, quad, shade));
        assert!(reference.iter().all(|count| *count <= 1));
        // The notch between (1, 1) and (11, 2) round (4, 4) is outside.
        assert_eq!(reference[(2 * 12 + 4) as usize], 0);
        assert_eq!(reference[(6 * 12 + 4) as usize], 1);
        for start in 0..4 {
            for reversed in [false, true] {
                let mut corners: Vec<[i64; 2]> = (0..4).map(|i| quad[(start + i) % 4]).collect();
                if reversed {
                    corners.reverse();
                }
                let corners = [corners[0], corners[1], corners[2], corners[3]];
                let counts = coverage(12, 12, &|frame, shade| fill_quad(frame, corners, shade));
                assert_eq!(counts, reference, "from {start}, reversed {reversed}");
            }
        }
    }

    #[test]
    fn any_quad_is_filled_the_same_from_any_corner_and_direction() {
        // Round 4 of PR 187: rounding made a convex quad crossed, and its
        // fill depended on the first corner. Under the winding rule every
        // quad, crossed ones included, covers the same pixels as a cycle:
        // checked on pseudo-random quads with corners on and off pixel
        // centres.
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (16 * SUB as u64)) as i64 - 2 * SUB
        };
        let mut crossed = 0;
        for _ in 0..300 {
            let quad = [
                [next(), next()],
                [next(), next()],
                [next(), next()],
                [next(), next()],
            ];
            let reference = coverage(12, 12, &|frame, shade| fill_quad(frame, quad, shade));
            let turns: Vec<bool> = (0..4)
                .map(|k| edge(quad[(k + 3) % 4], quad[k], quad[(k + 1) % 4]) > 0)
                .collect();
            crossed += usize::from(turns.iter().filter(|t| **t).count() == 2);
            for start in 0..4 {
                for reversed in [false, true] {
                    let mut corners: Vec<[i64; 2]> =
                        (0..4).map(|i| quad[(start + i) % 4]).collect();
                    if reversed {
                        corners.reverse();
                    }
                    let corners = [corners[0], corners[1], corners[2], corners[3]];
                    let counts = coverage(12, 12, &|frame, shade| fill_quad(frame, corners, shade));
                    assert_eq!(counts, reference, "{quad:?} from {start}, {reversed}");
                }
            }
        }
        assert!(crossed > 0, "some quads are crossed");
    }

    #[test]
    fn a_triangle_and_a_quad_share_an_edge_like_two_quads() {
        // #188 (round 5 of PR 187): the triangle and the quad used opposite
        // tie rules, so a sample on their shared edge was drawn by neither,
        // or by both. One rule now: exactly one, either side.
        for (quad, triangle) in [
            (
                [[8, 8], [24, 8], [24, 56], [8, 56]],
                [[24, 8], [56, 24], [24, 56]],
            ),
            (
                [[24, 8], [56, 8], [56, 56], [24, 56]],
                [[24, 8], [24, 56], [8, 24]],
            ),
        ] {
            let counts = coverage(4, 4, &|frame, shade| {
                fill_quad(frame, quad, shade);
                fill_triangle(frame, triangle, shade);
            });
            // Pixel (1, 1) has its centre (24, 24) on the shared edge.
            assert_eq!(counts[4 + 1], 1, "{quad:?} {triangle:?}");
            assert!(counts.iter().all(|count| *count <= 1), "{counts:?}");
        }
    }

    #[test]
    fn a_fallback_train_carries_its_reason_badge_at_z2_and_z3() {
        use client_core::scene::{build, Fallback, SceneInput, TrainInput};
        let frame = |px_per_cell: u32, fallback: Option<Fallback>| {
            let camera = Camera::new([0.0, 0.0], px_per_cell, 64, 64).expect("camera");
            let scene = build(&SceneInput {
                trains: vec![TrainInput {
                    lengths: Vec::new(),
                    id: 1,
                    centre_line: vec![[-40.0, 0.0], [40.0, 0.0]],
                    fraction: 0.5,
                    head_distance: None,
                    vehicles: 2,
                    fallback,
                }],
                ..SceneInput::default()
            });
            render(&scene, &camera).rgba
        };
        let positions = |rgba: &[u8], colour: Rgb| -> Vec<usize> {
            rgba.chunks(4)
                .enumerate()
                .filter(|(_, pixel)| pixel[..3] == colour)
                .map(|(index, _)| index)
                .collect()
        };
        let reasons = [
            Fallback::NoSharedEdge,
            Fallback::NotConvex,
            Fallback::AnchorOutside,
        ];
        let colours = reasons.map(palette::fallback);
        assert!(
            colours[0] != colours[1] && colours[1] != colours[2] && colours[0] != colours[2],
            "one colour per reason"
        );
        for px_per_cell in [32, 64] {
            // Each reason draws its own glyph in its own colour and nothing
            // in the others': the badge names the reason by shape and by
            // colour (rounds 1 and 2 of PR 190).
            let mut shapes = Vec::new();
            for (reason, own) in reasons.iter().zip(colours) {
                let rgba = frame(px_per_cell, Some(*reason));
                for colour in colours.iter().filter(|colour| **colour != own) {
                    assert!(positions(&rgba, *colour).is_empty(), "{reason:?}");
                }
                let drawn = positions(&rgba, own);
                let glyph = (-2..=2i64)
                    .flat_map(|dy| (-2..=2i64).map(move |dx| (dx, dy)))
                    .filter(|&(dx, dy)| fallback_glyph(*reason, dx, dy))
                    .count();
                assert_eq!(drawn.len(), glyph, "{reason:?}");
                // The shape relative to its own first pixel.
                let shape: Vec<(i64, i64)> = drawn
                    .iter()
                    .map(|index| {
                        let (x, y) = ((index % 64) as i64, (index / 64) as i64);
                        (x - (drawn[0] % 64) as i64, y - (drawn[0] / 64) as i64)
                    })
                    .collect();
                shapes.push(shape);
            }
            assert!(
                shapes[0] != shapes[1] && shapes[1] != shapes[2] && shapes[0] != shapes[2],
                "one shape per reason"
            );
            let plain = frame(px_per_cell, None);
            assert!(colours
                .iter()
                .all(|colour| positions(&plain, *colour).is_empty()));
        }
    }

    /// The WCAG 2 contrast ratio of two sRGB colours.
    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let luminance = |colour: Rgb| {
            let linear = |channel: u8| {
                let c = f64::from(channel) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(colour[0]) + 0.7152 * linear(colour[1]) + 0.0722 * linear(colour[2])
        };
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn a_fallback_badge_keeps_its_contrast_over_terrain() {
        // Round 4 of PR 190: drawn straight over land the glyphs measured
        // 1.06:1 to 2.09:1, under the design's 4.5:1 (section 7). Over
        // land, every glyph pixel now sits in its black backing.
        use client_core::scene::{build, Fallback, SceneInput, TerrainInput, TrainInput};
        for reason in [
            Fallback::NoSharedEdge,
            Fallback::NotConvex,
            Fallback::AnchorOutside,
        ] {
            let colour = palette::fallback(reason);
            assert!(
                contrast(colour, palette::BADGE_BACKING) >= 4.5,
                "{reason:?}"
            );
            for px_per_cell in [32, 64] {
                let camera = Camera::new([92.0, 92.0], px_per_cell, 96, 96).expect("camera");
                let scene = build(&SceneInput {
                    terrain: Some(TerrainInput {
                        rows: 4,
                        cols: 4,
                        heights: vec![10.0; 16],
                        water: None,
                    }),
                    trains: vec![TrainInput {
                        lengths: Vec::new(),
                        id: 1,
                        centre_line: vec![[52.0, 92.0], [132.0, 92.0]],
                        fraction: 0.5,
                        head_distance: None,
                        vehicles: 2,
                        fallback: Some(reason),
                    }],
                    ..SceneInput::default()
                });
                let frame = render(&scene, &camera);
                let at = |x: i64, y: i64| {
                    let index = ((y * 96 + x) * 4) as usize;
                    [
                        frame.rgba[index],
                        frame.rgba[index + 1],
                        frame.rgba[index + 2],
                    ]
                };
                let glyph: Vec<(i64, i64)> = (0..96)
                    .flat_map(|y| (0..96).map(move |x| (x, y)))
                    .filter(|&(x, y)| at(x, y) == colour)
                    .collect();
                let xs = glyph.iter().map(|p| p.0);
                let ys = glyph.iter().map(|p| p.1);
                let (cx, cy) = (
                    (xs.clone().min().unwrap() + xs.max().unwrap()) / 2,
                    (ys.clone().min().unwrap() + ys.max().unwrap()) / 2,
                );
                // Land is drawn around the badge, so it is over terrain.
                assert!(
                    (0..96).any(|y| (0..96).any(|x| at(x, y) != palette::BACKGROUND
                        && at(x, y) != colour
                        && at(x, y) != palette::BADGE_BACKING
                        && at(x, y) != palette::LOCOMOTIVE
                        && at(x, y) != palette::CAR)),
                    "terrain drawn"
                );
                for dy in -3..=3i64 {
                    for dx in -3..=3i64 {
                        let expected =
                            if dx.abs() <= 2 && dy.abs() <= 2 && fallback_glyph(reason, dx, dy) {
                                colour
                            } else {
                                palette::BADGE_BACKING
                            };
                        assert_eq!(at(cx + dx, cy + dy), expected, "{reason:?} {dx} {dy}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_bent_locomotive_counts_all_its_quads_before_the_head_dot() {
        // Round 1 of PR 190: a locomotive is several quads when it spans a
        // bend. Here its first quad (half a unit before the bend) covers no pixel
        // centre and its others do, so no head dot is drawn: every
        // locomotive pixel is one of its quads'.
        use client_core::scene::{build, SceneInput, TrainInput};
        let camera = Camera::new([1.0, 12.0], 32, 64, 64).expect("camera");
        let scene = build(&SceneInput {
            trains: vec![TrainInput {
                lengths: Vec::new(),
                id: 1,
                centre_line: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 23.5]],
                fraction: 1.0,
                head_distance: None,
                vehicles: 1,
                fallback: None,
            }],
            ..SceneInput::default()
        });
        let Item::Train { vehicles, .. } = &scene.items[0] else {
            panic!("a train")
        };
        let covered = |quads: &[[FixedPoint; 4]]| {
            let mut mask = vec![false; 64 * 64];
            let mut frame = Frame::new(64, 64, palette::BACKGROUND);
            let cell = std::cell::RefCell::new(&mut mask);
            for quad in quads {
                fill_quad(
                    &mut frame,
                    quad.map(|point| camera.project(point)),
                    &|x, y| {
                        cell.borrow_mut()[(y * 64 + x) as usize] = true;
                        None
                    },
                );
            }
            mask
        };
        assert_eq!(vehicles[0].len(), 2);
        assert!(
            covered(&vehicles[0][..1]).iter().all(|c| !c),
            "first quad covers none"
        );
        let mask = covered(&vehicles[0]);
        assert!(mask.iter().any(|c| *c));
        let frame = render(&scene, &camera);
        for (index, pixel) in frame.rgba.chunks(4).enumerate() {
            if pixel[..3] == palette::LOCOMOTIVE {
                assert!(mask[index], "pixel {index} outside the locomotive");
            }
        }
    }

    #[test]
    fn quads_sharing_an_edge_draw_each_pixel_once() {
        // A square cut by a vertical, a horizontal and a slanted edge, its
        // corners on pixel centres so samples fall exactly on every edge:
        // the halves together draw each pixel of the whole exactly once.
        let p = |x: i64, y: i64| [x * SUB + SUB / 2, y * SUB + SUB / 2];
        let whole = coverage(12, 12, &|frame, shade| {
            fill_quad(frame, [p(1, 1), p(9, 1), p(9, 9), p(1, 9)], shade)
        });
        for halves in [
            [
                [p(1, 1), p(5, 1), p(5, 9), p(1, 9)],
                [p(5, 1), p(9, 1), p(9, 9), p(5, 9)],
            ],
            [
                [p(1, 1), p(9, 1), p(9, 5), p(1, 5)],
                [p(1, 5), p(9, 5), p(9, 9), p(1, 9)],
            ],
            [
                [p(1, 1), p(7, 1), p(3, 9), p(1, 9)],
                [p(7, 1), p(9, 1), p(9, 9), p(3, 9)],
            ],
        ] {
            let counts = coverage(12, 12, &|frame, shade| {
                for half in halves {
                    fill_quad(frame, half, shade);
                }
            });
            assert_eq!(counts, whole, "{halves:?}");
        }
    }

    #[test]
    fn a_train_at_the_start_of_its_line_stays_visible() {
        // Round 3 of PR 187: a head under a vehicle's length along its line
        // drew nothing at Z2 and Z3.
        use client_core::scene::{build, SceneInput, TrainInput};
        for px_per_cell in [8, 32, 64] {
            let camera = Camera::new([0.0, 0.0], px_per_cell, 96, 96).expect("camera");
            // Round 4: fractions just past 0 gave a locomotive too short to
            // reach a pixel centre, and no dot.
            for fraction in [0.0, 0.0001, 0.001, 0.01, 0.05, 0.1, 0.2, 0.25, 1.0] {
                let scene = build(&SceneInput {
                    trains: vec![TrainInput {
                        lengths: Vec::new(),
                        id: 1,
                        centre_line: vec![[-46.0, 0.0], [46.0, 0.0]],
                        fraction,
                        head_distance: None,
                        vehicles: 1,
                        fallback: None,
                    }],
                    ..SceneInput::default()
                });
                let frame = render(&scene, &camera);
                let blue = frame
                    .rgba
                    .chunks(4)
                    .filter(|pixel| pixel[..3] == palette::LOCOMOTIVE)
                    .count();
                assert!(blue > 0, "zoom {px_per_cell}, fraction {fraction}");
            }
        }
    }

    #[test]
    fn badges_stay_on_their_footprint() {
        // Round 2 of PR 187: a footprint wholly off the frame drew badges
        // on empty ground. Badge pixels are now a subset of the footprint's
        // own fill, for a large, a small rotated and an off-frame one.
        use client_core::scene::{build, FootprintInput, SceneInput};
        let camera = Camera::new([0.0, 0.0], 64, 32, 32).expect("camera");
        for (centre, heading, half, expect_badges) in [
            ([0.0, 0.0], 0.0, [8.0, 6.0], true),
            ([2.0, -1.0], 0.7, [1.6, 1.0], true),
            ([27.0, 0.0], 0.0, [1.0, 1.0], false),
        ] {
            let scene = build(&SceneInput {
                footprints: vec![FootprintInput {
                    slot: 1,
                    kind: BuildingKind::Building,
                    centre,
                    heading,
                    half_extent: half,
                    orientation: Orientation::Declared,
                    extent: Extent::Decoded,
                }],
                ..SceneInput::default()
            });
            let frame = render(&scene, &camera);
            let Item::Footprint { corners, .. } = &scene.items[0] else {
                panic!("a footprint")
            };
            let corners = corners.map(|p| camera.project(p));
            let covered = coverage(32, 32, &|frame, shade| fill_quad(frame, corners, shade));
            let mut badges = 0;
            for y in 0..32 {
                for x in 0..32 {
                    let pixel = frame.pixel(x, y);
                    if pixel == palette::BADGE_DECLARED || pixel == palette::BADGE_CONFIRMED {
                        badges += 1;
                        assert_eq!(covered[(y * 32 + x) as usize], 1, "{centre:?}: ({x}, {y})");
                    }
                }
            }
            assert_eq!(badges > 0, expect_badges, "{centre:?}: {badges}");
            if half[0] > 4.0 {
                // Round 3 of PR 187: with room for both, each badge is
                // whole: the declared orientation grey on the left, the
                // decoded extent green on the right.
                let count = |colour: Rgb| {
                    frame
                        .rgba
                        .chunks(4)
                        .filter(|pixel| pixel[..3] == colour)
                        .count()
                };
                assert_eq!(count(palette::BADGE_DECLARED), 9);
                assert_eq!(count(palette::BADGE_CONFIRMED), 9);
                let [cx, cy] = camera
                    .project(fixed_point(centre))
                    .map(|v| v.div_euclid(SUB));
                assert_eq!(
                    frame.pixel(cx as u32 - 2, cy as u32),
                    palette::BADGE_DECLARED
                );
                assert_eq!(
                    frame.pixel(cx as u32 + 2, cy as u32),
                    palette::BADGE_CONFIRMED
                );
            }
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
        draw_terrain(&mut frame, &camera, &terrain, &[]);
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
