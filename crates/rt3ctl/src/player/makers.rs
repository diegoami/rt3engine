//! What industry gives a station (`docs/evidence/bot-yield-v1.md`). What lies at a farm on the day
//! somebody looks is little of what it makes in a year, for goods move on by themselves. A train
//! finds as much again each time it calls, and over the year no more than was made.
//!
//! What an industry makes is on its card: what it sold for last year, by the price of a load.

use engine::session::StationSize;
use engine::track::{distance, WorldPoint};

use super::Player;

/// An industry by its card: where it stands, what it makes, and the dollars that each of these
/// brought in last year.
#[derive(Debug, Clone)]
pub(super) struct Maker {
    at: WorldPoint,
    makes: Vec<String>,
    sold: f64,
}

impl Player {
    /// Reads what industry in reach of a town's station makes in a year.
    pub(super) fn read_makers(&mut self, town: usize, station: usize) {
        if !self.knows_makers {
            return;
        }
        let stations = self.session.built_stations();
        let station = stations.iter().find(|one| one.id == station);
        let size = |size: usize| StationSize::ALL[size.min(StationSize::ALL.len() - 1)];
        if let Some((at, size)) = station.map(|one| (one.at, size(one.size))) {
            self.towns[town].made = self.made_round(at, size, town);
        }
    }

    /// The loads of each cargo that industry makes in a year which a station of a size would
    /// reach, by the prices that were read for a town.
    pub(super) fn made_round(
        &mut self,
        at: WorldPoint,
        size: StationSize,
        town: usize,
    ) -> Vec<(String, f64)> {
        let now = self.now() + 1;
        if self.makers.0 != now {
            let all = self.session.industries().into_iter();
            let makers = all
                .filter(|one| !one.trade.makes.is_empty())
                .map(|one| Maker {
                    at: one.at,
                    sold: f64::from(one.books.revenue[1]) / one.trade.makes.len() as f64,
                    makes: one.trade.makes,
                });
            self.makers = (now, makers.collect());
        }
        let Some(reach) = self.session.station_reach(at, size) else {
            return Vec::new();
        };
        let near = |one: &&Maker| distance(reach.middle, one.at) <= reach.radius;
        let near: Vec<&Maker> = self.makers.1.iter().filter(near).collect();
        let goods = self.towns[town].goods.iter();
        let made = goods.map(|one| {
            let makers = near.iter().filter(|maker| maker.makes.contains(&one.cargo));
            let sold: f64 = makers.map(|maker| maker.sold).sum();
            (one.cargo.clone(), sold / f64::from(one.price.max(1)))
        });
        made.filter(|one| one.1 > 0.0).collect()
    }
}
