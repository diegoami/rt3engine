//! Prints the territories, companies and chairmen of maps and saves
//! (`docs/evidence/territories-v1.md`, `docs/evidence/company-finance-v1.md`).
//!
//! ```sh
//! cargo run --release -p rt3-kit --example finance_records -- "$RT3_HOME/maps/Texas Tea.gmp" --cities
//! ```

use rt3_kit::companies::{self, Finance, Line, Market};
use rt3_kit::players::{self, Chairman};
use rt3_kit::{cities, territories};

const LINES: [(Line, &str); 18] = [
    (Line::ExpressRevenue, "express revenue"),
    (Line::FreightRevenue, "freight revenue"),
    (Line::IndustryProfits, "industry profits"),
    (Line::MiscRevenue, "misc revenue"),
    (Line::TrackMaintenance, "track maintenance"),
    (Line::StationMaintenance, "station maintenance"),
    (Line::TrainMaintenance, "train maintenance"),
    (Line::Fuel, "fuel"),
    (Line::Interest, "interest"),
    (Line::Overhead, "overhead"),
    (Line::Salaries, "salaries"),
    (Line::MiscCosts, "misc costs"),
    (Line::Cash, "cash"),
    (Line::Stations, "stations"),
    (Line::Track, "track"),
    (Line::Trains, "trains"),
    (Line::IndustryBuildings, "industry buildings"),
    (Line::Bonds, "bonds"),
];

fn main() {
    let mut paths = Vec::new();
    let mut with_cities = false;
    for argument in std::env::args().skip(1) {
        if argument == "--cities" {
            with_cities = true;
        } else {
            paths.push(argument);
        }
    }
    if paths.is_empty() {
        eprintln!("usage: finance_records [--cities] <map or save>...");
        std::process::exit(2);
    }
    let mut failed = false;
    for path in paths {
        let name = std::path::Path::new(&path)
            .file_name()
            .map_or(path.clone(), |name| name.to_string_lossy().into_owned());
        println!("== {name}");
        let shown = std::fs::read(&path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| show(&bytes, with_cities).ok_or("unreadable section".to_owned()));
        if let Err(error) = shown {
            eprintln!("{name}: {error}");
            failed = true;
        }
    }
    if failed {
        std::process::exit(1);
    }
}

fn show(bytes: &[u8], with_cities: bool) -> Option<()> {
    let map = territories::read_map(bytes)?;
    let records = territories::read(bytes)?;
    for territory in records.iter().filter(|t| map.is_painted(t.slot)) {
        println!(
            "territory {} {}: {}, price {}, {} land cells",
            territory.slot,
            String::from_utf8_lossy(territory.name_bytes()),
            if territory.restricted() {
                "restricted"
            } else {
                "open"
            },
            territory.access_price(),
            territory.land_cells(),
        );
    }
    if with_cities {
        let collection = cities::read(bytes)?;
        let markers = cities::read_markers(bytes, &collection)?;
        for (city, marker) in collection.records.iter().zip(markers) {
            let label = city.label_bytes()?.split(|&byte| byte == 0).next()?;
            let [x, _, z] = marker.position;
            println!(
                "  {}: column {:.1}, row {:.1}, territory {}",
                String::from_utf8_lossy(label),
                x / 92.0,
                z / 92.0,
                map.territory_at(x, z)?,
            );
        }
    }

    let market = Market::read(bytes)?;
    let mut prices = Vec::new();
    for record in companies::read(bytes)?.records {
        let finance = Finance::read(&record)?;
        prices.push((finance.id as usize, f64::from(finance.share_price)));
        show_company(companies::name(&record).unwrap_or("?"), &finance, &market)?;
    }
    let price = |id| prices.iter().find(|entry| entry.0 == id).map(|e| e.1);
    for record in players::read(bytes)?.records {
        let player = Chairman::read(&record)?;
        if !player.in_use {
            continue;
        }
        println!(
            "chairman {} {}: company {}, cash {:.0}, net worth {:.0}, purchasing power {:.0}",
            player.id,
            players::name(&record).unwrap_or("?"),
            player.company,
            player.cash,
            player.net_worth(price)?,
            player.purchasing_power(price)?,
        );
    }
    Some(())
}

fn show_company(name: &str, finance: &Finance, market: &Market) -> Option<()> {
    println!(
        "company {} {name}: {}, chairman {}, founded {}, {} shares at {} (computed {}), book value {:.0} ({:.2} a share)",
        finance.id,
        if finance.active { "active" } else { "closed" },
        finance.chairman,
        finance.founded_year,
        finance.shares,
        finance.share_price,
        finance.computed_share_price(market)?,
        finance.book_value(0)?,
        finance.book_value_per_share(0)?,
    );
    for (line, label) in LINES {
        let values = [
            finance.line(line, 0)?,
            finance.line(line, 1)?,
            finance.line_lifetime(line),
        ];
        if values != [0.0; 3] {
            let [now, last, ever] = values;
            println!("  {label:<20}{now:>14.0}{last:>14.0}{ever:>14.0}");
        }
    }
    for bond in &finance.bonds {
        println!(
            "  bond {} at {:.2} % due {}",
            bond.principal,
            bond.rate * 100.0,
            bond.due_year
        );
    }
    for (slot, cargo) in finance.cargo.iter().enumerate() {
        if cargo.lifetime() > 0.0 {
            println!("  cargo {slot}: {:.2} loads", cargo.lifetime());
        }
    }
    let closed: Vec<_> = (1..companies::TERRITORY_SLOTS)
        .filter(|&slot| !finance.territories[slot].access)
        .collect();
    println!("  no access to territories {closed:?}");
    Some(())
}
