//! What the events of a scenario do to the freight: to prices, to what buildings
//! make and to the state of the economy (`docs/evidence/scenario-effects-v1.md`,
//! #397).
//!
//! A cell keeps its price as it is without them. It is multiplied when somebody
//! reads it to buy, to sell or to run a factory (`0x0042c960`), not when goods look
//! for a better cell (`0x0042c1b0`).

use super::IndustryOwner;
use std::collections::BTreeMap;

use super::{Freight, FreightError};

/// What a building's output is multiplied by.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// Of anything: of a mine or a farm, and of a factory.
    pub all: [f32; 2],
    /// Of each cargo besides.
    pub cargo: Vec<f32>,
}

/// The effects on a model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outside {
    /// What the price of each cargo is multiplied by.
    pub price: Vec<f32>,
    /// What buildings make, by whether the company owns them and the territory
    /// they stand in, 0 for one without an effect of its own. Both of 0 are there.
    pub made: BTreeMap<(bool, i32), Output>,
    /// The territory of each building that stands in one with an effect.
    pub lands: BTreeMap<usize, i32>,
}

impl Outside {
    fn fits(&self, cargoes: usize) -> bool {
        self.price.len() == cargoes
            && [false, true]
                .iter()
                .all(|owned| self.made.contains_key(&(*owned, 0)))
            && self.made.values().all(|made| made.cargo.len() == cargoes)
    }
}

impl Freight {
    /// Lets events change prices and output from now on, in place of what they
    /// changed before; `None` for nothing.
    pub fn set_outside(&mut self, outside: Option<Outside>) {
        let cargoes = self.map.cargo.len();
        self.outside = outside.filter(|outside| outside.fits(cargoes));
        self.show_prices();
    }

    /// The state of the economy, 0 to 4.
    pub fn economy(&self) -> usize {
        self.economy
    }

    /// Changes the state of the economy from now on.
    pub fn set_economy(&mut self, state: usize) {
        if state <= 4 && state != self.economy {
            self.economy = state;
            self.survey();
        }
    }

    /// Tells the cells what their prices are multiplied by.
    pub(super) fn show_prices(&mut self) {
        for plane in &mut self.planes {
            let cargo = plane.cargo;
            let price = |lane: usize| {
                let outside = self.outside.as_ref()?;
                Some(f64::from(outside.price[cargo[lane]?]))
            };
            plane.rates.shown = std::array::from_fn(|lane| price(lane).unwrap_or(1.0));
        }
    }

    /// What a building's output of a cargo is multiplied by, and that without what
    /// is of the cargo alone.
    pub(super) fn output_factor(&self, building: usize, factory: bool, cargo: usize) -> [f64; 2] {
        let Some(outside) = &self.outside else {
            return [1.0; 2];
        };
        let owned = self.works[building].owner == IndustryOwner::Player;
        let land = outside.lands.get(&building).copied().unwrap_or(0);
        let made = outside.made.get(&(owned, land));
        let Some(made) = made.or_else(|| outside.made.get(&(owned, 0))) else {
            return [1.0; 2];
        };
        let all = f64::from(made.all[usize::from(factory)]);
        [all * f64::from(made.cargo[cargo]), all]
    }

    /// Where a building stands, in terrain cells.
    pub fn place_of(&self, building: usize) -> Option<(f64, f64)> {
        let placed = self.map.buildings.get(building)?;
        Some((placed.x, placed.z))
    }

    /// The effects as lines of the state's text.
    pub(super) fn write_outside(&self, out: &mut String) {
        use std::fmt::Write;
        if self.economy != self.map.economy {
            let _ = writeln!(out, "economy {}", self.economy);
        }
        let Some(outside) = &self.outside else {
            return;
        };
        let _ = write!(out, "prices");
        for factor in &outside.price {
            let _ = write!(out, " {:08x}", factor.to_bits());
        }
        out.push('\n');
        for ((owned, land), made) in &outside.made {
            let _ = write!(out, "output {} {land}", u8::from(*owned));
            for factor in made.all.iter().chain(&made.cargo) {
                let _ = write!(out, " {:08x}", factor.to_bits());
            }
            out.push('\n');
        }
        for (building, land) in &outside.lands {
            let _ = writeln!(out, "land {building} {land}");
        }
    }

    /// Takes a line [`Freight::write_outside`] wrote. `None` for another.
    pub(super) fn read_outside(&mut self, line: &str) -> Option<Result<(), FreightError>> {
        let mut fields = line.split(' ');
        let kind = fields.next()?;
        if !matches!(kind, "economy" | "prices" | "output" | "land") {
            return None;
        }
        let wrong = || FreightError(format!("state: {kind} does not read"));
        let factors = |fields: std::str::Split<'_, char>| -> Option<Vec<f32>> {
            let bits = fields.map(|field| u32::from_str_radix(field, 16).ok());
            bits.map(|bits| Some(f32::from_bits(bits?))).collect()
        };
        let mut read = || -> Option<()> {
            match kind {
                "economy" => {
                    let state = fields.next()?.parse().ok()?;
                    self.economy = Some(state).filter(|state| *state <= 4)?;
                }
                "prices" => {
                    let outside = self.outside.get_or_insert_default();
                    outside.price = factors(fields.clone())?;
                }
                "output" => {
                    let owned = fields.next()? != "0";
                    let land = fields.next()?.parse().ok()?;
                    let mut all = factors(fields.clone())?;
                    if all.len() < 2 {
                        return None;
                    }
                    let cargo = all.split_off(2);
                    let made = Output {
                        all: [all[0], all[1]],
                        cargo,
                    };
                    let outside = self.outside.get_or_insert_default();
                    outside.made.insert((owned, land), made);
                }
                _ => {
                    let building = fields.next()?.parse().ok()?;
                    let land = fields.next()?.parse().ok()?;
                    let outside = self.outside.get_or_insert_default();
                    outside.lands.insert(building, land);
                }
            }
            Some(())
        };
        Some(read().ok_or_else(wrong))
    }

    /// Whether what [`Freight::read_outside`] took is whole.
    pub(super) fn outside_fits(&self) -> bool {
        let cargoes = self.map.cargo.len();
        self.outside.as_ref().is_none_or(|one| one.fits(cargoes))
    }
}
