//! How many trains the other companies of a map have after so many months in which the
//! player does nothing, over 32 new games, and whether games of the original lie within
//! that (`docs/evidence/rivals-building-v1.md`, *Declared for a run of the original*):
//!
//! ```sh
//! cargo run --release -p rt3ctl --example rivals_spread -- "$RT3_HOME" Germantown 36 60 84 120
//! cargo run --release -p rt3ctl --example rivals_spread -- "$RT3_HOME" Germantown 36=9,12,14 120=80,71,95
//! ```
//!
//! `--opening <number>` before the root draws the towns of all games from one number.
//!
//! After `=` stand the trains of all others together in each game of the original. The map's
//! questions are answered with the first answer.

use std::path::Path;

use engine::session::{Session, SessionOrder};
use rt3ctl::session_cmd::{new_map_session, new_map_session_opened};

const SEEDS: std::ops::Range<u64> = 100..132;
const MEANS: usize = 10_000;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut opening = None;
    if args.len() > 1 && args[0] == "--opening" {
        opening = Some(args[1].parse::<u32>().expect("a whole number"));
        args.drain(..2);
    }
    let [home, map, asked @ ..] = args.as_slice() else {
        eprintln!("usage: rivals_spread [--opening <number>] <install-root> <map> <months>[=<trains>,...]...");
        std::process::exit(2);
    };
    let read = |one: &String| {
        let (months, seen) = one.split_once('=').unwrap_or((one, ""));
        let seen = seen.split(',').filter(|one| !one.is_empty());
        let number = |one: &str| one.parse::<usize>().expect("a whole number");
        (number(months), seen.map(number).collect::<Vec<_>>())
    };
    let asked: Vec<(usize, Vec<usize>)> = asked.iter().map(read).collect();
    let months: Vec<usize> = asked.iter().map(|(months, _)| *months).collect();
    let (home, months) = (Path::new(home), &months);
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get() as u64);
    let games: Vec<Vec<[usize; 2]>> = std::thread::scope(|scope| {
        let worker = |part| {
            scope.spawn(move || {
                let some = SEEDS.filter(|seed| seed % threads == part);
                some.map(|seed| play(home, map, seed, opening, months))
                    .collect::<Vec<_>>()
            })
        };
        let workers: Vec<_> = (0..threads).map(worker).collect();
        let games = workers
            .into_iter()
            .flat_map(|one| one.join().expect("played"));
        games.collect()
    });
    println!("== {map}, {} games", games.len());
    for (place, (months, seen)) in asked.iter().enumerate() {
        let of = |what: usize| {
            let mut all: Vec<usize> = games.iter().map(|game| game[place][what]).collect();
            all.sort_unstable();
            all
        };
        let (trains, companies) = (of(0), of(1));
        let mean = |all: &[usize]| all.iter().sum::<usize>() as f64 / all.len() as f64;
        println!(
            "after {months} months: trains {} to {}, the middle {}, the mean {:.1}; companies {} to {}",
            trains[0],
            trains[trains.len() - 1],
            trains[trains.len() / 2],
            mean(&trains),
            companies[0],
            companies[companies.len() - 1]
        );
        if seen.is_empty() {
            continue;
        }
        let mut state = 0u64;
        let mut any = || {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mixed = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            trains[((mixed ^ (mixed >> 29)) % trains.len() as u64) as usize]
        };
        let sums = (0..MEANS).map(|_| seen.iter().map(|_| any()).sum::<usize>());
        let mut sums: Vec<usize> = sums.collect();
        sums.sort_unstable();
        let by = |sum: usize| sum as f64 / seen.len() as f64;
        let (low, high) = (sums[MEANS / 200], sums[MEANS - 1 - MEANS / 200]);
        let own: usize = seen.iter().sum();
        let held = (low..=high).contains(&own);
        println!(
            "  {} games of the original: the mean {:.1}, the engine's middle 99 % {:.1} to {:.1}: {}",
            seen.len(),
            by(own),
            by(low),
            by(high),
            if held { "not refuted" } else { "REFUTED" }
        );
    }
}

/// The trains of the others, and how many of them do business, after so many months each.
fn play(
    home: &Path,
    map: &str,
    seed: u64,
    opening: Option<u32>,
    months: &[usize],
) -> Vec<[usize; 2]> {
    let session = match opening {
        Some(number) => new_map_session_opened(home, map, 6_000, seed, true, number),
        None => new_map_session(home, map, 6_000, seed, true),
    };
    let mut session = session.unwrap_or_else(|error| panic!("{map}: {error}"));
    let after = months.iter().map(|months| {
        go_to(&mut session, *months as u32);
        let rivals = session.rivals();
        let alive = rivals.iter().filter(|one| one.ended.is_none());
        [
            rivals.iter().map(|one| one.trains.len()).sum(),
            alive.count(),
        ]
    });
    after.collect()
}

fn go_to(session: &mut Session, month: u32) {
    while session.month() < month && !session.finished() {
        session.step();
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let answer = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(answer).expect("an answer");
        }
    }
}
