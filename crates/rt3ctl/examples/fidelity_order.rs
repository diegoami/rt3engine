//! What the engine does at which moment, for `tools/clock-compare.py`
//! (`docs/evidence/clock-and-order-v1.md`): the ticks at which its date, its money and
//! its freight clock move, and the cells whose prices change in each quarter of a day.
//!
//! The save is read as a map, as in `fidelity_trace`; no order is given.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example fidelity_order -- <root> <map name> <seed> <ticks> <first quarter> <quarters>
//! ```

use std::path::Path;
use std::process::ExitCode;

use engine::session::Session;
use rt3_kit::companies::Line;
use serde_json::{json, Value};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root, map, numbers @ ..] = args.as_slice() else {
        eprintln!(
            "usage: fidelity_order <root> <map name> <seed> <ticks> <first quarter> <quarters>"
        );
        return ExitCode::from(2);
    };
    let numbers: Vec<u64> = numbers.iter().filter_map(|one| one.parse().ok()).collect();
    let &[seed, ticks, first, quarters] = numbers.as_slice() else {
        eprintln!("fidelity_order: four whole numbers after the map's name");
        return ExitCode::from(2);
    };
    let root = Path::new(root);
    let told = steps(root, map, seed, ticks).and_then(|ticks| {
        Ok(json!({
            "schema": "fidelity-order/v1", "seed": seed, "ticks": ticks,
            "cells": cells(root, map, seed, first, quarters)?,
        }))
    });
    match told {
        Ok(told) => {
            println!("{told}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("fidelity_order: {error}");
            ExitCode::from(1)
        }
    }
}

fn steps(root: &Path, map: &str, seed: u64, ticks: u64) -> Result<Vec<Value>, String> {
    let mut session = rt3ctl::session_cmd::new_map_session(root, map, 24, seed, true)?;
    let mut all = vec![moment(&session, 0)?];
    for tick in 1..=ticks {
        if session.finished() || session.asked().is_some() {
            return Err(format!("the game stands before tick {tick}"));
        }
        session.step();
        all.push(moment(&session, tick)?);
    }
    Ok(all)
}

fn moment(session: &Session, tick: u64) -> Result<Value, String> {
    let date = session.date().ok_or("the game has no date")?;
    let books = session.books().ok_or("the game has no books")?;
    let line = |line| books.line(line, 0);
    Ok(json!({
        "tick": tick, "year": date.year, "month": date.month,
        "quarters": session.freight().map(|freight| freight.quarters()),
        "cash": books.cash(), "interest": line(Line::Interest), "overhead": line(Line::Overhead),
        "salaries": line(Line::Salaries), "player_cash": session.purse().map(|purse| purse.cash),
    }))
}

/// The cells whose price of any cargo moves in each of `quarters` quarters from `first`,
/// both counted from the opening.
fn cells(root: &Path, map: &str, seed: u64, first: u64, quarters: u64) -> Result<Value, String> {
    let file = root.join("maps").join(map).with_extension("gmp");
    let loaded = engine::freight::load(&file, root).map_err(|error| error.to_string())?;
    let mut freight = loaded.open(seed).map_err(|error| error.to_string())?;
    freight.advance_quarters(first);
    let (cells, cargoes) = (freight.map().ground.cells(), freight.map().cargo.len());
    let prices = |freight: &engine::freight::Freight| -> Vec<Vec<i32>> {
        let of = |cell| {
            (0..cargoes)
                .map(|cargo| freight.price(cell, cargo))
                .collect()
        };
        (0..cells).map(of).collect()
    };
    let mut before = prices(&freight);
    let mut changed = Vec::new();
    for quarter in first..first + quarters {
        freight.advance_quarters(quarter + 1);
        let after = prices(&freight);
        let moved: Vec<usize> = (0..cells)
            .filter(|&cell| before[cell] != after[cell])
            .collect();
        changed.push(json!([quarter, moved]));
        before = after;
    }
    Ok(json!({"cells": cells, "quarters": changed}))
}
