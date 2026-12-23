//! Freight without a railway: the original's grid of prices, demands and
//! stocks (`docs/evidence/freight-movement-v1.md`, #379).
//!
//! The map is a grid of coarse cells, and each holds a price, a demand and a
//! stock of every freight cargo. Buildings make and use up cargo in their own
//! cell once a month. Twice a month a cell wastes a little stock, moves its
//! prices, and passes goods to the neighbour that pays best after the way
//! there. No carts or boats exist: a river is a cheap edge.
//!
//! The rules are the executable's; the addresses beside them are its
//! functions. What this module chooses for itself is listed in
//! `docs/evidence/freight-model-v1.md`.
//!
//! **Determinism.** Cells, buildings and cargoes are visited in index order,
//! draws come from one seeded stream, and the arithmetic is addition,
//! subtraction, multiplication and division of f64 and rounding to f32, which
//! IEEE 754 fixes on every platform. No power, root or sine is taken.
//!
//! Nothing runs this model in a session yet.

mod cells;
mod ground;
mod load;
mod settle;
mod state;
mod works;

pub use ground::{Ground, Land, CELL_SIDE, DIRECTIONS};
pub use load::{load, Loaded, Site};
pub use settle::{settle, Class, Model, Settlement, Town, Trait};
pub use works::{BuildingKind, Recipe, Special};

use crate::rng::SplitMix64;

/// Dollars in one unit of a stored price.
pub const PRICE_UNIT: i32 = 16;
/// Parts of a load in one unit of a stored demand.
const DEMAND_UNIT: f64 = 1024.0;
/// Years a new game runs alone before it opens (`0x00437b20`).
pub const WARM_UP_YEARS: u32 = 3;

pub const DAYS_A_MONTH: u32 = 28;
pub const MONTHS_A_YEAR: u32 = 12;
const QUARTERS_A_MONTH: u64 = DAYS_A_MONTH as u64 * 4;
const QUARTERS_A_YEAR: u64 = QUARTERS_A_MONTH * MONTHS_A_YEAR as u64;

/// A cargo set is a word with a bit for each index.
const MAX_CARGO: usize = 64;

/// A freight cargo. Its index in [`FreightMap::cargo`] is its name everywhere
/// in the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Cargo {
    pub name: String,
    /// Dollars for a load.
    pub price: f32,
    /// How fast it spoils and how dear it is to move.
    pub factor: f32,
    /// The first year it exists.
    pub from_year: i32,
    /// Something in the scenario makes it.
    pub offered: bool,
    /// Passengers, mail and troops, which this model leaves alone.
    pub express: bool,
}

/// A building on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Index into [`FreightMap::kinds`].
    pub kind: usize,
    /// Position in terrain cells.
    pub x: f64,
    pub z: f64,
    /// The `.bty` size word its rates are multiplied by.
    pub size: u32,
    /// The id of the town or region it belongs to, 0 for none.
    pub town: u16,
}

/// Everything the model starts from, as plain values.
#[derive(Debug, Clone, PartialEq)]
pub struct FreightMap {
    pub ground: Ground,
    /// By index, at most 64.
    pub cargo: Vec<Cargo>,
    pub kinds: Vec<BuildingKind>,
    pub buildings: Vec<Placed>,
    /// The year the game opens. The warm-up comes before it.
    pub start_year: i32,
    /// 0 to 4, from depression to boom.
    pub economy: usize,
    /// The stored price of each cargo in each cell, cell after cell, in units
    /// of [`PRICE_UNIT`]. Empty to start every cell at the base prices.
    pub opening: Vec<u16>,
}

impl FreightMap {
    fn works(&self, placed: &Placed) -> Result<Works, FreightError> {
        let fail = |detail: &str| Err(FreightError(format!("a building {detail}")));
        let Some(cell) = self.ground.cell_at(placed.x, placed.z) else {
            return fail("stands off the map");
        };
        if placed.kind >= self.kinds.len() {
            return fail("is of no known kind");
        }
        Ok(Works {
            kind: placed.kind,
            cell,
            size: placed.size,
            upgraded: false,
            profit_score: 0.0,
            supply_score: 0.0,
        })
    }
}

/// What a building keeps from month to month.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Works {
    kind: usize,
    cell: usize,
    size: u32,
    upgraded: bool,
    /// How well it has done lately, by profit and by supply, −6 to 36.
    profit_score: f32,
    supply_score: f32,
}

/// Loads of one cargo since the run began.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Flow {
    pub made: f64,
    pub used: f64,
    pub wasted: f64,
}

/// What an advance could not take on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreightError(String);

impl std::fmt::Display for FreightError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FreightError {}

/// A running freight model.
#[derive(Debug, Clone, PartialEq)]
pub struct Freight {
    map: FreightMap,
    works: Vec<Works>,
    rng: SplitMix64,
    /// Quarter-days run since the start of the warm-up.
    quarter: u64,
    warm_up: u64,
    /// By `cell × cargoes + cargo`.
    price: Vec<u16>,
    demand: Vec<u16>,
    stock: Vec<f32>,
    flow: Vec<Flow>,
    /// Derived: the cargoes an industry in a cell makes, those a factory
    /// there takes in, and whether a port stands there.
    makes: Vec<u64>,
    takes: Vec<u64>,
    port: Vec<bool>,
    /// Derived: the day of the fortnight a cell is updated on, by the low
    /// byte of its index.
    turn: [u8; 256],
}

impl Freight {
    /// Starts `warm_up_years` before the map's year, with empty stocks and no
    /// demand. [`Freight::warm_up`] then brings the game to its opening.
    pub fn new(map: FreightMap, seed: u64, warm_up_years: u32) -> Result<Freight, FreightError> {
        let fail = |detail: String| Err(FreightError(detail));
        let (cells, cargoes) = (map.ground.cells(), map.cargo.len());
        if cargoes == 0 || cargoes > MAX_CARGO {
            return fail(format!("{cargoes} cargoes, 1 to {MAX_CARGO} fit"));
        }
        if map.economy > 4 {
            return fail(format!("economy {} is not 0 to 4", map.economy));
        }
        if !map.opening.is_empty() && map.opening.len() != cells * cargoes {
            return fail(format!(
                "{} opening prices for {cells} cells of {cargoes} cargoes",
                map.opening.len()
            ));
        }
        if let Some(kind) = map.kinds.iter().find(|kind| !kind.fits(cargoes)) {
            return fail(format!("{}: a recipe names no cargo", kind.name));
        }
        let works = map
            .buildings
            .iter()
            .map(|placed| map.works(placed))
            .collect::<Result<Vec<_>, _>>()?;
        let price = if map.opening.is_empty() {
            let base: Vec<u16> = map
                .cargo
                .iter()
                .map(|cargo| (cargo.price as i32 / PRICE_UNIT) as u16)
                .collect();
            base.repeat(cells)
        } else {
            map.opening.clone()
        };
        let mut freight = Freight {
            works,
            rng: SplitMix64::new(seed),
            quarter: 0,
            warm_up: u64::from(warm_up_years) * QUARTERS_A_YEAR,
            price,
            demand: vec![0; cells * cargoes],
            stock: vec![0.0; cells * cargoes],
            flow: vec![Flow::default(); cargoes],
            makes: Vec::new(),
            takes: Vec::new(),
            port: Vec::new(),
            turn: turns(),
            map,
        };
        freight.survey();
        Ok(freight)
    }

    /// Puts up a building during the game. It has its first run at once and
    /// asks for ten months of what it takes in.
    pub fn build(&mut self, placed: &Placed) -> Result<(), FreightError> {
        self.works.push(self.map.works(placed)?);
        self.map.buildings.push(placed.clone());
        self.survey();
        self.work(self.works.len() - 1, true);
        Ok(())
    }

    /// Runs what is left of the warm-up.
    pub fn warm_up(&mut self) {
        while self.warming_up() {
            self.quarter_day();
        }
    }

    /// Whether the game has not opened yet: prices move three times as fast
    /// and cells look four cells away.
    pub fn warming_up(&self) -> bool {
        self.quarter < self.warm_up
    }

    pub fn advance_day(&mut self) {
        loop {
            self.quarter_day();
            if self.quarter.is_multiple_of(4) {
                return;
            }
        }
    }

    pub fn advance_month(&mut self) {
        for _ in 0..DAYS_A_MONTH {
            self.advance_day();
        }
    }

    /// One step of the original's clock (`0x0040ab50`): a quarter of the
    /// cells whose turn it is, and on the last quarter of a week a quarter of
    /// the buildings.
    fn quarter_day(&mut self) {
        if self.quarter.is_multiple_of(QUARTERS_A_YEAR) {
            self.survey();
        }
        let day = (self.quarter % QUARTERS_A_MONTH / 4) as usize + 1;
        let quarter = (self.quarter % 4) as usize + 1;
        // 0x00450030.
        for cell in (quarter % 4..self.map.ground.cells()).step_by(4) {
            if usize::from(self.turn[cell % 256]) == day % 14 {
                self.waste_and_price(cell);
                self.spread(cell);
            }
        }
        // 0x00413580.
        if quarter == 4 && day.is_multiple_of(7) {
            for index in (day / 7 % 4..self.works.len()).step_by(4) {
                self.work(index, false);
            }
        }
        self.quarter += 1;
        if self.quarter == self.warm_up {
            self.survey();
        }
    }

    /// The calendar year. The warm-up counts through the years before the
    /// start.
    pub fn year(&self) -> i32 {
        let years = |quarters: u64| (quarters / QUARTERS_A_YEAR) as i32;
        self.map.start_year - years(self.warm_up) + years(self.quarter)
    }

    /// 1 to 12.
    pub fn month(&self) -> u32 {
        (self.quarter % QUARTERS_A_YEAR / QUARTERS_A_MONTH) as u32 + 1
    }

    /// Whether the cargo is on the map now (`0x0041e220`). The warm-up judges
    /// by the start year.
    pub fn is_traded(&self, cargo: usize) -> bool {
        let year = if self.warming_up() {
            self.map.start_year
        } else {
            self.year()
        };
        let cargo = &self.map.cargo[cargo];
        cargo.offered && year >= cargo.from_year
    }

    /// Whether this model moves it: traded and not express.
    fn is_freight(&self, cargo: usize) -> bool {
        self.is_traded(cargo) && !self.map.cargo[cargo].express
    }

    /// Finds again what each cell makes, takes in and has a port for
    /// (`0x0042c680`), which changes with the year and the buildings.
    fn survey(&mut self) {
        let cells = self.map.ground.cells();
        (self.makes, self.takes) = (vec![0; cells], vec![0; cells]);
        self.port = vec![false; cells];
        for index in 0..self.works.len() {
            let works = &self.works[index];
            let (cell, kind) = (works.cell, &self.map.kinds[works.kind]);
            self.port[cell] |= kind.port;
            if !kind.industry {
                continue;
            }
            let (mut makes, mut takes) = (0, 0);
            for recipe in &kind.recipes {
                let Some((made, _)) = recipe.output else {
                    continue;
                };
                if self.applies(recipe) {
                    makes |= 1 << made;
                    for (cargo, _) in &recipe.inputs {
                        takes |= 1 << cargo;
                    }
                }
            }
            self.makes[cell] |= makes;
            if kind.is_factory() {
                self.takes[cell] |= takes;
            }
        }
    }

    pub fn map(&self) -> &FreightMap {
        &self.map
    }

    fn at(&self, cell: usize, cargo: usize) -> usize {
        cell * self.map.cargo.len() + cargo
    }

    /// Dollars for a load.
    pub fn price(&self, cell: usize, cargo: usize) -> i32 {
        i32::from(self.price[self.at(cell, cargo)]) * PRICE_UNIT
    }

    /// About the loads wanted in a year.
    pub fn demand(&self, cell: usize, cargo: usize) -> f64 {
        f64::from(self.demand[self.at(cell, cargo)]) / DEMAND_UNIT
    }

    /// Loads lying in the cell.
    pub fn stock(&self, cell: usize, cargo: usize) -> f64 {
        f64::from(self.stock[self.at(cell, cargo)])
    }

    /// Puts loads into a cell, as a train would, or takes them out down to
    /// nothing. What it moves is counted as made or used.
    pub fn add_stock(&mut self, cell: usize, cargo: usize, loads: f64) {
        let at = self.at(cell, cargo);
        let before = f64::from(self.stock[at]);
        self.stock[at] = (before + loads).max(0.0) as f32;
        let change = f64::from(self.stock[at]) - before;
        self.flow[cargo].made += change.max(0.0);
        self.flow[cargo].used += (-change).max(0.0);
    }

    pub fn flow(&self, cargo: usize) -> Flow {
        self.flow[cargo]
    }

    /// How many buildings have upgraded themselves.
    pub fn upgrades(&self) -> usize {
        self.works.iter().filter(|works| works.upgraded).count()
    }
}

/// The original fills the table once, from its own generator with a fixed
/// seed (`0x00450030`, `0x00518be0`), so a cell's days are the same in every
/// game.
fn turns() -> [u8; 256] {
    let mut state = 0x61u32;
    std::array::from_fn(|_| {
        state = state
            .wrapping_mul(0x41c6_4e6d)
            .wrapping_add(0x3039)
            .wrapping_add(i32::from((state >> 16) as i16) as u32);
        ((state & 0x7fff_ffff) % 14) as u8
    })
}
