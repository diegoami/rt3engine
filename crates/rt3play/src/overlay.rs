//! Screen-space previews over the world's frame (#312): the Station
//! tool's footprint, connection points and catchment, and the Track
//! tool's join points and snap. They are drawn after the scene, so they
//! stand for what a click would build and never for something built.

use raster2d::{Frame, Rgb};

/// A preview the session would accept.
pub(crate) const OK: Rgb = [120, 220, 140];
/// A preview the session would refuse.
pub(crate) const REFUSED: Rgb = [235, 96, 84];
/// A point a track can join.
pub(crate) const JOIN: Rgb = [255, 170, 60];
/// The point a click would snap to.
pub(crate) const SNAP: Rgb = [255, 255, 255];
/// The border between two territories, and how much of it shows, of 256.
pub(crate) const BORDER: Rgb = [250, 238, 196];
pub(crate) const BORDER_SHARE: u32 = 176;
/// The bank of a river, as far as nothing can be built in it.
pub(crate) const BANK: Rgb = [120, 190, 255];
const EDGE: Rgb = [12, 14, 18];

fn plot(frame: &mut Frame, x: i64, y: i64, colour: Rgb) {
    if x < 0 || y < 0 || x >= i64::from(frame.width) || y >= i64::from(frame.height) {
        return;
    }
    let offset = (y as usize * frame.width as usize + x as usize) * 4;
    frame.rgba[offset..offset + 3].copy_from_slice(&colour);
}

/// A straight line of pixels between two points of the frame.
pub(crate) fn line(frame: &mut Frame, from: (f64, f64), to: (f64, f64), colour: Rgb) {
    let (mut x, mut y) = (from.0.round() as i64, from.1.round() as i64);
    let (tx, ty) = (to.0.round() as i64, to.1.round() as i64);
    let (dx, dy) = ((tx - x).abs(), -(ty - y).abs());
    let (sx, sy) = (if x < tx { 1 } else { -1 }, if y < ty { 1 } else { -1 });
    let mut error = dx + dy;
    loop {
        plot(frame, x, y, colour);
        if (x, y) == (tx, ty) {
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
    }
}

/// A quiet line, mixed into what is there: a border, which must not
/// be taken for track.
pub(crate) fn faint(frame: &mut Frame, from: (f64, f64), to: (f64, f64), colour: Rgb, share: u32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = dx.abs().max(dy.abs()).ceil().clamp(1.0, 4_096.0) as i64;
    for step in 0..=steps {
        let part = step as f64 / steps as f64;
        let (x, y) = (
            (from.0 + dx * part).floor() as i64,
            (from.1 + dy * part).floor() as i64,
        );
        if x < 0 || y < 0 || x >= i64::from(frame.width) || y >= i64::from(frame.height) {
            continue;
        }
        let at = (y as usize * frame.width as usize + x as usize) * 4;
        for (under, over) in frame.rgba[at..at + 3].iter_mut().zip(colour) {
            let mixed = u32::from(*under) * (256 - share) + u32::from(over) * share;
            *under = (mixed >> 8) as u8;
        }
    }
}

/// A line three pixels wide with a dark edge: over track, it is seen on any ground.
pub(crate) fn band(frame: &mut Frame, from: (f64, f64), to: (f64, f64), colour: Rgb) {
    // Of a line far longer than the frame only what can be seen is walked.
    let far = 4.0 * f64::from(frame.width.max(frame.height));
    if [from.0, from.1, to.0, to.1].iter().any(|at| at.abs() > far) {
        return;
    }
    let shifted = |(x, y): (f64, f64), by: (f64, f64)| (x + by.0, y + by.1);
    for by in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
        line(frame, shifted(from, by), shifted(to, by), EDGE);
    }
    for by in [(0.0, 0.0), (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        line(frame, shifted(from, by), shifted(to, by), colour);
    }
}

/// A closed outline through the points, as far as the frame holds it.
pub(crate) fn outline(frame: &mut Frame, points: &[(f64, f64)], colour: Rgb) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return;
    };
    let closing = [*last, *first];
    for pair in points.windows(2).chain(std::iter::once(&closing[..])) {
        line(frame, pair[0], pair[1], colour);
    }
}

/// A small square mark with a dark edge, centred on a point.
pub(crate) fn mark(frame: &mut Frame, at: (f64, f64), colour: Rgb) {
    let (x, y) = (at.0.round() as i64, at.1.round() as i64);
    for row in y - 3..=y + 3 {
        for col in x - 3..=x + 3 {
            let edge = (row - y).abs() == 3 || (col - x).abs() == 3;
            plot(frame, col, row, if edge { EDGE } else { colour });
        }
    }
}

/// A round mark with a dark edge, larger than [`mark`]: a building or a train in an overview.
pub(crate) fn sign(frame: &mut Frame, at: (f64, f64), colour: Rgb) {
    let (x, y) = (at.0.round() as i64, at.1.round() as i64);
    for row in -7..=7_i64 {
        for col in -7..=7_i64 {
            let away = row * row + col * col;
            if away <= 50 {
                plot(
                    frame,
                    x + col,
                    y + row,
                    if away > 30 { EDGE } else { colour },
                );
            }
        }
    }
}

/// A round plate with a dark edge, large enough for a figure.
pub(crate) fn badge(frame: &mut Frame, at: (f64, f64), colour: Rgb) {
    let (x, y) = (at.0.round() as i64, at.1.round() as i64);
    for row in -11..=11_i64 {
        for col in -11..=11_i64 {
            let away = row * row + col * col;
            if away <= 125 {
                let ink = if away > 90 { EDGE } else { colour };
                plot(frame, x + col, y + row, ink);
            }
        }
    }
}

/// A tip on the rim of a [`badge`] that points in a direction, a vector of length 1.
pub(crate) fn tip(frame: &mut Frame, at: (f64, f64), toward: (f64, f64), colour: Rgb) {
    let across = (-toward.1, toward.0);
    for step in 0..=36 {
        let out = 9.0 + f64::from(step) * 0.5;
        let wide = (27.0 - out) * 0.6;
        for aside in -24..=24 {
            let aside = f64::from(aside) * 0.5;
            if aside.abs() <= wide {
                let rim = aside.abs() > wide - 1.6;
                let (x, y) = (
                    at.0 + toward.0 * out + across.0 * aside,
                    at.1 + toward.1 * out + across.1 * aside,
                );
                plot(
                    frame,
                    x.round() as i64,
                    y.round() as i64,
                    if rim { EDGE } else { colour },
                );
            }
        }
    }
}

/// A load that lies somewhere: a dark box, as wide as it is full.
pub(crate) fn box_of(frame: &mut Frame, at: (f64, f64), full: f32) {
    let (x, y) = (at.0.round() as i64, at.1.round() as i64);
    let half = (5.0 * full).round().max(1.0) as i64;
    for row in y - 1..=y + 1 {
        for col in x - half..=x + half {
            plot(frame, col, row, EDGE);
        }
    }
}

/// A peak that stands on a point: where something is dearest.
pub(crate) fn peak(frame: &mut Frame, at: (f64, f64), colour: Rgb) {
    let (x, y) = (at.0.round() as i64, at.1.round() as i64);
    for up in 0..=18 {
        let half = (18 - up) / 3;
        for col in x - half - 1..=x + half + 1 {
            let edge = up == 0 || (col - x).abs() > half;
            plot(frame, col, y - up, if edge { EDGE } else { colour });
        }
    }
}

/// A ring round a point: the mark of a town a station would serve.
pub(crate) fn ring(frame: &mut Frame, at: (f64, f64), colour: Rgb) {
    let (x, y) = (at.0.round() as i64, at.1.round() as i64);
    for row in y - 7..=y + 7 {
        for col in x - 7..=x + 7 {
            let distance = ((col - x) * (col - x) + (row - y) * (row - y)) as f64;
            if (distance.sqrt() - 6.0).abs() <= 0.75 {
                plot(frame, col, row, colour);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_ends_where_it_is_told_and_stops_at_the_frame() {
        let mut frame = Frame::new(20, 10, [0, 0, 0]);
        line(&mut frame, (2.0, 2.0), (8.0, 2.0), OK);
        assert_eq!(frame.pixel(2, 2), OK);
        assert_eq!(frame.pixel(8, 2), OK);
        assert_eq!(frame.pixel(9, 2), [0, 0, 0]);
        // A line that leaves the frame draws only what is in it.
        line(&mut frame, (15.0, 5.0), (40.0, 5.0), REFUSED);
        assert_eq!(frame.pixel(19, 5), REFUSED);
        let drawn = frame
            .rgba
            .iter()
            .filter(|byte| **byte == REFUSED[0])
            .count();
        assert_eq!(drawn, 5);
    }

    #[test]
    fn an_outline_closes_and_a_mark_has_an_edge() {
        let mut frame = Frame::new(30, 30, [0, 0, 0]);
        let square = [(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)];
        outline(&mut frame, &square, OK);
        assert_eq!(frame.pixel(10, 5), OK, "the top side");
        assert_eq!(frame.pixel(5, 10), OK, "the closing side");
        assert_eq!(frame.pixel(10, 10), [0, 0, 0], "the inside is empty");

        mark(&mut frame, (20.0, 20.0), SNAP);
        assert_eq!(frame.pixel(20, 20), SNAP);
        assert_eq!(frame.pixel(17, 20), EDGE);
        assert_eq!(frame.pixel(24, 24), [0, 0, 0], "the corners are not drawn");

        ring(&mut frame, (10.0, 22.0), JOIN);
        assert_eq!(frame.pixel(16, 22), JOIN, "the ring's east point");
        assert_eq!(frame.pixel(10, 22), [0, 0, 0], "the ring's centre is empty");
    }
}
