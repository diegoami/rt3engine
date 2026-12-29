//! The goods round the towns of two saves of the original, and of a game of this engine that
//! runs from the first to the day of the second.
use engine::session::{Session, StationSize};
use std::collections::BTreeMap;
use std::path::Path;

fn goods(session: &Session) -> BTreeMap<String, (f64, f64, usize)> {
    let mut all: BTreeMap<String, (f64, f64, usize)> = BTreeMap::new();
    for place in session.places() {
        for one in session.goods_round(place.at, StationSize::Medium) {
            let sum = all.entry(one.cargo).or_default();
            *sum = (sum.0 + one.loads, sum.1 + f64::from(one.price), sum.2 + 1);
        }
    }
    all
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let open = |save: &str, seed| {
        let choice = rt3ctl::profile::Choice::default();
        rt3ctl::session_cmd::saved_session(&choice, None, Path::new(save), 6_000, seed)
            .unwrap()
            .0
    };
    let (first, later) = (open(&args[1], 0), open(&args[2], 0));
    let minute = |one: &Session| one.calendar_minute().unwrap();
    let ticks = (minute(&later) - minute(&first)) * 30 / 40_320;
    let ours: Vec<_> = (0..4)
        .map(|seed| {
            let mut one = open(&args[1], seed);
            one.step_ticks(ticks);
            goods(&one)
        })
        .collect();
    let (a, b) = (goods(&first), goods(&later));
    println!(
        "{:24} {:>18} {:>18} {:>18}",
        "loads / mean price", "start", "original later", "ours later"
    );
    let mut names: Vec<&String> = a.keys().chain(b.keys()).chain(ours[0].keys()).collect();
    names.sort();
    names.dedup();
    let show = |one: Option<&(f64, f64, usize)>| {
        one.map_or("-".into(), |(loads, price, count)| {
            format!("{loads:8.1} {:8.0}", price / *count as f64)
        })
    };
    for name in names {
        let mean = |part: fn(&(f64, f64, usize)) -> f64| {
            ours.iter()
                .map(|one| one.get(name).map_or(0.0, part))
                .sum::<f64>()
                / 4.0
        };
        println!(
            "{name:24} {:>18} {:>18} {:8.1} {:8.0}",
            show(a.get(name)),
            show(b.get(name)),
            mean(|one| one.0),
            mean(|one| one.1 / one.2 as f64)
        );
    }
}
