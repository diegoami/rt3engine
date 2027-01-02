//! The window that tells of something new (#764): a locomotive, a kind of industry, or
//! industry that works in another way. It opens by itself, one after another, when nothing
//! else is open, and the clock waits for it. Each kind can be left to the corner instead
//! (*Options*, *Windows that open by themselves*).

use raster2d::Frame;

use super::*;
use crate::novelty::{About, Novelty, Painting};

/// How high a painting stands on the sheet, in pixels of the art, and how wide it is by that.
const HIGH: f64 = 128.0;
const BY_ENGINE: f64 = 3.0;
const BY_BUILDING: f64 = 2.3;

/// So many things are told at once, and for so long.
const MOST_TOLD: usize = 3;
const TOLD_MS: u64 = 25_000;

impl Chrome {
    /// Shows what is new, or says it in the corner where its window is not wanted.
    pub fn tell_new(&mut self, new: Vec<Novelty>, now_ms: u64) {
        let set = self.options();
        for one in new {
            let wanted = match one.about {
                About::Engine(_) => set.new_engines,
                About::Industry { .. } => set.new_industry,
                About::Recipes => set.new_recipes,
                About::Record(_) => set.records,
                // Its line is in the log already.
                About::Year(_) if !set.yearly_ledger || !self.has_ledger() => continue,
                About::Year(_) => true,
            };
            let of_the_bot = matches!(
                one.about,
                About::Engine(_) | About::Industry { .. } | About::Recipes
            );
            if wanted && of_the_bot && self.together && !set.new_together {
                // The bot buys the trains: nobody has to stop for it.
                self.told.push_back((one, now_ms));
                while self.told.len() > MOST_TOLD {
                    self.told.pop_front();
                }
                continue;
            }
            match wanted {
                true => self.novelties.push_back(one),
                false => self.announce_news(&one.line(), now_ms),
            }
        }
    }

    /// Takes down what was told in the corner for long enough.
    pub(super) fn forget_told(&mut self, now_ms: u64) {
        let over = |one: &(Novelty, u64)| now_ms >= one.1 + TOLD_MS;
        while self.told.front().is_some_and(over) {
            self.told.pop_front();
        }
    }

    /// Opens the window of one that is told.
    pub(super) fn see_new(&mut self, nth: usize) {
        if let Some((one, _)) = self.told.remove(nth) {
            self.novelties.push_front(one);
        }
    }

    /// What the corner tells of what is new, each with its place: under a message of the map, and
    /// over what happened.
    pub(super) fn told_lines(&self) -> Vec<(String, Rect)> {
        if self.bare() || self.briefing {
            return Vec::new();
        }
        let v = self.viewport;
        let pad = self.art(14.0);
        let h = self.skin.line(&self.board, Face::Body) + self.art(4.0);
        let note = self.corner_rect();
        let mut y = note.map_or(v.y + pad, |note| note.bottom() + pad / 2);
        let lines = self.told.iter().map(|(one, _)| {
            // A title of its own says enough of what stands in the window.
            let words = match &one.about {
                About::Engine(_) => format!("New locomotive: {}. See it", one.title),
                _ => format!("{}. See it", one.title.trim_end_matches('.')),
            };
            let words = self
                .skin
                .cut_short(&self.board, Face::Body, &words, v.w * 2 / 5);
            let line = Rect {
                x: v.x + pad,
                y,
                w: self.skin.width(&self.board, Face::Body, &words) + pad,
                h,
            };
            y += h;
            (words.into_owned(), line)
        });
        lines.collect()
    }

    pub(super) fn told_buttons(&self) -> Vec<Placed> {
        let lines = self.told_lines().into_iter().enumerate();
        let button = |(nth, (_, rect))| Placed {
            control: Control::SeeNew(nth),
            rect,
            label: String::new(),
        };
        lines.map(button).collect()
    }

    pub(super) fn draw_told(&self, frame: &mut Frame) {
        let pad = self.art(14.0);
        for (nth, (words, line)) in self.told_lines().into_iter().enumerate() {
            paint::shade(frame, line);
            let lit = self.hover == Some(Control::SeeNew(nth));
            let ink = if lit { paint::INK } else { paint::NOTE };
            let at = (line.x + pad / 2, line.y + self.art(2.0));
            let (face, end) = (Face::Body, line.right());
            self.skin
                .write(frame, &self.board, face, &words, at, ink, end);
            // It can be clicked, and says so as a link does.
            let under = Rect {
                x: line.x + pad / 2,
                y: line.bottom() - self.art(3.0).max(1),
                w: line.w - pad,
                h: 1,
            };
            paint::fill(frame, under, ink);
        }
    }

    /// What the open window is about.
    pub fn novelty(&self) -> Option<&Novelty> {
        self.novelty_rect().and(self.novelties.front())
    }

    /// The window, while there is something new and nothing else is open: what the player is
    /// at, and what the map says, come first.
    pub fn novelty_rect(&self) -> Option<Rect> {
        let new = self.novelties.front()?;
        let busy = self.briefing
            || self.news_sheet().is_some()
            || self.is_asked()
            || self.result_rect().is_some()
            || self.train_rect().is_some();
        if let About::Year(_) = new.about {
            return (!busy).then(|| self.book_rect());
        }
        (!busy).then(|| {
            // As tall as what it says, between a short one and what the window has room for.
            let page = self.sheet_page(self.sheet(0.0));
            let needs = self.novelty_height(new, page.w) - page.h;
            self.sheet((needs as f64 / self.art_scale() + 4.0).clamp(40.0, 480.0))
        })
    }

    /// How many pixels what is said of it takes on a page so wide.
    fn novelty_height(&self, new: &Novelty, wide: i64) -> i64 {
        let step = self.skin.line(&self.board, Face::Body);
        let mut high = step + self.art(6.0);
        if self.painting_of(new).is_some() {
            high += self.art(HIGH) + self.art(8.0);
        }
        for words in &new.words {
            let lines = self.skin.wrap(&self.board, Face::Body, words, wide);
            high += lines.len() as i64 * step;
            high += if new.figures.is_empty() { step / 3 } else { 0 };
        }
        high + new.figures.len() as i64 * step
    }

    /// How many pixels its page has left: less than none where a line lies under the buttons.
    pub fn novelty_spare(&self) -> Option<i64> {
        let page = self.sheet_page(self.novelty_rect()?);
        Some(page.h - self.novelty_height(self.novelties.front()?, page.w))
    }

    /// The bag of its painting, and how wide that is by its height.
    fn painting_of(&self, new: &Novelty) -> Option<(String, f64)> {
        match new.painting.as_ref()? {
            Painting::Engine(name) => Some((self.skin.engine_painting(name)?, BY_ENGINE)),
            Painting::Building(model) => Some((self.skin.building(model)?, BY_BUILDING)),
        }
    }

    /// Its buttons: what it leads to, and the way back.
    pub(super) fn novelty_buttons(&self) -> Vec<Placed> {
        let (Some(sheet), Some(new)) = (self.novelty_rect(), self.novelties.front()) else {
            return Vec::new();
        };
        if let About::Year(_) = new.about {
            return self.cover_buttons();
        }
        let mut all = Vec::new();
        match new.about {
            About::Engine(_) => {
                all.push((Control::NewLook, "Look at it"));
                if new.slower > 0 {
                    all.push((Control::NewTrains, "Your trains"));
                }
            }
            About::Industry { .. } => all.push((Control::NewLook, "Go there")),
            About::Record(_) => {
                all.push((Control::NewLook, "Look at it"));
                all.push((Control::NewName, "Name it"));
            }
            About::Recipes | About::Year(_) => {}
        }
        all.push((Control::LeaveNew, "Close"));
        let step = self.art(182.0);
        let first = -(all.len() as i64 - 1) * step / 2;
        let all = all.into_iter().enumerate();
        all.map(|(nth, (control, label))| {
            let mut placed = self.sheet_button(sheet, control);
            placed.rect.x += first + nth as i64 * step;
            placed.label = label.to_string();
            placed
        })
        .collect()
    }

    /// The player is done with the open window. What it was about.
    pub(super) fn leave_new(&mut self) -> Option<About> {
        self.novelties.pop_front().map(|one| one.about)
    }

    /// Lists the trains, the oldest first: those are what a new locomotive is for.
    pub(super) fn oldest_trains(&mut self) {
        self.roster.by_age();
    }

    pub(super) fn draw_novelty(&self, frame: &mut Frame, state: &ChromeState) {
        let (Some(sheet), Some(new)) = (self.novelty_rect(), self.novelties.front()) else {
            return;
        };
        if let About::Year(year) = new.about {
            return self.draw_cover(frame, year, state);
        }
        self.draw_frame(frame, sheet);
        let page = self.sheet_page(sheet);
        let step = self.skin.line(&self.board, Face::Body);
        let mut y = page.y;
        let row = |y: i64| Rect { y, h: step, ..page };
        // The one line that the original's window has too (`RT3.lng`, 699).
        let head = match new.about {
            About::Engine(_) => format!("A new locomotive: {}", new.title),
            _ => new.title.clone(),
        };
        self.centred(frame, Face::Body, &head, row(y), paint::NOTE);
        y += step + self.art(6.0);
        if let Some(bottom) = self.draw_new_painting(frame, new, page, y) {
            y = bottom + self.art(8.0);
        }
        for words in &new.words {
            for line in self.skin.wrap(&self.board, Face::Body, words, page.w) {
                self.centred(frame, Face::Body, &line, row(y), paint::INK);
                y += step;
            }
            if new.figures.is_empty() {
                y += step / 3;
            }
        }
        // The figures at the right of two columns, the player's own under its name.
        let alone = new.figures.iter().all(|[_, _, own]| own.is_empty());
        let this_ends = if alone { page.w } else { page.w * 7 / 10 };
        for (nth, [what, this, own]) in new.figures.iter().enumerate() {
            let ink = if nth == 0 { paint::MUTED } else { paint::INK };
            let r = row(y);
            self.cell(frame, r, (0, 1), what, (paint::MUTED, false));
            let of = |end: i64| Rect { w: end, ..r };
            self.cell(frame, of(this_ends), (0, 1), this, (ink, true));
            let room = page.w * 3 / 10 - self.art(14.0);
            let own = self.skin.cut_short(&self.board, Face::Body, own, room);
            self.cell(frame, of(page.w), (0, 1), &own, (ink, true));
            y += step;
        }
        for placed in self.novelty_buttons() {
            let look = self.look(placed.control, state);
            self.button(frame, &placed, look);
        }
    }

    /// The painting in the middle, from `y` on; where it ends, or `None` without one.
    fn draw_new_painting(
        &self,
        frame: &mut Frame,
        new: &Novelty,
        page: Rect,
        y: i64,
    ) -> Option<i64> {
        let (bag, ratio) = self.painting_of(new)?;
        let h = self.art(HIGH);
        let w = (h as f64 * ratio).round() as i64;
        let place = Rect {
            x: page.x + (page.w - w) / 2,
            y,
            w,
            h,
        };
        let shown = self
            .skin
            .middle_of(frame, (&bag, 0), [place.x, place.y, w, h], ratio);
        if !shown {
            return None;
        }
        paint::edge(frame, place, paint::WOOD_EDGE);
        Some(place.bottom())
    }
}
