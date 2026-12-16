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

use raster2d::{Frame, Rgb, SUB};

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

/// Shades `base` by an outward surface `normal`, in any units. A zero
/// normal leaves the colour as it is.
pub fn shaded(base: Rgb, normal: [i128; 3]) -> Rgb {
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]) as f64;
    let dot = normal[0] * LIGHT[0] + normal[1] * LIGHT[1] + normal[2] * LIGHT[2];
    let light = (LIGHT[0] * LIGHT[0] + LIGHT[1] * LIGHT[1] + LIGHT[2] * LIGHT[2]) as f64;
    let cosine = if length > 0.0 {
        (dot as f64 / (length.sqrt() * light.sqrt())).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let level = (AMBIENT + DIFFUSE * cosine).round() as i128;
    base.map(|channel| ((i128::from(channel) * level) / 32) as u8)
}

/// The frame and its depth buffer.
pub(crate) struct Target<'a> {
    pub frame: &'a mut Frame,
    pub depth: &'a mut [i64],
}

/// Twice the signed area of `a → b → p` on the screen (y down): negative
/// when `p` is on the side a front face keeps its interior. The corners are
/// clipped, so the product fits 64 bits.
fn edge(a: Vertex, b: Vertex, px: i64, py: i64) -> i64 {
    (b.sx - a.sx) * (py - a.sy) - (b.sy - a.sy) * (px - a.sx)
}

/// Where the segment `a → b` crosses coordinate `limit` on `axis` (0 for
/// x, 1 for y); the other coordinate and the depth follow in proportion.
/// The endpoints differ on `axis`, since one is inside and one outside.
fn cross(a: Vertex, b: Vertex, axis: usize, limit: i64) -> Vertex {
    let coordinate = |v: Vertex| {
        if axis == 0 {
            v.sx
        } else {
            v.sy
        }
    };
    let span = i128::from(coordinate(b) - coordinate(a));
    let at = i128::from(limit) - i128::from(coordinate(a));
    let lerp = |from: i64, to: i64| -> i64 {
        let value = (i128::from(from) * span + i128::from(to - from) * at) / span;
        value.clamp(-i128::from(COORDINATE_LIMIT), i128::from(COORDINATE_LIMIT)) as i64
    };
    let depth = lerp(a.depth, b.depth);
    if axis == 0 {
        Vertex {
            sx: limit,
            sy: lerp(a.sy, b.sy),
            depth,
        }
    } else {
        Vertex {
            sx: lerp(a.sx, b.sx),
            sy: limit,
            depth,
        }
    }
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

impl Target<'_> {
    /// Draws one triangle of `colour`, clipped and depth-tested. A sample
    /// exactly on an edge is drawn: adjacent faces then share their edge
    /// without a gap, and the depth test orders what overlaps.
    pub fn triangle(&mut self, corners: [Vertex; 3], colour: Rgb) {
        let margin = CLIP_MARGIN_PX * SUB;
        let bounds = [
            (-margin, i64::from(self.frame.width) * SUB + margin),
            (-margin, i64::from(self.frame.height) * SUB + margin),
        ];
        let outside = |axis: usize| {
            corners.iter().all(|v| {
                let value = if axis == 0 { v.sx } else { v.sy };
                value < bounds[axis].0 || value > bounds[axis].1
            })
        };
        if outside(0) || outside(1) {
            return;
        }
        let mut poly = corners.to_vec();
        for (axis, low) in [(0usize, true), (0, false), (1, true), (1, false)] {
            let limit = if low { bounds[axis].0 } else { bounds[axis].1 };
            let inside = |v: &Vertex| {
                let value = if axis == 0 { v.sx } else { v.sy };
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
                    clipped.push(cross(previous, current, axis, limit));
                }
                if current_inside {
                    clipped.push(current);
                }
                previous = current;
                previous_inside = current_inside;
            }
            poly = clipped;
            if poly.is_empty() {
                return;
            }
        }
        for index in 1..poly.len().saturating_sub(1) {
            self.fill([poly[0], poly[index], poly[index + 1]], colour);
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
        let (width, height) = (i64::from(self.frame.width), i64::from(self.frame.height));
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
        let mut row = start;
        let depths = [a.depth, b.depth, c.depth];
        // The exact depth numerator of a sample, for the exact path.
        let weighted = |sample: [i64; 3]| -> i128 {
            i128::from(sample[0]) * i128::from(depths[0])
                + i128::from(sample[1]) * i128::from(depths[1])
                + i128::from(sample[2]) * i128::from(depths[2])
        };
        match gradient(corners, area, start, y_last - y_first) {
            // The depth in fixed point, carried by one add a pixel and one
            // a row. The loop is written out: three edge functions and
            // their steps, and one index for both buffers.
            Some([step_x, step_y, depth_start]) => {
                let [(dx0, dy0), (dx1, dy1), (dx2, dy2)] = increments;
                let [e0, e1, e2] = row;
                let (mut row_e0, mut row_e1, mut row_e2) = (e0, e1, e2);
                let word = u32::from_le_bytes([colour[0], colour[1], colour[2], 255]);
                let mut row_depth = depth_start;
                for y in y_first..=y_last {
                    let (mut e0, mut e1, mut e2) = (row_e0, row_e1, row_e2);
                    let mut depth = row_depth;
                    let first_pixel = (y * width + x_first) as usize;
                    for index in first_pixel..first_pixel + (x_last - x_first + 1) as usize {
                        if e0 <= 0 && e1 <= 0 && e2 <= 0 && depth < self.depth[index] {
                            self.depth[index] = depth;
                            self.frame.rgba[index * 4..index * 4 + 4]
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
                let mut row_sum = weighted(start);
                for y in y_first..=y_last {
                    let mut sample = row;
                    let mut sum = row_sum;
                    for x in x_first..=x_last {
                        if sample.iter().all(|value| *value <= 0) {
                            let depth =
                                (sum * i128::from(1 << GRAD_BITS) / i128::from(area)) as i64;
                            if depth < self.depth_at(x, y, width) {
                                self.depth[(y * width + x) as usize] = depth;
                                let index = (y * width + x) as usize * 4;
                                self.frame.rgba[index..index + 3].copy_from_slice(&colour);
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

    fn depth_at(&self, x: i64, y: i64, width: i64) -> i64 {
        self.depth[(y * width + x) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cleared frame and depth buffer for the body to draw into; the
    /// frame and the depths (unscaled) are returned for the assertions.
    fn drawn(width: u32, height: u32, body: impl FnOnce(&mut Target)) -> (Frame, Vec<i64>) {
        let mut frame = Frame::new(width, height, [0, 0, 0]);
        let mut depth = vec![i64::MAX; (width * height) as usize];
        body(&mut Target {
            frame: &mut frame,
            depth: &mut depth,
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
}
