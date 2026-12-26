//! How much those whom no person plays sell short, and what that does to their companies: 32
//! new games of each map over ten years in which the player does nothing, by the rules of
//! money before (`money` 2) and those with it (3) (`docs/evidence/mergers-v1.md`):
//!
//! ```sh
//! cargo run --release -p rt3ctl --example shorts_spread -- "$RT3_HOME" Germantown "Germany"
//! ```
//!
//! The map's questions are answered with the first answer.

use std::path::Path;

use engine::session::{Session, SessionOrder};
use rt3ctl::session_cmd::new_map_session_of_money;

const SEEDS: std::ops::Range<u64> = 100..132;
const MONTHS: u32 = 120;

/// What came of one game.
#[derive(Debug, Clone, Copy, Default)]
struct Game {
    trains: f64,
    founded: f64,
    ended: f64,
    /// The books' value of all companies that go on, and what all chairmen have.
    books: f64,
    chairmen: f64,
    price: f64,
    /// Months in which somebody was short, and the most shares at one time.
    months: f64,
    most: f64,
    /// Shares brokers sold or bought back, and those of squeezes.
    called: f64,
    squeezed: f64,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, maps @ ..] = args.as_slice() else {
        eprintln!("usage: shorts_spread <install-root> <map>...");
        std::process::exit(2);
    };
    let home = Path::new(home);
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get() as u64);
    for map in maps {
        for version in [2, 3] {
            let games: Vec<Game> = std::thread::scope(|scope| {
                let worker = |part| {
                    scope.spawn(move || {
                        let some = SEEDS.filter(|seed| seed % threads == part);
                        some.map(|seed| play(home, map, seed, version))
                            .collect::<Vec<_>>()
                    })
                };
                let workers: Vec<_> = (0..threads).map(worker).collect();
                let all = workers.into_iter();
                all.flat_map(|one| one.join().expect("played")).collect()
            });
            let of = |what: fn(&Game) -> f64| {
                let all: Vec<f64> = games.iter().map(what).collect();
                let count = all.len() as f64;
                let mean = all.iter().sum::<f64>() / count;
                let off = all.iter().map(|one| (one - mean).powi(2)).sum::<f64>();
                format!("{mean:.1} ({:.1})", (off / (count - 1.0) / count).sqrt())
            };
            let ever = games.iter().filter(|one| one.most > 0.0).count();
            println!(
                "== {map}, money {version}: the mean of {} games (and its error)",
                games.len()
            );
            println!(
                "  trains {}, companies ever {}, ended {}, books $k {}, chairmen $k {}, a share $ {}",
                of(|one| one.trains),
                of(|one| one.founded),
                of(|one| one.ended),
                of(|one| one.books / 1e3),
                of(|one| one.chairmen / 1e3),
                of(|one| one.price),
            );
            println!(
                "  somebody short in {ever} games, in {} of {MONTHS} months, at most {} thousand \
                 shares; brokers dealt in {} thousand, squeezes {} thousand",
                of(|one| one.months),
                of(|one| one.most / 1e3),
                of(|one| one.called / 1e3),
                of(|one| one.squeezed / 1e3),
            );
        }
    }
}

fn play(home: &Path, map: &str, seed: u64, version: u32) -> Game {
    let session = new_map_session_of_money(home, map, seed, version);
    let mut session = session.unwrap_or_else(|error| panic!("{map}: {error}"));
    let mut game = Game::default();
    let mut month = session.month();
    while session.month() < MONTHS && !session.finished() {
        session.step();
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let answer = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(answer).expect("an answer");
        }
        if session.month() != month {
            month = session.month();
            look(&session, &mut game);
        }
    }
    let dealings = session.dealings();
    let rivals = session.rivals();
    let goes_on: Vec<_> = rivals.iter().filter(|one| one.ended.is_none()).collect();
    game.trains = rivals.iter().map(|one| one.trains.len() as f64).sum();
    game.founded = rivals.len() as f64;
    game.ended = (rivals.len() - goes_on.len()) as f64;
    let value = goes_on.iter().filter_map(|one| one.books.book_value(0));
    game.books = value.sum();
    game.chairmen = dealings.worth.iter().map(|(_, worth)| *worth as f64).sum();
    let prices = goes_on.iter().map(|one| one.share_price as f64);
    game.price = prices.sum::<f64>() / goes_on.len().max(1) as f64;
    game.called = dealings.by_brokers as f64;
    game.squeezed = dealings.squeezed as f64;
    game
}

fn look(session: &Session, game: &mut Game) {
    let short: i64 = session
        .dealings()
        .short
        .iter()
        .map(|(_, shares)| shares)
        .sum();
    game.months += f64::from(u8::from(short > 0));
    game.most = game.most.max(short as f64);
}
