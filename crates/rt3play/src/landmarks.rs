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

/// A town's mark and its name, as they are placed in a frame: in the original's
/// large lettering with a shadow where the skin has it, else on a plate. A town
/// that is no goal of the scenario has smaller letters.
pub(crate) struct Mark<'a> {
    skin: Option<(&'a Skin, Board)>,
    name: &'a str,
    at: (i64, i64),
    goal: bool,
    /// The name's left edge, top, width and height.
    label: [i64; 4],
}

/// The room between two names, in pixels.
const APART: i64 = 3;

impl<'a> Mark<'a> {
    /// `None` for a town that is not in the frame.
    pub fn of(
        frame: &Frame,
        skin: Option<&'a Skin>,
        name: &'a str,
        (x, y): (i64, i64),
        goal: bool,
    ) -> Option<Mark<'a>> {
        let (width, height) = (i64::from(frame.width), i64::from(frame.height));
        if !(0..width).contains(&x) || !(0..height).contains(&y) {
            return None;
        }
        // The view is as wide as the interface is at a 4:3 window.
        let skin = skin.filter(|skin| skin.installed());
        let skin = skin.map(|skin| (skin, Board::of(frame.width, frame.width * 3 / 4)));
        let (wide, high, up) = match &skin {
            // Over the town's roofs, which stand about the mark.
            Some((skin, board)) => {
                let face = face(goal);
                let wide = skin.width(board, face, name);
                (wide, skin.line(board, face), width / 28)
            }
            None => {
                let wide = text::width(name, scale(goal)) + 2 * PADDING;
                (wide, 7 * scale(goal) + 2 * PADDING, 7)
            }
        };
        let left = (x - wide / 2).clamp(0, (width - wide).max(0));
        let top = if y >= high + up { y - high - up } else { y + 7 };
        Some(Mark {
            skin,
            name,
            at: (x, y),
            goal,
            label: [left, top, wide, high],
        })
    }

    /// What it covers: the name and the mark.
    pub fn rects(&self) -> [[i64; 4]; 2] {
        [self.label, [self.at.0 - 4, self.at.1 - 4, 9, 9]]
    }

    /// Whether it lies clear of all of `taken`.
    pub fn has_room(&self, taken: &[[i64; 4]]) -> bool {
        let clear = |[ax, ay, aw, ah]: [i64; 4], [bx, by, bw, bh]: [i64; 4]| {
            ax + aw + APART <= bx
                || bx + bw + APART <= ax
                || ay + ah + APART <= by
                || by + bh + APART <= ay
        };
        let own = self.rects();
        taken
            .iter()
            .all(|other| own.iter().all(|own| clear(*own, *other)))
    }

    pub fn draw(&self, frame: &mut Frame) {
        let (x, y) = self.at;
        let [left, top, wide, high] = self.label;
        text::rect(frame, x - 4, y - 4, 9, 9, BACKING);
        text::rect(frame, x - 2, y - 2, 5, 5, INK);
        if let Some((skin, board)) = &self.skin {
            for (dx, dy, ink) in [(2, 2, SHADOW), (1, 1, SHADOW), (0, 0, WHITE)] {
                let at = (left + dx, top + dy);
                skin.write(frame, board, face(self.goal), self.name, at, ink, i64::MAX);
            }
            return;
        }
        text::rect(frame, left, top, wide, high, BACKING);
        text::draw(
            frame,
            self.name,
            left + PADDING,
            top + PADDING,
            scale(self.goal),
            INK,
            i64::MAX,
        );
    }
}

fn face(goal: bool) -> Face {
    if goal {
        Face::Large
    } else {
        Face::Body
    }
}

fn scale(goal: bool) -> i64 {
    if goal {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_at_the_top_left_stays_inside_the_view() {
        let ground = [0, 60, 0];
        let mut frame = Frame::new(100, 40, ground);
        let mark = |frame: &Frame, name, at| Mark::of(frame, None, name, at, true);
        let boston = mark(&frame, "Boston", (0, 0)).expect("in the frame");
        boston.draw(&mut frame);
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

        assert!(mark(&frame, "Buffalo", (-1, 0)).is_none());
        let taken = boston.rects();
        let near = Mark::of(&frame, None, "Lowell", (50, 14), false).expect("in it");
        assert!(!near.has_room(&taken), "their names would touch");
        let below = Mark::of(&frame, None, "Lowell", (50, 39), false).expect("in it");
        assert!(below.has_room(&[]) && below.has_room(&[[0, 0, 60, 8]]));
    }
}
