//! Screen-space labels for the towns named in a scenario objective.

use raster2d::{Frame, Rgb};

use crate::text;

const INK: Rgb = [255, 222, 130];
const BACKING: Rgb = [20, 25, 30];
const SCALE: i64 = 2;
const PADDING: i64 = 4;
const HEIGHT: i64 = 7 * SCALE + 2 * PADDING;

pub(crate) fn draw(frame: &mut Frame, name: &str, x: i64, y: i64) {
    let width = i64::from(frame.width);
    let height = i64::from(frame.height);
    if !(0..width).contains(&x) || !(0..height).contains(&y) {
        return;
    }

    text::rect(frame, x - 4, y - 4, 9, 9, BACKING);
    text::rect(frame, x - 2, y - 2, 5, 5, INK);

    let label_width = text::width(name, SCALE) + 2 * PADDING;
    let left = (x - label_width / 2).clamp(0, (width - label_width).max(0));
    let top = if y >= HEIGHT + 7 {
        y - HEIGHT - 7
    } else {
        y + 7
    };
    text::rect(frame, left, top, label_width, HEIGHT, BACKING);
    text::draw(
        frame,
        name,
        left + PADDING,
        top + PADDING,
        SCALE,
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
