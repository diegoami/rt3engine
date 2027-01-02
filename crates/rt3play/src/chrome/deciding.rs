//! What the bot asks its player about, and who decides what (#776): a page in the place of the
//! plan, opened from its foot, from the bar's *Together* and from the options.

use raster2d::Frame;

use super::paint::{self, Look, INK, MUTED, NOTE, WOOD_EDGE};
use super::plan::PlanDo;
use super::{Chrome, Control, Placed, Rect};
use crate::options::{Asks, Decides, AREAS};
use crate::skin::Face;

/// How wide it is at the most, in pixels of the art.
const WIDE: f64 = 750.0;

/// Its two pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecidingPage {
    /// How much is asked.
    Asks,
    /// Who decides in each area.
    Areas,
}

/// Where everything of it stands.
pub(super) struct Page {
    pub panel: Rect,
    pub buttons: Vec<Placed>,
    title: i64,
    /// The levels with their lines, or the areas.
    rows: Vec<(Rect, Vec<String>)>,
    /// What is said under them.
    foot: Vec<(String, i64)>,
}

impl Chrome {
    /// Tells the window whether the bot beside the player asks as much as it is told to.
    pub fn tell_levels(&mut self, can: bool) {
        self.asks_levels = can;
    }

    /// Whether the player is still setting it.
    pub fn is_deciding(&self) -> bool {
        self.deciding_page().is_some()
    }

    pub(super) fn open_deciding(&mut self) {
        self.deciding = Some(match self.asks_levels {
            true => DecidingPage::Asks,
            false => DecidingPage::Areas,
        });
    }

    /// The words on what leads to it.
    pub(super) fn deciding_label(&self) -> String {
        match self.asks_levels {
            true => format!("Asks about: {}", self.options().asks.words()),
            false => "Who decides what".to_string(),
        }
    }

    pub(super) fn deciding_page(&self) -> Option<Page> {
        let page = self.deciding.filter(|_| self.together && !self.bare())?;
        let (v, pad, gap) = (self.viewport, self.art(14.0), self.art(8.0));
        let line = self.skin.line(&self.board, Face::Body);
        let h = line + self.art(10.0);
        let w = self.art(WIDE).min(v.w * 46 / 100);
        let panel = Rect {
            x: v.right() - pad - w,
            y: v.y + pad,
            w,
            h: 0,
        };
        let (left, inner) = (panel.x + pad, w - 2 * pad);
        let button = |what, label: &str, x, y| Placed {
            control: Control::Plan(what),
            rect: Rect {
                x,
                y,
                w: self.brass_width(label, h),
                h,
            },
            label: label.to_string(),
        };
        let (mut buttons, mut rows) = (Vec::new(), Vec::new());
        let title = panel.y + pad * 3 / 4;
        let mut y = title + line + gap;
        let mut foot = Vec::new();
        let under: &str = match page {
            DecidingPage::Asks => {
                for asks in Asks::ALL {
                    // The lamp stands before the words.
                    let room = inner - self.art(40.0);
                    let mut lines = vec![asks.title().to_string()];
                    lines.extend(self.skin.wrap(&self.board, Face::Body, asks.about(), room));
                    let row = Rect {
                        x: panel.x + pad / 2,
                        y,
                        w: w - pad,
                        h: lines.len() as i64 * line + gap,
                    };
                    buttons.push(Placed {
                        control: Control::Plan(PlanDo::About(asks)),
                        rect: row,
                        label: String::new(),
                    });
                    rows.push((row, lines));
                    y = row.bottom() + gap / 2;
                }
                "What it does not ask, it does by itself and tells you."
            }
            DecidingPage::Areas => {
                // The three stand under each other, at the right.
                let all = Decides::ALL.map(|one| (one, self.brass_width(one.words(), h)));
                let wide: i64 = all.iter().map(|(_, w)| w + gap / 2).sum();
                for (nth, (area, what)) in AREAS.iter().enumerate() {
                    let mut x = panel.right() - pad - wide + gap / 2;
                    for (one, w) in all {
                        buttons.push(button(PlanDo::Decide(nth, one), one.words(), x, y));
                        x += w + gap / 2;
                    }
                    let row = Rect {
                        x: left,
                        y,
                        w: inner - wide,
                        h,
                    };
                    let mut lines = vec![area.to_string()];
                    lines.extend(self.skin.wrap(&self.board, Face::Body, what, inner));
                    y += h + (lines.len() as i64 - 1) * line + gap / 2;
                    rows.push((row, lines));
                }
                "I do: the bot does nothing there, and does not ask."
            }
        };
        y += gap / 2;
        for words in self.skin.wrap(&self.board, Face::Body, under, inner) {
            foot.push((words, y));
            y += line;
        }
        y += gap;
        let other = match page {
            DecidingPage::Asks => Some("One by one"),
            DecidingPage::Areas => self.asks_levels.then_some("How much it asks"),
        };
        let done = button(PlanDo::Decided, "Done", left, y);
        let next = done.rect.right() + gap;
        buttons.push(done);
        buttons.extend(other.map(|label| button(PlanDo::Deciding, label, next, y)));
        y += h + gap;
        Some(Page {
            panel: Rect {
                h: y - panel.y,
                ..panel
            },
            buttons,
            title,
            rows,
            foot,
        })
    }

    /// Turns to the other page, or opens the first.
    pub(super) fn turn_deciding(&mut self) {
        match (self.deciding, self.asks_levels) {
            (Some(DecidingPage::Asks), _) => self.deciding = Some(DecidingPage::Areas),
            (Some(DecidingPage::Areas), true) => self.deciding = Some(DecidingPage::Asks),
            _ => self.open_deciding(),
        }
    }

    pub(super) fn draw_deciding(&self, frame: &mut Frame, page: &Page) {
        let panel = page.panel;
        if !self.felt(frame, panel) {
            paint::fill(frame, panel, paint::FELT);
        }
        paint::edge(frame, panel, WOOD_EDGE);
        let pad = self.art(14.0);
        let line = self.skin.line(&self.board, Face::Body);
        let write = |frame: &mut Frame, words: &str, x: i64, y: i64, ink| {
            let end = panel.right() - pad / 2;
            self.skin
                .write(frame, &self.board, Face::Body, words, (x, y), ink, end);
        };
        let set = self.options();
        let asks = self.deciding == Some(DecidingPage::Asks);
        let title = match asks {
            true => "What shall the bot ask you about?",
            false => "Who decides?",
        };
        write(frame, title, panel.x + pad, page.title, NOTE);
        for (nth, (row, lines)) in page.rows.iter().enumerate() {
            if !asks {
                let y = row.y + (row.h - line) / 2;
                write(frame, &lines[0], row.x, y, INK);
                for (at, words) in lines[1..].iter().enumerate() {
                    write(frame, words, row.x, row.bottom() + at as i64 * line, MUTED);
                }
                continue;
            }
            let control = Control::Plan(PlanDo::About(Asks::ALL[nth]));
            let chosen = Asks::ALL[nth] == set.asks;
            paint::shade(frame, *row);
            if chosen || self.hover == Some(control) {
                paint::edge(frame, *row, if chosen { NOTE } else { WOOD_EDGE });
            }
            let top = row.y + self.art(4.0);
            self.lamp(frame, row.x + self.art(20.0), top + line / 2, chosen);
            // How often that is stands at the end of its first line.
            let often = Asks::ALL[nth].often();
            let end = row.right() - self.art(10.0);
            let wide = self.skin.width(&self.board, Face::Body, often);
            write(frame, often, end - wide, top, MUTED);
            for (at, words) in lines.iter().enumerate() {
                let ink = match (at, chosen) {
                    (0, true) => NOTE,
                    (0, false) => INK,
                    _ => MUTED,
                };
                let x = row.x + self.art(40.0);
                write(frame, words, x, top + at as i64 * line, ink);
            }
        }
        for (words, y) in &page.foot {
            write(frame, words, panel.x + pad, *y, MUTED);
        }
        for placed in page.buttons.iter().filter(|one| !one.label.is_empty()) {
            let active = match placed.control {
                Control::Plan(PlanDo::Decide(area, one)) => set.decides[area] == one,
                _ => false,
            };
            let look = Look {
                active,
                hovered: self.hover == Some(placed.control),
                pressed: false,
            };
            self.button(frame, placed, look);
        }
    }
}
