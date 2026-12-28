//! A map whose cargo is made once, before the game starts (`RT3.lng` 3723,
//! `docs/evidence/standing-railways-v1.md`): *War Effort*.

use super::{Freight, Recipe};

/// What a load of such cargo counts for a train that chooses what to take on, and one of the
/// three that go before all others (`0x0047fb98`).
const ANY: f32 = 10_000.0;
const FIRST: f32 = 20_000.0;
const THREE: [&str; 3] = ["Diesel", "Weapons", "Ammunition"];

impl Freight {
    /// Lets buildings do their work once, each as often as the map says and whatever it would
    /// need for it, into empty cells (`0x00410bb3`).
    pub(super) fn make_once(&mut self, works: &[(usize, u8)]) {
        for &(index, times) in works {
            let works = &self.works[index];
            let (cell, kind) = (works.cell, self.map.kinds[works.kind].clone());
            // Several ways to make something from something share the runs (`0x00411054`).
            let made_from = |one: &&Recipe| one.output.is_some() && !one.inputs.is_empty();
            let ways = kind.recipes.iter().filter(|one| self.applies(one));
            let ways = ways.filter(made_from).count().max(1);
            for recipe in &kind.recipes {
                let Some((made, loads)) = recipe.output.filter(|_| self.applies(recipe)) else {
                    continue;
                };
                // What is made from something is counted in loads, the rest in runs, as in
                // the years of any other game.
                let loads = match recipe.inputs.is_empty() {
                    true => loads * f64::from(times),
                    false => f64::from(times) / ways as f64,
                };
                *self.stock_mut(cell, made) += loads as f32;
                self.flow[made].made += loads;
            }
        }
    }

    /// From now on nothing is made, used, moved or wasted, and trains take on whatever a stop
    /// has, but for the stations at these places: those the map keeps what is brought to
    /// (`0x0047fb8a`). A game that is taken over has what is left in its cells.
    pub(crate) fn was_made_once(&mut self, unload_only: &[[f64; 2]]) {
        let ground = &self.map.ground;
        let cells = unload_only
            .iter()
            .filter_map(|at| ground.cell_at(at[0], at[1]));
        self.once = Some(cells.collect());
    }

    /// Whether trains take nothing on at a station, whatever it has.
    pub fn gives_nothing(&self, station: usize) -> bool {
        let kept = self.once.as_deref().unwrap_or_default();
        self.stop_cell(station)
            .is_some_and(|cell| kept.contains(&cell))
    }

    /// Whether all cargo was made before the game.
    pub fn is_made_once(&self) -> bool {
        self.once.is_some()
    }

    /// In such a game, what a load counts for a train that chooses: it takes any, whatever it
    /// earns. `None` in all others.
    pub(crate) fn boards_whatever_it_earns(&self, cargo: usize) -> Option<f32> {
        let first = THREE.contains(&&*self.map.cargo[cargo].name);
        self.once.as_ref().map(|_| if first { FIRST } else { ANY })
    }
}
