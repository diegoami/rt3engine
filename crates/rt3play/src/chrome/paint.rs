//! Draws the window's controls: the original's pictures where the skin has
//! them, and the same layout in plain shapes and words where it does not.

use raster2d::{Frame, Rgb};

use super::places::{self, Closed};
use super::plan::PlanDo;
use super::{Camera, Chrome, ChromeState, Control, Overview, Pane, Placed, Rect, Region, Roll};
use super::{BRIEFING_NEXT, SHEET_BOTTOM, SHEET_TOP};
use crate::clock::Speed;
use crate::edition;
use crate::railway::{CargoSheet, TakeCard, WorksPage};
use crate::skin::brass::{self, Symbol, Way, PLATE};
use crate::skin::Face;
use crate::text;
use client_core::Tool;

/// The words' inks: on the felt, a note, a refusal, a success, and the
/// original's help strip and radar figures.
pub(super) const INK: Rgb = [238, 236, 214];
pub(super) const NOTE: Rgb = [255, 222, 130];
pub(super) const REFUSED: Rgb = [255, 132, 116];
pub(super) const KEPT: Rgb = [132, 226, 150];
pub(super) const MUTED: Rgb = [172, 186, 170];
const HELP_INK: Rgb = [208, 200, 186];
/// What an arrival brought.
pub(super) const PAID: Rgb = [176, 232, 160];
/// Under a row that the pointer is on.
pub(super) const FELT_EDGE: Rgb = [40, 104, 68];
const FIGURE: Rgb = [36, 196, 48];
pub(super) const DARK: Rgb = [38, 28, 12];
/// The plain look: wood, felt, a brass button and its edge.
pub(super) const WOOD: Rgb = [64, 38, 26];
pub(super) const WOOD_EDGE: Rgb = [28, 16, 10];
pub(super) const FELT: Rgb = [24, 78, 48];
pub(super) const BRASS: Rgb = [214, 192, 112];
pub(super) const GLASS: Rgb = [6, 8, 8];
const LAMP_OFF: Rgb = [58, 70, 60];
const FOOTPRINT: Rgb = [250, 250, 240];
const TOWN: Rgb = [236, 236, 236];
const STATION: Rgb = [255, 206, 84];
/// An industry for sale and a train, on the radar.
const FOR_SALE: Rgb = [120, 230, 120];
const TRAIN: Rgb = [120, 240, 232];
/// Track on the radar: the player's blue and another company's red, as the original has them
/// (`docs/evidence/small-map-v1.md`). Its blue is darker; over this map, whose rivers are blue
/// too, it could not be read.
const TRACK: Rgb = [72, 104, 255];
const RIVALS: Rgb = [206, 15, 15];
/// The player's industries there.
const OWN_WORKS: Rgb = [214, 120, 255];
/// A train of another company's, paler than its track.
const RIVALS_TRAIN: Rgb = [240, 150, 140];
/// The colour of track in words, for on the help strip the map's own is too dark to read.
const TRACK_IN_WORDS: Rgb = [120, 140, 255];
const RIVALS_IN_WORDS: Rgb = [255, 110, 100];
pub(super) const CHOSEN_EDGE: Rgb = [226, 232, 206];

/// The bag of the game window, and the images in it drawn without a
/// control: the two bodies of the strip, the close tab, and the list
/// arrows that raise and lower the camera.
const GAME: &str = "GameWindow.imb";
const MAIN_LEFT: usize = 0;
const MAIN_RIGHT: usize = 1;
/// The columns of the right body that are laid again in a wide window: plain felt between
/// its frames, as shares of its width.
const FELT_COLUMNS: [f64; 2] = [0.25, 0.8];
const CLOSE_TAB: usize = 130;
const ARROW_UP: usize = 50;
const ARROW_DOWN: usize = 52;
const EXPAND_TAB: usize = 60;
const FELT_SHEET: usize = 65;
/// The capitals on a button, the smaller ones where there is less room.
const FACES: [Face; 2] = [Face::Plate, Face::PlateSmall];
/// The pictures of the stations this version builds, by size.
const STATION_PICTURES: [&str; 3] = [
    "2DClpbrdStationSml.imb",
    "2DClpbrdStationMed.imb",
    "2DClpbrdStationLrg.imb",
];
/// How far the station's picture shows, `[x, y, w, h]` of the board: the
/// opening of the pane's art.
const PANE_CORNER: [f64; 4] = [0.3994, 0.6967, 0.0, 0.0];

/// The bag of the original's own window about a train.
const TRAIN_DETAIL: &str = "TrainDetail.imb";
/// The way of the train looked at, on the small map.
const WAY: Rgb = [255, 226, 96];

/// So many of the goods at a station are told where a stop is chosen.
const MOST_GOODS: usize = 4;

/// How a control is drawn beside its picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Look {
    pub active: bool,
    pub hovered: bool,
    pub pressed: bool,
}

/// Mixes a rectangle of the frame toward a colour, by `share` of 256.
pub(super) fn wash(frame: &mut Frame, rect: Rect, colour: Rgb, share: u32) {
    let (width, height) = (i64::from(frame.width), i64::from(frame.height));
    for y in rect.y.max(0)..rect.bottom().min(height) {
        for x in rect.x.max(0)..rect.right().min(width) {
            let at = ((y * width + x) * 4) as usize;
            for (under, over) in frame.rgba[at..at + 3].iter_mut().zip(colour) {
                let mixed = u32::from(*under) * (256 - share) + u32::from(over) * share;
                *under = (mixed >> 8) as u8;
            }
        }
    }
}

/// Makes the window darker under a menu.
pub(super) fn dim(frame: &mut Frame, rect: Rect) {
    wash(frame, rect, [16, 10, 8], 112);
}

/// A dark ground for words on the world.
pub(super) fn shade(frame: &mut Frame, rect: Rect) {
    wash(frame, rect, [16, 10, 8], 176);
}

/// The rows of a part of the frame, to be put back over what is drawn there.
fn keep(frame: &Frame, r: Rect) -> Vec<Vec<u8>> {
    let row = |y: i64| frame.rgba[span(frame, r, y)].to_vec();
    (r.y..r.bottom()).map(row).collect()
}

fn put_back(frame: &mut Frame, r: Rect, rows: &[Vec<u8>]) {
    for (y, row) in (r.y..).zip(rows) {
        let at = span(frame, r, y);
        frame.rgba[at].copy_from_slice(row);
    }
}

fn span(frame: &Frame, r: Rect, y: i64) -> std::ops::Range<usize> {
    let wide = i64::from(frame.width);
    let at = |x: i64| ((y * wide + x.clamp(0, wide)) * 4) as usize;
    at(r.x)..at(r.right())
}

/// Draws in a part of the frame, and lets what was there show through: `share` of `all` is
/// what is drawn.
pub(super) fn faded(
    frame: &mut Frame,
    r: Rect,
    share: u32,
    all: u32,
    draw: impl FnOnce(&mut Frame),
) {
    if share >= all {
        return draw(frame);
    }
    let r = Rect {
        h: r.h.min(i64::from(frame.height) - r.y).max(0),
        ..r
    };
    let under = keep(frame, r);
    draw(frame);
    for (y, row) in (r.y..).zip(under) {
        let at = span(frame, r, y);
        for (over, under) in frame.rgba[at].iter_mut().zip(row) {
            let mixed = u32::from(*over) * share + u32::from(under) * (all - share);
            *over = (mixed / all) as u8;
        }
    }
}

/// Darkens a button that can be clicked all the same.
pub(super) fn darken(frame: &mut Frame, rect: Rect) {
    wash(frame, rect, WOOD_EDGE, 104);
}

pub(super) fn fill(frame: &mut Frame, r: Rect, colour: Rgb) {
    text::rect(frame, r.x, r.y, r.w, r.h, colour);
}

/// Fills a shape with corners in turn, none of them inward, with soft edges.
pub(super) fn shape(frame: &mut Frame, corners: &[[f64; 2]; 4], colour: Rgb) {
    const PARTS: i64 = 4;
    let ends = |axis: usize| {
        let all = corners.iter().map(|corner| corner[axis]);
        let least = all.clone().fold(f64::INFINITY, f64::min).floor() as i64;
        (least, all.fold(f64::NEG_INFINITY, f64::max).ceil() as i64)
    };
    let inside = |x: f64, y: f64| {
        (0..4).all(|nth| {
            let ([ax, ay], [bx, by]) = (corners[nth], corners[(nth + 1) % 4]);
            (bx - ax) * (y - ay) >= (by - ay) * (x - ax)
        }) || (0..4).all(|nth| {
            let ([ax, ay], [bx, by]) = (corners[nth], corners[(nth + 1) % 4]);
            (bx - ax) * (y - ay) <= (by - ay) * (x - ax)
        })
    };
    let ((left, right), (top, bottom)) = (ends(0), ends(1));
    for y in top..bottom {
        for x in left..right {
            let part = |nth: i64| (nth as f64 + 0.5) / PARTS as f64;
            let all = (0..PARTS * PARTS).map(|nth| (nth % PARTS, nth / PARTS));
            let hit = all.filter(|(a, b)| inside(x as f64 + part(*a), y as f64 + part(*b)));
            let share = hit.count() as i64 * 256 / (PARTS * PARTS);
            if share > 0 {
                let one = Rect { x, y, w: 1, h: 1 };
                wash(frame, one, colour, share as u32);
            }
        }
    }
}

/// A rectangle's edge, one pixel wide.
pub(super) fn edge(frame: &mut Frame, r: Rect, colour: Rgb) {
    text::rect(frame, r.x, r.y, r.w, 1, colour);
    text::rect(frame, r.x, r.bottom() - 1, r.w, 1, colour);
    text::rect(frame, r.x, r.y, 1, r.h, colour);
    text::rect(frame, r.right() - 1, r.y, 1, r.h, colour);
}

/// What the question before something is taken down says.
pub(super) fn take_words(card: &TakeCard) -> Vec<(String, Rgb)> {
    let lines = card.lines.iter().map(|line| (line.clone(), INK));
    std::iter::once((card.title.clone(), NOTE))
        .chain(lines)
        .collect()
}

/// Conditions of a medal that the objective's pane has room for.
pub(super) const ROOM_FOR_STEPS: usize = 8;

impl Chrome {
    /// The window's frame: the world's frame in the viewport, with the
    /// controls around it and the sheets over it.
    pub fn compose(&self, world: &Frame, state: &ChromeState) -> Frame {
        let mut frame = Frame::new(self.width, self.height, WOOD);
        let v = self.viewport;
        let rows = v.h.min(i64::from(world.height));
        let cols = v.w.min(i64::from(world.width)) as usize * 4;
        for row in 0..rows {
            let from = (row * i64::from(world.width)) as usize * 4;
            let to = ((v.y + row) * i64::from(self.width) + v.x) as usize * 4;
            frame.rgba[to..to + cols].copy_from_slice(&world.rgba[from..from + cols]);
        }
        self.draw(&mut frame, state);
        frame
    }

    /// Draws the bar, the strip, the pane and the sheets into a frame of
    /// the window's size, over whatever is there.
    pub fn draw(&self, frame: &mut Frame, state: &ChromeState) {
        self.draw_pointer_note(frame);
        self.draw_banner(frame);
        self.draw_corner(frame);
        self.draw_latest(frame);
        if !self.bare() {
            self.draw_panels(frame, state);
        }
        self.draw_watching(frame, state);
        self.draw_log(frame, state);
        self.draw_plan(frame);
        self.draw_sheets(frame, state);
        if let Some(placed) = self.way_back() {
            self.draw_control(frame, &placed, state);
        }
        self.draw_tip(frame, state);
        self.draw_menu(frame, state);
    }

    /// The bar, the strip, the pane and what hangs on them.
    fn draw_panels(&self, frame: &mut Frame, state: &ChromeState) {
        self.draw_bodies(frame);
        if let Some(overview) = &self.overview {
            self.draw_overview(frame, overview, state);
        }
        for (place, words) in [(&places::DATE, &state.date), (&places::CASH, &state.cash)] {
            if let Some(words) = words {
                // A month has three letters here, as in the original.
                let words = match words.split_once(' ') {
                    Some((month, year)) if month.len() > 3 && year.len() == 4 => {
                        format!("{} {year}", &month[..3])
                    }
                    _ => words.clone(),
                };
                self.centred(frame, Face::Body, &words, self.of_place(place), FIGURE);
            }
        }
        if !self.folds() {
            self.draw_pane(frame, state);
        }
        for placed in self
            .bar()
            .into_iter()
            .chain(self.strip())
            .chain(self.activity_controls())
            .chain(self.industry_button())
        {
            self.draw_control(frame, &placed, state);
        }
        // The chosen tool's edge, over the neighbours' pictures.
        if let Some(tool) = self
            .bound(Control::Tool(self.tool), (0, 0))
            .filter(|_| self.tool != Tool::Select)
        {
            let r = tool.rect;
            edge(frame, r, CHOSEN_EDGE);
            edge(
                frame,
                Rect {
                    x: r.x + 1,
                    y: r.y + 1,
                    w: r.w - 2,
                    h: r.h - 2,
                },
                CHOSEN_EDGE,
            );
        }
        self.draw_cargo(frame);
        self.draw_bar(frame, Roll::Table);
        for placed in self
            .table_buttons()
            .into_iter()
            .chain(self.enlarge_buttons())
        {
            self.draw_control(frame, &placed, state);
        }
        self.draw_wanted(frame, state);
        self.draw_next(frame, state);
        self.draw_help(frame, state);
        // The window's crest is higher than its room where the panels are large: it goes behind
        // the bar.
        let bar = Rect {
            x: 0,
            y: 0,
            w: i64::from(self.width),
            h: self.viewport.y,
        };
        let under = keep(frame, bar);
        self.draw_train_window(frame);
        put_back(frame, bar, &under);
        for placed in self.train_controls() {
            // A marker is drawn on the map itself.
            if placed.label.is_empty() {
                continue;
            }
            self.draw_control(frame, &placed, state);
        }
    }

    /// Words in the middle of a rectangle, on one line.
    pub(super) fn centred(&self, frame: &mut Frame, face: Face, words: &str, r: Rect, ink: Rgb) {
        let w = self.skin.width(&self.board, face, words);
        let line = self.skin.line(&self.board, face);
        let at = (r.x + ((r.w - w) / 2).max(0), r.y + (r.h - line) / 2);
        self.skin
            .write(frame, &self.board, face, words, at, ink, r.right());
    }

    /// The guide bar, and the strip's bodies under everything in them.
    fn draw_bodies(&self, frame: &mut Frame) {
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        let v = self.viewport;
        text::rect(frame, 0, 0, w, v.y, WOOD);
        text::rect(frame, 0, v.y - 1, w, 1, WOOD_EDGE);
        text::rect(frame, 0, v.bottom(), w, h - v.bottom(), WOOD);
        let right = self.board.place([0.425, 0.6867, 0.0, 0.0]);
        let folds = self.folds();
        let from = folds.then(|| v.bottom());
        let left = self.board.place([0.0, 0.5833, 0.0, 0.0]);
        // The left body has the first of the pane's frame on it.
        let pane = folds.then(|| {
            let [x, y, w, _] = self.board.place([0.391, 0.6, 0.04, 0.0]);
            let h = v.bottom() - y;
            (Rect { x, y, w, h }, keep(frame, Rect { x, y, w, h }))
        });
        let drawn = self.skin.wide(
            frame,
            &self.board,
            (GAME, MAIN_RIGHT),
            (right[0], right[1]),
            self.beyond(),
            FELT_COLUMNS,
            from,
        ) && self.skin.image(
            frame,
            &self.board,
            (GAME, MAIN_LEFT),
            (left[0], left[1]),
            None,
        );
        if let Some((rect, under)) = pane {
            put_back(frame, rect, &under);
        }
        if !drawn {
            let bodies = places::SOLID.len() - usize::from(folds);
            for place in &places::SOLID[..bodies] {
                fill(frame, self.of_place(place), WOOD);
            }
            if !folds {
                fill(frame, self.pane(), FELT);
                edge(frame, self.pane(), WOOD_EDGE);
            }
            fill(frame, self.of_place(&places::RADAR), GLASS);
            fill(frame, self.of_place(&places::DATE), GLASS);
            fill(frame, self.of_place(&places::CASH), GLASS);
        }
    }

    /// How a control looks now.
    pub(super) fn look(&self, control: Control, state: &ChromeState) -> Look {
        let active = match control {
            Control::Tool(Tool::Select) => false,
            Control::Tool(tool) => state.tool == tool,
            Control::Clock { paused: true } => state.paused,
            Control::Clock { paused: false } => !state.paused && state.speed == Speed::Normal,
            Control::Speed(speed) => !state.paused && state.speed == speed,
            Control::View(projection) => state.projection == projection,
            Control::File => self.file,
            Control::Who(who) => (who == super::Who::Together) == self.together,
            Control::Log => self.log_open(),
            Control::Focus(index) => self.selected == Some(index),
            Control::Only(_) => true,
            Control::Follow => self.railway.following,
            Control::Station(id) => self.inspected == Some(id),
            Control::Works(works) => {
                let card = self.railway.works.as_ref();
                card.is_some_and(|card| card.works == Some(works))
            }
            Control::OwnWorks(page) => self.works_page == page,
            Control::Train(id) => self.railway.owned == Some(id),
            Control::MapCargo(index) => self.is_mapped(index),
            Control::Overlook(what) => self
                .overlooked()
                .is_some_and(|open| std::mem::discriminant(&open) == std::mem::discriminant(&what)),
            Control::OtherBuildings => self.railway.siting,
            Control::Size(size) => {
                let other = self.railway.siting || self.railway.placing.is_some();
                self.railway.station_size == size && !other
            }
            Control::Flexible(flexible) => self.railway.flexible == flexible,
            Control::Serve(serves) => self.railway.placing == Some(serves),
            Control::TakeDown => self.railway.taking,
            Control::LayDouble => self.railway.laying.double && !self.railway.taking,
            Control::Bridge(kind) => self.railway.laying.bridge == kind,
            Control::TakeAny
            | Control::TakeGoods
            | Control::TakeExpress
            | Control::TakeNamed(_)
            | Control::CarByCar
            | Control::LeaveWith(_)
            | Control::TakeAtMost(_)
            | Control::Caboose
            | Control::DiningCar => self.is_taken(control),
            Control::Engine(index) => {
                let engines = &self.railway.engines;
                engines.get(index).is_some_and(|engine| engine.chosen)
            }
            _ => false,
        };
        Look {
            active,
            hovered: self.hover == Some(control),
            pressed: self.pressed == Some(Region::Control(control)),
        }
    }

    /// Whether the pane's own art shows the control, so that only its
    /// state is drawn over it. The dial is drawn with the pane, with an
    /// installation and without.
    fn in_the_art(&self, control: Control) -> bool {
        if matches!(control, Control::TurnStation(_)) {
            return true;
        }
        self.skin.installed()
            && matches!(
                control,
                Control::Only(_)
                    | Control::OtherBuildings
                    | Control::Size(_)
                    | Control::Serve(_)
                    | Control::Flexible(_)
                    | Control::LayTrack
                    | Control::TakeDown
                    | Control::LayDouble
                    | Control::Bridge(_)
                    | Control::Closed(
                        Closed::WoodenBridge
                            | Closed::StoneBridge
                            | Closed::ServiceTower
                            | Closed::Maintenance
                            | Closed::OtherBuilding
                    )
            )
    }

    pub(super) fn draw_control(&self, frame: &mut Frame, placed: &Placed, state: &ChromeState) {
        let look = self.look(placed.control, state);
        let r = placed.rect;
        if self.in_the_art(placed.control) {
            self.draw_state(frame, placed, look);
            // The two words under the dial are written, not painted.
            let ink = match placed.control {
                Control::Flexible(_) => INK,
                _ => return,
            };
            self.centred(frame, Face::Body, &placed.label, r, ink);
            return;
        }
        if matches!(
            placed.control,
            Control::FindGoal(_)
                | Control::Bank(crate::railway::BankPage::Country(_))
                | Control::Fold(false)
        ) && placed.label.is_empty()
        {
            // The objective's pane writes the row, and the line of it itself.
            return;
        }
        if let Control::Station(id) = placed.control {
            self.draw_station_row(frame, id, r, look);
            return;
        }
        if let Control::Priority(id) = placed.control {
            self.draw_priority(frame, id, r, look);
            return;
        }
        if let Control::HeadFor(stop) = placed.control {
            self.draw_way(frame, stop, r, look);
            return;
        }
        if let Control::Train(id) = placed.control {
            self.draw_train_row(frame, id, r, look);
            return;
        }
        if matches!(
            placed.control,
            Control::ShowTrains | Control::SortBy(_) | Control::SortValue(_) | Control::EveryTrain
        ) {
            self.draw_sort_row(frame, placed.control, r, look);
            return;
        }
        if let Control::SortTrains(_) = placed.control {
            self.draw_sort_button(frame, placed, look);
            return;
        }
        if let Control::PickIndustry(index) = placed.control {
            self.draw_type_row(frame, index, r, look);
            return;
        }
        if let Control::MapCargo(_) | Control::Overlook(_) = placed.control {
            self.draw_map_name(frame, placed, look);
            return;
        }
        if let Control::Works(works) = placed.control {
            self.draw_works_row(frame, works, r, look);
            return;
        }
        if let Control::OwnWorks(page) = placed.control {
            self.draw_works_page(frame, page, r, look);
            return;
        }
        if let Control::SortRows(column) = placed.control {
            self.draw_heading(frame, column, r, look);
            return;
        }
        if let Control::Firm(company) = placed.control {
            self.draw_company_row(frame, company, r, look);
            return;
        }
        if let Control::Engine(index) = placed.control {
            self.draw_engine_row(frame, index, r, look);
            return;
        }
        if let Control::DropCar(nth) = placed.control {
            let blank = Placed {
                label: String::new(),
                ..placed.clone()
            };
            // Its cargo by its picture, and the words where there is none.
            if let Some(cargo) = self.picture_of_car(nth) {
                let wide = self.skin.cargo_width(&self.board, cargo);
                if wide > 0 {
                    self.button(frame, &blank, look);
                    let at = (r.x + (r.w - wide) / 2, r.y);
                    self.skin.cargo(frame, &self.board, cargo, at, r.h);
                    return;
                }
            }
            self.button(frame, &blank, look);
            // As much of it as a button so narrow has room for.
            let fits = |words: &str| {
                let size = [r.w, r.h];
                let face = self.skin.brass_face(&self.board, words, size, &FACES);
                face.is_some()
            };
            let ends = placed.label.char_indices().rev();
            let ends = ends.map(|(at, letter)| at + letter.len_utf8());
            let mut words = ends.map(|end| &placed.label[..end]);
            if let Some(words) = words.find(|words| fits(words)) {
                self.on_plate(frame, words, r);
            }
            return;
        }
        if let Control::Watch(viewing) = placed.control {
            // The key of a game that stands is down, as on a recorder.
            let paused = self.watching.as_ref().is_some_and(|one| one.paused);
            let active = paused && viewing == super::Viewing::Pause;
            self.button(frame, placed, Look { active, ..look });
            self.draw_key(frame, placed, viewing);
            return;
        }
        if let Control::Focus(index) = placed.control {
            self.button(frame, placed, look);
            // The lamp of a served town: lit, and with a ring when not.
            let served = state.guide.served.get(index).copied().unwrap_or(false);
            self.lamp(frame, r.x + r.h / 2, r.y + r.h / 2, served);
            return;
        }
        // The clock's lamp of the state it is in is the one that is down;
        // the other controls are down while they are held.
        let down = look.pressed
            || (look.active && matches!(placed.control, Control::Clock { .. } | Control::Speed(_)));
        let art = match placed.control {
            Control::Scroll(by) => self.arrow(frame, Roll::Rows, by, down),
            Control::NewsScroll(by) => self.arrow(frame, Roll::News, by, down),
            Control::CargoScroll(by) => self.arrow(frame, Roll::Cargo, by, down),
            Control::TableScroll(by) => self.arrow(frame, Roll::Table, by, down),
            Control::BankScroll(by) => self.arrow(frame, Roll::Bank, by, down),
            Control::LogScroll(by) => self.arrow(frame, Roll::Log, by, down),
            Control::Plan(PlanDo::Scroll(by)) => self.arrow(frame, Roll::Plan, by, down),
            Control::TurnTrain(by) => {
                let place = if by < 0 { 143 } else { 145 } + usize::from(down);
                let (at, size) = ((r.x, r.y), Some((r.w, r.h * 3 / 4)));
                self.skin
                    .image(frame, &self.board, (TRAIN_DETAIL, place), at, size)
            }
            Control::Camera(camera) => match camera {
                Camera::MapRight => self.game_control(frame, 2043, r, down),
                Camera::MapLeft => self.game_control(frame, 2044, r, down),
                Camera::ZoomIn => self.game_control(frame, 2045, r, down),
                Camera::ZoomOut => self.game_control(frame, 2046, r, down),
                Camera::Raise => self.game_image(frame, ARROW_UP + usize::from(down), r),
                Camera::Lower => self.game_image(frame, ARROW_DOWN + usize::from(down), r),
                Camera::Reset => false,
            },
            control => places::original(control).is_some_and(|place| {
                self.skin.control(
                    frame,
                    &self.board,
                    (place.window, place.id),
                    r.array(),
                    down,
                )
            }),
        };
        if !art {
            self.button(frame, placed, look);
            return;
        }
        if places::FILE.contains(&placed.control)
            || placed.control == Control::Resign
            || matches!(
                placed.control,
                Control::Buy
                    | Control::ReplaceNow
                    | Control::Dispatch
                    | Control::PickTrain
                    | Control::LeaveTrain
            )
        {
            let down = Rect {
                y: r.y + self.art(3.0),
                ..r
            };
            self.on_plate(frame, &placed.label, down);
        }
        self.draw_state(frame, placed, look);
    }

    /// What the picture under the pointer is and does, beside it.
    fn draw_tip(&self, frame: &mut Frame, state: &ChromeState) {
        let Some(rect) = self.tip_rect(state) else {
            return;
        };
        wash(frame, rect, [16, 10, 8], 216);
        edge(frame, rect, BRASS);
        let (pad, line) = (self.art(10.0), self.skin.line(&self.board, Face::Body));
        for (index, (words, ink)) in self.tip_lines(state).iter().enumerate() {
            let at = (rect.x + pad, rect.y + pad + index as i64 * line);
            let limit = rect.right();
            self.skin
                .write(frame, &self.board, Face::Body, words, at, *ink, limit);
        }
    }

    fn tip_lines(&self, state: &ChromeState) -> Vec<(String, Rgb)> {
        let ((title, _), (words, _)) = self.help_text(state);
        let room = self.art(480.0);
        let words = self.skin.wrap(&self.board, Face::Body, &words, room);
        let words = words.into_iter().map(|line| (line, INK));
        std::iter::once((title, NOTE)).chain(words).collect()
    }

    /// Where that stands: over the control, or under one at the top, and whole in the window.
    pub fn tip_rect(&self, state: &ChromeState) -> Option<Rect> {
        let (control, _) = self.rested.filter(|_| self.tip)?;
        let of = self.rect_of(control)?;
        let lines = self.tip_lines(state);
        let widths = lines.iter();
        let widths = widths.map(|(line, _)| self.skin.width(&self.board, Face::Body, line));
        let (pad, gap) = (self.art(10.0), self.art(8.0));
        let w = widths.max()? + 2 * pad;
        let h = lines.len() as i64 * self.skin.line(&self.board, Face::Body) + 2 * pad;
        let over = of.y - gap - h;
        Some(Rect {
            x: (of.x + (of.w - w) / 2).clamp(0, (i64::from(self.width) - w).max(0)),
            y: if over >= 0 { over } else { of.bottom() + gap },
            w,
            h,
        })
    }

    fn game_control(&self, frame: &mut Frame, id: u16, r: Rect, down: bool) -> bool {
        self.skin
            .control(frame, &self.board, ("Game", id), r.array(), down)
    }

    /// The original's felt over a rectangle.
    pub(super) fn felt(&self, frame: &mut Frame, r: Rect) -> bool {
        self.game_image(frame, FELT_SHEET, r)
    }

    fn game_image(&self, frame: &mut Frame, index: usize, r: Rect) -> bool {
        self.skin.image(
            frame,
            &self.board,
            (GAME, index),
            (r.x, r.y),
            Some((r.w, r.h)),
        )
    }

    /// What a control's state adds to its picture: a closed one is
    /// darkened, a chosen one is lit with a pale edge, and the one under
    /// the pointer is a little lighter.
    fn draw_state(&self, frame: &mut Frame, placed: &Placed, look: Look) {
        let r = placed.rect;
        if placed.control.is_closed() {
            wash(frame, r, WOOD_EDGE, 120);
        } else if matches!(placed.control, Control::Only(_))
            || look.active
                && matches!(
                    placed.control,
                    Control::OtherBuildings
                        | Control::Size(_)
                        | Control::Serve(_)
                        | Control::Flexible(_)
                        | Control::TakeDown
                        | Control::LayDouble
                        | Control::Bridge(_)
                )
        {
            wash(frame, r, CHOSEN_EDGE, 60);
            edge(frame, r, CHOSEN_EDGE);
        }
        if look.hovered {
            wash(
                frame,
                r,
                [255, 250, 220],
                if look.pressed { 20 } else { 44 },
            );
        }
    }

    /// A button of this client's own: a plate of brass with words on it, and beside them the
    /// picture that the original has on such a button.
    pub(super) fn button(&self, frame: &mut Frame, placed: &Placed, look: Look) {
        let r = placed.rect;
        let way = Way {
            down: look.pressed,
            chosen: look.active,
            hovered: look.hovered,
            closed: placed.control.is_closed(),
        };
        self.skin.plate(frame, PLATE, r.array(), way);
        let mut words = r;
        if matches!(placed.control, Control::Focus(_)) {
            words.x += r.h * 3 / 4;
            words.w -= r.h * 3 / 4;
        }
        if let Some(cargo) = self.cargo_of(placed.control) {
            let picture = self.skin.cargo_width(&self.board, Some(cargo));
            let at = (r.x + self.art(8.0), r.y);
            self.skin.cargo(frame, &self.board, Some(cargo), at, r.h);
            words.x += picture;
            words.w -= picture;
        }
        if let Some((symbol, [w, h])) = self.symbol_beside(placed) {
            let at = (r.x + self.art(12.0), r.y + (r.h - h) / 2 - r.h / 24);
            self.skin.draw_symbol(frame, symbol, r.h, at, DARK);
            words.x += w + self.art(12.0);
            words.w -= w + self.art(12.0);
        }
        self.on_plate(frame, &placed.label, words);
    }

    /// The original's picture for a button of the train's panel, where there is room for it
    /// beside the words.
    pub(super) fn symbol_beside(&self, placed: &Placed) -> Option<(Symbol, [i64; 2])> {
        let symbol = match placed.control {
            Control::FocusTrain => (TRAIN_DETAIL, 121),
            Control::Follow => (TRAIN_DETAIL, 123),
            Control::Retire => (TRAIN_DETAIL, 125),
            Control::Replace => (TRAIN_DETAIL, 127),
            Control::Copy => (TRAIN_DETAIL, 118),
            Control::TakesOn => (TRAIN_DETAIL, 18),
            _ => return None,
        };
        let r = placed.rect;
        let size = self.skin.symbol_size(symbol, r.h)?;
        let left = [r.w - size[0] - self.art(20.0), r.h];
        let fits = self
            .skin
            .brass_face(&self.board, &placed.label, left, &FACES);
        fits.map(|_| (symbol, size))
    }

    /// Words on a brass button, in the largest capitals that have room.
    pub(super) fn on_plate(&self, frame: &mut Frame, words: &str, r: Rect) {
        self.skin
            .on_brass(frame, &self.board, words, r.array(), &FACES);
    }

    /// The buttons that share a row for these words: as wide as each other where all have
    /// room so, or else each as its words need.
    pub(super) fn shared_row(&self, room: Rect, words: &[&str]) -> Vec<Rect> {
        let gap = self.art(8.0);
        let count = words.len().max(1) as i64;
        let all = room.w - gap * (count - 1);
        let needs = words.iter().map(|words| {
            let small = self.skin.width(&self.board, Face::PlateSmall, words);
            small + 2 * brass::rim(room.h)
        });
        let needs: Vec<i64> = needs.collect();
        let spare = (all - needs.iter().sum::<i64>()).max(0) / count;
        let even = needs.iter().all(|need| *need <= all / count);
        let mut x = room.x;
        let place = |need: i64| {
            let w = if even { all / count } else { need + spare };
            let rect = Rect { x, w, ..room };
            x += w + gap;
            rect
        };
        needs.into_iter().map(place).collect()
    }

    /// How wide a button so high has to be for its words.
    pub(super) fn brass_width(&self, words: &str, high: i64) -> i64 {
        self.skin.brass_width(&self.board, words, high)
    }

    /// A lamp: a lit disc, or a dark one with a ring.
    pub(super) fn lamp(&self, frame: &mut Frame, x: i64, y: i64, lit: bool) {
        let radius = self.art(10.0).max(3);
        for row in -radius..=radius {
            for col in -radius..=radius {
                let far = row * row + col * col;
                if far > radius * radius {
                    continue;
                }
                let ring = far > (radius - 1) * (radius - 1);
                let colour = match (ring, lit) {
                    (true, _) => WOOD_EDGE,
                    (false, true) => KEPT,
                    (false, false) => LAMP_OFF,
                };
                text::rect(frame, x + col, y + row, 1, 1, colour);
            }
        }
        if lit {
            // A tick, so that the lamp is read without its colour.
            line(frame, WHOLE, (x - 2, y), (x - 1, y + 2), WOOD_EDGE);
            line(frame, WHOLE, (x - 1, y + 2), (x + 2, y - 2), WOOD_EDGE);
        }
    }

    /// What to do next, in the guide bar between the towns and the
    /// camera's buttons.
    fn draw_next(&self, frame: &mut Frame, state: &ChromeState) {
        let [left, right] = self.room_for_next();
        // What to do meanwhile is said where there is room for all of it.
        let next = &state.guide.next;
        let both = state.guide.meanwhile.iter();
        let mut both = both.map(|words| format!("{next} {words}"));
        let words =
            both.find(|words| self.skin.width(&self.board, Face::Body, words) <= right - left);
        let words = words.unwrap_or_else(|| next.clone());
        // While the bot asks, that is what to do next.
        let hint = self.plan_hint();
        // Once the game is decided that is what there is to say.
        let advises = next.starts_with("Next:") || next.starts_with("Your trains are at work");
        let hint = hint.or_else(|| self.together_hint(state.paused).filter(|_| advises));
        let words = hint.unwrap_or(words);
        let (face, lines) = self.next_lines(&words);
        let line = self.skin.line(&self.board, face);
        let mut y = (self.viewport.y - line * lines.len() as i64) / 2;
        let link = self.next_words();
        for words in &lines {
            let at = (left, y);
            self.skin
                .write(frame, &self.board, face, words, at, NOTE, right);
            y += line;
            if link.is_some() {
                // They can be clicked, and say so as a link does.
                let lit = self.hover == Some(Control::FindNext);
                let under = Rect {
                    x: left,
                    y: y - self.art(1.0),
                    w: self.skin.width(&self.board, face, words),
                    h: self.art(if lit { 3.0 } else { 1.0 }).max(1),
                };
                fill(frame, under, NOTE);
            }
        }
    }

    /// What to do next in lines that have room between the buttons: in smaller letters where
    /// one line is not enough, and then on two.
    pub(super) fn next_lines(&self, words: &str) -> (Face, Vec<String>) {
        let [left, right] = self.room_for_next();
        let room = right - left;
        let fits = |face: &Face| self.skin.width(&self.board, *face, words) <= room;
        if let Some(face) = [Face::Body, Face::Small].into_iter().find(fits) {
            return (face, vec![words.to_string()]);
        }
        let face = Face::Small;
        let mut lines = self.skin.wrap(&self.board, face, words, room);
        if lines.len() > 2 {
            let rest = lines.split_off(1).join(" ");
            let rest = self.skin.cut_short(&self.board, face, &rest, room);
            lines.push(rest.into_owned());
        }
        (face, lines)
    }

    /// The pane: the objective, or the selected tool's.
    fn draw_pane(&self, frame: &mut Frame, state: &ChromeState) {
        let corner = self.board.place(PANE_CORNER);
        let corner = (corner[0], corner[1]);
        match self.showing() {
            Pane::Objective => self.draw_objective(frame, state),
            // The train window stands before it: scraps of the words would show beside that.
            Pane::Draft => {}
            Pane::Stations | Pane::Trains | Pane::Industries | Pane::Market | Pane::Companies => {
                self.draw_list(frame)
            }
            Pane::Service => self.draw_service(frame),
            // Its rows are its buttons.
            Pane::CargoMap => {}
            Pane::Station => {
                self.skin
                    .image(frame, &self.board, ("StationPlace.imb", 0), corner, None);
                let picture = self.of_place(&places::PICTURE);
                if self.railway.siting || self.railway.placing.is_some() {
                    // The picture is of a station: the name and the price stand
                    // in its place.
                    fill(frame, picture, FELT);
                    let line = self.skin.line(&self.board, Face::Large);
                    let name = self.activity.lines.first().cloned();
                    let cost = self.activity.cost.clone();
                    for (index, words) in [name, cost].into_iter().flatten().enumerate() {
                        let row = Rect {
                            y: picture.y + picture.h / 2 + (index as i64 - 1) * line,
                            h: line,
                            ..picture
                        };
                        let ink = if index == 0 { NOTE } else { INK };
                        self.centred(frame, Face::Large, &words, row, ink);
                    }
                } else {
                    self.skin.image(
                        frame,
                        &self.board,
                        (STATION_PICTURES[self.railway.station_size.index()], 0),
                        (picture.x, picture.y),
                        Some((picture.w, picture.h)),
                    );
                }
                self.draw_dial(frame, state);
            }
            Pane::Track => {
                // The body with its kinds of bridge.
                self.skin
                    .image(frame, &self.board, ("tracklay.imb", 0), corner, None);
                for (index, at) in places::bridge_pictures(self.railway.laying.steel) {
                    let index = *index;
                    let at = self.board.place([at[0], at[1], 0.0, 0.0]);
                    self.skin.image(
                        frame,
                        &self.board,
                        ("tracklay.imb", index),
                        (at[0], at[1]),
                        None,
                    );
                }
                // The settings' names, over their buttons.
                let settings = self.how_buttons().into_iter();
                let there = self.railway.laying.bridges && !self.railway.taking;
                for placed in settings.filter(|_| there) {
                    let name = match placed.control {
                        Control::Tunnels => "Tunnels",
                        Control::Overpasses => "Overpasses",
                        Control::Electric => "Electric",
                        _ => continue,
                    };
                    let line = self.skin.line(&self.board, Face::Small);
                    // The button beside the last one has no name of its own.
                    let w = self.board.place(places::HOW[0])[2];
                    let over = Rect {
                        y: placed.rect.y - line,
                        h: line,
                        w,
                        ..placed.rect
                    };
                    self.centred(frame, Face::Small, name, over, INK);
                }
            }
        }
        {
            if let Some(tab) = self.close_tab() {
                self.skin
                    .image(frame, &self.board, (GAME, CLOSE_TAB), (tab.x, tab.y), None);
            }
            let room = self.words_rect();
            let line = self.skin.line(&self.board, Face::Body);
            let words = if matches!(self.showing(), Pane::Station | Pane::Track) {
                self.activity_text()
            } else {
                Vec::new()
            };
            for (index, (words, ink)) in words.iter().enumerate() {
                let at = (room.x, room.y + index as i64 * line);
                self.skin.write(
                    frame,
                    &self.board,
                    Face::Body,
                    words,
                    at,
                    *ink,
                    room.right(),
                );
            }
        }
        // The strip's lower edge covers what a pane draws over it.
        if self.skin.installed() {
            let help = self.of_place(&places::HELP);
            let right = self.board.place([0.425, 0.6867, 1.0, 1.0]);
            self.skin.wide(
                frame,
                &self.board,
                (GAME, MAIN_RIGHT),
                (right[0], right[1]),
                self.beyond(),
                FELT_COLUMNS,
                Some(help.y - self.art(6.0)),
            );
        }
    }

    fn arrow(&self, frame: &mut Frame, roll: Roll, by: i32, down: bool) -> bool {
        self.draw_arrow(frame, roll, by > 0, down);
        true
    }

    /// The list of stations or trains, under its rows; tall, it stands over the
    /// world.
    fn draw_list(&self, frame: &mut Frame) {
        if self.tall() {
            let room = self.of_place(&places::TALL);
            if !self.game_image(frame, FELT_SHEET, room) {
                fill(frame, room, FELT);
            }
            edge(frame, room, WOOD_EDGE);
        }
        self.draw_bar(frame, Roll::Rows);
        if let Some(tab) = self.expand_tab() {
            self.skin
                .image(frame, &self.board, (GAME, EXPAND_TAB), (tab.x, tab.y), None);
        }
        let words = match self.showing() {
            Pane::Industries => self.railway.no_industries.as_deref().unwrap_or_default(),
            Pane::Market => self.no_works(),
            Pane::Trains => "You have no train yet. Buy one with the train hammer.",
            _ => "You have no station yet. Build one with the station hammer.",
        };
        if self.listed() == 0 {
            let pane = self.pane();
            // Under the headings.
            let over = self.over_rows();
            let room = Rect {
                y: pane.y + over,
                h: pane.h - over,
                ..pane
            };
            self.paragraphs(frame, room, &[(words.to_string(), MUTED)]);
        }
    }

    /// One locomotive on sale: its name and its price, the chosen one marked.
    fn draw_engine_row(&self, frame: &mut Frame, index: usize, r: Rect, look: Look) {
        let Some(engine) = self.railway.engines.get(index) else {
            return;
        };
        if look.active {
            wash(frame, r, CHOSEN_EDGE, 90);
            edge(frame, r, CHOSEN_EDGE);
        } else if look.hovered {
            wash(frame, r, CHOSEN_EDGE, 30);
        }
        let ink = if look.active { NOTE } else { INK };
        let pad = self.art(12.0);
        let y = r.y + (r.h - self.skin.line(&self.board, Face::Body)) / 2;
        let price = engine.price.clone().unwrap_or_default();
        let w = self.skin.width(&self.board, Face::Body, &price);
        let right = r.right() - pad - w;
        let mut write = |words: &str, x: i64, ink: Rgb, limit: i64| {
            self.skin
                .write(frame, &self.board, Face::Body, words, (x, y), ink, limit);
        };
        write(&engine.title, r.x + pad, ink, right - pad);
        let ink = if engine.payable { ink } else { REFUSED };
        write(&price, right, ink, r.right());
    }

    /// A row of a list: its name over what there is to say of it.
    pub(super) fn draw_row(&self, frame: &mut Frame, r: Rect, look: Look, words: [String; 2]) {
        self.draw_row_after(frame, r, look, words, 0);
    }

    /// The same with its words so much further to the right.
    pub(super) fn draw_row_after(
        &self,
        frame: &mut Frame,
        r: Rect,
        look: Look,
        words: [String; 2],
        after: i64,
    ) {
        if look.active {
            wash(frame, r, CHOSEN_EDGE, 50);
            edge(frame, r, CHOSEN_EDGE);
        } else {
            text::rect(frame, r.x, r.bottom(), r.w, 1, WOOD);
        }
        if look.hovered {
            wash(frame, r, [255, 250, 220], 30);
        }
        let line = self.skin.line(&self.board, Face::Body);
        let x = r.x + self.art(12.0) + after;
        for (index, (words, ink)) in words.into_iter().zip([INK, MUTED]).enumerate() {
            let at = (x, r.y + self.art(3.0) + index as i64 * line);
            self.skin
                .write(frame, &self.board, Face::Body, &words, at, ink, r.right());
        }
    }

    /// The words of the cargo sheet that fit: its rows, how many are left out,
    /// and the lines of its foot.
    fn cargo_words(&self, sheet: &CargoSheet) -> (usize, Vec<String>) {
        let room = self.pane();
        // Clear of the scrollbar, which a longer table has.
        let wide = self.goods_part(sheet, room).w - self.art(16.0) - self.art(56.0);
        let line = self.skin.line(&self.board, Face::Body).max(1);
        let foot = self.skin.wrap(&self.board, Face::Body, &sheet.foot, wide);
        // Under the guide bar, and clear of the middle of the view.
        let bare = sheet.larger.is_empty() && sheet.station.is_none();
        let buttons = self.art(if bare { 0.0 } else { 44.0 });
        let high = (room.y - self.viewport.y) * 3 / 5 - buttons;
        let lines = (high / line - 1).max(2) as usize;
        let foot: Vec<String> = foot.into_iter().take(lines / 2).collect();
        (sheet.rows.len().min(lines - foot.len()), foot)
    }

    /// The left part of a train's sheet, which has its goods, or all of a station's.
    pub(super) fn goods_part(&self, sheet: &CargoSheet, r: Rect) -> Rect {
        match sheet.record {
            Some(_) => Rect {
                w: r.w * 11 / 20,
                ..r
            },
            None => r,
        }
    }

    /// How many rows of the table over the pane fit.
    pub(super) fn table_rows(&self) -> usize {
        let sheet = self.cargo_sheet();
        sheet.map_or(0, |sheet| self.cargo_words(sheet).0)
    }

    /// Where the cargo sheet is: over the world, on the pane.
    pub fn cargo_rect(&self) -> Option<Rect> {
        let sheet = self.cargo_sheet()?;
        let (rows, foot) = self.cargo_words(sheet);
        let line = self.skin.line(&self.board, Face::Body);
        let bare = sheet.larger.is_empty() && sheet.station.is_none();
        let buttons = self.art(if bare { 0.0 } else { 44.0 });
        /// The lines that what a train came to takes.
        const RECORD: usize = 7;
        let least = sheet.record.as_ref();
        let least = least.map_or(0, |record| RECORD + usize::from(record.ever.is_some()));
        let lines = (1 + rows + foot.len()).max(least);
        let h = lines as i64 * line + self.art(24.0) + buttons;
        let [_, bottom, ..] = self.board.place([0.0, 0.664, 0.0, 0.0]);
        let pane = self.pane();
        Some(Rect {
            y: bottom - h,
            h,
            ..pane
        })
    }

    /// A table of cargo: its name, the loads, the worth of one, and where it
    /// pays more.
    fn draw_cargo(&self, frame: &mut Frame) {
        let (Some(sheet), Some(r)) = (self.cargo_sheet(), self.cargo_rect()) else {
            return;
        };
        if !self.game_image(frame, FELT_SHEET, r) {
            fill(frame, r, FELT);
        }
        edge(frame, r, WOOD_EDGE);
        let (rows, foot) = self.cargo_words(sheet);
        let line = self.skin.line(&self.board, Face::Body);
        let left = r.x + self.art(16.0);
        let mut y = r.y + self.art(12.0);
        let write = |frame: &mut Frame, words: &str, x: i64, y: i64, ink: Rgb| {
            let limit = r.right() - self.art(8.0);
            self.skin
                .write(frame, &self.board, Face::Body, words, (x, y), ink, limit);
        };
        write(frame, &sheet.title, left, y, NOTE);
        y += line;
        let first = self.table_first(rows);
        for [cargo, loads, price, more] in &sheet.rows[first..first + rows] {
            let picture = (self.skin).cargo(frame, &self.board, Some(cargo), (left, y), line);
            // The names begin below each other, also one without a picture.
            let own = picture.max(self.skin.cargo_width(&self.board, None));
            let gap = if own > 0 { self.art(8.0) } else { 0 };
            write(frame, cargo, left + own + gap, y, INK);
            // The figures end below each other.
            let ends = match sheet.record {
                Some(_) => [0.34, 0.50],
                None => [0.30, 0.46],
            };
            for (words, end) in [loads, price].into_iter().zip(ends) {
                let w = self.skin.width(&self.board, Face::Body, words);
                write(frame, words, r.x + (r.w as f64 * end) as i64 - w, y, INK);
            }
            // Of a train it says what the title does.
            if sheet.record.is_none() {
                write(frame, more, r.x + r.w / 2, y, MUTED);
            }
            y += line;
        }
        for words in &foot {
            write(frame, words, left, y, MUTED);
            y += line;
        }
        if let Some(record) = &sheet.record {
            let x = self.goods_part(sheet, r).right();
            let pad = self.art(12.0);
            text::rect(frame, x, r.y + pad, 1, r.h - 2 * pad, WOOD_EDGE);
            let room = Rect {
                x: x + pad,
                y: r.y + pad,
                w: r.right() - x - 2 * pad - self.art(4.0),
                h: r.h - 2 * pad,
            };
            self.draw_record(frame, record, room);
        }
    }

    /// The offer of the rights the chosen tool was refused for.
    fn draw_wanted(&self, frame: &mut Frame, state: &ChromeState) {
        let (Some(one), Some(r), Some(button)) =
            (self.wanted(), self.wanted_rect(), self.wanted_button())
        else {
            return;
        };
        if !self.game_image(frame, FELT_SHEET, r) {
            fill(frame, r, FELT);
        }
        edge(frame, r, WOOD_EDGE);
        let words = match &one.price {
            Some(price) => format!("You have no rights in {}. They cost {price}.", one.name),
            None => format!("You have no rights in {}. They are free here.", one.name),
        };
        let line = self.skin.line(&self.board, Face::Body);
        let at = (r.x + self.art(16.0), r.y + (r.h - line) / 2);
        let limit = button.rect.x - self.art(8.0);
        self.skin
            .write(frame, &self.board, Face::Body, &words, at, NOTE, limit);
        let look = self.look(button.control, state);
        self.button(frame, &button, look);
    }

    /// Where the active service is told, beside the button for its priority.
    fn told_room(&self) -> Rect {
        let room = self.service_room();
        let button = (self.railway.owned).and_then(|id| self.priority_button(id, room));
        let before = button.map_or(0, |_| self.art(36.0));
        Rect {
            x: room.x + before,
            w: room.w - before,
            ..room
        }
    }

    /// Which stops of a long way are shown: so many, with the one it goes to among them.
    fn stops_shown(&self) -> std::ops::Range<usize> {
        const MOST: usize = 5;
        let route = &self.railway.route;
        let bound = route.iter().position(|stop| stop.current).unwrap_or(0);
        let first = bound
            .saturating_sub(1)
            .min(route.len().saturating_sub(MOST));
        first..route.len().min(first + MOST)
    }

    /// The active service: the train and what it is doing, its stops in order, each with room
    /// for its arrow, and what else is to be said, as far as there is room; and which of the
    /// lines are the stops.
    fn service_lines(&self) -> (Vec<(String, Rgb)>, std::ops::Range<usize>) {
        let railway = &self.railway;
        let mut lines = Vec::new();
        let mut stops = 0..0;
        match (&railway.status, railway.owned) {
            (Some(status), _) => {
                lines.push((status.clone(), NOTE));
                let shown = self.stops_shown();
                stops = lines.len()..lines.len() + shown.len();
                for index in shown {
                    let stop = &railway.route[index];
                    let ink = if stop.current { INK } else { MUTED };
                    lines.push((format!("{}) {}", index + 1, stop.name), ink));
                }
                lines.push((railway.consist.clone(), MUTED));
                lines.extend(railway.pace.iter().map(|pace| (pace.clone(), INK)));
                lines.extend(railway.takes.iter().map(|takes| (takes.clone(), INK)));
                lines.extend(railway.earnings.iter().map(|line| (line.clone(), INK)));
                if railway.following {
                    lines.push(("The view follows it.".to_string(), KEPT));
                }
            }
            (None, Some(train)) => {
                lines.push((format!("Train {train} is yours"), NOTE));
                lines.push((railway.consist.clone(), MUTED));
                lines.push(("It has no route: give it new stops.".to_string(), INK));
            }
            (None, None) => lines.push((
                "You have no train yet. Buy one with the train hammer.".to_string(),
                MUTED,
            )),
        }
        (lines, stops)
    }

    /// How large the arrow before a stop is: as high as a line.
    fn heading_size(&self) -> (i64, i64) {
        let h = self.skin.line(&self.board, Face::Body) - self.art(4.0);
        (h * 3 / 2, h)
    }

    /// The rows of that on the pane, as far as there is room: where each is, and which stop it
    /// is of. A stop has one row, behind its arrow.
    fn service_rows(&self) -> Vec<(Rect, String, Rgb, Option<usize>)> {
        let (lines, stops) = self.service_lines();
        let room = self.told_room();
        let line = self.skin.line(&self.board, Face::Body);
        let pad = self.art(16.0);
        let behind = self.heading_size().0 + self.art(8.0);
        let first = self.stops_shown().start;
        let mut row = Rect {
            x: room.x + pad,
            y: room.y + self.art(6.0),
            w: room.w - 2 * pad,
            h: line,
        };
        let mut rows = Vec::new();
        for (nth, (words, ink)) in lines.into_iter().enumerate() {
            let stop = stops.contains(&nth).then(|| first + nth - stops.start);
            let broken = match stop {
                Some(_) => {
                    let wide = row.w - behind;
                    let short = self.skin.cut_short(&self.board, Face::Body, &words, wide);
                    vec![short.into_owned()]
                }
                None => self.skin.wrap(&self.board, Face::Body, &words, row.w),
            };
            for words in broken {
                if row.bottom() > room.bottom() {
                    return rows;
                }
                rows.push((row, words, ink, stop));
                row.y += line;
            }
        }
        rows
    }

    /// The arrows before the stops of the train that is looked at, as in the original: a click
    /// sends it there at once.
    pub(super) fn heading_buttons(&self) -> Vec<Placed> {
        let (w, h) = self.heading_size();
        let rows = self.service_rows().into_iter();
        rows.filter_map(|(row, _, _, stop)| {
            Some(Placed {
                control: Control::HeadFor(stop?),
                rect: Rect {
                    y: row.y + (row.h - h) / 2,
                    w,
                    h,
                    ..row
                },
                label: String::new(),
            })
        })
        .collect()
    }

    /// The arrow of a stop: green where the train goes, grey before the others.
    fn draw_way(&self, frame: &mut Frame, stop: usize, r: Rect, look: Look) {
        const ARROWS: &str = "TrainDetail.imb";
        let bound = self.railway.route.get(stop).is_some_and(|one| one.current);
        let picture = (ARROWS, usize::from(!bound));
        let (at, size) = ((r.x, r.y), Some((r.w, r.h)));
        if !self.skin.image(frame, &self.board, picture, at, size) {
            let words = if bound { ">" } else { "-" };
            self.centred(
                frame,
                Face::Body,
                words,
                r,
                if bound { KEPT } else { MUTED },
            );
        }
        if look.hovered && !bound {
            wash(frame, r, KEPT, 110);
        }
    }

    /// The active service, the current stop marked by its arrow. A new draft is never shown
    /// here.
    fn draw_service(&self, frame: &mut Frame) {
        let railway = &self.railway;
        let room = self.told_room();
        let (lines, _) = self.service_lines();
        // The star of a train that set a record, at the end of its first line.
        let trains = railway.trains.iter();
        let mut famous = trains.filter(|train| Some(train.id) == railway.owned);
        if let (Some(train), Some((words, _))) = (famous.next(), lines.first()) {
            let line = self.skin.line(&self.board, Face::Body);
            let wide = self.skin.width(&self.board, Face::Body, words) + self.art(8.0);
            let at = Rect {
                x: (room.x + wide).min(room.right() - line),
                h: line,
                ..room
            };
            self.draw_star(frame, train, at);
        }
        for (row, words, ink, stop) in self.service_rows() {
            let behind = stop.map_or(0, |_| self.heading_size().0 + self.art(8.0));
            let (at, end) = ((row.x + behind, row.y), room.right());
            self.skin
                .write(frame, &self.board, Face::Body, &words, at, ink, end);
        }
        // Also where they are no buttons: with one train, and for one who watches.
        for placed in self.heading_buttons() {
            if let Control::HeadFor(stop) = placed.control {
                self.draw_way(frame, stop, placed.rect, Look::default());
            }
        }
    }

    /// The station's dial: its axis as the view shows it, its front end
    /// marked.
    fn draw_dial(&self, frame: &mut Frame, state: &ChromeState) {
        let dial = self.of_place(&places::DIAL);
        if !self.skin.installed() {
            fill(frame, dial, GLASS);
            edge(frame, dial, BRASS);
        }
        let Some((dx, dy)) = state.needle else {
            return;
        };
        let length = dx.hypot(dy).max(1e-9);
        let radius = dial.h.min(dial.w) as f64 * 0.36;
        let (dx, dy) = (dx / length * radius, dy / length * radius);
        let (cx, cy) = dial.centre();
        let at = |t: f64, side: f64| {
            (
                (cx + dx * t - dy / radius * side).round() as i64,
                (cy + dy * t + dx / radius * side).round() as i64,
            )
        };
        for side in -2..=2 {
            let side = f64::from(side) * 0.6;
            line(frame, dial, at(-1.0, side), at(1.0, side), STATION);
        }
        for side in [-1.0, 1.0] {
            line(
                frame,
                dial,
                at(1.0, 0.0),
                at(0.62, side * radius * 0.3),
                STATION,
            );
        }
    }

    /// The objective's pane: what is asked for, by when, and what of it is
    /// done.
    fn draw_objective(&self, frame: &mut Frame, state: &ChromeState) {
        let room = self.words_rect();
        let step = self.skin.line(&self.board, Face::Body);
        let mut y = room.y;
        let edge = room.right();
        let mut write = |frame: &mut Frame, words: &str, x: i64, ink: Rgb, limit: i64| {
            self.skin
                .write(frame, &self.board, Face::Body, words, (x, y), ink, limit);
            y += step;
            y - step
        };
        let Some(objective) = &state.objective else {
            if self.railway.sandbox.is_some() {
                let free = "A sandbox: build and run as you like, for nothing costs anything.";
                write(frame, free, room.x, INK, edge);
                let none = "The map asks for nothing, and there is no medal to win.";
                write(frame, none, room.x, MUTED, edge);
                return;
            }
            write(
                frame,
                "No objective: build and run as you like.",
                room.x,
                INK,
                edge,
            );
            return;
        };
        let title = match &state.scenario {
            // "Go West!" stops itself.
            Some(name) if name.ends_with(['!', '?', '.']) => format!("{name} {objective}."),
            Some(name) => format!("{name}. {objective}."),
            None => objective.clone(),
        };
        // The steps below have what a long one leaves out.
        let title = (self.skin).cut_short(&self.board, Face::Body, &title, edge - room.x);
        write(frame, &title, room.x, INK, edge);
        // A medal's line may go on to say what it takes: the steps do.
        let short: Vec<&str> = state
            .medals
            .iter()
            .map(|medal| medal.split(':').next().unwrap_or(medal))
            .collect();
        let lost = state.lost.map(|year| format!(", lost in {year}"));
        let lost = lost.unwrap_or_default();
        let mut medals = short.join(", ") + &lost;
        if self.skin.width(&self.board, Face::Body, &medals) > room.w {
            // Their dates alone: the steps have the amounts of the best one
            // within reach, and the briefing has them all.
            let dates = short.iter().map(|medal| medal.split(',').next());
            medals = dates.flatten().collect::<Vec<_>>().join(", ") + &lost;
        }
        write(frame, &medals, room.x, MUTED, edge);
        let mut steps: Vec<(String, bool)> = self
            .towns
            .iter()
            .zip(&state.guide.served)
            .map(|(town, served)| {
                let words = if *served {
                    format!("{} has a station", town.name)
                } else {
                    format!("{} needs a station", town.name)
                };
                (words, *served)
            })
            .collect();
        if state.steps.is_empty() {
            steps.push(if state.guide.joined {
                ("Track joins them".to_string(), true)
            } else {
                ("Track does not join them yet".to_string(), false)
            });
            steps.push(match (state.guide.train, state.guide.running) {
                (_, true) => ("Your train has its route".to_string(), true),
                (true, false) => ("Your train needs a route".to_string(), false),
                (false, _) => ("You have no train yet".to_string(), false),
            });
        } else {
            steps = state.steps.clone();
        }
        // Four rows have room over the buttons. A click on one finds it by its place.
        if steps.len() > ROOM_FOR_STEPS {
            let more = steps.split_off(ROOM_FOR_STEPS - 1);
            let words = format!("and {} more", more.len());
            steps.push((words, more.iter().all(|(_, done)| *done)));
        }
        let indent = self.art(36.0);
        // A long list stands in two columns.
        let columns = if steps.len() > 4 { 2 } else { 1 };
        for (line, row) in steps.chunks(columns).enumerate() {
            let mut at = 0;
            for (column, (words, done)) in row.iter().enumerate() {
                let x = room.x + column as i64 * room.w / columns as i64;
                let find = self.of_condition(line * columns + column);
                let ink = match (self.hover == Some(find), *done) {
                    (true, _) => NOTE,
                    (false, true) => INK,
                    (false, false) => MUTED,
                };
                if column == 0 {
                    let limit = room.x + room.w / columns as i64;
                    at = write(frame, words, x + indent, ink, limit);
                } else {
                    let limit = room.right();
                    let place = (x + indent, at);
                    let face = Face::Body;
                    self.skin
                        .write(frame, &self.board, face, words, place, ink, limit);
                }
                self.lamp(frame, x + indent / 2, at + step / 2, *done);
                let wide = self.skin.width(&self.board, Face::Body, words);
                let mut end = x + indent + wide + self.art(8.0);
                let limit = room.x + (column as i64 + 1) * room.w / columns as i64;
                for cargo in self.skin.cargoes_in(words) {
                    if end + self.skin.cargo_width(&self.board, Some(cargo)) <= limit {
                        end += self
                            .skin
                            .cargo(frame, &self.board, Some(cargo), (end, at), step);
                        end += self.art(6.0);
                    }
                }
                if self.rect_of(find).is_some() {
                    // Underlined, as what leads somewhere is.
                    let wide = self.skin.width(&self.board, Face::Body, words);
                    let wide = wide.min(room.w / columns as i64 - indent);
                    text::rect(frame, x + indent, at + step - 2, wide, 1, WOOD_EDGE);
                }
            }
        }
        if let Some(outcome) = &state.outcome {
            write(frame, &format!("Outcome: {outcome}"), room.x, NOTE, edge);
        }
    }

    /// The help strip: what the pointer is over, else what the last action
    /// came to, else what the tool or the file menu says.
    fn draw_help(&self, frame: &mut Frame, state: &ChromeState) {
        let strip = self.of_place(&places::HELP);
        let quiet = self.hover.is_none_or(|over| over == Control::Fold(false));
        if self.folds() && quiet {
            self.draw_asked(frame, state, strip);
            return;
        }
        if self.on_radar && self.hover.is_none() {
            self.draw_legend(frame, strip);
            return;
        }
        let (title, words) = self.help_text(state);
        let step = self.skin.line(&self.board, Face::Body);
        let step = step.min(strip.h / 2);
        for (index, (line, ink)) in [title, words].into_iter().enumerate() {
            let row = Rect {
                y: strip.y + index as i64 * step,
                h: step,
                ..strip
            };
            self.centred(frame, Face::Body, &line, row, ink);
        }
    }

    /// What is asked for on one line: the scenario, and each condition with its lamp, as many
    /// as there is room for.
    fn draw_asked(&self, frame: &mut Frame, state: &ChromeState, strip: Rect) {
        let face = Face::Body;
        let (lamp, gap) = (self.art(30.0), self.art(26.0));
        let wide = |words: &str| self.skin.width(&self.board, face, words);
        let mut name = state.scenario.clone().unwrap_or_default();
        // The best medal and its year, where it has one.
        // else the first year another one names, for it is decided then.
        let short = |medal: &String| {
            let words = medal.split([',', ':']).next().unwrap_or_default();
            words.to_lowercase()
        };
        let dated = |words: &String| words.chars().any(|letter| letter.is_ascii_digit());
        if let Some(best) = state.medals.first().map(short) {
            let other = state.medals.iter().map(short).find(dated);
            let other = other.filter(|_| !dated(&best));
            name = format!("{name}, {best}");
            name.extend(other.map(|words| format!(", {words}")));
        }
        let mut steps: Vec<(String, bool)> = state.steps.clone();
        if steps.is_empty() {
            steps.extend(state.objective.iter().map(|words| (words.clone(), false)));
        }
        let of = |step: &(String, bool)| gap + lamp + wide(&step.0);
        let all = |steps: &[(String, bool)]| wide(&name) + steps.iter().map(of).sum::<i64>();
        while steps.len() > 1 && all(&steps) > strip.w {
            // What is done can be left out first.
            let done = steps.iter().rposition(|(_, done)| *done);
            steps.remove(done.unwrap_or(steps.len() - 1));
        }
        let line = self.skin.line(&self.board, face);
        let (mut x, y) = (
            strip.x + ((strip.w - all(&steps)) / 2).max(0),
            strip.y + (strip.h - line) / 2,
        );
        let over = self.hover == Some(Control::Fold(false));
        let write = |frame: &mut Frame, words: &str, x: i64, ink: Rgb| {
            let limit = strip.right();
            self.skin
                .write(frame, &self.board, face, words, (x, y), ink, limit);
        };
        write(frame, &name, x, NOTE);
        x += wide(&name);
        for (words, done) in &steps {
            x += gap;
            self.lamp(frame, x + lamp / 2 - self.art(4.0), y + line / 2, *done);
            x += lamp;
            let ink = if over || *done { INK } else { HELP_INK };
            write(frame, words, x, ink);
            x += wide(words);
        }
    }

    /// What the colours of the radar stand for, each word in its own.
    pub(super) fn legend() -> [Vec<(&'static str, Rgb)>; 2] {
        [
            vec![
                ("Yours:", INK),
                ("track,", TRACK_IN_WORDS),
                ("stations,", STATION),
                ("industry,", OWN_WORKS),
                ("trains.", TRAIN),
                ("Other companies.", RIVALS_IN_WORDS),
                ("Towns.", TOWN),
            ],
            vec![("Click the map to look there.", HELP_INK)],
        ]
    }

    fn draw_legend(&self, frame: &mut Frame, strip: Rect) {
        let step = self.skin.line(&self.board, Face::Body).min(strip.h / 2);
        let gap = self.art(6.0);
        for (index, row) in Self::legend().into_iter().enumerate() {
            let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
            let all: i64 = row.iter().map(|(words, _)| wide(words) + gap).sum();
            let mut x = strip.x + ((strip.w - all + gap) / 2).max(0);
            let y = strip.y + index as i64 * step;
            for (words, ink) in row {
                let limit = strip.right();
                self.skin
                    .write(frame, &self.board, Face::Body, words, (x, y), ink, limit);
                x += wide(words) + gap;
            }
        }
    }

    /// The help strip's first line.
    pub fn help_title(&self, state: &ChromeState) -> String {
        self.help_text(state).0 .0
    }

    /// The help strip's two lines and their inks.
    pub(super) fn help_text(&self, state: &ChromeState) -> ((String, Rgb), (String, Rgb)) {
        let line =
            |title: &str, words: &str| ((title.to_string(), INK), (words.to_string(), HELP_INK));
        // What went wrong with a save is said while the pointer is still on
        // the button that asked for it.
        let failed = self.file
            && matches!(
                self.hover,
                Some(Control::Save | Control::Reopen | Control::Quit)
            )
            && state
                .files
                .as_ref()
                .is_some_and(|files| files.status.is_some() && !files.ok);
        if let Some(control) = self.hover.filter(|_| !failed) {
            let (title, words) = places::help(control);
            if let Control::AskRights(id) = control {
                let name = self.sale(id).map_or(title, |one| &one.name);
                return line(&format!("Rights in {name}"), words);
            }
            if control == Control::SortRows(super::lists::STORES) && self.showing() == Pane::Trains
            {
                let words = "Click to see first who lacks most. The gauges are in this order.";
                return line("Oil, water and sand of each train", words);
            }
            if let Some((title, words)) = self.sort_help(control) {
                return line(title, words);
            }
            let told = match control {
                Control::Train(id) => self.train_told(id),
                Control::Priority(id) => self.priority_told(id),
                Control::Station(id) => self.station_told(id),
                Control::Plan(what) => self.plan_told(what),
                Control::Works(works) => self.works_told(works),
                Control::PickIndustry(index) => self.type_told(index),
                _ => None,
            };
            if let Some((title, words)) = told {
                return line(&title, &words);
            }
            if let Control::AddStop(id) = control {
                let mut stations = self.railway.stations.iter();
                let goods = stations
                    .find(|one| one.id == id)
                    .and_then(|one| one.goods.as_ref());
                let words = match goods.map(String::as_str) {
                    None => words.to_string(),
                    Some("") => format!("No goods lie there. {words}"),
                    Some(goods) => {
                        // What there is most of comes first; the strip has room for some.
                        let mut all = goods.split(", ");
                        let some: Vec<&str> = all.by_ref().take(MOST_GOODS).collect();
                        let more = if all.next().is_some() {
                            " and more"
                        } else {
                            ""
                        };
                        format!("There: {}{more}. {words}", some.join(", "))
                    }
                };
                let words = match self.railway.owner(id) {
                    Some(owner) => format!("It belongs to the {owner}. {words}"),
                    None => words,
                };
                return line(&self.railway.name(id), &words);
            }
            if let Control::Station(id) = control {
                return line(&self.railway.name(id), words);
            }
            if let Control::Focus(index) = control {
                if let Some(town) = self.towns.get(index) {
                    return line(&format!("Find {}", town.name), words);
                }
            }
            if let (Control::FindNext, Some(town)) = (control, &self.next_town) {
                return line(&format!("Find {town}"), words);
            }
            // The original's own name for what is the original's.
            // Its train window has one button for Buy, and none for what it is here once
            // the train is bought.
            let own = places::original(control)
                .filter(|_| !matches!(control, Control::Dispatch | Control::PickTrain))
                .and_then(|place| self.skin.help(place.window, place.id))
                .and_then(|help| help.lines().next().map(str::to_string))
                .filter(|name| name.len() <= 60);
            return line(own.as_deref().unwrap_or(title), words);
        }
        if let Some(files) = state.files.as_ref().filter(|_| self.file) {
            let status = files.status.clone().unwrap_or_default();
            let ink = if files.ok || files.status.is_none() {
                KEPT
            } else {
                REFUSED
            };
            let words = state.message.clone().unwrap_or_else(|| {
                let edition = edition::name(files.profile);
                let by = match (files.profile, files.community) {
                    (rt3_kit::profile::Profile::Vanilla105, _) => "",
                    (_, Some(1)) => ", with two of its rules",
                    (_, Some(2)) => ", with four of its rules",
                    (_, Some(3)) => ", with five of its rules",
                    (_, Some(4)) => ", with six of its rules",
                    (_, Some(_)) => ", with seven of its rules",
                    (_, None) => ", by the rules of 1.05",
                };
                format!("{edition}{by}. This railway is kept in {}.", files.kept_in)
            });
            return ((status, ink), (words, HELP_INK));
        }
        if let Some(message) = &state.message {
            let place = state.territory.clone().unwrap_or_default();
            return ((place, INK), (message.clone(), NOTE));
        }
        if let Some(notice) = &self.activity.notice {
            let next = self.activity.next.clone().unwrap_or_default();
            return (
                (format!("Cannot build: {notice}"), REFUSED),
                (next, HELP_INK),
            );
        }
        // The territory under the pointer, which the original names in this strip.
        let line = |title: &str, words: &str| match &state.territory {
            Some(territory) if title.is_empty() => line(territory, words),
            Some(territory) => line(&format!("{title}: {territory}"), words),
            None => line(title, words),
        };
        match self.showing() {
            Pane::Stations => return line("Your stations", "Click a row to go to that station."),
            Pane::Industries => {
                return line("Build industry", "Click a row, and then the place for it.")
            }
            Pane::Market if self.works_page == WorksPage::Own => return line(
                "Your industry",
                "Worth is what buying it would cost now; a sale brings half of what you paid. Yours have green coins. Click a row to go there.",
            ),
            Pane::Market => return line(
                "Industry for sale",
                "Each has a coin on the map. What you can pay comes first. Click a row to go there.",
            ),
            Pane::Trains => {
                let (title, words) = self.trains_help();
                return line(title, words);
            }
            Pane::Companies => return line(
                "Companies",
                "Click a row to see what that company has, owes and earns.",
            ),
            Pane::CargoMap => {
                let (name, words) = state.cargo_here.clone().unwrap_or_default();
                return line(&name, &words);
            }
            Pane::Service => {
                return line(
                    "Your train",
                    "Find moves the view to it. Follow keeps it in view.",
                )
            }
            _ => {}
        }
        match self.tool {
            Tool::Select if state.paused && self.watching.is_none() => line(
                "",
                "The clock is paused: P or a lamp runs it. Drag to move the map, turn the wheel to zoom.",
            ),
            Tool::Select => line("", "Drag to move the map, turn the wheel to zoom. Point at a button to read what it does."),
            Tool::Station if self.railway.siting => line(
                "Build industry",
                "Click where it is to stand. You are asked before you pay. The dial turns it.",
            ),
            Tool::Station if self.railway.placing.is_some() => line(
                "Build beside the track",
                "Click on your track. A ring marks where the guide wants one. Trains that need it stop there.",
            ),
            Tool::Station => line("Build station", "Click to build here, or beside your track. Click the dial to turn the station."),
            Tool::Track if self.railway.taking => line(
                "Bulldoze",
                "Click what is to go, or drag along track. You are asked before anything goes.",
            ),
            Tool::Track if self.railway.laying.double => line(
                "Lay double track",
                "Drag for a new line. Click a line of yours, or drag along it, for a second track.",
            ),
            Tool::Track if self.railway.laying.electric => line(
                "Lay electric track",
                "Drag for a new line. Click a line of yours, or drag along it, to hang a wire over it.",
            ),
            Tool::Track => line("Lay track", "Drag from your track or a station, and let go to lay it. Esc gives up."),
            Tool::Train if self.railway.replacing.is_some() => {
                line("Another locomotive", "Choose one from the list, then Replace.")
            }
            Tool::Train => line("Your train", "Buy it, choose two stops, then Dispatch."),
        }
    }

    /// Why the site under the pointer is refused, beside the pointer (P3).
    fn draw_pointer_note(&self, frame: &mut Frame) {
        let Some(rect) = self.pointer_note_rect() else {
            return;
        };
        let line = self.skin.line(&self.board, Face::Body);
        let pad = self.art(8.0);
        wash(frame, rect, [16, 10, 8], 190);
        // A note of what the pointer is on, or of what a drag comes to, refuses nothing.
        let refused = self.activity.notice.is_some();
        edge(frame, rect, if refused { REFUSED } else { BRASS });
        for (index, (words, ink)) in self.pointer_note().iter().enumerate() {
            let at = (rect.x + pad, rect.y + pad + index as i64 * line);
            self.skin.write(
                frame,
                &self.board,
                Face::Body,
                words,
                at,
                *ink,
                rect.right(),
            );
        }
    }

    /// The note's lines: the reason, then the remedy.
    fn pointer_note(&self) -> Vec<(String, Rgb)> {
        let Some(notice) = &self.activity.notice else {
            let mut lines = self.activity.hint.iter().chain(&self.activity.note);
            let first = self.activity.hint.is_none();
            let first = lines
                .next()
                .map(|line| (line.clone(), if first { NOTE } else { INK }));
            let rest = lines.map(|line| (line.clone(), INK));
            return first.into_iter().chain(rest).collect();
        };
        let room = self.art(420.0);
        let mut lines: Vec<(String, Rgb)> = self
            .skin
            .wrap(&self.board, Face::Body, &format!("X  {notice}"), room)
            .into_iter()
            .map(|line| (line, REFUSED))
            .collect();
        if let Some(next) = &self.activity.next {
            lines.extend(
                self.skin
                    .wrap(&self.board, Face::Body, next, room)
                    .into_iter()
                    .map(|line| (line, INK)),
            );
        }
        lines
    }

    /// Where the note about a refused site stands: beside the pointer and
    /// whole inside the world's view. `None` while nothing is refused
    /// there or the pointer is not over the world.
    pub fn pointer_note_rect(&self) -> Option<Rect> {
        let (x, y) = self.previous.position?;
        let (px, py) = (f64::from(x), f64::from(y));
        if self.captured || self.region_at(px, py).is_some() {
            return None;
        }
        let lines = self.pointer_note();
        if lines.is_empty() {
            return None;
        }
        let pad = self.art(8.0);
        let w = lines
            .iter()
            .map(|(line, _)| self.skin.width(&self.board, Face::Body, line))
            .max()?
            + 2 * pad;
        let h = lines.len() as i64 * self.skin.line(&self.board, Face::Body) + 2 * pad;
        let v = self.viewport;
        let away = self.art(36.0);
        let (x, y) = (px as i64, py as i64);
        let left = if x + away + w <= v.right() {
            x + away
        } else {
            x - away - w
        };
        let top = if y - away - h >= v.y {
            y - away - h
        } else {
            y + away
        };
        Some(Rect {
            x: left.clamp(v.x, (v.right() - w).max(v.x)),
            y: top.clamp(v.y, (v.bottom() - h).max(v.y)),
            w,
            h,
        })
    }

    /// The lines of the banner over the world and the strip they stand on, in the middle of
    /// what the log leaves of the world.
    fn banner_lines(&self) -> Option<(Vec<String>, Rect)> {
        let words = self.banner()?;
        let v = self.viewport;
        let pad = self.art(14.0);
        let beside = self.log_rect().or(self.plan_rect());
        let end = beside.map_or(v.right(), |panel| panel.x);
        let face = Face::Large;
        let room = end - v.x - 4 * pad;
        let lines = self.skin.wrap(&self.board, face, words, room);
        let wide = lines
            .iter()
            .map(|line| self.skin.width(&self.board, face, line));
        let w = wide.max()? + 2 * pad;
        let rect = Rect {
            x: v.x + (end - v.x - w) / 2,
            y: v.y + v.h / 5,
            w,
            h: lines.len() as i64 * self.skin.line(&self.board, face) + pad,
        };
        Some((lines, rect))
    }

    /// Where the banner stands, while there is one.
    pub fn banner_rect(&self) -> Option<Rect> {
        self.banner_lines().map(|(_, rect)| rect)
    }

    /// What the clock or the file menu just did, for a moment, over the
    /// world (U2).
    fn draw_banner(&self, frame: &mut Frame) {
        let Some((lines, rect)) = self.banner_lines() else {
            return;
        };
        shade(frame, rect);
        let h = self.skin.line(&self.board, Face::Large);
        let mut y = rect.y + self.art(7.0);
        for line in lines {
            self.centred(frame, Face::Large, &line, Rect { y, h, ..rect }, INK);
            y += h;
        }
    }

    /// The sheets over the world: the outcome's, the briefing's, and the
    /// file menu over both.
    fn draw_sheets(&self, frame: &mut Frame, state: &ChromeState) {
        if let (Some(sheet), Some(title)) = (self.result_rect(), &self.outcome_title) {
            let ink = if title.to_lowercase().contains("lost") {
                REFUSED
            } else {
                NOTE
            };
            self.draw_frame(frame, sheet);
            let mut page = self.sheet_page(sheet);
            let large = self.skin.line(&self.board, Face::Large);
            self.centred(frame, Face::Large, title, Rect { h: large, ..page }, ink);
            page.y += large;
            page.h -= large;
            self.page(frame, page, &self.result_words(state));
        }
        self.draw_cargo_desk(frame, state);
        self.draw_bank(frame, state);
        self.draw_news(frame, state);
        if self.briefing {
            let sheet = self.briefing_rect();
            self.draw_frame(frame, sheet);
            self.page(frame, self.sheet_page(sheet), &self.briefing_words(state));
        }
        if let (Some(sheet), Some(train)) = (self.retire_rect(), self.railway.owned) {
            self.draw_frame(frame, sheet);
            let books = match &self.railway.worth {
                Some(worth) => format!(
                    "Nothing is paid back. Its {worth} leave your books, and what it carries is lost."
                ),
                None => "It goes for good, and what it carries is lost.".to_string(),
            };
            let words = match (self.retiring, &self.railway.copy) {
                (Some(super::OfTrain::Copy), Some((lines, _))) => {
                    let title = format!("Another train like train {train}?");
                    let lines = lines.iter().map(|line| (line.clone(), INK));
                    std::iter::once((title, NOTE)).chain(lines).collect()
                }
                _ => vec![(format!("Retire train {train}?"), NOTE), (books, INK)],
            };
            self.page(frame, self.sheet_page(sheet), &words);
        }
        if let (Some(sheet), Some([asks, name, empty])) = (self.name_rect(), self.name_words()) {
            self.draw_frame(frame, sheet);
            let words = [(asks, NOTE), (name, INK), (empty, MUTED)];
            self.page(frame, self.sheet_page(sheet), &words);
        }
        self.draw_novelty(frame, state);
        self.draw_founding(frame, state);
        if let Some(sheet) = self.rights_rect() {
            self.draw_frame(frame, sheet);
            self.page(frame, self.sheet_page(sheet), &self.rights_words());
        }
        if let Some(sheet) = self.industry_rect() {
            self.draw_frame(frame, sheet);
            self.page(frame, self.sheet_page(sheet), &self.industry_words());
        }
        if let (Some(sheet), Some(card)) = (self.take_rect(), &self.railway.take) {
            self.draw_frame(frame, sheet);
            self.page(frame, self.sheet_page(sheet), &take_words(card));
        }
        let sheets = self.start().into_iter().chain(self.go_on());
        let sheets = sheets.chain(self.back_to_the_campaign());
        let sheets = sheets.chain(self.take_buttons());
        let sheets = sheets.chain(self.retire_buttons());
        let sheets = sheets.chain(self.name_buttons());
        let sheets = sheets.chain(self.industry_buttons());
        for placed in sheets.chain(self.rights_buttons()) {
            let look = self.look(placed.control, state);
            self.button(frame, &placed, look);
        }
        if let Some(menu) = self.file_rect() {
            let at = (menu.x, menu.y);
            if !self
                .skin
                .image(frame, &self.board, ("FileOpt.imb", 0), at, None)
            {
                fill(frame, menu, WOOD);
                edge(frame, menu, BRASS);
            }
            let corner = (menu.x - self.board.x as i64, menu.y - self.board.y as i64);
            for control in self.file_controls() {
                if let Some(placed) = self.bound(control, corner) {
                    self.draw_control(frame, &placed, state);
                }
            }
        }
    }

    /// What the sheet about an industry says.
    pub(super) fn industry_words(&self) -> Vec<(String, Rgb)> {
        let railway = &self.railway;
        let Some(card) = railway.site.as_ref().or(railway.works.as_ref()) else {
            return Vec::new();
        };
        let asked = self.dealing && railway.site.is_none() && card.deal.is_some();
        let words: Vec<String> = if asked && self.upgrading {
            card.upgrade.clone()
        } else if asked {
            card.question.clone()
        } else {
            let title = std::iter::once(card.title.clone());
            title.chain(card.lines.iter().cloned()).collect()
        };
        let ink = |index: usize| if index == 0 { NOTE } else { INK };
        let words = words.into_iter().enumerate();
        words.map(|(index, words)| (words, ink(index))).collect()
    }

    /// What the rights' sheet says: over the list, or of the one asked about.
    pub(super) fn rights_words(&self) -> Vec<(String, Rgb)> {
        let Some(one) = self.asking.and_then(|id| self.sale(id)) else {
            return vec![("You have no rights to build here:".to_string(), NOTE)];
        };
        let cash = &self.railway.cash;
        let words = match &one.price {
            None => {
                "They are free in this game. You may then build and run trains there, for good."
                    .to_string()
            }
            Some(price) if one.payable => format!(
                "They cost {price} of your {cash}. You may then build and run trains there, for \
                 good. Nobody pays that back."
            ),
            Some(price) => {
                format!("They cost {price}, and you have {cash}. Let a train earn first.")
            }
        };
        let title = format!("Buy the rights in {}?", one.name);
        vec![(title, NOTE), (words, INK)]
    }

    /// The original's dialog frame at a sheet's rectangle: its top, its
    /// bottom, and its middle repeated between them.
    pub(super) fn draw_frame(&self, frame: &mut Frame, sheet: Rect) {
        const BAG: &str = "DefaultDialog.imb";
        let (top, bottom) = (self.art(SHEET_TOP), self.art(SHEET_BOTTOM));
        let middle = sheet.h - top - bottom;
        let across = self.skin.size(&self.board, BAG, 1).map(|(w, _)| w);
        let drawn = across.is_some_and(|w| {
            self.skin.image(
                frame,
                &self.board,
                (BAG, 1),
                (sheet.x, sheet.y + top),
                Some((w, middle)),
            )
        });
        if !drawn {
            fill(frame, sheet, WOOD);
            let page = self.sheet_page(sheet);
            fill(frame, page, FELT);
            edge(frame, sheet, BRASS);
            return;
        }
        for (index, y) in [(2, sheet.bottom() - bottom), (0, sheet.y)] {
            self.skin
                .image(frame, &self.board, (BAG, index), (sheet.x, y), None);
        }
    }

    /// How many pixels are left on a sheet's page under such paragraphs with no room
    /// between them: less than none when they do not fit.
    pub(super) fn spare(&self, page: Rect, words: &[(String, Rgb)]) -> i64 {
        let words = words.iter().filter(|(words, _)| !words.is_empty());
        let lines = words.map(|(words, _)| {
            let broken = self.skin.wrap(&self.board, Face::Body, words, page.w);
            broken.len() as i64
        });
        page.h + self.art(4.0) - lines.sum::<i64>() * self.skin.line(&self.board, Face::Body)
    }

    /// Paragraphs on a sheet, each line in its middle, as many as fit. They move closer
    /// together before a line is left out.
    pub(super) fn page(&self, frame: &mut Frame, page: Rect, words: &[(String, Rgb)]) {
        let step = self.skin.line(&self.board, Face::Body);
        let mut y = page.y;
        let gaps = words.iter().filter(|(words, _)| !words.is_empty()).count() as i64 - 1;
        let gap = (self.spare(page, words) / gaps.max(1)).clamp(0, step / 3);
        for (paragraph, ink) in words.iter().filter(|(words, _)| !words.is_empty()) {
            for line in self.skin.wrap(&self.board, Face::Body, paragraph, page.w) {
                if y + step > page.bottom() + self.art(4.0) {
                    return;
                }
                self.centred(frame, Face::Body, &line, Rect { y, h: step, ..page }, *ink);
                y += step;
            }
            y += gap;
        }
    }

    /// What stands under the outcome's title.
    fn result_words(&self, state: &ChromeState) -> Vec<(String, Rgb)> {
        let words = [self.outcome_words.clone(), state.objective.clone()];
        let words = words.map(|words| (words.unwrap_or_default(), INK));
        let medal = self.medal_words().map(|words| (words, NOTE));
        medal.into_iter().chain(words).collect()
    }

    /// How many pixels are left under them, while the sheet is shown.
    pub fn result_spare(&self, state: &ChromeState) -> Option<i64> {
        let mut page = self.sheet_page(self.result_rect()?);
        page.h -= self.skin.line(&self.board, Face::Large);
        Some(self.spare(page, &self.result_words(state)))
    }

    /// How many pixels are left on the briefing's page: less than none when a line of it
    /// is not shown.
    pub fn briefing_spare(&self, state: &ChromeState) -> i64 {
        let page = self.sheet_page(self.briefing_rect());
        self.spare(page, &self.briefing_words(state))
    }

    /// What the briefing says.
    pub fn briefing_text(&self, state: &ChromeState) -> String {
        let words = self.briefing_words(state).into_iter();
        words.map(|(words, _)| words + "\n").collect()
    }

    /// The briefing's paragraphs: the scenario's name, the objective, its
    /// deadlines, and the state of the clock with what to do next. Where the
    /// page has no room for all, the advice on the first line is left out, and
    /// then what to do next, which the bar over the world says too.
    pub(super) fn briefing_words(&self, state: &ChromeState) -> Vec<(String, Rgb)> {
        let page = self.sheet_page(self.briefing_rect());
        let shorter = [(true, true), (false, true)].into_iter();
        let mut shorter = shorter.map(|(advice, next)| self.briefing_with(state, advice, next));
        if let Some(words) = shorter.find(|words| self.spare(page, words) >= 0) {
            return words;
        }
        let words = self.briefing_with(state, false, false);
        if self.spare(page, &words) >= 0 {
            return words;
        }
        // The best medal takes all that the others do, and what the objective names first: of
        // those the date is enough.
        let mut state = state.clone();
        state.objective = None;
        let dates = |medal: &String| medal.split([',', ':']).next().map(str::to_string);
        let others: Vec<String> = state.medals.iter().skip(1).filter_map(dates).collect();
        state.medals.truncate(1);
        if !others.is_empty() {
            let words = format!("{}, for less", others.join(", "));
            state.medals.push(words);
        }
        let words = self.briefing_with(&state, false, false);
        if self.spare(page, &words) >= 0 {
            return words;
        }
        // One map asks for loads to nine countries: the pane beside lists them.
        if let Some(date) = state.medals.first().and_then(dates) {
            state.medals[0] = format!("{date}, for all that the pane below lists");
        }
        self.briefing_with(&state, false, false)
    }

    fn briefing_with(&self, state: &ChromeState, advice: bool, next: bool) -> Vec<(String, Rgb)> {
        let clock = if state.paused {
            "The clock is paused."
        } else {
            "The clock is running."
        };
        let year = state.lost.map(|year| format!("in {year}"));
        let lost: Vec<String> = year.into_iter().chain(state.losses.clone()).collect();
        let lost =
            (!lost.is_empty()).then(|| format!("Without a medal it is lost {}.", lost.join("; ")));
        let medals = state.medals.iter().cloned().chain(lost);
        let medals = medals.collect::<Vec<_>>().join("\n");
        let name = state.scenario.clone();
        let cash = state.cash.clone().unwrap_or_default();
        let files = state.files.as_ref();
        let caution = files.and_then(|files| edition::caution(files.profile, files.community));
        vec![
            (name.unwrap_or_else(|| "Briefing".to_string()), NOTE),
            (
                (state.objective.as_ref()).map_or_else(String::new, |one| format!("{one}.")),
                INK,
            ),
            (medals, INK),
            (state.unjudged.clone().unwrap_or_default(), MUTED),
            (state.bars.clone().unwrap_or_default(), INK),
            (
                match (state.costs, caution) {
                    // In the place of the advice: the page has no line to spare.
                    (true, Some(caution)) => format!("You have {cash}. {caution}"),
                    (true, None) if !advice => format!("You have {cash}."),
                    // There is a railway, of the map or of the save the game goes on from.
                    (true, None) if state.sows => "Nothing is hauled or paid for here.".to_string(),
                    (true, None) if !state.trains.is_empty() => {
                        format!("You have {cash}, and your trains earn from the first day.")
                    }
                    (true, None) if self.together => format!(
                        "You have {cash}. The bot sits beside you: it proposes, and you choose."
                    ),
                    (true, None) if self.partner && self.width >= super::WIDE_ENOUGH => format!(
                        "You have {cash}. New here? Click Together at the top: the bot proposes, \
                         and you choose."
                    ),
                    (true, None) => format!(
                        "You have {cash}. Join two near towns first, and let a train earn the rest."
                    ),
                    (false, _) => {
                        let free = "Building costs nothing in this game.";
                        format!("{free} {}", caution.unwrap_or_default())
                    }
                }
                .trim_end()
                .to_string(),
                if caution.is_some() { NOTE } else { MUTED },
            ),
            (
                format!(
                    "{clock} {}",
                    if state
                        .bars
                        .as_ref()
                        .is_some_and(|bars| bars.contains("buy trains"))
                    {
                        "Give your trains their stops (the train hammer)."
                    } else if !next {
                        ""
                    } else if self.together {
                        "Click Start, and it shows you what it would do first."
                    } else if !state.trains.is_empty() {
                        "Look at your railway, build on from it, and start the clock when you are \
                         ready."
                    } else if self.towns.is_empty() {
                        "Build stations at two near towns, join them and let a train carry what \
                         one has and the other pays more for."
                    } else {
                        BRIEFING_NEXT
                    }
                ),
                INK,
            ),
        ]
    }

    /// The radar: the map, the outline of the ground the viewport shows,
    /// the map's towns and stations, and the objective's towns by name.
    fn draw_overview(&self, frame: &mut Frame, overview: &Overview, state: &ChromeState) {
        let r = overview.rect;
        for (py, row) in overview.pixels.chunks(r.w as usize).enumerate() {
            for (px, colour) in row.iter().enumerate() {
                plot(frame, r, r.x + px as i64, r.y + py as i64, *colour);
            }
        }
        let holdings = &state.holdings;
        // Lines and marks are thicker on a larger map.
        let thick = 1 + r.w / 200;
        for (lines, ink) in [(&holdings.others_track, RIVALS), (&holdings.track, TRACK)] {
            for pair in lines.iter().flat_map(|line| line.windows(2)) {
                let ends = [pair[0], pair[1]].map(|at| self.overview_pixel(at));
                let [Some((x0, y0)), Some((x1, y1))] = ends else {
                    continue;
                };
                for (dx, dy) in (0..thick).flat_map(|dx| (0..thick).map(move |dy| (dx, dy))) {
                    line(frame, r, (x0 + dx, y0 + dy), (x1 + dx, y1 + dy), ink);
                }
            }
        }
        if self.showing() == Pane::Service {
            // As the original's small map in the window about a train.
            for pair in self.railway.way.windows(2) {
                let ends = [pair[0], pair[1]].map(|at| self.overview_pixel(at));
                if let [Some((x0, y0)), Some((x1, y1))] = ends {
                    for (dx, dy) in (0..thick).flat_map(|dx| (0..thick).map(move |dy| (dx, dy))) {
                        line(frame, r, (x0 + dx, y0 + dy), (x1 + dx, y1 + dy), WAY);
                    }
                }
            }
        }
        for at in &state.places {
            if let Some((x, y)) = self.overview_pixel(*at) {
                plot(frame, r, x, y, TOWN);
                plot(frame, r, x + 1, y, TOWN);
            }
        }
        // The camera's footprint: the outline of what the viewport shows.
        let points: Vec<(i64, i64)> = state
            .footprint
            .iter()
            .filter_map(|at| self.overview_pixel(*at))
            .collect();
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            let closing = [*last, *first];
            for pair in points.windows(2).chain(std::iter::once(&closing[..])) {
                line(frame, r, pair[0], pair[1], FOOTPRINT);
            }
        }
        // A diamond is a station and a square an industry, dark at the edge.
        let reach = thick + 1;
        let mark = |frame: &mut Frame, at: &client_core::WorldPoint, ink: Rgb, square: bool| {
            let Some((x, y)) = self.overview_pixel(*at) else {
                return;
            };
            for dx in -reach..=reach {
                for dy in -reach..=reach {
                    let away = match square {
                        true => dx.abs().max(dy.abs()),
                        false => dx.abs() + dy.abs(),
                    };
                    if away <= reach {
                        let ink = if away == reach { WOOD_EDGE } else { ink };
                        plot(frame, r, x + dx, y + dy, ink);
                    }
                }
            }
        };
        for (all, ink, square) in [
            (&holdings.others_works, RIVALS, true),
            (&holdings.others_stations, RIVALS, false),
            (&holdings.works, OWN_WORKS, true),
            (&state.stations, STATION, false),
        ] {
            for at in all {
                mark(frame, at, ink, square);
            }
        }
        for at in &state.works {
            if let Some((x, y)) = self.overview_pixel(*at) {
                plot(frame, r, x, y, FOR_SALE);
                plot(frame, r, x + 1, y, FOR_SALE);
                plot(frame, r, x, y + 1, FOR_SALE);
                plot(frame, r, x + 1, y + 1, FOR_SALE);
            }
        }
        // The objective's towns: a mark, and the name over or under it, so
        // that two towns of one latitude keep their names apart.
        for (index, town) in self.towns.iter().enumerate() {
            let Some((x, y)) = self.overview_pixel(town.at) else {
                continue;
            };
            let (x, y) = (
                x.clamp(r.x + 3, r.right() - 4),
                y.clamp(r.y + 3, r.bottom() - 4),
            );
            let ink = if self.selected == Some(index) {
                NOTE
            } else {
                TOWN
            };
            text::rect(frame, x - 3, y - 3, 7, 7, WOOD_EDGE);
            text::rect(frame, x - 2, y - 2, 5, 5, ink);
            let width = self.skin.width(&self.board, Face::Small, &town.name);
            let high = self.skin.line(&self.board, Face::Small);
            let left = (x - width / 2).clamp(r.x, (r.right() - width).max(r.x));
            let over = index % 2 == 0;
            let top = if over && y - 4 - high >= r.y {
                y - 4 - high
            } else {
                y + 4
            };
            for (dx, dy, ink) in [(1, 1, WOOD_EDGE), (0, 0, ink)] {
                self.skin.write(
                    frame,
                    &self.board,
                    Face::Small,
                    &town.name,
                    (left + dx, top + dy),
                    ink,
                    r.right() + 1,
                );
            }
        }
        // The trains over everything: they are what moves. The player's lie over others'.
        let others = state.rivals.iter().map(|at| (at, RIVALS_TRAIN));
        let own = state.trains.iter().map(|at| (at, TRAIN));
        for (at, own) in others.chain(own) {
            if let Some((x, y)) = self.overview_pixel(*at) {
                for (dx, dy) in (-2i64..=2).flat_map(|dx| (-2..=2).map(move |dy| (dx, dy))) {
                    let ink = if dx * dx == 4 || dy * dy == 4 {
                        WOOD_EDGE
                    } else {
                        own
                    };
                    plot(frame, r, x + dx, y + dy, ink);
                }
            }
        }
    }
}

/// No clip but the frame's own.
const WHOLE: Rect = Rect {
    x: 0,
    y: 0,
    w: 1 << 16,
    h: 1 << 16,
};

/// One pixel of a rectangle, if it is inside it.
pub(super) fn plot(frame: &mut Frame, rect: Rect, x: i64, y: i64, colour: Rgb) {
    if x < rect.x.max(0)
        || y < rect.y.max(0)
        || x >= rect.right().min(i64::from(frame.width))
        || y >= rect.bottom().min(i64::from(frame.height))
    {
        return;
    }
    let offset = (y as usize * frame.width as usize + x as usize) * 4;
    frame.rgba[offset..offset + 3].copy_from_slice(&colour);
}

/// A straight line of pixels inside a rectangle.
pub(super) fn line(frame: &mut Frame, rect: Rect, from: (i64, i64), to: (i64, i64), colour: Rgb) {
    let (mut x, mut y) = from;
    let (dx, dy) = ((to.0 - from.0).abs(), -(to.1 - from.1).abs());
    let (sx, sy) = (
        if from.0 < to.0 { 1 } else { -1 },
        if from.1 < to.1 { 1 } else { -1 },
    );
    let mut error = dx + dy;
    loop {
        plot(frame, rect, x, y, colour);
        if (x, y) == to {
            break;
        }
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x += sx;
        }
        if twice <= dx {
            error += dx;
            y += sy;
        }
    }
}
