//! What one more station brings on track that is there, beside works that no station reaches,
//! with a train between it and a station of the same railway (`docs/evidence/bot-works-v1.md`).
//!
//!     works_station SEED YEARS LINES MONTHS MAP...
//!
//! The bot plays so many years. Then, on copies of the game and with nobody playing on, a small
//! station is put on its track for each of the best few works, and one train of six cars runs
//! from there to where its own railway has the best price for what they make, or from where it has
//! what they take. Told are the train's own account and what the works earn with it and without.

use engine::session::{Session, SessionOrder, StationSize};
use engine::track::{distance, nearest_on_segment, TERRAIN_CELL_UNITS};
use rt3ctl::session_cmd::new_map_session;

struct Pick {
    works: usize,
    label: String,
    owned: bool,
    cargo: String,
    brings_in: bool,
    order: SessionOrder,
    other: usize,
    away: f64,
    worth: f64,
    price: f64,
}

fn picks(s: &Session, count: usize) -> Vec<Pick> {
    let mut found: Vec<Pick> = Vec::new();
    let places = s.station_places();
    let stations = s.built_stations();
    let paths = s.network().paths();
    for one in s.industries() {
        let reached = |station: &engine::session::BuiltStation| {
            let reach = s.station_reach(station.at, StationSize::ALL[station.size]);
            reach.is_some_and(|reach| distance(reach.middle, one.at) <= reach.radius)
        };
        let Some(price) = one.price.map(|price| price as f64).or(one.owned) else {
            continue;
        };
        if stations.iter().any(reached) {
            continue;
        }
        // Where its own track comes nearest.
        let near = paths.iter().enumerate().flat_map(|(path, points)| {
            let legs = points.windows(2);
            legs.map(move |leg| (path, nearest_on_segment(one.at, leg[0], leg[1])))
        });
        let near = near.min_by(|a, b| distance(a.1, one.at).total_cmp(&distance(b.1, one.at)));
        let Some((path, at)) =
            near.filter(|(_, at)| distance(*at, one.at) < 9.0 * TERRAIN_CELL_UNITS)
        else {
            continue;
        };
        let place = [false, true].into_iter().find_map(|flipped| {
            let (centre, _) = s.check_station_on_track(path, at, flipped).ok()?;
            let reach = s.station_reach(centre, StationSize::Small)?;
            (distance(reach.middle, one.at) <= reach.radius).then_some((flipped, centre))
        });
        let Some((flipped, centre)) = place else {
            continue;
        };
        let order = SessionOrder::BuildStationOnTrack {
            path,
            at,
            flipped,
            size: StationSize::Small,
        };
        let mut tried = s.clone();
        if tried.apply(order.clone()).is_err() {
            continue;
        }
        let new = tried.built_stations().last().expect("it was built").id;
        let after = tried.station_places();
        let chain = after
            .iter()
            .find(|place| place.station == new)
            .map(|place| place.chain);
        let here = tried.goods(new);
        let part = f64::from(one.books.revenue[1]) / one.trade.makes.len().max(1) as f64;
        for station in stations {
            let own = after
                .iter()
                .find(|place| place.station == station.id)
                .map(|place| place.chain);
            let away = distance(station.at, centre) / TERRAIN_CELL_UNITS;
            if own != chain || !(15.0..150.0).contains(&away) {
                continue;
            }
            for there in tried.goods(station.id) {
                let Some(goods) = here.iter().find(|goods| goods.cargo == there.cargo) else {
                    continue;
                };
                let out = one.trade.makes.contains(&there.cargo);
                let into = one
                    .trade
                    .ways
                    .iter()
                    .flatten()
                    .any(|name| *name == there.cargo);
                let gain = f64::from(there.price - goods.price) * if out { 1.0 } else { -1.0 };
                let loads = match (out, into) {
                    (true, _) => part / f64::from(goods.price.max(1)),
                    (_, true) => there.loads * 3.0,
                    _ => continue,
                };
                if gain > 0.0 && loads > 0.5 {
                    found.push(Pick {
                        works: one.works,
                        label: one.label.clone(),
                        owned: one.owned.is_some(),
                        cargo: there.cargo.clone(),
                        brings_in: !out,
                        order: order.clone(),
                        other: station.id,
                        away,
                        worth: loads.min(12.0) * gain,
                        price,
                    });
                }
            }
        }
    }
    let _ = places;
    found.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    let mut kept: Vec<Pick> = Vec::new();
    for one in found {
        if kept.len() < count && kept.iter().all(|other| other.works != one.works) {
            kept.push(one);
        }
    }
    kept
}

/// How many of the works that can be bought, and of the player's own, a station reaches, how many
/// more lie within nine cells of its track, and by how many of these a small station can be put
/// on it.
fn tell(s: &Session) -> String {
    let mut sums = [[0usize; 4]; 2];
    for one in s.industries() {
        if one.price.is_none() && one.owned.is_none() {
            continue;
        }
        let reached = s.built_stations().iter().any(|station| {
            let reach = s.station_reach(station.at, StationSize::ALL[station.size]);
            reach.is_some_and(|reach| distance(reach.middle, one.at) <= reach.radius)
        });
        let near = s
            .network()
            .paths()
            .iter()
            .enumerate()
            .flat_map(|(path, points)| {
                let legs = points.windows(2);
                legs.map(move |leg| (path, nearest_on_segment(one.at, leg[0], leg[1])))
            });
        let near = near.min_by(|a, b| distance(a.1, one.at).total_cmp(&distance(b.1, one.at)));
        let near = near.filter(|(_, at)| distance(*at, one.at) < 9.0 * TERRAIN_CELL_UNITS);
        let fits = near.is_some_and(|(path, at)| {
            [false, true].into_iter().any(|flipped| {
                let Ok((centre, _)) = s.check_station_on_track(path, at, flipped) else {
                    return false;
                };
                let reach = s.station_reach(centre, StationSize::Small);
                reach.is_some_and(|reach| distance(reach.middle, one.at) <= reach.radius)
            })
        });
        for sum in &mut sums[..1 + usize::from(one.owned.is_some())] {
            sum[0] += 1;
            sum[1] += usize::from(reached);
            sum[2] += usize::from(!reached && near.is_some());
            sum[3] += usize::from(!reached && fits);
        }
    }
    let words = sums.map(|sum| sum.map(|one| one.to_string()).join(" "));
    words.join("\t")
}

/// The game so many months on: what the works earned in the full years, and what a train took in
/// and cost.
fn run(mut game: Session, months: u64, works: usize, train: Option<usize>) -> (f64, f64) {
    let (mut earned, mut account, mut stood) = (0.0, 0.0, 0.0);
    let mut year = game.date().expect("a date").year;
    for _ in 0..months {
        game.step_ticks(30);
        while let Some(asked) = game.asked() {
            let event = asked.event.id;
            let _ = game.apply(SessionOrder::AnswerChoice { event, answer: 1 });
        }
        let of = game.trains().into_iter().find(|one| Some(one.id) == train);
        if let Some(of) = of.and_then(|one| one.operating) {
            // It begins anew with each year.
            let now = of.revenue - of.fuel - of.upkeep;
            let anew = game.date().expect("a date").year != year;
            account += if anew { now } else { now - stood };
            stood = now;
        }
        let now = game.date().expect("a date").year;
        if now != year {
            year = now;
            earned += game.industry(works).map_or(0.0, |one| one.books.profit(1));
        }
    }
    (earned, account)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [seed, years, count, months] =
        [0, 1, 2, 3].map(|nth| args[nth].parse::<u64>().expect("a number"));
    let root = std::path::PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    for map in &args[4..] {
        let start = new_map_session(&root, map, 1_200, seed, true).expect("a start");
        let mut kept = None;
        let mut month = 0;
        let mut look = |s: &Session, _: &rt3ctl::diary::Diary| {
            month += 1;
            kept = Some(s.clone());
            month < years * 12
        };
        rt3ctl::player::bot(start, map, seed, &mut look).expect("a game");
        let Some(start) = kept.filter(|s| !s.finished()) else {
            continue;
        };
        println!("{map}\tCOUNT\t{}", tell(&start));
        for pick in picks(&start, count as usize) {
            let mut game = start.clone();
            let before = game.player().cash;
            if game.apply(pick.order.clone()).is_err() {
                continue;
            }
            let new = game.built_stations().last().expect("it was built").id;
            let model = game.on_sale().unwrap_or_default();
            let model = model.iter().filter(|one| one.price < 160_000.0);
            let Some(model) = model.max_by(|a, b| a.top_speed.total_cmp(&b.top_speed)) else {
                continue;
            };
            let car = rt3ctl::player::first_train(&game).cars[0].clone();
            let order = SessionOrder::BuyTrain {
                locomotive: model.name.clone(),
                cars: vec![car; 6],
            };
            if let Err(why) = game.apply(order) {
                println!("{map}\t{}\t{why:?}", pick.label);
                continue;
            }
            let train = game.trains().last().expect("it was bought").id;
            let stops = match pick.brings_in {
                true => vec![pick.other, new],
                false => vec![new, pick.other],
            };
            if game
                .apply(SessionOrder::AssignSchedule {
                    train,
                    stops,
                    dwell_ticks: 5,
                })
                .is_err()
            {
                continue;
            }
            let paid = before - game.player().cash;
            let (without, _) = run(start.clone(), months, pick.works, None);
            let (with, account) = run(game, months, pick.works, Some(train));
            println!(
                "{map}\t{}\t{}\t{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}",
                pick.label,
                if pick.owned { "own" } else { "not own" },
                pick.cargo,
                if pick.brings_in { "in" } else { "out" },
                pick.away,
                pick.worth / 1e3,
                pick.price / 1e3,
                paid / 1e3,
                account / 1e3,
                without / 1e3,
                with / 1e3
            );
        }
    }
}
