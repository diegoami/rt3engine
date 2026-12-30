//! What the industries of a map earn that lie in reach of the bot's stations, and that its trains
//! take from or bring to, against others of their kind on the same map
//! (`docs/evidence/bot-works-v1.md`).
//!
//!     works_beside SEED MAP...
//!
//! A line for each industry that can be bought and each year: the map, the year, its kind,
//! whether the player has it, whether a station reaches it, the loads of what it makes that
//! left there and of what it takes that came, what it earned and what it costs to buy.

use std::collections::BTreeMap;

use engine::session::{Session, StationSize};
use engine::track::distance;
use rt3ctl::session_cmd::new_map_session;

type Moved = BTreeMap<(String, String), [f64; 2]>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args[0].parse().expect("a seed");
    let root = std::path::PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    for map in &args[1..] {
        let start = new_map_session(&root, map, 1_200, seed, true).expect("a start");
        let mut year = start.date().expect("a date").year;
        let (mut moved, mut trip) = (Moved::new(), 0);
        let mut look = |s: &Session, _: &rt3ctl::diary::Diary| {
            for one in s.trip_receipts().iter().filter(|one| one.trip > trip) {
                for line in &one.cargo {
                    for (at, side) in [(&one.from, 0), (&one.to, 1)] {
                        let key = (at.clone(), line.cargo.clone());
                        moved.entry(key).or_default()[side] += line.loads;
                    }
                }
            }
            trip = s.trip_receipts().last().map_or(trip, |one| one.trip);
            let now = s.date().expect("a date").year;
            if now != year {
                year = now;
                tell(map, s, &std::mem::take(&mut moved));
            }
            true
        };
        rt3ctl::player::bot(start, map, seed, &mut look).expect("a game");
    }
}

fn tell(map: &str, s: &Session, moved: &Moved) {
    let year = s.date().expect("a date").year as i32 - 1;
    for one in s.industries() {
        let Some(price) = one.price.map(|price| price as f64).or(one.owned) else {
            continue;
        };
        if one.books.built >= year {
            continue;
        }
        let (mut near, mut out, mut into) = (false, 0.0, 0.0);
        for station in s.built_stations() {
            let reach = s.station_reach(station.at, StationSize::ALL[station.size]);
            if !reach.is_some_and(|reach| distance(reach.middle, one.at) <= reach.radius) {
                continue;
            }
            near = true;
            let of = |cargo: &String, side: usize| {
                let key = (station.label.clone(), cargo.clone());
                moved.get(&key).map_or(0.0, |both| both[side])
            };
            out += one
                .trade
                .makes
                .iter()
                .map(|cargo| of(cargo, 0))
                .sum::<f64>();
            let takes: std::collections::BTreeSet<&String> =
                one.trade.ways.iter().flatten().collect();
            into += takes.into_iter().map(|cargo| of(cargo, 1)).sum::<f64>();
        }
        println!(
            "{map}\t{year}\t{}\t{}\t{}\t{}\t{out:.1}\t{into:.1}\t{:.0}\t{price:.0}\t{}",
            one.label,
            one.trade.unaided,
            one.owned.is_some(),
            near,
            one.books.profit(1),
            one.works
        );
    }
}
