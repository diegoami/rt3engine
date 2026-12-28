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
    /// need for it, into empty cells. From then on nothing is made, used, moved or wasted
    /// (`0x00410227`, `0x00410bb3`, `0x00450051`), and trains take on whatever a stop has.
    pub(super) fn make_once(&mut self, works: &[(usize, u8)]) {
        self.once = true;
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

    /// The same of a game that is taken over: its cells have what is left.
    pub(crate) fn was_made_once(&mut self) {
        self.once = true;
    }

    /// Whether all cargo was made before the game.
    pub fn is_made_once(&self) -> bool {
        self.once
    }

    /// In such a game, what a load counts for a train that chooses: it takes any, whatever it
    /// earns. `None` in all others.
    pub(crate) fn boards_whatever_it_earns(&self, cargo: usize) -> Option<f32> {
        let first = THREE.contains(&&*self.map.cargo[cargo].name);
        self.once.then_some(if first { FIRST } else { ANY })
    }
}
