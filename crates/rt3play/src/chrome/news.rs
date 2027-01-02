//! The map's news and choices over the world (#397): a sheet for each thing said,
//! the answers of a choice, and the list where earlier news is read again. The clock
//! waits while a sheet is open.
//!
//! They stand on the original's dialog frame; what the papers say, on its newspaper
//! (`paper.rs`).

use raster2d::Frame;

use super::*;
use crate::news::{Card, Kind, News};

/// How long a message stands in the corner.
const CORNER_MS: u64 = 9_000;

/// What the news' sheet shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    /// Something said, by its number.
    Card(usize),
    /// The map's lines about how the game stands.
    Status,
    /// How long things last, and what they cost.
    Lasting,
    /// The list of all of it, newest first.
    List,
}

/// The state of the news in the window.
#[derive(Debug, Clone, Default)]
pub(super) struct Desk {
    news: News,
    /// Whether the news was given before: a game that is opened shows only what is
    /// new.
    given: bool,
    /// How many cards were shown.
    seen: usize,
    /// How many cards there are with the answer to the player's own deal, which is told at
    /// once.
    answered: usize,
    /// What the player reads again.
    reads: Option<Sheet>,
    /// The first line or row that shows.
    pub(super) first: usize,
    /// What a message says in the corner, and until when.
    corner: Option<(String, u64)>,
}

/// Everything of it that changes what is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct DeskShown {
    sheet: Option<Sheet>,
    first: usize,
    cards: usize,
    status: Vec<String>,
    lasting: Vec<String>,
    corner: Option<String>,
}

/// A line of a sheet.
struct Line {
    words: String,
    ink: Rgb,
}

impl Chrome {
    /// Tells the chrome what the map said so far. What is new is shown, one after
    /// another; a message goes to the corner of the world.
    pub fn set_news(&mut self, news: News, now_ms: u64) {
        // The bot has the map's questions in its plan.
        let together = self.together && !self.without;
        let desk = &mut self.desk;
        if !desk.given || news.cards.len() < desk.seen {
            *desk = Desk {
                given: true,
                seen: news.read,
                ..Desk::default()
            };
        }
        desk.news = news;
        while let Some(card) = desk.news.cards.get(desk.seen) {
            if together && card.kind == Kind::Choice {
                desk.seen += 1;
                continue;
            }
            if card.kind != Kind::Message {
                break;
            }
            desk.corner = Some((card.words.clone(), now_ms + CORNER_MS));
            desk.seen += 1;
        }
        if desk.corner.as_ref().is_some_and(|(_, end)| now_ms >= *end) {
            desk.corner = None;
        }
    }

    /// Forgets the news with the game it was of.
    pub fn forget_news(&mut self) {
        self.desk = Desk::default();
    }

    /// The sheet of the news that is open: what was not shown yet, else what the
    /// player reads again.
    pub fn news_sheet(&self) -> Option<Sheet> {
        let desk = &self.desk;
        // The briefing comes first.
        if self.briefing {
            return None;
        }
        // So does what the player is asked, or reads of an industry: news that came over it
        // would take its clicks. The clock waits, and the news is shown after it.
        if self.is_asked() {
            return None;
        }
        let new = desk.seen < desk.news.cards.len();
        new.then_some(Sheet::Card(desk.seen)).or(desk.reads)
    }

    /// Whether a sheet of the player's own is open that is drawn over the news.
    pub(super) fn is_asked(&self) -> bool {
        [
            self.bank_rect(),
            self.cargo_desk_rect(),
            self.retire_rect(),
            self.name_rect(),
            self.founding_rect(),
            self.rights_rect(),
            self.industry_rect(),
            self.take_rect(),
            self.file_rect(),
        ]
        .iter()
        .any(Option::is_some)
    }

    /// Whether the clock waits: the original's does while something is shown.
    pub fn holds_the_clock(&self) -> bool {
        self.desk.seen < self.desk.news.cards.len()
            || self.news_sheet().is_some()
            || self.novelty_rect().is_some()
            || self.founding.is_some()
            || self.plan_holds_the_clock()
            || self.cargo.waits && self.ledger_rect().is_some()
    }

    /// Whether the status lines are to be read from the session.
    pub fn wants_status(&self) -> bool {
        matches!(
            self.news_sheet(),
            Some(Sheet::Status | Sheet::Lasting | Sheet::List)
        )
    }

    pub(super) fn news_shown(&self) -> DeskShown {
        DeskShown {
            sheet: self.news_sheet(),
            first: self.desk.first,
            cards: self.desk.news.cards.len(),
            status: self.desk.news.status.clone(),
            lasting: self.desk.news.lasting.clone(),
            corner: self.corner_words().map(str::to_string),
        }
    }

    /// How many cards were shown.
    pub(super) fn told(&self) -> usize {
        self.desk.seen
    }

    pub(super) fn card(&self) -> Option<&Card> {
        match self.news_sheet()? {
            Sheet::Card(index) => self.desk.news.cards.get(index),
            _ => None,
        }
    }

    /// Whether the open sheet is a choice that waits for its answer.
    pub(super) fn asks(&self) -> bool {
        self.news_sheet() == Some(Sheet::Card(self.desk.seen))
            && self.desk.news.asks
            && self.desk.seen + 1 == self.desk.news.cards.len()
    }

    /// Whether the game has news to read again.
    pub(super) fn has_news(&self) -> bool {
        self.desk.news.kept
    }

    /// The sheet over the world.
    pub fn news_rect(&self) -> Option<Rect> {
        self.news_sheet().map(|_| match self.is_a_paper() {
            true => self.paper_rect(),
            false => self.sheet(310.0),
        })
    }

    /// The player's own deal has an answer among so many cards.
    pub(super) fn await_answer(&mut self, cards: usize) {
        self.desk.answered = cards;
    }

    /// Whether that answer is still to be read: the bank's page makes way for it, and is there
    /// again after it.
    pub(super) fn has_an_answer(&self) -> bool {
        self.desk.seen < self.desk.answered && self.desk.seen < self.desk.news.cards.len()
    }

    /// Whether the player reads news again that was shown.
    pub(super) fn reads_news(&self) -> bool {
        self.desk.reads.is_some()
    }

    /// Whether nothing is to be told first: the open sheet is one that was shown before.
    pub(super) fn reads_again(&self) -> bool {
        self.desk.seen >= self.desk.news.cards.len()
    }

    /// The cards, and which of them is open, where nothing else is to be told after it.
    pub(super) fn issues(&self) -> Option<(&[Card], usize)> {
        let Some(Sheet::Card(now)) = self.news_sheet() else {
            return None;
        };
        let cards = self.desk.news.cards.as_slice();
        (self.desk.seen + 1 >= cards.len()).then_some((cards, now))
    }

    /// Opens a card that was told, and counts the open one as told.
    pub(super) fn read_card(&mut self, nth: usize) {
        self.desk.seen = self.desk.news.cards.len();
        self.read_news(Some(Sheet::Card(nth)));
    }

    /// Opens the list, or a row of it.
    pub(super) fn read_news(&mut self, sheet: Option<Sheet>) {
        (self.desk.reads, self.desk.first) = (sheet, 0);
    }

    /// The player is done with the open sheet.
    pub(super) fn close_news(&mut self) {
        self.desk.first = 0;
        if self.desk.seen < self.desk.news.cards.len() {
            if !self.asks() {
                self.desk.seen += 1;
            }
        } else {
            self.desk.reads = None;
        }
    }

    /// All that was said counts as shown.
    pub(super) fn pass_all_news(&mut self) {
        self.desk.seen = self.desk.news.cards.len();
    }

    /// A question that nobody answered yet is asked in a window again.
    pub(super) fn ask_again(&mut self) {
        if self.desk.news.asks {
            self.desk.seen = self.desk.seen.min(self.desk.news.cards.len() - 1);
        }
    }

    /// The open choice was answered.
    pub(super) fn answered(&mut self) {
        (self.desk.seen, self.desk.first) = (self.desk.seen + 1, 0);
    }

    /// The rows of the list: the status page first where the map writes one, the page of how
    /// long things last, then what was said, newest first.
    fn news_rows(&self) -> Vec<Control> {
        let status = !self.desk.news.status.is_empty();
        let cards = (0..self.desk.news.cards.len()).rev();
        status
            .then_some(Control::NewsStatus)
            .into_iter()
            .chain([Control::Lasting])
            .chain(cards.map(Control::NewsRow))
            .collect()
    }

    /// How deep a row of the list is, and how many fit on it.
    fn news_room(&self, page: Rect) -> (i64, usize) {
        let h = self.skin.line(&self.board, Face::Body) + self.art(10.0);
        (h, (page.h / h).max(1) as usize)
    }

    /// The answers of an open choice, from the sheet's foot up: each as deep as its
    /// words.
    fn answer_buttons(&self, sheet: Rect) -> Vec<Placed> {
        let Some(card) = self.card().filter(|_| self.asks()) else {
            return Vec::new();
        };
        let page = self.sheet_page(sheet);
        let line = self.skin.line(&self.board, Face::Body);
        let pad = self.art(8.0);
        // Above where Close stood on the sheet before: a click too many answers nothing.
        let close = self.sheet_button(sheet, Control::CloseNews).rect;
        let mut bottom = close.y;
        let mut placed: Vec<Placed> = (card.answers.iter().enumerate().rev())
            .map(|(index, answer)| {
                let lines = self.answer_lines(&answer.words, page.w).len().max(1);
                let h = lines as i64 * line + 2 * pad;
                bottom -= h + pad;
                Placed {
                    control: Control::Answer(index),
                    rect: Rect {
                        x: page.x,
                        y: bottom,
                        w: page.w,
                        h,
                    },
                    label: String::new(),
                }
            })
            .collect();
        placed.reverse();
        placed
    }

    fn answer_lines(&self, words: &str, w: i64) -> Vec<String> {
        let room = w - self.art(40.0);
        self.skin.wrap(&self.board, Face::Body, words, room)
    }

    /// Where the words of the sheet stand: over its button, or over the answers.
    fn news_page(&self, sheet: Rect) -> Rect {
        let mut page = self.sheet_page(sheet);
        if let Some(first) = self.answer_buttons(sheet).first() {
            page.h = first.rect.y - self.art(8.0) - page.y;
        }
        page
    }

    /// The buttons of the open sheet.
    pub(super) fn news_buttons(&self) -> Vec<Placed> {
        let (Some(sheet), Some(open)) = (self.news_rect(), self.news_sheet()) else {
            return Vec::new();
        };
        if self.is_a_paper() {
            return self.paper_buttons();
        }
        let mut placed = self.answer_buttons(sheet);
        let page = self.news_page(sheet);
        if matches!(open, Sheet::List) {
            let rows = self.news_rows();
            let (h, room) = self.news_room(page);
            let gap = self.art(6.0);
            let shown = rows.iter().skip(self.desk.first).take(room).enumerate();
            placed.extend(shown.map(|(place, control)| Placed {
                control: *control,
                rect: Rect {
                    y: page.y + place as i64 * h,
                    h: h - gap,
                    ..page
                },
                label: String::new(),
            }));
        }
        placed.extend(self.arrows(self.scrollbar(Roll::News), Control::NewsScroll));
        if self.asks() {
            return placed;
        }
        let mut close = self.sheet_button(sheet, Control::CloseNews);
        if !matches!(open, Sheet::List) && self.reads_again() {
            let mut list = self.sheet_button(sheet, Control::News);
            list.label = "All news".to_string();
            let aside = self.art(105.0);
            list.rect.x -= aside;
            close.rect.x += aside;
            placed.push(list);
        }
        placed.push(close);
        placed
    }

    /// The page of the open sheet, how many of its lines or rows show and how many there are.
    pub(super) fn news_rows_of(&self, sheet: Rect) -> Option<(Rect, usize, usize)> {
        if self.is_a_paper() {
            return Some(self.paper_rows());
        }
        let page = self.news_page(sheet);
        let (room, all) = match self.news_sheet()? {
            Sheet::List => (self.news_room(page).1, self.news_rows().len()),
            _ => {
                let line = self.skin.line(&self.board, Face::Body);
                let room = (page.h / line).max(1) as usize;
                (room, self.news_lines(page.w).len())
            }
        };
        Some((page, room, all))
    }

    /// Scrolls the open sheet by lines or rows, no further than its end.
    pub(super) fn scroll_news(&mut self, by: i32) {
        let rows = self.news_rect().and_then(|sheet| self.news_rows_of(sheet));
        let Some((_, room, all)) = rows else {
            return;
        };
        let last = all.saturating_sub(room);
        self.desk.first = (self.desk.first)
            .saturating_add_signed(by as isize)
            .min(last);
    }

    /// The lines of the open card or of the status page, broken to a width.
    fn news_lines(&self, w: i64) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        let mut add = |words: &str, ink: Rgb| {
            for paragraph in words.lines() {
                let broken = self.skin.wrap(&self.board, Face::Body, paragraph, w);
                // An empty line stays one.
                let broken = if broken.is_empty() {
                    vec![String::new()]
                } else {
                    broken
                };
                lines.extend(broken.into_iter().map(|words| Line { words, ink }));
            }
        };
        let Some(card) = self.card() else {
            let (title, page) = match self.news_sheet() {
                Some(Sheet::Lasting) => (crate::lasting::TITLE, &self.desk.news.lasting),
                _ => ("How the game stands", &self.desk.news.status),
            };
            add(title, paint::NOTE);
            for words in page {
                add("\n", paint::INK);
                add(words, paint::INK);
            }
            return lines;
        };
        if self.asks() {
            let waits = format!("{}. The clock waits for your answer.", card.date);
            add(&waits, paint::MUTED);
        } else {
            add(&card.date, paint::MUTED);
        }
        if let Some(title) = &card.title {
            add(title, paint::NOTE);
        }
        add(&card.words, paint::INK);
        if let Some(given) = card.answered.and_then(|answer| card.answers.get(answer)) {
            add(&format!("\nYour answer: {}", given.words), paint::NOTE);
        }
        if self.asks() {
            // What an answer would do in the original and does not here.
            for (index, answer) in card.answers.iter().enumerate() {
                if let Some(note) = &answer.note {
                    add(&format!("Answer {}. {note}", index + 1), paint::MUTED);
                }
            }
        }
        if let Some(note) = &card.note {
            add(&format!("\n{note}"), paint::MUTED);
        }
        lines
    }

    /// The words on the open sheet, as they can be scrolled to: for a test and for
    /// what is said of a picture.
    pub fn news_words(&self) -> Vec<String> {
        let Some(sheet) = self.news_rect() else {
            return Vec::new();
        };
        if self.is_a_paper() {
            return self.paper_words();
        }
        let lines = self.news_lines(self.news_page(sheet).w);
        lines.into_iter().map(|line| line.words).collect()
    }

    /// How many of those lines are above the page, and how many show.
    pub fn news_part(&self) -> (usize, usize) {
        if self.is_a_paper() {
            return (self.desk.first, self.paper_rows().1);
        }
        let line = self.skin.line(&self.board, Face::Body);
        let page = self.news_rect().map(|sheet| self.news_page(sheet));
        let room = page.map_or(0, |page| (page.h / line).max(1) as usize);
        (self.desk.first, room)
    }

    /// What stands in the corner of the world.
    pub fn corner_words(&self) -> Option<&str> {
        self.desk.corner.as_ref().map(|(words, _)| words.as_str())
    }

    /// The lines of the message in the upper left corner of the world, and where it stands.
    fn corner_note(&self) -> Option<(Vec<String>, Rect)> {
        let v = self.viewport;
        let (pad, step) = (self.art(14.0), self.skin.line(&self.board, Face::Body));
        let room = v.w * 2 / 5;
        let lines = self
            .skin
            .wrap(&self.board, Face::Body, self.corner_words()?, room);
        let widths = lines.iter();
        let w = widths.map(|line| self.skin.width(&self.board, Face::Body, line));
        let note = Rect {
            x: v.x + pad,
            y: v.y + pad,
            w: w.max().unwrap_or(0) + 2 * pad,
            h: lines.len() as i64 * step + 2 * pad,
        };
        Some((lines, note))
    }

    pub(super) fn corner_rect(&self) -> Option<Rect> {
        self.corner_note().map(|(_, note)| note)
    }

    /// Draws that message, as the original has it.
    pub(super) fn draw_corner(&self, frame: &mut Frame) {
        let Some((lines, note)) = self.corner_note() else {
            return;
        };
        let (pad, step) = (self.art(14.0), self.skin.line(&self.board, Face::Body));
        paint::fill(frame, note, paint::WOOD);
        paint::edge(frame, note, paint::BRASS);
        for (index, line) in lines.iter().enumerate() {
            let at = (note.x + pad, note.y + pad + index as i64 * step);
            let ink = paint::INK;
            self.skin
                .write(frame, &self.board, Face::Body, line, at, ink, note.right());
        }
    }

    /// The open sheet with its words; its buttons are drawn over it.
    pub(super) fn draw_news(&self, frame: &mut Frame, state: &ChromeState) {
        let (Some(sheet), Some(open)) = (self.news_rect(), self.news_sheet()) else {
            return;
        };
        if self.is_a_paper() {
            return self.draw_paper(frame, state);
        }
        self.draw_frame(frame, sheet);
        let page = self.news_page(sheet);
        let step = self.skin.line(&self.board, Face::Body);
        if open != Sheet::List {
            let room = (page.h / step).max(1) as usize;
            let lines = self.news_lines(page.w).into_iter();
            for (row, line) in lines.skip(self.desk.first).take(room).enumerate() {
                let row = Rect {
                    y: page.y + row as i64 * step,
                    h: step,
                    ..page
                };
                self.centred(frame, Face::Body, &line.words, row, line.ink);
            }
        } else if self.news_rows().is_empty() {
            let row = Rect { h: step, ..page };
            self.centred(frame, Face::Body, "No news yet.", row, paint::INK);
        }
        self.draw_bar(frame, Roll::News);
        for placed in self.news_buttons() {
            self.draw_control(frame, &placed, state);
            self.write_row(frame, &placed);
        }
    }

    /// The words on a row of the list or on an answer.
    fn write_row(&self, frame: &mut Frame, placed: &Placed) {
        let r = placed.rect;
        let pad = self.art(12.0);
        let step = self.skin.line(&self.board, Face::Body);
        let words = match placed.control {
            Control::NewsStatus => vec!["How the game stands".to_string()],
            Control::Lasting => vec![crate::lasting::TITLE.to_string()],
            Control::NewsRow(index) => {
                let Some(card) = self.desk.news.cards.get(index) else {
                    return;
                };
                let text = format!("{}  {}", card.date, card.line());
                vec![self.cut(&text, r.w - 2 * pad)]
            }
            Control::Answer(index) => {
                let card = self.card();
                let Some(answer) = card.and_then(|card| card.answers.get(index)) else {
                    return;
                };
                self.answer_lines(&answer.words, r.w)
            }
            _ => return,
        };
        let top = r.y + (r.h - words.len() as i64 * step) / 2;
        for (index, line) in words.iter().enumerate() {
            let at = (r.x + pad, top + index as i64 * step);
            let limit = r.right() - pad / 2;
            self.skin
                .write(frame, &self.board, Face::Body, line, at, paint::DARK, limit);
        }
    }

    /// Words cut to a width, with dots for what is left out.
    pub(super) fn cut(&self, words: &str, w: i64) -> String {
        let fits = |words: &str| self.skin.width(&self.board, Face::Body, words) <= w;
        if fits(words) {
            return words.to_string();
        }
        let mut short: String = words.to_string();
        while short.pop().is_some() {
            let dotted = format!("{}...", short.trim_end());
            if fits(&dotted) {
                return dotted;
            }
        }
        String::new()
    }
}
