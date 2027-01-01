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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BankDesk {
    page: Option<BankPage>,
    asked: Option<Deal>,
    /// The first row of buttons that shows.
    pub(super) first: usize,
    /// The curves that the stock market shows: the price's at first.
    pub(super) curves: [bool; 5],
}

impl Default for BankDesk {
    fn default() -> BankDesk {
        BankDesk {
            page: None,
            asked: None,
            first: 0,
            curves: [true, false, false, false, false],
        }
    }
}

impl Chrome {
    /// Opens a page; `None` closes the sheets.
    pub(super) fn open_bank(&mut self, page: Option<BankPage>) {
        let market = |page| matches!(page, Some(BankPage::Exchange | BankPage::Stock(_)));
        // From one company of the market to another the rows stay where they are.
        let first = match market(page) && market(self.bank.page) {
            true => self.bank.first,
            false => 0,
        };
        self.bank = BankDesk {
            page,
            asked: None,
            first,
            ..self.bank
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
        if self.has_an_answer() {
            return None;
        }
        if self.market_of().is_some() {
            return Some(self.market_rect());
        }
        let asked = self.bank.asked.is_some();
        Some(self.sheet(if asked { 190.0 } else { self.bank_height() }))
    }

    /// The height of the open page: a line more, or two, where a second line of buttons
    /// would push the last of a full page's rows off it, as when a company that lost money
    /// may go bankrupt, or another's chair can be asked for.
    fn bank_height(&self) -> f64 {
        /// How many rows find room over two lines of buttons, and how high one is.
        const ROOM: usize = 7;
        const ROW: f64 = 34.0;
        let rows = self.railway.bank.as_ref().map_or(0, |view| view.rows.len());
        let over = match self.step_rows().0 > 1 {
            true => rows.saturating_sub(ROOM).min(2),
            false => 0,
        };
        let high = 310.0 + over as f64 * ROW;
        high + self.words_over(high)
    }

    /// How much higher than so high the page has to be for its words to be read whole, in
    /// pixels of the art, as far as the window has room for that.
    fn words_over(&self, high: f64) -> f64 {
        const MOST: f64 = 240.0;
        let Some(view) = self
            .railway
            .bank
            .as_ref()
            .filter(|view| !view.words.is_empty())
        else {
            return 0.0;
        };
        let page = self.sheet_page(self.sheet(high));
        let line = self.skin.line(&self.board, Face::Body);
        let above = (view.rows.len() as i64 + 1) * line + 2 * self.art(8.0);
        let room = Rect {
            h: self.steps_top(page) - page.y - above,
            ..page
        };
        let words = view.words.iter().map(|words| (words.clone(), paint::NOTE));
        let spare = self.spare(room, &words.collect::<Vec<_>>());
        // With a little air over the buttons.
        (14.0 - spare as f64 / self.art_scale()).clamp(0.0, MOST)
    }

    /// How many of the page's buttons stand beside each other: two, or all three where
    /// there are three with short words, which leaves the rows above their room.
    fn step_columns(&self) -> usize {
        let steps = self.railway.bank.as_ref().map(|view| &view.steps);
        let page = self.sheet_page(self.sheet(310.0));
        let (w, h) = ((page.w - 2 * self.art(8.0)) / 3, self.step_height());
        let short = |(_, label): &(Step, String)| self.brass_width(label, h) <= w;
        match steps {
            Some(steps) if steps.len() == 3 && steps.iter().all(short) => 3,
            _ => 2,
        }
    }

    /// How many rows the page's buttons take, and how many show.
    fn step_rows(&self) -> (usize, usize) {
        let steps = self
            .railway
            .bank
            .as_ref()
            .map_or(0, |view| view.steps.len());
        let rows = steps.div_ceil(self.step_columns());
        (rows, rows.min(MOST_ROWS))
    }

    fn step_height(&self) -> i64 {
        (self.skin.line(&self.board, Face::Body) + self.art(12.0)).max(self.art(44.0))
    }

    /// Where the buttons of a page begin.
    fn steps_top(&self, page: Rect) -> i64 {
        page.bottom() - self.step_rows().1 as i64 * (self.step_height() + self.art(8.0))
    }

    /// How many of the page's rows of sums find room over its buttons, and how many
    /// there are.
    pub fn bank_rows(&self) -> (usize, usize) {
        let (Some(sheet), Some(view)) = (self.bank_rect(), &self.railway.bank) else {
            return (0, 0);
        };
        let page = self.sheet_page(sheet);
        let line = self.skin.line(&self.board, Face::Body);
        let room = self.steps_top(page) - page.y - line - self.art(8.0);
        let all = view.rows.len();
        (all.min((room / line).max(0) as usize), all)
    }

    /// The buttons of the open sheet.
    pub(super) fn bank_buttons(&self) -> Vec<Placed> {
        let Some(sheet) = self.bank_rect() else {
            return Vec::new();
        };
        if self.market_of().is_some() {
            return self.market_buttons();
        }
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
        let columns = self.step_columns();
        let w = (page.w - (columns as i64 - 1) * gap) / columns as i64;
        let top = self.steps_top(page);
        let steps = view
            .steps
            .iter()
            .skip(first * columns)
            .take(shown * columns);
        placed.extend(steps.enumerate().map(|(nth, (step, label))| Placed {
            control: match step {
                Step::Page(page) => Control::TurnTo(*page),
                Step::Deal(deal) => Control::AskDeal(*deal),
                Step::Found => Control::Found,
                Step::Goal(index) => Control::FindGoal(*index),
                Step::Find(company) => Control::FindCompany(*company),
            },
            rect: Rect {
                x: page.x + (nth % columns) as i64 * (w + gap),
                y: top + (nth / columns) as i64 * (h + gap),
                w,
                h,
            },
            label: label.clone(),
        }));
        placed.extend(self.arrows(self.scrollbar(Roll::Bank), Control::BankScroll));
        placed
    }

    /// The room of the page's buttons, the first row that shows, how many show and how many
    /// there are.
    pub(super) fn steps_room(&self) -> Option<(Rect, usize, usize, usize)> {
        let sheet = self.bank_rect().filter(|_| self.bank.asked.is_none())?;
        if self.market_of().is_some() {
            return self.market_room();
        }
        self.railway.bank.as_ref()?;
        let page = self.sheet_page(sheet);
        let top = self.steps_top(page);
        let (rows, shown) = self.step_rows();
        let room = Rect {
            y: top,
            h: page.bottom() - top,
            ..page
        };
        Some((room, self.bank.first.min(rows - shown), shown, rows))
    }

    /// Scrolls the buttons of the page by rows, no further than its end.
    pub(super) fn scroll_bank(&mut self, by: i32) {
        let (rows, shown) = match self.market_room() {
            Some((_, _, shown, all)) => (all, shown),
            None => self.step_rows(),
        };
        let first = self.bank.first.saturating_add_signed(by as isize);
        self.bank.first = first.min(rows - shown);
    }

    /// The open sheet, its words and its buttons.
    pub(super) fn draw_bank(&self, frame: &mut Frame, state: &ChromeState) {
        let Some(sheet) = self.bank_rect() else {
            return;
        };
        if self.market_of().is_some() {
            return self.draw_market(frame, state);
        }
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
            if let Some(face) = view.face {
                let place = Rect {
                    y: room.y - self.art(6.0),
                    h: line + self.art(14.0),
                    ..room
                };
                self.draw_face(frame, face, place);
            }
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
        self.draw_bar(frame, Roll::Bank);
        for placed in self.bank_buttons() {
            self.draw_control(frame, &placed, state);
        }
    }
}
