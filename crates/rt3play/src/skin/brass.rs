//! The brass buttons, one family for the game and the start screen: a plate with round ends of
//! any width, in all its states, with words in the original's Copperplate capitals and the
//! pictures it paints on its own buttons (`docs/evidence/original-buttons-v1.md`).
//!
//! Without an installation the same plate is drawn plainly.

use std::borrow::Cow;

use raster2d::{Frame, Rgb};

use super::{Board, Face, Picture, Skin};
use crate::text;

/// The words and pictures on brass.
pub const INK: Rgb = [38, 28, 12];

const BRASS: Rgb = [214, 192, 112];
const BRASS_DOWN: Rgb = [170, 146, 74];
const RIM: Rgb = [28, 16, 10];
/// What light falls on a button under the pointer.
const LIGHT: Rgb = [255, 250, 220];
/// What a chosen one is lit with, and what one that is not available lies in.
const CHOSEN: Rgb = [226, 232, 206];
const SHADOW: Rgb = [28, 16, 10];

/// How a button is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Way {
    /// Held down. It lies deeper then, and so does one that is chosen.
    pub down: bool,
    pub chosen: bool,
    /// Under the pointer.
    pub hovered: bool,
    /// It cannot be clicked now.
    pub closed: bool,
}

impl Way {
    fn sunk(self) -> bool {
        self.down || self.chosen
    }

    /// The colour its brass is mixed with, and how much of it, of 256.
    fn light(self) -> Option<(Rgb, u32)> {
        match self {
            Way { closed: true, .. } => Some((SHADOW, 120)),
            Way { hovered: true, .. } => Some((LIGHT, if self.down { 20 } else { 60 })),
            Way { chosen: true, .. } => Some((CHOSEN, 70)),
            _ => None,
        }
    }
}

/// A plate of the original's, at rest and pressed, and how wide it is for its height.
#[derive(Debug, Clone, Copy)]
pub struct Plate {
    bag: &'static str,
    up: usize,
    down: usize,
    ratio: f64,
}

/// The plate of the game's own buttons.
pub const PLATE: Plate = Plate {
    bag: "BuildingDetail.imb",
    up: 0,
    down: 1,
    ratio: 150.0 / 56.0,
};
/// That of the start screen's.
pub const START_PLATE: Plate = Plate {
    bag: "Setup_Buttons.imb",
    up: 3,
    down: 1,
    ratio: 512.0 / 98.0,
};

/// A picture that the original has painted on a button: its bag and its place there.
pub type Symbol = (&'static str, usize);

fn mixed(colour: &mut [u8], (with, share): (Rgb, u32)) {
    for (under, over) in colour.iter_mut().zip(with) {
        let mixed = u32::from(*under) * (256 - share) + u32::from(over) * share;
        *under = (mixed >> 8) as u8;
    }
}

impl Picture {
    /// The picture so narrow: its two ends, without what lies between.
    fn shortened(&self, w: i64) -> Picture {
        let (all, w) = (self.w as usize, w as usize);
        let (left, right) = (w / 2, w - w / 2);
        let row = |row: &[u8]| [&row[..left * 4], &row[(all - right) * 4..]].concat();
        let rows = self.rgba.chunks_exact(all * 4);
        Picture {
            w: w as u32,
            h: self.h,
            rgba: rows.flat_map(row).collect(),
        }
    }

    /// What is painted dark on a plate, without the plate and its rim: how much ink there is
    /// stands in for how much of the picture covers what is under it.
    fn ink(&self) -> Option<Picture> {
        /// From here on it is brass, and up to here ink alone.
        const LIMITS: [f64; 2] = [130.0, 50.0];
        let (w, h) = (self.w as usize, self.h as usize);
        let cover = |x: usize, y: usize| {
            let at = &self.rgba[(y * w + x) * 4..][..4];
            let light = 0.3 * f64::from(at[0]) + 0.59 * f64::from(at[1]) + 0.11 * f64::from(at[2]);
            let ink = ((LIMITS[0] - light) / (LIMITS[0] - LIMITS[1])).clamp(0.0, 1.0);
            (ink * f64::from(at[3])) as u8
        };
        // Inside the rim, and the shadow under it.
        let inner = (w / 9..w - w / 7, h / 9..h - h / 5);
        let painted: Vec<(usize, usize)> = inner
            .1
            .flat_map(|y| inner.0.clone().map(move |x| (x, y)))
            .filter(|(x, y)| cover(*x, *y) > 90)
            .collect();
        let x = painted.iter().map(|(x, _)| *x);
        let y = painted.iter().map(|(_, y)| *y);
        let (left, right) = (x.clone().min()?, x.max()? + 1);
        let (top, bottom) = (y.clone().min()?, y.max()? + 1);
        let rows = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
        let rgba = rows.flat_map(|(x, y)| [255, 255, 255, cover(x, y)]);
        Some(Picture {
            w: (right - left) as u32,
            h: (bottom - top) as u32,
            rgba: rgba.collect(),
        })
    }
}

impl Skin {
    /// Draws a plate of any size: its ends keep their round corners, and what lies between them
    /// is longer or shorter.
    pub fn plate(&self, frame: &mut Frame, plate: Plate, room: [i64; 4], way: Way) {
        if !self.painted_plate(frame, plate, room, way) {
            plain_plate(frame, room, way);
        }
    }

    fn painted_plate(
        &self,
        frame: &mut Frame,
        plate: Plate,
        [x, y, w, h]: [i64; 4],
        way: Way,
    ) -> bool {
        if w <= 0 || h <= 0 {
            return true;
        }
        let whole = ((h as f64 * plate.ratio).round() as i64).max(8);
        let index = if way.sunk() { plate.down } else { plate.up };
        let picture = self.picture(plate.bag, index, whole as u32, h as u32);
        let Some(picture) = picture else {
            return false;
        };
        let mut drawn = match w >= whole {
            true => picture.widened(w - whole, [whole / 4, whole * 3 / 4]),
            false => picture.shortened(w),
        };
        if let Some(light) = way.light() {
            for pixel in drawn.rgba.as_chunks_mut::<4>().0 {
                mixed(&mut pixel[..3], light);
            }
        }
        drawn.over(frame, x, y, None);
        true
    }

    /// How wide a button has to be for its words: with the plate's round ends.
    pub fn brass_width(&self, board: &Board, words: &str, high: i64) -> i64 {
        self.width(board, Face::Plate, words) + 2 * rim(high) + 2
    }

    /// The largest of the faces in which words have room on a button.
    pub fn brass_face(
        &self,
        board: &Board,
        words: &str,
        [w, h]: [i64; 2],
        faces: &[Face],
    ) -> Option<Face> {
        let room = w - 2 * rim(h);
        let mut faces = faces.iter().copied();
        faces.find(|face| self.width(board, *face, words) <= room)
    }

    /// Writes words in the middle of a button, in the largest of the faces in which they have
    /// room. Those that have none in any are noted, and end in dots.
    pub fn on_brass(
        &self,
        frame: &mut Frame,
        board: &Board,
        words: &str,
        [x, y, w, h]: [i64; 4],
        faces: &[Face],
    ) {
        let found = self.brass_face(board, words, [w, h], faces);
        let face = found.or(faces.last().copied()).unwrap_or(Face::PlateSmall);
        let words = match found {
            Some(_) => Cow::Borrowed(words),
            None => {
                // Without the art a square has a word where its picture would be, as much of it
                // as there is room for: the help says the rest.
                if self.installed() || w > 2 * h {
                    let size = [board.w, w as f64, h as f64].map(|size| size.round() as i64);
                    let mut cramped = self.cramped.borrow_mut();
                    cramped.insert(format!("{words}: {size:?}"));
                }
                self.cut_short(board, face, words, w - 2 * rim(h))
            }
        };
        let wide = self.width(board, face, &words);
        // The letters that stand out have a colour of their own.
        let painted = face == Face::Raised && self.installed();
        let ink = if painted { [255; 3] } else { INK };
        // Capitals leave the foot of their line empty.
        let lift = match face {
            Face::Plate | Face::PlateSmall | Face::PlateLarge => self.line(board, face) / 12,
            _ => 0,
        };
        let at = (
            x + (w - wide) / 2,
            y + (h - self.line(board, face)) / 2 - lift,
        );
        self.write(frame, board, face, &words, at, ink, x + w);
    }

    /// The words that found no room on their buttons since the art was read, each with the
    /// width of the board and the size of its button: none, if all is laid out well.
    pub fn cramped(&self) -> Vec<String> {
        self.cramped.borrow().iter().cloned().collect()
    }

    /// The words, wherever they stood, that lost their end for want of room since the art was
    /// read. What is shortened on purpose ends in dots and is not among them.
    pub fn cut(&self) -> Vec<String> {
        self.cut.borrow().iter().cloned().collect()
    }

    /// Words that end in dots where there is no room for all of them.
    pub fn cut_short<'a>(
        &self,
        board: &Board,
        face: Face,
        words: &'a str,
        room: i64,
    ) -> Cow<'a, str> {
        let wide = |words: &str| self.width(board, face, words);
        if wide(words) <= room {
            return Cow::Borrowed(words);
        }
        let ends = words.char_indices().rev().map(|(end, _)| end);
        let short = |end: usize| format!("{}...", words[..end].trim_end_matches([' ', '(']));
        let fits = ends.map(short).find(|words| wide(words) <= room);
        Cow::Owned(fits.unwrap_or_default())
    }

    /// How wide and high the picture that is painted on a button of the original stands on one
    /// that is so high.
    pub fn symbol_size(&self, symbol: Symbol, high: i64) -> Option<[i64; 2]> {
        let ink = self.symbol(symbol, high)?;
        Some([i64::from(ink.w), i64::from(ink.h)])
    }

    /// Draws that picture alone with its corner at a place.
    pub fn draw_symbol(
        &self,
        frame: &mut Frame,
        symbol: Symbol,
        high: i64,
        (x, y): (i64, i64),
        ink: Rgb,
    ) {
        if let Some(picture) = self.symbol(symbol, high) {
            picture.over(frame, x, y, Some(ink));
        }
    }

    fn symbol(&self, (bag, index): Symbol, high: i64) -> Option<Picture> {
        let bags = &self.art.as_ref()?.bags;
        let [w, h] = bags.get(&bag.to_ascii_lowercase())?.screen_size(index)?;
        let wide = f64::from(w) / f64::from(h.max(1.0)) * high as f64;
        let (w, h) = (wide.round() as u32, u32::try_from(high).ok()?);
        self.picture(bag, index, w, h)?.ink()
    }
}

/// How much of a button its round end takes, that no words stand on it.
pub fn rim(high: i64) -> i64 {
    (high / 6).max(2)
}

/// A plate without the art, in the same shape.
fn plain_plate(frame: &mut Frame, [x, y, w, h]: [i64; 4], way: Way) {
    let round = (h / 5).min(w / 2) as f64;
    // How far a row begins from the side, so many pixels inside the plate's edge.
    let begins = |row: i64, inside: i64| {
        let down = (row - inside).min(h - 1 - inside - row) as f64 + 0.5;
        let up = (round - inside as f64 - down).max(0.0);
        let round = (round - inside as f64).max(0.0);
        inside + (round - (round * round - up * up).max(0.0).sqrt()).round() as i64
    };
    let mut brass = if way.sunk() { BRASS_DOWN } else { BRASS };
    // A chosen one has a pale rim here.
    let rim = if way.chosen { CHOSEN } else { RIM };
    let light = Way {
        chosen: false,
        ..way
    };
    if let Some(light) = light.light() {
        mixed(&mut brass, light);
    }
    for row in 0..h {
        let from = begins(row, 0);
        text::rect(frame, x + from, y + row, w - 2 * from, 1, rim);
        if row > 0 && row < h - 1 {
            let from = begins(row, 1);
            text::rect(frame, x + from, y + row, w - 2 * from, 1, brass);
        }
    }
}
