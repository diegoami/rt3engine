//! Traces the engine's first trip or the quiet control from an original 9701 save.

use std::path::Path;

use engine::freight::{Freight, CELL_UNITS};
use engine::schedule::DEFAULT_DWELL_TICKS;
use engine::session::{BuiltStation, Session, SessionOrder};
use rt3_kit::companies::Line;
use rt3_kit::events::kind::Period;
use serde_json::{json, Value};

const LEDGER: [(&str, Line); 12] = [
    ("express_revenue", Line::ExpressRevenue),
    ("freight_revenue", Line::FreightRevenue),
    ("industry_profits", Line::IndustryProfits),
    ("misc_revenue", Line::MiscRevenue),
    ("track_maintenance", Line::TrackMaintenance),
    ("station_maintenance", Line::StationMaintenance),
    ("train_maintenance", Line::TrainMaintenance),
    ("fuel", Line::Fuel),
    ("interest", Line::Interest),
    ("overhead", Line::Overhead),
    ("salaries", Line::Salaries),
    ("misc_costs", Line::MiscCosts),
];

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [home, save, mode] = args.as_slice() else {
        return Err(
            "usage: cargo_trip_trace <installation> <pre-purchase save> trip|control".into(),
        );
    };
    let trip = match mode.to_str() {
        Some("trip") => true,
        Some("control") => false,
        _ => return Err("the mode must be trip or control".into()),
    };
    let result = run(Path::new(home), Path::new(save), trip)?;
    println!("{result}");
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|one| format!("{one:02x}")).collect()
}

fn run(home: &Path, save: &Path, trip: bool) -> Result<Value, String> {
    let mut game = rt3ctl::session_cmd::new_imported_save_session(home, save, 3, 7)?;
    let hash = rt3_kit::save::sha256(&std::fs::read(save).map_err(|why| why.to_string())?);
    let initial_digest = hex(&game.state_digest());
    if !game.trains().is_empty() {
        return Err("expected a save made before buying the train".into());
    }
    let station = |name| {
        game.built_stations()
            .iter()
            .find(|station| station.label == name)
            .cloned()
            .ok_or_else(|| format!("the save has no station named {name}"))
    };
    let stations = [station("Bath")?, station("Gloucester")?];
    let before = sample(&game, &stations, true)?;
    if trip {
        let order = |game: &mut Session, one| game.apply(one).map_err(|why| format!("{why:?}"));
        order(
            &mut game,
            SessionOrder::BuyTrain {
                locomotive: "Planet Loco".into(),
                cars: vec!["Boxcar".into(); 8],
            },
        )?;
        let train = game.trains().first().ok_or("the train was not bought")?.id;
        order(
            &mut game,
            SessionOrder::AssignSchedule {
                train,
                stops: stations.each_ref().map(|station| station.id).to_vec(),
                dwell_ticks: DEFAULT_DWELL_TICKS,
            },
        )?;
    }
    let mut points = vec![sample(&game, &stations, true)?];
    for _ in 0..64 {
        game.step();
        points.push(sample(&game, &stations, false)?);
    }
    Ok(json!({
        "save_sha256": hex(&hash), "seed": 7,
        "initial_digest": initial_digest, "end_digest": hex(&game.state_digest()),
        "before": before, "points": points,
    }))
}

fn sample(game: &Session, stations: &[BuiltStation; 2], all_cargo: bool) -> Result<Value, String> {
    let books = game.books().ok_or("no company books")?;
    let mut amounts = serde_json::Map::new();
    for (name, line) in LEDGER {
        amounts.insert(name.into(), json!(books.line(line, 0).ok_or(name)?));
    }
    amounts.insert("cash".into(), json!(books.cash()));
    amounts.insert("loads".into(), json!(books.loads.this_year));
    let freight = game.freight().ok_or("no freight")?;
    let stops: Vec<Value> = stations
        .iter()
        .map(|station| station_state(&freight, station, all_cargo))
        .collect::<Result<_, _>>()?;
    let train = game.trains().first().map(|one| {
        let cars: Vec<Value> = game
            .aboard_train(one.id)
            .into_iter()
            .map(|car| json!({"cargo": car.cargo, "loads": car.loads, "worth": car.dollars}))
            .collect();
        let calls: Vec<_> = one.trip.into_iter().flat_map(|trip| &trip.stops).map(|stop| {
            json!({ "station": stop.station, "arrival": stop.arrival, "departure": stop.departure })
        }).collect();
        json!({
            "cars": cars, "moved": one.moved, "calls": calls,
            "dwelling": one.trip.is_some_and(|trip| trip.dwelling()),
            "waiting": one.waiting,
            "worth_in_motion": game.aboard_value_in_motion(one.id),
        })
    });
    Ok(json!({
        "tick": game.tick(), "minute": game.calendar_minute(), "books": amounts,
        "stations": stops, "train": train,
        "clothing_hauled": game.hauled(Some(b"Clothing"), Period::YearToDate),
    }))
}

fn station_state(
    freight: &Freight,
    station: &BuiltStation,
    all_cargo: bool,
) -> Result<Value, String> {
    let ground = &freight.map().ground;
    let [x, z] = station.at.map(|point| point / CELL_UNITS);
    let cell = ground.cell_at(x, z).ok_or("station stands off the grid")?;
    let (col, row) = (cell % ground.cols, cell / ground.cols);
    if col == 0 || row == 0 || col + 1 >= ground.cols || row + 1 >= ground.rows {
        return Err("station's nine-cell area reaches beyond the grid".into());
    }
    let near = ((row - 1)..=(row + 1))
        .flat_map(|z| ((col - 1)..=(col + 1)).map(move |x| z * ground.cols + x));
    let cargo: Vec<Value> = freight
        .map()
        .cargo
        .iter()
        .enumerate()
        .filter(|(_, kind)| all_cargo || kind.name.eq_ignore_ascii_case("Clothing"))
        .map(|(index, kind)| {
            let stock: Vec<_> = near.clone().map(|one| freight.stock(one, index)).collect();
            json!({
                "name": kind.name,
                "price": freight.price(cell, index),
                "stock": stock.iter().sum::<f64>(),
                "home": freight.stock(cell, index),
                "cells": all_cargo.then_some(stock),
            })
        })
        .collect();
    Ok(json!({"name": station.label, "cell": [col, row], "size": station.size, "cargo": cargo}))
}
