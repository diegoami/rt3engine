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
//! IEEE 754 fixes on every platform. No power is taken, and a root, a sine or a cosine only
//! as `crate::exact` gives it.
//!
//! A session runs it through [`crate::carriage`], which also has the stations and
//! the train.

mod books;
mod cells;
mod change;
mod draws;
mod express;
mod ground;
mod grow;
mod load;
mod once;
mod opening;
mod outside;
mod overview;
mod settle;
mod standing;
mod state;
mod stops;
mod sweep;
mod works;

pub use books::{Books, YEARS_KEPT};
pub use cells::spoils_in_a_year;
pub use change::{Changed, Plan, Wider, TOWNS_NAMED_VERSION, TOWNS_VERSION};
pub use draws::{OpeningDraws, OPENING_NUMBERS, OPENING_VERSION};
pub use express::{keeps, post_cells, Draw, Party, Waiting, INNS, KINDS, PATIENCE};
pub use ground::{Ground, Land, CELL_SIDE, DIRECTIONS};
pub use grow::{growth, Grower, Hauled, Year};
pub(crate) use load::load_saved;
pub use load::{load, load_corrected, load_corrected_with, load_with, Loaded, Site};
pub use opening::Field;
pub use outside::{Output, Outside};
pub use overview::Overview;
pub use settle::{settle, sizes, Class, Model, Settlement, Town, Trait};
pub use standing::{Bodies, Covered, HALF_TRACK, OBSTACLES_VERSION};
pub use state::Unhashed;
pub use stops::{Offer, Taken, LEAST_LOADS};
pub use sweep::keep_to_one_core;
pub use works::{BuildingKind, Recipe, Special};

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::rng::SplitMix64;
use cells::{Plane, Rates, LANES};
use express::Express;
use stops::Stops;

/// World units a terrain cell.
pub const CELL_UNITS: f64 = 92.0;
/// Dollars in one unit of a stored price.
pub const PRICE_UNIT: i32 = 16;
/// The highest stored price the cells can work with, and the highest base price
/// that stays under it at its dearest. The original's cargoes stay under half.
const MAX_PRICE: u16 = (((1 << 11) - 1) << 4) - 1;
const MAX_BASE_PRICE: f32 = 280_000.0;
/// Parts of a load in one unit of a stored demand.
const DEMAND_UNIT: f64 = 1024.0;
/// Years a new game runs alone before it opens (`0x00437b20`).
pub const WARM_UP_YEARS: u32 = 3;

pub const DAYS_A_MONTH: u32 = 28;
pub const MONTHS_A_YEAR: u32 = 12;
const QUARTERS_A_WEEK: u64 = 7 * 4;
pub const QUARTERS_A_MONTH: u64 = DAYS_A_MONTH as u64 * 4;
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
    /// Passengers, mail and troops, which are no goods: [`express`] has them.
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
    fn works(&self, placed: &Placed, year: i32) -> Result<Works, FreightError> {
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
            owner: IndustryOwner::Unowned,
            gone: false,
            books: Books::new(year),
            year_loads: 0.0,
        })
    }
}

/// Who holds an industry in the freight model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IndustryOwner {
    #[default]
    Unowned,
    Player,
    Rival(u32),
}

impl IndustryOwner {
    fn encoded(self) -> u64 {
        match self {
            Self::Unowned => 0,
            Self::Player => 1,
            Self::Rival(company) => u64::from(company) + 2,
        }
    }

    fn decoded(value: u64) -> Option<Self> {
        match value {
            0 => Some(Self::Unowned),
            1 => Some(Self::Player),
            rival => u32::try_from(rival - 2).ok().map(Self::Rival),
        }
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
    owner: IndustryOwner,
    /// It went, and only its place in the list is left.
    gone: bool,
    books: Books,
    year_loads: f64,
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
    /// Where each cargo is kept: its plane and its lane.
    place: Vec<(usize, usize)>,
    planes: Vec<Plane>,
    /// Loads made and used by cargo since the run began. The planes count what
    /// is wasted.
    flow: Vec<Flow>,
    /// The stations, and with them what their trains can fetch.
    stops: Stops,
    /// Derived: the freight on the map now, and which of it each cell wants.
    active: u64,
    wanted: Vec<u64>,
    /// Derived: the directions goods can take out of a cell. They leave the land
    /// or the water where one of the two cells has a port.
    open: Vec<u8>,
    /// Derived: the day of the fortnight a cell is updated on, by the low
    /// byte of its index.
    turn: [u8; 256],
    /// What the company's industries earned since it was last asked.
    profits: f64,
    /// What a rival's industries earned since the last payment, by company.
    rival_profits: BTreeMap<u32, f64>,
    /// Gigawatt-hours that power plants made since that was last asked, by who has them: 0
    /// for the player, a company's number, and `None` for nobody. No part of the state: it is
    /// asked each week in games that count it.
    power: BTreeMap<Option<u32>, f32>,
    /// Whether the books and the owners are part of the state.
    keeps_books: bool,
    /// The state of the economy: the map's until something changes it.
    economy: usize,
    /// What the events of a scenario do to it.
    outside: Option<Outside>,
    /// The passengers, mail and troops, in a game that has them.
    express: Option<Box<Express>>,
    /// What the towns build by, and the step of a game whose towns change.
    plan: Option<Arc<Plan>>,
    change: Option<Box<change::Change>>,
    /// The original's list of buildings: by its slots, the building that stands in each. `None`
    /// in games where each new one comes last ([`Freight::let_reuse_slots`]).
    slots: Option<Vec<Option<usize>>>,
    /// Loads last year and the house-size allowance, by the town that has the buildings.
    town_loads: Option<BTreeMap<u16, f64>>,
    /// All cargo was made before the game ([`Freight::make_once`]): the cells of the stations
    /// where no train takes anything on.
    once: Option<Vec<usize>>,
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
        if let Some(cargo) = map
            .cargo
            .iter()
            .find(|cargo| !(0.0..=MAX_BASE_PRICE).contains(&cargo.price))
        {
            return fail(format!("{}: price {}", cargo.name, cargo.price));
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
            .map(|placed| map.works(placed, map.start_year - warm_up_years as i32))
            .collect::<Result<Vec<_>, _>>()?;
        // Together what is on the map together, so that a plane of the rest
        // need not run. The first three lead ([`cells::far_looks`]).
        let mut order: Vec<usize> = (0..cargoes).collect();
        order.sort_by_key(|&cargo| match cargo {
            0..3 => (cargo, false, 0),
            _ => {
                let kind = &map.cargo[cargo];
                (3, kind.express || !kind.offered, kind.from_year)
            }
        });
        let mut place = vec![(0, 0); cargoes];
        let mut planes = Vec::new();
        for (index, lanes) in order.chunks(LANES).enumerate() {
            let mut plane = Plane {
                cargo: [None; LANES],
                price: vec![[0; LANES]; cells],
                demand: vec![[0; LANES]; cells],
                stock: vec![[0.0; LANES]; cells],
                wasted: [0.0; LANES],
                makes: Vec::new(),
                takes: Vec::new(),
                rates: Rates::default(),
            };
            for (lane, &cargo) in lanes.iter().enumerate() {
                place[cargo] = (index, lane);
                plane.cargo[lane] = Some(cargo);
                let base = (map.cargo[cargo].price as i32 / PRICE_UNIT) as u16;
                for (cell, price) in plane.price.iter_mut().enumerate() {
                    price[lane] = *map.opening.get(cell * cargoes + cargo).unwrap_or(&base);
                    if price[lane] > MAX_PRICE {
                        return fail(format!("{}: price {}", map.cargo[cargo].name, price[lane]));
                    }
                }
            }
            planes.push(plane);
        }
        let mut freight = Freight {
            works,
            rng: SplitMix64::new(seed),
            quarter: 0,
            warm_up: u64::from(warm_up_years) * QUARTERS_A_YEAR,
            place,
            planes,
            flow: vec![Flow::default(); cargoes],
            stops: Stops::default(),
            active: 0,
            wanted: vec![0; cells],
            open: Vec::new(),
            turn: turns(),
            profits: 0.0,
            rival_profits: BTreeMap::new(),
            power: BTreeMap::new(),
            keeps_books: false,
            economy: map.economy,
            outside: None,
            express: None,
            plan: None,
            change: None,
            slots: None,
            town_loads: None,
            once: None,
            map,
        };
        freight.survey();
        Ok(freight)
    }

    /// Has the buildings stand in a list as the original's do: one that goes leaves its slot
    /// free, and a new one takes the lowest that is. Travellers choose by that order. `saved`
    /// has the slot of each in a save; without it they stand one after the other.
    pub fn let_reuse_slots(&mut self, saved: Option<&[usize]>) {
        let mut slots = Vec::new();
        for index in 0..self.works.len() {
            let slot = saved.map_or(index, |saved| saved[index]);
            if slots.len() <= slot {
                slots.resize(slot + 1, None);
            }
            slots[slot] = Some(index).filter(|index| !self.works[*index].gone);
        }
        if saved.is_some() && !slots.is_empty() {
            // The original numbers from 1.
            slots.remove(0);
        }
        self.slots = Some(slots);
    }

    /// A building goes, and leaves its slot free.
    fn leave(&mut self, building: usize) {
        self.works[building].gone = true;
        for slot in self.slots.iter_mut().flatten() {
            if *slot == Some(building) {
                *slot = None;
            }
        }
    }

    /// Puts up a building during the game. It has its first run at once and
    /// asks for ten months of what it takes in. Its place among the buildings.
    pub fn build(&mut self, placed: &Placed) -> Result<usize, FreightError> {
        let index = self.raise(placed)?;
        self.survey();
        self.survey_express();
        self.work(index, true);
        Ok(index)
    }

    /// Puts a building on the map and no more: [`Freight::build`] says what is left.
    fn raise(&mut self, placed: &Placed) -> Result<usize, FreightError> {
        self.works.push(self.map.works(placed, self.year())?);
        self.map.buildings.push(placed.clone());
        let index = self.works.len() - 1;
        if let Some(slots) = &mut self.slots {
            // The lowest that is free (`0x00518900`).
            match slots.iter_mut().find(|slot| slot.is_none()) {
                Some(slot) => *slot = Some(index),
                None => slots.push(Some(index)),
            }
        }
        Ok(index)
    }

    /// Runs what is left of the warm-up.
    pub fn warm_up(&mut self) {
        self.advance_to(self.warm_up);
    }

    /// Whether the game has not opened yet: prices move three times as fast
    /// and cells look four cells away.
    pub fn warming_up(&self) -> bool {
        self.quarter < self.warm_up
    }

    /// Quarter-days since the opening.
    pub fn quarters(&self) -> u64 {
        self.quarter.saturating_sub(self.warm_up)
    }

    /// Runs to a number of quarter-days since the opening. It never goes back.
    pub fn advance_quarters(&mut self, quarters: u64) {
        self.advance_to(self.warm_up + quarters);
    }

    pub fn advance_day(&mut self) {
        self.advance_to((self.quarter / 4 + 1) * 4);
    }

    pub fn advance_month(&mut self) {
        self.advance_to(self.quarter + QUARTERS_A_MONTH);
    }

    /// Runs the original's clock (`0x0040ab50`), week by week: the cells whose
    /// turn it is, a quarter of them each quarter of a day, and at the week's end
    /// a quarter of the buildings. A long way in one call is quicker than in
    /// many, and comes to the same.
    fn advance_to(&mut self, quarter: u64) {
        if self.once.is_some() {
            // Nothing is made, used, moved or wasted any more.
            self.quarter = quarter;
            self.stops.quarter = quarter;
            return;
        }
        while self.quarter < quarter {
            if self.quarter.is_multiple_of(QUARTERS_A_YEAR) {
                self.survey();
            }
            let week = self.quarter / QUARTERS_A_WEEK;
            let end = quarter.min((week + 1) * QUARTERS_A_WEEK);
            self.stops.quarter = self.quarter;
            self.sweep(self.quarter, end);
            // 0x00413580.
            if end.is_multiple_of(QUARTERS_A_WEEK) {
                let first = (week as usize + 1) % 4;
                for index in (first..self.works.len()).step_by(4) {
                    if !self.works[index].gone {
                        self.work(index, false);
                    }
                }
                self.week_of_express(first, end);
                if end.is_multiple_of(QUARTERS_A_MONTH) {
                    self.stops.quarter = end;
                    self.stops.fade();
                }
            }
            self.quarter = end;
            if end.is_multiple_of(QUARTERS_A_YEAR) {
                self.close_town_loads();
                self.works
                    .iter_mut()
                    .for_each(|works| works.books.end_year());
            }
            if self.quarter == self.warm_up {
                self.survey();
            }
        }
    }

    /// Goes on from a save's own activity: what each town's buildings did last year, by the
    /// town's id, and what each building did in this one, by its place.
    pub(crate) fn go_on_with_town_loads(&mut self, towns: BTreeMap<u16, f64>, year: &[f64]) {
        self.town_loads = Some(towns);
        for (works, loads) in self.works.iter_mut().zip(year) {
            works.year_loads = *loads;
        }
    }

    /// Keep a year's actual building activity for a rival's town valuation.
    fn close_town_loads(&mut self) {
        let Some(plan) = &self.plan else { return };
        if self.town_loads.is_none() {
            return;
        }
        let mut totals = BTreeMap::new();
        for (index, placed) in self.standing().filter(|(_, placed)| placed.town != 0) {
            let house = plan
                .rules
                .traits
                .get(placed.kind)
                .is_some_and(|kind| kind.class == Class::House);
            let size = if house {
                0.12 * f64::from(placed.size)
            } else {
                0.0
            };
            *totals.entry(placed.town).or_default() += self.works[index].year_loads + size;
        }
        for works in &mut self.works {
            works.year_loads = 0.0;
        }
        self.town_loads = Some(totals);
    }

    /// The houses that stand in the town with a marker, in terrain cells, counted by size, and
    /// how many buildings of any kind do.
    pub(crate) fn town_houses(&self, [x, z]: [f64; 2]) -> Option<(u32, usize)> {
        let rules = &self.plan.as_ref()?.rules;
        let mut towns = rules.towns.iter();
        let town = towns.find(|town| !town.region && town.x == x && town.z == z)?;
        let own = || {
            self.standing()
                .filter(|(_, placed)| placed.town == town.id)
                .map(|(_, placed)| placed)
        };
        let houses = own().filter(|placed| self.is_house(placed));
        let sizes = houses.map(|placed| placed.size).sum();
        Some((sizes, own().count()))
    }

    /// How much stands in the town with a marker, in terrain cells, as the original counts it for
    /// the stars under its name (`docs/evidence/town-stars-v1.md`): houses by their size, 5 for an
    /// industry, 3 for a port and 2 for any other building.
    pub(crate) fn town_standing(&self, [x, z]: [f64; 2]) -> Option<u32> {
        let rules = &self.plan.as_ref()?.rules;
        let mut towns = rules.towns.iter();
        let town = towns.find(|town| !town.region && town.x == x && town.z == z)?;
        let counts = |placed: &Placed| match rules.traits.get(placed.kind) {
            Some(kind) if kind.class == Class::House => placed.size,
            Some(kind) if kind.at_shore => 3,
            Some(kind) if kind.class == Class::Industry => 5,
            _ => 2,
        };
        let own = self.standing().filter(|(_, one)| one.town == town.id);
        Some(own.map(|(_, one)| counts(one)).sum())
    }

    fn is_house(&self, placed: &Placed) -> bool {
        let rules = self.plan.as_ref().map(|plan| &plan.rules);
        let traits = rules.and_then(|rules| rules.traits.get(placed.kind));
        traits.is_some_and(|kind| kind.class == Class::House)
    }

    /// The same of every town, by its id; `None` in a game that does not keep them.
    pub fn town_loads(&self) -> Option<&BTreeMap<u16, f64>> {
        self.town_loads.as_ref()
    }

    /// The last complete year's loads and house allowance at a town's marker, in terrain cells.
    pub(crate) fn recorded_town_loads(&self, [x, z]: [f64; 2]) -> Option<f64> {
        let loads = self.town_loads.as_ref()?;
        let town = self
            .plan
            .as_ref()?
            .rules
            .towns
            .iter()
            .find(|town| !town.region && town.x == x && town.z == z)?;
        Some(loads.get(&town.id).copied().unwrap_or_default())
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
    /// (`0x0042c680`), and the rates of the cargoes, all of which change with
    /// the year and the buildings.
    fn survey(&mut self) {
        let cells = self.map.ground.cells();
        let freight: Vec<bool> = (0..self.map.cargo.len())
            .map(|cargo| self.is_freight(cargo))
            .collect();
        let set = freight.iter().enumerate();
        self.active = set.fold(0, |set, (cargo, &on)| set | u64::from(on) << cargo);
        let (years, warm) = (self.year() - self.map.start_year, self.warming_up());
        for plane in &mut self.planes {
            let kinds = plane.cargo.map(|cargo| {
                let cargo = cargo.filter(|&cargo| freight[cargo])?;
                let kind = &self.map.cargo[cargo];
                Some((kind.price, kind.factor))
            });
            plane.rates = Rates::new(years, self.economy, warm, kinds);
            (plane.makes, plane.takes) = (vec![0; cells], vec![0; cells]);
        }
        self.show_prices();
        let mut port = vec![false; cells];
        for index in 0..self.works.len() {
            let works = &self.works[index];
            if works.gone {
                continue;
            }
            let (cell, kind) = (works.cell, &self.map.kinds[works.kind]);
            port[cell] |= kind.port;
            if !kind.industry {
                continue;
            }
            for recipe in &kind.recipes {
                let Some((made, _)) = recipe.output else {
                    continue;
                };
                if self.applies(recipe) {
                    let (plane, lane) = self.place[made];
                    self.planes[plane].makes[cell] |= 1 << lane;
                    if kind.is_factory() {
                        for &(cargo, _) in &recipe.inputs {
                            let (plane, lane) = self.place[cargo];
                            self.planes[plane].takes[cell] |= 1 << lane;
                        }
                    }
                }
            }
        }
        let ground = &self.map.ground;
        self.open = ground.near.iter().map(|&(_, alike)| alike).collect();
        for cell in (0..cells).filter(|&cell| port[cell]) {
            self.open[cell] = ground.near[cell].0;
            for way in ground.ways(cell, 1) {
                self.open[ground.next(cell, way, 1)] |= 1 << ((way + 4) % 8);
            }
        }
    }

    pub fn map(&self) -> &FreightMap {
        &self.map
    }

    /// Dollars for a load, with what events do to it.
    pub fn price(&self, cell: usize, cargo: usize) -> i32 {
        let (plane, lane) = self.place[cargo];
        self.planes[plane].shown(cell, lane)
    }

    /// About the loads wanted in a year.
    pub fn demand(&self, cell: usize, cargo: usize) -> f64 {
        let (plane, lane) = self.place[cargo];
        f64::from(self.planes[plane].demand[cell][lane]) / DEMAND_UNIT
    }

    /// Loads lying in the cell.
    pub fn stock(&self, cell: usize, cargo: usize) -> f64 {
        let (plane, lane) = self.place[cargo];
        f64::from(self.planes[plane].stock[cell][lane])
    }

    fn stock_mut(&mut self, cell: usize, cargo: usize) -> &mut f32 {
        let (plane, lane) = self.place[cargo];
        &mut self.planes[plane].stock[cell][lane]
    }

    fn set_demand(&mut self, cell: usize, cargo: usize, demand: u16) {
        let (plane, lane) = self.place[cargo];
        self.planes[plane].demand[cell][lane] = demand;
        self.wanted[cell] &= !(1 << cargo);
        self.wanted[cell] |= u64::from(demand != 0) << cargo;
    }

    /// Puts loads into a cell, as a train would, or takes them out down to
    /// nothing. What it moves is counted as made or used.
    pub fn add_stock(&mut self, cell: usize, cargo: usize, loads: f64) {
        let stock = self.stock_mut(cell, cargo);
        let before = f64::from(*stock);
        *stock = (before + loads).max(0.0) as f32;
        let change = f64::from(*stock) - before;
        self.flow[cargo].made += change.max(0.0);
        self.flow[cargo].used += (-change).max(0.0);
    }

    /// Copies the original's cell state without counting it as production or demand met.
    fn import_cells(&mut self, cells: &[rt3_kit::tiles::TileRecord]) -> Result<(), FreightError> {
        let cargoes = self.map.cargo.len();
        if self.map.ground.cells() != cells.len() || cargoes >= rt3_kit::tiles::ARRAY_LEN {
            return Err(FreightError("saved freight cells do not fit".into()));
        }
        for (cell, record) in cells.iter().enumerate() {
            for cargo in 0..cargoes {
                let slot = cargo + 1;
                let stock = record.values_f32[slot];
                if !stock.is_finite() || stock < 0.0 {
                    return Err(FreightError(format!(
                        "invalid stock at cell {cell}, cargo {slot}"
                    )));
                }
                let (plane, lane) = self.place[cargo];
                self.planes[plane].price[cell][lane] = record.first_u16[slot];
                self.set_demand(cell, cargo, record.second_u16[slot]);
                *self.stock_mut(cell, cargo) = stock;
            }
        }
        Ok(())
    }

    /// What the buildings within `reach` terrain cells of each place make and use in a year,
    /// roughly: a factory at the rate it keeps to at least, and an eighth of a load for the
    /// size of each building (`0x00420d40`, which counts what a town made and used).
    pub fn loads_about(&self, places: &[[f64; 2]], reach: f64) -> Vec<f64> {
        const FOR_ITS_SIZE: f64 = 0.12;
        const AT_LEAST: f64 = 0.35;
        let mut sums = vec![0.0; places.len()];
        for (index, placed) in self.standing() {
            let works = &self.works[index];
            let mut near = places.iter().enumerate().filter(|(_, at)| {
                let [x, z] = [at[0] - placed.x, at[1] - placed.z];
                x * x + z * z <= reach * reach
            });
            let Some(first) = near.next().map(|(index, _)| index) else {
                continue;
            };
            let kind = &self.map.kinds[works.kind];
            let mut loads = 0.0;
            let mut runs_on_goods = false;
            for recipe in kind.recipes.iter().filter(|recipe| self.applies(recipe)) {
                let used: f64 = recipe.inputs.iter().map(|(_, loads)| *loads).sum();
                match recipe.output {
                    Some((_, made)) if recipe.inputs.is_empty() => loads += made,
                    Some(_) => runs_on_goods = true,
                    None => loads += used,
                }
            }
            if runs_on_goods {
                loads += kind.capacity * AT_LEAST;
            }
            let size = f64::from(works.size);
            let worth = size * (FOR_ITS_SIZE + loads * if works.upgraded { 2.0 } else { 1.0 });
            sums[first] += worth;
            for (index, _) in near {
                sums[index] += worth;
            }
        }
        sums
    }

    pub fn flow(&self, cargo: usize) -> Flow {
        let (plane, lane) = self.place[cargo];
        Flow {
            wasted: self.planes[plane].wasted[lane],
            ..self.flow[cargo]
        }
    }

    /// How many buildings have upgraded themselves.
    pub fn upgrades(&self) -> usize {
        let works = self.works.iter();
        works.filter(|works| works.upgraded && !works.gone).count()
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

#[cfg(test)]
mod town_load_tests {
    use super::*;

    #[test]
    fn saved_cells_keep_the_original_lanes_without_making_cargo() {
        use rt3_kit::tiles::{TileRecord, ARRAY_LEN, PRESENCE_BYTES};

        let land = Land {
            cols: 4,
            rows: 4,
            heights: vec![0.0; 16],
            classes: vec![0; 16],
        };
        let ground = Ground::new(&land).unwrap();
        let cells = ground.cells();
        let map = FreightMap {
            ground,
            cargo: ["Ore", "Grain"]
                .into_iter()
                .map(|name| Cargo {
                    name: name.into(),
                    price: 30_000.0,
                    factor: 0.1,
                    from_year: 1800,
                    offered: true,
                    express: false,
                })
                .collect(),
            kinds: Vec::new(),
            buildings: Vec::new(),
            start_year: 1850,
            economy: 2,
            opening: Vec::new(),
        };
        let mut freight = Freight::new(map, 7, 0).unwrap();
        let mut saved = vec![
            TileRecord {
                presence: [0; PRESENCE_BYTES],
                first_u16: [0; ARRAY_LEN],
                second_u16: [0; ARRAY_LEN],
                values_f32: [0.0; ARRAY_LEN],
                fixed: [0; 12],
                entries: Vec::new(),
            };
            cells
        ];
        saved[0].first_u16[1..3].copy_from_slice(&[11, 37]);
        saved[0].second_u16[1..3].copy_from_slice(&[128, 512]);
        saved[0].values_f32[1..3].copy_from_slice(&[0.625, 2.25]);
        freight.import_cells(&saved).unwrap();
        assert_eq!([freight.price(0, 0), freight.price(0, 1)], [176, 592]);
        assert_eq!([freight.demand(0, 0), freight.demand(0, 1)], [0.125, 0.5]);
        assert_eq!([freight.stock(0, 0), freight.stock(0, 1)], [0.625, 2.25]);
        assert_eq!(freight.flow, vec![Flow::default(); 2]);
        assert_eq!(freight.wanted[0], 0b11);
        saved[0].values_f32[2] = f32::NAN;
        assert!(freight.import_cells(&saved).is_err());
    }

    #[test]
    fn town_values_use_the_finished_year_of_registered_buildings() {
        let land = Land {
            cols: 4,
            rows: 4,
            heights: vec![0.0; 16],
            classes: vec![0; 16],
        };
        let kinds = [
            ("Mine", Some((0, 12.0)), vec![]),
            ("House", None, vec![(0, 1.0)]),
        ]
        .into_iter()
        .map(|(name, output, inputs)| BuildingKind {
            name: name.into(),
            industry: false,
            port: false,
            upgradeable: false,
            special: Special::None,
            capacity: 1.0,
            cost: 0.0,
            recipes: vec![Recipe {
                output,
                inputs,
                years: (1800, 2000),
            }],
        })
        .collect();
        let map = FreightMap {
            ground: Ground::new(&land).unwrap(),
            cargo: vec![Cargo {
                name: "Ore".into(),
                price: 30_000.0,
                factor: 0.1,
                from_year: 1800,
                offered: true,
                express: false,
            }],
            kinds,
            buildings: vec![
                Placed {
                    kind: 0,
                    x: 2.0,
                    z: 2.0,
                    size: 1,
                    town: 1,
                },
                Placed {
                    kind: 1,
                    x: 2.0,
                    z: 2.0,
                    size: 2,
                    town: 2,
                },
            ],
            start_year: 1850,
            economy: 2,
            opening: Vec::new(),
        };
        let towns = [1, 2]
            .into_iter()
            .map(|id| Town {
                id,
                name: id.to_string(),
                region: false,
                x: f64::from(id),
                z: 2.0,
                reach: 4.0,
                size: 50.0,
                style: 0,
                industries: Vec::new(),
            })
            .collect();
        let traits = [Class::Industry, Class::House]
            .into_iter()
            .map(|class| Trait {
                class,
                at_shore: false,
                first_year: 1800,
                allowed: true,
                most: 1,
                weights: [0; 5],
            })
            .collect();
        let plan = Plan {
            land,
            rules: Settlement {
                towns,
                owners: vec![1],
                traits,
                models: Vec::new(),
                economy: 2,
                density: 1.0,
                year: 1850,
                campaign: false,
            },
            sizes: vec![50.0; 2],
            growth: [0.0; 5],
            slow: false,
            moneyless: false,
            fixed: 2,
            seed: 1,
        };
        let mut freight = Freight::new(map.clone(), 1, 0).unwrap();
        freight.plan_towns(plan.clone());
        freight.let_towns_change(1);
        assert_eq!(freight.recorded_town_loads([1.0, 2.0]), None);
        freight.town_loads = Some(BTreeMap::new());
        freight.work(0, false);
        freight.work(1, false);
        assert!(freight.flow(0).made > 0.0 && freight.flow(0).used > 0.0);
        assert_eq!(freight.recorded_town_loads([1.0, 2.0]), Some(0.0));
        assert_eq!(freight.recorded_town_loads([2.0, 2.0]), Some(0.0));

        freight.quarter = QUARTERS_A_YEAR - 1;
        let state = freight.state();
        let mut resumed = Freight::resume_changing(map, None, Some(plan), &state).unwrap();
        assert_eq!(resumed.state(), state);
        freight.advance_to(QUARTERS_A_YEAR);
        resumed.advance_to(QUARTERS_A_YEAR);
        let flow = freight.flow(0);
        assert_eq!(freight.recorded_town_loads([1.0, 2.0]), Some(flow.made));
        assert_eq!(
            freight.recorded_town_loads([2.0, 2.0]),
            Some(flow.used + 0.24)
        );
        assert_eq!(resumed.state(), freight.state());
        freight.work(0, false);
        assert_eq!(freight.recorded_town_loads([1.0, 2.0]), Some(flow.made));
    }
}
