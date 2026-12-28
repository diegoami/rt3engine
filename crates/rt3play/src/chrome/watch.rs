//! A window that watches (#653): the watcher's own buttons in the bar at the top, and under
//! the middle of the world, what was just done and why.

use raster2d::Frame;

use super::paint::{self, NOTE};
use super::places;
use super::{Chrome, ChromeState, Control, Placed, Rect};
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
    /// The player has the view in hand.
    pub by_hand: bool,
    /// A film, which has no buttons.
    pub film: bool,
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

    /// The watcher's buttons, at the left of the bar.
    pub(super) fn watch_buttons(&self) -> Vec<Placed> {
        let Some(watching) = self
            .watching
            .as_ref()
            .filter(|one| !one.film && !self.bare())
        else {
            return Vec::new();
        };
        let (pad, y) = (self.art(12.0), self.art(6.0));
        let mut x = pad;
        let mut place = |control, label: &str| {
            let w = self.skin.width(&self.board, Face::Body, label) + 2 * pad;
            let h = self.viewport.y - 2 * y;
            let rect = Rect { x, y, w, h };
            x += w + self.art(6.0);
            Placed {
                control: Control::Watch(control),
                rect,
                label: label.to_string(),
            }
        };
        let pause = if watching.paused { "Go on" } else { "Pause" };
        let mut placed = vec![
            place(Viewing::Pause, pause),
            place(Viewing::Slower, "Slower"),
            place(Viewing::Faster, "Faster"),
            place(Viewing::Next, "Next"),
            place(Viewing::Year, "+1 year"),
            place(Viewing::TakeOver, "Take over"),
        ];
        if watching.by_hand {
            placed.push(place(Viewing::Along, "Go along again"));
        }
        placed
    }

    pub(super) fn draw_watching(&self, frame: &mut Frame, state: &ChromeState) {
        for placed in self.watch_buttons() {
            self.draw_control(frame, &placed, state);
        }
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
