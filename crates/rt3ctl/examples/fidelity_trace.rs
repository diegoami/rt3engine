//! Lets the engine run from a save of the original, with no order given, and prints
//! what it holds at the start and at each month boundary, for
//! `tools/fidelity-compare.py` (`docs/evidence/fidelity-first-difference-v1.md`).
//!
//! No command starts a game from a save without track. So the save is read as a map: `root`
//! is a scratch folder that `fidelity-compare.py` makes, with the save under `maps/` and the
//! installation's `Data` linked. What the engine then does not take from the save shows in the trace.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example fidelity_trace -- <root> <map name> <months> <seed>
//! ```

use std::path::Path;
use std::process::ExitCode;

use engine::session::Session;
use rt3_kit::companies::Line;
use serde_json::{json, Map, Value};

const LINES: [(&str, Line); 12] = [
    ("company.interest", Line::Interest),
    ("company.overhead", Line::Overhead),
    ("company.salaries", Line::Salaries),
    ("company.misc_costs", Line::MiscCosts),
    ("company.express_revenue", Line::ExpressRevenue),
    ("company.freight_revenue", Line::FreightRevenue),
    ("company.industry_profits", Line::IndustryProfits),
    ("company.stations", Line::Stations),
    ("company.track", Line::Track),
    ("company.trains", Line::Trains),
    ("company.industry_buildings", Line::IndustryBuildings),
    ("company.bonds", Line::Bonds),
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root, map, months, seed] = args.as_slice() else {
        eprintln!("usage: fidelity_trace <root> <map name> <months> <seed>");
        return ExitCode::from(2);
    };
    let (Ok(months), Ok(seed)) = (months.parse::<u32>(), seed.parse::<u64>()) else {
        eprintln!("fidelity_trace: the months and the seed are whole numbers");
        return ExitCode::from(2);
    };
    match trace(Path::new(root), map, months, seed) {
        Ok(points) => {
            println!(
                "{}",
                json!({"schema": "fidelity-trace/v1", "map": map, "seed": seed, "points": points})
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("fidelity_trace: {error}");
            ExitCode::from(1)
        }
    }
}

fn trace(root: &Path, map: &str, months: u32, seed: u64) -> Result<Vec<Value>, String> {
    // A longer horizon than is run, so that the game does not end at the last boundary.
    let mut session =
        rt3ctl::session_cmd::new_map_session(root, map, months.saturating_add(12), seed, true)?;
    let mut points = vec![point(&session, "start".to_owned())?];
    for month in 1..=months {
        while session.month() < month {
            if session.finished() {
                return Err(format!("the game ended before month {month}"));
            }
            if session.asked().is_some() {
                return Err(format!("a choice is asked before month {month}"));
            }
            session.step();
        }
        points.push(point(&session, format!("month-{month}"))?);
    }
    Ok(points)
}

fn point(session: &Session, tag: String) -> Result<Value, String> {
    let mut fields = Map::new();
    let mut put = |name: &str, value: Value| {
        fields.insert(name.to_owned(), value);
    };
    if let Some(date) = session.date() {
        // The original's minute counter at the first of the month.
        let months = i64::from(date.year) * 12 + i64::from(date.month) - 1;
        put("minutes", json!(months * 28 * 1440));
    }
    if let Some(state) = session.economy_state() {
        put("economic_state", json!(state));
    }
    if let Some(books) = session.books() {
        put("company.cash", json!(books.cash()));
        put("company.book_value", json!(books.book_value(0)));
        put("company.shares", json!(books.shares));
        put("company.dividend_rate", json!(books.dividend_rate));
        put("company.bond_count", json!(books.bonds.len()));
        put("company.yearly_overhead", json!(books.yearly_overhead));
        put("company.salary", json!(books.chairman_salary));
        for (name, line) in LINES {
            put(name, json!(books.line(line, 0)));
        }
    }
    if let Some(price) = session.share_price() {
        put("company.share_price", json!(price));
    }
    if let Some(purse) = session.purse() {
        put("player.cash", json!(purse.cash));
        put("player.shares", json!(purse.shares));
    }
    let rivals = session.rivals();
    let theirs =
        |of: fn(&engine::session::RivalView<'_>) -> usize| -> usize { rivals.iter().map(of).sum() };
    put("count.companies", json!(1 + rivals.len()));
    put(
        "count.trains",
        json!(session.trains().len() + theirs(|one| one.trains.len())),
    );
    put(
        "count.stations",
        json!(session.built_stations().len() + theirs(|one| one.stations.len())),
    );
    put("count.track", json!(session.track_pieces(None)));

    let freight = session.freight().ok_or("the game has no freight")?;
    let map = freight.map();
    put("count.buildings", json!(freight.standing().count()));
    let placed: Vec<_> = freight.standing().map(|(_, one)| [one.x, one.z]).collect();
    let (cells, cargoes) = (map.ground.cells(), map.cargo.len());
    let everywhere = || (0..cells).flat_map(|cell| (0..cargoes).map(move |cargo| (cell, cargo)));
    let price: Vec<_> = everywhere().map(|(c, k)| freight.price(c, k)).collect();
    let demand: Vec<_> = everywhere().map(|(c, k)| freight.demand(c, k)).collect();
    let stock: Vec<_> = everywhere().map(|(c, k)| freight.stock(c, k)).collect();
    Ok(json!({
        "tag": tag, "fields": fields, "placed": placed, "cells": cells, "cargoes": cargoes,
        "grid": {"price": price, "demand": demand, "stock": stock},
    }))
}
