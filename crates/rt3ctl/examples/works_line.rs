//! What a line from works to where their goods are dear brings, and what owning the works adds
//! (`docs/evidence/bot-works-v1.md`).
//!
//!     works_line SEED LINES MONTHS MAP...
//!
//! On the first day of a new game the lines are picked that should gain most: from an industry
//! that makes a cargo, by what it sold in the last year, to a place at most 120 cells away where
//! a load is worth more. Each is laid on copies of the game, two small stations, the way between
//! them and one train of six cars, and the game runs on with it and without. Nobody plays besides.
//! What the works earn is in their books whoever has them: what they earn more with the line is
//! what somebody gains who owns them too.

use engine::session::{Session, SessionOrder, StationSize};
use engine::track::{distance, TERRAIN_CELL_UNITS};
use rt3ctl::session_cmd::{new_map_session, route_order};

struct Pick {
    works: usize,
    label: String,
    cargo: String,
    from: [f64; 2],
    to: [f64; 2],
    loads: f64,
    gain: f64,
    taken: bool,
    price: i64,
}

fn picks(s: &Session, count: usize) -> Vec<Pick> {
    let mut found: Vec<Pick> = Vec::new();
    for one in s.industries().iter().filter(|one| one.price.is_some()) {
        for cargo in &one.trade.makes {
            let (Some(map), Some(here)) = (s.cargo_map(Some(cargo)), s.goods_at(one.at, cargo))
            else {
                continue;
            };
            let sold = f64::from(one.books.revenue[1]) / one.trade.makes.len() as f64;
            let loads = sold / f64::from(here.price.max(1));
            let side = map.side as f64 * TERRAIN_CELL_UNITS;
            let cells = map
                .prices
                .iter()
                .enumerate()
                .filter(|(cell, _)| !map.water[*cell]);
            let best = cells
                .filter_map(|(cell, price)| {
                    let at = [cell % map.cols, cell / map.cols].map(|n| (n as f64 + 0.5) * side);
                    let away = distance(at, one.at) / TERRAIN_CELL_UNITS;
                    let gain = f64::from(price - here.price);
                    // By the way it is worth, so that a near place goes before a far one.
                    ((25.0..120.0).contains(&away) && gain > 0.0).then_some((
                        loads * gain - away * 700.0,
                        at,
                        gain,
                        cell,
                    ))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, to, gain, cell)) = best {
                found.push(Pick {
                    works: one.works,
                    label: one.label.clone(),
                    cargo: cargo.clone(),
                    from: one.at,
                    to,
                    loads,
                    gain,
                    taken: map.takes.contains(&cell),
                    price: one.price.unwrap_or(0),
                });
            }
        }
    }
    found.sort_by(|a, b| (b.loads * b.gain).total_cmp(&(a.loads * a.gain)));
    let mut kept: Vec<Pick> = Vec::new();
    for one in found {
        let far = |other: &Pick| distance(other.from, one.from) > 20.0 * TERRAIN_CELL_UNITS;
        if kept.len() < count && kept.iter().all(far) {
            kept.push(one);
        }
    }
    kept
}

/// A small station by a place that reaches it.
fn station(s: &mut Session, near: [f64; 2]) -> bool {
    let step = TERRAIN_CELL_UNITS / 2.0;
    let mut places: Vec<[f64; 2]> = (-12..=12)
        .flat_map(|x| (-12..=12).map(move |z| [x, z]))
        .map(|by| [0, 1].map(|axis| near[axis] + step * f64::from(by[axis])))
        .collect();
    places.sort_by(|a, b| distance(*a, near).total_cmp(&distance(*b, near)));
    for at in places {
        for heading in [0.0, std::f64::consts::FRAC_PI_2] {
            let reach = s.station_reach(at, StationSize::Small);
            let reaches = reach.is_some_and(|reach| distance(reach.middle, near) <= reach.radius);
            if reaches && s.check_trackside_station(at, heading).is_ok() {
                let size = StationSize::Small;
                return s
                    .apply(SessionOrder::BuildTracksideStation { at, heading, size })
                    .is_ok();
            }
        }
    }
    false
}

/// The price of what was laid, or why nothing was.
fn line(s: &mut Session, pick: &Pick) -> Result<f64, String> {
    let before = s.player().cash;
    let first = s.built_stations().len();
    for (at, end) in [(pick.from, "first"), (pick.to, "second")] {
        if !station(s, at) {
            return Err(format!("no place for the {end} station"));
        }
    }
    let order = route_order(s, first + 1, first + 2)?;
    let done = s.apply(order);
    done.map_err(|why| format!("track: {why:?}, with ${:.0}K", s.player().cash / 1e3))?;
    let laid = before - s.player().cash;
    // The kind and the cars that a first train of the game has.
    let model = rt3ctl::player::first_train(s);
    let order = SessionOrder::BuyTrain {
        locomotive: model.locomotive.clone(),
        cars: vec![model.cars[0].clone(); 6],
    };
    s.apply(order).map_err(|why| format!("train: {why:?}"))?;
    let train = s.trains().last().expect("a train").id;
    let stops = s.built_stations()[first..]
        .iter()
        .map(|one| one.id)
        .collect();
    let order = SessionOrder::AssignSchedule {
        train,
        stops,
        dwell_ticks: 5,
    };
    s.apply(order).map_err(|why| format!("schedule: {why:?}"))?;
    Ok(laid)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [seed, count, months] = [0, 1, 2].map(|nth| args[nth].parse::<u64>().expect("a number"));
    let root = std::path::PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    for map in &args[3..] {
        let mut start = new_map_session(&root, map, 1_200, seed, true).expect("a start");
        while let Some(asked) = start.asked() {
            let event = asked.event.id;
            start
                .apply(SessionOrder::AnswerChoice { event, answer: 1 })
                .expect("an answer");
        }
        while start
            .apply(SessionOrder::Deal(engine::money::Deal::IssueBond))
            .is_ok()
        {}
        for pick in picks(&start, count as usize) {
            let mut ends = [[0.0; 2]; 2];
            let (mut laid, mut hauled, mut failed) = (0.0, 0.0, None::<String>);
            for (nth, end) in ends.iter_mut().enumerate() {
                let mut game = start.clone();
                if nth == 1 {
                    match line(&mut game, &pick) {
                        Ok(cost) => laid = cost,
                        Err(why) => {
                            failed = Some(why);
                            break;
                        }
                    }
                }
                let cash = game.player().cash;
                let mut works = 0.0;
                let mut year = game.date().expect("a date").year;
                for _ in 0..months {
                    game.step_ticks(30);
                    while let Some(asked) = game.asked() {
                        let event = asked.event.id;
                        let _ = game.apply(SessionOrder::AnswerChoice { event, answer: 1 });
                    }
                    let now = game.date().expect("a date").year;
                    if now != year {
                        year = now;
                        works += game
                            .industry(pick.works)
                            .map_or(0.0, |one| one.books.profit(1));
                    }
                }
                *end = [game.player().cash - cash, works];
                if nth == 1 {
                    let period = rt3_kit::events::kind::Period::LifeToDate;
                    hauled = game
                        .hauled(Some(pick.cargo.as_bytes()), period)
                        .unwrap_or(0.0);
                }
            }
            let k = |sum: f64| (sum / 1e3).round();
            println!(
                "{map}\t{}\t{}\t{}\t{:.0} cells\t{:.1} loads a year\t${:.0} a load\t{}",
                pick.label, pick.cargo, if pick.taken { "to works" } else { "to a market" },
                distance(pick.from, pick.to) / TERRAIN_CELL_UNITS, pick.loads, pick.gain,
                match failed {
                    Some(why) => why,
                    None => format!(
                        "laid {} works cost {} | hauled {hauled:.1} | the line {} | the works {} to {}",
                        k(laid),
                        pick.price / 1_000,
                        k(ends[1][0] - ends[0][0]),
                        k(ends[0][1]),
                        k(ends[1][1])
                    ),
                }
            );
        }
    }
}
