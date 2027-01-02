//! What industry in reach of a station gives its trains of what it makes
//! (`docs/evidence/bot-yield-v1.md`).
//!
//!     works_yield SEED MAP...
//!
//! The bot plays. A line for each station, year and cargo that an industry in its reach makes: the
//! map, the year, the station, the cargo; the loads that the industry sold in the year by its
//! books and the price there; the loads that lay there in the mean of the months; how often a
//! train called; the loads that left by train; and how many stations reach that industry.

use std::collections::BTreeMap;

use engine::session::{Session, StationSize};
use engine::track::distance;
use rt3ctl::session_cmd::new_map_session;

type By = BTreeMap<(usize, String), f64>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args[0].parse().expect("a seed");
    let root = std::path::PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    for map in &args[1..] {
        let start = new_map_session(&root, map, 1_200, seed, true).expect("a start");
        let mut year = start.date().expect("a date").year;
        let (mut lay, mut months) = (By::new(), 0.0);
        let (mut calls, mut trip): (BTreeMap<usize, f64>, u64) = (BTreeMap::new(), 0);
        let mut before = By::new();
        let mut look = |s: &Session, _: &rt3ctl::diary::Diary| {
            months += 1.0;
            for station in s.built_stations() {
                for goods in s.goods(station.id) {
                    *lay.entry((station.id, goods.cargo)).or_default() += goods.loads;
                }
            }
            let stops: BTreeMap<usize, Vec<usize>> = (s.trains().into_iter())
                .filter_map(|train| {
                    let mut stops: Vec<usize> = (train.route?.1.stops.iter())
                        .map(|stop| stop.station.slot)
                        .collect();
                    // The first is named again at the end of the round.
                    stops.pop();
                    Some((train.id, stops))
                })
                .collect();
            for one in s.trip_receipts().iter().filter(|one| one.trip > trip) {
                for stop in stops.get(&one.train).into_iter().flatten() {
                    *calls.entry(*stop).or_default() += 1.0;
                }
            }
            trip = s.trip_receipts().last().map_or(trip, |one| one.trip);
            let now = s.date().expect("a date").year;
            if now != year {
                tell(map, year, s, (&lay, months), &calls, &mut before);
                (year, months) = (now, 0.0);
                lay.clear();
                calls.clear();
            }
            true
        };
        rt3ctl::player::bot(start, map, seed, &mut look).expect("a game");
    }
}

fn tell(
    map: &str,
    year: u32,
    s: &Session,
    (lay, months): (&By, f64),
    calls: &BTreeMap<usize, f64>,
    before: &mut By,
) {
    let stations: Vec<_> = (s.built_stations().iter())
        .filter_map(|one| Some((one, s.station_reach(one.at, StationSize::ALL[one.size])?)))
        .collect();
    let mut made: BTreeMap<(usize, String), (f64, f64, usize)> = BTreeMap::new();
    for one in s.industries() {
        let near: Vec<usize> = (stations.iter())
            .filter(|(_, reach)| distance(reach.middle, one.at) <= reach.radius)
            .map(|(station, _)| station.id)
            .collect();
        for cargo in &one.trade.makes {
            let Some(here) = s.goods_at(one.at, cargo) else {
                continue;
            };
            let sold = f64::from(one.books.revenue[1]) / one.trade.makes.len() as f64;
            for station in &near {
                let sum = made.entry((*station, cargo.clone())).or_default();
                sum.0 += sold / f64::from(here.price.max(1));
                sum.1 = f64::from(here.price);
                sum.2 = sum.2.max(near.len());
            }
        }
    }
    for (station, _) in &stations {
        for (cargo, [out, _]) in s.hauls(station.id) {
            let key = (station.id, cargo);
            let new = out - before.insert(key.clone(), out).unwrap_or(0.0);
            if let Some((loads, price, shared)) = made.remove(&key) {
                let lies = lay.get(&key).copied().unwrap_or(0.0) / months;
                let calls = calls.get(&station.id).copied().unwrap_or(0.0);
                println!("{map}\t{year}\t{}\t{}\t{loads:.2}\t{price:.0}\t{lies:.2}\t{calls:.0}\t{new:.2}\t{shared}", key.0, key.1);
            }
        }
    }
    for ((station, cargo), (loads, price, shared)) in made {
        let lies = lay.get(&(station, cargo.clone())).copied().unwrap_or(0.0) / months;
        let calls = calls.get(&station).copied().unwrap_or(0.0);
        println!("{map}\t{year}\t{station}\t{cargo}\t{loads:.2}\t{price:.0}\t{lies:.2}\t{calls:.0}\t0\t{shared}");
    }
}
