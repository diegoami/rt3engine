//! Screen-space labels for the towns, with those of the scenario's objective
//! in larger letters; and the plates that name the player's own stations and
//! trains, and the coins on industries, which are no part of the world (#416).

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
        self.rects().iter().all(|own| has_room(*own, taken))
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

/// Whether a rectangle lies clear of all of `taken`.
pub(crate) fn has_room([ax, ay, aw, ah]: [i64; 4], taken: &[[i64; 4]]) -> bool {
    taken.iter().all(|[bx, by, bw, bh]| {
        ax + aw + APART <= *bx
            || bx + bw + APART <= ax
            || ay + ah + APART <= *by
            || by + bh + APART <= ay
    })
}

/// What a plate names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Names {
    /// A station: amber letters on a dark plate, under it.
    Station,
    /// A train: dark letters on brass, over it, or beside one that runs up or down the
    /// screen, so that the plate does not hide it.
    Train { upright: bool },
}

/// The amber of a station, as on the radar, and the brass of a train.
const STATION: Rgb = [255, 206, 84];
const BRASS: Rgb = [250, 226, 140];
const DARK: Rgb = [38, 28, 12];

/// A plate with a name, and a line from it to what it names. A town's name has
/// none, so that a station is told from its town.
pub(crate) struct Plate<'a> {
    skin: Option<(&'a Skin, Board)>,
    words: &'a str,
    names: Names,
    at: (i64, i64),
    rect: [i64; 4],
}

impl<'a> Plate<'a> {
    /// A plate `away` pixels from what is at `at`: on its own side of it, or on
    /// another where that is `taken`; `None` for what is not in the frame, and for
    /// a station's that has no room at all.
    pub fn of(
        frame: &Frame,
        skin: Option<&'a Skin>,
        (names, words): (Names, &'a str),
        at: (i64, i64),
        away: i64,
        taken: &[[i64; 4]],
    ) -> Option<Plate<'a>> {
        let (width, height) = (i64::from(frame.width), i64::from(frame.height));
        let (x, y) = at;
        if !(0..width).contains(&x) || !(0..height).contains(&y) {
            return None;
        }
        let skin = skin.filter(|skin| skin.installed());
        let skin = skin.map(|skin| (skin, Board::of(frame.width, frame.width * 3 / 4)));
        let (wide, high) = match &skin {
            Some((skin, board)) => (
                skin.width(board, Face::Body, words),
                skin.line(board, Face::Body),
            ),
            None => (text::width(words, 1), 9),
        };
        let (w, h) = (wide + 2 * PADDING, high + 2);
        let middle = (x - w / 2).clamp(0, (width - w).max(0));
        let over = [middle, y - away - h, w, h];
        let under = [middle, y + away, w, h];
        let beside = [[x + away, y - h / 2, w, h], [x - away - w, y - h / 2, w, h]];
        let sides = match names {
            Names::Station => [under, beside[0], beside[1], over],
            Names::Train { upright: false } => [over, beside[0], beside[1], under],
            Names::Train { upright: true } => [beside[0], beside[1], over, under],
        };
        let inside = |[left, top, w, h]: &[i64; 4]| {
            *left >= 0 && *top >= 0 && left + w <= width && top + h <= height
        };
        let free = sides
            .iter()
            .find(|side| inside(side) && has_room(**side, taken));
        // A train is always named: over other names where it must be.
        let rect = match (free, names) {
            (Some(free), _) => *free,
            (None, Names::Station) => return None,
            (None, Names::Train { .. }) => *sides.iter().find(|side| inside(side))?,
        };
        Some(Plate {
            skin,
            words,
            names,
            at,
            rect,
        })
    }

    /// What it covers.
    pub fn rect(&self) -> [i64; 4] {
        self.rect
    }

    pub fn draw(&self, frame: &mut Frame) {
        let (paper, ink) = match self.names {
            Names::Station => (BACKING, STATION),
            Names::Train { .. } => (BRASS, DARK),
        };
        let line = match self.names {
            Names::Station => STATION,
            Names::Train { .. } => BRASS,
        };
        let [left, top, w, h] = self.rect;
        // The line ends at the plate's nearest point.
        let (x, y) = self.at;
        let near = (x.clamp(left, left + w - 1), y.clamp(top, top + h - 1));
        let point = |(x, y): (i64, i64)| (x as f64, y as f64);
        for (by, colour) in [(1, DARK), (0, line)] {
            let from = point((near.0 + by, near.1 + by));
            crate::overlay::line(frame, from, point((x + by, y + by)), colour);
        }
        text::rect(frame, left - 1, top - 1, w + 2, h + 2, line);
        text::rect(frame, left, top, w, h, paper);
        let at = (left + PADDING, top + 1);
        match &self.skin {
            Some((skin, board)) => {
                skin.write(frame, board, Face::Body, self.words, at, ink, i64::MAX)
            }
            None => text::draw(frame, self.words, at.0, at.1, 1, ink, i64::MAX),
        }
    }
}

/// The coin on an industry: for sale and within the company's cash, for sale and
/// dearer, or the company's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Coin {
    Payable,
    Dear,
    Own,
}

/// Half a coin's width in pixels.
const COIN: i64 = 6;

/// What a coin at a point covers.
pub(crate) fn coin_rect((x, y): (i64, i64)) -> [i64; 4] {
    [x - COIN, y - COIN, 2 * COIN + 1, 2 * COIN + 1]
}

/// Draws a coin with a dollar on it; the company's own is green.
pub(crate) fn coin(frame: &mut Frame, (x, y): (i64, i64), coin: Coin) {
    let paper = match coin {
        Coin::Payable => [255, 214, 92],
        Coin::Dear => [150, 132, 88],
        Coin::Own => [132, 226, 150],
    };
    for row in -COIN..=COIN {
        for col in -COIN..=COIN {
            let far = row * row + col * col;
            if far <= COIN * COIN + 2 {
                let edge = far > (COIN - 1) * (COIN - 1) + 2;
                text::rect(
                    frame,
                    x + col,
                    y + row,
                    1,
                    1,
                    if edge { DARK } else { paper },
                );
            }
        }
    }
    text::draw(frame, "$", x - 2, y - 3, 1, DARK, i64::MAX);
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

    #[test]
    fn a_plate_moves_aside_for_a_name_and_a_train_always_has_one() {
        let frame = Frame::new(200, 120, [0, 60, 0]);
        let at = (100, 60);
        let plate = |names, taken: &[[i64; 4]]| {
            let plate = Plate::of(&frame, None, (names, "Lowell"), at, 12, taken);
            plate.map(|plate| plate.rect())
        };
        let station = plate(Names::Station, &[]).expect("under it");
        let level = Names::Train { upright: false };
        let train = plate(level, &[]).expect("over it");
        assert_eq!((station[1], train[1] + train[3]), (72, 48));
        let aside = plate(Names::Station, &[station]).expect("beside it");
        assert!(aside[0] > at.0 && has_room(aside, &[station]));
        let all = [[0, 0, 200, 120]];
        assert_eq!(plate(Names::Station, &all), None);
        assert_eq!(plate(level, &all), Some(train));
        let up = plate(Names::Train { upright: true }, &[]).expect("beside it");
        assert!(up[0] > at.0 && up[1] < at.1 && at.1 < up[1] + up[3]);
        let off = Plate::of(&frame, None, (level, "1"), (201, 60), 12, &[]);
        assert!(off.is_none());
    }
}
