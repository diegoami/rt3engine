//! Screen-space labels for the towns named in a scenario objective.

use raster2d::{Frame, Rgb};

const INK: Rgb = [255, 222, 130];
const BACKING: Rgb = [20, 25, 30];
const SCALE: i64 = 2;
const ADVANCE: i64 = 6 * SCALE;
const PADDING: i64 = 4;
const HEIGHT: i64 = 7 * SCALE + 2 * PADDING;

pub(crate) fn draw(frame: &mut Frame, name: &str, x: i64, y: i64) {
    let width = i64::from(frame.width);
    let height = i64::from(frame.height);
    if !(0..width).contains(&x) || !(0..height).contains(&y) {
        return;
    }

    rect(frame, x - 4, y - 4, 9, 9, BACKING);
    rect(frame, x - 2, y - 2, 5, 5, INK);

    let label_width = name.chars().count() as i64 * ADVANCE - SCALE + 2 * PADDING;
    let left = (x - label_width / 2).clamp(0, (width - label_width).max(0));
    let top = if y >= HEIGHT + 7 {
        y - HEIGHT - 7
    } else {
        y + 7
    };
    rect(frame, left, top, label_width, HEIGHT, BACKING);
    for (index, letter) in name.chars().enumerate() {
        let start = left + PADDING + index as i64 * ADVANCE;
        for (row, bits) in glyph(letter).into_iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    rect(
                        frame,
                        start + col * SCALE,
                        top + PADDING + row as i64 * SCALE,
                        SCALE,
                        SCALE,
                        INK,
                    );
                }
            }
        }
    }
}

fn rect(frame: &mut Frame, x: i64, y: i64, w: i64, h: i64, colour: Rgb) {
    let right = (x + w).min(i64::from(frame.width));
    let bottom = (y + h).min(i64::from(frame.height));
    for row in y.max(0)..bottom {
        for col in x.max(0)..right {
            let offset = (row as usize * frame.width as usize + col as usize) * 4;
            frame.rgba[offset..offset + 3].copy_from_slice(&colour);
        }
    }
}

// Five bits per row, most significant bit on the left. The shipped scenario
// objective names use this uppercase Latin alphabet.
fn glyph(letter: char) -> [u8; 7] {
    match letter.to_ascii_uppercase() {
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1e],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'G' => [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0e],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x0a, 0x0a, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0a],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        ' ' => [0; 7],
        '-' => [0, 0, 0, 0x0e, 0, 0, 0],
        _ => [0x0e, 0x11, 0x01, 0x06, 0x04, 0, 0x04],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_at_the_top_left_stays_inside_the_view() {
        let ground = [0, 60, 0];
        let mut frame = Frame::new(100, 40, ground);
        draw(&mut frame, "Boston", 0, 0);
        assert_eq!(
            frame.pixel(0, 0),
            INK,
            "the town marker stays at its anchor"
        );
        assert_eq!(frame.pixel(0, 7), BACKING, "the plate is below the marker");
        assert_eq!(frame.pixel(4, 11), INK, "the first letter is visible");
        assert_eq!(
            frame.pixel(78, 20),
            ground,
            "the plate ends before this pixel"
        );

        let labeled = frame.rgba.clone();
        draw(&mut frame, "Buffalo", -1, 0);
        assert_eq!(frame.rgba, labeled, "an offscreen town draws nothing");
    }
}
