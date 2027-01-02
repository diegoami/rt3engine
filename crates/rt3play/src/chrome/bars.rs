//! The scrollbar of every list and sheet, as the original has it: a dark shaft in a frame of
//! wood with an arrow at either end, and in it a plate of brass that says by its length how
//! much shows and by its place where. The plate can be dragged, a click beside it goes a page
//! on, and at an end the arrow there is not to be had. Where all fits there is no bar.
//! Declared: the original's plate has one length, whatever the list's.

use raster2d::{Frame, Rgb};

use super::news::Sheet;
use super::paint::{self, BRASS, GLASS, WOOD, WOOD_EDGE};
use super::{Chrome, Control, List, Placed, Rect};
use crate::skin::{Board, Skin};

const GAME: &str = "GameWindow.imb";

/// The original's art of a bar: its shaft, how wide that is, the arrows up and down with the
/// pressed one after each, and the plate.
struct Art {
    shaft: usize,
    wide: f64,
    up: usize,
    plate: usize,
    /// How deep an arrow is, and how wide.
    arrow: (f64, f64),
}

/// The one beside a list, and the smaller one of the sheets.
const LARGE: Art = Art {
    shaft: 67,
    wide: 57.0,
    up: 50,
    plate: 54,
    arrow: (34.0, 28.0),
};
const SMALL: Art = Art {
    shaft: 122,
    wide: 43.0,
    up: 110,
    plate: 114,
    arrow: (24.0, 20.0),
};

fn art_of(roll: Roll) -> &'static Art {
    match roll {
        Roll::Rows => &LARGE,
        _ => &SMALL,
    }
}

/// The part of a bar's place that its brass takes: the shaft inside the wood.
fn within(r: Rect, art: &Art, board: &Board) -> Rect {
    let w = ((art.arrow.1 * board.scale()).round() as i64)
        .max(8)
        .min(r.w);
    Rect {
        x: r.x + (r.w - w) / 2,
        w,
        ..r
    }
}

/// What a bar scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Roll {
    /// The list in the pane.
    Rows,
    /// The table of cargo over the pane.
    Table,
    /// The ledger, or what a train is to take.
    Cargo,
    Bank,
    News,
    Log,
    /// The lines of what the bot proposes.
    Plan,
    /// The games of the start screen, which has no chrome.
    Games,
}

/// The lowest first: one that lies over another is drawn, and answers, before it.
const ROLLS: [Roll; 7] = [
    Roll::Plan,
    Roll::News,
    Roll::Cargo,
    Roll::Bank,
    Roll::Log,
    Roll::Table,
    Roll::Rows,
];

/// A bar: where it stands with its arrows, the first row that shows, and how many show of how
/// many there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub roll: Roll,
    pub place: Rect,
    pub first: usize,
    pub shown: usize,
    pub all: usize,
    /// How deep each arrow is, and the least the plate can be, so that it can be hit.
    arrow: i64,
}

impl Bar {
    /// A bar for a list of which so many of all rows show from the first on; none where all
    /// fit.
    pub fn new(
        roll: Roll,
        board: &Board,
        place: Rect,
        [first, shown, all]: [usize; 3],
    ) -> Option<Bar> {
        let deep = (art_of(roll).arrow.0 * board.scale()).round() as i64;
        let arrow = deep.max(13).min(place.h / 3);
        (shown < all).then_some(Bar {
            roll,
            place,
            first,
            shown,
            all,
            arrow,
        })
    }

    /// Whether one of its arrows leads somewhere.
    pub fn leads(&self, down: bool) -> bool {
        match down {
            true => self.first < self.last(),
            false => self.first > 0,
        }
    }

    /// Where a press on its track leads: to the first row a page towards the pointer, or
    /// nowhere yet, with how far under the plate's top it was taken.
    pub fn press(&self, y: f64) -> Result<usize, f64> {
        let plate = self.plate();
        let page = (self.shown - 1).max(1);
        if y < plate.y as f64 {
            Ok(self.first.saturating_sub(page))
        } else if y >= plate.bottom() as f64 {
            Ok((self.first + page).min(self.last()))
        } else {
            Err(y - plate.y as f64)
        }
    }

    /// Draws it under its arrows that lead somewhere: the shaft, the plate, and dim the arrow
    /// at an end. `held` while the pointer has the plate.
    pub fn draw(&self, frame: &mut Frame, skin: &Skin, board: &Board, held: bool) {
        let art = art_of(self.roll);
        let place = self.place;
        let size = skin.size(board, GAME, art.shaft);
        match size.filter(|(w, h)| *w > 0 && *h > 0) {
            Some((_, deep)) => {
                // Piece after piece, as deep as it was painted.
                let mut y = place.y;
                while y < place.bottom() {
                    let h = deep.min(place.bottom() - y);
                    let size = Some((place.w, h));
                    skin.image(frame, board, (GAME, art.shaft), (place.x, y), size);
                    y += h;
                }
            }
            None => {
                paint::fill(frame, place, WOOD);
                let inner = Rect {
                    x: place.x + place.w / 5,
                    w: place.w * 3 / 5,
                    ..place
                };
                paint::fill(frame, inner, GLASS);
            }
        }
        paint::edge(frame, place, WOOD_EDGE);
        for down in [false, true].into_iter().filter(|down| !self.leads(*down)) {
            self.draw_arrow(frame, skin, board, down, false);
            paint::wash(frame, within(self.arrow(down), art, board), GLASS, 150);
        }
        let plate = within(self.plate(), art, board);
        let size = Some((plate.w, plate.h));
        if !skin.image(frame, board, (GAME, art.plate), (plate.x, plate.y), size) {
            paint::fill(frame, plate, BRASS);
            paint::edge(frame, plate, WOOD_EDGE);
        }
        if held {
            const LIT: Rgb = [255, 250, 220];
            paint::wash(frame, plate, LIT, 60);
        }
    }

    pub fn draw_arrow(
        &self,
        frame: &mut Frame,
        skin: &Skin,
        board: &Board,
        down: bool,
        pressed: bool,
    ) {
        let art = art_of(self.roll);
        let at = within(self.arrow(down), art, board);
        let nth = art.up + 2 * usize::from(down) + usize::from(pressed);
        if !skin.image(frame, board, (GAME, nth), (at.x, at.y), Some((at.w, at.h))) {
            paint::fill(frame, at, BRASS);
            paint::edge(frame, at, WOOD_EDGE);
            let half = at.w / 4;
            for step in 0..half {
                let wide = 2 * if down { half - 1 - step } else { step } + 1;
                let y = at.y + (at.h - half) / 2 + step;
                let x = at.x + (at.w - wide) / 2;
                crate::text::rect(frame, x, y, wide, 1, paint::DARK);
            }
        }
    }

    /// The first row at the end of the list.
    fn last(&self) -> usize {
        self.all.saturating_sub(self.shown)
    }

    pub fn arrow(&self, down: bool) -> Rect {
        let y = match down {
            true => self.place.bottom() - self.arrow,
            false => self.place.y,
        };
        Rect {
            y,
            h: self.arrow,
            ..self.place
        }
    }

    /// Where the plate can be.
    pub fn track(&self) -> Rect {
        Rect {
            y: self.place.y + self.arrow,
            h: (self.place.h - 2 * self.arrow).max(1),
            ..self.place
        }
    }

    pub fn plate(&self) -> Rect {
        let track = self.track();
        let share = track.h * self.shown as i64 / self.all.max(1) as i64;
        let h = share.max(self.arrow).min(track.h);
        let first = self.first.min(self.last()) as i64;
        Rect {
            y: track.y + (track.h - h) * first / self.last().max(1) as i64,
            h,
            ..track
        }
    }

    /// The first row for a plate whose top is at `y`.
    pub fn first_at(&self, y: f64) -> usize {
        let (track, plate) = (self.track(), self.plate());
        let room = (track.h - plate.h).max(1) as f64;
        let share = ((y - track.y as f64) / room).clamp(0.0, 1.0);
        (share * self.last() as f64).round() as usize
    }
}

/// What is remembered of a list while another is open.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Kept {
    pub first: usize,
    pub order: Option<super::lists::Order>,
    pub page: crate::railway::WorksPage,
}

impl Chrome {
    /// The bars that there are now, those of what lies over other things first.
    pub fn bars(&self) -> Vec<Bar> {
        ROLLS
            .iter()
            .filter_map(|roll| self.scrollbar(*roll))
            .collect()
    }

    /// The bar of a list or sheet, where it is open and has more than fits.
    pub(super) fn scrollbar(&self, roll: Roll) -> Option<Bar> {
        let small = |page: Rect| self.right_of(page);
        let (place, first, shown, all) = match roll {
            Roll::Rows => {
                if self.bare || !self.showing().is_list() {
                    return None;
                }
                let rows = self.list_rows();
                let (first, row) = rows.first()?;
                let (_, last) = rows.last()?;
                let place = Rect {
                    x: row.right() + self.art(3.0),
                    y: row.y,
                    w: self.art(LARGE.wide),
                    h: last.bottom() - row.y,
                };
                (place, *first, rows.len(), self.listed())
            }
            Roll::Table => {
                let (sheet, rect) = (self.cargo_sheet()?, self.cargo_rect()?);
                let rows = self.table_rows();
                let (pad, w) = (self.art(6.0), self.art(SMALL.wide));
                let foot = self.enlarge_buttons();
                let foot = foot.iter().map(|placed| placed.rect.y).min();
                let foot = foot.unwrap_or(rect.bottom());
                let place = Rect {
                    x: self.goods_part(sheet, rect).right() - w - pad,
                    y: rect.y + pad,
                    w,
                    // Over the sheet's own buttons.
                    h: foot - rect.y - 2 * pad,
                };
                (place, self.table_first(rows), rows, sheet.rows.len())
            }
            Roll::Cargo => {
                let (room, rows, all) = self.desk_rows()?;
                (small(room), self.cargo.first, rows, all)
            }
            Roll::Bank => {
                let (room, first, rows, all) = self.steps_room()?;
                (small(room), first, rows, all)
            }
            Roll::News => {
                self.news_sheet()?;
                let (room, rows, all) = self.news_rows_of(self.news_rect()?)?;
                (small(room), self.desk.first, rows, all)
            }
            Roll::Log => {
                let (panel, top) = self.log_rect().zip(self.log_top())?;
                return self.log_bar(panel, top);
            }
            Roll::Plan => return self.plan_bar(),
            Roll::Games => return None,
        };
        self.bar_of(roll, place, [first, shown, all])
    }

    pub(super) fn bar_of(
        &self,
        roll: Roll,
        place: Rect,
        [first, shown, all]: [usize; 3],
    ) -> Option<Bar> {
        Bar::new(roll, &self.board, place, [first, shown, all])
    }

    /// The place of a sheet's bar, at the right of its page.
    fn right_of(&self, page: Rect) -> Rect {
        Rect {
            x: page.right() + self.art(8.0),
            w: self.art(SMALL.wide),
            ..page
        }
    }

    /// The arrows that lead somewhere, each with what it does.
    pub(super) fn arrows(&self, bar: Option<Bar>, control: fn(i32) -> Control) -> Vec<Placed> {
        let Some(bar) = bar else {
            return Vec::new();
        };
        let step = match bar.roll {
            Roll::Rows | Roll::Bank => 1,
            Roll::Log => 8,
            Roll::News if matches!(self.news_sheet(), Some(Sheet::List)) => bar.shown,
            _ => (bar.shown - 1).max(1),
        } as i32;
        let ways = [false, true].into_iter().filter(|down| bar.leads(*down));
        ways.map(|down| {
            let control = control(if down { step } else { -step });
            Placed {
                control,
                rect: bar.arrow(down),
                label: super::places::label(control).to_string(),
            }
        })
        .collect()
    }

    /// The bar whose track is under a point, where nothing lies over it.
    pub(super) fn bar_at(&self, x: f64, y: f64) -> Option<Bar> {
        let sheets = [
            (Roll::News, self.news_rect()),
            (Roll::Cargo, self.cargo_desk_rect()),
            (Roll::Bank, self.bank_rect()),
            (Roll::Log, self.log_rect()),
            (Roll::Plan, self.plan_rect()),
        ];
        let over = |rect: &Option<Rect>| rect.is_some_and(|rect| rect.contains(x, y));
        let on = |bar: &Bar| bar.track().contains(x, y);
        match sheets.iter().find(|(_, rect)| over(rect)) {
            Some((roll, _)) => self.scrollbar(*roll).filter(on),
            None => [Roll::Table, Roll::Rows]
                .into_iter()
                .filter_map(|roll| self.scrollbar(roll))
                .find(on),
        }
    }

    /// A press on a bar: it takes the plate, or goes a page towards the pointer.
    pub(super) fn press_bar(&mut self, bar: Bar, y: f64) {
        match bar.press(y) {
            Ok(first) => self.roll_to(bar.roll, first),
            Err(under) => self.rolling = Some((bar.roll, under)),
        }
    }

    /// The plate goes with the pointer.
    pub(super) fn drag_bar(&mut self, y: f64) {
        if let Some((roll, from)) = self.rolling {
            if let Some(bar) = self.scrollbar(roll) {
                self.roll_to(roll, bar.first_at(y - from));
            }
        }
    }

    fn roll_to(&mut self, roll: Roll, first: usize) {
        match roll {
            Roll::Rows => self.scrolled = first,
            Roll::Table => self.cargo.table = first,
            Roll::Cargo => self.cargo.first = first,
            Roll::Bank => self.bank.first = first,
            Roll::News => self.desk.first = first,
            Roll::Log => self.book.first = first,
            Roll::Plan => self.plan_rolls_to(first),
            Roll::Games => {}
        }
        self.keep_place();
    }

    /// Remembers where the open list is, for when it is opened again.
    pub(super) fn keep_place(&mut self) {
        if let Some(list) = self.list() {
            let kept = Kept {
                first: self.scrolled,
                order: self.order,
                page: self.works_page,
            };
            self.kept.insert(list, kept);
        }
    }

    pub(super) fn place_of(&self, list: List) -> Kept {
        self.kept.get(&list).copied().unwrap_or_default()
    }

    pub(super) fn draw_bar(&self, frame: &mut Frame, roll: Roll) {
        if let Some(bar) = self.scrollbar(roll) {
            let held = self.rolling.is_some_and(|(one, _)| one == roll);
            bar.draw(frame, &self.skin, &self.board, held);
        }
    }

    /// An arrow of a bar that leads somewhere.
    pub(super) fn draw_arrow(&self, frame: &mut Frame, roll: Roll, down: bool, pressed: bool) {
        if let Some(bar) = self.scrollbar(roll) {
            bar.draw_arrow(frame, &self.skin, &self.board, down, pressed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(first: usize, shown: usize, all: usize) -> Bar {
        let place = Rect {
            x: 10,
            y: 100,
            w: 20,
            h: 240,
        };
        Bar {
            roll: Roll::Rows,
            place,
            first,
            shown,
            all,
            arrow: 20,
        }
    }

    /// The plate says by its length how much shows and by its place where, and the place
    /// says the same row again.
    #[test]
    fn the_plate_says_where_one_is() {
        let half = bar(0, 10, 20);
        assert_eq!((half.plate().y, half.plate().h), (120, 100));
        assert_eq!(bar(10, 10, 20).plate().bottom(), 320, "at the end");
        assert_eq!(bar(5, 10, 20).plate().y, 170);
        // Of very many a plate stays that can be hit.
        assert_eq!(bar(0, 3, 9000).plate().h, 20);
        for all in [21, 40, 111, 180] {
            for first in 0..=all - 20 {
                let bar = bar(first, 20, all);
                let back = bar.first_at(bar.plate().y as f64);
                assert!(back.abs_diff(first) <= 1, "{first} of {all}: {back}");
            }
        }
        assert_eq!(half.first_at(-50.0), 0);
        assert_eq!(half.first_at(9e9), 10);
    }
}
