//! The window in which the player says how their company is founded (#764): how much of their
//! own money goes into it and how much of the investors', its name and its emblem, as in the
//! original's. It opens from the briefing and from the company's page for as long as the game
//! allows it. While it is open the keys write the name.

use raster2d::Frame;
use rt3_kit::companies::Range;

use super::lists::{EMBLEMS, KINDS};
use super::paint::{self, CHOSEN_EDGE, INK, MUTED, NOTE, REFUSED, WOOD_EDGE};
use super::*;
use crate::railway::Draft;

/// How many emblems stand beside each other.
const ACROSS: i64 = 12;
/// A slider has so many places beside its first.
const PLACES: u8 = 20;
const GROOVE: Rgb = [14, 44, 28];

/// Where the parts stand on the sheet.
struct Parts {
    name: Rect,
    emblems: Rect,
    own: Rect,
    outside: Rect,
    words: Rect,
}

/// The sum of a range at a place of its slider.
fn sum_at(range: Range, place: u8) -> i64 {
    let steps = (range.most - range.least) / range.step.max(1);
    let at = (steps as f64 * f64::from(place) / f64::from(PLACES)).round() as i64;
    range.least + at * range.step
}

/// The sum of a range that is nearest to one.
fn nearest(range: Range, sum: i64) -> i64 {
    let steps = (sum - range.least + range.step / 2).max(0) / range.step.max(1);
    (range.least + steps * range.step).min(range.most)
}

impl Chrome {
    /// What the player has chosen so far, while the window is open.
    pub fn wants_founding(&self) -> Option<&Draft> {
        self.founding.as_ref()
    }

    pub(super) fn open_founding(&mut self, draft: Option<Draft>) {
        self.briefs = self.briefing;
        self.founding = draft;
    }

    /// Leaves it: back to the briefing where that led here.
    pub(super) fn leave_founding(&mut self) {
        self.founding = None;
        if self.briefs {
            self.open_briefing();
        }
    }

    pub fn founding_rect(&self) -> Option<Rect> {
        self.founding.as_ref().map(|_| self.sheet(350.0))
    }

    fn founding_parts(&self, sheet: Rect) -> Parts {
        let page = self.sheet_page(sheet);
        let line = self.skin.line(&self.board, Face::Body);
        let gap = self.art(10.0);
        let name = Rect {
            y: page.y + line + gap / 2,
            h: line + self.art(10.0),
            ..page
        };
        let side = page.w / ACROSS;
        let emblems = Rect {
            y: name.bottom() + gap,
            h: side * ((i64::from(KINDS) + ACROSS - 1) / ACROSS),
            ..page
        };
        let slider = line + self.art(26.0);
        let own = Rect {
            y: emblems.bottom() + gap,
            h: slider,
            ..page
        };
        let outside = Rect {
            y: own.bottom() + gap / 2,
            ..own
        };
        let words = outside.bottom() + gap / 2;
        Parts {
            name,
            emblems,
            own,
            outside,
            words: Rect {
                y: words,
                h: page.bottom() + self.art(8.0) - words,
                ..page
            },
        }
    }

    /// How many pixels the words under the sliders leave free.
    pub fn founding_spare(&self) -> Option<i64> {
        let room = self.founding_parts(self.founding_rect()?).words;
        let words = &self.railway.founding.as_ref()?.words;
        let lines = self.skin.wrap(&self.board, Face::Body, words, room.w).len();
        Some(room.h - lines as i64 * self.skin.line(&self.board, Face::Body))
    }

    /// The groove of a slider, under what it is of.
    fn groove(&self, r: Rect) -> Rect {
        let h = self.art(18.0).max(7);
        Rect {
            y: r.bottom() - h,
            h,
            ..r
        }
    }

    pub(super) fn founding_buttons(&self) -> Vec<Placed> {
        let Some(sheet) = self.founding_rect() else {
            return Vec::new();
        };
        let place = |control, rect, label: &str| Placed {
            control,
            rect,
            label: label.to_string(),
        };
        let parts = self.founding_parts(sheet);
        let mut all = Vec::new();
        for (control, by) in [(Control::FoundNow, -105.0), (Control::LeaveFounding, 105.0)] {
            all.push(self.beside(self.sheet_button(sheet, control), by));
        }
        let another = self.brass_width("Another", parts.name.h) + self.art(8.0);
        let name = Rect {
            x: parts.name.right() - another,
            w: another,
            ..parts.name
        };
        all.push(place(Control::OtherName, name, "Another"));
        let side = parts.emblems.w / ACROSS;
        for nth in 0..KINDS as u8 {
            let at = i64::from(nth);
            let rect = Rect {
                x: parts.emblems.x + at % ACROSS * side,
                y: parts.emblems.y + at / ACROSS * side,
                w: side,
                h: side,
            };
            all.push(place(Control::Emblem(nth), rect, ""));
        }
        type Slider = (fn(u8) -> Control, Rect);
        let sliders: [Slider; 2] = [
            (Control::OwnMoney, parts.own),
            (Control::OutsideMoney, parts.outside),
        ];
        for (control, r) in sliders {
            let groove = self.groove(r);
            let count = i64::from(PLACES) + 1;
            for nth in 0..=PLACES {
                let from = groove.w * i64::from(nth) / count;
                let to = groove.w * (i64::from(nth) + 1) / count;
                let rect = Rect {
                    x: groove.x + from,
                    w: to - from,
                    ..groove
                };
                all.push(place(control(nth), rect, ""));
            }
        }
        all
    }

    /// A click on a slider. What the investors offer hangs on what the founder puts in: who
    /// had all of it has all of it still.
    pub(super) fn slide_founding(&mut self, own: bool, place: u8) {
        let ranges = self.railway.founding.as_ref();
        let ranges = ranges.map(|view| (view.own, view.outside, view.reputation));
        let Some((mine, theirs, known)) = ranges else {
            return;
        };
        let Some(draft) = &mut self.founding else {
            return;
        };
        if own {
            let all = draft.outside == theirs.most;
            draft.own = sum_at(mine, place);
            let offered = Range::outside_for(draft.own, known);
            draft.outside = match all {
                true => offered.most,
                false => nearest(offered, draft.outside),
            };
        } else {
            draft.outside = sum_at(theirs, place);
        }
    }

    pub(super) fn draw_founding(&self, frame: &mut Frame, state: &ChromeState) {
        let (Some(sheet), Some(draft), Some(view)) =
            (self.founding_rect(), &self.founding, &self.railway.founding)
        else {
            return;
        };
        self.draw_frame(frame, sheet);
        let page = self.sheet_page(sheet);
        let parts = self.founding_parts(sheet);
        let line = self.skin.line(&self.board, Face::Body);
        let title = Rect { h: line, ..page };
        self.centred(frame, Face::Body, "Found your company", title, NOTE);
        let buttons = self.founding_buttons();
        for placed in &buttons {
            match placed.control {
                Control::Emblem(nth) => {
                    let (r, on) = (placed.rect, draft.emblem == nth);
                    if on || self.hover == Some(placed.control) {
                        paint::wash(frame, r, CHOSEN_EDGE, if on { 90 } else { 40 });
                    }
                    let pad = self.art(3.0);
                    let at = (r.x + pad, r.y + pad);
                    let size = Some((r.w - 2 * pad, r.h - 2 * pad));
                    let picture = (EMBLEMS, usize::from(nth));
                    if !self.skin.image(frame, &self.board, picture, at, size) {
                        let words = (nth + 1).to_string();
                        self.centred(frame, Face::Small, &words, r, INK);
                    }
                    if on {
                        paint::edge(frame, r, CHOSEN_EDGE);
                    }
                }
                Control::OwnMoney(_) | Control::OutsideMoney(_) => {}
                // Nothing is founded with what cannot be.
                Control::FoundNow if !view.stands => {}
                _ => self.draw_control(frame, placed, state),
            }
        }
        let another = buttons.iter().find(|one| one.control == Control::OtherName);
        let field = Rect {
            w: another.map_or(parts.name.w, |one| one.rect.x - parts.name.x) - self.art(8.0),
            ..parts.name
        };
        paint::fill(frame, field, GROOVE);
        paint::edge(frame, field, WOOD_EDGE);
        // The keys write here.
        let words = format!("{}_", draft.name);
        let at = (field.x + self.art(8.0), field.y + (field.h - line) / 2);
        let face = Face::Body;
        self.skin
            .write(frame, &self.board, face, &words, at, INK, field.right());
        for (what, sum, range, r) in [
            ("Your own money", draft.own, view.own, parts.own),
            (
                "The investors' money",
                draft.outside,
                view.outside,
                parts.outside,
            ),
        ] {
            let (ends, sum_of) = (r.right(), crate::host::money(sum as f64));
            let at = (r.x, r.y);
            self.skin
                .write(frame, &self.board, face, what, at, INK, ends);
            let x = ends - self.skin.width(&self.board, face, &sum_of);
            self.skin
                .write(frame, &self.board, face, &sum_of, (x, r.y), NOTE, ends + 1);
            let groove = self.groove(r);
            paint::fill(frame, groove, GROOVE);
            paint::edge(frame, groove, WOOD_EDGE);
            let part = (sum - range.least) as f64 / (range.most - range.least).max(1) as f64;
            let wide = groove.w / (i64::from(PLACES) + 1);
            let plate = Rect {
                x: groove.x + ((groove.w - wide) as f64 * part.clamp(0.0, 1.0)).round() as i64,
                w: wide,
                ..groove
            };
            paint::fill(frame, plate, paint::BRASS);
            paint::edge(frame, plate, CHOSEN_EDGE);
        }
        let ink = if view.stands { MUTED } else { REFUSED };
        let lines = self
            .skin
            .wrap(&self.board, face, &view.words, parts.words.w);
        for (nth, words) in lines.iter().enumerate() {
            let row = Rect {
                y: parts.words.y + nth as i64 * line,
                h: line,
                ..parts.words
            };
            self.centred(frame, face, words, row, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slider_has_the_sums_that_are_offered_and_no_others() {
        for own in [Range::own(100_000), Range::own(1_500_000)] {
            for place in 0..=PLACES {
                let sum = sum_at(own, place);
                assert!(own.has(sum), "{sum} of {own:?}");
                let outside = Range::outside(sum);
                assert!(outside.has(sum_at(outside, place)));
                assert!(outside.has(nearest(outside, 433_210)));
            }
            assert_eq!(sum_at(own, 0), own.least);
            assert_eq!(sum_at(own, PLACES), own.most);
        }
    }
}
