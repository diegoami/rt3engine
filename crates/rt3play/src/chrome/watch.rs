//! A window that watches (#653): the watcher's own buttons in the bar at the top, and under
//! the middle of the world, what was just done and why.

use raster2d::Frame;

use super::paint::{self, NOTE};
use super::places;
use super::{Chrome, ChromeState, Control, Placed, Rect};
use crate::clock::Speed;
use crate::news::News;
use crate::skin::Face;

/// What a watcher can do to the showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewing {
    /// Lets the game stand, or go on.
    Pause,
    Slower,
    Faster,
    /// Goes to the next thing that is done, or to the next year.
    Next,
    Year,
    /// Goes on with the game oneself.
    TakeOver,
    /// Gives the view back, so that it goes along with what is built.
    Along,
}

/// What a watcher is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watching {
    /// What was done last, and why.
    pub line: String,
    pub paused: bool,
    pub speed: Speed,
    /// The player has the view in hand.
    pub by_hand: bool,
    /// A film, which has no buttons.
    pub film: bool,
}

/// What stands on the key that goes on by a year, beside its symbol.
const A_YEAR: &str = "1 y";

/// The speeds, as many times the normal one as the clock runs.
const SPEEDS: [(Speed, &str); 5] = [
    (Speed::VerySlow, "1/4x"),
    (Speed::Slow, "1/2x"),
    (Speed::Normal, "1x"),
    (Speed::Fast, "4x"),
    (Speed::VeryFast, "16x"),
];

/// The symbol of a recorder's key, of shapes with four corners about its middle, as parts of
/// its height. A triangle has one of them twice.
fn symbol(viewing: Viewing, paused: bool) -> Vec<[[f64; 2]; 4]> {
    // A triangle that points to the right, or by a `way` of -1 to the left, from its back.
    let points = |back: f64, way: f64| {
        let tip = [back + way * 0.8, 0.0];
        [[back, -0.5], tip, tip, [back, 0.5]]
    };
    let bar = |x: f64, w: f64| [[x, -0.5], [x + w, -0.5], [x + w, 0.5], [x, 0.5]];
    match viewing {
        Viewing::Slower => vec![points(0.0, -1.0), points(0.8, -1.0)],
        Viewing::Faster => vec![points(-0.8, 1.0), points(0.0, 1.0)],
        Viewing::Pause if paused => vec![points(-0.35, 1.0)],
        Viewing::Pause => vec![bar(-0.4, 0.28), bar(0.12, 0.28)],
        Viewing::Next => vec![points(-0.5, 1.0), bar(0.3, 0.2)],
        Viewing::Year => vec![points(-0.9, 1.0), points(-0.1, 1.0), bar(0.7, 0.2)],
        Viewing::TakeOver | Viewing::Along => Vec::new(),
    }
}

/// The most lines the words have.
const LINES: usize = 3;

impl Chrome {
    /// Shows the bar of a watcher, or takes it away.
    pub fn set_watching(&mut self, watching: Option<Watching>) {
        self.watching = watching;
        self.lay_out();
    }

    pub fn watching(&self) -> Option<&Watching> {
        self.watching.as_ref()
    }

    /// Takes the map's news as read: it can be opened, and opens nothing by itself.
    pub fn pass_news(&mut self, mut news: News, now_ms: u64) {
        news.read = news.cards.len();
        news.asks = false;
        self.set_news(news, now_ms);
        self.pass_all_news();
    }

    /// What was just done, large, and why under it; and where that stands: under the middle of
    /// the world, and beside the lower strip's bodies.
    fn just_done(&self) -> Option<(Vec<(Face, String)>, Rect)> {
        // The sheet of the outcome says it too, and a tall list or a sheet has the place.
        let sheets = self.result_open() || self.news_rect().is_some();
        let room = !sheets && !self.tall();
        let watching = self.watching.as_ref().filter(|_| room);
        let line = Some(watching?.line.as_str()).filter(|line| !line.is_empty())?;
        let (what, why) = match line.split_once(". ") {
            Some((what, why)) => (what.to_string(), why),
            None => (line.trim_end_matches('.').to_string(), ""),
        };
        let v = self.viewport;
        let pad = self.art(14.0);
        let bodies = match self.bare() {
            true => v.x,
            false => self.of_place(&places::SOLID[3]).right(),
        };
        // The log at the right is not covered.
        let end = self.log_rect().map_or(v.right(), |panel| panel.x);
        let free = end - bodies;
        let room = free - 4 * pad;
        let wide = |face, words: &str| self.skin.width(&self.board, face, words);
        let mut lines = match wide(Face::Large, &what) <= room {
            true => vec![(Face::Large, what)],
            false => {
                let lines = self.skin.wrap(&self.board, Face::Body, &what, room);
                lines.into_iter().map(|line| (Face::Body, line)).collect()
            }
        };
        let why = self.skin.wrap(&self.board, Face::Body, why, room);
        lines.extend(why.into_iter().map(|line| (Face::Body, line)));
        lines.truncate(LINES);
        let w = lines.iter().map(|(face, line)| wide(*face, line)).max()? + 2 * pad;
        let high = lines
            .iter()
            .map(|(face, _)| self.skin.line(&self.board, *face))
            .sum::<i64>();
        let h = high + pad;
        let y = (v.y + v.h * 7 / 10).min(v.bottom() - h - pad);
        // In the middle, unless a body stands there.
        let middle = v.x + (v.w - w) / 2;
        let x = match middle < bodies + pad || middle + w + pad > end {
            true => bodies + (free - w) / 2,
            false => middle,
        };
        Some((lines, Rect { x, y, w, h }))
    }

    /// Where it stands, while there is something.
    pub fn watch_rect(&self) -> Option<Rect> {
        self.just_done().map(|(_, rect)| rect)
    }

    /// Where words stand over the world, from its own corner: names in the world give way there.
    pub fn captions(&self) -> Vec<[i64; 4]> {
        let v = self.viewport;
        let all = [self.banner_rect(), self.watch_rect()];
        let all = all.into_iter().flatten().chain(self.corner_rects());
        all.map(|r| [r.x - v.x, r.y - v.y, r.w, r.h]).collect()
    }

    /// The watcher's buttons, at the left of the bar: the keys of a recorder, side by side as
    /// one block, and the speed in force at their end.
    pub(super) fn watch_buttons(&self) -> Vec<Placed> {
        let Some(watching) = self
            .watching
            .as_ref()
            .filter(|one| !one.film && !self.bare())
        else {
            return Vec::new();
        };
        let (pad, y) = (self.art(12.0), self.art(6.0));
        let h = self.viewport.y - 2 * y;
        let mut x = pad;
        let mut place = |control, w: i64, label: &str| {
            let rect = Rect { x, y, w, h };
            x += w;
            Placed {
                control: Control::Watch(control),
                rect,
                label: label.to_string(),
            }
        };
        let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
        let key = h * 4 / 3;
        let year = key + wide(A_YEAR) + self.art(10.0);
        let mut placed: Vec<Placed> = [
            Viewing::Slower,
            Viewing::Pause,
            Viewing::Faster,
            Viewing::Next,
        ]
        .into_iter()
        .map(|control| place(control, key, ""))
        .collect();
        placed.push(place(Viewing::Year, year, ""));
        if watching.by_hand {
            let label = "Go along again";
            let mut along = place(Viewing::Along, wide(label) + pad, label);
            along.rect.x += self.speed_wide() + self.art(6.0);
            placed.push(along);
        }
        placed
    }

    /// How wide the place of the speed in force is.
    fn speed_wide(&self) -> i64 {
        let widest = SPEEDS.iter().map(|(_, words)| words);
        let widest = widest.map(|words| self.skin.width(&self.board, Face::Body, words));
        widest.max().unwrap_or(0) + self.art(16.0)
    }

    /// Where the speed in force stands: right of the recorder's keys.
    pub fn speed_rect(&self) -> Option<Rect> {
        let year = Control::Watch(Viewing::Year);
        let keys = self.watch_buttons();
        let last = keys.iter().find(|placed| placed.control == year)?.rect;
        let w = self.speed_wide();
        Some(Rect {
            x: last.right(),
            w,
            ..last
        })
    }

    /// Draws a key of the recorder: its symbol on the button's own frame.
    pub(super) fn draw_key(&self, frame: &mut Frame, placed: &Placed, viewing: Viewing) {
        let paused = self.watching.as_ref().is_some_and(|one| one.paused);
        let r = placed.rect;
        // The symbol's height, and the middle of the key, or of its part without words.
        let tall = (r.h as f64 * 0.42).max(6.0);
        let words = match viewing {
            Viewing::Year => self.skin.width(&self.board, Face::Body, A_YEAR) + self.art(8.0),
            _ => 0,
        };
        let middle = [
            r.x as f64 + (r.w - words) as f64 / 2.0,
            r.y as f64 + r.h as f64 / 2.0,
        ];
        for shape in symbol(viewing, paused) {
            let at = |[x, y]: [f64; 2]| [middle[0] + x * tall, middle[1] + y * tall];
            paint::shape(frame, &shape.map(at), paint::DARK);
        }
        if words > 0 {
            let own = Rect {
                x: r.right() - words - self.art(4.0),
                w: words,
                ..r
            };
            self.centred(frame, Face::Body, A_YEAR, own, paint::DARK);
        }
    }

    fn draw_speed(&self, frame: &mut Frame) {
        let Some((rect, watching)) = self.speed_rect().zip(self.watching.as_ref()) else {
            return;
        };
        paint::fill(frame, rect, paint::WOOD_EDGE);
        let words = SPEEDS.iter().find(|(speed, _)| *speed == watching.speed);
        let ink = if watching.paused {
            paint::MUTED
        } else {
            paint::NOTE
        };
        if let Some((_, words)) = words {
            self.centred(frame, Face::Body, words, rect, ink);
        }
    }

    pub(super) fn draw_watching(&self, frame: &mut Frame, state: &ChromeState) {
        for placed in self.watch_buttons() {
            self.draw_control(frame, &placed, state);
        }
        self.draw_speed(frame);
        let Some((words, rect)) = self.just_done() else {
            return;
        };
        paint::shade(frame, rect);
        let mut y = rect.y + self.art(7.0);
        for (index, (face, words)) in words.iter().enumerate() {
            let h = self.skin.line(&self.board, *face);
            let row = Rect { y, h, ..rect };
            let ink = if index == 0 { NOTE } else { paint::INK };
            self.centred(frame, *face, words, row, ink);
            y += h;
        }
    }
}
