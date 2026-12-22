//! Screen-space labels for the towns, with those of the scenario's objective
//! in larger letters.

use raster2d::{Frame, Rgb};

use crate::skin::{Board, Face, Skin};
use crate::text;

const INK: Rgb = [255, 222, 130];
const BACKING: Rgb = [20, 25, 30];
const WHITE: Rgb = [250, 250, 246];
const SHADOW: Rgb = [24, 20, 18];
const PADDING: i64 = 4;

/// Marks a town at `(x, y)` with its name over it: in the original's large
/// lettering with a shadow where `skin` has it, else on a plate. A town that
/// is no `goal` of the scenario has smaller letters.
pub(crate) fn draw(
    frame: &mut Frame,
    skin: Option<&Skin>,
    name: &str,
    (x, y): (i64, i64),
    goal: bool,
) {
    let (face, scale) = if goal {
        (Face::Large, 2)
    } else {
        (Face::Body, 1)
    };
    let plate = 7 * scale + 2 * PADDING;
    let width = i64::from(frame.width);
    let height = i64::from(frame.height);
    if !(0..width).contains(&x) || !(0..height).contains(&y) {
        return;
    }

    text::rect(frame, x - 4, y - 4, 9, 9, BACKING);
    text::rect(frame, x - 2, y - 2, 5, 5, INK);

    if let Some(skin) = skin.filter(|skin| skin.installed()) {
        // The view is as wide as the interface is at a 4:3 window.
        let board = Board::of(frame.width, frame.width * 3 / 4);
        let wide = skin.width(&board, face, name);
        let high = skin.line(&board, face);
        let left = (x - wide / 2).clamp(0, (width - wide).max(0));
        // Over the town's roofs, which stand about the mark.
        let up = width / 28;
        let top = if y >= high + up { y - high - up } else { y + 7 };
        for (dx, dy, ink) in [(2, 2, SHADOW), (1, 1, SHADOW), (0, 0, WHITE)] {
            skin.write(
                frame,
                &board,
                face,
                name,
                (left + dx, top + dy),
                ink,
                i64::MAX,
            );
        }
        return;
    }

    let label_width = text::width(name, scale) + 2 * PADDING;
    let left = (x - label_width / 2).clamp(0, (width - label_width).max(0));
    let top = if y >= plate + 7 { y - plate - 7 } else { y + 7 };
    text::rect(frame, left, top, label_width, plate, BACKING);
    text::draw(
        frame,
        name,
        left + PADDING,
        top + PADDING,
        scale,
        INK,
        i64::MAX,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_at_the_top_left_stays_inside_the_view() {
        let ground = [0, 60, 0];
        let mut frame = Frame::new(100, 40, ground);
        draw(&mut frame, None, "Boston", (0, 0), true);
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
        draw(&mut frame, None, "Buffalo", (-1, 0), true);
        assert_eq!(frame.rgba, labeled, "an offscreen town draws nothing");
    }
}
