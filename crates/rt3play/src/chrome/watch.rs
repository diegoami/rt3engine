//! A window that watches (#653): the watcher's own buttons in the bar at the top, and under
//! it, on the world, what was just done and why.

use raster2d::Frame;

use super::paint::{self, NOTE};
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
const LINES: usize = 2;

impl Chrome {
    /// Shows the bar of a watcher, or takes it away.
    pub fn set_watching(&mut self, watching: Option<Watching>) {
        self.watching = watching;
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

    /// What was just done, as many lines as it takes, and where that stands.
    fn just_done(&self) -> Option<(Vec<String>, Rect)> {
        // The sheet of the outcome says it too.
        let watching = self.watching.as_ref().filter(|_| !self.result_open());
        let line = &watching?.line;
        let v = self.viewport;
        let (pad, step) = (self.art(12.0), self.skin.line(&self.board, Face::Body));
        let room = v.w * 4 / 5;
        let mut words = self.skin.wrap(&self.board, Face::Body, line, room);
        words.truncate(LINES);
        let widths = words.iter();
        let widths = widths.map(|line| self.skin.width(&self.board, Face::Body, line));
        let w = widths.max()? + 4 * pad;
        let rect = Rect {
            x: v.x + (v.w - w) / 2,
            y: v.y + pad,
            w,
            h: words.len() as i64 * step + pad,
        };
        Some((words, rect))
    }

    /// Where it stands, while there is something.
    pub fn watch_rect(&self) -> Option<Rect> {
        self.just_done().map(|(_, rect)| rect)
    }

    /// The watcher's buttons, at the left of the bar.
    pub(super) fn watch_buttons(&self) -> Vec<Placed> {
        let Some(watching) = self.watching.as_ref().filter(|one| !one.film) else {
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
        let step = self.skin.line(&self.board, Face::Body);
        for (index, words) in words.iter().enumerate() {
            let row = Rect {
                y: rect.y + self.art(6.0) + index as i64 * step,
                h: step,
                ..rect
            };
            self.centred(frame, Face::Body, words, row, NOTE);
        }
    }
}
