//! The z-buffered triangle rasteriser: clipping, a depth buffer and flat
//! shading, all in integer arithmetic.
//!
//! A triangle reaches it as three projected vertices ([`Vertex`]): screen
//! subpixels (1/16 pixel, as in `raster2d`) and a depth in 1/256 world
//! units, larger farther from the camera. It is clipped to the frame grown
//! by a margin, so work is bounded by the frame and nothing visible is lost;
//! then its pixels are found by edge functions sampled at pixel centres,
//! and a pixel is drawn when its interpolated depth is less than the one
//! kept there.
//!
//! **Depth.** A face's depth is an affine function of the screen, so it is
//! carried along each row by one add a pixel from a per-triangle gradient
//! in fixed point ([`GRAD_BITS`] fractional bits). The error is a tiny
//! fraction of a depth unit, far below the whole units that separate the
//! surfaces the view stacks; which of two touching faces takes their common
//! pixel is of no consequence, and it is the same everywhere. A triangle
//! whose gradient would not fit 64 bits (a sliver seen edge on, a very far
//! world) takes an exact path instead, dividing at each pixel.
//!
//! **Winding.** The builder lists every face it wants seen from one side
//! the same way round, and the rasteriser draws only that winding: a
//! triangle whose screen corners turn the other way is a back face and is
//! skipped. Which way round is the builder's convention
//! ([`crate::mesh`]); here it is only the sign of the screen area.

use client_core::scene::{Texture, TextureLevel, TEXTURE_FIXED_PER_UNIT};
use raster2d::{Frame, Rgb, SUB};

use crate::painted::Sheet;
use crate::Camera3;

/// The largest subpixel coordinate the rasteriser works with (2⁴⁰, as in
/// `raster2d`); a projection beyond it is clamped.
pub const COORDINATE_LIMIT: i64 = 1 << 40;

/// The clip margin in pixels (declared): triangles are clipped to the frame
/// grown by this on every side.
pub const CLIP_MARGIN_PX: i64 = 64;

/// The fractional bits of the depth a pixel keeps: a depth in 1/256 world
/// units scaled by 2²⁰.
pub const GRAD_BITS: u32 = 20;

/// A projected vertex: screen subpixels from the top-left corner, and
/// depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Vertex {
    pub sx: i64,
    pub sy: i64,
    pub depth: i64,
}

/// The declared shading: ambient and diffuse parts of 32, and the direction
/// the light comes from (toward the light), west, above and north — the
/// direction the 2D terrain shading comes from.
const AMBIENT: f64 = 14.0;
const DIFFUSE: f64 = 18.0;
const LIGHT: [i128; 3] = [-5, 6, 5];

/// The shade of a surface with outward `normal`, in any units: a level of
/// 32. A zero normal is fully lit.
pub(crate) fn level(normal: [i128; 3]) -> i128 {
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]) as f64;
    let dot = normal[0] * LIGHT[0] + normal[1] * LIGHT[1] + normal[2] * LIGHT[2];
    let light = (LIGHT[0] * LIGHT[0] + LIGHT[1] * LIGHT[1] + LIGHT[2] * LIGHT[2]) as f64;
    let cosine = if length > 0.0 {
        (dot as f64 / (length.sqrt() * light.sqrt())).clamp(0.0, 1.0)
    } else {
        1.0
    };
    (AMBIENT + DIFFUSE * cosine).round() as i128
}

/// The light on models that stand on a map's painted ground: from the south
/// west, as the sun of the original goes through the south, so that the walls
/// the view looks at are in it. Declared, as the parts of 32 are.
pub(crate) const SUN: [f64; 3] = [-0.52, 0.68, -0.52];
const SUN_AMBIENT: f64 = 18.0;
const SUN_DIFFUSE: f64 = 16.0;

/// [`level`] under that light.
pub(crate) fn sunlit(normal: [i128; 3]) -> i128 {
    let normal = normal.map(|part| part as f64);
    let length = |of: [f64; 3]| of.iter().map(|part| part * part).sum::<f64>().sqrt();
    let toward: f64 = normal.iter().zip(SUN).map(|(part, sun)| part * sun).sum();
    let size = length(normal) * length(SUN);
    let cosine = if size > 0.0 { toward / size } else { 1.0 };
    (SUN_AMBIENT + SUN_DIFFUSE * cosine.max(0.0))
        .round()
        .min(32.0) as i128
}

/// `base` brought to a `level` of 32.
fn shade(base: Rgb, level: i128) -> Rgb {
    base.map(|channel| ((i128::from(channel) * level) / 32) as u8)
}

/// Shades `base` by an outward surface `normal`, in any units. A zero
/// normal leaves the colour as it is.
pub fn shaded(base: Rgb, normal: [i128; 3]) -> Rgb {
    shade(base, level(normal))
}

/// Some whole rows of a frame, one below the other, with their depths. What is
/// drawn into them is what drawing into the whole frame puts there: each value
/// starts where it would for the frame, and is stepped to the band's first row.
pub(crate) struct Band<'a> {
    /// The whole frame's size.
    pub width: u32,
    pub height: u32,
    /// Its first row in the frame, and the one after its last.
    pub rows: [i64; 2],
    pub rgba: &'a mut [u8],
    pub depth: &'a mut [i64],
    /// Leaves every other pixel as it is, so that what is drawn is seen
    /// through.
    pub sieve: bool,
}

/// A face as it is to be drawn.
enum Face<'a> {
    Flat([Vertex; 3], Rgb),
    Textured([Textured; 3], &'a Texture, i128),
    Painted([Textured; 3]),
}

/// A face with the rows it reaches from and to, and whether it is seen through.
type Listed<'a> = (Face<'a>, [i64; 2], bool);

/// A placed model whose faces are still to be found: its corners in the world,
/// its faces and their places on the texture.
pub(crate) struct Placed<'a> {
    pub positions: &'a [[i64; 3]],
    pub faces: &'a [[u32; 3]],
    pub uv: &'a [[[i64; 2]; 3]],
    pub texture: &'a Texture,
    /// The light on a face, by its corners in the world.
    pub light: fn([[i64; 3]; 3]) -> i128,
}

/// A part of what is to be drawn.
enum Part<'a> {
    Faces(Vec<Listed<'a>>),
    Model(Placed<'a>, bool),
}

/// What is to be drawn into a frame, in its order: listed first, and then
/// drawn in bands by all the processor's cores.
pub(crate) struct Target<'a> {
    width: u32,
    height: u32,
    parts: Vec<Part<'a>>,
    /// Whether what is listed next is seen through ([`Band::sieve`]).
    pub sieve: bool,
    /// Whether models stand in the light of [`sunlit`].
    pub sun: bool,
    /// The faces as they are in the world, for another renderer, in place of
    /// all of the above.
    pub solids: Option<Vec<Solid>>,
    /// Track as strips of the original's sheet, where that is wanted in place of the
    /// declared bed, sleepers, rails and ends.
    pub strips: Option<Strips>,
}

/// Track that is laid with the original's sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Strips {
    pub faces: Vec<Strip>,
    pub stops: Vec<Stop>,
}

/// What of the sheet a strip has. They lie over each other in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Gravel,
    Sleepers,
    Rails,
    /// The wire over electric track, which stands upright.
    Wire,
}

/// A face of a strip of track, seen from above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    /// In the scene's fixed point, `[x, height, z]`.
    pub corners: [[i64; 3]; 3],
    pub layer: Layer,
    /// Where each corner is on the sheet: across it, 0 to 1, and along the track, in
    /// lengths of the layer's piece.
    pub on: [[f32; 2]; 3],
    /// The colour the sheet is tinted with, white leaving it as it is but for the light;
    /// without one it is lit as all else.
    pub tint: Option<Rgb>,
}

/// A part of the track no longer than a piece, for its tint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// Whether it is only being drawn.
    pub draft: bool,
    /// Whether it is another company's, or was on the map.
    pub others: bool,
    pub double: bool,
    /// Its ends, `[x, height, z]` in world units.
    pub ends: [[f64; 3]; 2],
}

/// Says how each part of the track is tinted.
pub type Tints<'a> = &'a dyn Fn(&Stretch) -> Option<Rgb>;

/// An end of the track that meets nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    /// `[x, height of the bank's top, z]` in world units.
    pub at: [f64; 3],
    /// The way the track goes on to it.
    pub along: [f64; 2],
    pub double: bool,
}

/// A face of one colour in the world, its light in it: seen from the side its
/// winding turns to ([`Camera3::facing`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Solid {
    /// In the scene's fixed point, `[x, height, z]`.
    pub corners: [[i64; 3]; 3],
    pub colour: Rgb,
    /// Whether it is seen through, as a train that is taken aside is.
    pub sieve: bool,
}

/// How many bands a frame is cut in for each core: more than one, for one band
/// may hold a town and another the sea.
const BANDS_A_CORE: usize = 4;

/// How many cores there are to draw with.
pub(crate) fn cores() -> usize {
    std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(16)
}

impl<'a> Target<'a> {
    pub fn new(width: u32, height: u32, sun: bool) -> Target<'a> {
        Target {
            width,
            height,
            parts: Vec::new(),
            sieve: false,
            sun,
            solids: None,
            strips: None,
        }
    }

    /// Lists a face, but for one that draws nothing.
    fn list(&mut self, face: Face<'a>, corners: [Vertex; 3]) {
        let Some(rows) = reached(corners, self.width, self.height) else {
            return;
        };
        let listed = (face, rows, self.sieve);
        match self.parts.last_mut() {
            Some(Part::Faces(faces)) => faces.push(listed),
            _ => self.parts.push(Part::Faces(vec![listed])),
        }
    }

    pub fn triangle(&mut self, corners: [Vertex; 3], colour: Rgb) {
        self.list(Face::Flat(corners, colour), corners);
    }

    pub fn painted(&mut self, corners: [Textured; 3]) {
        let face = Face::Painted(corners);
        self.list(face, corners.map(|corner| corner.vertex));
    }

    /// Lists all the faces of a model.
    pub fn model(&mut self, model: Placed<'a>) {
        if self.solids.is_some() {
            return;
        }
        self.parts.push(Part::Model(model, self.sieve));
    }

    /// The faces of the models, for each of the parts in turn.
    fn found(&self, camera: &Camera3, cores: usize) -> Vec<Vec<Listed<'a>>> {
        let faces = |part: &Part<'a>| match part {
            Part::Faces(_) => Vec::new(),
            Part::Model(model, sieve) => self.faces_of(model, *sieve, camera),
        };
        let models = self
            .parts
            .iter()
            .filter(|part| matches!(part, Part::Model(..)));
        if cores <= 1 || models.count() < 2 * cores {
            return self.parts.iter().map(faces).collect();
        }
        let share = self.parts.len().div_ceil(cores);
        std::thread::scope(|scope| {
            let at_work: Vec<_> = (self.parts.chunks(share))
                .map(|parts| scope.spawn(|| parts.iter().map(faces).collect::<Vec<_>>()))
                .collect();
            let done = at_work.into_iter().map(|one| one.join());
            done.flat_map(|one| one.expect("a model's faces")).collect()
        })
    }

    fn faces_of(&self, model: &Placed<'a>, sieve: bool, camera: &Camera3) -> Vec<Listed<'a>> {
        let seen: Vec<Vertex> = (model.positions.iter())
            .map(|point| camera.project(*point))
            .collect();
        let faces = model.faces.iter().zip(model.uv);
        let listed = faces.filter_map(|(face, uv)| {
            let vertices = face.map(|corner| seen[corner as usize]);
            let rows = reached(vertices, self.width, self.height)?;
            let corners = std::array::from_fn(|side| Textured {
                vertex: vertices[side],
                u: uv[side][0],
                v: uv[side][1],
            });
            let light = (model.light)(face.map(|corner| model.positions[corner as usize]));
            Some((Face::Textured(corners, model.texture, light), rows, sieve))
        });
        listed.collect()
    }

    /// Draws all that is listed as `camera` sees it, over `colour` and nothing
    /// else, and the painted faces from the `sheet`.
    pub fn draw(
        &self,
        camera: &Camera3,
        colour: Rgb,
        sheet: Option<&Sheet>,
        cores: usize,
    ) -> (Frame, Vec<i64>) {
        let pixels = self.width as usize * self.height as usize;
        let mut frame = Frame {
            width: self.width,
            height: self.height,
            rgba: vec![0; pixels * 4],
        };
        let mut depth = vec![0; pixels];
        let found = self.found(camera, cores);
        let faces = self
            .parts
            .iter()
            .zip(&found)
            .flat_map(|(part, found)| match part {
                Part::Faces(faces) => faces,
                Part::Model(..) => found,
            });
        let rows = rows_of_a_band(self.height, cores) as i64;
        let count = (self.height as usize).div_ceil(rows.max(1) as usize);
        let mut by_band: Vec<Vec<&Listed>> = vec![Vec::new(); count];
        for face in faces {
            let [from, to] = face.1;
            let [from, to] = [from - 1, to + 2].map(|row| row.max(0) / rows);
            for band in by_band.iter_mut().take(to as usize + 1).skip(from as usize) {
                band.push(face);
            }
        }
        let beyond = [colour[0], colour[1], colour[2], 255];
        in_bands(&mut frame, &mut depth, cores, &|band| {
            band.rgba.as_chunks_mut::<4>().0.fill(beyond);
            band.depth.fill(i64::MAX);
            for face in &by_band[(band.rows[0] / rows) as usize] {
                band.face(face, sheet);
            }
        });
        (frame, depth)
    }

    /// Draws what is listed over a frame with these depths, which stay as they
    /// are: only the rows that something is in, and only their depths copied.
    pub fn draw_over(&self, camera: &Camera3, frame: &mut Frame, depth: &[i64]) {
        let found = self.found(camera, 1);
        let faces: Vec<&Listed> = (self.parts.iter().zip(&found))
            .flat_map(|(part, found)| match part {
                Part::Faces(faces) => faces,
                Part::Model(..) => found,
            })
            .collect();
        let high = i64::from(self.height);
        let from = faces.iter().map(|(_, rows, _)| rows[0] - 1).min();
        let to = faces.iter().map(|(_, rows, _)| rows[1] + 2).max();
        let rows = [from, to].map(|row| row.unwrap_or(0).clamp(0, high));
        let [first, last] = rows.map(|row| row as usize * self.width as usize);
        if first >= last {
            return;
        }
        let mut band = Band {
            width: self.width,
            height: self.height,
            rows,
            rgba: &mut frame.rgba[first * 4..last * 4],
            depth: &mut depth[first..last].to_vec(),
            sieve: false,
        };
        for face in faces {
            band.face(face, None);
        }
    }
}

/// The rows of pixels a face reaches from and to; `None` for one that draws
/// nothing: outside the frame, or turned away where it is not to be clipped.
fn reached(corners: [Vertex; 3], width: u32, height: u32) -> Option<[i64; 2]> {
    let range = |values: [i64; 3]| {
        let [a, b, c] = values;
        [a.min(b).min(c), a.max(b).max(c)].map(|value| value.div_euclid(SUB))
    };
    let across = range(corners.map(|corner| corner.sx));
    let down = range(corners.map(|corner| corner.sy));
    let within = |[low, high]: [i64; 2], side: u32| high >= -1 && low <= i64::from(side);
    let [a, b, c] = corners;
    let away = || unclipped(corners, width, height) && edge(a, b, c.sx, c.sy) >= 0;
    (within(across, width) && within(down, height) && !away()).then_some(down)
}

/// How many rows each band has but the last.
fn rows_of_a_band(height: u32, cores: usize) -> usize {
    let bands = if cores > 1 { cores * BANDS_A_CORE } else { 1 };
    (height as usize).div_ceil(bands)
}

/// Cuts a frame and its depths in bands and has `cores` threads go over them.
pub(crate) fn in_bands(
    frame: &mut Frame,
    depth: &mut [i64],
    cores: usize,
    each: &(dyn Fn(&mut Band) + Sync),
) {
    let (width, height) = (frame.width, frame.height);
    let (wide, high) = (width as usize, height as usize);
    if wide == 0 || high == 0 {
        return;
    }
    let rows = rows_of_a_band(height, cores);
    let parts = frame.rgba.chunks_mut(rows * wide * 4);
    let parts = parts.zip(depth.chunks_mut(rows * wide)).enumerate();
    let bands = parts.map(|(nth, (rgba, depth))| Band {
        width,
        height,
        rows: [nth * rows, ((nth + 1) * rows).min(high)].map(|row| row as i64),
        rgba,
        depth,
        sieve: false,
    });
    if cores <= 1 {
        bands.for_each(|mut band| each(&mut band));
        return;
    }
    let waiting = std::sync::Mutex::new(bands);
    std::thread::scope(|scope| {
        for _ in 0..cores {
            scope.spawn(|| loop {
                let next = waiting.lock().map_or(None, |mut waiting| waiting.next());
                let Some(mut band) = next else {
                    return;
                };
                each(&mut band);
            });
        }
    });
}

/// Whether a pixel falls through the sieve.
fn sieved(x: i64, y: i64) -> bool {
    (x ^ y) & 1 == 1
}

/// Twice the signed area of `a → b → p` on the screen (y down): negative
/// when `p` is on the side a front face keeps its interior. The corners are
/// clipped, so the product fits 64 bits.
fn edge(a: Vertex, b: Vertex, px: i64, py: i64) -> i64 {
    (b.sx - a.sx) * (py - a.sy) - (b.sy - a.sy) * (px - a.sx)
}

/// Where the segment `a → b` meets the line on which `axis` (0 for x, 1
/// for y) is `limit`: what each value has at the meeting point follows from
/// what it has at the two ends, in proportion. The endpoints differ on
/// `axis`, since one is inside and one outside.
struct Crossing {
    span: i128,
    at: i128,
}

impl Crossing {
    /// The crossing of a segment whose `axis` coordinate is `from` at one
    /// end and `to` at the other, with the line at `limit`.
    fn between(from: i64, to: i64, limit: i64) -> Crossing {
        Crossing {
            span: i128::from(to - from),
            at: i128::from(limit) - i128::from(from),
        }
    }

    /// The value at the crossing of one that is `from` at the first end of
    /// the segment and `to` at the other.
    fn value(&self, from: i64, to: i64) -> i64 {
        let value = (i128::from(from) * self.span + i128::from(to - from) * self.at) / self.span;
        value.clamp(-i128::from(COORDINATE_LIMIT), i128::from(COORDINATE_LIMIT)) as i64
    }
}

/// Where the segment `a → b` crosses coordinate `limit` on `axis` (0 for
/// x, 1 for y); the other coordinate and the depth follow in proportion.
fn cross(a: Vertex, b: Vertex, axis: usize, limit: i64) -> Vertex {
    let coordinate = |v: Vertex| {
        if axis == 0 {
            v.sx
        } else {
            v.sy
        }
    };
    let crossing = Crossing::between(coordinate(a), coordinate(b), limit);
    let depth = crossing.value(a.depth, b.depth);
    if axis == 0 {
        Vertex {
            sx: limit,
            sy: crossing.value(a.sy, b.sy),
            depth,
        }
    } else {
        Vertex {
            sx: crossing.value(a.sx, b.sx),
            sy: limit,
            depth,
        }
    }
}

/// Of `count` samples in a row, the first that lies in a triangle and the one
/// after the last, by its edge functions at the row's first sample and what each
/// grows by from one to the next.
fn span(first: [i64; 3], steps: [i64; 3], count: i64) -> [i64; 2] {
    let (mut from, mut to) = (0, count);
    for (value, step) in first.into_iter().zip(steps) {
        match step {
            0 if value > 0 => return [0, 0],
            0 => {}
            1.. => to = to.min((-value).div_euclid(step) + 1),
            _ => from = from.max(ceil_div(value, -step)),
        }
    }
    let from = from.min(count);
    [from, to.max(from)]
}

/// Whether [`clip`] leaves these corners as they are.
fn unclipped(corners: [Vertex; 3], width: u32, height: u32) -> bool {
    let margin = CLIP_MARGIN_PX * SUB;
    let within =
        |value: i64, side: u32| (-margin..=i64::from(side) * SUB + margin).contains(&value);
    (corners.iter()).all(|corner| within(corner.sx, width) && within(corner.sy, height))
}

/// Clips a triangle to the frame grown by [`CLIP_MARGIN_PX`]: its corners
/// in order round what is left — three to six — or fewer than three when
/// nothing is. `coordinate` reads a corner's screen coordinate and `meet`
/// gives the corner where a side meets a clip edge.
fn clip<T: Copy>(
    corners: [T; 3],
    coordinate: impl Fn(&T, usize) -> i64,
    meet: impl Fn(&T, &T, usize, i64) -> T,
    width: u32,
    height: u32,
) -> Vec<T> {
    let margin = CLIP_MARGIN_PX * SUB;
    let bounds = [
        (-margin, i64::from(width) * SUB + margin),
        (-margin, i64::from(height) * SUB + margin),
    ];
    let outside = |axis: usize| {
        corners.iter().all(|v| {
            let value = coordinate(v, axis);
            value < bounds[axis].0 || value > bounds[axis].1
        })
    };
    if outside(0) || outside(1) {
        return Vec::new();
    }
    let mut poly = corners.to_vec();
    for (axis, low) in [(0usize, true), (0, false), (1, true), (1, false)] {
        let limit = if low { bounds[axis].0 } else { bounds[axis].1 };
        let inside = |v: &T| {
            let value = coordinate(v, axis);
            if low {
                value >= limit
            } else {
                value <= limit
            }
        };
        if poly.iter().all(&inside) {
            continue;
        }
        let mut clipped = Vec::with_capacity(poly.len() + 1);
        let mut previous = *poly.last().expect("a triangle has corners");
        let mut previous_inside = inside(&previous);
        for &current in poly.iter() {
            let current_inside = inside(&current);
            if current_inside != previous_inside {
                clipped.push(meet(&previous, &current, axis, limit));
            }
            if current_inside {
                clipped.push(current);
            }
            previous = current;
            previous_inside = current_inside;
        }
        poly = clipped;
        if poly.is_empty() {
            return Vec::new();
        }
    }
    poly
}

/// The smallest multiple of `unit` at or above `value`.
fn ceil_div(value: i64, unit: i64) -> i64 {
    -((-value).div_euclid(unit))
}

/// The depth of the first sample and the gradient, in fixed point, when
/// all three fit 64 bits over the whole triangle: `None` when the gradient
/// would not, and the caller takes the exact path.
fn gradient(corners: [Vertex; 3], area: i64, first: [i64; 3], rows: i64) -> Option<[i64; 3]> {
    let [a, b, c] = corners.map(|v| i128::from(v.depth));
    let (sa, sb, sc) = (corners[0], corners[1], corners[2]);
    let along_x = -(i128::from(sc.sy - sb.sy) * a
        + i128::from(sa.sy - sc.sy) * b
        + i128::from(sb.sy - sa.sy) * c);
    let along_y = i128::from(sc.sx - sb.sx) * a
        + i128::from(sa.sx - sc.sx) * b
        + i128::from(sb.sx - sa.sx) * c;
    let scale = i128::from(1 << GRAD_BITS);
    let sum: i128 = i128::from(first[0]) * a + i128::from(first[1]) * b + i128::from(first[2]) * c;
    let step_x = along_x * scale * i128::from(SUB) / i128::from(area);
    let step_y = along_y * scale * i128::from(SUB) / i128::from(area);
    let start = sum * scale / i128::from(area);
    // The depth at the last row is as far from the first as the triangle goes.
    let last = start + step_y * i128::from(rows);
    [step_x, step_y, start, last]
        .iter()
        .all(|value| i64::try_from(*value).is_ok())
        .then_some([step_x as i64, step_y as i64, start as i64])
}

/// A projected vertex that carries a texture coordinate too, in
/// [`TEXTURE_FIXED_PER_UNIT`] of the texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Textured {
    pub vertex: Vertex,
    pub u: i64,
    pub v: i64,
}

/// A textured corner's screen coordinate: `sx` for axis 0, `sy` for axis 1.
fn coordinate(corner: &Textured, axis: usize) -> i64 {
    if axis == 0 {
        corner.vertex.sx
    } else {
        corner.vertex.sy
    }
}

/// A texel of a texture with less alpha than this is left out of a face,
/// and keeps no depth there.
pub const ALPHA_CUT: u8 = 128;

/// The image of `texture` that a triangle samples ([`Texture::levels`],
/// the largest first): the largest whose texels are still at least a pixel
/// wide, as the triangle's area on the screen and over the texture give it,
/// so that none is skipped and no detail is given up. A triangle with no
/// area on the screen takes the smallest; one with none over the texture,
/// the largest.
pub(crate) fn mip_level(corners: [Textured; 3], texture: &Texture) -> usize {
    // Both areas are twice signed and in 128 bits: a projected corner may
    // lie as far out as `COORDINATE_LIMIT`, whose product overflows 64.
    let [a, b, c] = corners.map(|corner| corner.vertex);
    let screen = (i128::from(b.sx - a.sx) * i128::from(c.sy - a.sy)
        - i128::from(b.sy - a.sy) * i128::from(c.sx - a.sx))
    .abs();
    let [p, q, r] = corners.map(|corner| (i128::from(corner.u), i128::from(corner.v)));
    let over = ((q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)).abs();
    let fixed = i128::from(TEXTURE_FIXED_PER_UNIT);
    let pixel = screen * fixed * fixed;
    // The image's texels over the triangle are no more than its pixels.
    (0..texture.levels.len())
        .find(|&level| {
            let side = i128::from(texture.levels[level].side);
            over * side * side * i128::from(SUB) * i128::from(SUB) <= pixel
        })
        .unwrap_or(texture.levels.len().saturating_sub(1))
}

impl Band<'_> {
    fn face(&mut self, (face, _, sieve): &Listed, sheet: Option<&Sheet>) {
        self.sieve = *sieve;
        match face {
            Face::Flat(corners, colour) => self.triangle(*corners, *colour),
            Face::Textured(corners, texture, shade) => self.textured(*corners, texture, *shade),
            Face::Painted(corners) => {
                if let Some(sheet) = sheet {
                    self.painted(*corners, sheet);
                }
            }
        }
    }

    /// The rows of the band among those from `first` to `last`, with how many of them
    /// lie above it; `None` where there is none.
    fn mine(&self, first: i64, last: i64) -> Option<(i64, i64, i64)> {
        let (from, to) = (first.max(self.rows[0]), last.min(self.rows[1] - 1));
        (from <= to).then_some((from, to, from - first))
    }

    /// Where the pixel in column `x` of row `y` of the frame is in the band.
    fn at(&self, x: i64, y: i64) -> usize {
        ((y - self.rows[0]) * i64::from(self.width) + x) as usize
    }

    /// Draws one triangle of `colour`, clipped and depth-tested. A sample
    /// exactly on an edge is drawn: adjacent faces then share their edge
    /// without a gap, and the depth test orders what overlaps.
    pub fn triangle(&mut self, corners: [Vertex; 3], colour: Rgb) {
        if unclipped(corners, self.width, self.height) {
            self.fill(corners, colour);
            return;
        }
        let poly = clip(
            corners,
            |v: &Vertex, axis| {
                if axis == 0 {
                    v.sx
                } else {
                    v.sy
                }
            },
            |a: &Vertex, b: &Vertex, axis, limit| cross(*a, *b, axis, limit),
            self.width,
            self.height,
        );
        for index in 1..poly.len().saturating_sub(1) {
            self.fill([poly[0], poly[index], poly[index + 1]], colour);
        }
    }

    /// Draws one textured triangle: clipped and depth-tested as a flat one,
    /// and each sample takes the texel under it from the image
    /// [`mip_level`] picks, nearest and wrapped over the image. A texel of
    /// less alpha than [`ALPHA_CUT`] is left out and keeps no depth.
    /// `shade` is the face's level of 32 ([`level`]).
    pub fn textured(&mut self, corners: [Textured; 3], texture: &Texture, shade: i128) {
        let Some(image) = texture.levels.get(mip_level(corners, texture)) else {
            return;
        };
        if unclipped(corners.map(|corner| corner.vertex), self.width, self.height) {
            self.cover(corners, image, shade);
            return;
        }
        let meet = |a: &Textured, b: &Textured, axis: usize, limit: i64| {
            let crossing = Crossing::between(coordinate(a, axis), coordinate(b, axis), limit);
            Textured {
                vertex: cross(a.vertex, b.vertex, axis, limit),
                u: crossing.value(a.u, b.u),
                v: crossing.value(a.v, b.v),
            }
        };
        let poly = clip(corners, coordinate, meet, self.width, self.height);
        for index in 1..poly.len().saturating_sub(1) {
            self.cover([poly[0], poly[index], poly[index + 1]], image, shade);
        }
    }

    /// Draws one triangle of the painted ground: clipped and depth-tested as a
    /// flat one, each sample in the colour of its place on the sheet
    /// ([`Sheet::colour`]), which the corners carry as their coordinates.
    pub fn painted(&mut self, corners: [Textured; 3], sheet: &Sheet) {
        if unclipped(corners.map(|corner| corner.vertex), self.width, self.height) {
            self.paint(corners, sheet);
            return;
        }
        let meet = |a: &Textured, b: &Textured, axis: usize, limit: i64| {
            let crossing = Crossing::between(coordinate(a, axis), coordinate(b, axis), limit);
            Textured {
                vertex: cross(a.vertex, b.vertex, axis, limit),
                u: crossing.value(a.u, b.u),
                v: crossing.value(a.v, b.v),
            }
        };
        let (width, height) = (self.width, self.height);
        let poly = clip(corners, coordinate, meet, width, height);
        for index in 1..poly.len().saturating_sub(1) {
            self.paint([poly[0], poly[index], poly[index + 1]], sheet);
        }
    }

    /// Fills one painted triangle that lies within the clip rectangle. The
    /// depth and the place are carried in fixed point; a sliver whose
    /// gradients do not fit is left to its neighbours' shared edges as one
    /// colour.
    fn paint(&mut self, corners: [Textured; 3], sheet: &Sheet) {
        let [a, b, c] = corners.map(|corner| corner.vertex);
        let area = edge(a, b, c.sx, c.sy);
        if area >= 0 {
            return;
        }
        let range = |values: [i64; 3], count: u32| {
            let [low, high] = [values.into_iter().min(), values.into_iter().max()];
            let (low, high) = (low.unwrap_or(0), high.unwrap_or(0));
            let first = ceil_div(low - SUB / 2, SUB).max(0);
            let last = (high - SUB / 2).div_euclid(SUB).min(i64::from(count) - 1);
            (first, last)
        };
        let (x_first, x_last) = range([a.sx, b.sx, c.sx], self.width);
        let (y_first, y_last) = range([a.sy, b.sy, c.sy], self.height);
        if x_first > x_last || y_first > y_last {
            return;
        }
        let functions = [(b, c), (c, a), (a, b)];
        let (px, py) = (x_first * SUB + SUB / 2, y_first * SUB + SUB / 2);
        let start = functions.map(|(p, q)| edge(p, q, px, py));
        let steps = functions.map(|(p, q)| (-(q.sy - p.sy) * SUB, (q.sx - p.sx) * SUB));
        // Any value a corner has is carried as its depth is.
        let carried = |value: fn(&Textured) -> i64| {
            let corners = corners.map(|corner| Vertex {
                depth: value(&corner),
                ..corner.vertex
            });
            gradient(corners, area, start, y_last - y_first)
        };
        let all = (
            carried(|corner| corner.vertex.depth),
            carried(|corner| corner.u),
            carried(|corner| corner.v),
        );
        let (Some(depth), Some(u), Some(v)) = all else {
            let colour = sheet.colour(corners[0].u, corners[0].v);
            self.fill([a, b, c], [colour[0], colour[1], colour[2]]);
            return;
        };
        let Some((from, to, above)) = self.mine(y_first, y_last) else {
            return;
        };
        let mut row: [i64; 3] = std::array::from_fn(|side| start[side] + steps[side].1 * above);
        let mut values = [depth, u, v].map(|[_, down, start]| start + down * above);
        for y in from..=to {
            let [from, to] = span(row, steps.map(|(dx, _)| dx), x_last - x_first + 1);
            let at = |value: i64, step: i64| value + step * from;
            let (mut deep, mut across, mut up) = (
                at(values[0], depth[0]),
                at(values[1], u[0]),
                at(values[2], v[0]),
            );
            let first = self.at(x_first, y);
            let pixels = first + from as usize..first + to as usize;
            let kept = self.depth[pixels.clone()].iter_mut();
            let shown = self.rgba.as_chunks_mut::<4>().0[pixels].iter_mut();
            for (kept, shown) in kept.zip(shown) {
                if deep < *kept {
                    *kept = deep;
                    *shown = sheet.colour(across >> GRAD_BITS, up >> GRAD_BITS);
                }
                deep += depth[0];
                across += u[0];
                up += v[0];
            }
            for (value, (_, dy)) in row.iter_mut().zip(steps) {
                *value += dy;
            }
            for (value, step) in values.iter_mut().zip([depth[1], u[1], v[1]]) {
                *value += step;
            }
        }
    }

    /// Fills one textured triangle that lies within the clip rectangle.
    /// The depth and the two coordinates of a sample are exact: each is the
    /// quotient of the edge functions' weighted sum by the triangle's area,
    /// as a flat face's depth is on the exact path.
    fn cover(&mut self, corners: [Textured; 3], image: &TextureLevel, shade: i128) {
        let [a, b, c] = corners.map(|corner| corner.vertex);
        // Front faces wind so that this is negative (see the module docs).
        let area = edge(a, b, c.sx, c.sy);
        if area >= 0 {
            return;
        }
        let (width, height) = (i64::from(self.width), i64::from(self.height));
        let range = |low: i64, high: i64, count: i64| {
            let first = ceil_div(low - SUB / 2, SUB).max(0);
            let last = (high - SUB / 2).div_euclid(SUB).min(count - 1);
            (first, last)
        };
        let lowest = |axis: usize| {
            corners
                .iter()
                .map(|corner| coordinate(corner, axis))
                .min()
                .unwrap_or(0)
        };
        let highest = |axis: usize| {
            corners
                .iter()
                .map(|corner| coordinate(corner, axis))
                .max()
                .unwrap_or(0)
        };
        let ((x_first, x_last), (y_first, y_last)) = (
            range(lowest(0), highest(0), width),
            range(lowest(1), highest(1), height),
        );
        if x_first > x_last || y_first > y_last {
            return;
        }
        // The edge functions at the first sample of a row, and how each
        // changes per pixel step along x and along y.
        let functions = [(b, c), (c, a), (a, b)];
        let at = |px: i64, py: i64| functions.map(|(p, q)| edge(p, q, px, py));
        let increments: [(i64, i64); 3] =
            functions.map(|(p, q)| (-(q.sy - p.sy) * SUB, (q.sx - p.sx) * SUB));
        let start = at(x_first * SUB + SUB / 2, y_first * SUB + SUB / 2);
        // What a sample carries: the numerator of its depth and of its two
        // coordinates, each the edge functions weighed by a corner's value.
        let values = [
            [a.depth, b.depth, c.depth],
            [corners[0].u, corners[1].u, corners[2].u],
            [corners[0].v, corners[1].v, corners[2].v],
        ];
        let carried = |sample: [i64; 3]| -> [i128; 3] {
            values.map(|value| {
                sample
                    .iter()
                    .zip(value)
                    .map(|(edge, value)| i128::from(*edge) * i128::from(value))
                    .sum::<i128>()
            })
        };
        let step = carried(increments.map(|(dx, _)| dx));
        let row_step = carried(increments.map(|(_, dy)| dy));
        let Some((from, to, above)) = self.mine(y_first, y_last) else {
            return;
        };
        let mut row_carried = carried(start);
        for (value, add) in row_carried.iter_mut().zip(row_step) {
            *value += add * i128::from(above);
        }
        let mut row: [i64; 3] =
            std::array::from_fn(|side| start[side] + increments[side].1 * above);
        // The texel a coordinate names: in texels of this image, down to a
        // whole one, and wrapped over the image.
        let side = i64::from(image.side);
        let texel = |value: i64| {
            (((value * side) >> TEXTURE_FIXED_PER_UNIT.trailing_zeros()) & (side - 1)) as usize
        };
        // Where every number fits, 64 bits give the same quotients sooner.
        let most = |of: &mut dyn Iterator<Item = i64>| of.map(i64::unsigned_abs).max();
        let corner = |x: i64, y: i64| at(x * SUB + SUB / 2, y * SUB + SUB / 2);
        let ends = [x_first, x_last + 1].map(|x| [y_first, y_last + 1].map(|y| corner(x, y)));
        let farthest = most(&mut ends.into_iter().flatten().flatten()).unwrap_or(0);
        let greatest = most(&mut values.into_iter().flatten()).unwrap_or(0);
        let fits = u128::from(farthest) * u128::from(greatest) * 3 < 1 << 62
            && area.unsigned_abs() < 1 << (62 - GRAD_BITS);
        if fits {
            let small = |all: [i128; 3]| all.map(|value| value as i64);
            let (mut line, across, down) = (small(row_carried), small(step), small(row_step));
            for y in from..=to {
                let dx = increments.map(|(dx, _)| dx);
                let [begin, end] = span(row, dx, x_last - x_first + 1);
                let mut here: [i64; 3] =
                    std::array::from_fn(|part| line[part] + across[part] * begin);
                let first = self.at(0, y);
                for x in x_first + begin..x_first + end {
                    if !(self.sieve && sieved(x, y)) {
                        // The quotient, and that of what is left of it.
                        let (whole, left) = (here[0] / area, here[0] % area);
                        let depth = (whole << GRAD_BITS) + (left << GRAD_BITS) / area;
                        let place = first + x as usize;
                        if depth < self.depth[place] {
                            let (u, v) = (texel(here[1] / area), texel(here[2] / area));
                            let at = (v * side as usize + u) * 4;
                            let from: [u8; 4] = std::array::from_fn(|part| image.rgba[at + part]);
                            if from[3] >= ALPHA_CUT {
                                self.depth[place] = depth;
                                let shown = &mut self.rgba[place * 4..place * 4 + 3];
                                for (to, from) in shown.iter_mut().zip(from) {
                                    *to = ((i32::from(from) * shade as i32) / 32) as u8;
                                }
                            }
                        }
                    }
                    for part in 0..3 {
                        here[part] += across[part];
                    }
                }
                for part in 0..3 {
                    line[part] += down[part];
                    row[part] += increments[part].1;
                }
            }
            return;
        }
        for y in from..=to {
            let mut sample = row;
            let mut here = row_carried;
            for x in x_first..=x_last {
                if sample.iter().all(|value| *value <= 0) && !(self.sieve && sieved(x, y)) {
                    let depth = (here[0] * i128::from(1 << GRAD_BITS) / i128::from(area)) as i64;
                    let place = self.at(x, y);
                    if depth < self.depth[place] {
                        let divided = |numerator: i128| (numerator / i128::from(area)) as i64;
                        let (u, v) = (texel(divided(here[1])), texel(divided(here[2])));
                        let at = (v * side as usize + u) * 4;
                        if image.rgba[at + 3] >= ALPHA_CUT {
                            self.depth[place] = depth;
                            let index = place * 4;
                            for channel in 0..3 {
                                self.rgba[index + channel] =
                                    ((i128::from(image.rgba[at + channel]) * shade) / 32) as u8;
                            }
                        }
                    }
                }
                for (value, add) in here.iter_mut().zip(step) {
                    *value += add;
                }
                for (value, (dx, _)) in sample.iter_mut().zip(increments) {
                    *value += dx;
                }
            }
            for (value, add) in row_carried.iter_mut().zip(row_step) {
                *value += add;
            }
            for (value, (_, dy)) in row.iter_mut().zip(increments) {
                *value += dy;
            }
        }
    }

    /// Fills one triangle that lies within the clip rectangle.
    fn fill(&mut self, corners: [Vertex; 3], colour: Rgb) {
        let [a, b, c] = corners;
        // Front faces wind so that this is negative (see the module docs).
        let area = edge(a, b, c.sx, c.sy);
        if area >= 0 {
            return;
        }
        let (width, height) = (i64::from(self.width), i64::from(self.height));
        let range = |low: i64, high: i64, count: i64| {
            let first = ceil_div(low - SUB / 2, SUB).max(0);
            let last = (high - SUB / 2).div_euclid(SUB).min(count - 1);
            (first, last)
        };
        let x_range = range(
            corners.iter().map(|v| v.sx).min().unwrap_or(0),
            corners.iter().map(|v| v.sx).max().unwrap_or(0),
            width,
        );
        let y_range = range(
            corners.iter().map(|v| v.sy).min().unwrap_or(0),
            corners.iter().map(|v| v.sy).max().unwrap_or(0),
            height,
        );
        let ((x_first, x_last), (y_first, y_last)) = (x_range, y_range);
        if x_first > x_last || y_first > y_last {
            return;
        }
        // The edge functions at the first sample of a row, and how each
        // changes per pixel step along x and along y.
        let functions = [(b, c), (c, a), (a, b)];
        let at = |px: i64, py: i64| functions.map(|(p, q)| edge(p, q, px, py));
        let increments: [(i64, i64); 3] =
            functions.map(|(p, q)| (-(q.sy - p.sy) * SUB, (q.sx - p.sx) * SUB));
        let start = at(x_first * SUB + SUB / 2, y_first * SUB + SUB / 2);
        let Some((from, to, above)) = self.mine(y_first, y_last) else {
            return;
        };
        let mut row: [i64; 3] =
            std::array::from_fn(|side| start[side] + increments[side].1 * above);
        let depths = [a.depth, b.depth, c.depth];
        // The exact depth numerator of a sample, for the exact path.
        let weighted = |sample: [i64; 3]| -> i128 {
            i128::from(sample[0]) * i128::from(depths[0])
                + i128::from(sample[1]) * i128::from(depths[1])
                + i128::from(sample[2]) * i128::from(depths[2])
        };
        // What is seen through is small: the plain way will do for it.
        let gradient = gradient(corners, area, start, y_last - y_first);
        match gradient.filter(|_| !self.sieve) {
            // The depth in fixed point, carried by one add a pixel and one
            // a row. The loop is written out: three edge functions and
            // their steps, and one index for both buffers.
            Some([step_x, step_y, depth_start]) => {
                let [(dx0, dy0), (dx1, dy1), (dx2, dy2)] = increments;
                let [e0, e1, e2] = row;
                let (mut row_e0, mut row_e1, mut row_e2) = (e0, e1, e2);
                let word = u32::from_le_bytes([colour[0], colour[1], colour[2], 255]);
                let mut row_depth = depth_start + step_y * above;
                for y in from..=to {
                    let (mut e0, mut e1, mut e2) = (row_e0, row_e1, row_e2);
                    let mut depth = row_depth;
                    let first_pixel = self.at(x_first, y);
                    for index in first_pixel..first_pixel + (x_last - x_first + 1) as usize {
                        if e0 <= 0 && e1 <= 0 && e2 <= 0 && depth < self.depth[index] {
                            self.depth[index] = depth;
                            self.rgba[index * 4..index * 4 + 4]
                                .copy_from_slice(&word.to_le_bytes());
                        }
                        depth += step_x;
                        e0 += dx0;
                        e1 += dx1;
                        e2 += dx2;
                    }
                    row_e0 += dy0;
                    row_e1 += dy1;
                    row_e2 += dy2;
                    row_depth += step_y;
                }
            }
            // Exact: the numerator follows the edge functions and is scaled
            // and divided at each pixel that may be drawn.
            None => {
                let step = weighted(increments.map(|(dx, _)| dx));
                let row_step = weighted(increments.map(|(_, dy)| dy));
                let mut row_sum = weighted(row);
                for y in from..=to {
                    let mut sample = row;
                    let mut sum = row_sum;
                    for x in x_first..=x_last {
                        let through = self.sieve && sieved(x, y);
                        if sample.iter().all(|value| *value <= 0) && !through {
                            let depth =
                                (sum * i128::from(1 << GRAD_BITS) / i128::from(area)) as i64;
                            let place = self.at(x, y);
                            if depth < self.depth[place] {
                                self.depth[place] = depth;
                                let index = place * 4;
                                self.rgba[index..index + 3].copy_from_slice(&colour);
                            }
                        }
                        sum += step;
                        for (value, (dx, _)) in sample.iter_mut().zip(increments) {
                            *value += dx;
                        }
                    }
                    row_sum += row_step;
                    for (value, (_, dy)) in row.iter_mut().zip(increments) {
                        *value += dy;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cleared frame and depth buffer for the body to draw into; the
    /// frame and the depths (unscaled) are returned for the assertions.
    fn drawn(width: u32, height: u32, body: impl FnOnce(&mut Band)) -> (Frame, Vec<i64>) {
        let mut frame = Frame::new(width, height, [0, 0, 0]);
        let mut depth = vec![i64::MAX; (width * height) as usize];
        body(&mut Band {
            width,
            height,
            rows: [0, i64::from(height)],
            rgba: &mut frame.rgba,
            depth: &mut depth,
            sieve: false,
        });
        for kept in depth.iter_mut() {
            *kept >>= GRAD_BITS;
        }
        (frame, depth)
    }

    fn vertex(sx: i64, sy: i64) -> Vertex {
        Vertex {
            sx: sx * SUB,
            sy: sy * SUB,
            depth: 0,
        }
    }

    /// The samples a span names are those that all three edges hold, for rows
    /// that a triangle fills, touches and misses.
    #[test]
    fn a_span_holds_what_the_edges_hold() {
        let values = [-40, -7, -6, -1, 0, 1, 6, 13, 40];
        let steps = [-7, -3, 0, 2, 11];
        let all = |of: &[i64]| -> Vec<[i64; 3]> {
            let two = |a: i64| {
                of.iter()
                    .flat_map(move |&b| of.iter().map(move |&c| [a, b, c]))
            };
            of.iter().flat_map(|&a| two(a)).collect()
        };
        for first in all(&values) {
            for by in all(&steps) {
                let holds = |at: i64| (0..3).all(|edge| first[edge] + by[edge] * at <= 0);
                let [from, to] = span(first, by, 9);
                assert!(0 <= from && from <= to && to <= 9, "{first:?} {by:?}");
                for at in 0..9 {
                    assert_eq!((from..to).contains(&at), holds(at), "{first:?} {by:?} {at}");
                }
            }
        }
    }

    /// The view looks north: the walls it sees are the ones in the sun.
    #[test]
    fn a_wall_seen_from_the_south_is_in_the_sun() {
        let [south, north, roof] = [[0, 0, -5], [0, 0, 5], [0, 5, 0]].map(sunlit);
        assert!(south >= 26 && roof >= 26, "{south} {roof}");
        assert_eq!(north, 18, "the other side has the light without direction");
        assert!((level([0, 0, -5])) < south, "brighter than the plain light");
    }

    /// A front face: a triangle with its corners as the terrain's are
    /// listed at yaw 0 — on the screen (2,4), (6,4), (6,0) — fills its
    /// pixels; the same corners the other way round fill nothing.
    #[test]
    fn one_winding_is_drawn_and_the_other_is_a_back_face() {
        let (frame, _) = drawn(8, 8, |target| {
            target.triangle([vertex(2, 4), vertex(6, 4), vertex(6, 0)], [200, 10, 10]);
        });
        let painted = (0..64).filter(|i| frame.rgba[i * 4] == 200).count();
        // Rows of 4, 3, 2 and 1 pixels whose centres lie inside.
        assert_eq!(painted, 10, "a right triangle four pixels wide and high");
        let (frame, _) = drawn(8, 8, |target| {
            target.triangle([vertex(2, 4), vertex(6, 0), vertex(6, 4)], [10, 200, 10]);
        });
        assert!(
            (0..64).all(|i| frame.rgba[i * 4 + 1] != 200),
            "the other winding is not drawn"
        );
    }

    #[test]
    fn the_nearer_of_two_overlapping_faces_is_kept() {
        let quad = [vertex(0, 4), vertex(4, 4), vertex(4, 0), vertex(0, 0)];
        let (near, far) = (10, 20);
        let (frame, depth) = drawn(4, 4, |target| {
            for (at, colour) in [(far, [10, 10, 200]), (near, [200, 10, 10])] {
                let corners = quad.map(|v| Vertex { depth: at, ..v });
                for triangle in [[0, 1, 2], [0, 2, 3]] {
                    target.triangle(triangle.map(|i| corners[i]), colour);
                }
            }
        });
        // The far face is drawn first; the near one covers it everywhere.
        for (index, pixel) in frame.rgba.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(pixel[..3], [200, 10, 10]);
            assert_eq!(depth[index], near, "pixel {index}");
        }
    }

    /// A tilted face keeps, at each pixel, a depth that follows its tilt.
    #[test]
    fn a_tilted_face_keeps_a_depth_that_follows_the_tilt() {
        // A front face over the square's lower-left half: along its left
        // edge the depth runs from 0 at the top to the tilt at the bottom.
        let corners = [
            vertex(0, 0),
            Vertex {
                depth: 300,
                ..vertex(0, 16)
            },
            vertex(16, 16),
        ];
        let area = edge(corners[0], corners[1], corners[2].sx, corners[2].sy);
        assert!(
            gradient(corners, area, [0; 3], 16).is_some(),
            "the fixed-point path"
        );
        let (frame, depth) = drawn(16, 16, |target| target.triangle(corners, [1, 1, 1]));
        // The sample of row 4 is 4 1/2 pixels down and half a pixel in
        // from the left edge: a quarter of the tilt, as the weight of the
        // deep corner is (y − x) / 16.
        assert_eq!(depth[4 * 16], 75, "a quarter of the tilt");
        assert!(
            depth[4 * 16] < depth[12 * 16],
            "lower down the face is farther"
        );
        assert_eq!(
            frame.pixel(15, 1),
            [0, 0, 0],
            "outside the face nothing is drawn"
        );
    }

    /// A sliver's gradient is steeper than fixed point holds although its
    /// depths are modest: it takes the exact path and is drawn right.
    #[test]
    fn a_sliver_takes_the_exact_path_and_keeps_its_depth() {
        // Two subpixels wide at the top, closing 16 pixels down, with its
        // middle on the first pixel column's centres; one top corner is
        // deep, so the depth falls across the sliver's width.
        let tilt = 2_000_000_000_000_i64;
        let corners = [
            Vertex {
                sx: 9,
                sy: 0,
                depth: 0,
            },
            Vertex {
                sx: 7,
                sy: 0,
                depth: tilt,
            },
            Vertex {
                sx: 8,
                sy: 16 * SUB,
                depth: 0,
            },
        ];
        let area = edge(corners[0], corners[1], corners[2].sx, corners[2].sy);
        assert!(area < 0, "a front face");
        assert!(
            gradient(corners, area, [0; 3], 16).is_none(),
            "the gradient does not fit, the depths do"
        );
        let (frame, depth) = drawn(16, 16, |target| target.triangle(corners, [1, 1, 1]));
        for y in 0..16 {
            assert_eq!(
                frame.pixel(0, y),
                [1, 1, 1],
                "the sliver covers column 0, row {y}"
            );
        }
        assert_eq!(frame.pixel(1, 4), [0, 0, 0], "and only that column");
        // Halfway between the deep corner and the shallow edge at the top,
        // the depth is half the tilt, and it falls to nothing 16 pixels
        // down: at row 4 (4 1/2 pixels down) it is 23 / 32 of that half.
        let expected = (i128::from(tilt) * 23 + 31) / 64;
        assert!(
            (i128::from(depth[4 * 16]) - expected).abs() <= 1,
            "{:?} is not {expected}",
            depth[4 * 16]
        );
        assert!(
            depth[12 * 16] < depth[4 * 16],
            "lower down the sliver is nearer"
        );
    }

    /// Two triangles sharing an edge cover their common pixels without a
    /// gap: every pixel of the quad is drawn.
    #[test]
    fn shared_edges_leave_no_gap() {
        let (frame, _) = drawn(16, 16, |target| {
            let corners = [vertex(0, 16), vertex(16, 16), vertex(16, 0), vertex(0, 0)];
            target.triangle([corners[0], corners[1], corners[2]], [9, 9, 9]);
            target.triangle([corners[0], corners[2], corners[3]], [9, 9, 9]);
        });
        assert!(
            (0..256).all(|index| frame.rgba[index * 4] == 9),
            "every pixel is covered"
        );
    }

    #[test]
    fn a_triangle_far_off_the_frame_draws_nothing_and_one_across_the_edge_clips() {
        let (frame, _) = drawn(8, 8, |target| {
            target.triangle(
                [vertex(900, 900), vertex(950, 900), vertex(950, 950)],
                [1, 2, 3],
            );
        });
        assert!((0..64).all(|index| frame.rgba[index * 4] == 0));
        // From well outside the frame to just inside it, listed as a front
        // face: the visible part is drawn, and the write stays inside the
        // buffer.
        let (frame, _) = drawn(8, 8, |target| {
            target.triangle([vertex(-700, 4), vertex(4, 4), vertex(4, -700)], [3, 2, 1]);
        });
        assert_eq!(
            &frame.rgba[(3 * 8 + 3) * 4..(3 * 8 + 3) * 4 + 3],
            &[3, 2, 1]
        );
        assert_eq!(frame.rgba.len(), 8 * 8 * 4);
    }

    #[test]
    fn shading_is_flat_on_an_up_face_and_darker_on_the_dark_sides() {
        let up = shaded([100, 100, 100], [0, 5, 0]);
        let west = shaded([100, 100, 100], [-5, 0, 0]);
        let east = shaded([100, 100, 100], [5, 0, 0]);
        let degenerate = shaded([100, 100, 100], [0, 0, 0]);
        // Ambient 14 of 32 on the side the light does not reach; the colour
        // as it is when there is no normal to shade by.
        assert_eq!(east, [43, 43, 43], "100 * 14 / 32");
        assert_eq!(degenerate, [100, 100, 100]);
        assert!(
            west[0] > east[0] && up[0] > west[0],
            "{up:?} {west:?} {east:?}"
        );
        assert_eq!(
            shaded([100, 100, 100], [0, 50, 0]),
            up,
            "the normal's length does not matter"
        );
    }

    fn textured(sx: i64, sy: i64, u: i64, v: i64) -> Textured {
        Textured {
            vertex: vertex(sx, sy),
            u: u * TEXTURE_FIXED_PER_UNIT,
            v: v * TEXTURE_FIXED_PER_UNIT,
        }
    }

    /// A texture of one image, `side × side`, whose texel `(x, y)` is
    /// `texel(x, y)`.
    fn image(side: u32, texel: impl Fn(u32, u32) -> [u8; 4]) -> Texture {
        let rgba: Vec<u8> = (0..side)
            .flat_map(|y| {
                let texel = &texel;
                (0..side).flat_map(move |x| texel(x, y))
            })
            .collect();
        Texture::new(vec![(side, rgba)]).expect("a texture")
    }

    /// A textured square of `pixels` on a side from the frame's corner,
    /// its coordinates running from (0, 0) at the top left to `span` at the
    /// bottom right, seen from the front.
    fn square(target: &mut Band, pixels: i64, span: i64, texture: &Texture, shade: i128) {
        let (a, b, c, d) = (
            textured(0, 0, 0, 0),
            textured(pixels, 0, span, 0),
            textured(pixels, pixels, span, span),
            textured(0, pixels, 0, span),
        );
        target.textured([a, c, b], texture, shade);
        target.textured([a, d, c], texture, shade);
    }

    #[test]
    fn a_textured_face_takes_the_texel_under_each_sample() {
        let texture = image(2, |x, y| match (x, y) {
            (0, 0) => [200, 10, 10, 255],
            (1, 0) => [10, 200, 10, 255],
            (0, 1) => [10, 10, 200, 255],
            _ => [230, 230, 230, 255],
        });
        let (frame, depth) = drawn(4, 4, |target| square(target, 4, 1, &texture, 32));
        for (x, y) in [
            (0, 0),
            (1, 0),
            (0, 1),
            (1, 1),
            (2, 0),
            (3, 1),
            (0, 3),
            (1, 2),
            (2, 2),
            (3, 3),
        ] {
            let expected = match (x / 2, y / 2) {
                (0, 0) => [200, 10, 10],
                (1, 0) => [10, 200, 10],
                (0, 1) => [10, 10, 200],
                _ => [230, 230, 230],
            };
            assert_eq!(frame.pixel(x, y), expected, "pixel ({x}, {y})");
        }
        assert!(
            depth.iter().all(|kept| *kept == 0),
            "every sample keeps the face's depth"
        );
    }

    #[test]
    fn a_face_is_shaded_and_a_transparent_texel_is_left_out() {
        let opaque = image(1, |_, _| [200, 10, 10, 255]);
        // Half of a full level of 32.
        let (frame, _) = drawn(2, 2, |target| square(target, 2, 1, &opaque, 16));
        assert_eq!(frame.pixel(0, 0), [100, 5, 5]);
        let clear = image(1, |_, _| [200, 10, 10, 127]);
        let (frame, depth) = drawn(2, 2, |target| square(target, 2, 1, &clear, 32));
        assert_eq!(frame.pixel(1, 1), [0, 0, 0], "nothing is drawn");
        assert_eq!(depth[3], i64::MAX >> GRAD_BITS, "and no depth is kept");
    }

    /// Coordinates beyond 0 to 1 tile the image.
    #[test]
    fn a_coordinate_past_the_image_wraps_onto_it() {
        let texture = image(2, |x, _| {
            if x == 0 {
                [200, 10, 10, 255]
            } else {
                [10, 10, 200, 255]
            }
        });
        let (frame, _) = drawn(4, 2, |target| square(target, 4, 2, &texture, 32));
        for (x, expected) in [[200, 10, 10], [10, 10, 200], [200, 10, 10], [10, 10, 200]]
            .into_iter()
            .enumerate()
        {
            assert_eq!(frame.pixel(x as u32, 0), expected, "column {x}");
        }
    }

    #[test]
    fn a_textured_face_obeys_the_winding_and_the_depth_rules() {
        let texture = image(1, |_, _| [200, 10, 10, 255]);
        // The same square the other way round is a back face.
        let (frame, _) = drawn(4, 4, |target| {
            target.textured(
                [
                    textured(0, 0, 0, 0),
                    textured(4, 0, 1, 0),
                    textured(4, 4, 1, 1),
                ],
                &texture,
                32,
            );
        });
        assert_eq!(frame.pixel(2, 2), [0, 0, 0]);
        let at = |depth: i64| {
            let mut corners = [
                textured(0, 0, 0, 0),
                textured(4, 0, 1, 0),
                textured(4, 4, 1, 1),
                textured(0, 4, 0, 1),
            ];
            for corner in &mut corners {
                corner.vertex.depth = depth;
            }
            corners
        };
        let paint = |target: &mut Band, depth: i64| {
            let [a, b, c, d] = at(depth);
            target.textured([a, c, b], &texture, 32);
            target.textured([a, d, c], &texture, 32);
        };
        // A flat face over the lower half, nearer: it hides the textured
        // square there and keeps its own depth.
        let (frame, depth) = drawn(4, 4, |target| {
            paint(target, 20);
            for triangle in [[(0, 2), (4, 4), (4, 2)], [(0, 2), (0, 4), (4, 4)]] {
                target.triangle(
                    triangle.map(|(x, y)| Vertex {
                        depth: 5,
                        ..vertex(x, y)
                    }),
                    [10, 200, 10],
                );
            }
        });
        assert_eq!(
            frame.pixel(1, 1),
            [200, 10, 10],
            "the textured square above"
        );
        assert_eq!(
            frame.pixel(1, 3),
            [10, 200, 10],
            "hidden by the nearer flat face below"
        );
        assert_eq!((depth[5], depth[13]), (20, 5));
        // A textured square nearer still covers the flat face.
        let (frame, depth) = drawn(4, 4, |target| {
            paint(target, 20);
            for triangle in [[(0, 2), (4, 4), (4, 2)], [(0, 2), (0, 4), (4, 4)]] {
                target.triangle(
                    triangle.map(|(x, y)| Vertex {
                        depth: 5,
                        ..vertex(x, y)
                    }),
                    [10, 200, 10],
                );
            }
            paint(target, 2);
        });
        assert_eq!(frame.pixel(1, 3), [200, 10, 10]);
        assert_eq!(depth[13], 2);
    }

    /// A face that runs off the frame is clipped, and its coordinates
    /// follow the corners the clipping makes.
    #[test]
    fn a_clipped_textured_face_keeps_its_coordinates() {
        // A 4 × 4 image whose texel (x, y) is (40x + 10, 40y + 10).
        let texture = image(4, |x, y| [40 * x as u8 + 10, 40 * y as u8 + 10, 100, 255]);
        // A face four pixels a side, its coordinates 0 to 1, its top left
        // corner at (x, y).
        let face = |target: &mut Band, x: i64, y: i64| {
            let (a, b, c, d) = (
                textured(x, y, 0, 0),
                textured(x + 4, y, 1, 0),
                textured(x + 4, y + 4, 1, 1),
                textured(x, y + 4, 0, 1),
            );
            target.textured([a, c, b], &texture, 32);
            target.textured([a, d, c], &texture, 32);
        };
        let texel = |x: u32, y: u32| [40 * x as u8 + 10, 40 * y as u8 + 10, 100];
        // Whole: each pixel is a texel.
        let (whole, _) = drawn(6, 6, |target| face(target, 1, 1));
        for y in 0..4u32 {
            for x in 0..4u32 {
                assert_eq!(whole.pixel(x + 1, y + 1), texel(x, y), "pixel ({x}, {y})");
            }
        }
        // Off the top left: a sample two pixels in from the frame's corner
        // is two texels in from the face's.
        let (part, depth) = drawn(6, 6, |target| face(target, -2, -2));
        for y in 0..2u32 {
            for x in 0..2u32 {
                assert_eq!(part.pixel(x, y), texel(x + 2, y + 2), "pixel ({x}, {y})");
                assert_eq!(depth[(y * 6 + x) as usize], 0, "the face's depth");
            }
        }
        assert_eq!(
            part.pixel(2, 0),
            [0, 0, 0],
            "the face ends at the second pixel"
        );
        // Off the bottom right of a 4 × 4 frame likewise.
        let (part, _) = drawn(4, 4, |target| face(target, 2, 2));
        for y in 0..2u32 {
            for x in 0..2u32 {
                assert_eq!(part.pixel(x + 2, y + 2), texel(x, y), "pixel ({x}, {y})");
            }
        }
        assert_eq!(
            part.pixel(1, 3),
            [0, 0, 0],
            "the face starts at the third pixel"
        );
    }

    #[test]
    fn the_image_is_the_largest_whose_texels_are_at_least_a_pixel_wide() {
        let levels = (0..4)
            .map(|level| {
                let side = 8usize >> level;
                (side as u32, vec![255; side * side * 4])
            })
            .collect();
        let texture = Texture::new(levels).expect("a texture");
        let triangle = |pixels: i64, span: i64| {
            [
                textured(0, 0, 0, 0),
                textured(pixels, 0, span, 0),
                textured(pixels, pixels, span, span),
            ]
        };
        // Eight texels over 64 pixels: magnified, so the largest image.
        assert_eq!(mip_level(triangle(64, 1), &texture), 0);
        // Eight texels over four pixels: the image of four to a side still
        // has a texel a pixel.
        assert_eq!(mip_level(triangle(4, 1), &texture), 1);
        // Sixteen textures of eight texels over 64 pixels: the same.
        assert_eq!(mip_level(triangle(64, 16), &texture), 1);
        // No area on the screen takes the smallest; none over the texture,
        // the largest.
        assert_eq!(mip_level(triangle(0, 1), &texture), 3);
        assert_eq!(mip_level(triangle(64, 0), &texture), 0);
    }
}
