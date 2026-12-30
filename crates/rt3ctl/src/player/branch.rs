//! A new line that uses the bot's own track as far as it is worth it, by one declared rule
//! (`docs/evidence/bot-branch-v1.md`):
//!
//! - Every place where track can leave the lines that the two stations are on already is
//!   weighed against the way from station to station.
//! - A year's worth of a way is what the trains of a line should bring over it, for a longer way
//!   means fewer trips, less the price of what is laid, by the return that a new line has to
//!   bring, 12 %, and its upkeep.
//! - It reckons with as many trains as its lines have on the mean.
//! - Where trains waited for each other on the track that would be shared, in the last twelve
//!   months, that is counted too: what the waiting costs in a year, or a second track beside all
//!   of it, whichever is less. So a line of its own is right where the old one is full.

use std::collections::BTreeSet;

use engine::laying::Laying;
use engine::session::{Onto, SessionOrder};
use engine::track::{distance, nearest_on_segment, TERRAIN_CELL_UNITS};

use super::Player;

/// The part of its price that track should bring in a year: what a new line should bring.
const WORTH_A_YEAR: f64 = 0.12;
/// By so many lengths it is looked up what a train brings.
const LENGTHS: usize = 12;

impl Player {
    /// The same for the stations of two towns.
    pub(super) fn order_between(&self, ends: [usize; 2]) -> Option<SessionOrder> {
        let [Some(a), Some(b)] = ends.map(|town| self.towns[town].station) else {
            return None;
        };
        self.order_over_own(ends, a, Onto::Station(b))
    }

    /// The order that leads from a station, by its id, to where the line between two towns goes,
    /// over as much of its own track as is worth it. `None` where no way is found.
    pub(super) fn order_over_own(
        &self,
        ends: [usize; 2],
        from: usize,
        to: Onto,
    ) -> Option<SessionOrder> {
        let chains = self.chains();
        let upkeep = (self.session.prices()).map_or(0.0, |prices| prices.upkeep_per_year);
        let straight = self.away(ends).max(1.0);
        let most = 3.0;
        let length =
            |nth: usize| straight * (1.0 + (most - 1.0) * nth as f64 / (LENGTHS - 1) as f64);
        let brings = |nth: usize| {
            let plan = self.plan_over(ends, &chains, length(nth));
            plan.net + (plan.cost - plan.price) * upkeep
        };
        let brings: Vec<f64> = (0..LENGTHS).map(brings).collect();
        if !brings[0].is_finite() {
            return None;
        }
        // Between two lengths by the straight line, and beyond the last as steeply as before it.
        let brought = |way: f64| {
            let nth = (way / straight - 1.0) / (most - 1.0) * (LENGTHS - 1) as f64;
            let first = (nth.max(0.0) as usize).min(LENGTHS - 2);
            brings[first] + (brings[first + 1] - brings[first]) * (nth.max(0.0) - first as f64)
        };
        let lines: BTreeSet<[usize; 2]> = (self.services.iter())
            .map(|one| [one.ends[0].min(one.ends[1]), one.ends[0].max(one.ends[1])])
            .collect();
        let trains = (self.services.len() as f64 / lines.len().max(1) as f64).max(1.0);
        let mean = self
            .services
            .iter()
            .map(|one| self.brought(one))
            .sum::<f64>()
            / self.services.len().max(1) as f64;
        let price = self.session.track_per_unit();
        let worth = |cost: f64, length: f64, way: &[[f64; 2]]| {
            let waited = self.waits.iter().filter(|(_, at)| {
                let legs = way.windows(2);
                let mut near =
                    legs.map(|leg| distance(nearest_on_segment(*at, leg[0], leg[1]), *at));
                near.any(|away| away < TERRAIN_CELL_UNITS / 2.0)
            });
            let full = match waited.count() {
                0 => 0.0,
                months => {
                    let old = (length - cost / price.max(1.0)).max(0.0);
                    let second = old * price * (WORTH_A_YEAR + upkeep);
                    (months as f64 / 12.0 * mean).max(0.0).min(second)
                }
            };
            trains * brought(length) - cost * (WORTH_A_YEAR + upkeep) - full
        };
        let laying = Laying::default();
        let over = self.session.way_over_own(from, to, laying, &worth)?;
        Some(self.session.order_for(over.path, laying))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{controlled_with_objectives, Options, Planning, Player, Style};
    use crate::session_cmd::{new_map_session, route_order};
    use engine::money::Deal;
    use engine::session::{Session, SessionOrder, StationSize};

    /// *British Isles* 446: from 1841 on a train is on a way that a branch made the longer one,
    /// and the game refuses to take anything back. Stations that were built to look stayed.
    #[test]
    fn nothing_stays_where_an_undo_is_refused() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        let start = new_map_session(&root, "British Isles", 1_200, 446, true).unwrap();
        let mut months = 0;
        let mut told = |_: &Session, _: &[serde_json::Value]| {
            months += 1;
            months < 150
        };
        let options = Options {
            told: Some(&mut told),
            ..Options::default()
        };
        let (style, how) = (Style::default(), Planning::ObjectiveOnTrial);
        let play =
            controlled_with_objectives(start, "British Isles", 446, &style, options, how, None);
        let game = play.unwrap().session;
        assert!(game.built_stations().len() > 3);
        let orders = game.orders().iter().map(|one| (one.at_tick, &one.order));
        assert_eq!(crate::experiment::left_behind(orders), 0);
        let places = game.station_places();
        for station in game.built_stations() {
            let own = places.iter().find(|one| one.station == station.id).unwrap();
            let joined = |one: &&_| -> bool {
                let one: &engine::session::StationPlace = one;
                one.station != station.id && one.chain == own.chain
            };
            assert!(places.iter().any(|one| joined(&one)), "{}", station.label);
        }
    }

    /// The bot's own line from *Pskov* to *Daugavpils* in *Russia*, and then one from *Novgorod*,
    /// which lies beyond *Pskov*: version 10 lays it all the way beside the first, and version 11
    /// joins the first.
    #[test]
    fn a_line_joins_its_own_and_does_not_run_beside_it() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping");
            return;
        };
        let mut session = new_map_session(&root, "Russia", 72, 318, true).unwrap();
        while let Some(asked) = session.asked() {
            let event = asked.event.id;
            session
                .apply(SessionOrder::AnswerChoice { event, answer: 1 })
                .unwrap();
        }
        while session.apply(SessionOrder::Deal(Deal::IssueBond)).is_ok() {}
        // Where the three stations stood in the game that was watched.
        let quarter = std::f64::consts::FRAC_PI_2;
        for (at, heading, size) in [
            ([7808.67529296875, 49645.5625], quarter, StationSize::Small),
            ([2066.525634765625, 43282.3125], 0.0, StationSize::Medium),
            ([14051.6552734375, 51115.0390625], 0.0, StationSize::Medium),
        ] {
            let order = SessionOrder::BuildTracksideStation { at, heading, size };
            session.apply(order).unwrap();
        }
        let first = route_order(&session, 1, 2).unwrap();
        session.apply(first).unwrap();
        let [before, now] = [false, true].map(|branches_off| {
            let mut player = Player::new(session.clone(), Style::default(), 1858);
            player.visible_objectives = true;
            player.branches_off = branches_off;
            player.look_at_engines();
            player.look_round();
            player.look_at_stations();
            let ends = ["Novgorod", "Daugavpils"].map(|name| player.town(name).unwrap());
            let cost = player.lay_once(ends, f64::INFINITY);
            let laid = crate::experiment::track_laid(&player.session);
            let beside = laid["miles_beside_its_own"].as_f64().unwrap();
            (cost.expect("the second line"), beside)
        });
        println!("{before:?} {now:?}");
        assert!(before.1 > 50.0);
        assert_eq!(now.1, 0.0);
        assert!(now.0 < 0.8 * before.0);
    }
}
