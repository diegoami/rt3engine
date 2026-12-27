//! The canonical text of a running model: what it holds beyond its map, in
//! one fixed order, floats by their bits. Hash it for a digest; read it back
//! to go on.

use std::fmt::Write;

use super::cells::{Lanes, Plane, LANES};
use super::grow::Growing;
use super::stops::Memory;
use super::{
    Books, Draw, Flow, Freight, FreightError, FreightMap, IndustryOwner, Plan, Works, MAX_PRICE,
};
use crate::rng::SplitMix64;

const HEAD: &str = "freight 1";

/// What a plane holds that is part of the state.
#[derive(Debug)]
struct Goods {
    price: Vec<Lanes<u16>>,
    demand: Vec<Lanes<u16>>,
    stock: Vec<Lanes<f32>>,
}

/// A state on its way to its digest ([`Freight::unhashed`]).
#[derive(Debug)]
pub struct Unhashed {
    head: String,
    place: Vec<(usize, usize)>,
    planes: Vec<Goods>,
}

impl Unhashed {
    /// What [`Freight::digest`] would have given.
    pub fn digest(self) -> [u8; 32] {
        let cells = self.planes.first().map_or(0, |plane| plane.price.len());
        let mut bytes = self.head.into_bytes();
        bytes.reserve(cells * self.place.len() * 8);
        for cell in 0..cells {
            for &(plane, lane) in &self.place {
                let plane = &self.planes[plane];
                let mut one = [0; 8];
                one[..2].copy_from_slice(&plane.price[cell][lane].to_le_bytes());
                one[2..4].copy_from_slice(&plane.demand[cell][lane].to_le_bytes());
                one[4..].copy_from_slice(&plane.stock[cell][lane].to_bits().to_le_bytes());
                bytes.extend_from_slice(&one);
            }
        }
        rt3_kit::save::sha256(&bytes)
    }
}

impl Freight {
    /// Two models with the same map are in the same state exactly when their
    /// texts are equal.
    pub fn state(&self) -> String {
        let mut out = self.state_head();
        self.write_cells(&mut out);
        out
    }

    /// Everything but the cells.
    fn state_head(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "{HEAD}\nclock {} {} {}\nrandom {:016x}",
            self.quarter, self.warm_up, self.map.start_year, self.rng.state
        );
        for (index, cargo) in self.map.cargo.iter().enumerate() {
            let flow = self.flow(index);
            let _ = writeln!(
                out,
                "cargo {:016x} {:016x} {:016x} {}",
                flow.made.to_bits(),
                flow.used.to_bits(),
                flow.wasted.to_bits(),
                cargo.name
            );
        }
        for works in &self.works {
            let _ = writeln!(
                out,
                "building {} {} {} {} {:08x} {:08x}",
                works.kind,
                works.cell,
                works.size,
                u8::from(works.upgraded),
                works.profit_score.to_bits(),
                works.supply_score.to_bits()
            );
        }
        if let Some(loads) = &self.town_loads {
            out.push_str("town-loads");
            for (id, total) in loads {
                let _ = write!(out, " {id}:{:016x}", total.to_bits());
            }
            out.push('\n');
            for (index, works) in self.works.iter().enumerate() {
                if works.year_loads != 0.0 {
                    let _ = writeln!(
                        out,
                        "building-loads {index} {:016x}",
                        works.year_loads.to_bits()
                    );
                }
            }
        }
        if self.keeps_books {
            let _ = writeln!(out, "profits {:016x}", self.profits.to_bits());
            for (company, profit) in &self.rival_profits {
                let _ = writeln!(out, "rival-profit {company} {:016x}", profit.to_bits());
            }
            for (index, works) in self.works.iter().enumerate() {
                if !self.map.kinds[works.kind].industry {
                    continue;
                }
                let books = &works.books;
                let _ = write!(
                    out,
                    "books {index} {} {}",
                    works.owner.encoded(),
                    books.built
                );
                let lines = [&books.revenue, &books.material, &books.overhead];
                for sum in lines.into_iter().flatten() {
                    let _ = write!(out, " {:08x}", sum.to_bits());
                }
                out.push('\n');
            }
        }
        if let Some(slots) = &self.slots {
            out.push_str("slots");
            for slot in slots {
                let _ = match slot {
                    Some(building) => write!(out, " {building}"),
                    None => write!(out, " -"),
                };
            }
            out.push('\n');
        }
        // Where the towns change, their line says which are gone.
        if self.change.is_none() && self.works.iter().any(|works| works.gone) {
            out.push_str("gone");
            let all = self.works.iter().enumerate();
            for (index, _) in all.filter(|(_, works)| works.gone) {
                let _ = write!(out, " {index}");
            }
            out.push('\n');
        }
        if let Some(change) = &self.change {
            let (draws, density) = (change.draws.state, change.density.to_bits());
            let _ = write!(out, "towns {draws:016x} {density:08x}");
            for (index, _) in self
                .works
                .iter()
                .enumerate()
                .filter(|(_, works)| works.gone)
            {
                let _ = write!(out, " {index}");
            }
            out.push('\n');
            if let Some(growing) = &change.growing {
                out.push_str("sizes");
                for (size, hauled) in growing.sizes.iter().zip(&growing.hauled) {
                    let sums = [*size, hauled.loads, hauled.dollars].map(f64::to_bits);
                    let _ = write!(out, " {:016x} {:016x} {:016x}", sums[0], sums[1], sums[2]);
                }
                out.push('\n');
            }
        }
        self.write_outside(&mut out);
        for stop in &self.stops.list {
            // A larger one than all that are built says so.
            let size = match stop.size {
                0 => String::new(),
                size => format!("-{size}"),
            };
            let _ = write!(
                out,
                "station{size} {} {:016x} {:016x}",
                stop.id,
                stop.x.to_bits(),
                stop.z.to_bits()
            );
            for (cargo, memory) in stop.memory.iter().enumerate() {
                if *memory != Memory::default() {
                    let (draw, fetch) = (memory.draw.to_bits(), memory.fetch.to_bits());
                    let _ = write!(out, " {cargo}:{draw:08x}:{fetch:08x}:{}", memory.asked);
                    if let Some((to, when)) = memory.sent {
                        let _ = write!(out, ":{to}:{when}");
                    }
                }
            }
            out.push('\n');
        }
        if let Some(express) = &self.express {
            express.write(&mut out);
        }
        out
    }

    fn write_cells(&self, out: &mut String) {
        let cargoes = self.map.cargo.len();
        for cell in 0..self.map.ground.cells() {
            let _ = write!(out, "cell {cell}");
            for cargo in 0..cargoes {
                let (plane, lane) = self.place[cargo];
                let plane = &self.planes[plane];
                let (price, demand) = (plane.price[cell][lane], plane.demand[cell][lane]);
                let stock = plane.stock[cell][lane];
                if price != 0 || demand != 0 || stock.to_bits() != 0 {
                    let _ = write!(out, " {cargo}:{price}:{demand}:{:08x}", stock.to_bits());
                }
            }
            out.push('\n');
        }
    }

    /// A hash of all that [`Freight::state`] says, quicker to take than the
    /// text's.
    pub fn digest(&self) -> [u8; 32] {
        self.unhashed().digest()
    }

    /// The state as it is now, for its digest to be taken elsewhere.
    pub fn unhashed(&self) -> Unhashed {
        let goods = |plane: &Plane| Goods {
            price: plane.price.clone(),
            demand: plane.demand.clone(),
            stock: plane.stock.clone(),
        };
        Unhashed {
            head: self.state_head(),
            place: self.place.clone(),
            planes: self.planes.iter().map(goods).collect(),
        }
    }

    /// Goes on from a [`Freight::state`] over the map it was made on. The
    /// buildings are the state's, so the map's list is not read.
    pub fn resume(map: FreightMap, state: &str) -> Result<Freight, FreightError> {
        Freight::resume_with(map, None, state)
    }

    /// [`Freight::resume`] of a model with passengers, mail and troops, which are drawn
    /// as `draws` says ([`Freight::let_travel`]).
    pub fn resume_with(
        map: FreightMap,
        draws: Option<Vec<Draw>>,
        state: &str,
    ) -> Result<Freight, FreightError> {
        Freight::resume_changing(map, draws, None, state)
    }

    /// [`Freight::resume_with`] of a model whose towns change by a plan
    /// ([`Freight::let_towns_change`]).
    pub fn resume_changing(
        map: FreightMap,
        draws: Option<Vec<Draw>>,
        plan: Option<Plan>,
        state: &str,
    ) -> Result<Freight, FreightError> {
        let kinds = map.kinds.len();
        let (buildings, opening) = (map.buildings.clone(), map.opening.clone());
        let mut freight = Freight::new(
            FreightMap {
                buildings: Vec::new(),
                opening: Vec::new(),
                ..map
            },
            0,
            0,
        )?;
        for plane in &mut freight.planes {
            plane.price.fill([0; LANES]);
        }
        if let Some(draws) = draws {
            freight.let_travel(draws, 0);
        }
        if let Some(plan) = plan {
            freight.plan_towns(plan);
            // The state says whether their sizes change too.
            freight.let_towns_change(1);
        }
        let cells = freight.map.ground.cells();
        let cargoes = freight.map.cargo.len();
        let mut lines = state.lines().enumerate();
        if lines.next().map(|(_, line)| line) != Some(HEAD) {
            return Err(FreightError(format!("not a state of {HEAD:?}")));
        }
        let (mut clock, mut random, mut cargo, mut cell) = (false, false, 0, 0);
        for (number, line) in lines {
            let mut parts = Parts {
                fields: line.split(' '),
                line: number + 1,
            };
            if let Some(read) = freight.read_outside(line) {
                read?;
                continue;
            }
            if let Some(fits) = freight.read_express(line) {
                if !fits {
                    return Err(parts.wrong("other passengers, mail or troops"));
                }
                continue;
            }
            match parts.next()? {
                "clock" => {
                    freight.quarter = parts.number()?;
                    freight.warm_up = parts.number()?;
                    if parts.number::<i32>()? != freight.map.start_year {
                        return Err(parts.wrong("another start year"));
                    }
                    clock = true;
                }
                "random" => {
                    freight.rng = SplitMix64::new(parts.bits()?);
                    random = true;
                }
                "cargo" => {
                    let flow = Flow {
                        made: f64::from_bits(parts.bits()?),
                        used: f64::from_bits(parts.bits()?),
                        wasted: f64::from_bits(parts.bits()?),
                    };
                    let name = parts.fields.by_ref().collect::<Vec<_>>().join(" ");
                    if freight.map.cargo.get(cargo).map(|c| &c.name) != Some(&name) {
                        return Err(parts.wrong("another cargo"));
                    }
                    freight.flow[cargo] = flow;
                    let (plane, lane) = freight.place[cargo];
                    freight.planes[plane].wasted[lane] = flow.wasted;
                    cargo += 1;
                }
                "building" => {
                    let works = Works {
                        kind: parts.number()?,
                        cell: parts.number()?,
                        size: parts.number()?,
                        upgraded: parts.number::<u8>()? != 0,
                        profit_score: f32::from_bits(parts.bits32()?),
                        supply_score: f32::from_bits(parts.bits32()?),
                        owner: IndustryOwner::Unowned,
                        gone: false,
                        books: Books::default(),
                        year_loads: 0.0,
                    };
                    if works.kind >= kinds || works.cell >= cells {
                        return Err(parts.wrong("a building the map has no place for"));
                    }
                    freight.works.push(works);
                }
                "town-loads" => {
                    if freight.town_loads.is_some() {
                        return Err(parts.wrong("town loads already read"));
                    }
                    let mut totals = std::collections::BTreeMap::new();
                    for entry in parts.fields.by_ref() {
                        let mut field = Parts {
                            fields: entry.split(':'),
                            line: number + 1,
                        };
                        let id = field.number()?;
                        let loads = f64::from_bits(field.bits()?);
                        if field.fields.next().is_some()
                            || !loads.is_finite()
                            || loads < 0.0
                            || totals.insert(id, loads).is_some()
                        {
                            return Err(field.wrong("invalid town loads"));
                        }
                    }
                    freight.town_loads = Some(totals);
                }
                "building-loads" => {
                    let index: usize = parts.number()?;
                    let loads = f64::from_bits(parts.bits()?);
                    if freight.town_loads.is_none() || !loads.is_finite() || loads < 0.0 {
                        return Err(parts.wrong("invalid building loads"));
                    }
                    let works = freight
                        .works
                        .get_mut(index)
                        .ok_or_else(|| parts.wrong("another building"))?;
                    works.year_loads = loads;
                }
                "towns" => {
                    let (draws, density) = (parts.bits()?, f32::from_bits(parts.bits32()?));
                    let Some(change) = &mut freight.change else {
                        return Err(parts.wrong("towns that change, and no plan"));
                    };
                    (change.draws, change.density) = (SplitMix64::new(draws), density);
                    while let Some(gone) = parts.fields.next() {
                        let gone = gone.parse().ok();
                        let works = gone.and_then(|gone: usize| freight.works.get_mut(gone));
                        works.ok_or_else(|| parts.wrong("another building"))?.gone = true;
                    }
                }
                "gone" => {
                    while let Some(gone) = parts.fields.next() {
                        let gone = gone.parse().ok();
                        let works = gone.and_then(|gone: usize| freight.works.get_mut(gone));
                        works.ok_or_else(|| parts.wrong("another building"))?.gone = true;
                    }
                }
                "slots" => {
                    let mut slots = Vec::new();
                    for slot in parts.fields.by_ref() {
                        let building = slot.parse().ok().filter(|one| *one < freight.works.len());
                        if building.is_none() && slot != "-" {
                            return Err(parts.wrong("another building"));
                        }
                        slots.push(building);
                    }
                    freight.slots = Some(slots);
                }
                "sizes" => {
                    let Some(change) = &mut freight.change else {
                        return Err(parts.wrong("sizes that change, and no plan"));
                    };
                    let mut growing = Growing::new(&change.plan);
                    for (size, hauled) in growing.sizes.iter_mut().zip(&mut growing.hauled) {
                        *size = f64::from_bits(parts.bits()?);
                        hauled.loads = f64::from_bits(parts.bits()?);
                        hauled.dollars = f64::from_bits(parts.bits()?);
                    }
                    if parts.fields.next().is_some() {
                        return Err(parts.wrong("another number of towns"));
                    }
                    change.growing = Some(growing);
                }
                "profits" => {
                    freight.keep_books();
                    freight.profits = f64::from_bits(parts.bits()?);
                }
                "rival-profit" => {
                    let company = parts.number()?;
                    let profit = f64::from_bits(parts.bits()?);
                    if !freight.keeps_books
                        || !profit.is_finite()
                        || freight.rival_profits.insert(company, profit).is_some()
                    {
                        return Err(parts.wrong("invalid rival industry profit"));
                    }
                }
                "books" => {
                    let index: usize = parts.number()?;
                    let owner = IndustryOwner::decoded(parts.number()?)
                        .ok_or_else(|| parts.wrong("an invalid industry owner"))?;
                    let mut books = Books::new(parts.number()?);
                    for sum in [&mut books.revenue, &mut books.material, &mut books.overhead]
                        .into_iter()
                        .flatten()
                    {
                        *sum = f32::from_bits(parts.bits32()?);
                    }
                    let works = freight.works.get_mut(index);
                    let works = works.ok_or_else(|| parts.wrong("another building"))?;
                    (works.owner, works.books) = (owner, books);
                }
                what @ ("station" | "station-1" | "station-2") => {
                    let size = match what {
                        "station-2" => 2,
                        "station-1" => 1,
                        _ => 0,
                    };
                    let id = parts.number()?;
                    let (x, z) = (f64::from_bits(parts.bits()?), f64::from_bits(parts.bits()?));
                    freight.open_stop_of(id, [x, z], size)?;
                    let stop = freight.stops.list.last_mut().expect("just opened");
                    for entry in parts.fields.by_ref() {
                        let mut parts = Parts {
                            fields: entry.split(':'),
                            line: number + 1,
                        };
                        let index: usize = parts.number()?;
                        let memory = Memory {
                            draw: f32::from_bits(parts.bits32()?),
                            fetch: f32::from_bits(parts.bits32()?),
                            asked: parts.number()?,
                            sent: match parts.fields.clone().next() {
                                Some(_) => Some((parts.number()?, parts.number()?)),
                                None => None,
                            },
                        };
                        *stop
                            .memory
                            .get_mut(index)
                            .ok_or_else(|| parts.wrong("another cargo"))? = memory;
                    }
                }
                "cell" => {
                    if parts.number::<usize>()? != cell || cell >= cells {
                        return Err(parts.wrong("a cell out of order"));
                    }
                    for entry in parts.fields.by_ref() {
                        let mut parts = Parts {
                            fields: entry.split(':'),
                            line: number + 1,
                        };
                        let index: usize = parts.number()?;
                        if index >= cargoes {
                            return Err(parts.wrong("another cargo"));
                        }
                        let price = parts.number()?;
                        if price > MAX_PRICE {
                            return Err(parts.wrong("a price out of range"));
                        }
                        freight.set_demand(cell, index, parts.number()?);
                        let (plane, lane) = freight.place[index];
                        let plane = &mut freight.planes[plane];
                        plane.price[cell][lane] = price;
                        plane.stock[cell][lane] = f32::from_bits(parts.bits32()?);
                    }
                    cell += 1;
                }
                _ => return Err(parts.wrong("an unknown entry")),
            }
        }
        let whole = freight.outside_fits();
        if !(whole && clock && random && cargo == cargoes && cell == cells) {
            return Err(FreightError("the state is cut short".to_owned()));
        }
        (freight.map.buildings, freight.map.opening) = (buildings, opening);
        freight.survey();
        freight.survey_express();
        Ok(freight)
    }
}

struct Parts<'a, I: Iterator<Item = &'a str>> {
    fields: I,
    line: usize,
}

impl<'a, I: Iterator<Item = &'a str>> Parts<'a, I> {
    fn wrong(&self, what: &str) -> FreightError {
        FreightError(format!("state line {}: {what}", self.line))
    }

    fn next(&mut self) -> Result<&'a str, FreightError> {
        self.fields.next().ok_or_else(|| self.wrong("too short"))
    }

    fn number<T: std::str::FromStr>(&mut self) -> Result<T, FreightError> {
        let field = self.next()?;
        field.parse().map_err(|_| self.wrong("not a number"))
    }

    fn bits(&mut self) -> Result<u64, FreightError> {
        let field = self.next()?;
        u64::from_str_radix(field, 16).map_err(|_| self.wrong("not a number"))
    }

    fn bits32(&mut self) -> Result<u32, FreightError> {
        let field = self.next()?;
        u32::from_str_radix(field, 16).map_err(|_| self.wrong("not a number"))
    }
}
