//! What it would come to to take down the railways that maps start with
//! (`docs/evidence/taking-down-v1.md`): what the map records as paid for each piece against
//! the company's ledger, and each line between two junctions or stations with its price,
//! what leaves the books and what is saved in a year.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example taking_down -- "$RT3_HOME" Poland "Japan Trembles"
//! ```

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use engine::session::{Session, TakeDown};
use rt3_kit::companies::Line;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, maps @ ..] = args.as_slice() else {
        eprintln!("usage: taking_down <install-root> <map>...");
        std::process::exit(2);
    };
    for map in maps {
        println!("== {map}");
        recorded(&Path::new(home).join("maps").join(format!("{map}.gmp")));
        match rt3ctl::session_cmd::new_map_session(Path::new(home), map, 1_200, 7, true) {
            Ok(session) => lines(&session),
            Err(error) => println!("  {error}"),
        }
    }
}

/// The prices the map's records have of what the player's company built, and its ledger.
fn recorded(map: &Path) {
    let Ok(bytes) = std::fs::read(map) else {
        println!("  no {}", map.display());
        return;
    };
    let (Some(stands), Some(books)) = (
        rt3_kit::standing::read(&bytes),
        rt3_kit::money::read(&bytes).and_then(|start| start.company),
    ) else {
        println!("  the player starts with no company");
        return;
    };
    let own = |owner: u32| Some(owner) == stands.player;
    let pieces = stands.pieces.iter();
    let pieces = pieces.filter(|one| own(one.state.owner.into()));
    let track: i64 = pieces.map(|one| i64::from(one.state.paid)).sum();
    let stations = stands.stations.iter().filter(|one| own(one.owner));
    let stations: f64 = stations.map(|one| one.paid).sum();
    let line = |line| books.0.line(line, 0).unwrap_or(0.0);
    println!(
        "  track: {track} by its pieces, {:.0} in the ledger; stations: {stations:.0} and {:.0}",
        line(Line::Track),
        line(Line::Stations)
    );
}

fn lines(session: &Session) {
    let started = Instant::now();
    let pieces = session.pieces();
    let held = session.pieces_held(&pieces);
    let found = started.elapsed().as_secs_f64() * 1e3;
    let mut left: BTreeSet<usize> = (0..pieces.count()).collect();
    left.retain(|piece| !held.contains_key(piece));
    println!(
        "  {} pieces, {} of them held by what stands there, found in {found:.1} ms",
        pieces.count(),
        held.len()
    );
    while let Some(first) = left.first().copied() {
        let line = pieces.line_through(first, |piece| held.contains_key(&piece));
        left.retain(|piece| !line.contains(piece));
        let started = Instant::now();
        let what = TakeDown::Track(pieces.stretches(&line));
        let said = session.check_take_down(&what);
        let took = started.elapsed().as_secs_f64() * 1e3;
        match said {
            Ok(said) => println!(
                "  {:4} pieces: ${:.0}K, ${:.0}K off the books, ${:.0}K less a year, trains {:?}, towns {:?} ({took:.0} ms)",
                said.pieces,
                said.cost / 1e3,
                said.written_off / 1e3,
                (said.upkeep[0] - said.upkeep[1]) / 1e3,
                said.trains,
                said.towns
            ),
            Err(refusal) => println!("  {:4} pieces: {refusal:?} ({took:.0} ms)", line.len()),
        }
    }
}
