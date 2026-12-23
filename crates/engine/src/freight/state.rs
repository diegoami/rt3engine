//! The canonical text of a running model: what it holds beyond its map, in
//! one fixed order, floats by their bits. Hash it for a digest; read it back
//! to go on.

use std::fmt::Write;

use super::{Flow, Freight, FreightError, FreightMap, Works};
use crate::rng::SplitMix64;

const HEAD: &str = "freight 1";

impl Freight {
    /// Two models with the same map are in the same state exactly when their
    /// texts are equal.
    pub fn state(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "{HEAD}\nclock {} {} {}\nrandom {:016x}",
            self.quarter, self.warm_up, self.map.start_year, self.rng.state
        );
        for (cargo, flow) in self.map.cargo.iter().zip(&self.flow) {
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
        let cargoes = self.map.cargo.len();
        for cell in 0..self.map.ground.cells() {
            let _ = write!(out, "cell {cell}");
            for cargo in 0..cargoes {
                let at = self.at(cell, cargo);
                let (price, demand, stock) = (self.price[at], self.demand[at], self.stock[at]);
                if price != 0 || demand != 0 || stock.to_bits() != 0 {
                    let _ = write!(out, " {cargo}:{price}:{demand}:{:08x}", stock.to_bits());
                }
            }
            out.push('\n');
        }
        out
    }

    /// Goes on from a [`Freight::state`] over the map it was made on. The
    /// buildings are the state's, so the map's list is not read.
    pub fn resume(map: FreightMap, state: &str) -> Result<Freight, FreightError> {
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
        freight.price.fill(0);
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
                    };
                    if works.kind >= kinds || works.cell >= cells {
                        return Err(parts.wrong("a building the map has no place for"));
                    }
                    freight.works.push(works);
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
                        let at = cell * cargoes + index;
                        freight.price[at] = parts.number()?;
                        freight.demand[at] = parts.number()?;
                        freight.stock[at] = f32::from_bits(parts.bits32()?);
                    }
                    cell += 1;
                }
                _ => return Err(parts.wrong("an unknown entry")),
            }
        }
        if !(clock && random && cargo == cargoes && cell == cells) {
            return Err(FreightError("the state is cut short".to_owned()));
        }
        (freight.map.buildings, freight.map.opening) = (buildings, opening);
        freight.survey();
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
