//! The newspaper (#764): what the papers of a map say stands on the original's sheet, under a
//! masthead, with arrows to the issues before and after it.
//!
//! Declared: the paper has the name of this client's own, for the original's comes by chance;
//! the made-up articles beside the news are left out; a click on the article is as good as one
//! on *Exit*.

use raster2d::Frame;

use super::*;
use crate::news::Kind;

const PAPER: &str = "Newspaper.imb";
/// The sheet with its shadow, and its size in the art's own pixels.
const SHEET: usize = 0;
const SIZE: [f64; 2] = [775.0, 509.0];
/// The board that size is for.
const DRAWN_FOR: f64 = 1024.0;
/// Its arrows: to the left and to the right.
const LEFT: usize = 1;
const RIGHT: usize = 3;

const NAME: &str = "Railway News";
const PRINT: Rgb = [26, 24, 22];
const FADED: Rgb = [96, 90, 80];
const GILT: Rgb = [122, 72, 0];
const LIT: Rgb = [196, 40, 20];
const SHEET_COLOUR: Rgb = [204, 204, 194];

/// The article as it is set: in which letters, line by line.
struct Article {
    room: Rect,
    face: Face,
    lines: Vec<(String, Rgb)>,
}

impl Chrome {
    /// Whether the open sheet is an issue of the paper.
    pub(super) fn is_a_paper(&self) -> bool {
        self.card().is_some_and(|card| card.kind == Kind::Newspaper)
    }

    pub(super) fn paper_rect(&self) -> Rect {
        let v = self.viewport;
        let size = self.skin.size(&self.board, PAPER, SHEET);
        let to_art = 1_600.0 / DRAWN_FOR;
        let [w, h] = SIZE.map(|side| self.art(side * to_art));
        let (w, h) = size.unwrap_or((w, h));
        Rect {
            x: v.x + (v.w - w) / 2,
            y: v.y + self.art(6.0),
            w,
            h,
        }
    }

    /// A place on the sheet, from its picture's own pixels.
    fn on_paper(&self, [x, y, w, h]: [f64; 4]) -> Rect {
        let sheet = self.paper_rect();
        let at = |part: f64, of: f64, to: i64| (part / of * to as f64).round() as i64;
        let (left, top) = (at(x, SIZE[0], sheet.w), at(y, SIZE[1], sheet.h));
        Rect {
            x: sheet.x + left,
            y: sheet.y + top,
            w: at(x + w, SIZE[0], sheet.w) - left,
            h: at(y + h, SIZE[1], sheet.h) - top,
        }
    }

    /// The headline, broken to the sheet's width.
    fn headline(&self) -> Vec<String> {
        let title = self.card().and_then(|card| card.title.as_deref());
        let wide = self.on_paper([60.0, 0.0, 655.0, 1.0]).w;
        self.skin
            .wrap(&self.board, Face::Headline, title.unwrap_or_default(), wide)
    }

    /// The article under it: in large letters where they find room, else in small ones.
    fn article(&self) -> Article {
        let deep = self.headline().len() as i64 * self.skin.line(&self.board, Face::Headline);
        let mut room = self.on_paper([90.0, 118.0, 595.0, 334.0]);
        let over = deep + self.art(10.0);
        (room.y, room.h) = (room.y + over, room.h - over);
        let set = |face: Face| {
            let mut lines = Vec::new();
            let mut add = |words: &str, ink: Rgb| {
                for paragraph in words.lines() {
                    let broken = self.skin.wrap(&self.board, face, paragraph, room.w);
                    match broken.is_empty() {
                        true => lines.push((String::new(), ink)),
                        false => lines.extend(broken.into_iter().map(|words| (words, ink))),
                    }
                }
            };
            if let Some(card) = self.card() {
                add(card.words.trim(), PRINT);
                if let Some(note) = &card.note {
                    add(&format!("\n{note}"), FADED);
                }
            }
            Article { room, face, lines }
        };
        let large = set(Face::Article);
        if large.lines.len() as i64 * self.skin.line(&self.board, large.face) <= room.h {
            return large;
        }
        set(Face::Body)
    }

    /// The article's room, how many of its lines show and how many there are.
    pub(super) fn paper_rows(&self) -> (Rect, usize, usize) {
        let article = self.article();
        let line = self.skin.line(&self.board, article.face);
        let room = (article.room.h / line).max(1) as usize;
        (article.room, room, article.lines.len())
    }

    /// All that stands on the sheet, from its date on.
    pub(super) fn paper_words(&self) -> Vec<String> {
        let date = self.card().map(|card| card.date.clone());
        let lines = self.article().lines.into_iter().map(|(words, _)| words);
        date.into_iter()
            .chain(self.headline())
            .chain(lines)
            .collect()
    }

    /// The issue so many before or after the open one, among those that were shown. None while
    /// more is to be told first.
    fn issue(&self, by: i32) -> Option<usize> {
        let (cards, now) = self.issues()?;
        let is_one = |nth: &usize| cards[*nth].kind == Kind::Newspaper;
        if by < 0 {
            (0..now).rev().find(is_one)
        } else {
            (now + 1..cards.len()).find(is_one)
        }
    }

    pub(super) fn turn_issue(&mut self, by: i32) {
        if let Some(issue) = self.issue(by) {
            self.read_card(issue);
        }
    }

    /// The buttons of the sheet. The article closes it too: its middle is where a dialog has
    /// its *Close*, so that one place does for all that is told.
    pub(super) fn paper_buttons(&self) -> Vec<Placed> {
        let place = |control, rect, label: &str| Placed {
            control,
            rect,
            label: label.to_string(),
        };
        let close = self
            .sheet_button(self.sheet(310.0), Control::CloseNews)
            .rect;
        let (across, down) = (self.art(300.0), self.art(130.0));
        let article = Rect {
            x: close.x - across,
            y: close.y - down,
            w: close.w + 2 * across,
            h: close.h + 2 * down,
        };
        let mut placed = vec![
            place(Control::CloseNews, article, ""),
            place(
                Control::CloseNews,
                self.on_paper([655.0, 56.0, 66.0, 28.0]),
                "Exit",
            ),
        ];
        for (by, x) in [(-1, 36.0), (1, 717.0)] {
            if self.issue(by).is_some() {
                let rect = self.on_paper([x, 96.0, 22.0, 22.0]);
                placed.push(place(Control::Issue(by), rect, ""));
            }
        }
        if self.reads_again() {
            let foot = self.on_paper([290.0, 455.0, 195.0, 20.0]);
            placed.push(place(Control::News, foot, "All news"));
        }
        placed.extend(self.arrows(self.scrollbar(Roll::News), Control::NewsScroll));
        placed
    }

    pub(super) fn draw_paper(&self, frame: &mut Frame, state: &ChromeState) {
        let Some(card) = self.card() else { return };
        let sheet = self.paper_rect();
        let at = (sheet.x, sheet.y);
        if !self
            .skin
            .image(frame, &self.board, (PAPER, SHEET), at, None)
        {
            paint::fill(frame, sheet, SHEET_COLOUR);
            paint::edge(frame, sheet, PRINT);
            let rule = self.on_paper([60.0, 104.0, 655.0, 6.0]);
            paint::fill(frame, rule, PRINT);
        }
        let name = self.on_paper([170.0, 36.0, 435.0, 60.0]);
        self.centred(frame, Face::Masthead, NAME, name, PRINT);
        let date = self.on_paper([50.0, 60.0, 115.0, 24.0]);
        self.centred(frame, Face::Body, &card.date, date, PRINT);
        let line = self.skin.line(&self.board, Face::Headline);
        let head = self.on_paper([60.0, 118.0, 655.0, 1.0]);
        for (nth, words) in self.headline().iter().enumerate() {
            let row = Rect {
                y: head.y + nth as i64 * line,
                h: line,
                ..head
            };
            self.centred(frame, Face::Headline, words, row, PRINT);
        }
        let article = self.article();
        let line = self.skin.line(&self.board, article.face);
        let fit = (article.room.h / line).max(1) as usize;
        let lines = article.lines.iter().skip(self.desk.first).take(fit);
        for (nth, (words, ink)) in lines.enumerate() {
            let row = Rect {
                y: article.room.y + nth as i64 * line,
                h: line,
                ..article.room
            };
            self.centred(frame, article.face, words, row, *ink);
        }
        self.draw_bar(frame, Roll::News);
        for placed in self.paper_buttons() {
            let on = self.hover == Some(placed.control);
            match placed.control {
                Control::NewsScroll(_) => self.draw_control(frame, &placed, state),
                Control::Issue(by) => {
                    let picture = if by < 0 { LEFT } else { RIGHT };
                    let (x, y, h) = (placed.rect.x, placed.rect.y, placed.rect.h);
                    let size = self.skin.size(&self.board, PAPER, picture);
                    let (w, tall) = size.unwrap_or((h, h));
                    let at = (x + (placed.rect.w - w) / 2, y + (h - tall) / 2);
                    let there = self
                        .skin
                        .image(frame, &self.board, (PAPER, picture), at, None);
                    if !there {
                        let words = if by < 0 { "<" } else { ">" };
                        self.centred(frame, Face::Body, words, placed.rect, GILT);
                    }
                    if on {
                        paint::edge(frame, placed.rect, LIT);
                    }
                }
                _ if placed.label.is_empty() => {}
                _ => {
                    let ink = if on { LIT } else { GILT };
                    self.centred(frame, Face::Body, &placed.label, placed.rect, ink);
                }
            }
        }
    }
}
