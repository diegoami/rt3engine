//! Passengers and mail of the computer's companies (`docs/evidence/rivals-express-v1.md`): who
//! waits in a save of the original for the other end of each company's line, and what the
//! same railway brings here in the years after, by the seed.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example express_of_rivals -- "$RT3_HOME" <save> <years> <seed>...
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use engine::freight::CELL_UNITS;
use engine::session::Session;
use rt3_kit::companies::Line;
use rt3_kit::{buildings, express};
use rt3ctl::session_cmd::new_imported_save_session;

const KINDS: [u8; 2] = [0, 1];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, save, years, seeds @ ..] = args.as_slice() else {
        eprintln!("usage: express_of_rivals <install-root> <save> <years> <seed>...");
        std::process::exit(2);
    };
    let (home, save) = (Path::new(home), Path::new(save));
    let begin = |seed| new_imported_save_session(home, save, 1_200, seed).expect("a session");
    waiting(&begin(0), &std::fs::read(save).expect("the save"));
    for seed in seeds {
        let mut session = begin(seed.parse().expect("a seed"));
        for _ in 0..years.parse().unwrap_or(1) {
            let year = session.date().map(|date| date.year);
            while session.date().map(|date| date.year) == year {
                session.step();
            }
            let sums = session.rivals().into_iter().map(|one| {
                let line = |line| one.books.line(line, 1).unwrap_or(0.0).round();
                let (express, freight) = (line(Line::ExpressRevenue), line(Line::FreightRevenue));
                format!("{}: {express} {freight}", one.id)
            });
            let sums: Vec<String> = sums.collect();
            println!("seed {seed} {}: {}", year.unwrap_or(0), sums.join(", "));
        }
    }
}

/// The groups that wait at each station and go to each other one of the same company.
fn waiting(session: &Session, bytes: &[u8]) {
    let groups = express::read(bytes).expect("the groups");
    let standing = buildings::read(bytes).expect("the buildings");
    let markers = buildings::read_markers(bytes, &standing).expect("their places");
    let freight = session.freight().expect("freight");
    let cells: BTreeMap<usize, usize> = markers
        .iter()
        .filter_map(|one| {
            let [x, _, z] = one.position.map(|part| f64::from(part) / CELL_UNITS);
            Some((one.slot, freight.map().ground.cell_at(x, z)?))
        })
        .collect();
    let cell = |building: u16| cells.get(&usize::from(building));
    let groups: Vec<_> = groups.iter().filter(|group| group.train == 0).collect();
    println!("{} groups wait", groups.len());
    for company in session.rivals() {
        for from in company.stations {
            for to in company.stations.iter().filter(|to| to.id != from.id) {
                let [here, there] = [from.id, to.id].map(|id| freight.stop_cells(id));
                let count = |kind: u8, on: bool| {
                    let mine = groups.iter().filter(|group| {
                        let goal = cell(group.to);
                        let goes = goal.is_some_and(|c| there.contains(c) && !here.contains(c));
                        let waits = cell(group.at).is_some_and(|c| here.contains(c));
                        group.kind == kind && waits && (!on || goes)
                    });
                    mine.count()
                };
                println!(
                    "{}: {} to {}: passengers and mail that wait {:?}, for there {:?}",
                    company.id,
                    from.label,
                    to.label,
                    KINDS.map(|kind| count(kind, false)),
                    KINDS.map(|kind| count(kind, true)),
                );
            }
        }
    }
}
