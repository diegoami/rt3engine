//! The company's money and the stock market (#403): two sheets over the world, and the
//! question before each deal.
//!
//! They open from the original's own buttons for its company detail and its stock market
//! (`Game.win` 2035 and 2014, `docs/ui/original-widgets.md`). Declared: they stand on the
//! original's dialog frame with this client's lettered buttons, since the art of the
//! original's own windows for them is not identified; the company's page has the others
//! behind it, where the original has tabs.

use engine::money::Deal;
use raster2d::Frame;

use super::*;
use crate::railway::{BankPage, Step};

/// The most rows of buttons on a page before they scroll.
const MOST_ROWS: usize = 4;

/// The state of the sheets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct BankDesk {
    page: Option<BankPage>,
    asked: Option<Deal>,
    /// The first row of buttons that shows.
    first: usize,
}

impl Chrome {
    /// Opens a page; `None` closes the sheets.
    pub(super) fn open_bank(&mut self, page: Option<BankPage>) {
        self.bank = BankDesk {
            page,
            ..BankDesk::default()
        };
    }

    pub(super) fn ask_deal(&mut self, deal: Option<Deal>) {
        self.bank.asked = deal;
    }

    /// The deal that is asked about, if it can be made.
    pub(super) fn sure_deal(&self) -> Option<Deal> {
        let card = self.railway.deal.as_ref()?;
        card.word.as_ref().and(self.bank.asked)
    }

    /// The page and the deal the host is to read.
    pub fn wants_bank(&self) -> (Option<BankPage>, Option<Deal>) {
        let page = self.bank.page.filter(|_| self.railway.money);
        (page, page.and(self.bank.asked))
    }

    pub(super) fn bank_shown(&self) -> BankDesk {
        self.bank
    }

    /// The open sheet: a page, or the question over it.
    pub fn bank_rect(&self) -> Option<Rect> {
        self.wants_bank().0?;
        let asked = self.bank.asked.is_some();
        Some(self.sheet(if asked { 190.0 } else { 310.0 }))
    }

    /// How many rows the page's buttons take, two beside each other, and how many show.
    fn step_rows(&self) -> (usize, usize) {
        let steps = self
            .railway
            .bank
            .as_ref()
            .map_or(0, |view| view.steps.len());
        let rows = steps.div_ceil(2);
        (rows, rows.min(MOST_ROWS))
    }

    fn step_height(&self) -> i64 {
        (self.skin.line(&self.board, Face::Body) + self.art(12.0)).max(self.art(44.0))
    }

    /// Where the buttons of a page begin.
    fn steps_top(&self, page: Rect) -> i64 {
        page.bottom() - self.step_rows().1 as i64 * (self.step_height() + self.art(8.0))
    }

    /// The buttons of the open sheet.
    pub(super) fn bank_buttons(&self) -> Vec<Placed> {
        let Some(sheet) = self.bank_rect() else {
            return Vec::new();
        };
        if self.bank.asked.is_some() {
            let mut leave = self.sheet_button(sheet, Control::LeaveAsking);
            let word = self
                .railway
                .deal
                .as_ref()
                .and_then(|card| card.word.clone());
            let Some(word) = word else {
                leave.label = "Close".to_string();
                return vec![leave];
            };
            let mut act = self.sheet_button(sheet, Control::MakeDeal);
            act.label = word;
            let aside = self.art(105.0);
            act.rect.x -= aside;
            leave.rect.x += aside;
            return vec![act, leave];
        }
        let page = self.sheet_page(sheet);
        let mut placed = vec![self.sheet_button(sheet, Control::CloseBank)];
        let Some(view) = &self.railway.bank else {
            return placed;
        };
        let (rows, shown) = self.step_rows();
        let first = self.bank.first.min(rows - shown);
        let (h, gap) = (self.step_height(), self.art(8.0));
        let w = (page.w - gap) / 2;
        let top = self.steps_top(page);
        let steps = view.steps.iter().skip(first * 2).take(shown * 2);
        placed.extend(steps.enumerate().map(|(nth, (step, label))| Placed {
            control: match step {
                Step::Page(page) => Control::TurnTo(*page),
                Step::Deal(deal) => Control::AskDeal(*deal),
            },
            rect: Rect {
                x: page.x + (nth % 2) as i64 * (w + gap),
                y: top + (nth / 2) as i64 * (h + gap),
                w,
                h,
            },
            label: label.clone(),
        }));
        let size = self.art(44.0);
        for (by, there) in [(-1, first > 0), (1, first + shown < rows)] {
            let control = Control::BankScroll(by);
            if there {
                placed.push(Placed {
                    control,
                    rect: Rect {
                        x: page.right() + self.art(8.0),
                        y: if by < 0 { top } else { page.bottom() - size },
                        w: size,
                        h: size,
                    },
                    label: places::label(control).to_string(),
                });
            }
        }
        placed
    }

    /// Scrolls the buttons of the page by rows, no further than its end.
    pub(super) fn scroll_bank(&mut self, by: i32) {
        let (rows, shown) = self.step_rows();
        let first = self.bank.first.saturating_add_signed(by as isize);
        self.bank.first = first.min(rows - shown);
    }

    /// The open sheet, its words and its buttons.
    pub(super) fn draw_bank(&self, frame: &mut Frame, state: &ChromeState) {
        let Some(sheet) = self.bank_rect() else {
            return;
        };
        self.draw_frame(frame, sheet);
        let page = self.sheet_page(sheet);
        if self.bank.asked.is_some() {
            if let Some(card) = &self.railway.deal {
                let title = std::iter::once((card.title.clone(), paint::NOTE));
                let lines = card.lines.iter().map(|line| (line.clone(), paint::INK));
                let words: Vec<(String, Rgb)> = title.chain(lines).collect();
                self.page(frame, page, &words);
            }
        } else if let Some(view) = &self.railway.bank {
            let line = self.skin.line(&self.board, Face::Body);
            let mut room = Rect {
                h: self.steps_top(page) - page.y,
                ..page
            };
            let title = Rect { h: line, ..room };
            self.centred(frame, Face::Body, &view.title, title, paint::NOTE);
            room.y += line + self.art(8.0);
            for [what, sum] in &view.rows {
                let mut write = |words: &str, x: i64| {
                    let (face, end) = (Face::Body, page.right());
                    let ink = paint::INK;
                    self.skin
                        .write(frame, &self.board, face, words, (x, room.y), ink, end);
                };
                write(what, page.x);
                write(
                    sum,
                    page.right() - self.skin.width(&self.board, Face::Body, sum),
                );
                room.y += line;
            }
            room.y += self.art(8.0);
            room.h = self.steps_top(page) - room.y;
            let words = view.words.iter().map(|words| (words.clone(), paint::NOTE));
            let words: Vec<(String, Rgb)> = words.collect();
            self.page(frame, room, &words);
        }
        for placed in self.bank_buttons() {
            self.draw_control(frame, &placed, state);
        }
    }
}
