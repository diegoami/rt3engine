//! Trees by the thousand: each kind is drawn once for a view, as a small
//! picture with its depths, and stamped wherever one stands
//! (`docs/evidence/woods-v1.md`). Under this camera a thing looks the same
//! wherever it is, so the picture is what drawing the model there would give,
//! to a pixel.

use std::collections::HashMap;
use std::rc::Rc;

use client_core::scene::Model;
use client_core::WorldPoint;
use raster2d::{Frame, SUB};

use crate::raster::{Target, GRAD_BITS};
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

/// All the trees of a map.
#[derive(Debug, Clone, Default)]
pub struct Grove {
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
        Grove { models, rows }
    }

    /// How many trees there are.
    pub fn len(&self) -> usize {
        self.rows.iter().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A model as seen from the camera, its foot at a pixel's middle.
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
        // Any point will do for the foot.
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
        let mut target = Target {
            frame: &mut frame,
            depth: &mut depth,
            sieve: false,
            sun: true,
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

    fn press(&self, target: &mut Target, foot: Vertex) {
        let (wide, high) = (
            i64::from(target.frame.width),
            i64::from(target.frame.height),
        );
        let x0 = foot.sx.div_euclid(SUB) + self.left;
        let y0 = foot.sy.div_euclid(SUB) + self.top;
        let (first, last) = ((-x0).max(0), (wide - x0).min(self.width));
        let deep = foot.depth << GRAD_BITS;
        for y in (-y0).max(0)..(high - y0).min(self.height) {
            for x in first..last {
                let from = (y * self.width + x) as usize;
                let own = self.depth[from];
                let to = ((y0 + y) * wide + x0 + x) as usize;
                if own != i64::MAX && own + deep < target.depth[to] {
                    target.depth[to] = own + deep;
                    target.frame.rgba[to * 4..to * 4 + 4]
                        .copy_from_slice(&self.rgba[from * 4..from * 4 + 4]);
                }
            }
        }
    }
}

/// Draws the trees in view, but for those on a `cleared` place.
pub(crate) fn draw(
    target: &mut Target,
    camera: &Camera3,
    grove: &Grove,
    rows: (f64, f64),
    cleared: &dyn Fn(WorldPoint) -> bool,
) {
    if camera.px_per_cell() < TREES_FROM {
        return;
    }
    let mut stamps: HashMap<u16, Option<Stamp>> = HashMap::new();
    let cell = client_core::scene::CELL_UNITS as f64;
    let row = |at: f64| (at / cell).floor().clamp(0.0, grove.rows.len() as f64) as usize;
    // A tall tree stands in the frame from a row or two outside it.
    let (from, to) = (row(rows.0 - 3.0 * cell), row(rows.1 + 2.0 * cell));
    let (wide, high) = (
        i64::from(target.frame.width) * SUB,
        i64::from(target.frame.height) * SUB,
    );
    let margin = 2 * camera.px_per_cell() * SUB;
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
        let stamp = stamps.entry(tree.model).or_insert_with(|| {
            let model = grove.models.get(usize::from(tree.model))?.as_ref()?;
            Stamp::of(model, camera)
        });
        if let Some(stamp) = stamp {
            stamp.press(target, foot);
        }
    }
}
