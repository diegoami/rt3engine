//! The bar of a window that watches (#653): what the bot just did and why, and the
//! watcher's own buttons, over the upper edge of the world.

use raster2d::Frame;

use super::paint::{self, BRASS, NOTE, WOOD};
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

/// What the bar says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watching {
    /// What was done last, and why.
    pub line: String,
    pub paused: bool,
    /// The player has the view in hand.
    pub by_hand: bool,
}

/// The lines the bar has room for.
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

    /// The bar, while there is one.
    pub fn watch_rect(&self) -> Option<Rect> {
        self.watching.as_ref()?;
        let v = self.viewport;
        let (pad, line) = (self.art(10.0), self.skin.line(&self.board, Face::Body));
        Some(Rect {
            h: self.watch_button_height().max(LINES as i64 * line) + 2 * pad,
            ..v
        })
    }

    fn watch_button_height(&self) -> i64 {
        self.skin.line(&self.board, Face::Body) + self.art(12.0)
    }

    pub(super) fn watch_buttons(&self) -> Vec<Placed> {
        let (Some(bar), Some(watching)) = (self.watch_rect(), &self.watching) else {
            return Vec::new();
        };
        let pad = self.art(10.0);
        let mut x = bar.x + pad;
        let mut place = |control, label: &str| {
            let w = self.skin.width(&self.board, Face::Body, label) + 3 * pad;
            let rect = Rect {
                x,
                y: bar.y + (bar.h - self.watch_button_height()) / 2,
                w,
                h: self.watch_button_height(),
            };
            x += w + pad;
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
        let (Some(bar), Some(watching)) = (self.watch_rect(), &self.watching) else {
            return;
        };
        paint::fill(frame, bar, WOOD);
        let under = Rect {
            y: bar.bottom() - 1,
            h: 1,
            ..bar
        };
        paint::fill(frame, under, BRASS);
        let pad = self.art(10.0);
        let buttons = self.watch_buttons();
        for placed in &buttons {
            self.draw_control(frame, placed, state);
        }
        let left = buttons.last().map_or(bar.x, |last| last.rect.right()) + 2 * pad;
        let line = self.skin.line(&self.board, Face::Body);
        let room = bar.right() - left - pad;
        let words = self
            .skin
            .wrap(&self.board, Face::Body, &watching.line, room);
        // One line stands in the middle, beside the buttons.
        let lines = words.len().min(LINES) as i64;
        let top = bar.y + (bar.h - lines * line) / 2;
        for (index, words) in words.iter().take(LINES).enumerate() {
            let at = (left, top + index as i64 * line);
            self.skin
                .write(frame, &self.board, Face::Body, words, at, NOTE, bar.right());
        }
    }
}
