//! The ledger: the original's book over the world, with the company's accounts by the year,
//! the list of its trains and that of its stations. As in the original a click on a heading
//! sorts by it, the largest first, and another turns that round; a click on a row goes to the
//! train or the station (`docs/evidence/original-lists-v1.md`). Declared: the pages are chosen
//! by their names at the head of the page, and names go from A on first.

use std::cmp::Ordering;

use raster2d::Frame;

use super::lists::{emblem_of, FACE, PAINTING};
use super::paint::{self, DARK};
use super::*;
use crate::railway::{LedgerLine, LedgerPage, LedgerPicture};

/// The original's book, and its ribbon.
const BOOK: &str = "Ledger_Inside.imb";
const COVER: &str = "Ledger_Front.imb";
const EXTRA: &str = "Ledger_Extra.imb";
const RIBBON: usize = 10;

/// The book and its page without the art, on the board of 1600 pixels.
const BOOK_SIZE: (f64, f64) = (1178.0, 809.0);
const PAPER: Rgb = [208, 200, 184];
/// Lines on the page, and what is under the pointer.
const RULE: Rgb = [150, 138, 118];
const HEAD: Rgb = [122, 62, 22];
const LOSS: Rgb = [170, 28, 20];

/// A picture of a bag.
type Picture<'a> = (&'a str, usize);

/// How the page is sorted: by a column, and whether that is turned round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Order {
    column: usize,
    turned: bool,
}

/// The colour of a curve, by the column it is of.
fn curve_ink(column: usize) -> Rgb {
    const INKS: [Rgb; 5] = [
        [30, 60, 170],
        [20, 110, 50],
        [150, 40, 130],
        [190, 40, 30],
        [160, 100, 0],
    ];
    INKS[column.saturating_sub(1) % INKS.len()]
}

impl Chrome {
    /// The book, while it is open.
    pub(super) fn ledger_rect(&self) -> Option<Rect> {
        (self.cargo.ledger && self.has_ledger()).then(|| self.book_rect())
    }

    /// Whether the game keeps books.
    pub(super) fn has_ledger(&self) -> bool {
        self.railway.express
    }

    /// Where the book lies, open or closed.
    pub(super) fn book_rect(&self) -> Rect {
        let v = self.viewport;
        let size = self.skin.size(&self.board, BOOK, 0);
        let (w, h) = size.unwrap_or((self.art(BOOK_SIZE.0), self.art(BOOK_SIZE.1)));
        Rect {
            x: v.x + (v.w - w) / 2,
            y: v.y + self.art(6.0),
            w,
            h,
        }
    }

    /// The closed book as the year ends (#764): its cover with the year in golden figures, and
    /// the ribbon.
    pub(super) fn cover_buttons(&self) -> Vec<Placed> {
        let book = self.book_rect();
        let ribbon = self.ribbon_rect(book);
        let cover = Rect {
            h: ribbon.y - book.y,
            ..book
        };
        let place = |control, rect, label: &str| Placed {
            control,
            rect,
            label: label.to_string(),
        };
        vec![
            place(Control::NewLook, cover, "Open the ledger"),
            place(Control::LeaveNew, ribbon, "Exit"),
        ]
    }

    pub(super) fn draw_cover(&self, frame: &mut Frame, year: i32, state: &ChromeState) {
        let book = self.book_rect();
        let figures = year.to_string();
        if self
            .skin
            .image(frame, &self.board, (COVER, 0), (book.x, book.y), None)
        {
            // The picture of a nought is the third of the bag.
            let digits: Vec<usize> = (figures.bytes().filter(u8::is_ascii_digit))
                .map(|digit| usize::from(digit - b'0') + 2)
                .collect();
            let size = |digit: &usize| self.skin.size(&self.board, COVER, *digit);
            let wide: i64 = digits.iter().filter_map(size).map(|(w, _)| w).sum();
            // Under the name of the game, as in the original's picture.
            let mut x = book.x + (book.w * 52 / 100) - wide / 2;
            for digit in digits {
                let Some((w, h)) = size(&digit) else { continue };
                let y = book.y + book.h * 51 / 100 - h / 2;
                self.skin
                    .image(frame, &self.board, (COVER, digit), (x, y), None);
                x += w;
            }
        } else {
            paint::fill(frame, book, paint::WOOD);
            paint::edge(frame, book, paint::NOTE);
            self.centred(frame, Face::Large, &figures, book, paint::NOTE);
        }
        let step = self.skin.line(&self.board, Face::Body);
        let foot = Rect {
            y: book.y + book.h * 80 / 100,
            h: step,
            ..book
        };
        let ink = match self.hover == Some(Control::NewLook) {
            true => paint::NOTE,
            false => paint::MUTED,
        };
        self.centred(frame, Face::Body, "Click to open the ledger", foot, ink);
        for placed in self.cover_buttons() {
            if placed.control == Control::LeaveNew {
                self.draw_ribbon(frame, &placed, state);
            }
        }
    }

    fn ribbon_rect(&self, book: Rect) -> Rect {
        let ribbon = self.skin.size(&self.board, EXTRA, RIBBON);
        let (w, h) = ribbon.unwrap_or((self.art(104.0), self.art(120.0)));
        Rect {
            x: book.x + book.w / 10,
            y: self.ledger_page(book).bottom() + self.art(24.0),
            w,
            h,
        }
    }

    /// The red ribbon that closes the book.
    fn draw_ribbon(&self, frame: &mut Frame, placed: &Placed, state: &ChromeState) {
        let at = (placed.rect.x, placed.rect.y);
        let ribbon = (EXTRA, RIBBON);
        if self.skin.image(frame, &self.board, ribbon, at, None) {
            let words = Rect {
                h: placed.rect.h * 3 / 4,
                ..placed.rect
            };
            self.centred(frame, Face::Body, &placed.label, words, paint::NOTE);
        } else {
            self.draw_control(frame, placed, state);
        }
    }

    /// The page inside the book: right of its rings and inside its edges.
    fn ledger_page(&self, book: Rect) -> Rect {
        let (w, h) = (book.w as f64, book.h as f64);
        let [left, top, right, bottom] = [0.135, 0.085, 0.94, 0.885];
        let at = |part: f64, of: f64| (part * of).round() as i64;
        Rect {
            x: book.x + at(left, w),
            y: book.y + at(top, h),
            w: at(right - left, w),
            h: at(bottom - top, h),
        }
    }

    pub(super) fn ledger_shown(&self) -> LedgerPage {
        self.cargo.page
    }

    /// Whether the ledger is to be read from the session, and which page of it.
    pub fn wants_ledger(&self) -> Option<LedgerPage> {
        self.cargo.ledger.then_some(self.cargo.page)
    }

    /// The company that a page is of.
    pub fn ledger_of(&self) -> Option<u32> {
        self.cargo.of
    }

    pub(super) fn turn_ledger(&mut self, page: LedgerPage) {
        let again = page == self.cargo.page && page.is_of_a_company();
        if again {
            let all = &self.railway.holders;
            let here = all.iter().position(|one| one.0 == self.cargo.of);
            let next = here.map_or(0, |nth| (nth + 1) % all.len().max(1));
            self.cargo.of = all.get(next).and_then(|one| one.0);
        }
        (self.cargo.page, self.cargo.order, self.cargo.first) = (page, None, 0);
    }

    /// A click on a heading: by it, or turned round.
    pub(super) fn sort_ledger(&mut self, column: usize) {
        let again = self.cargo.order.filter(|order| order.column == column);
        self.cargo.order = Some(Order {
            column,
            turned: again.is_some_and(|order| !order.turned),
        });
        self.cargo.first = 0;
    }

    /// The rows of a list in the order they are shown.
    pub fn ledger_lines(&self) -> Vec<&LedgerLine> {
        let mut lines: Vec<&LedgerLine> = self.railway.lists.lines.iter().collect();
        if let Some(order) = self.cargo.order {
            lines.sort_by(|a, b| {
                let [a, b] = [a, b].map(|line| line.cells.get(order.column));
                let (Some(a), Some(b)) = (a, b) else {
                    return Ordering::Equal;
                };
                let turned = |by: Ordering| if order.turned { by.reverse() } else { by };
                match (a.value, b.value) {
                    (Some(a), Some(b)) => turned(b.total_cmp(&a)),
                    // What is not known stands last, either way.
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => turned(a.words.cmp(&b.words)),
                }
            });
        }
        lines
    }

    fn ledger_row(&self) -> i64 {
        match self.cargo.page {
            LedgerPage::Accounts => self.line_height(),
            _ => self.line_height() + self.art(10.0),
        }
    }

    /// How deep the two rows of the pages' names are.
    fn names_height(&self) -> i64 {
        2 * (self.line_height() + self.art(6.0))
    }

    /// How deep the names of the pages are, and with them the headings of a list.
    fn above_rows(&self) -> i64 {
        let names = self.names_height() + self.art(14.0);
        match self.cargo.page {
            LedgerPage::Accounts => names,
            page => {
                let title = i64::from(page.has_a_title()) * self.line_height();
                names + title + self.curves_height() + 2 * self.line_height() + self.art(8.0)
            }
        }
    }

    fn curves_height(&self) -> i64 {
        match self.cargo.page {
            LedgerPage::Shares => self.art(250.0),
            _ => 0,
        }
    }

    fn rows_room(&self, page: Rect) -> Rect {
        let above = self.above_rows();
        Rect {
            y: page.y + above,
            h: page.h - above,
            ..page
        }
    }

    /// How many rows fit on the page, and how many there are.
    fn ledger_rows(&self, page: Rect) -> (usize, usize) {
        let fit = (self.rows_room(page).h / self.ledger_row()).max(1) as usize;
        let all = match self.cargo.page {
            LedgerPage::Accounts => self.railway.ledger.len(),
            _ => self.railway.lists.lines.len(),
        };
        (fit, all)
    }

    pub(super) fn scroll_ledger(&mut self, by: i32) {
        let Some(book) = self.ledger_rect() else {
            return;
        };
        let (fit, all) = self.ledger_rows(self.ledger_page(book));
        self.cargo.first = (self.cargo.first)
            .saturating_add_signed(by as isize)
            .min(all.saturating_sub(fit));
    }

    /// The room of the page's rows, how many show and how many there are.
    pub(super) fn ledger_room(&self) -> Option<(Rect, usize, usize)> {
        let page = self.ledger_page(self.ledger_rect()?);
        let (fit, all) = self.ledger_rows(page);
        Some((self.rows_room(page), fit, all))
    }

    /// How large the picture at the left of a row is, where there is one.
    fn picture_size(&self, line: &LedgerLine) -> Option<(i64, i64)> {
        let high = self.ledger_row() - self.art(4.0);
        let sized = |(bag, place): Picture| self.skin.size(&self.board, bag, place);
        let size = match line.picture.as_ref()? {
            LedgerPicture::Engine(name) => sized(self.skin.engine_side(name)?)?,
            LedgerPicture::Cargo(name) => {
                let wide = self.skin.cargo_width(&self.board, Some(name));
                (wide, self.line_height())
            }
            LedgerPicture::Emblem(company) => {
                sized(emblem_of(*company))?;
                (high, high)
            }
            LedgerPicture::Portrait(face) => {
                sized(self.skin.portrait(*face)?)?;
                ((high as f64 * FACE).round() as i64, high)
            }
            LedgerPicture::Building(model) => {
                self.skin.building(model)?;
                ((high as f64 * PAINTING).round() as i64, high)
            }
        };
        (size.0 > 0).then_some(size)
    }

    fn draw_picture(&self, frame: &mut Frame, line: &LedgerLine, row: Rect, end: i64) {
        let (Some((w, h)), Some(picture)) = (self.picture_size(line), &line.picture) else {
            return;
        };
        let y = row.y + (row.h - h) / 2;
        match picture {
            LedgerPicture::Engine(name) => {
                if let Some(side) = self.skin.engine_side(name) {
                    let at = (end - w, y);
                    self.skin.image(frame, &self.board, side, at, None);
                }
            }
            LedgerPicture::Cargo(name) => {
                let at = (row.x, y);
                self.skin.cargo(frame, &self.board, Some(name), at, h);
            }
            LedgerPicture::Emblem(company) => {
                let (at, size) = ((row.x, y), Some((h, h)));
                let emblem = emblem_of(*company);
                self.skin.image(frame, &self.board, emblem, at, size);
            }
            LedgerPicture::Portrait(face) => {
                self.draw_face(frame, *face, Rect { y, h, ..row });
            }
            LedgerPicture::Building(model) => {
                if let Some(painting) = self.skin.building(model) {
                    let room = [row.x, y, w, h];
                    self.skin.middle_of(frame, (&painting, 0), room, PAINTING);
                }
            }
        }
    }

    /// Whether a row's picture says what its first cell would.
    fn is_an_engine(&self, line: &LedgerLine) -> bool {
        let engine = matches!(line.picture, Some(LedgerPicture::Engine(_)));
        engine && self.picture_size(line).is_some()
    }

    /// Where each column of the list ends, and how wide it is. They are as wide as what stands
    /// in them, in any row, so that nothing moves as the page is turned; what room there is
    /// lies between them.
    fn columns(&self, page: Rect) -> Vec<(i64, i64)> {
        let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
        let lists = &self.railway.lists;
        let widths = lists.heads.iter().enumerate().map(|(column, head)| {
            let head = head.iter().map(|words| wide(words)).max().unwrap_or(0);
            let cells = lists.lines.iter().filter_map(|line| {
                let picture = self.picture_size(line).filter(|_| column == 0);
                if let Some((w, _)) = picture.filter(|_| self.is_an_engine(line)) {
                    return Some(w);
                }
                let beside = picture.map_or(0, |(w, _)| w + self.art(12.0));
                Some(beside + wide(&line.cells.get(column)?.words))
            });
            cells.fold(head, i64::max)
        });
        let widths: Vec<i64> = widths.collect();
        let left = page.w - widths.iter().sum::<i64>();
        let gap = left / (widths.len().max(2) as i64 - 1);
        let mut x = page.x;
        let ends = widths.into_iter().map(|w| {
            let end = x + w;
            x = end + gap;
            (end, w)
        });
        ends.collect()
    }

    pub(super) fn ledger_buttons(&self) -> Vec<Placed> {
        let Some(book) = self.ledger_rect() else {
            return Vec::new();
        };
        let page = self.ledger_page(book);
        let line = self.line_height();
        let mut placed = Vec::new();
        let place = |control: Control, rect: Rect| Placed {
            control,
            rect,
            label: places::label(control).to_string(),
        };
        let in_a_row = LedgerPage::IN_A_ROW;
        let w = page.w / in_a_row as i64;
        for (nth, one) in LedgerPage::ALL.into_iter().enumerate() {
            let rect = Rect {
                x: page.x + (nth % in_a_row) as i64 * w,
                y: page.y + (nth / in_a_row) as i64 * self.names_height() / 2,
                w,
                h: self.names_height() / 2,
            };
            placed.push(place(Control::TurnLedger(one), rect));
        }
        let room = self.rows_room(page);
        let (fit, _) = self.ledger_rows(page);
        if self.cargo.page != LedgerPage::Accounts {
            let half = self.art(6.0);
            let sorted = !self.cargo.page.is_a_table();
            let columns = self.columns(page).into_iter();
            for (column, (end, w)) in columns.enumerate().filter(|_| sorted) {
                let rect = Rect {
                    x: end - w - half,
                    y: room.y - 2 * line - self.art(8.0),
                    w: w + 2 * half,
                    h: 2 * line + self.art(4.0),
                };
                placed.push(place(Control::SortLedger(column), rect));
            }
            let lines = self.ledger_lines().into_iter();
            let h = self.ledger_row();
            for (nth, one) in lines.skip(self.cargo.first).take(fit).enumerate() {
                let rect = Rect {
                    y: room.y + nth as i64 * h,
                    h,
                    ..room
                };
                placed.push(place(Control::LedgerRow(one.id), rect));
            }
        }
        // They stand beside the page, on the cover, and leave the rows alone.
        placed.extend(self.arrows(self.scrollbar(Roll::Cargo), Control::CargoScroll));
        placed.push(place(Control::LeaveCargo, self.ribbon_rect(book)));
        placed
    }

    pub(super) fn draw_ledger(&self, frame: &mut Frame, state: &ChromeState) {
        let Some(book) = self.ledger_rect() else {
            return;
        };
        let at = (book.x, book.y);
        if !self.skin.image(frame, &self.board, (BOOK, 0), at, None) {
            paint::fill(frame, book, paint::WOOD);
            let page = self.ledger_page(book);
            let rim = self.art(16.0);
            let paper = Rect {
                x: page.x - rim,
                y: page.y - rim,
                w: page.w + 2 * rim,
                h: page.h + 2 * rim,
            };
            paint::fill(frame, paper, PAPER);
        }
        let page = self.ledger_page(book);
        match self.cargo.page {
            LedgerPage::Accounts => self.draw_accounts(frame, page),
            _ => self.draw_book_list(frame, page),
        }
        self.draw_bar(frame, Roll::Cargo);
        for placed in self.ledger_buttons() {
            let hover = self.hover == Some(placed.control);
            match placed.control {
                Control::TurnLedger(one) => {
                    let shown = one == self.cargo.page;
                    let ink = if shown { HEAD } else { DARK };
                    self.centred(frame, Face::Body, &placed.label, placed.rect, ink);
                    if !shown {
                        self.underline(frame, &placed.label, placed.rect, hover);
                    }
                }
                Control::LeaveCargo => self.draw_ribbon(frame, &placed, state),
                // Drawn with the list.
                Control::SortLedger(_) | Control::LedgerRow(_) => {}
                _ => self.draw_control(frame, &placed, state),
            }
        }
    }

    /// The line under words that can be clicked, in the middle of `rect`.
    fn underline(&self, frame: &mut Frame, words: &str, rect: Rect, hover: bool) {
        let w = self.skin.width(&self.board, Face::Body, words);
        let line = Rect {
            x: rect.x + (rect.w - w) / 2,
            y: rect.y + (rect.h + self.line_height()) / 2 - self.art(2.0),
            w,
            h: self.art(if hover { 4.0 } else { 2.0 }).max(1),
        };
        paint::fill(frame, line, if hover { HEAD } else { DARK });
    }

    /// What came in and went out, by the year.
    fn draw_accounts(&self, frame: &mut Frame, page: Rect) {
        let line = self.line_height();
        let room = self.rows_room(page);
        let (fit, _) = self.ledger_rows(page);
        let shown = self.railway.ledger.iter().skip(self.cargo.first).take(fit);
        for (nth, row) in shown.enumerate() {
            let y = room.y + nth as i64 * line;
            let ink = if row.head { HEAD } else { DARK };
            let cargo = (!row.head).then_some(row.name.as_str());
            let at = (room.x + self.art(8.0), y);
            let picture = cargo.map_or(0, |cargo| {
                self.skin.cargo(frame, &self.board, Some(cargo), at, line)
            });
            let mut write = |words: &str, x: i64| {
                self.skin.write(
                    frame,
                    &self.board,
                    Face::Body,
                    words,
                    (x, y),
                    ink,
                    room.right(),
                );
            };
            let indent = match row.head {
                true => 0,
                false => self.art(16.0) + picture,
            };
            write(&row.name, room.x + indent);
            // The figures end below each other.
            for (words, end) in [(&row.loads, 0.68), (&row.dollars, 0.98)] {
                let w = self.skin.width(&self.board, Face::Body, words);
                write(words, room.x + (room.w as f64 * end) as i64 - w);
            }
        }
    }

    /// The curves of a page over its rows, each in the colour of its heading.
    fn draw_curves(&self, frame: &mut Frame, page: Rect) {
        let curves = &self.railway.lists.curves;
        let above = self.names_height() + self.line_height() + self.art(18.0);
        let room = Rect {
            y: page.y + above,
            h: self.curves_height() - self.art(24.0),
            ..page
        };
        paint::edge(frame, room, RULE);
        let all = curves.iter().flat_map(|(_, curve)| curve).copied();
        let (low, high) = all.fold((0.0_f64, 1.0_f64), |(low, high), one| {
            (low.min(one), high.max(one))
        });
        let pad = self.art(8.0);
        let place = |nth: usize, count: usize, value: f64| {
            let wide = (room.w - 2 * pad) as f64;
            let x = wide * nth as f64 / (count.max(2) - 1) as f64;
            let y = (high - value) / (high - low) * (room.h - 2 * pad) as f64;
            (
                room.x + pad + x.round() as i64,
                room.y + pad + y.round() as i64,
            )
        };
        // Where nothing is.
        let (from, to) = (place(0, 2, 0.0), place(1, 2, 0.0));
        paint::line(frame, room, from, to, RULE);
        for (column, curve) in curves {
            let ink = curve_ink(*column);
            for nth in 1..curve.len() {
                let from = place(nth - 1, curve.len(), curve[nth - 1]);
                let to = place(nth, curve.len(), curve[nth]);
                for down in 0..self.art(3.0).max(1) {
                    let [from, to] = [from, to].map(|(x, y)| (x, y + down));
                    paint::line(frame, room, from, to, ink);
                }
            }
        }
        if curves.iter().all(|(_, curve)| curve.len() < 2) {
            let words = "The curves begin after two years.";
            self.centred(frame, Face::Body, words, room, DARK);
        }
    }

    fn draw_book_list(&self, frame: &mut Frame, page: Rect) {
        if self.cargo.page.has_a_title() {
            let title = Rect {
                y: page.y + self.names_height() + self.art(6.0),
                h: self.line_height(),
                ..page
            };
            self.centred(frame, Face::Body, &self.railway.lists.title, title, HEAD);
        }
        if self.cargo.page == LedgerPage::Shares {
            self.draw_curves(frame, page);
        }
        let columns = self.columns(page);
        let (line, room) = (self.line_height(), self.rows_room(page));
        let write = |frame: &mut Frame, words: &str, (end, y): (i64, i64), ink: Rgb| {
            let x = end - self.skin.width(&self.board, Face::Body, words);
            self.skin.write(
                frame,
                &self.board,
                Face::Body,
                words,
                (x, y),
                ink,
                page.right() + 1,
            );
        };
        for (column, head) in self.railway.lists.heads.iter().enumerate() {
            let Some((end, _)) = columns.get(column) else {
                continue;
            };
            let by = self.cargo.order.is_some_and(|order| order.column == column);
            let hover = self.hover == Some(Control::SortLedger(column));
            let curved = self.railway.lists.curves.iter().any(|one| one.0 == column);
            let ink = match by || hover {
                true => HEAD,
                false if curved => curve_ink(column),
                false => DARK,
            };
            let lines = head.iter().rev().filter(|words| !words.is_empty());
            for (nth, words) in lines.enumerate() {
                let y = room.y - self.art(8.0) - (nth as i64 + 1) * line;
                write(frame, words, (*end, y), ink);
                let w = self.skin.width(&self.board, Face::Body, words);
                let under = Rect {
                    x: end - w,
                    y: y + line - self.art(2.0),
                    w,
                    h: self.art(2.0).max(1),
                };
                if !self.cargo.page.is_a_table() {
                    paint::fill(frame, under, ink);
                }
            }
        }
        let h = self.ledger_row();
        let (fit, _) = self.ledger_rows(page);
        let lines = self.ledger_lines().into_iter();
        for (nth, one) in lines.skip(self.cargo.first).take(fit).enumerate() {
            let row = Rect {
                y: room.y + nth as i64 * h,
                h,
                ..room
            };
            if self.hover == Some(Control::LedgerRow(one.id)) {
                paint::wash(frame, row, RULE, 80);
            }
            let y = row.y + (h - line) / 2;
            for (column, (cell, (end, _))) in one.cells.iter().zip(&columns).enumerate() {
                if column == 0 {
                    self.draw_picture(frame, one, row, *end);
                    if self.is_an_engine(one) {
                        continue;
                    }
                }
                // A loss is red, and nothing else is.
                let ink = if cell.words.starts_with("-$") {
                    LOSS
                } else {
                    DARK
                };
                write(frame, &cell.words, (*end, y), ink);
            }
            let under = Rect {
                y: row.bottom() - 1,
                h: 1,
                ..row
            };
            paint::fill(frame, under, RULE);
        }
        if self.railway.lists.lines.is_empty() {
            let words = match self.cargo.page {
                LedgerPage::Trains => "The company has no train yet.",
                LedgerPage::Stations => "The company has no station yet.",
                _ => &self.railway.lists.none,
            };
            self.centred(frame, Face::Body, words, Rect { h: line, ..room }, DARK);
        }
    }
}
