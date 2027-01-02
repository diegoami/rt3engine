//! The log over the world (#692): the latest events as lines in its upper left corner, as the
//! original has them, which fade; and all of them in a panel at its right.

use std::cell::RefCell;
use std::collections::VecDeque;

use raster2d::Frame;

use super::*;
use crate::log::{Event, Log, Topic};
use crate::options::Lines;

/// How many of the latest stand in the corner, for how long, and how long they fade.
const LATEST: usize = 7;
const LASTS_MS: u64 = 8_000;
const FADES_MS: u64 = 1_600;
/// In how many steps they fade.
const STEPS: u64 = 16;
/// The most lines that an event has in the panel for what it is, and for why.
const MOST_LINES: usize = 3;
/// The width of the panel in art pixels.
const WIDE: f64 = 660.0;

/// The state of the log in the window.
#[derive(Debug, Clone)]
pub(super) struct Book {
    log: Rc<RefCell<Log>>,
    open: bool,
    hidden: Vec<Topic>,
    /// How many of the events that are not hidden were scrolled past, from the newest.
    pub(super) first: usize,
    /// How many events there were when it was looked at last.
    seen: Option<usize>,
    /// The latest, by their places, and when each came.
    latest: VecDeque<(usize, u64)>,
    now: u64,
}

impl Default for Book {
    fn default() -> Book {
        Book {
            log: Rc::default(),
            open: false,
            // There are thousands.
            hidden: vec![Topic::Arrivals],
            first: 0,
            seen: None,
            latest: VecDeque::new(),
            now: 0,
        }
    }
}

/// Everything of it that changes what is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct BookShown {
    open: bool,
    hidden: Vec<Topic>,
    first: usize,
    changes: u64,
    latest: Vec<(usize, u64)>,
}

/// An event in the panel: its place in the log, its lines, and where it stands.
struct Row {
    index: usize,
    when: String,
    lines: Vec<(String, Rgb)>,
    rect: Rect,
    /// Whether a click leads somewhere.
    leads: bool,
}

impl Chrome {
    /// Tells the chrome what happened so far.
    pub fn set_log(&mut self, log: Rc<RefCell<Log>>, now_ms: u64) {
        self.set_log_up_to(log, usize::MAX, now_ms);
    }

    /// The same, but what came of the orders after the first so many waits for its turn in the
    /// corner: one who watches has not been shown it yet.
    pub fn set_log_up_to(&mut self, log: Rc<RefCell<Log>>, orders: usize, now_ms: u64) {
        let lines = self.options().lines;
        let book = &mut self.book;
        if !Rc::ptr_eq(&book.log, &log) {
            (book.seen, book.first) = (None, 0);
            book.log = log;
        }
        book.now = now_ms;
        let log = book.log.borrow();
        let all = log.events().len();
        let seen = book.seen.unwrap_or(all);
        let fresh = log.events().iter().skip(seen);
        let turn = fresh.take_while(|event| event.after() <= orders).count();
        let to = all.min(seen + turn);
        book.seen = Some(to);
        if all < seen {
            // One was taken back, or the game was opened again.
            book.latest.retain(|(index, _)| *index < all);
        }
        for (index, event) in log.events()[..to].iter().enumerate().skip(seen) {
            if book.open && book.first > 0 && !book.hidden.contains(&event.topic) {
                // Whoever reads what is over keeps their place.
                book.first += 1;
            }
            let told = match lines {
                Lines::All => true,
                Lines::WithoutArrivals => event.topic != Topic::Arrivals,
                Lines::None => false,
            };
            if told && !event.quiet {
                if event.breakdown() {
                    // A large railway has many: the corner has the last, the log all.
                    let other =
                        |index: usize| log.events().get(index).is_none_or(|one| !one.breakdown());
                    book.latest.retain(|(index, _)| other(*index));
                }
                book.latest.push_back((index, now_ms));
            }
            if book.latest.len() > LATEST {
                // The arrivals give way first: at a high speed they come one on another.
                let topic = |index: usize| log.events().get(index).map(|event| event.topic);
                let arrival = |(index, _): &(usize, u64)| topic(*index) == Some(Topic::Arrivals);
                let place = book.latest.iter().position(arrival).unwrap_or(0);
                book.latest.remove(place);
            }
        }
        book.latest
            .retain(|(_, came)| now_ms < came.saturating_add(LASTS_MS));
    }

    pub(super) fn log_shown(&self) -> BookShown {
        let book = &self.book;
        let latest = book.latest.iter();
        BookShown {
            open: book.open,
            hidden: book.hidden.clone(),
            first: book.first,
            changes: book.log.borrow().changes,
            latest: latest.map(|(at, came)| (*at, self.fades(*came))).collect(),
        }
    }

    /// How much of a line of the corner is still there, of [`STEPS`].
    fn fades(&self, came: u64) -> u64 {
        let left = (came + LASTS_MS).saturating_sub(self.book.now);
        (left * STEPS / FADES_MS).min(STEPS)
    }

    pub fn log_open(&self) -> bool {
        self.book.open
    }

    pub(super) fn turn_log(&mut self) {
        self.open_log(!self.book.open);
    }

    pub(super) fn open_log(&mut self, open: bool) {
        self.book.open = open;
        self.book.first = 0;
        // A tall list has the same place.
        self.expanded &= !self.book.open;
    }

    pub(super) fn turn_topic(&mut self, topic: Topic) {
        let hidden = &mut self.book.hidden;
        match hidden.iter().position(|one| *one == topic) {
            Some(place) => {
                hidden.remove(place);
            }
            None => hidden.push(topic),
        }
        self.book.first = 0;
    }

    pub(super) fn shows_topic(&self, topic: Topic) -> bool {
        !self.book.hidden.contains(&topic)
    }

    pub(super) fn scroll_log(&mut self, by: i32) {
        let events = self.book.log.borrow();
        let shown = events.events().iter();
        let all = shown.filter(|one| self.shows_topic(one.topic)).count();
        drop(events);
        let first = self.book.first.saturating_add_signed(by as isize);
        self.book.first = first.min(all.saturating_sub(1));
    }

    /// Where a row of the log leads.
    pub(super) fn log_place(&self, index: usize) -> Option<(Option<WorldPoint>, Option<usize>)> {
        let log = self.book.log.borrow();
        let event = log.events().get(index)?;
        Some((event.at, event.card()))
    }

    /// The panel, while it is open: the right part of the world, over the pane.
    pub fn log_rect(&self) -> Option<Rect> {
        // The train window has the middle of the view for itself.
        if !self.book.open || self.tall() || self.train_rect().is_some() {
            return None;
        }
        let v = self.viewport;
        let pad = self.art(12.0);
        let w = self.art(WIDE).min(v.w * 2 / 5);
        let bottom = match self.folds() || self.bare() {
            true => v.bottom(),
            false => self.pane().y - self.art(56.0),
        };
        Some(Rect {
            x: v.right() - pad - w,
            y: v.y + pad,
            w,
            h: bottom - pad - (v.y + pad),
        })
    }

    /// The panel's buttons: the kinds, the way out, and the arrows where there is more.
    pub(super) fn log_buttons(&self) -> Vec<Placed> {
        let Some(panel) = self.log_rect() else {
            return Vec::new();
        };
        let (pad, gap) = (self.art(14.0), self.art(6.0));
        let line = self.skin.line(&self.board, Face::Body);
        let h = line + self.art(10.0);
        let wide = |label: &str| self.brass_width(label, h);
        let mut placed = vec![Placed {
            control: Control::Log,
            rect: Rect {
                x: panel.right() - pad - wide("Close"),
                y: panel.y + pad / 2,
                w: wide("Close"),
                h,
            },
            label: "Close".to_string(),
        }];
        let (mut x, mut y) = (panel.x + pad, panel.y + pad / 2 + h + 2 * gap);
        for topic in Topic::ALL {
            let w = wide(topic.name());
            if x + w > panel.right() - pad {
                (x, y) = (panel.x + pad, y + h + gap);
            }
            placed.push(Placed {
                control: Control::LogTopic(topic),
                rect: Rect { x, y, w, h },
                label: topic.name().to_string(),
            });
            x += w + gap;
        }
        let rows = self.log_rows(panel, y + h + gap);
        let bar = self.log_bar(panel, y + h + gap);
        placed.extend(self.arrows(bar, Control::LogScroll));
        placed.extend(rows.into_iter().filter(|row| row.leads).map(|row| Placed {
            control: Control::LogRow(row.index),
            rect: row.rect,
            label: String::new(),
        }));
        placed
    }

    /// The lines of an event, as wide as there is room.
    fn lines_of(&self, log: &Log, event: &Event, room: i64) -> Vec<(String, Rgb)> {
        let mut lines = Vec::new();
        let whose = log.whose(event).unwrap_or_default().to_string();
        let all = [
            (&event.words, paint::INK),
            (&event.why, paint::MUTED),
            (&whose, paint::PAID),
        ];
        for (words, ink) in all.into_iter().filter(|(words, _)| !words.is_empty()) {
            let mut broken = self.skin.wrap(&self.board, Face::Body, words, room);
            if broken.len() > MOST_LINES {
                broken.truncate(MOST_LINES);
                if let Some(last) = broken.last_mut() {
                    let more = format!("{last} ...");
                    *last = (self.skin)
                        .cut_short(&self.board, Face::Body, &more, room)
                        .into_owned();
                }
            }
            lines.extend(broken.into_iter().map(|line| (line, ink)));
        }
        lines
    }

    /// The panel's bar, for rows from `top` down. They are not all of one height: how many
    /// show is counted from the oldest on.
    pub(super) fn log_bar(&self, panel: Rect, top: i64) -> Option<Bar> {
        let (pad, step) = (self.art(14.0), self.skin.line(&self.board, Face::Body));
        let room = self.words_room(panel);
        let place = Rect {
            x: panel.right() - self.art(48.0),
            y: top,
            w: self.art(43.0),
            h: panel.bottom() - pad / 2 - top,
        };
        let log = self.book.log.borrow();
        let events = log.events().iter();
        let events: Vec<&Event> = events.filter(|one| self.shows_topic(one.topic)).collect();
        let (mut high, mut shown) = (0, 0);
        for event in &events {
            high += self.lines_of(&log, event, room).len().max(1) as i64 * step;
            if high > place.h {
                break;
            }
            high += self.art(10.0);
            shown += 1;
        }
        let shown = shown.max(1);
        let first = self.book.first.min(events.len().saturating_sub(shown));
        self.bar_of(Roll::Log, place, [first, shown, events.len()])
    }

    /// How wide the words of the panel are, beside their dates and the bar.
    fn words_room(&self, panel: Rect) -> i64 {
        let dates = self.skin.width(&self.board, Face::Body, "Mar 0000 ") + self.art(8.0);
        panel.w - 2 * self.art(14.0) - dates - self.art(40.0)
    }

    /// The events that show, the newest first, from `top` down.
    fn log_rows(&self, panel: Rect, top: i64) -> Vec<Row> {
        let (pad, step) = (self.art(14.0), self.skin.line(&self.board, Face::Body));
        let gap = self.art(10.0);
        let dates = self.skin.width(&self.board, Face::Body, "Mar 0000 ") + self.art(8.0);
        let room = panel.w - 2 * pad - dates - self.art(40.0);
        let bottom = panel.bottom() - pad / 2;
        let log = self.book.log.borrow();
        let events = log.events().iter().enumerate().rev();
        let events = events.filter(|(_, one)| self.shows_topic(one.topic));
        let (mut rows, mut y) = (Vec::new(), top);
        for (index, event) in events.skip(self.book.first) {
            let lines = self.lines_of(&log, event, room);
            let h = lines.len().max(1) as i64 * step;
            if y + h > bottom {
                break;
            }
            rows.push(Row {
                index,
                when: event.when(),
                lines,
                rect: Rect {
                    x: panel.x + pad / 2,
                    y,
                    w: panel.w - pad / 2 - self.art(52.0),
                    h,
                },
                leads: event.at.is_some() || event.card().is_some(),
            });
            y += h + gap;
        }
        rows
    }

    /// What the panel says, row by row, for a test and for what is said of a picture.
    pub fn log_words(&self) -> Vec<String> {
        let Some((panel, top)) = self.log_rect().zip(self.log_top()) else {
            return Vec::new();
        };
        let words = |row: Row| {
            let lines = row.lines.into_iter().map(|(line, _)| line);
            format!("{} {}", row.when, lines.collect::<Vec<_>>().join(" "))
        };
        self.log_rows(panel, top).into_iter().map(words).collect()
    }

    /// Where the rows of the panel begin.
    pub(super) fn log_top(&self) -> Option<i64> {
        let buttons = self.log_buttons().into_iter();
        let topics = buttons.filter(|one| matches!(one.control, Control::LogTopic(_)));
        let last = topics.map(|one| one.rect.bottom()).max()?;
        Some(last + self.art(6.0))
    }

    /// The lines in the corner, the newest last.
    pub fn latest(&self) -> Vec<String> {
        let log = self.book.log.borrow();
        let all = self.book.latest.iter();
        let words = |(index, _): &(usize, u64)| Some(log.events().get(*index)?.words.clone());
        all.filter_map(words).collect()
    }

    /// The latest events under a message where there is one: when each came, its words, their
    /// ink, and where they stand.
    fn latest_lines(&self) -> Vec<(u64, String, Rgb, Rect)> {
        let v = self.viewport;
        let pad = self.art(14.0);
        let h = self.skin.line(&self.board, Face::Body) + self.art(4.0);
        let log = self.book.log.borrow();
        let note = self.corner_rect();
        let mut y = note.map_or(v.y + pad, |note| note.bottom() + pad / 2);
        let told = self.told_lines();
        y = told.last().map_or(y, |(_, line)| line.bottom());
        // Beside the open log there is less room.
        let end = self.log_rect().map_or(v.right(), |panel| panel.x);
        let room = (v.w * 3 / 5).min(end - v.x - 2 * pad);
        let mut lines = Vec::new();
        for (index, came) in &self.book.latest {
            let Some(event) = log.events().get(*index).filter(|one| !one.words.is_empty()) else {
                continue;
            };
            // That stands over it already, to be clicked.
            if !told.is_empty() && event.words.starts_with("New locomotive") {
                continue;
            }
            let words = self.cut(&event.words, room);
            let line = Rect {
                x: v.x + pad,
                y,
                w: self.skin.width(&self.board, Face::Body, &words) + pad,
                h,
            };
            let ink = match event.topic {
                Topic::Arrivals => paint::PAID,
                Topic::Building | Topic::Trains => paint::INK,
                Topic::Money | Topic::News => paint::NOTE,
            };
            lines.push((*came, words, ink, line));
            y += h;
        }
        lines
    }

    /// Where the message and the latest events stand.
    pub fn corner_rects(&self) -> Vec<Rect> {
        let lines = self.latest_lines().into_iter();
        let lines = lines.map(|(.., line)| line);
        let told = self.told_lines().into_iter().map(|(_, line)| line);
        (self.corner_rect().into_iter().chain(told))
            .chain(lines)
            .collect()
    }

    pub(super) fn draw_latest(&self, frame: &mut Frame) {
        self.draw_told(frame);
        let pad = self.art(14.0);
        for (came, words, ink, line) in self.latest_lines() {
            let share = self.fades(came) as u32;
            paint::faded(frame, line, share, STEPS as u32, |frame| {
                paint::shade(frame, line);
                let at = (line.x + pad / 2, line.y + self.art(2.0));
                let face = Face::Body;
                self.skin
                    .write(frame, &self.board, face, &words, at, ink, line.right());
            });
        }
    }

    pub(super) fn draw_log(&self, frame: &mut Frame, state: &ChromeState) {
        let Some((panel, top)) = self.log_rect().zip(self.log_top()) else {
            return;
        };
        paint::fill(frame, panel, paint::FELT);
        paint::edge(frame, panel, paint::BRASS);
        let pad = self.art(14.0);
        let title = Rect {
            x: panel.x + pad,
            y: panel.y + pad / 2,
            h: self.skin.line(&self.board, Face::Large),
            ..panel
        };
        let at = (title.x, title.y);
        let face = Face::Large;
        let end = panel.right();
        self.skin.write(
            frame,
            &self.board,
            face,
            "What happened",
            at,
            paint::NOTE,
            end,
        );
        let step = self.skin.line(&self.board, Face::Body);
        let dates = self.skin.width(&self.board, Face::Body, "Mar 0000 ") + self.art(8.0);
        let rows = self.log_rows(panel, top);
        if rows.is_empty() {
            let row = Rect {
                y: top,
                h: step,
                ..panel
            };
            self.centred(frame, Face::Body, "Nothing yet.", row, paint::INK);
        }
        for row in rows {
            let r = row.rect;
            if row.leads && self.hover == Some(Control::LogRow(row.index)) {
                paint::fill(frame, r, paint::FELT_EDGE);
            }
            let mut write = |words: &str, x: i64, y: i64, ink| {
                let end = r.right();
                self.skin
                    .write(frame, &self.board, Face::Body, words, (x, y), ink, end);
            };
            write(&row.when, r.x + pad / 2, r.y, paint::MUTED);
            for (place, (words, ink)) in row.lines.iter().enumerate() {
                let y = r.y + place as i64 * step;
                write(words, r.x + pad / 2 + dates, y, *ink);
            }
        }
        self.draw_bar(frame, Roll::Log);
        for placed in self.log_buttons() {
            if !matches!(placed.control, Control::LogRow(_)) {
                self.draw_control(frame, &placed, state);
                // A kind that is hidden is dark, and one that shows is not.
                if let Control::LogTopic(topic) = placed.control {
                    if !self.shows_topic(topic) {
                        paint::darken(frame, placed.rect);
                    }
                }
            }
        }
    }
}
