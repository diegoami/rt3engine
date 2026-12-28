//! Screen-space labels for the towns, with those of the scenario's objective
//! in larger letters; and the plates that name the player's own stations and
//! trains, and the coins on industries, which are no part of the world (#416).

use raster2d::{Frame, Rgb};

use crate::skin::{Board, Face, Skin};
use crate::text;

const INK: Rgb = [255, 222, 130];
const BACKING: Rgb = [20, 25, 30];
const WHITE: Rgb = [250, 250, 246];
/// Measured in the original's *Thames River*.
const YELLOW: Rgb = [254, 254, 174];
const SHADOW: Rgb = [24, 20, 18];
const PADDING: i64 = 4;

/// A town's mark and its name, as they are placed in a frame: in the original's
/// large lettering with a shadow where the skin has it, else on a plate. A town
/// that is no goal of the scenario has smaller letters.
pub(crate) struct Mark<'a> {
    skin: Option<(&'a Skin, Board)>,
    name: &'a str,
    at: (i64, i64),
    style: Style,
    /// The name's left edge, top, width and height.
    label: [i64; 4],
    /// The stars under it: which image of the original's they are, and their place.
    stars: Option<(usize, [i64; 4])>,
    /// Whether it is a river's or a sea's, which has no mark.
    of_land: bool,
}

/// How a town's name is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Style {
    pub size: Size,
    /// How much of it shows, of 256.
    pub shows: u32,
}

/// How large it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Size {
    /// One of two, where all towns are as near.
    Flat { large: bool },
    /// So many times the original's smallest, 1 or more.
    Grown(f64),
}

impl Style {
    /// For a town of the objective, or another, where all are as near.
    pub fn flat(goal: bool) -> Style {
        Style {
            size: Size::Flat { large: goal },
            shows: 256,
        }
    }

    /// In perspective, for a town so many world units from the eye that is drawn so large
    /// beside one in the middle: as the original has them, larger the nearer they are, and
    /// paler toward the horizon. Beyond that there is none. One of the objective is never as
    /// small as others.
    pub fn at(nearness: f64, away: f64, goal: bool) -> Option<Style> {
        let least = if goal { GOAL } else { 1.0 };
        let shows = (nearness - LAST) / (PALE_FROM - LAST);
        (shows > 0.0).then(|| Style {
            size: Size::Grown((SMALL_FROM / away.max(1.0)).sqrt().clamp(least, LARGEST)),
            shows: (PALEST + (256.0 - PALEST) * shows.min(1.0)) as u32,
        })
    }

    fn grown(&self) -> Option<f64> {
        match self.size {
            Size::Flat { .. } => None,
            Size::Grown(times) => Some(times),
        }
    }

    /// Whether the plain letters are the large ones, where there are no others.
    fn is_large(&self) -> bool {
        match self.size {
            Size::Flat { large } => large,
            Size::Grown(times) => times > 1.5,
        }
    }
}

/// From so many world units on the original's names have their smallest size, and nearer by
/// they are larger by the root of it (measured, `docs/evidence/town-stars-v1.md`).
const SMALL_FROM: f64 = 4096.0;
/// Nearer than that a town is over the picture's upper edge.
const LARGEST: f64 = 4.0;
const GOAL: f64 = 1.25;
/// A name is whole from this nearness on, and the last there is is at the next, with so much
/// of 256 of it to be seen.
const PALE_FROM: f64 = 0.3;
const LAST: f64 = 0.05;
const PALEST: f64 = 70.0;

/// The room between two names, in pixels.
const APART: i64 = 3;

/// The original's image bag of stars: 30 images for each of five stars, each a little wider.
const STARS: &str = "CityStars.imb";
const IN_A_STAR: f64 = 30.0;
const IMAGES: usize = 150;
/// How large they are against their own size, under a name of the smallest size: measured on
/// its pictures. They grow with the name.
const STAR_SIZE: f64 = 0.405;

impl<'a> Mark<'a> {
    /// As the name of a river, a sea or a mountain: in yellow, and with no mark.
    pub fn of_land(mut self) -> Mark<'a> {
        self.of_land = true;
        self
    }

    /// With so many stars under its name, in place of the mark.
    pub fn starred(mut self, stars: Option<f64>) -> Mark<'a> {
        let (Some((skin, board)), Some(stars)) = (&self.skin, stars.filter(|all| *all > 0.0))
        else {
            return self;
        };
        let image = (stars * IN_A_STAR).ceil().clamp(1.0, IMAGES as f64) as usize - 1;
        let Some((wide, high)) = skin.size(board, STARS, image) else {
            return self;
        };
        let size = STAR_SIZE * self.style.grown().unwrap_or(1.0);
        let [wide, high] = [wide, high].map(|side| ((side as f64 * size).round() as i64).max(1));
        let [left, top, name_wide, name_high] = self.label;
        let at = [left + (name_wide - wide) / 2, top + name_high];
        self.stars = Some((image, [at[0], at[1], wide, high]));
        self
    }

    /// `None` for a town that is not in the frame.
    pub fn of(
        frame: &Frame,
        skin: Option<&'a Skin>,
        name: &'a str,
        (x, y): (i64, i64),
        style: Style,
    ) -> Option<Mark<'a>> {
        let large = style.is_large();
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
                let face = face(style.size);
                let grown = style.grown().unwrap_or(1.0);
                let grow = |side: i64| (side as f64 * grown).round() as i64;
                let wide = grow(skin.width(board, face, name));
                // A small one is close over its town.
                let up = match style.size {
                    Size::Flat { .. } => width / 28,
                    Size::Grown(times) => 8 + ((times - 1.0) * width as f64 / 40.0) as i64,
                };
                (wide, grow(skin.line(board, face)), up)
            }
            None => {
                let wide = text::width(name, scale(large)) + 2 * PADDING;
                (wide, 7 * scale(large) + 2 * PADDING, 7)
            }
        };
        let left = (x - wide / 2).clamp(0, (width - wide).max(0));
        let top = if y >= high + up { y - high - up } else { y + 7 };
        Some(Mark {
            skin,
            name,
            at: (x, y),
            style,
            label: [left, top, wide, high],
            stars: None,
            of_land: false,
        })
    }

    /// Whether it is drawn only where nothing else is: one that is pale.
    pub fn gives_way(&self) -> bool {
        self.style.shows < 256
    }

    /// What it covers: the name and the mark.
    pub fn rects(&self) -> [[i64; 4]; 2] {
        if self.of_land {
            return [self.label; 2];
        }
        let mark = [self.at.0 - 4, self.at.1 - 4, 9, 9];
        [self.label, self.stars.map_or(mark, |(_, stars)| stars)]
    }

    /// Whether it lies clear of all of `taken`.
    pub fn has_room(&self, taken: &[[i64; 4]]) -> bool {
        self.rects().iter().all(|own| has_room(*own, taken))
    }

    pub fn draw(&self, frame: &mut Frame) {
        if !self.gives_way() {
            return self.write(frame);
        }
        // Written whole, and mixed with what was there.
        let [left, top, wide, high] = self.label;
        let [x, y, w, h] = self.rects()[1];
        let (from, to) = (left.min(x), (left + wide + 3).max(x + w));
        let (over, under) = (top.min(y), (top + high + 3).max(y + h));
        let columns = from.max(0) as usize..to.clamp(0, i64::from(frame.width)) as usize;
        let rows = over.max(0) as usize..under.clamp(0, i64::from(frame.height)) as usize;
        let line = |row: usize| {
            let first = row * frame.width as usize;
            (first + columns.start) * 4..(first + columns.end) * 4
        };
        let lines: Vec<_> = rows.map(line).collect();
        let before: Vec<Vec<u8>> = lines
            .iter()
            .map(|at| frame.rgba[at.clone()].to_vec())
            .collect();
        self.write(frame);
        for (at, before) in lines.into_iter().zip(before) {
            for (now, was) in frame.rgba[at].iter_mut().zip(before) {
                let mixed =
                    u32::from(*now) * self.style.shows + u32::from(was) * (256 - self.style.shows);
                *now = (mixed >> 8) as u8;
            }
        }
    }

    fn write(&self, frame: &mut Frame) {
        let (x, y) = self.at;
        let [left, top, wide, high] = self.label;
        let starred = self.stars.zip(self.skin.as_ref());
        let drawn = starred.is_some_and(|((image, [x, y, w, h]), (skin, board))| {
            skin.image(frame, board, (STARS, image), (x, y), Some((w, h)))
        });
        if !drawn && !self.of_land {
            text::rect(frame, x - 4, y - 4, 9, 9, BACKING);
            text::rect(frame, x - 2, y - 2, 5, 5, INK);
        }
        if let Some((skin, board)) = &self.skin {
            let ink = if self.of_land { YELLOW } else { WHITE };
            let inks = [(2, 2, SHADOW), (1, 1, SHADOW), (0, 0, ink)];
            if self.style.grown().is_some_and(|times| times > 1.02) {
                let letters = Letters::of(skin, board, self.name, [wide, high]);
                for (dx, dy, ink) in inks {
                    letters.over(frame, (left + dx, top + dy), ink);
                }
                return;
            }
            for (dx, dy, ink) in inks {
                let at = (left + dx, top + dy);
                skin.write(
                    frame,
                    board,
                    face(self.style.size),
                    self.name,
                    at,
                    ink,
                    i64::MAX,
                );
            }
            return;
        }
        text::rect(frame, left, top, wide, high, BACKING);
        text::draw(
            frame,
            self.name,
            left + PADDING,
            top + PADDING,
            scale(self.style.is_large()),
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

/// The face a name is written in, or measured by where it is grown.
fn face(size: Size) -> Face {
    match size {
        Size::Flat { large: true } => Face::Large,
        Size::Flat { large: false } => Face::Body,
        Size::Grown(_) => Face::Small,
    }
}

/// A name in the large letters, brought to a size of its own: how much of each pixel they
/// cover, 0 to 255.
struct Letters {
    wide: usize,
    high: usize,
    cover: Vec<u8>,
}

impl Letters {
    fn of(skin: &Skin, board: &Board, name: &str, size: [i64; 2]) -> Letters {
        let side = |side: i64| side.clamp(1, 4096) as usize;
        let own = [
            skin.width(board, Face::Large, name),
            skin.line(board, Face::Large),
        ];
        let ([w, h], [wide, high]) = (own.map(side), size.map(side));
        let mut frame = Frame::new(w as u32, h as u32, [0; 3]);
        let (at, ink) = ((0, 0), [255; 3]);
        skin.write(&mut frame, board, Face::Large, name, at, ink, i64::MAX);
        // Down first, then across.
        let (rows, columns) = (shares(h, high), shares(w, wide));
        let mut half = vec![0.0f32; w * high];
        for (row, shares) in half.chunks_mut(w).zip(&rows) {
            for (from, share) in shares {
                let line = &frame.rgba[from * w * 4..][..w * 4];
                for (to, dot) in row.iter_mut().zip(line.chunks(4)) {
                    *to += f32::from(dot[0]) * share;
                }
            }
        }
        let across = |row: &[f32]| {
            let one = |shares: &Vec<(usize, f32)>| {
                let all = shares.iter().map(|(from, share)| row[*from] * share);
                all.sum::<f32>().round() as u8
            };
            columns.iter().map(one).collect::<Vec<u8>>()
        };
        Letters {
            wide,
            high,
            cover: half.chunks(w).flat_map(across).collect(),
        }
    }

    fn over(&self, frame: &mut Frame, (left, top): (i64, i64), ink: Rgb) {
        let (width, height) = (i64::from(frame.width), i64::from(frame.height));
        for (row, line) in (top..).zip(self.cover.chunks(self.wide)).take(self.high) {
            for (column, cover) in (left..).zip(line) {
                let inside = (0..height).contains(&row) && (0..width).contains(&column);
                if *cover == 0 || !inside {
                    continue;
                }
                let at = (row * width + column) as usize * 4;
                for (under, ink) in frame.rgba[at..at + 3].iter_mut().zip(ink) {
                    let share = u32::from(*cover);
                    let mixed = u32::from(ink) * share + u32::from(*under) * (255 - share);
                    *under = (mixed / 255) as u8;
                }
            }
        }
    }
}

/// Which of `from` dots each of `to` is made of, and how much of each, for a line that is
/// drawn longer or shorter.
fn shares(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let step = from as f32 / to as f32;
    // As far as the next to each side, and as a dot where it grows.
    let reach = step.max(1.0);
    let one = |nth: usize| {
        let middle = (nth as f32 + 0.5) * step - 0.5;
        let near = (middle - reach).ceil().max(0.0) as usize..from;
        let share = |dot: usize| (dot, 1.0 - (dot as f32 - middle).abs() / reach);
        let all = near
            .map(share)
            .take_while(|(dot, _)| *dot as f32 <= middle + reach);
        let all: Vec<_> = all.filter(|(_, share)| *share > 0.0).collect();
        let sum: f32 = all.iter().map(|(_, share)| share).sum();
        all.into_iter()
            .map(|(dot, share)| (dot, share / sum))
            .collect()
    };
    (0..to).map(one).collect()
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
        let mark = |frame: &Frame, name, at| Mark::of(frame, None, name, at, Style::flat(true));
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
        let near = Mark::of(&frame, None, "Lowell", (50, 14), Style::flat(false)).expect("in it");
        assert!(!near.has_room(&taken), "their names would touch");
        let below = Mark::of(&frame, None, "Lowell", (50, 39), Style::flat(false)).expect("in it");
        assert!(below.has_room(&[]) && below.has_room(&[[0, 0, 60, 8]]));
    }

    #[test]
    fn names_in_perspective_grow_small_and_pale_with_distance() {
        let grown = |away| {
            Style::at(1.0, away, false)
                .expect("a name")
                .grown()
                .unwrap()
        };
        // The original's by Guildford: 110, 86, 73 and 64 dots, 57.6 being the least.
        let measured = [
            (1097.0, 110.0),
            (1825.0, 86.0),
            (2584.0, 73.0),
            (3484.0, 64.0),
        ];
        for (away, wide) in measured {
            let ours = grown(away) * 57.6;
            assert!((ours - wide).abs() < 3.0, "{ours} for {wide}");
        }
        assert_eq!((grown(4096.0), grown(15_000.0)), (1.0, 1.0));
        let goal = Style::at(1.0, 15_000.0, true).expect("the objective's");
        assert_eq!(goal.grown(), Some(GOAL));
        let at = |nearness| Style::at(nearness, 1e4, false);
        let shows = [0.3, 0.2, 0.1, 0.06].map(|near| at(near).expect("a pale one").shows);
        assert!(shows.windows(2).all(|two| two[0] > two[1]), "{shows:?}");
        assert!(shows[0] == 256 && shows[3] >= 70);
        assert_eq!((at(0.05), at(0.0)), (None, None));
    }

    #[test]
    fn a_rivers_name_has_no_mark() {
        let ground = [0, 60, 0];
        let mut frame = Frame::new(100, 60, ground);
        let mark = Mark::of(&frame, None, "Thames", (50, 40), Style::flat(false));
        let mark = mark.expect("in the frame").of_land();
        mark.draw(&mut frame);
        assert_eq!(frame.pixel(50, 40), ground);
        assert_eq!(mark.rects()[0], mark.rects()[1]);
        assert!(frame.rgba.chunks(4).any(|dot| dot[..3] == INK));
    }

    #[test]
    fn a_line_is_made_longer_and_shorter_and_keeps_its_light() {
        for (from, to) in [(10, 5), (10, 7), (10, 10), (10, 23), (1, 4)] {
            let all = shares(from, to);
            assert_eq!(all.len(), to);
            for one in &all {
                let sum: f32 = one.iter().map(|(_, share)| share).sum();
                assert!((sum - 1.0).abs() < 1e-4 && one.iter().all(|(dot, _)| *dot < from));
            }
        }
        assert_eq!(shares(3, 3), [[(0, 1.0)], [(1, 1.0)], [(2, 1.0)]]);
    }

    #[test]
    fn a_pale_name_is_mixed_into_what_is_there_and_nothing_else_is_touched() {
        let ground = [100, 100, 100];
        let drawn = |shows| {
            let mut frame = Frame::new(120, 60, ground);
            let style = Style {
                shows,
                ..Style::flat(false)
            };
            let mark = Mark::of(&frame, None, "Lowell", (60, 40), style).expect("in the frame");
            mark.draw(&mut frame);
            (frame, mark.rects()[0])
        };
        let ((whole, _), (half, [left, top, ..])) = (drawn(256), drawn(128));
        for (all, half) in whole.rgba.chunks(4).zip(half.rgba.chunks(4)) {
            for channel in 0..3 {
                let middle = (i32::from(all[channel]) + 100) / 2;
                assert!((i32::from(half[channel]) - middle).abs() <= 1);
            }
            assert_eq!(half[3], 255);
        }
        let corner = (left as u32, top as u32);
        assert_ne!(half.pixel(corner.0, corner.1), ground);
        // At the frame's corner it is cut off, and does not fail.
        let mut small = Frame::new(20, 20, ground);
        let style = Style::at(0.1, 1e4, false).expect("a pale one");
        let mark = Mark::of(&small, None, "Lowell", (1, 1), style).expect("in the frame");
        mark.draw(&mut small);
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
