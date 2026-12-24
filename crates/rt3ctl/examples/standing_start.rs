//! Starts a new game of maps and says what the player takes over, what is left out, how
//! long it takes, and what the railway comes to if nobody touches it
//! (`docs/evidence/standing-railways-v1.md`).
//!
//! ```sh
//! cargo run --release -p rt3ctl --example standing_start -- "$RT3_HOME" 3 "Japan Trembles" Poland
//! ```

use std::path::Path;
use std::time::Instant;

use engine::session::Session;
use rt3_kit::events::kind::Period;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, years, maps @ ..] = args.as_slice() else {
        eprintln!("usage: standing_start <install-root> <years> <map>...");
        std::process::exit(2);
    };
    let years: u32 = years.parse().unwrap_or(1);
    for map in maps {
        let started = Instant::now();
        let session = rt3ctl::session_cmd::new_map_session(Path::new(home), map, 1_200, 7, true);
        match session {
            Ok(session) => show(map, session, started.elapsed().as_secs_f64(), years),
            Err(error) => println!("== {map}: {error}"),
        }
    }
}

fn show(map: &str, mut session: Session, took: f64, years: u32) {
    println!("== {map}: opened in {took:.2} s, {:?}", session.date());
    let Some(railways) = session.railways() else {
        println!("  nothing stands");
        return;
    };
    println!("  furthest place moved by {:.3} units", railways.moved);
    for one in railways.own.iter().chain(&railways.others) {
        println!(
            "  {} {:?} wound up {}: {:?}, {} miles, {} lines, {} stations of {} buildings, {} trains",
            one.company,
            one.name,
            one.wound_up,
            one.count(),
            one.count().miles(),
            one.lines.len(),
            one.stations().count(),
            one.buildings.len(),
            one.trains.len()
        );
    }
    println!("  not taken over: {:?}", session.not_taken_over());
    let started = Instant::now();
    let chains = session.chains();
    println!(
        "  own: {} chains in {:.1} ms, {} pieces, {} towns joined, territories {:?}, book value {:.0}, {:?}",
        chains.len(),
        started.elapsed().as_secs_f64() * 1e3,
        session.track_pieces(None),
        session.cities_connected(),
        session.territories_connected(),
        session.assets().book_value(),
        session.assets(),
    );
    for station in session.built_stations() {
        println!(
            "    {} size {} serves {:?}",
            station.label, station.size, station.serves
        );
    }
    if let Some(rights) = session.rights() {
        let names = |held: bool| {
            let all = session
                .territories()
                .into_iter()
                .flat_map(|map| map.shown());
            let some = all.filter(|one| rights.has(one.id) == held);
            some.map(|one| one.name.clone()).collect::<Vec<_>>()
        };
        println!("    rights in {:?}, not in {:?}", names(true), names(false));
    }
    let trains = |session: &Session| {
        for train in session.trains() {
            println!(
                "    train {} {} cars {} at {:.0} of {:?}, {:?} mph, paid {:?}, takes {:?}",
                train.id,
                train.consist.locomotive,
                train.consist.cars.len(),
                train.trip.map_or(0.0, |trip| trip.movement.distance),
                train.route.map(|(path, schedule)| (
                    path.length() as i64,
                    schedule
                        .stops
                        .iter()
                        .map(|s| s.station.label.clone())
                        .collect::<Vec<_>>()
                )),
                session.pace(train.id).map(|pace| pace.speed as i64),
                session.paid_for(train.id),
                train.choices
            );
        }
    };
    trains(&session);
    let started = Instant::now();
    for year in 1..=years {
        for _ in 0..360 {
            while let Some(event) = session.asked().map(|asked| asked.event.id) {
                let order = engine::session::SessionOrder::AnswerChoice { event, answer: 1 };
                session.apply(order).expect("an answer");
            }
            session.step();
        }
        let books = session.books();
        let line = |line| books.as_ref().and_then(|b| b.line(line, 1)).unwrap_or(0.0) as i64;
        use rt3_kit::companies::Line::*;
        println!(
            "  after year {year}: cash {:.0}, revenue {} express {} freight, costs track {} stations {} trains {} fuel {} overhead {} salaries {} interest {}, loads {:?}, mishaps {}",
            session.player().cash,
            line(ExpressRevenue),
            line(FreightRevenue),
            line(TrackMaintenance),
            line(StationMaintenance),
            line(TrainMaintenance),
            line(Fuel),
            line(Overhead),
            line(Salaries),
            line(Interest),
            session.hauled(None, Period::LifeToDate).map(|loads| loads as i64),
            session.mishaps().len()
        );
    }
    println!(
        "  {years} years in {:.2} s",
        started.elapsed().as_secs_f64()
    );
    trains(&session);
}
