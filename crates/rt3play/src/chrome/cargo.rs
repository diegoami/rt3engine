//! What a train takes on, and what the cargo brought by the year (#399): two sheets
//! over the world.
//!
//! The first stands where the original opens its own, from the last button under the
//! train window's stops, and has what that one has: the stop it is about with an arrow
//! to either side, any cargo, any freight or any express, and each cargo by name.
//! Declared: it stands on the original's dialog frame with this client's lettered
//! buttons, and a train can be told several cargoes. *Car by car* is the original's *Custom
//! Consist*: the names add a car each, and a click on a car takes it out again. The least and the most cars stand in a
//! row of numbers each, and the caboose and the dining car below them. The second is the ledger, in a file of its own (`ledger.rs`).

use engine::carriage::{CarChoice, CargoChoice, Extras, MOST_CARS};
use raster2d::Frame;
use rt3_kit::typed::plain_name;

use super::*;
use crate::railway::{ChoiceView, LedgerPage};

/// Names beside each other on the sheet.
const COLUMNS: usize = 3;

/// What the kinds are, for somebody who has never carried any, and how the names below
/// are marked. The original has the names of what waits at the stop bright and the
/// others grey.
const KINDS: &str = "Freight: goods. Express: people, mail, troops.";
const BRIGHT: &str = "Bright: waits at a stop now. Dark: none there.";
const NO_STOPS: &str = "Add its stops first to see what waits there.";

const ALONG: &str = "Takes along";
const LEAST: &str = "Leaves with at least";
const MOST: &str = "Takes at most";
const CARS: &str = "Its cars";
const ADDS: &str = "Each click adds a car. A click on a car takes it out.";

/// What waiting for cars means: the original has no limit of time either.
fn waits_for(cars: usize) -> String {
    let cars = match cars {
        1 => "a loaded car".to_string(),
        cars => format!("{cars} loaded cars"),
    };
    format!("Waits for {cars}, maybe for ever.")
}

/// A car's choice on its button, where there is no picture of it.
fn short(car: &CarChoice) -> String {
    match car {
        CarChoice::Any => "Any".to_string(),
        CarChoice::Goods => "Frt".to_string(),
        // The original has no picture of its own for these.
        CarChoice::Express => "Exp".to_string(),
        CarChoice::One(name) => plain_name(name).to_string(),
    }
}

/// The state of the two sheets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct CargoDesk {
    /// Whether the cargo is being chosen, and for which place of the list: all stops
    /// first, then each.
    choosing: bool,
    place: usize,
    /// Whether the ledger is open, at which page, and how that is sorted.
    pub(super) ledger: bool,
    pub(super) page: LedgerPage,
    /// The company whose page it is, `None` for the player's.
    pub(super) of: Option<u32>,
    pub(super) order: Option<super::ledger::Order>,
    /// The first row that shows, of the names or of the ledger's lines, and of the
    /// table over the pane.
    pub(super) first: usize,
    table: usize,
}

impl Chrome {
    /// Opens the sheet of a train's cargo, or the ledger; `None` closes both.
    pub(super) fn open_cargo(&mut self, control: Option<Control>) {
        self.cargo = CargoDesk {
            choosing: control == Some(Control::Cargo),
            ledger: control == Some(Control::Ledger),
            ..CargoDesk::default()
        };
    }

    /// What the train the window is on takes on, while it is being chosen.
    fn choice(&self) -> Option<&ChoiceView> {
        self.railway.choice.as_ref().filter(|_| self.cargo.choosing)
    }

    /// The place of the list the sheet is about.
    fn choice_place(&self) -> usize {
        let count = self
            .railway
            .choice
            .as_ref()
            .map_or(1, |one| one.places.len());
        self.cargo.place.min(count.saturating_sub(1))
    }

    /// The train and the stop the sheet is about.
    pub(super) fn chosen_place(&self) -> Option<(usize, Option<usize>)> {
        let view = self.choice()?;
        Some((view.train, view.places.get(self.choice_place())?.station))
    }

    /// Whether the sheet has the rows of the most and the least cars.
    fn counts(&self) -> bool {
        self.choice().is_some_and(|view| view.counts)
    }

    /// Its rows of buttons under the title.
    fn choice_rows(&self) -> i64 {
        1 + 3 * i64::from(self.counts())
    }

    /// The order a click on the sheet stands for: the train, the station and what it
    /// takes on.
    pub(super) fn chosen_cargo(
        &self,
        control: Control,
    ) -> Option<(usize, Option<usize>, CargoChoice)> {
        let view = self.choice()?;
        let place = view.places.get(self.choice_place())?;
        if let CargoChoice::Cars(cars) = &place.choice {
            let mut cars = cars.clone();
            let car = match control {
                Control::TakeAny => CarChoice::Any,
                Control::TakeGoods => CarChoice::Goods,
                Control::TakeExpress => CarChoice::Express,
                Control::TakeNamed(index) => CarChoice::One(view.cargo.get(index)?.clone()),
                Control::DropCar(nth) if nth < cars.len() => {
                    cars.remove(nth);
                    return Some((view.train, place.station, CargoChoice::Cars(cars)));
                }
                Control::CarByCar => {
                    return Some((view.train, place.station, CargoChoice::AsItComes));
                }
                _ => return None,
            };
            if cars.len() >= MOST_CARS - place.extras.count() {
                return None;
            }
            cars.push(car);
            return Some((view.train, place.station, CargoChoice::Cars(cars)));
        }
        let choice = match control {
            Control::CarByCar => {
                // It begins as what the train takes there now.
                let all = match &place.choice {
                    CargoChoice::Goods => vec![CarChoice::Goods],
                    CargoChoice::Express => vec![CarChoice::Express],
                    CargoChoice::Named(names) => {
                        names.iter().cloned().map(CarChoice::One).collect()
                    }
                    _ => vec![CarChoice::Any],
                };
                CargoChoice::Cars(all.into_iter().cycle().take(place.most).collect())
            }
            Control::TakeAny => CargoChoice::AsItComes,
            Control::TakeGoods => CargoChoice::Goods,
            Control::TakeExpress => CargoChoice::Express,
            Control::TakeNamed(index) => {
                let name = view.cargo.get(index)?;
                let mut names = match &place.choice {
                    CargoChoice::Named(names) => names.clone(),
                    _ => Vec::new(),
                };
                match names.iter().position(|one| one == name) {
                    Some(there) => {
                        names.remove(there);
                    }
                    None => names.push(name.clone()),
                }
                if names.is_empty() {
                    CargoChoice::AsItComes
                } else {
                    CargoChoice::Named(names)
                }
            }
            _ => return None,
        };
        Some((view.train, place.station, choice))
    }

    /// Shows the next place of the list, or the one before.
    pub(super) fn turn_choice(&mut self, by: i32) {
        let count = self
            .railway
            .choice
            .as_ref()
            .map_or(1, |one| one.places.len()) as i32;
        let place = self.choice_place() as i32 + by;
        (self.cargo.place, self.cargo.first) = (place.rem_euclid(count.max(1)) as usize, 0);
    }

    /// The open sheet of the two.
    pub fn cargo_desk_rect(&self) -> Option<Rect> {
        // Two lines of words stand over the names.
        let middle = 378.0 + 52.0 * (self.choice_rows() - 1) as f64;
        let choice = self.choice().map(|_| self.sheet(middle));
        self.ledger_rect().or(choice)
    }

    pub(super) fn cargo_desk_shown(&self) -> CargoDesk {
        self.cargo
    }

    pub(super) fn line_height(&self) -> i64 {
        self.skin.line(&self.board, Face::Body)
    }

    /// How deep the sheet's two rows of buttons are.
    fn head_height(&self) -> i64 {
        (self.line_height() + self.art(12.0)).max(self.art(44.0))
    }

    /// The room of the numbers of the most cars, or below it of the least, right of the words
    /// for them.
    fn numbers(&self, sheet: Rect, row: i64) -> Rect {
        let page = self.sheet_page(sheet);
        let h = self.head_height();
        let words = self.skin.width(&self.board, Face::Body, LEAST) + self.art(12.0);
        Rect {
            x: page.x + words,
            y: page.y + (2 + row) * (h + self.art(8.0)),
            w: page.w - words,
            h,
        }
    }

    /// The room of the cargoes' names, how deep a row is and how many fit.
    fn names_room(&self, sheet: Rect) -> (Rect, i64, usize) {
        let page = self.sheet_page(sheet);
        let words = 2 * self.line_height() + self.art(4.0);
        let rows = 1 + self.choice_rows();
        let top = page.y + rows * (self.head_height() + self.art(8.0)) + words;
        let room = Rect {
            y: top,
            h: page.bottom() - top,
            ..page
        };
        let h = (self.line_height() + self.art(12.0)).max(self.art(40.0));
        (room, h, (room.h / h).max(1) as usize)
    }

    /// The buttons of the open sheet.
    pub(super) fn cargo_buttons(&self) -> Vec<Placed> {
        if self.ledger_rect().is_some() {
            return self.ledger_buttons();
        }
        let (Some(sheet), Some(view)) = (self.cargo_desk_rect(), self.choice()) else {
            return Vec::new();
        };
        let page = self.sheet_page(sheet);
        let mut placed = Vec::new();
        let (room, rows, all) =
            {
                let h = self.head_height();
                if view.places.len() > 1 {
                    for (by, x) in [(-1, page.x), (1, page.right() - h)] {
                        let control = Control::TurnChoice(by);
                        placed.push(Placed {
                            control,
                            rect: Rect {
                                x,
                                y: page.y,
                                w: h,
                                h,
                            },
                            label: places::label(control).to_string(),
                        });
                    }
                }
                let gap = self.art(8.0);
                let mut kinds = vec![Control::TakeAny, Control::TakeGoods, Control::TakeExpress];
                kinds.extend(view.counts.then_some(Control::CarByCar));
                let w = (page.w + gap) / kinds.len() as i64 - gap;
                placed.extend(kinds.into_iter().enumerate().map(|(nth, control)| Placed {
                    control,
                    rect: Rect {
                        x: page.x + nth as i64 * (w + gap),
                        y: page.y + h + self.art(8.0),
                        w,
                        h,
                    },
                    label: places::label(control).to_string(),
                }));
                let most = view
                    .places
                    .get(self.choice_place())
                    .map_or(0, |one| one.most);
                if view.counts {
                    let row = self.numbers(sheet, 2);
                    let kinds = [Control::Caboose, Control::DiningCar].into_iter();
                    let w = (row.w - gap) / 2;
                    placed.extend(kinds.enumerate().map(|(nth, control)| Placed {
                        control,
                        rect: Rect {
                            x: row.x + nth as i64 * (w + gap),
                            w,
                            ..row
                        },
                        label: places::label(control).to_string(),
                    }));
                }
                let extras =
                    (view.places.get(self.choice_place())).map_or(0, |one| one.extras.count());
                let rows = [(MOST_CARS - extras, true), (most, false)];
                let rows = rows.into_iter().enumerate();
                let cars = self.single_cars();
                let given = cars.is_some();
                for (nth, car) in cars.into_iter().flatten().enumerate() {
                    let row = self.numbers(sheet, 0);
                    let w = (row.w + gap) / MOST_CARS as i64 - gap;
                    placed.push(Placed {
                        control: Control::DropCar(nth),
                        rect: Rect {
                            x: row.x + nth as i64 * (w + gap),
                            w,
                            ..row
                        },
                        label: short(car),
                    });
                }
                let rows = rows.filter(|(_, (_, takes))| view.counts && !(given && *takes));
                for (nth, (last, takes)) in rows {
                    let row = self.numbers(sheet, nth as i64);
                    // One below the other, by the original's nine.
                    let count = MOST_CARS as i64 + 1;
                    let w = ((row.w + gap) / count - gap).min(2 * h);
                    placed.extend((0..=last).map(|cars| Placed {
                        control: match takes {
                            true => Control::TakeAtMost(cars),
                            false => Control::LeaveWith(cars),
                        },
                        rect: Rect {
                            x: row.right() - (count - cars as i64) * (w + gap) + gap,
                            w,
                            ..row
                        },
                        label: cars.to_string(),
                    }));
                }
                let (room, h, rows) = self.names_room(sheet);
                let w = room.w / COLUMNS as i64;
                let first = self.cargo.first * COLUMNS;
                let names = view.cargo.iter().enumerate().skip(first);
                placed.extend(names.take(rows * COLUMNS).enumerate().map(
                    |(nth, (index, name))| Placed {
                        control: Control::TakeNamed(index),
                        rect: Rect {
                            x: room.x + (nth % COLUMNS) as i64 * w,
                            y: room.y + (nth / COLUMNS) as i64 * h,
                            w: w - self.art(6.0),
                            h: h - self.art(4.0),
                        },
                        label: plain_name(name).to_string(),
                    },
                ));
                (room, rows, view.cargo.len().div_ceil(COLUMNS))
            };
        let size = self.art(44.0);
        for (by, there) in [
            (-1, self.cargo.first > 0),
            (1, self.cargo.first + rows < all),
        ] {
            let y = if by < 0 { room.y } else { room.bottom() - size };
            let control = Control::CargoScroll(by * (rows as i32 - 1).max(1));
            if there {
                placed.push(Placed {
                    control,
                    rect: Rect {
                        x: page.right() + self.art(8.0),
                        y,
                        w: size,
                        h: size,
                    },
                    label: places::label(control).to_string(),
                });
            }
        }
        placed.push(self.sheet_button(sheet, Control::LeaveCargo));
        placed
    }

    /// The cars of the stop the sheet is about, where they are chosen one by one.
    fn single_cars(&self) -> Option<&[CarChoice]> {
        let view = self.choice().filter(|view| view.counts)?;
        match &view.places.get(self.choice_place())?.choice {
            CargoChoice::Cars(cars) => Some(cars),
            _ => None,
        }
    }

    /// What a car's button has the picture of, `None` in it for that of any cargo. `None` for
    /// one without a picture.
    pub(super) fn picture_of_car(&self, nth: usize) -> Option<Option<&str>> {
        match self.single_cars()?.get(nth)? {
            CarChoice::One(name) => Some(Some(name)),
            CarChoice::Any => Some(None),
            CarChoice::Goods => Some(Some(crate::skin::FREIGHT)),
            CarChoice::Express => None,
        }
    }

    /// Scrolls the open sheet by rows, no further than its end.
    pub(super) fn scroll_cargo(&mut self, by: i32) {
        if self.ledger_rect().is_some() {
            return self.scroll_ledger(by);
        }
        let (Some(sheet), Some(view)) = (self.cargo_desk_rect(), self.choice()) else {
            return;
        };
        let (rows, all) = (self.names_room(sheet).2, view.cargo.len().div_ceil(COLUMNS));
        let last = all.saturating_sub(rows);
        self.cargo.first = (self.cargo.first)
            .saturating_add_signed(by as isize)
            .min(last);
    }

    /// The train and the stop that the sheet is about, and what goes along there once a
    /// button for that is clicked.
    pub(super) fn chosen_extras(&self, button: Control) -> Option<(usize, Option<usize>, Extras)> {
        let (train, station) = self.chosen_place()?;
        let mut extras = self.choice()?.places.get(self.choice_place())?.extras;
        match button {
            Control::Caboose => extras.caboose = !extras.caboose,
            _ => extras.dining = !extras.dining,
        }
        Some((train, station, extras))
    }

    /// Whether what a button of the sheet stands for is chosen.
    pub(super) fn is_taken(&self, control: Control) -> bool {
        let Some(view) = self.choice() else {
            return false;
        };
        let place = view.places.get(self.choice_place());
        let Some(choice) = place.map(|place| &place.choice) else {
            return false;
        };
        match control {
            Control::LeaveWith(cars) => {
                return place.is_some_and(|place| place.least.min(place.most) == cars)
            }
            Control::TakeAtMost(cars) => return place.is_some_and(|place| place.most == cars),
            Control::Caboose => return place.is_some_and(|place| place.extras.caboose),
            Control::DiningCar => return place.is_some_and(|place| place.extras.dining),
            _ => {}
        }
        match (control, choice) {
            (Control::CarByCar, CargoChoice::Cars(_)) => true,
            (Control::TakeAny, CargoChoice::AsItComes)
            | (Control::TakeGoods, CargoChoice::Goods)
            | (Control::TakeExpress, CargoChoice::Express) => true,
            (Control::TakeNamed(index), CargoChoice::Named(names)) => view
                .cargo
                .get(index)
                .is_some_and(|name| names.contains(name)),
            _ => false,
        }
    }

    /// The open sheet, its words and its buttons.
    pub(super) fn draw_cargo_desk(&self, frame: &mut Frame, state: &ChromeState) {
        if self.ledger_rect().is_some() {
            return self.draw_ledger(frame, state);
        }
        let Some(sheet) = self.cargo_desk_rect() else {
            return;
        };
        self.draw_frame(frame, sheet);
        let page = self.sheet_page(sheet);
        let line = self.line_height();
        if let Some(view) = self.choice() {
            let place = &view.places[self.choice_place()];
            let title = Rect {
                h: self.head_height(),
                ..page
            };
            let words = format!("Train {} takes on, {}", view.train, place.name);
            self.centred(frame, Face::Body, &words, title, paint::NOTE);
            let (marks, tone) = match &place.waits {
                None => (NO_STOPS.to_string(), paint::INK),
                Some(_) if place.least > 0 => (waits_for(place.least), paint::NOTE),
                Some(_) => (BRIGHT.to_string(), paint::INK),
            };
            let given = self.single_cars().is_some();
            let first = if given { CARS } else { MOST };
            let rows = [(0, first), (1, LEAST), (2, ALONG)];
            for (nth, words) in rows.into_iter().filter(|_| self.counts()) {
                let row = self.numbers(sheet, nth);
                let at = (page.x, row.y + (row.h - line) / 2);
                let ink = paint::INK;
                self.skin
                    .write(frame, &self.board, Face::Body, words, at, ink, row.x);
            }
            // A loss that is coming is said in place of what the kinds are.
            let (first, ink) = match &place.loses {
                Some(words) => (words.as_str(), paint::NOTE),
                None if given => (ADDS, paint::NOTE),
                None => (KINDS, paint::INK),
            };
            let lines = [(first, ink), (marks.as_str(), tone)];
            for (nth, (words, ink)) in lines.into_iter().enumerate() {
                let row = Rect {
                    y: page.y
                        + (1 + self.choice_rows()) * (self.head_height() + self.art(8.0))
                        + nth as i64 * line,
                    h: line,
                    ..page
                };
                self.centred(frame, Face::Body, words, row, ink);
            }
        }
        for placed in self.cargo_buttons() {
            self.draw_control(frame, &placed, state);
            if self.is_waiting(placed.control) == Some(false) {
                paint::darken(frame, placed.rect);
            }
        }
    }

    /// The cargo that a button of the sheet names.
    pub(super) fn cargo_of(&self, control: Control) -> Option<&str> {
        let Control::TakeNamed(index) = control else {
            return None;
        };
        Some(self.choice()?.cargo.get(index)?.as_str())
    }

    /// Whether the cargo of a button waits at the stop the sheet is about, or at any of
    /// the train's; `None` for another button and for a train without stops.
    pub fn is_waiting(&self, control: Control) -> Option<bool> {
        let view = self.choice()?;
        let Control::TakeNamed(index) = control else {
            return None;
        };
        let waits = view.places.get(self.choice_place())?.waits.as_ref()?;
        Some(waits.contains(view.cargo.get(index)?))
    }

    /// What the sheet says of a loss that is coming, and whether it fits its line.
    pub fn loss_told(&self) -> Option<(&str, bool)> {
        let sheet = self.cargo_desk_rect()?;
        let words = self.choice()?.places.get(self.choice_place())?;
        let words = words.loses.as_deref()?;
        let wide = self.skin.width(&self.board, Face::Body, words);
        Some((words, wide <= self.sheet_page(sheet).w))
    }

    /// What the sheet says of a train that is told to wait, and whether it fits its line.
    pub fn wait_told(&self) -> Option<(String, bool)> {
        let sheet = self.cargo_desk_rect()?;
        let place = self.choice()?.places.get(self.choice_place())?;
        let words = waits_for(Some(place.least).filter(|least| *least > 0)?);
        let wide = self.skin.width(&self.board, Face::Body, &words);
        Some((words, wide <= self.sheet_page(sheet).w))
    }

    /// Whether what waits is to be read from the session.
    pub fn wants_choice(&self) -> bool {
        self.cargo.choosing
    }

    /// The first row of the table over the pane that shows, of so many that fit.
    pub(super) fn table_first(&self, rows: usize) -> usize {
        let all = self.cargo_sheet().map_or(0, |sheet| sheet.rows.len());
        self.cargo.table.min(all.saturating_sub(rows))
    }

    pub(super) fn scroll_table(&mut self, by: i32) {
        let rows = self.table_rows();
        let all = self.cargo_sheet().map_or(0, |sheet| sheet.rows.len());
        self.cargo.table = self
            .table_first(rows)
            .saturating_add_signed(by as isize)
            .min(all.saturating_sub(rows));
    }

    /// The arrows beside the table over the pane, where it has more rows than fit.
    pub(super) fn table_buttons(&self) -> Vec<Placed> {
        let (Some(sheet), Some(rect)) = (self.cargo_sheet(), self.cargo_rect()) else {
            return Vec::new();
        };
        let rows = self.table_rows();
        let first = self.table_first(rows);
        let size = self.art(40.0);
        let ways = [(-1, first > 0), (1, first + rows < sheet.rows.len())];
        ways.into_iter()
            .filter(|(_, there)| *there)
            .map(|(by, _)| {
                let control = Control::TableScroll(by * (rows as i32 - 1).max(1));
                let pad = self.art(8.0);
                Placed {
                    control,
                    rect: Rect {
                        x: rect.right() - size - pad,
                        y: if by < 0 {
                            rect.y + pad
                        } else {
                            rect.bottom() - size - pad
                        },
                        w: size,
                        h: size,
                    },
                    label: places::label(control).to_string(),
                }
            })
            .collect()
    }
}
