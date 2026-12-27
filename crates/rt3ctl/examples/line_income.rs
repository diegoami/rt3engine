//! What one railway of the player's earns in the original and here, month by month, from one
//! save of the original (`docs/evidence/income-of-a-line-v1.md`).
//!
//! `line_income <installation> <save> <folder of month-N.gms> <months> [seeds
//! [<locomotive> <cars> [<least stop> [<trains>]]]]`: the save is
//! gone on with here, once for each seed, and set beside the saves the original made of the
//! same game. All sums are from the save on.

use std::path::Path;

use engine::session::{Session, SessionOrder};
use rt3_kit::companies::{self, Finance, Line};

const LINES: [(&str, Line); 6] = [
    ("express", Line::ExpressRevenue),
    ("freight", Line::FreightRevenue),
    ("trains", Line::TrainMaintenance),
    ("fuel", Line::Fuel),
    ("track", Line::TrackMaintenance),
    ("stations", Line::StationMaintenance),
];

/// The sums before the cargoes.
const FIXED: usize = 9;

/// Life to date: the six lines, the loads of passengers and mail and of freight, and those of
/// each cargo.
#[derive(Clone)]
struct Sums(Vec<f64>);

fn sums(books: &Finance) -> Sums {
    let mut all: Vec<f64> = LINES.map(|(_, line)| books.line_lifetime(line)).into();
    all.push(books.haste.iter().map(|one| f64::from(one.miles)).sum());
    all.push(f64::from(books.express_loads.lifetime()));
    all.push(f64::from(books.freight_loads.lifetime()));
    all.extend(
        books
            .cargo
            .iter()
            .skip(1)
            .map(|one| f64::from(one.lifetime())),
    );
    Sums(all)
}

fn since(now: &Sums, then: &Sums) -> Vec<f64> {
    now.0.iter().zip(&then.0).map(|(a, b)| a - b).collect()
}

fn original(path: &Path, id: u32) -> Result<Option<Finance>, String> {
    let Ok(bytes) = std::fs::read(path) else {
        return Ok(None);
    };
    let all = companies::read(&bytes).ok_or("no companies")?;
    let mut books = all.records.iter().filter_map(Finance::read);
    Ok(books.find(|one| one.id == id))
}

/// Groups of passengers and of mail that wait for a place the line goes to, as a save has
/// them and as a game here does.
fn waiting_in(path: &Path) -> Option<[usize; 2]> {
    let groups = rt3_kit::express::read(&std::fs::read(path).ok()?)?;
    let of = |kind: u8| {
        let mine = groups.iter().filter(|one| one.train == 0 && one.served);
        mine.filter(|one| one.kind == kind).count()
    };
    Some([of(0), of(1)])
}

fn waiting_here(game: &Session) -> Option<[usize; 2]> {
    let freight = game.freight()?;
    let near: Vec<Vec<usize>> = game
        .built_stations()
        .iter()
        .map(|one| freight.stop_cells(one.id))
        .collect();
    let of = |kind: usize| {
        let all = freight.parties().iter().filter(|party| party.kind == kind);
        all.filter(|party| {
            let at = |cell: usize| near.iter().position(|cells| cells.contains(&cell));
            matches!((at(party.cell), at(party.goal)), (Some(a), Some(b)) if a != b)
        })
        .count()
    };
    Some([of(0), of(1)])
}

fn told(who: &str, month: u32, sums: &[f64]) {
    let words: Vec<String> = sums[..FIXED]
        .iter()
        .map(|one| format!("{one:>9.1}"))
        .collect();
    println!("{who:<8} {month:>3} {}", words.join(" "));
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, save, folder, months, rest @ ..] = args.as_slice() else {
        return Err("line_income <installation> <save> <folder> <months> [seeds [<locomotive> <cars> [<least stop> [<trains>]]]]".into());
    };
    let (home, save, folder) = (Path::new(home), Path::new(save), Path::new(folder));
    let months: u32 = months.parse().map_err(|_| "months")?;
    let seeds: u64 = rest
        .first()
        .map_or(Ok(4), |one| one.parse())
        .map_err(|_| "seeds")?;
    // `<locomotive> <cars>`: the save is of the moment before the train was bought.
    let train = match rest {
        [_, engine, cars, ..] => Some((engine.clone(), cars.parse().map_err(|_| "cars")?)),
        _ => None,
    };
    // The least time at a stop, in ticks, in place of the usual.
    let dwell_ticks = match rest.get(3) {
        Some(least) => least.parse().map_err(|_| "dwell")?,
        None => engine::schedule::DEFAULT_DWELL_TICKS,
    };
    let trains = rest.get(4).map_or(Ok(1), |one| one.parse::<usize>());
    let trains = trains.map_err(|_| "trains")?;
    let begin = |seed| -> Result<Session, String> {
        let mut game =
            rt3ctl::session_cmd::new_imported_save_session(home, save, months + 40, seed)?;
        if let Some((locomotive, cars)) = train.clone() {
            for _ in 0..trains {
                let mut order = |one| game.apply(one).map_err(|why| format!("{why:?}"));
                order(SessionOrder::BuyTrain {
                    locomotive: locomotive.clone(),
                    cars: vec!["Boxcar".to_string(); cars],
                })?;
                let train = game.trains().last().ok_or("no train")?.id;
                let stops = game.built_stations().iter().map(|one| one.id).collect();
                let sent = SessionOrder::AssignSchedule {
                    train,
                    stops,
                    dwell_ticks,
                };
                game.apply(sent).map_err(|why| format!("{why:?}"))?;
            }
        }
        Ok(game)
    };
    let own = |game: &Session| game.books().ok_or("no books");
    let game = begin(1)?;
    let (_, first, _) = game
        .date()
        .map(|date| (0, date.month, 0))
        .ok_or("no date")?;
    let id = own(&game)?.id;
    let start = sums(&original(save, id)?.ok_or("no company in the save")?);
    let names: Vec<String> = game
        .freight()
        .ok_or("no freight")?
        .map()
        .cargo
        .iter()
        .map(|one| one.name.clone())
        .collect();
    println!(
        "{:<8} {:>3} {}",
        "",
        "",
        LINES.map(|(name, _)| format!("{name:>9}")).join(" ") + "     miles  expr.lds  frt.lds"
    );
    let mut last = Vec::new();
    for month in 1..=months {
        // `month-N` is N months after the January of the game's first year.
        let path = folder.join(format!("month-{}.gms", month + u32::from(first) - 1));
        if let Some(books) = original(&path, id)? {
            let sums = since(&sums(&books), &start);
            told("original", month, &sums);
            if let Some([passengers, mail]) = waiting_in(&path) {
                println!("waiting original {month} {passengers} {mail}");
            }
            last = vec![("original".to_string(), month, sums)];
        }
    }
    let until = last.first().map_or(months, |one| one.1);
    for seed in 1..=seeds {
        let mut game = begin(seed)?;
        let then = sums(&own(&game)?);
        while game.month() < until {
            let before = game.month();
            game.step();
            if let Some(event) = game.asked().map(|asked| asked.event.id) {
                let answer = SessionOrder::AnswerChoice { event, answer: 0 };
                game.apply(answer).map_err(|why| format!("{why:?}"))?;
            }
            if let Some([people, mail]) = waiting_here(&game).filter(|_| game.month() != before) {
                println!("waiting here{seed} {} {people} {mail}", game.month());
            }
            if game.month() != before && seed == 1 {
                told("here 1", game.month(), &since(&sums(&own(&game)?), &then));
            }
        }
        let mut sums = since(&sums(&own(&game)?), &then);
        // The books of a game here leave each cargo's loads to the session.
        sums.truncate(FIXED);
        let period = rt3_kit::events::kind::Period::LifeToDate;
        let hauled = names
            .iter()
            .map(|name| game.hauled(Some(name.as_bytes()), period));
        sums.extend(hauled.map(|one| one.unwrap_or(0.0)));
        told(&format!("here {seed}"), until, &sums);
        last.push((format!("here {seed}"), until, sums));
    }
    println!("\nloads by cargo after {until} months");
    for (at, name) in names.iter().enumerate() {
        let row: Vec<f64> = last
            .iter()
            .filter_map(|one| one.2.get(FIXED + at).copied())
            .collect();
        if row.iter().any(|one| *one > 0.05) {
            let row: Vec<String> = row.iter().map(|one| format!("{one:>8.1}")).collect();
            println!("{name:<16} {}", row.join(" "));
        }
    }
    Ok(())
}
