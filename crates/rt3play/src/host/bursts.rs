//! What comes up once: the dollar signs over a train that was paid, and the dust and the
//! dollar signs over what was built (`docs/evidence/gpu3d-v1.md`). For the graphics card alone.

use std::collections::HashMap;

use client_core::scene::ModelInput;
use client_core::WorldPoint;
use rt3_kit::emitters::Emitter;

use super::{world, SessionHost};
use crate::on_card::{BuiltKey, TrainSmoke};

/// One sign for so many dollars (`0x004adf30`), and one at the least.
const SIGN_FOR: f64 = 50_000.0;
/// No more signs than this for one train: ours.
const MOST_SIGNS: usize = 40;
/// So many puffs of dust at each of five places (`0x0040f12a`).
const DUST: usize = 2;
/// How large the dust is, for each unit of the building's size (`0x005c8cf4`).
const DUST_LARGE: f64 = 0.007;
/// The dust at the corners comes up so far inside of them (`0x0040ef10`).
const INSIDE: f64 = 46.0;
/// The first number for the card, beyond those of trains and wrecks.
const FIRST: usize = 1 << 42;

/// What is under way, by the seconds of the smoke's clock.
#[derive(Debug, Default)]
pub(crate) struct Bursts {
    /// So many arrivals were seen, once any were.
    arrivals: Option<u64>,
    /// What stood, by its slot, when the game was built so.
    stood: Option<(BuiltKey, HashMap<usize, WorldPoint>)>,
    going: Vec<Going>,
    /// So many there were, for the next one's number.
    all: usize,
}

#[derive(Debug)]
struct Going {
    number: usize,
    begins: f64,
    smoke: gpu3d::Smoke,
}

impl Bursts {
    /// Lets `count` puffs of `smoke` come up one after another from `now` on.
    fn begin(&mut self, smoke: gpu3d::Smoke, count: usize, now: f64) {
        let each = smoke.life / f64::from(smoke.puffs);
        for nth in 0..count {
            let begins = now + each * nth as f64;
            self.all += 1;
            self.going.push(Going {
                number: FIRST + self.all,
                begins,
                smoke: gpu3d::Smoke {
                    puffs: 1,
                    // So its only puff is new at that second of the card's clock.
                    own: (-begins / smoke.life).rem_euclid(1.0),
                    ..smoke
                },
            });
        }
    }

    /// Those that show now. What is over is forgotten.
    fn now(&mut self, now: f64) -> TrainSmoke {
        self.going.retain(|one| now < one.begins + one.smoke.life);
        let begun = self.going.iter().filter(|one| one.begins <= now);
        begun.map(|one| (one.number, one.smoke)).collect()
    }
}

/// So many signs for so many dollars.
fn signs(dollars: f64) -> usize {
    let signs = (dollars / SIGN_FOR + 0.5).max(0.0) as usize;
    signs.max(usize::from(dollars > 1.0)).min(MOST_SIGNS)
}

impl SessionHost {
    /// Lets come up what has a reason since the last time, and gives all that shows now.
    pub(super) fn bursts(&self, built: BuiltKey) -> TrainSmoke {
        let Some(assets) = &self.assets else {
            return Vec::new();
        };
        let now = self.wind.seconds();
        let kind = |name: &str| assets.kinds.iter().find(|one| one.name == name);
        let mut bursts = self.bursts.borrow_mut();
        let known = bursts.arrivals.unwrap_or(u64::MAX);
        let (all, arrivals) = self.session.arrivals_after(known);
        bursts.arrivals = Some(all);
        if let Some(money) = kind("CargoMoney_DollarSign").filter(|_| !arrivals.is_empty()) {
            let ends = self.train_ends();
            for one in arrivals {
                let count = signs(one.dollars);
                let Some((_, [head, back])) = ends.iter().find(|(id, _)| *id == one.train) else {
                    continue;
                };
                // Over the locomotive's middle.
                let at = [0, 1].map(|axis| (head[axis] + back[axis]) / 2.0);
                bursts.begin(
                    world::let_out_at(money, self.on_ground(at), 1.0),
                    count,
                    now,
                );
            }
        }
        if bursts.stood.as_ref().map(|stood| stood.0) != Some(built) {
            let standing = self.whole_input().footprints;
            let places = standing.iter().map(|one| (one.slot, one.centre)).collect();
            let before = bursts.stood.replace((built, places));
            let new = standing.into_iter().filter(|one| {
                let before = before.as_ref().map(|before| before.1.get(&one.slot));
                before.is_some_and(|there| there != Some(&one.centre))
            });
            let new: Vec<_> = new.collect();
            if !new.is_empty() {
                let types = self.building_types();
                let (models, terrain) = (&assets.buildings, self.terrain.as_ref());
                for one in world::buildings(&new, &types, models, terrain, None) {
                    for (smoke, count) in risen(&one, &kind) {
                        bursts.begin(smoke, count, now);
                    }
                }
            }
        }
        bursts.now(now)
    }

    fn on_ground(&self, [x, z]: WorldPoint) -> [f64; 3] {
        let terrain = self.terrain.as_ref();
        let height = terrain.and_then(|all| raster3d::ground_at(all, x, z));
        [x, height.unwrap_or(0.0), z]
    }
}

/// What comes up over a building that was just built, and how many of each.
fn risen<'a>(
    one: &ModelInput,
    kind: &impl Fn(&str) -> Option<&'a Emitter>,
) -> Vec<(gpu3d::Smoke, usize)> {
    let Some(worn) = world::worn(std::slice::from_ref(one)).pop() else {
        return Vec::new();
    };
    let [x, z] = worn.at;
    let half = worn.half.map(|half| half - world::WORN);
    let large = half[0].hypot(half[1]) * DUST_LARGE;
    let half = half.map(|half| (half - INSIDE).max(0.0));
    let dust = [
        ("Construct_Pos", [0.0, 0.0]),
        ("Construct_Left", [1.0, 1.0]),
        ("Construct_Right", [1.0, -1.0]),
        ("Construct_Forward", [-1.0, -1.0]),
        ("Construct_Back", [-1.0, 1.0]),
    ];
    let dust = dust.into_iter().filter_map(|(name, [east, north])| {
        let at = [x + east * half[0], one.base, z + north * half[1]];
        Some((world::let_out_at(kind(name)?, at, large), DUST))
    });
    let sign = kind("SpendMoney_DollarSign");
    let sign = sign.map(|kind| (world::let_out_at(kind, [x, one.base, z], 1.0), 1));
    dust.chain(sign).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_train_has_a_sign_for_each_fifty_thousand() {
        let all = [0.0, 0.5, 2.0, 74_999.0, 75_000.0, 1e9].map(signs);
        assert_eq!(all, [0, 0, 1, 1, 2, MOST_SIGNS]);
    }

    /// Signs come one after another, each new when it comes, and are gone after their life.
    #[test]
    fn signs_come_one_after_another_and_go() {
        let sign = gpu3d::Smoke {
            life: 6.0,
            puffs: 3,
            ..gpu3d::Smoke::default()
        };
        let mut bursts = Bursts::default();
        bursts.begin(sign, 2, 100.0);
        assert_eq!(bursts.now(100.0).len(), 1);
        let both = bursts.now(103.0);
        assert_eq!(both.len(), 2);
        let age = |one: &gpu3d::Smoke| (103.0 / one.life + one.own).fract() * one.life;
        assert!((age(&both[0].1) - 3.0).abs() < 1e-9);
        assert!((age(&both[1].1) - 1.0).abs() < 1e-9);
        assert_ne!(both[0].0, both[1].0);
        assert_eq!(bursts.now(106.5).len(), 1);
        assert!(bursts.now(108.0).is_empty() && bursts.going.is_empty());
    }
}
