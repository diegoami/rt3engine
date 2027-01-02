//! How much of what the bot's own industry takes in came by its trains, and how much of what it
//! makes left by them (`docs/evidence/bot-works-v1.md`).
//!
//!     works_and_trains SEED MAP...
//!
//! At every year's end, for each industry the player owns: what it paid for its material in the
//! year by its books, against what the trains brought of that to a station that reaches it, by
//! the price there; and what it was paid for what it makes, against what the trains took of it.
//! Where two industries share a station each is counted against all of it, so the parts by train
//! are the most they can be.

use std::collections::BTreeMap;

use engine::session::{Session, StationSize};
use engine::track::distance;
use rt3ctl::session_cmd::new_map_session;

/// Loads by the station and the cargo: those that left, and those that came.
type Moved = BTreeMap<(usize, String), [f64; 2]>;

#[derive(Default)]
struct Sum {
    years: usize,
    by_a_station: usize,
    material: f64,
    brought: f64,
    revenue: f64,
    taken: f64,
    profit: f64,
}

/// What was hauled since.
fn since(before: &Moved, all: &Moved) -> Moved {
    let new = all.iter().map(|(key, loads)| {
        let then = before.get(key).copied().unwrap_or_default();
        (key.clone(), [loads[0] - then[0], loads[1] - then[1]])
    });
    new.collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args[0].parse().expect("a seed");
    let root = std::path::PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    println!("map\tkind\towned years\twith a station\tmaterial\tby train\tsales\tby train\tprofit");
    for map in &args[1..] {
        let start = new_map_session(&root, map, 1_200, seed, true).expect("a start");
        let mut sums = [Sum::default(), Sum::default()];
        let mut year = start.date().expect("a date").year;
        let (mut all, mut before) = (Moved::new(), Moved::new());
        let mut look = |s: &Session, _: &rt3ctl::diary::Diary| {
            for station in s.built_stations() {
                for (cargo, loads) in s.hauls(station.id) {
                    all.insert((station.id, cargo), loads);
                }
            }
            let now = s.date().expect("a date").year;
            if now != year {
                year = now;
                add(s, &mut sums, &since(&before, &all));
                before = all.clone();
            }
            true
        };
        rt3ctl::player::bot(start, map, seed, &mut look).expect("a game");
        for (sum, kind) in sums
            .iter()
            .zip(["draws it from the ground", "works others' goods"])
        {
            println!(
                "{map}\t{kind}\t{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}",
                sum.years,
                sum.by_a_station,
                sum.material,
                sum.brought,
                sum.revenue,
                sum.taken,
                sum.profit
            );
        }
    }
}

fn add(s: &Session, sums: &mut [Sum; 2], trains: &Moved) {
    let stations = s.built_stations();
    for one in s.industries().iter().filter(|one| one.owned.is_some()) {
        let sum = &mut sums[usize::from(!one.trade.unaided)];
        let (revenue, material) = (
            f64::from(one.books.revenue[1]),
            f64::from(one.books.material[1]),
        );
        sum.years += 1;
        sum.revenue += revenue;
        sum.material += material;
        sum.profit += one.books.profit(1);
        let mut moved = [0.0; 2];
        let mut near = false;
        for station in stations {
            let size = StationSize::ALL[station.size];
            let reach = s.station_reach(station.at, size);
            if !reach.is_some_and(|reach| distance(reach.middle, one.at) <= reach.radius) {
                continue;
            }
            near = true;
            for goods in s.goods(station.id) {
                let key = (station.id, goods.cargo.clone());
                let [out, into] = trains.get(&key).copied().unwrap_or_default();
                let price = f64::from(goods.price);
                if one
                    .trade
                    .ways
                    .iter()
                    .flatten()
                    .any(|name| *name == goods.cargo)
                {
                    moved[0] += into * price;
                }
                if one.trade.makes.contains(&goods.cargo) {
                    moved[1] += out * price;
                }
            }
        }
        sum.by_a_station += usize::from(near);
        sum.brought += moved[0].min(material);
        sum.taken += moved[1].min(revenue);
    }
}
