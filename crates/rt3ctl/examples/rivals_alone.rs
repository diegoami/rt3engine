//! Lets the other companies of maps do business for some years while the player does
//! nothing, and prints what each comes to by the year and what a tick costs
//! (`docs/evidence/rivals-v1.md`).
//!
//! ```sh
//! cargo run --release -p rt3ctl --example rivals_alone -- "$RT3_HOME" 10 7 "East Coast, USA"
//! ```

use std::path::Path;
use std::time::Instant;

use engine::session::{Session, SessionOrder, Voice};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, years, seed, maps @ ..] = args.as_slice() else {
        eprintln!("usage: rivals_alone <install-root> <years> <seed> <map>...");
        std::process::exit(2);
    };
    let (years, seed) = (years.parse().unwrap_or(1), seed.parse().unwrap_or(7));
    for map in maps {
        match rt3ctl::session_cmd::new_map_session(Path::new(home), map, 6_000, seed, true) {
            Ok(session) => run(map, session, years),
            Err(error) => println!("== {map}: {error}"),
        }
    }
}

fn run(map: &str, mut session: Session, years: u32) {
    println!("== {map}");
    show(&session);
    let mut told = 0;
    for _ in 0..years {
        let year = session.date().map(|date| date.year);
        let started = Instant::now();
        let mut slowest = 0.0_f64;
        while session.date().map(|date| date.year) == year && !session.finished() {
            while let Some(event) = session.asked().map(|asked| asked.event.id) {
                let answer = SessionOrder::AnswerChoice { event, answer: 1 };
                session.apply(answer).expect("an answer");
            }
            let tick = Instant::now();
            session.step();
            slowest = slowest.max(tick.elapsed().as_secs_f64() * 1e3);
        }
        let took = started.elapsed().as_secs_f64() * 1e3 / 12.0;
        println!(
            "  {:?}: {took:.1} ms a month, the slowest tick {slowest:.1} ms",
            session.date().map(|date| date.year)
        );
        show(&session);
        for said in &session.news()[told..] {
            if let Voice::Company(news) = said.voice {
                println!("  told in {}: {news:?}", said.date);
            }
        }
        told = session.news().len();
    }
}

fn show(session: &Session) {
    for one in session.rivals() {
        let dollars = |sum: f64| (sum / 1e3).round();
        let running = one.trains.iter().filter(|train| train.trip.is_some());
        println!(
            "  {:?} {:<24} {:>3} trains ({} run) {} stations {:>4} miles | cash {:>6}K debt {:>5}K book {:>6}K last year {:>6}K in {:>6}K left | share {:>3} rating {:?} | {:>4.0} loads{}",
            session.date().map(|date| date.year).unwrap_or(0),
            one.name,
            one.trains.len(),
            running.count(),
            one.stations.len(),
            one.miles,
            dollars(one.books.cash()),
            dollars(one.books.debt()),
            dollars(one.books.book_value(0).unwrap_or(0.0)),
            dollars(one.books.revenue(1).unwrap_or(0.0)),
            dollars(one.books.profit(1).unwrap_or(0.0)),
            one.share_price,
            one.books.figures(1).map(|figures| figures[1]),
            one.loads,
            one.ended.map_or(String::new(), |date| format!(" | wound up in {date}")),
        );
        let (holders, public) = session.holders_of(one.id);
        if one.ended.is_none() && session.deals_in_others() {
            println!(
                "       {} shares: {holders:?}, the public {public}",
                one.books.shares
            );
        }
    }
    if let (Some(books), Some(worth)) = (session.books(), session.net_worth()) {
        println!(
            "       the player's: share {:?}, performance {}, worth {worth}, {:?}",
            session.share_price(),
            books.performance,
            session.company_lost()
        );
    }
}
