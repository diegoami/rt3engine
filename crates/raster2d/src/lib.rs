//! `raster2d`: draws a [`Scene`] into an RGBA frame with **integer
//! arithmetic only** (milestone 9 claim C4, #186; design section 1,
//! *Layers*, and section 2). The scene's fixed-point coordinates are
//! projected to 1/16-pixel steps with integer division, triangles are filled
//! with integer edge functions under one tie rule, and lines are integer
//! Bresenham lines; no floating point is used here. The same scene therefore
//! gives the same frame, and the same [`frame_hash`], on every platform.
//!
//! Painter order (design section 2, item 8): terrain, water, track,
//! footprints, trains; the scene already orders the items within a kind.
//! Labels and overlays are later slices.

use client_core::scene::{
    fixed_point, Extent, FixedPoint, Item, Orientation, Scene, TerrainLayer, CELL_UNITS,
    FIXED_PER_UNIT,
};
use client_core::WorldPoint;

/// Subpixel steps per pixel.
pub const SUB: i64 = 16;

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
    pub const LOCOMOTIVE: Rgb = [40, 56, 160];
    pub const CAR: Rgb = [240, 200, 48];
}

/// Where the frame looks: the world point at its centre (fixed point), the
/// zoom in pixels per terrain cell, and its size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Camera {
    pub centre: FixedPoint,
    pub px_per_cell: i64,
    pub width: u32,
    pub height: u32,
}

impl Camera {
    /// A camera at a world centre; the centre is rounded to fixed point.
    pub fn new(centre: WorldPoint, px_per_cell: u32, width: u32, height: u32) -> Camera {
        Camera {
            centre: fixed_point(centre),
            px_per_cell: i64::from(px_per_cell),
            width,
            height,
        }
    }

    /// A world point in subpixels on the north-up screen (design section 2:
    /// `sx = (x − x₀)·k`, `sy = (z₀ − z)·k`, the centre at the frame's
    /// middle), rounded down.
    pub fn project(&self, point: FixedPoint) -> [i64; 2] {
        let denominator = CELL_UNITS * FIXED_PER_UNIT;
        let scale = |delta: i64| (delta * self.px_per_cell * SUB).div_euclid(denominator);
        [
            scale(point[0] - self.centre[0]) + i64::from(self.width) * SUB / 2,
            scale(self.centre[1] - point[1]) + i64::from(self.height) * SUB / 2,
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
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for _ in 0..width as usize * height as usize {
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

/// The edge function of `p` against the directed edge `a → b`.
fn edge(a: [i64; 2], b: [i64; 2], p: [i64; 2]) -> i128 {
    i128::from(b[0] - a[0]) * i128::from(p[1] - a[1])
        - i128::from(b[1] - a[1]) * i128::from(p[0] - a[0])
}

/// The tie rule for a sample exactly on an edge: it belongs to the edge
/// only for one of the two directions an edge can be traversed in. Two
/// triangles of the same winding traverse a shared edge in opposite
/// directions, so a sample on it is drawn exactly once.
fn owns_ties(a: [i64; 2], b: [i64; 2]) -> bool {
    let d = [b[0] - a[0], b[1] - a[1]];
    d[1] > 0 || (d[1] == 0 && d[0] < 0)
}

/// Fills a screen triangle (subpixel corners): every pixel whose centre is
/// inside, or on an edge that owns ties, gets `shade(x, y)` unless it returns
/// `None`. A degenerate triangle draws nothing.
pub fn fill_triangle(
    frame: &mut Frame,
    corners: [[i64; 2]; 3],
    shade: &dyn Fn(i64, i64) -> Option<Rgb>,
) {
    let [a, mut b, mut c] = corners;
    let area = edge(a, b, c);
    if area == 0 {
        return;
    }
    if area < 0 {
        std::mem::swap(&mut b, &mut c);
    }
    let min = |i: usize| a[i].min(b[i]).min(c[i]);
    let max = |i: usize| a[i].max(b[i]).max(c[i]);
    let x0 = (min(0).div_euclid(SUB) - 1).max(0);
    let y0 = (min(1).div_euclid(SUB) - 1).max(0);
    let x1 = (max(0).div_euclid(SUB) + 1).min(i64::from(frame.width) - 1);
    let y1 = (max(1).div_euclid(SUB) + 1).min(i64::from(frame.height) - 1);
    let edges = [(a, b), (b, c), (c, a)];
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = [x * SUB + SUB / 2, y * SUB + SUB / 2];
            let inside = edges.iter().all(|&(from, to)| {
                let value = edge(from, to, p);
                value > 0 || (value == 0 && owns_ties(from, to))
            });
            if inside {
                if let Some(colour) = shade(x, y) {
                    frame.set(x, y, colour);
                }
            }
        }
    }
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

/// An integer Bresenham line between two subpixel points' pixels; `on`
/// decides, by step count from the start, whether a step is drawn (a dash
/// pattern).
pub fn line(
    frame: &mut Frame,
    from: [i64; 2],
    to: [i64; 2],
    colour: Rgb,
    on: &dyn Fn(i64) -> bool,
) {
    let [mut x, mut y] = [from[0].div_euclid(SUB), from[1].div_euclid(SUB)];
    let [x1, y1] = [to[0].div_euclid(SUB), to[1].div_euclid(SUB)];
    let dx = (x1 - x).abs();
    let dy = -(y1 - y).abs();
    let sx = if x < x1 { 1 } else { -1 };
    let sy = if y < y1 { 1 } else { -1 };
    let mut error = dx + dy;
    let mut step = 0;
    loop {
        if on(step) {
            frame.set(x, y, colour);
        }
        if x == x1 && y == y1 {
            break;
        }
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x += sx;
        }
        if twice <= dx {
            error += dx;
            y += sy;
        }
        step += 1;
    }
}

fn solid(colour: Rgb) -> impl Fn(i64, i64) -> Option<Rgb> {
    move |_, _| Some(colour)
}

/// The declared shading of a land triangle: brighter when it faces
/// north-west. `gx` and `gz` are its height rise across one cell along
/// world `x` and `z`, in fixed-point height steps.
fn land_shade(gx: i64, gz: i64) -> Rgb {
    let level = (176 + (gx - gz) / 2).clamp(80, 255);
    palette::LAND.map(|channel| (i64::from(channel) * level / 176).clamp(0, 255) as u8)
}

fn draw_terrain(frame: &mut Frame, camera: &Camera, terrain: &TerrainLayer) {
    let at = |r: usize, c: usize| r * terrain.cols + c;
    let corner = |r: usize, c: usize| {
        camera.project([
            c as i64 * CELL_UNITS * FIXED_PER_UNIT,
            r as i64 * CELL_UNITS * FIXED_PER_UNIT,
        ])
    };
    // Each cell's two triangles, split along (r, c)–(r + 1, c + 1) as the
    // decoded sampler splits it: the upper one through (r, c + 1), the lower
    // one through (r + 1, c).
    let mut water = Vec::new();
    for r in 0..terrain.rows - 1 {
        for c in 0..terrain.cols - 1 {
            let (a, b, d, e) = (at(r, c), at(r, c + 1), at(r + 1, c), at(r + 1, c + 1));
            let h = &terrain.heights;
            for (corners, side, gx, gz) in [
                (
                    [corner(r, c), corner(r, c + 1), corner(r + 1, c + 1)],
                    b,
                    h[b] - h[a],
                    h[e] - h[b],
                ),
                (
                    [corner(r, c), corner(r + 1, c), corner(r + 1, c + 1)],
                    d,
                    h[e] - h[d],
                    h[d] - h[a],
                ),
            ] {
                if [a, side, e].iter().any(|&index| terrain.water[index]) {
                    water.push(corners);
                } else {
                    fill_triangle(frame, corners, &solid(land_shade(gx, gz)));
                }
            }
        }
    }
    for corners in water {
        fill_triangle(frame, corners, &solid(palette::WATER));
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

fn draw_item(frame: &mut Frame, camera: &Camera, item: &Item) {
    let project = |points: &[FixedPoint]| -> Vec<[i64; 2]> {
        points.iter().map(|point| camera.project(*point)).collect()
    };
    match item {
        Item::SavedPiece { quad, .. } => {
            fill_convex(frame, &project(quad), &solid(palette::SAVED_TRACK));
        }
        Item::PlayerTrack { centre, band, .. } => {
            // Declared style: a hatched band and a centre line.
            let hatch =
                |x: i64, y: i64| ((x - y).rem_euclid(6) < 2).then_some(palette::PLAYER_TRACK);
            for quad in band {
                fill_convex(frame, &project(quad), &hatch);
            }
            let points = project(centre);
            for pair in points.windows(2) {
                line(frame, pair[0], pair[1], palette::PLAYER_TRACK, &|_| true);
            }
        }
        Item::Footprint {
            corners,
            notch,
            orientation,
            extent,
            ..
        } => {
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
        }
        Item::Train { vehicles, .. } => {
            for (index, quad) in vehicles.iter().enumerate() {
                let colour = if index == 0 {
                    palette::LOCOMOTIVE
                } else {
                    palette::CAR
                };
                fill_convex(frame, &project(quad), &solid(colour));
            }
        }
    }
}

/// Draws the scene: terrain, water, then the items in the scene's order.
pub fn render(scene: &Scene, camera: &Camera) -> Frame {
    let mut frame = Frame::new(camera.width, camera.height, palette::BACKGROUND);
    if let Some(terrain) = &scene.terrain {
        draw_terrain(&mut frame, camera, terrain);
    }
    for item in &scene.items {
        draw_item(&mut frame, camera, item);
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

    /// A frame where each pixel records how many times it was drawn.
    fn coverage(width: u32, height: u32, triangles: &[[[i64; 2]; 3]]) -> Vec<u32> {
        let counts = std::cell::RefCell::new(vec![0u32; (width * height) as usize]);
        let mut frame = Frame::new(width, height, [0, 0, 0]);
        for corners in triangles {
            fill_triangle(&mut frame, *corners, &|x, y| {
                counts.borrow_mut()[(y as u32 * width + x as u32) as usize] += 1;
                None
            });
        }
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
            let counts = coverage(12, 12, &triangles);
            assert!(counts.iter().all(|count| *count <= 1), "{counts:?}");
            // The union is the square with two of its four sides: 8 × 8 + …
            // at least the interior 7 × 7 is covered.
            for y in 2..9 {
                for x in 2..9 {
                    assert_eq!(counts[(y * 12 + x) as usize], 1, "({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn a_degenerate_triangle_draws_nothing() {
        let counts = coverage(8, 8, &[[[16, 16], [64, 64], [112, 112]]]);
        assert!(counts.iter().all(|count| *count == 0));
    }

    #[test]
    fn projection_is_integer_and_north_up_at_each_zoom() {
        for px_per_cell in [1, 2, 8, 32, 64] {
            let camera = Camera::new([920.0, 920.0], px_per_cell, 100, 80);
            assert_eq!(camera.project(fixed_point([920.0, 920.0])), [800, 640]);
            // One cell east is px_per_cell pixels right; one north is up.
            let k = i64::from(px_per_cell) * SUB;
            assert_eq!(camera.project(fixed_point([1012.0, 920.0])), [800 + k, 640]);
            assert_eq!(camera.project(fixed_point([920.0, 1012.0])), [800, 640 - k]);
            // A point one fixed step west rounds down.
            let west = camera.project([
                fixed_point([920.0, 920.0])[0] - 1,
                fixed_point([920.0, 920.0])[1],
            ]);
            assert_eq!(west[0], 799);
        }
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
