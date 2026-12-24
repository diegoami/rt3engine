//! What stands on each map as a game begins, by company (`docs/evidence/standing-railways-v1.md`):
//! track, structures, stations, trains, industry and books.
//!
//! ```sh
//! cargo run --release -p rt3-kit --example standing_railways -- "$RT3_HOME"/maps/*.gmp
//! ```

use std::collections::BTreeMap;

use rt3_kit::companies::{self, Finance, Line};
use rt3_kit::players::{self, Chairman};
use rt3_kit::rail::{self, TrackLayout, TrackStructure};
use rt3_kit::{buildings, cities};

fn main() {
    for path in std::env::args().skip(1) {
        let name = std::path::Path::new(&path)
            .file_stem()
            .map_or(path.clone(), |name| name.to_string_lossy().into_owned());
        match std::fs::read(&path) {
            Ok(bytes) => {
                if show(&name, &bytes).is_none() {
                    println!("{name}: a section does not read");
                }
            }
            Err(error) => println!("{name}: {error}"),
        }
    }
}

fn show(name: &str, bytes: &[u8]) -> Option<()> {
    let companies = companies::read(bytes)?.records;
    let players = players::read(bytes)?;
    let chairs: Vec<Chairman> = players.records.iter().filter_map(Chairman::read).collect();
    let track = rail::track(bytes)?;
    let stations = rail::stations(bytes)?;
    let trains = rail::trains(bytes)?;
    let routes = rail::train_routes(&trains);
    let _ = cities::read(bytes)?;
    let buildings = buildings::read(bytes)?;
    println!(
        "== {name}: {} companies, {} players, {} pieces, {} stations, {} trains, {} buildings; first player: company {:?} human {:?} cash {:?}",
        companies.len(),
        chairs.len(),
        track.records.len(),
        stations.records.len(),
        trains.records.len(),
        buildings.records.len(),
        chairs.first().map(|c| c.company),
        chairs.first().map(|c| c.human),
        chairs.first().map(|c| c.cash),
    );
    let mut owners: BTreeMap<u16, BTreeMap<String, usize>> = BTreeMap::new();
    for record in &track.records {
        let state = rail::track_state(record)?;
        let own = owners.entry(state.owner).or_default();
        let kind = match state.structure {
            TrackStructure::Ground | TrackStructure::RampFoot | TrackStructure::Ramp => {
                "ground".to_string()
            }
            other => format!("{other:?}"),
        };
        *own.entry(kind).or_default() += 1;
        *own.entry("all".into()).or_default() += 1;
        match state.layout {
            TrackLayout::Double => *own.entry("double".into()).or_default() += 1,
            TrackLayout::Transition => *own.entry("transition".into()).or_default() += 1,
            TrackLayout::Single => {}
        }
        if state.electric {
            *own.entry("electric".into()).or_default() += 1;
        }
        *own.entry("paid$".into()).or_default() += state.paid as usize;
    }
    let word = |data: &[u8], at: usize| {
        data.get(at..at + 4)
            .map(|b| i32::from_le_bytes(b.try_into().unwrap()))
            .unwrap_or(-999)
    };
    for record in &companies {
        let Some(finance) = Finance::read(record) else {
            println!("  company does not read");
            continue;
        };
        println!(
            "  company {} {:?} active {} chairman {} founded {} shares {} cash {:.0} stations {:.0} track {:.0} trains {:.0} industry {:.0} bonds {:.0} ({}) price {} div {} rev {:?} profit {:?} salary {} overhead {}",
            finance.id,
            companies::name(record).unwrap_or("?"),
            finance.active,
            finance.chairman,
            finance.founded_year,
            finance.shares,
            finance.cash(),
            finance.line(Line::Stations, 0)?,
            finance.line(Line::Track, 0)?,
            finance.line(Line::Trains, 0)?,
            finance.line(Line::IndustryBuildings, 0)?,
            finance.line(Line::Bonds, 0)?,
            finance.bonds.len(),
            finance.share_price,
            finance.dividend_rate,
            finance.revenue(0),
            finance.profit(1),
            finance.chairman_salary,
            finance.yearly_overhead,
        );
        let counted: Vec<i32> = (0..7).map(|i| word(&record.data, 0x7664 + i * 4)).collect();
        println!("    pieces of the company's own count {counted:?}");
    }
    for (owner, counts) in &owners {
        println!("  track of {owner}: {counts:?}");
    }
    for chair in &chairs {
        if chair.in_use || chair.company != 0 {
            println!(
                "  player {} human {} in use {} company {} cash {:.0} holds {:?}",
                chair.id,
                chair.human,
                chair.in_use,
                chair.company,
                chair.cash,
                chair
                    .holdings
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| **n != 0)
                    .collect::<Vec<_>>()
            );
        }
    }
    let mut by: BTreeMap<i32, usize> = BTreeMap::new();
    for record in &trains.records {
        *by.entry(word(&record.data, 0x51)).or_default() += 1;
    }
    println!(
        "  trains by company {by:?}; routes read {}",
        routes.is_some()
    );
    Some(())
}
