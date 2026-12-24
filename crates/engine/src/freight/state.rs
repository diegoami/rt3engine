//! The canonical text of a running model: what it holds beyond its map, in
//! one fixed order, floats by their bits. Hash it for a digest; read it back
//! to go on.

use std::fmt::Write;
use std::sync::{Arc, OnceLock};

use super::cells::{Lanes, Plane, LANES};
use super::stops::Memory;
use super::{Books, Draw, Flow, Freight, FreightError, FreightMap, Works, MAX_PRICE};
use crate::rng::SplitMix64;

const HEAD: &str = "freight 1";

/// How many states [`Freight::unhashed_like`] knows again: an undo brings back one
/// from some orders ago.
const REMEMBERED: usize = 8;

/// What a plane holds that is part of the state.
#[derive(Debug)]
struct Goods {
    price: Vec<Lanes<u16>>,
    demand: Vec<Lanes<u16>>,
    stock: Vec<Lanes<f32>>,
}

impl Goods {
    fn of(plane: &Plane) -> Goods {
        Goods {
            price: plane.price.clone(),
            demand: plane.demand.clone(),
            stock: plane.stock.clone(),
        }
    }

    /// Whether the plane has these goods to the bit, which is how they are hashed. It
    /// takes the goods apart, so that a part added to them is not left out here.
    fn are_of(&self, plane: &Plane) -> bool {
        let Goods {
            price,
            demand,
            stock,
        } = self;
        price.as_flattened() == plane.price.as_flattened()
            && demand.as_flattened() == plane.demand.as_flattened()
            && same_bits(stock.as_flattened(), plane.stock.as_flattened())
    }
}

/// Whether two lists of floats are the same to the bit: zero is not minus zero, and what
/// is no number is itself.
fn same_bits(a: &[f32], b: &[f32]) -> bool {
    let differ = |(a, b): (&[f32], &[f32])| {
        let bits = a.iter().zip(b).map(|(a, b)| a.to_bits() ^ b.to_bits());
        bits.fold(0, |all, one| all | one) != 0
    };
    a.len() == b.len() && !a.chunks(1024).zip(b.chunks(1024)).any(differ)
}

/// The cells of a state, which are most of it.
#[derive(Debug)]
struct Cells {
    place: Vec<(usize, usize)>,
    planes: Vec<Goods>,
}

impl Cells {
    fn of(freight: &Freight) -> Cells {
        Cells {
            place: freight.place.clone(),
            planes: freight.planes.iter().map(Goods::of).collect(),
        }
    }

    /// Whether the model has these cells, all of them compared.
    fn are_of(&self, freight: &Freight) -> bool {
        let Cells { place, planes } = self;
        *place == freight.place
            && planes.len() == freight.planes.len()
            && planes
                .iter()
                .zip(&freight.planes)
                .all(|(goods, plane)| goods.are_of(plane))
    }
}

/// All that is hashed: the hash is of these and nothing else.
#[derive(Debug)]
struct Hashed {
    head: String,
    cells: Arc<Cells>,
}

impl Hashed {
    fn digest(&self) -> [u8; 32] {
        let Hashed { head, cells } = self;
        let Cells { place, planes } = &**cells;
        let count = planes.first().map_or(0, |plane| plane.price.len());
        let mut bytes = Vec::with_capacity(head.len() + count * place.len() * 8);
        bytes.extend_from_slice(head.as_bytes());
        for cell in 0..count {
            for &(plane, lane) in place {
                let plane = &planes[plane];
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

/// A state on its way to its digest ([`Freight::unhashed`]). A copy is the same state,
/// and it is hashed once for all of them.
#[derive(Debug, Clone)]
pub struct Unhashed(Arc<(Hashed, OnceLock<[u8; 32]>)>);

impl Unhashed {
    /// What [`Freight::digest`] would have given.
    pub fn digest(self) -> [u8; 32] {
        let (hashed, digest) = &*self.0;
        *digest.get_or_init(|| hashed.digest())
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
        if self.keeps_books {
            let _ = writeln!(out, "profits {:016x}", self.profits.to_bits());
            for (index, works) in self.works.iter().enumerate() {
                if !self.map.kinds[works.kind].industry {
                    continue;
                }
                let (books, owned) = (&works.books, u8::from(works.owned));
                let _ = write!(out, "books {index} {owned} {}", books.built);
                let lines = [&books.revenue, &books.material, &books.overhead];
                for sum in lines.into_iter().flatten() {
                    let _ = write!(out, " {:08x}", sum.to_bits());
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
        self.unhashed_like(&mut Vec::new())
    }

    /// [`Freight::unhashed`], by a caller that keeps the last states: one of them that is
    /// this state, compared whole and to the bit, is given again, and so is not hashed
    /// again. An order seldom changes the cells, and often nothing.
    pub fn unhashed_like(&self, recent: &mut Vec<Unhashed>) -> Unhashed {
        let head = self.state_head();
        let last = recent.last().map(|last| &last.0 .0.cells);
        let cells = match last.filter(|cells| cells.are_of(self)) {
            Some(cells) => Arc::clone(cells),
            None => {
                recent.clear();
                Arc::new(Cells::of(self))
            }
        };
        // These cells were compared, so only a state that has them is this one.
        let known = recent.iter().position(|known| {
            let Hashed {
                head: other,
                cells: of,
            } = &known.0 .0;
            Arc::ptr_eq(of, &cells) && *other == head
        });
        let state = match known {
            Some(index) => recent.remove(index),
            None => Unhashed(Arc::new((Hashed { head, cells }, OnceLock::new()))),
        };
        if recent.len() == REMEMBERED {
            recent.remove(0);
        }
        recent.push(state.clone());
        state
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
                        owned: false,
                        books: Books::default(),
                    };
                    if works.kind >= kinds || works.cell >= cells {
                        return Err(parts.wrong("a building the map has no place for"));
                    }
                    freight.works.push(works);
                }
                "profits" => {
                    freight.keep_books();
                    freight.profits = f64::from_bits(parts.bits()?);
                }
                "books" => {
                    let index: usize = parts.number()?;
                    let owned = parts.number::<u8>()? != 0;
                    let mut books = Books::new(parts.number()?);
                    for sum in [&mut books.revenue, &mut books.material, &mut books.overhead]
                        .into_iter()
                        .flatten()
                    {
                        *sum = f32::from_bits(parts.bits32()?);
                    }
                    let works = freight.works.get_mut(index);
                    let works = works.ok_or_else(|| parts.wrong("another building"))?;
                    (works.owned, works.books) = (owned, books);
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

#[cfg(test)]
mod tests {
    use super::super::{
        BuildingKind, Cargo, Ground, Land, Output, Outside, Placed, Recipe, Special, CELL_SIDE,
    };
    use super::*;

    fn land() -> Land {
        let (cols, rows) = (6 * CELL_SIDE, 4 * CELL_SIDE);
        Land {
            cols,
            rows,
            heights: vec![10.0; cols * rows],
            classes: vec![0; cols * rows],
        }
    }

    /// A mine that sends out what no one wants, with passengers and two stations.
    fn freight() -> Freight {
        let cargo = |name: &str| Cargo {
            name: name.to_owned(),
            price: 30_000.0,
            factor: 0.1,
            from_year: 1800,
            offered: true,
            express: false,
        };
        let mine = BuildingKind {
            name: "Mine".to_owned(),
            industry: true,
            port: false,
            special: Special::None,
            capacity: 0.0,
            cost: 200_000.0,
            upgradeable: false,
            recipes: vec![Recipe {
                output: Some((0, 12.0)),
                inputs: Vec::new(),
                years: (1800, 9999),
            }],
        };
        let map = FreightMap {
            ground: Ground::new(&land()).expect("ground"),
            cargo: vec![cargo("Ore"), cargo("Fuel")],
            kinds: vec![mine],
            buildings: vec![Placed {
                kind: 0,
                x: 6.0,
                z: 6.0,
                size: 1,
                town: 0,
            }],
            start_year: 1850,
            economy: 2,
            opening: Vec::new(),
        };
        let mut freight = Freight::new(map, 7, 1).expect("freight");
        freight.warm_up();
        freight.keep_books();
        freight.open_stop(3, 6.0, 6.0).expect("a station");
        freight
    }

    /// Every part of the state changes the digest, also where the last states are kept:
    /// what is the same but for one part, or for one bit of it, is hashed anew.
    #[test]
    fn a_change_of_any_part_is_seen_where_the_last_states_are_kept() {
        type Change = (&'static str, fn(&mut Freight));
        let changes: [Change; 20] = [
            ("clock", |freight| freight.quarter += 1),
            ("warm-up", |freight| freight.warm_up += 1),
            ("start", |freight| freight.map.start_year += 1),
            ("draws", |freight| freight.rng.state ^= 1),
            ("made", |freight| freight.flow[1].made += 1.0),
            ("used", |freight| freight.flow[1].used += 1.0),
            ("wasted", |freight| freight.planes[0].wasted[1] += 1.0),
            ("size", |freight| freight.works[0].size += 1),
            ("upgraded", |freight| freight.works[0].upgraded ^= true),
            ("profit", |freight| freight.works[0].profit_score += 1.0),
            ("supply", |freight| freight.works[0].supply_score += 1.0),
            ("owner", |freight| freight.works[0].owned ^= true),
            ("books", |freight| freight.works[0].books.revenue[0] += 1.0),
            ("profits", |freight| freight.profits += 1.0),
            ("economy", |freight| freight.economy += 1),
            ("events", |freight| {
                let output = Output {
                    all: [1.0; 2],
                    cargo: vec![1.0; 2],
                };
                let made = [false, true].map(|owned| ((owned, 0), output.clone()));
                freight.outside = Some(Outside {
                    price: vec![2.0; 2],
                    made: made.into_iter().collect(),
                    lands: Default::default(),
                });
            }),
            ("station", |freight| freight.stops.list[0].x += 1.0),
            ("price", |freight| freight.planes[0].price[5][1] ^= 1),
            ("demand", |freight| {
                *freight.planes[0].demand.last_mut().expect("a cell") = [1; LANES];
            }),
            // Equal to the zero it was, but for the bit of its sign.
            ("stock", |freight| {
                let stock = &mut freight.planes[0].stock[23][1];
                assert_eq!(stock.to_bits(), 0);
                *stock = -0.0;
            }),
        ];
        let whole = freight();
        let digest = whole.digest();
        for (part, change) in changes {
            let mut other = whole.clone();
            change(&mut other);
            let mut recent = Vec::new();
            assert_eq!(whole.unhashed_like(&mut recent).digest(), digest, "{part}");
            let seen = other.unhashed_like(&mut recent).digest();
            assert_ne!(seen, digest, "{part}");
            assert_eq!(seen, other.digest(), "{part}");
            assert_eq!(whole.unhashed_like(&mut recent).digest(), digest, "{part}");
        }
    }

    /// A state that comes back is not hashed again, and one that is no number is itself.
    #[test]
    fn a_state_that_comes_back_is_known() {
        let mut freight = freight();
        freight.planes[0].stock[0][0] = f32::NAN;
        let mut recent = Vec::new();
        let first = freight.unhashed_like(&mut recent);
        let again = freight.unhashed_like(&mut recent);
        assert!(Arc::ptr_eq(&first.0, &again.0));
        // A station, and its undoing.
        let mut built = freight.clone();
        built.open_stop(4, 10.0, 6.0).expect("a station");
        let other = built.unhashed_like(&mut recent);
        assert!(!Arc::ptr_eq(&first.0, &other.0));
        assert!(Arc::ptr_eq(&first.0 .0.cells, &other.0 .0.cells));
        let back = freight.unhashed_like(&mut recent);
        assert!(Arc::ptr_eq(&first.0, &back.0));
        assert_eq!(recent.len(), 2);
        // Only so many are kept, and none of other cells.
        for draws in 0..20 {
            built.rng.state = draws;
            built.unhashed_like(&mut recent);
        }
        assert_eq!(recent.len(), REMEMBERED);
        built.planes[0].price[0][0] ^= 1;
        built.unhashed_like(&mut recent);
        assert_eq!(recent.len(), 1);
    }
}
