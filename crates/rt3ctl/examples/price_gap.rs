//! How the prices at the two ends of a new line come together once a train runs on it
//! (`docs/evidence/bot-yield-v1.md`).
//!
//!     price_gap SEED MAP...
//!
//! The bot plays. For each pair of stations that a train is sent between for the first time, and
//! each cargo of which half a load at least lies at the one and which is worth $1,500 more at the
//! other: a line with that gain on the day, and after one, two and three years, with the loads
//! that left there in each year.

use std::collections::BTreeMap;

use engine::session::Session;
use rt3ctl::session_cmd::new_map_session;

struct Gap {
    from: usize,
    to: usize,
    cargo: String,
    since: u64,
    gains: Vec<i32>,
    left: Vec<f64>,
}

fn price(s: &Session, station: usize, cargo: &str) -> Option<(i32, f64)> {
    let goods = s
        .goods(station)
        .into_iter()
        .find(|one| one.cargo == cargo)?;
    Some((goods.price, goods.loads))
}

fn left(s: &Session, station: usize, cargo: &str) -> f64 {
    let hauls = s.hauls(station).into_iter().find(|one| one.0 == cargo);
    hauls.map_or(0.0, |one| one.1[0])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args[0].parse().expect("a seed");
    let root = std::path::PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    for map in &args[1..] {
        let start = new_map_session(&root, map, 1_200, seed, true).expect("a start");
        let mut known: BTreeMap<[usize; 2], ()> = BTreeMap::new();
        let mut gaps: Vec<Gap> = Vec::new();
        let mut look = |s: &Session, _: &rt3ctl::diary::Diary| {
            for train in s.trains() {
                let Some((_, schedule)) = train.route else {
                    continue;
                };
                let stops: Vec<usize> = schedule.stops.iter().map(|one| one.station.slot).collect();
                let (a, b) = (stops[0], stops[1]);
                if known.insert([a.min(b), a.max(b)], ()).is_some() {
                    continue;
                }
                for (from, to) in [(a, b), (b, a)] {
                    for goods in s.goods(from) {
                        let there = price(s, to, &goods.cargo).map_or(0, |one| one.0);
                        if goods.loads >= 0.5 && there - goods.price > 1_500 {
                            gaps.push(Gap {
                                from,
                                to,
                                since: s.tick(),
                                gains: vec![there - goods.price],
                                left: vec![left(s, from, &goods.cargo)],
                                cargo: goods.cargo,
                            });
                        }
                    }
                }
            }
            for gap in &mut gaps {
                let years = gap.gains.len() as u64;
                if years < 4 && s.tick() >= gap.since + years * 360 {
                    let ends = [gap.from, gap.to].map(|one| price(s, one, &gap.cargo));
                    if let [Some(a), Some(b)] = ends {
                        gap.gains.push(b.0 - a.0);
                        gap.left.push(left(s, gap.from, &gap.cargo));
                    }
                }
            }
            true
        };
        rt3ctl::player::bot(start, map, seed, &mut look).expect("a game");
        for gap in gaps.iter().filter(|gap| gap.gains.len() == 4) {
            let left: Vec<String> = gap
                .left
                .windows(2)
                .map(|two| format!("{:.1}", two[1] - two[0]))
                .collect();
            let gains: Vec<String> = gap.gains.iter().map(i32::to_string).collect();
            println!(
                "{map}\t{}\t{}\t{}\t{}",
                gap.since / 30,
                gap.cargo,
                gains.join("\t"),
                left.join("\t")
            );
        }
    }
}
