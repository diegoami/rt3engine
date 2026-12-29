//! Trees by the thousand: each kind is drawn once for a view, as a small
//! picture with its depths, and stamped wherever one stands
//! (`docs/evidence/woods-v1.md`). Under this camera a thing looks the same
//! wherever it is, so the picture is what drawing the model there would give,
//! to a pixel.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use client_core::scene::Model;
use client_core::WorldPoint;
use raster2d::{Frame, SUB};

use crate::raster::{in_bands, Band, GRAD_BITS};
use crate::{Camera3, Textured, Vertex};

/// Trees are drawn from this many pixels a cell on: farther off the original
/// shows none.
pub const TREES_FROM: i64 = 32;

/// The light on a tree, of 32: the same on all of it, for its faces stand
/// for a round crown.
const TREE_LIGHT: i128 = 32;

/// The largest side of a tree's picture.
const MOST_PIXELS: i64 = 1024;

/// One tree: the foot of it in the scene's fixed point, and its model's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Planted {
    pub foot: [i64; 3],
    pub model: u16,
}

/// What a tree's picture is good for: a zoom, a turn and a tilt.
type Seen = (i64, [i64; 3]);

/// The pictures of the models drawn so far, none for one that has no model.
type Stamps = HashMap<u16, Option<Stamp>>;

/// All the trees of a map.
#[derive(Debug, Clone, Default)]
pub struct Grove {
    /// The pictures drawn so far, and for what: they are kept while the view
    /// only moves along.
    stamps: RefCell<(Option<Seen>, Stamps)>,
    models: Vec<Option<Rc<Model>>>,
    /// By row of the terrain's cells, the south first.
    rows: Vec<Vec<Planted>>,
}

impl Grove {
    pub fn new(models: Vec<Option<Rc<Model>>>, trees: Vec<Planted>) -> Grove {
        let mut rows: Vec<Vec<Planted>> = Vec::new();
        for tree in trees {
            let row = tree.foot[2].div_euclid(crate::mesh::CELL).max(0) as usize;
            if rows.len() <= row {
                rows.resize(row + 1, Vec::new());
            }
            rows[row].push(tree);
        }
        Grove {
            stamps: RefCell::default(),
            models,
            rows,
        }
    }

    /// How many trees there are.
    pub fn len(&self) -> usize {
        self.rows.iter().map(Vec::len).sum()
    }

    /// The kinds of trees by number, none for one that has no model.
    pub fn kinds(&self) -> &[Option<Rc<Model>>] {
        &self.models
    }

    /// Other trees of the same models.
    pub fn of(&self, trees: Vec<Planted>) -> Grove {
        Grove::new(self.models.clone(), trees)
    }

    /// Every tree, the south first.
    pub fn trees(&self) -> impl Iterator<Item = &Planted> {
        self.rows.iter().flatten()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A model as seen from the camera, its foot at a pixel's middle.
#[derive(Debug, Clone)]
struct Stamp {
    width: i64,
    height: i64,
    /// Where the picture begins from the foot.
    left: i64,
    top: i64,
    rgba: Vec<u8>,
    /// How much deeper than the foot, or `i64::MAX` where nothing is.
    depth: Vec<i64>,
}

impl Stamp {
    fn of(model: &Model, camera: &Camera3) -> Option<Stamp> {
        // The foot is where the camera looks, so that the picture is the same
        // wherever that is.
        let camera = &camera.over_origin();
        let foot = camera.project([0, 0, 0]);
        let seen: Vec<Vertex> = (model.positions.iter())
            .map(|&[across, along, up]| {
                let at = camera.project([across, up, along]);
                Vertex {
                    sx: at.sx - foot.sx,
                    sy: at.sy - foot.sy,
                    depth: at.depth - foot.depth,
                }
            })
            .collect();
        let range = |values: &dyn Fn(&Vertex) -> i64| {
            let low = seen.iter().map(values).min()?.div_euclid(SUB) - 1;
            let high = seen.iter().map(values).max()?.div_euclid(SUB) + 2;
            Some((low, high - low))
        };
        let (left, width) = range(&|vertex| vertex.sx)?;
        let (top, height) = range(&|vertex| vertex.sy)?;
        if width > MOST_PIXELS || height > MOST_PIXELS {
            return None;
        }
        let mut frame = Frame::new(width as u32, height as u32, [0, 0, 0]);
        let mut depth = vec![i64::MAX; (width * height) as usize];
        let mut target = Band {
            width: width as u32,
            height: height as u32,
            rows: [0, height],
            rgba: &mut frame.rgba,
            depth: &mut depth,
            sieve: false,
        };
        for (face, uv) in model.faces.iter().zip(&model.uv) {
            let corner = |side: usize| {
                let at = seen[face[side] as usize];
                Textured {
                    vertex: Vertex {
                        sx: at.sx - left * SUB + SUB / 2,
                        sy: at.sy - top * SUB + SUB / 2,
                        depth: at.depth,
                    },
                    u: uv[side][0],
                    v: uv[side][1],
                }
            };
            // A leaf is seen from both sides.
            target.textured([0, 1, 2].map(corner), &model.texture, TREE_LIGHT);
            target.textured([0, 2, 1].map(corner), &model.texture, TREE_LIGHT);
        }
        Some(Stamp {
            width,
            height,
            left,
            top,
            rgba: frame.rgba,
            depth,
        })
    }

    /// Puts the picture where its foot is on the band.
    fn press(&self, band: &mut Band, foot: Vertex) {
        let wide = i64::from(band.width);
        let x0 = foot.sx.div_euclid(SUB) + self.left;
        let y0 = foot.sy.div_euclid(SUB) + self.top;
        let (first, last) = ((-x0).max(0), (wide - x0).min(self.width));
        let deep = foot.depth << GRAD_BITS;
        let [from, to] = band.rows.map(|row| (row - y0).clamp(0, self.height));
        for y in from..to {
            for x in first..last {
                let from = (y * self.width + x) as usize;
                let own = self.depth[from];
                let to = ((y0 + y - band.rows[0]) * wide + x0 + x) as usize;
                if own != i64::MAX && own + deep < band.depth[to] {
                    band.depth[to] = own + deep;
                    band.rgba[to * 4..to * 4 + 4]
                        .copy_from_slice(&self.rgba[from * 4..from * 4 + 4]);
                }
            }
        }
    }
}

/// Draws the trees in view, but for those on a `cleared` place.
pub(crate) fn draw(
    (frame, depth): (&mut Frame, &mut [i64]),
    camera: &Camera3,
    grove: &Grove,
    rows: (f64, f64),
    cleared: &dyn Fn(WorldPoint) -> bool,
    cores: usize,
) {
    if camera.px_per_cell() < TREES_FROM {
        return;
    }
    let mut kept = grove.stamps.borrow_mut();
    let angles = [camera.sin_yaw, camera.cos_yaw, camera.sin_pitch];
    let seen = Some((camera.px_per_cell(), angles));
    if kept.0 != seen {
        *kept = (seen, HashMap::new());
    }
    let stamps = &mut kept.1;
    let cell = client_core::scene::CELL_UNITS as f64;
    let row = |at: f64| (at / cell).floor().clamp(0.0, grove.rows.len() as f64) as usize;
    // A tall tree stands in the frame from a row or two outside it.
    let (from, to) = (row(rows.0 - 3.0 * cell), row(rows.1 + 2.0 * cell));
    let (wide, high) = (i64::from(frame.width) * SUB, i64::from(frame.height) * SUB);
    let margin = 2 * camera.px_per_cell() * SUB;
    let mut feet: Vec<(u16, Vertex)> = Vec::new();
    for tree in grove.rows[from..to].iter().flatten() {
        let foot = camera.project(tree.foot);
        let near = |value: i64, side: i64| (-margin..side + margin).contains(&value);
        if !near(foot.sx, wide) || !near(foot.sy, high) {
            continue;
        }
        let unit = client_core::scene::FIXED_PER_UNIT as f64;
        if cleared([tree.foot[0] as f64 / unit, tree.foot[2] as f64 / unit]) {
            continue;
        }
        stamps.entry(tree.model).or_insert_with(|| {
            let model = grove.models.get(usize::from(tree.model))?.as_ref()?;
            Stamp::of(model, camera)
        });
        feet.push((tree.model, foot));
    }
    let stamps = &*stamps;
    in_bands(frame, depth, cores, &|band| {
        for (model, foot) in &feet {
            if let Some(Some(stamp)) = stamps.get(model) {
                let top = foot.sy.div_euclid(SUB) + stamp.top;
                if top < band.rows[1] && top + stamp.height > band.rows[0] {
                    stamp.press(band, *foot);
                }
            }
        }
    });
}
