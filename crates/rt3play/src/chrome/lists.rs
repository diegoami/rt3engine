//! The grammar of the window's lists (`docs/evidence/original-lists-v1.md`): a picture at the
//! left, two lines of words at the most, figures that end below each other at the right, one
//! look for the row under the pointer and one for the chosen, and headings that sort. The list
//! of industry speaks it whole.

use std::cmp::Ordering;

use raster2d::{Frame, Rgb};

use super::paint::{self, Look, CHOSEN_EDGE, INK, MUTED, NOTE, PAID, REFUSED, WOOD, WOOD_EDGE};
use super::{Chrome, Control, Pane, Placed, Rect};
use crate::host::money;
use crate::railway::{CompanyCounts, CompanyRow, Holder, StationView, WorksPage, WorksRow};
use crate::skin::Face;
use crate::text;

pub(super) const EMBLEMS: &str = "CompanyLogo.imb";
/// So many emblems there are.
pub(super) const KINDS: u32 = 36;
/// The original's paintings of buildings are so wide for their height.
pub(super) const PAINTING: f64 = 393.0 / 171.0;
/// A portrait is so wide for its height.
pub(super) const FACE: f64 = 51.0 / 60.0;
/// So many years show as bars.
const BARS: usize = 9;

/// How a list is sorted: by a column, and whether that is turned round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Order {
    pub column: usize,
    pub turned: bool,
}

/// A column of a list: its heading, its width in the art's pixels, its share of what room is
/// left, whether its words end at its right, and the longest that stands in it. Where there is
/// little room the first column gives way.
pub(super) struct Column {
    head: &'static str,
    wide: f64,
    grows: f64,
    right: bool,
    longest: &'static str,
}

const fn column(
    head: &'static str,
    wide: f64,
    grows: f64,
    right: bool,
    longest: &'static str,
) -> Column {
    Column {
        head,
        wide,
        grows,
        right,
        longest,
    }
}

const NAME: usize = 0;
const TAKES: usize = 1;
const MAKES: usize = 2;
const EARNED: usize = 3;
const PRICE: usize = 4;
const BACK: usize = 5;
const OWNER: usize = 6;

const WORKS: [Column; 7] = [
    column("Industry", 304.0, 1.0, false, ""),
    column("Takes in", 96.0, 0.6, false, ""),
    column("Makes", 76.0, 0.3, false, ""),
    column("Last year", 156.0, 0.4, true, "-$8,888K"),
    column(PRICES, 82.0, 0.3, true, "$88,888K"),
    column("Earns back", 98.0, 0.3, true, "88 years"),
    column("Owner", 66.0, 0.3, true, ""),
];
/// The heading of what is for sale; one's own have what they are worth there.
const PRICES: &str = "Price";
const WORTH: &str = "Worth";

const COSTS: usize = 3;
const TYPES: [Column; 4] = [
    column("Building", 400.0, 1.0, false, ""),
    column("Takes in", 130.0, 0.4, false, ""),
    column("Makes", 90.0, 0.2, false, ""),
    column("Costs", 100.0, 0.1, true, "$8,888K"),
];

pub(super) const TRAIN: usize = 0;
pub(super) const ABOARD: usize = 1;
pub(super) const TRIP: usize = 2;
pub(super) const PROFIT: usize = 3;
pub(super) const SPEED: usize = 4;

pub(super) const STORES: usize = 5;

const fn trains(stores: Column) -> [Column; 6] {
    [
        column("Train", 484.0, 1.0, false, ""),
        column("On board", 94.0, 0.1, true, "$888K"),
        column("Last trip", 86.0, 0.1, true, "$888K"),
        column("This year", 94.0, 0.1, true, "-$8,888"),
        column("Speed", 98.0, 0.0, true, "888 mph"),
        stores,
    ]
}

/// What a train has along; only where trains take that on.
const TRAINS: [Column; 6] = trains(column("Stores", 84.0, 0.0, true, ""));
/// The same where the window is wide enough to say what that is.
const WIDE_TRAINS: [Column; 6] = trains(column("Oil, water, sand", 150.0, 0.0, true, ""));

pub(super) const WAITS: usize = 1;
pub(super) const FREIGHT: usize = 2;
pub(super) const EXPRESS: usize = 3;
pub(super) const CALLS: usize = 4;

const STATIONS: [Column; 5] = [
    column("Station", 330.0, 1.0, false, ""),
    column("Waiting", 230.0, 0.6, false, ""),
    column("Freight", 90.0, 0.2, true, "888.8"),
    column("Express", 90.0, 0.2, true, "888.8"),
    column("Trains", 80.0, 0.1, true, "888"),
];

const HAS_TRAINS: usize = 1;
const HAS_STATIONS: usize = 2;
const MILES: usize = 3;
const SHARE: usize = 4;

const COMPANIES: [Column; 5] = [
    column("Company", 430.0, 1.0, false, ""),
    column("Trains", 90.0, 0.2, true, "888"),
    column("Stations", 100.0, 0.2, true, "888"),
    column("Miles", 90.0, 0.2, true, "88,888"),
    column("A share", 100.0, 0.2, true, "$888"),
];

/// What a list is sorted by: a number, the largest first, or words, from A on. What is not
/// known stands last either way.
#[derive(Debug, PartialEq)]
enum Key {
    Number(f64),
    Words(String),
    Unknown,
}

fn compare(a: &Key, b: &Key, turned: bool) -> Ordering {
    let by = match (a, b) {
        (Key::Unknown, Key::Unknown) => return Ordering::Equal,
        (Key::Unknown, _) => return Ordering::Greater,
        (_, Key::Unknown) => return Ordering::Less,
        (Key::Number(a), Key::Number(b)) => b.total_cmp(a),
        (Key::Words(a), Key::Words(b)) => a.cmp(b),
        (Key::Number(_), Key::Words(_)) => Ordering::Less,
        (Key::Words(_), Key::Number(_)) => Ordering::Greater,
    };
    if turned {
        by.reverse()
    } else {
        by
    }
}

fn key(row: &WorksRow, column: usize) -> Key {
    let number = |value: Option<f64>| value.map_or(Key::Unknown, Key::Number);
    let first = |cargoes: &[String]| cargoes.first().cloned().map_or(Key::Unknown, Key::Words);
    match column {
        NAME => Key::Words(format!("{} {}", row.label, row.town)),
        TAKES => first(&row.takes),
        MAKES => first(&row.makes),
        EARNED => number(row.last_year()),
        PRICE => number(row.price),
        // The soonest first.
        BACK => number(row.earns_back().map(|years| -years)),
        _ => match &row.holder {
            Holder::Player => Key::Words(String::new()),
            Holder::Other(_, name) => Key::Words(name.clone()),
            Holder::Nobody => Key::Unknown,
        },
    }
}

impl Chrome {
    /// The emblem of a company by its number; that of the player's for `None`. Declared: who
    /// chose none has the original's first, and the others go by their numbers, past the
    /// player's.
    pub(super) fn emblem_of(&self, company: Option<u32>) -> (&'static str, usize) {
        let own = u32::from(self.railway.emblem.unwrap_or(0)) % KINDS;
        let nth = match company {
            None => own,
            Some(id) => (own + 1 + id % (KINDS - 1)) % KINDS,
        };
        (EMBLEMS, nth as usize)
    }

    fn emblem(&self, holder: &Holder) -> Option<(&'static str, usize)> {
        match holder {
            Holder::Nobody => None,
            Holder::Player => Some(self.emblem_of(None)),
            Holder::Other(id, _) => Some(self.emblem_of(Some(*id))),
        }
    }

    /// A character's portrait, as high as its place, at its left. How wide it is: nothing
    /// without the installation's art.
    pub(super) fn draw_face(&self, frame: &mut Frame, face: u8, r: Rect) -> i64 {
        let Some(portrait) = self.skin.portrait(face) else {
            return 0;
        };
        let wide = (r.h as f64 * FACE).round() as i64;
        let (at, size) = ((r.x, r.y), Some((wide, r.h)));
        match self.skin.image(frame, &self.board, portrait, at, size) {
            true => wide,
            false => 0,
        }
    }

    /// The industries of the page that shows, in their order.
    pub(super) fn works_listed(&self) -> Vec<&WorksRow> {
        let all = self.works_of(self.works_page);
        let Some(order) = self.order else {
            return all;
        };
        let mut keyed: Vec<(Key, &WorksRow)> =
            (all.into_iter().map(|row| (key(row, order.column), row))).collect();
        keyed.sort_by(|(a, _), (b, _)| compare(a, b, order.turned));
        keyed.into_iter().map(|(_, row)| row).collect()
    }

    fn works_of(&self, page: WorksPage) -> Vec<&WorksRow> {
        let sold = self.railway.for_sale.iter();
        match page {
            WorksPage::Own => self.railway.own_works.rows.iter().collect(),
            WorksPage::Payable => sold.filter(|one| one.payable).collect(),
            WorksPage::ForSale => sold.collect(),
            WorksPage::All => self.railway.all_works.iter().collect(),
        }
    }

    /// What stands in place of rows where there are none, and what to do about it.
    pub(super) fn no_works(&self) -> &'static str {
        match self.works_page {
            WorksPage::Own if self.railway.for_sale.is_empty() => {
                "You own no industry, and there is none for sale."
            }
            WorksPage::Own => {
                "You own no industry yet. Look under For sale, and click one to see what it earns."
            }
            WorksPage::Payable if !self.railway.for_sale.is_empty() => {
                "Nothing for sale is within your cash. For sale shows what you could save for."
            }
            WorksPage::Payable | WorksPage::ForSale => "There is no industry for sale here.",
            WorksPage::All => "There is no industry on this map.",
        }
    }

    /// The columns of the list that is open; none where its rows are sentences.
    fn heads(&self) -> &'static [Column] {
        match self.showing() {
            // Who has it is told where that is not the same for all.
            Pane::Market if self.works_page != WorksPage::All => &WORKS[..OWNER],
            Pane::Market => &WORKS,
            Pane::Stations if self.railway.stations.iter().any(|one| one.loads.is_some()) => {
                &STATIONS
            }
            Pane::Companies => &COMPANIES,
            Pane::Industries if !self.railway.industries.is_empty() => &TYPES,
            Pane::Trains if !self.sorting() && !self.railway.trains.is_empty() => {
                let mut trains = self.railway.trains.iter();
                match trains.any(|train| train.look.stores.is_some()) {
                    true if self.beyond() > self.art(150.0) => &WIDE_TRAINS,
                    true => &TRAINS,
                    false => &TRAINS[..STORES],
                }
            }
            _ => &[],
        }
    }

    /// How deep the pages' tabs and the headings are over the rows of the open list.
    pub(super) fn over_rows(&self) -> i64 {
        let tabs = match self.showing() {
            Pane::Market => self.tabs_high(),
            _ => 0,
        };
        let heads = match self.heads() {
            [] => 0,
            _ => self.heads_high(),
        };
        tabs + heads
    }

    fn tabs_high(&self) -> i64 {
        self.skin.line(&self.board, Face::Body) + self.art(12.0)
    }

    fn heads_high(&self) -> i64 {
        self.skin.line(&self.board, Face::Small) + self.art(6.0)
    }

    /// The columns of a list over a row's width.
    pub(super) fn across_row(&self, columns: &[Column], row: Rect) -> Vec<Rect> {
        if columns.is_empty() {
            return Vec::new();
        }
        let pad = self.art(8.0);
        let bars = columns
            .iter()
            .position(|one| one.head == WORKS[EARNED].head);
        let needs = |nth: usize, one: &Column| {
            let words = self.skin.width(&self.board, Face::Body, one.longest);
            // Where the years stand as bars beside the last one's figure.
            let beside = match bars == Some(nth) {
                true => self.art(8.0) + BARS as i64 * self.art(8.0).max(3),
                false => 0,
            };
            // Its arrow stands beside the heading.
            let head = self.skin.width(&self.board, Face::Small, one.head) + self.art(18.0);
            (words + beside + self.art(14.0)).max(head)
        };
        let widths = columns.iter().enumerate();
        let mut widths: Vec<i64> = widths
            .map(|(nth, one)| self.art(one.wide).max(needs(nth, one)))
            .collect();
        let mut left = row.w - 2 * pad - widths.iter().sum::<i64>();
        if let Some(bars) = bars.filter(|_| left < 0) {
            // Fewer years are enough then.
            let less = (self.art(8.0).max(3) * 4).min(-left);
            widths[bars] -= less;
            left += less;
        }
        if left < 0 {
            widths[0] = (widths[0] + left).max(self.art(60.0));
        } else {
            let shares: f64 = columns.iter().map(|one| one.grows).sum();
            for (w, one) in widths.iter_mut().zip(columns) {
                *w += (left as f64 * one.grows / shares) as i64;
            }
        }
        let mut x = row.x + pad;
        let place = |w: i64| {
            let rect = Rect { x, w, ..row };
            x += w;
            rect
        };
        widths.into_iter().map(place).collect()
    }

    /// The tabs of the list's pages and its headings, over its rows.
    pub(super) fn over_the_rows(&self) -> Vec<Placed> {
        let Some(row) = self.row_places().first().copied() else {
            return Vec::new();
        };
        let mut placed = Vec::new();
        let mut x = row.x;
        let y = row.y - self.over_rows();
        let pages = WorksPage::ALL.into_iter();
        for page in pages.filter(|_| self.showing() == Pane::Market) {
            let label = self.tab_words(page);
            let w = self.skin.width(&self.board, Face::Body, &label) + self.art(28.0);
            let h = self.tabs_high() - self.art(4.0);
            let rect = Rect { x, y, w, h };
            placed.push(Placed {
                control: Control::OwnWorks(page),
                rect,
                label,
            });
            x += w + self.art(4.0);
        }
        let heads = Rect {
            y: row.y - self.heads_high(),
            h: self.heads_high(),
            ..row
        };
        let columns = self.across_row(self.heads(), heads).into_iter();
        placed.extend(columns.enumerate().map(|(column, rect)| Placed {
            control: Control::SortRows(column),
            rect,
            label: self.heads()[column].head.to_string(),
        }));
        placed
    }

    fn tab_words(&self, page: WorksPage) -> String {
        let name = match page {
            WorksPage::Own => "Yours",
            WorksPage::Payable => "Within your cash",
            WorksPage::ForSale => "For sale",
            WorksPage::All => "All",
        };
        format!("{name}  {}", self.works_of(page).len())
    }

    /// Sorts by a heading; the same again turns it round.
    pub(super) fn sort_rows(&mut self, column: usize) {
        let again = self.order.filter(|order| order.column == column);
        self.order = Some(Order {
            column,
            turned: again.is_some_and(|order| !order.turned),
        });
        self.scrolled = 0;
        self.keep_place();
    }

    pub(super) fn draw_works_page(&self, frame: &mut Frame, page: WorksPage, r: Rect, look: Look) {
        let (ink, under) = match (look.active, look.hovered) {
            (true, _) => (NOTE, 3.0),
            (_, true) => (INK, 1.0),
            _ => (MUTED, 0.0),
        };
        if look.active {
            paint::wash(frame, r, CHOSEN_EDGE, 36);
        }
        self.centred(frame, Face::Body, &self.tab_words(page), r, ink);
        let thick = self.art(under);
        text::rect(frame, r.x, r.bottom() - thick, r.w, thick, NOTE);
        // At the right of the tabs, once, what the page comes to.
        if page != WorksPage::All || self.works_page != WorksPage::Own {
            return;
        }
        let mine = &self.railway.own_works;
        if mine.count == 0 {
            return;
        }
        let all: Vec<&str> = [&mine.worth, &mine.earned]
            .into_iter()
            .map(String::as_str)
            .filter(|words| !words.is_empty())
            .collect();
        let words = all.join(", ");
        let words = format!("Together {words}");
        let end = self.row_places().first().map_or(r.right(), Rect::right);
        let x = end - self.skin.width(&self.board, Face::Body, &words);
        if x > r.right() + self.art(16.0) {
            let line = self.skin.line(&self.board, Face::Body);
            let y = r.y + (r.h - line) / 2;
            self.skin
                .write(frame, &self.board, Face::Body, &words, (x, y), MUTED, end);
        }
    }

    /// A heading: underlined under the pointer, and with an arrow where the list goes by it.
    pub(super) fn draw_heading(&self, frame: &mut Frame, column: usize, r: Rect, look: Look) {
        let Some(own) = self.heads().get(column) else {
            return;
        };
        let head = match own.head {
            PRICES if self.works_page == WorksPage::Own => WORTH,
            head => head,
        };
        let by = self.order.filter(|order| order.column == column);
        let ink = match (by, look.hovered) {
            (Some(_), _) => NOTE,
            (_, true) => INK,
            _ => MUTED,
        };
        let w = self.skin.width(&self.board, Face::Small, head);
        let line = self.skin.line(&self.board, Face::Small);
        let side = self.art(8.0).max(4);
        // The arrow has the end of the heading, so that it cannot be taken for a neighbour's.
        let arrow = if by.is_some() { side + 3 } else { 0 };
        let x = match own.right {
            true => r.right() - w - arrow,
            false => r.x,
        };
        let y = r.y + self.art(2.0);
        self.skin.write(
            frame,
            &self.board,
            Face::Small,
            head,
            (x, y),
            ink,
            r.right() + 1,
        );
        if look.hovered {
            text::rect(frame, x, y + line - 1, w, 1, ink);
        }
        if let Some(order) = by {
            // Down where the largest, or A, is at the top.
            let x = x + w + 3;
            for step in 0..side {
                let wide = if order.turned { step } else { side - 1 - step };
                let y = y + (line - side) / 2 + step;
                text::rect(frame, x + (side - wide) / 2, y, wide.max(1), 1, ink);
            }
        }
        if column + 1 == self.heads().len() {
            let row = self.row_places().first().copied().unwrap_or(r);
            text::rect(frame, row.x, r.bottom() - 1, row.w, 1, WOOD_EDGE);
        }
    }

    /// Where the parts of a train's row are.
    pub(super) fn of_train(&self, r: Rect) -> Vec<Rect> {
        match self.heads() {
            [] => self.across_row(&TRAINS[..STORES], r),
            heads => self.across_row(heads, r),
        }
    }

    pub(super) fn of_station(&self, r: Rect) -> Vec<Rect> {
        self.across_row(&STATIONS, r)
    }

    /// How many of the company's trains stop at a station.
    pub(super) fn calls_at(&self, station: usize) -> usize {
        let trains = self.railway.trains.iter();
        let calls = trains.filter(|train| {
            let mut stops = train.facts.stops.iter();
            stops.any(|(stop, _)| *stop == station)
        });
        calls.count()
    }

    /// The stations by their numbers, in the order of the list.
    pub(super) fn stations_listed(&self) -> Vec<usize> {
        let mut all: Vec<&StationView> = self.railway.stations.iter().collect();
        if let Some(order) = self.order {
            let key = |one: &StationView| {
                let loads = |nth: usize| one.loads.map(|loads| loads[nth]);
                match order.column {
                    WAITS => Key::Number(one.waits.len() as f64),
                    FREIGHT => loads(0).map_or(Key::Unknown, Key::Number),
                    EXPRESS => loads(1).map_or(Key::Unknown, Key::Number),
                    CALLS => Key::Number(self.calls_at(one.id) as f64),
                    _ => Key::Words(one.name.clone()),
                }
            };
            all.sort_by(|a, b| compare(&key(a), &key(b), order.turned));
        }
        all.into_iter().map(|one| one.id).collect()
    }

    /// The companies by their numbers, in the order of the list.
    pub(super) fn companies_listed(&self) -> Vec<Option<u32>> {
        let mut all: Vec<&CompanyRow> = self.railway.companies.iter().collect();
        if let Some(order) = self.order {
            let key = |one: &CompanyRow| {
                let number = |of: fn(&CompanyCounts) -> Option<f64>| {
                    let value = one.counts.as_ref().and_then(of);
                    value.map_or(Key::Unknown, Key::Number)
                };
                match order.column {
                    HAS_TRAINS => number(|has| Some(has.trains as f64)),
                    HAS_STATIONS => number(|has| Some(has.stations as f64)),
                    MILES => number(|has| Some(has.miles as f64)),
                    SHARE => number(|has| Some(has.share? as f64)),
                    _ => Key::Words(one.name.clone()),
                }
            };
            all.sort_by(|a, b| compare(&key(a), &key(b), order.turned));
        }
        all.into_iter().map(|one| one.id).collect()
    }

    /// A company of the list: its emblem, its name, what is to be said of it, and what it has.
    pub(super) fn draw_company_row(
        &self,
        frame: &mut Frame,
        company: Option<u32>,
        r: Rect,
        look: Look,
    ) {
        let mut rows = self.railway.companies.iter();
        let Some(one) = rows.find(|one| one.id == company) else {
            return;
        };
        self.draw_ground(frame, r, look);
        let at = self.across_row(&COMPANIES, r);
        let mut name = at[NAME];
        if self.skin.installed() {
            let h = r.h - self.art(12.0);
            let size = Some((h, h));
            let place = (name.x, r.y + (r.h - h) / 2);
            self.skin
                .image(frame, &self.board, self.emblem_of(company), place, size);
            name.x += h + self.art(12.0);
            name.w -= h + self.art(12.0);
        }
        name.w -= self.art(8.0);
        let Some(has) = one.counts else {
            self.cell(frame, name, (0, 2), &one.name, (MUTED, false));
            self.cell(frame, name, (1, 2), &one.about, (MUTED, false));
            return;
        };
        self.cell(frame, name, (0, 1), &one.name, (INK, false));
        let counts = [
            (HAS_TRAINS, has.trains),
            (HAS_STATIONS, has.stations),
            (MILES, has.miles),
        ];
        for (column, count) in counts {
            self.cell(frame, at[column], (0, 1), &count.to_string(), (INK, true));
        }
        if let Some(share) = has.share {
            self.cell(frame, at[SHARE], (0, 1), &money(share as f64), (INK, true));
        }
    }

    /// The trains at these places of the company's list, by the heading that is chosen.
    pub(super) fn trains_by_heading(&self, mut places: Vec<usize>) -> Vec<usize> {
        let Some(order) = self.order else {
            return places;
        };
        let number = |value: Option<f64>| value.map_or(Key::Unknown, Key::Number);
        let key = |place: usize| {
            let Some(train) = self.railway.trains.get(place) else {
                return Key::Unknown;
            };
            match order.column {
                ABOARD => Key::Number(train.look.cars.iter().map(|car| car.worth).sum()),
                TRIP => number(train.facts.paid),
                PROFIT => number(train.facts.profit),
                SPEED => number(train.look.speed.map(|[speed, _]| speed)),
                // The one that lacks most first.
                STORES => number(train.look.stores.map(|stores| -stores.least())),
                // The first of them first.
                _ => Key::Number(-(train.id as f64)),
            }
        };
        places.sort_by(|a, b| compare(&key(*a), &key(*b), order.turned));
        places
    }

    /// The ground of a row in any list: what shows that it is chosen, or under the pointer.
    pub(super) fn draw_ground(&self, frame: &mut Frame, r: Rect, look: Look) {
        if look.active {
            paint::wash(frame, r, CHOSEN_EDGE, 50);
            paint::edge(frame, r, CHOSEN_EDGE);
        } else {
            text::rect(frame, r.x, r.bottom(), r.w, 1, WOOD);
        }
        if look.hovered {
            paint::wash(frame, r, [255, 250, 220], 30);
        }
    }

    /// Words in a column, in the middle of a row's height or in one of its two lines.
    pub(super) fn cell(
        &self,
        frame: &mut Frame,
        at: Rect,
        (line, lines): (i64, i64),
        words: &str,
        (ink, right): (Rgb, bool),
    ) {
        let high = self.skin.line(&self.board, Face::Body);
        let y = at.y + (at.h - lines * high) / 2 + line * high;
        let x = match right {
            true => at.right() - self.skin.width(&self.board, Face::Body, words),
            false => at.x,
        };
        let limit = at.right() + i64::from(right);
        let words = self
            .skin
            .cut_short(&self.board, Face::Body, words, limit - x);
        self.skin
            .write(frame, &self.board, Face::Body, &words, (x, y), ink, limit);
    }

    pub(super) fn draw_works_row(&self, frame: &mut Frame, works: usize, r: Rect, look: Look) {
        let listed = self.works_listed();
        let Some(one) = listed.iter().find(|one| one.works == works) else {
            return;
        };
        self.draw_ground(frame, r, look);
        let at = self.across_row(self.heads(), r);
        let name = self.draw_painting(frame, at[NAME], r, &one.model);
        self.cell(frame, name, (0, 2), &one.label, (INK, false));
        self.cell(frame, name, (1, 2), &one.town, (MUTED, false));

        for (column, cargoes) in [(TAKES, &one.takes), (MAKES, &one.makes)] {
            self.draw_cargoes(frame, at[column], cargoes);
        }

        let mut earned = at[EARNED];
        match one.last_year() {
            Some(last) => {
                let ink = if last < 0.0 { REFUSED } else { PAID };
                self.cell(frame, earned, (0, 1), &signed(last), (ink, true));
                // Before the figures, which are never wider than this.
                earned.w -= self
                    .skin
                    .width(&self.board, Face::Body, WORKS[EARNED].longest);
                self.draw_years(frame, earned, &one.years);
            }
            None => self.cell(frame, earned, (0, 1), "new", (MUTED, true)),
        }
        if let Some(price) = one.price {
            let own = one.holder == Holder::Player;
            let ink = match own || one.payable {
                true => INK,
                false => MUTED,
            };
            let lines = if one.barred { 2 } else { 1 };
            self.cell(frame, at[PRICE], (0, lines), &money(price), (ink, true));
            if one.barred {
                self.cell(frame, at[PRICE], (1, 2), "no rights", (REFUSED, true));
            }
            let back = match one.earns_back() {
                Some(years) if years < 100.0 => format!("{years:.0} years"),
                _ => "never".to_string(),
            };
            let ink = if back == "never" { MUTED } else { INK };
            if one.last_year().is_some() {
                self.cell(frame, at[BACK], (0, 1), &back, (ink, true));
            }
        }
        if let Some(picture) = self.emblem(&one.holder).filter(|_| at.len() > OWNER) {
            let h = r.h - self.art(22.0);
            let place = (at[OWNER].right() - h, r.y + (r.h - h) / 2);
            let shown = (self.skin).image(frame, &self.board, picture, place, Some((h, h)));
            if !shown {
                let words = if one.holder == Holder::Player {
                    "yours"
                } else {
                    "taken"
                };
                self.cell(frame, at[OWNER], (0, 1), words, (NOTE, true));
            }
        }
    }

    /// The painting of a building at the left of its row, and the room it leaves its name.
    fn draw_painting(&self, frame: &mut Frame, mut name: Rect, r: Rect, model: &str) -> Rect {
        let gap = self.art(10.0);
        // The painting leaves room for the words, and is not there where it would be a stamp.
        let words = |words: &str| self.skin.width(&self.board, Face::Body, words);
        let room = name.w - gap - self.art(8.0) - words("Furniture Factory");
        let high = r.h - self.art(6.0);
        let w = ((high as f64 * PAINTING).round() as i64).min(room);
        let painting = self.skin.building(model);
        if let Some(painting) = painting.filter(|_| w >= high * 3 / 4) {
            let place = Rect {
                x: name.x,
                y: r.y + (r.h - high) / 2,
                w,
                h: high,
            };
            let room = [place.x, place.y, place.w, place.h];
            self.skin.middle_of(frame, (&painting, 0), room, PAINTING);
            paint::edge(frame, place, WOOD_EDGE);
            name.x += w + gap;
            name.w -= w + gap;
        }
        name.w -= self.art(6.0);
        name
    }

    /// The types to build by their places, in the order of the list.
    pub(super) fn types_listed(&self) -> Vec<usize> {
        let types = &self.railway.industries;
        let mut all: Vec<usize> = (0..types.len()).collect();
        if let Some(order) = self.order {
            let key = |at: &usize| {
                let one = &types[*at];
                let first = |cargoes: &[String]| {
                    let first = cargoes.first().cloned();
                    first.map_or(Key::Unknown, Key::Words)
                };
                match order.column {
                    TAKES => first(&one.takes),
                    MAKES => first(&one.makes),
                    COSTS => one.price.map_or(Key::Unknown, Key::Number),
                    _ => Key::Words(one.label.clone()),
                }
            };
            all.sort_by(|a, b| compare(&key(a), &key(b), order.turned));
        }
        all
    }

    /// A type that can be built: its painting, what it does, its cargoes and its price.
    pub(super) fn draw_type_row(&self, frame: &mut Frame, index: usize, r: Rect, look: Look) {
        let Some(one) = self.railway.industries.get(index) else {
            return;
        };
        self.draw_ground(frame, r, look);
        let at = self.across_row(self.heads(), r);
        let name = self.draw_painting(frame, at[NAME], r, &one.model);
        self.cell(frame, name, (0, 2), &one.label, (INK, false));
        self.cell(frame, name, (1, 2), &one.trade, (MUTED, false));
        for (column, cargoes) in [(TAKES, &one.takes), (MAKES, &one.makes)] {
            self.draw_cargoes(frame, at[column], cargoes);
        }
        if let Some(price) = one.price {
            let ink = if one.payable { INK } else { MUTED };
            self.cell(frame, at[COSTS], (0, 1), &money(price), (ink, true));
        }
    }

    /// What the help strip says of such a row.
    pub(super) fn type_told(&self, index: usize) -> Option<(String, String)> {
        let one = self.railway.industries.get(index)?;
        let words = match one.price {
            Some(_) if !one.payable => "It costs more than you have.",
            _ => "Click it, and then the place for it.",
        };
        Some((format!("{}: {}", one.label, one.trade), words.to_string()))
    }

    /// The pictures of cargoes beside each other, as many as have room; words without the art.
    pub(super) fn draw_cargoes(&self, frame: &mut Frame, at: Rect, cargoes: &[String]) {
        let mut x = at.x;
        let gap = self.art(5.0);
        for cargo in cargoes {
            let wide = self.skin.cargo_width(&self.board, Some(cargo));
            if wide == 0 {
                let words = cargoes.join(", ").to_lowercase();
                self.cell(frame, at, (0, 1), &words, (MUTED, false));
                return;
            }
            if x + wide > at.right() {
                return;
            }
            self.skin
                .cargo(frame, &self.board, Some(cargo), (x, at.y), at.h);
            x += wide + gap;
        }
    }

    /// The years' results as bars over and under a line, the last one at the right.
    fn draw_years(&self, frame: &mut Frame, at: Rect, years: &[f64]) {
        let (wide, step) = (self.art(6.0).max(2), self.art(8.0).max(3));
        let fit = ((at.w - self.art(8.0)) / step).max(0) as usize;
        let years = &years[years.len().saturating_sub(BARS.min(fit))..];
        let most = years.iter().fold(1.0_f64, |most, one| most.max(one.abs()));
        let loses = years.iter().any(|one| *one < 0.0);
        let earns = years.iter().any(|one| *one > 0.0);
        let room = at.h - self.art(20.0);
        let high = match loses && earns {
            true => room / 2,
            false => room,
        };
        let foot = match (earns, loses) {
            (true, false) => at.y + (at.h + room) / 2,
            (false, true) => at.y + (at.h - room) / 2,
            _ => at.y + at.h / 2,
        };
        let mut x = at.right() - self.art(8.0) - step * years.len() as i64;
        text::rect(
            frame,
            x,
            foot,
            step * years.len() as i64 - (step - wide),
            1,
            MUTED,
        );
        for year in years {
            let h = ((year.abs() / most * high as f64).round() as i64).max(1);
            let (y, ink) = match *year < 0.0 {
                true => (foot + 1, REFUSED),
                false => (foot - h, PAID),
            };
            text::rect(frame, x, y, wide, h, ink);
            x += step;
        }
    }

    /// What the help strip says of an industry's row.
    pub(super) fn works_told(&self, works: usize) -> Option<(String, String)> {
        let listed = self.works_listed();
        let one = listed.iter().find(|one| one.works == works)?;
        let whose = match &one.holder {
            Holder::Other(_, name) => format!("; {name} owns it"),
            _ => String::new(),
        };
        let words = format!(
            "{}{whose}. Click to go there.",
            crate::host::capital(&one.about)
        );
        Some((one.name.clone(), words))
    }
}

pub(super) fn signed(dollars: f64) -> String {
    match dollars < 0.0 {
        true => format!("-{}", money(-dollars)),
        false => money(dollars),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(works: usize, years: &[f64], price: Option<f64>) -> WorksRow {
        WorksRow {
            works,
            label: format!("Mill {works}"),
            years: years.to_vec(),
            price,
            ..WorksRow::default()
        }
    }

    #[test]
    fn a_list_goes_by_its_headings_and_what_is_not_known_stands_last() {
        let rows = [
            row(1, &[5.0, -3.0], Some(10.0)),
            row(2, &[], None),
            row(3, &[1.0, 2.0], Some(4.0)),
            row(4, &[1.0, 8.0], Some(80.0)),
        ];
        let by = |column: usize, turned: bool| {
            let mut all: Vec<&WorksRow> = rows.iter().collect();
            all.sort_by(|a, b| compare(&key(a, column), &key(b, column), turned));
            all.iter().map(|one| one.works).collect::<Vec<_>>()
        };
        assert_eq!(by(NAME, false), [1, 2, 3, 4]);
        assert_eq!(by(EARNED, false), [4, 3, 1, 2]);
        assert_eq!(by(EARNED, true), [1, 3, 4, 2]);
        // Two years and ten; the one that lost money never does.
        assert_eq!(by(BACK, false)[..2], [3, 4]);
    }
}
