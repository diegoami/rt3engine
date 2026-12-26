//! The map's territories (#385, `docs/evidence/territory-rules-v1.md`): who may
//! build and run where, what the right to costs, and how many loads were
//! hauled to and from each.
//!
//! A cell of the map belongs to one territory. For **rights** the original
//! looks at the one it is drawn as (`0x0044e270`), for **counting** at its own
//! (`0x0047f0e0`). They differ where an author marked out a region inside a
//! country without a border of its own.

use std::collections::BTreeMap;

use crate::track::{WorldPoint, TERRAIN_CELL_UNITS};
use rt3_kit::companies::{Counter, TerritoryAccount};

/// The version of these rules a new game is started with.
pub const TERRITORIES_VERSION: u32 = 1;

/// Slots of the original's collection, of which 0 is not used.
const SLOTS: usize = 25;

/// A territory of a map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Territory {
    pub id: i32,
    pub name: String,
    /// A new company starts without the right to it, and can buy that.
    pub restricted: bool,
    /// What the right costs.
    pub price: i64,
    /// The territory it is drawn as: itself where it has its own border.
    pub drawn_as: i32,
}

/// The territories of a map and the cells they hold: a boot input of a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Territories {
    records: Vec<Territory>,
    /// The territory of each cell, row by row from the south.
    cells: Vec<u8>,
    cols: usize,
    /// The ids of the territories the map shows.
    shown: Vec<i32>,
}

impl Territories {
    /// `None` unless the cells are whole rows of `cols`.
    pub fn new(records: Vec<Territory>, cells: Vec<u8>, cols: usize) -> Option<Territories> {
        if cols == 0 || !cells.len().is_multiple_of(cols) {
            return None;
        }
        let mut held = [false; 256];
        cells
            .iter()
            .for_each(|cell| held[usize::from(*cell)] = true);
        let mut map = Territories {
            records,
            cells,
            cols,
            shown: Vec::new(),
        };
        let mut shown: Vec<i32> = (0..held.len())
            .filter(|id| held[*id])
            .filter_map(|id| Some(map.drawn(id as i32)?.id))
            .collect();
        shown.sort_unstable();
        shown.dedup();
        map.shown = shown;
        Some(map)
    }

    /// The columns and rows of the cells.
    pub fn size(&self) -> (usize, usize) {
        (self.cols, self.cells.len() / self.cols)
    }

    /// The middle of the cells a territory holds, or of the nearest of them.
    pub fn middle(&self, id: i32) -> Option<WorldPoint> {
        let own = |(_, cell): &(usize, &u8)| i32::from(**cell) == id;
        let at = |(index, _): (usize, &u8)| {
            [index % self.cols, index / self.cols].map(|cell| cell as f64 + 0.5)
        };
        let cells = || self.cells.iter().enumerate().filter(own).map(at);
        let count = cells().count() as f64;
        let sum = cells().fold([0.0; 2], |sum, at| [sum[0] + at[0], sum[1] + at[1]]);
        let middle = sum.map(|sum| sum / count);
        let away = |at: &WorldPoint| crate::track::distance(*at, middle);
        let near = cells().min_by(|a, b| away(a).total_cmp(&away(b)))?;
        Some(near.map(|cell| cell * TERRAIN_CELL_UNITS))
    }

    pub fn get(&self, id: i32) -> Option<&Territory> {
        self.records.iter().find(|territory| territory.id == id)
    }

    fn cell(&self, at: WorldPoint) -> Option<i32> {
        // The original cuts the fraction off (`0x0047f170`).
        let [x, z] = at.map(|at| at / TERRAIN_CELL_UNITS);
        if !(x >= 0.0 && z >= 0.0 && x < self.cols as f64) {
            return None;
        }
        self.own(x as usize, z as usize)
    }

    fn own(&self, col: usize, row: usize) -> Option<i32> {
        let cell = self.cells.get(row.checked_mul(self.cols)? + col)?;
        Some(i32::from(*cell))
    }

    /// The territory a load at this place counts for.
    pub fn counted_at(&self, at: WorldPoint) -> Option<i32> {
        self.cell(at)
    }

    /// The territory a place is drawn in, whose rights it takes.
    pub fn at(&self, at: WorldPoint) -> Option<&Territory> {
        self.drawn(self.cell(at)?)
    }

    /// The territory a cell is drawn in, for a map of the borders.
    pub fn drawn_cell(&self, col: usize, row: usize) -> Option<&Territory> {
        if col >= self.cols {
            return None;
        }
        self.drawn(self.own(col, row)?)
    }

    fn drawn(&self, id: i32) -> Option<&Territory> {
        let own = self.get(id)?;
        self.get(own.drawn_as)
    }

    /// The territories the map shows, by their ids.
    pub fn shown(&self) -> Vec<&Territory> {
        self.shown.iter().filter_map(|id| self.get(*id)).collect()
    }

    /// The borders between the territories as they are drawn: short lines that
    /// follow the cells' edges with their corners cut (declared; the shape the
    /// original draws was not read). Between two cells for which `sea` holds, by
    /// column and row, there is none. A region in `marked` has a line round it
    /// too.
    pub fn borders(
        &self,
        marked: &[i32],
        sea: impl Fn(usize, usize) -> bool,
    ) -> Vec<[WorldPoint; 2]> {
        let (cols, rows) = self.size();
        // Whose each number of a cell is.
        let drawn: Vec<i32> = (0..256)
            .map(|id| match self.drawn(id) {
                _ if marked.contains(&id) => id,
                Some(one) => one.id,
                None => 0,
            })
            .collect();
        let whose = |(col, row): (usize, usize)| drawn[usize::from(self.cells[row * cols + col])];
        let parted = |a: (usize, usize), b: (usize, usize)| {
            whose(a) != whose(b) && !(sea(a.0, a.1) && sea(b.0, b.1))
        };
        let at = |x: f64, z: f64| [x, z].map(|cells| cells * TERRAIN_CELL_UNITS);
        let mut lines = Vec::new();
        for row in 1..rows {
            for col in 1..cols {
                let [low, high] = [row - 1, row].map(|row| [(col - 1, row), (col, row)]);
                if [low[1], high[0], high[1]].map(whose) == [whose(low[0]); 3] {
                    continue;
                }
                let (x, z) = (col as f64, row as f64);
                let middles: Vec<WorldPoint> = [
                    (parted(low[0], low[1]), at(x, z - 0.5)),
                    (parted(high[0], high[1]), at(x, z + 0.5)),
                    (parted(low[0], high[0]), at(x - 0.5, z)),
                    (parted(low[1], high[1]), at(x + 0.5, z)),
                ]
                .into_iter()
                .filter_map(|(there, middle)| there.then_some(middle))
                .collect();
                match middles[..] {
                    [from, to] => lines.push([from, to]),
                    _ => lines.extend(middles.iter().map(|from| [*from, at(x, z)])),
                }
            }
        }
        lines
    }

    /// The right a new company starts with, by the territories' ids
    /// (`0x00428420`).
    pub(crate) fn at_the_founding(&self) -> Vec<bool> {
        (0..SLOTS)
            .map(|id| self.get(id as i32).is_none_or(|one| !one.restricted))
            .collect()
    }

    /// The boot input as text, for a session's digest.
    pub(crate) fn canonical(&self) -> String {
        let hex: String = rt3_kit::save::sha256(&self.cells)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let mut out = format!("{TERRITORIES_VERSION} {} {hex}", self.cols);
        for one in &self.records {
            out.push_str(&format!(
                " {} {} {} {} {}",
                one.id,
                crate::session::escape(&one.name),
                one.restricted,
                one.price,
                one.drawn_as
            ));
        }
        out
    }
}

/// Why something may not be built or run at a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoRights {
    pub territory: i32,
    pub name: String,
    /// What the right costs, 0 in a sandbox; `None` where it is not for sale.
    pub price: Option<i64>,
}

/// A company's rights over a map, for the checks of what it builds.
#[derive(Debug, Clone, Copy)]
pub struct Rights<'a> {
    pub map: &'a Territories,
    /// By the territories' ids.
    pub access: &'a [bool],
    /// A sandbox takes nothing for them.
    pub free: bool,
    /// What the events of a scenario do to their price, in a game that has them.
    pub(crate) dear: Option<&'a crate::effects::Standing>,
}

impl Rights<'_> {
    pub fn has(&self, territory: i32) -> bool {
        let held = usize::try_from(territory)
            .ok()
            .and_then(|id| self.access.get(id));
        held.copied().unwrap_or(true)
    }

    /// Whether the company may go anywhere.
    pub fn everywhere(&self) -> bool {
        self.access.iter().all(|held| *held)
    }

    /// What the company lacks to build at a place.
    pub fn lacking(&self, at: WorldPoint) -> Option<NoRights> {
        self.lacking_in(self.map.counted_at(at)?)
    }

    /// The same for a territory by its own id: a region is as open as what it is
    /// drawn as.
    pub fn lacking_in(&self, territory: i32) -> Option<NoRights> {
        let territory = self.map.drawn(territory);
        let territory = territory.filter(|one| !self.has(one.id))?;
        Some(NoRights {
            territory: territory.id,
            name: territory.name.clone(),
            price: self.price(territory),
        })
    }

    /// What the right to a territory costs: `None` where it has it, or it is
    /// not for sale because it is not restricted (`0x00426be0`).
    pub fn price(&self, territory: &Territory) -> Option<i64> {
        let sold = territory.restricted && !self.has(territory.id);
        let price = match self.dear {
            None => territory.price,
            // To the nearest $1,000 (`0x004879f0`).
            Some(standing) => {
                let concerns = crate::effects::Concerns {
                    company: true,
                    territory: Some(territory.id),
                };
                let factor = standing.factor("territory-access-cost", concerns);
                ((territory.price as f64 * factor + 1e-6) as i64 + 500) / 1_000 * 1_000
            }
        };
        sold.then_some(if self.free { 0 } else { price })
    }
}

/// The middles of a line's pieces of track, each about 33 units: where the
/// original asks for the rights of what it lays (`0x0048aa70`).
pub fn piece_middles(points: &[WorldPoint]) -> Vec<WorldPoint> {
    let length = crate::track::path_length(points);
    let count = (length / crate::bridge::PIECE).ceil();
    if !(count >= 1.0 && count.is_finite()) {
        return points.first().copied().into_iter().collect();
    }
    let piece = length / count;
    let mut middles = Vec::with_capacity(count as usize);
    let mut walked = 0.0;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let long = crate::track::distance(a, b);
        while (middles.len() as f64) < count {
            let along = (middles.len() as f64 + 0.5) * piece - walked;
            if along > long {
                break;
            }
            let part = along / long;
            middles.push([a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]);
        }
        walked += long;
    }
    middles
}

/// Why the company may not buy the rights in a territory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessRefusal {
    /// The game knows no territories, or the map has no such one.
    UnknownTerritory {
        territory: i32,
    },
    /// The company may build there already.
    HasAccess {
        name: String,
    },
    NotForSale {
        name: String,
    },
    /// The company cannot pay for them.
    TooExpensive {
        name: String,
        short: crate::prices::Shortfall,
    },
}

impl AccessRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            AccessRefusal::UnknownTerritory { .. } => "UnknownTerritory",
            AccessRefusal::HasAccess { .. } => "HasAccess",
            AccessRefusal::NotForSale { .. } => "NotForSale",
            AccessRefusal::TooExpensive { .. } => "AccessTooExpensive",
        }
    }
}

/// Which of a haul's two ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    /// Where the train arrived.
    To,
    /// Where it last stopped before, which need not be where the goods were
    /// made.
    From,
}

/// An amount of this year and of the years before.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Amount {
    year: f32,
    before: f32,
}

impl Amount {
    fn read(&self, this_year: bool) -> f64 {
        let before = if this_year { 0.0 } else { self.before };
        f64::from(self.year + before)
    }
}

/// What was hauled to and from each territory. The company is the only one, so
/// the game's counters are its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Hauls {
    /// By territory and way, of one cargo by its number or of all.
    loads: BTreeMap<(i32, Way, Option<usize>), Amount>,
    revenue: BTreeMap<(i32, Way), Amount>,
}

impl Hauls {
    /// What a company's record has of each territory, its cargoes by their slots, which
    /// begin at 1.
    pub fn of_the_record(accounts: &[TerritoryAccount]) -> Hauls {
        let mut hauls = Hauls::default();
        let amount = |counter: Counter| Amount {
            year: counter.this_year,
            before: counter.prior_years,
        };
        for (territory, account) in (0..).zip(accounts) {
            for (way, all, paid, cargoes) in [
                (
                    Way::To,
                    account.loads_to,
                    account.revenue_to,
                    &account.cargo_to,
                ),
                (
                    Way::From,
                    account.loads_from,
                    account.revenue_from,
                    &account.cargo_from,
                ),
            ] {
                let by_cargo = cargoes.iter().enumerate().skip(1);
                let by_cargo = by_cargo.map(|(slot, one)| (Some(slot - 1), *one));
                for (cargo, one) in std::iter::once((None, all)).chain(by_cargo) {
                    if one != Counter::default() {
                        hauls.loads.insert((territory, way, cargo), amount(one));
                    }
                }
                if paid != Counter::default() {
                    hauls.revenue.insert((territory, way), amount(paid));
                }
            }
        }
        hauls
    }

    /// Counts what a car brought, as it arrives (`0x004abf00`).
    pub fn count(
        &mut self,
        from: Option<i32>,
        to: Option<i32>,
        cargo: usize,
        loads: f32,
        paid: f32,
    ) {
        for (territory, way) in [(from, Way::From), (to, Way::To)] {
            let Some(territory) = territory else {
                continue;
            };
            for cargo in [None, Some(cargo)] {
                self.loads.entry((territory, way, cargo)).or_default().year += loads;
            }
            self.revenue.entry((territory, way)).or_default().year += paid;
        }
    }

    pub fn loads(&self, territory: i32, way: Way, cargo: Option<usize>, this_year: bool) -> f64 {
        let held = self.loads.get(&(territory, way, cargo));
        held.map_or(0.0, |amount| amount.read(this_year))
    }

    pub fn revenue(&self, territory: i32, way: Way, this_year: bool) -> f64 {
        let held = self.revenue.get(&(territory, way));
        held.map_or(0.0, |amount| amount.read(this_year))
    }

    pub fn end_year(&mut self) {
        for amount in self.loads.values_mut().chain(self.revenue.values_mut()) {
            amount.before += amount.year;
            amount.year = 0.0;
        }
    }

    /// The counters as text, for the session's digest.
    pub fn canonical(&self) -> String {
        let mut out = String::new();
        let bits = |amount: &Amount| {
            let [year, before] = [amount.year, amount.before].map(f32::to_bits);
            format!("{year:x} {before:x}")
        };
        for ((territory, way, cargo), amount) in &self.loads {
            let cargo = cargo.map_or("all".to_string(), |cargo| cargo.to_string());
            out.push_str(&format!(" {way:?} {territory} {cargo} {}", bits(amount)));
        }
        for ((territory, way), amount) in &self.revenue {
            out.push_str(&format!(" paid {way:?} {territory} {}", bits(amount)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> Territories {
        let one = |id, name: &str, restricted, drawn_as| Territory {
            id,
            name: name.to_string(),
            restricted,
            price: 5_000,
            drawn_as,
        };
        // Two rows: a country with a region in it, and its neighbour.
        Territories::new(
            vec![
                one(1, "Home", false, 1),
                one(2, "Abroad", true, 2),
                one(3, "Region", true, 1),
            ],
            vec![1, 3, 2, 1, 1, 2],
            3,
        )
        .expect("whole rows")
    }

    #[test]
    fn a_region_counts_for_itself_and_takes_the_rights_of_what_it_is_drawn_as() {
        let map = map();
        let access = map.at_the_founding();
        let rights = Rights {
            map: &map,
            access: &access,
            free: false,
            dear: None,
        };
        assert_eq!(map.counted_at([100.0, 10.0]), Some(3));
        assert_eq!(map.at([100.0, 10.0]).unwrap().name, "Home");
        assert_eq!(rights.lacking([100.0, 10.0]), None);
        let abroad = rights.lacking([200.0, 10.0]).expect("no rights");
        assert_eq!(
            (abroad.name.as_str(), abroad.price),
            ("Abroad", Some(5_000))
        );
        assert_eq!(map.at([-1.0, 10.0]), None);
        assert_eq!(map.at([276.1, 10.0]), None, "not the next row");
        let names: Vec<&str> = map.shown().iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["Home", "Abroad"]);
    }

    #[test]
    fn borders_are_drawn_between_countries_and_not_round_a_region_or_at_sea() {
        // Between columns 1 and 2, and not round the region.
        let lines = map().borders(&[], |_, _| false);
        assert_eq!(lines, [[[184.0, 46.0], [184.0, 138.0]]]);
        assert_eq!(
            map().borders(&[], |_, _| true),
            Vec::<[WorldPoint; 2]>::new()
        );
        // A corner is cut.
        let mut corner = map();
        corner.cells = vec![1, 1, 1, 1, 1, 2];
        let lines = corner.borders(&[], |_, _| false);
        assert_eq!(lines, [[[184.0, 138.0], [230.0, 92.0]]]);
        // The region that a goal asks about.
        assert_eq!(map().borders(&[3], |_, _| false).len(), 4);
    }

    #[test]
    fn a_line_is_asked_about_at_the_middle_of_each_piece() {
        let middles = piece_middles(&[[0.0, 0.0], [50.0, 0.0], [99.0, 0.0]]);
        let along: Vec<f64> = middles.iter().map(|at| at[0].round()).collect();
        assert_eq!(along, [17.0, 50.0, 83.0]);
        // Half a piece over the border is still this side.
        assert_eq!(piece_middles(&[[0.0, 0.0], [20.0, 0.0]]), [[10.0, 0.0]]);
        assert_eq!(piece_middles(&[[3.0, 4.0]]), [[3.0, 4.0]]);
    }
}
