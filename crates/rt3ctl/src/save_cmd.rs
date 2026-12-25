//! `rt3ctl save inspect` — read-only original `.gmc`/`.gms` inventory.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use rt3_kit::calendar::{self, Calendar};
use rt3_kit::rail::{
    self, ResolvedTrainDestination, ResolvedTrainRoute, SavedVehicle, StationName,
};
use rt3_kit::save::{self, Inventory, NotListed, SaveGame};

pub struct SaveInspect {
    pub path: PathBuf,
    pub json: bool,
    pub calendar: bool,
    pub consist: bool,
    pub station_names: bool,
    pub routes: bool,
}

pub fn run(command: SaveInspect) -> ExitCode {
    let bytes = match fs::read(&command.path) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("rt3ctl: cannot read {}: {e}", command.path.display());
            return ExitCode::from(1);
        }
    };
    let Inventory { version, save } = match save::inventory(&bytes) {
        Ok(inventory) => inventory,
        Err(why) => {
            eprintln!("rt3ctl: {}: {}", command.path.display(), refusal(why));
            return ExitCode::from(1);
        }
    };
    let calendar = if command.calendar {
        let Some(calendar) = calendar::read(&bytes) else {
            eprintln!(
                "rt3ctl: {}: invalid scenario calendar",
                command.path.display()
            );
            return ExitCode::from(1);
        };
        Some(calendar)
    } else {
        None
    };
    let consists = if command.consist {
        let Some(consists) = rail::train_consists(&save.trains, &save.cars) else {
            eprintln!(
                "rt3ctl: {}: invalid train consist links or type key",
                command.path.display()
            );
            return ExitCode::from(1);
        };
        Some(consists)
    } else {
        None
    };
    let station_names = if command.station_names {
        let Some(names) = save
            .stations
            .records
            .iter()
            .map(rail::station_name)
            .collect::<Option<Vec<_>>>()
        else {
            eprintln!(
                "rt3ctl: {}: invalid station name or slot",
                command.path.display()
            );
            return ExitCode::from(1);
        };
        Some(names)
    } else {
        None
    };
    let routes = if command.routes {
        let Some(routes) = rail::resolved_train_routes(&save.trains, &save.stations, &save.track)
        else {
            eprintln!(
                "rt3ctl: {}: invalid train route or destination",
                command.path.display()
            );
            return ExitCode::from(1);
        };
        Some(routes)
    } else {
        None
    };
    if !command.json {
        println!(
            "{}: {} bytes, source {}, terrain {}x{}, tiles {}, cities {}, buildings {}, companies {}, players {}, events {}, stations {}, cars {}, trains {}, track {}, track lines {}",
            command.path.display(),
            save.file_bytes,
            save.source_map,
            save.terrain.cols,
            save.terrain.rows,
            save.tiles.records.len(),
            save.cities.records.len(),
            save.buildings.records.len(),
            save.companies.records.len(),
            save.players.records.len(),
            save.events.records.len(),
            save.stations.records.len(),
            save.cars.records.len(),
            save.trains.records.len(),
            save.track.records.len(),
            save.track_lines.records.len()
        );
        if let Some(calendar) = calendar {
            println!(
                "  calendar: start {}, current {}, stored minutes {}",
                calendar.start, calendar.current, calendar.minutes
            );
        }
        if let Some(consists) = consists {
            if consists.is_empty() {
                println!("  no train consists");
            }
            for (index, vehicles) in consists.iter().enumerate() {
                println!("  consist {index}");
                for vehicle in vehicles {
                    println!(
                        "    car slot {} type {:?} stored type slot {}",
                        vehicle.car_slot,
                        String::from_utf8_lossy(vehicle.type_id),
                        vehicle.stored_type_slot
                    );
                }
            }
        }
        if let Some(names) = station_names {
            if names.is_empty() {
                println!("  no station names");
            }
            for station in names {
                println!(
                    "  station slot {} name {:?}",
                    station.station_slot,
                    String::from_utf8_lossy(station.name_bytes)
                );
            }
        }
        if let Some(routes) = routes.as_deref() {
            print_routes(routes);
        }
        return ExitCode::SUCCESS;
    }
    let name = command
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("save.gmc");
    match render_json(
        &save,
        version,
        name,
        calendar,
        consists.as_deref(),
        station_names.as_deref(),
        routes.as_deref(),
    ) {
        Ok(json) => {
            print!("{json}");
            ExitCode::SUCCESS
        }
        Err(detail) => {
            eprintln!("rt3ctl: {}: {detail}", command.path.display());
            ExitCode::from(1)
        }
    }
}

/// Why a save is not listed, as both commands say it.
pub fn refusal(why: NotListed) -> String {
    match why {
        NotListed::Unsupported => {
            "not a supported version-9701 save with all proven sections".to_string()
        }
        NotListed::Missing(section) => format!(
            "not a supported version-9701 save with all proven sections: its {section} cannot \
             be read"
        ),
        NotListed::RailwayUnchecked(section) => format!(
            "a version-9901 save with records in its section of {section}, which no save at hand \
             has proven for that version: only one without a railway is listed"
        ),
    }
}

fn render_json(
    save: &SaveGame,
    version: u32,
    name: &str,
    calendar: Option<Calendar>,
    consists: Option<&[Vec<SavedVehicle<'_>>]>,
    station_names: Option<&[StationName<'_>]>,
    routes: Option<&[ResolvedTrainRoute<'_>]>,
) -> Result<String, &'static str> {
    let (Some(company_names), Some(player_names)) = (
        save.companies
            .records
            .iter()
            .map(rt3_kit::companies::name)
            .collect::<Option<Vec<_>>>(),
        save.players
            .records
            .iter()
            .map(rt3_kit::players::name)
            .collect::<Option<Vec<_>>>(),
    ) else {
        return Err("invalid company/player name field");
    };
    let founded_years = save
        .companies
        .records
        .iter()
        .map(|record| rt3_kit::companies::founded_year(record).unwrap())
        .collect::<Vec<_>>();
    let (lo, hi) = save.terrain.height_range().unwrap_or((0.0, 0.0));
    let mut out = String::new();
    writeln!(out, "{{").unwrap();
    writeln!(out, "  \"file\": {},", crate::map_cmd::json_escape(name)).unwrap();
    writeln!(out, "  \"version\": {version},").unwrap();
    writeln!(
        out,
        "  \"source_map\": {},",
        crate::map_cmd::json_escape(&save.source_map)
    )
    .unwrap();
    writeln!(out, "  \"file_bytes\": {},", save.file_bytes).unwrap();
    writeln!(
        out,
        "  \"sha256\": {},",
        crate::map_cmd::json_escape(&save.sha256_hex())
    )
    .unwrap();
    if let Some(calendar) = calendar {
        let value = serde_json::json!({
            "start": calendar.start.to_string(),
            "current": calendar.current.to_string(),
            "minutes": calendar.minutes,
        });
        writeln!(out, "  \"calendar\": {value},").unwrap();
    }
    if let Some(consists) = consists {
        let value: Vec<_> = consists
            .iter()
            .map(|vehicles| {
                vehicles
                    .iter()
                    .map(|vehicle| {
                        serde_json::json!({
                            "car_slot": vehicle.car_slot,
                            "type_id": String::from_utf8_lossy(vehicle.type_id),
                            "stored_type_slot": vehicle.stored_type_slot,
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let value = serde_json::Value::from(value);
        writeln!(out, "  \"consists\": {value},").unwrap();
    }
    if let Some(names) = station_names {
        let value: Vec<_> = names
            .iter()
            .map(|station| {
                serde_json::json!({
                    "station_slot": station.station_slot,
                    "name": String::from_utf8_lossy(station.name_bytes),
                })
            })
            .collect();
        let value = serde_json::Value::from(value);
        writeln!(out, "  \"station_names\": {value},").unwrap();
    }
    if let Some(routes) = routes {
        let value = routes_json(routes);
        writeln!(out, "  \"routes\": {value},").unwrap();
    }
    writeln!(
        out,
        "  \"terrain\": {{\"grid_offset\": {}, \"rows\": {}, \"cols\": {}, \"min_height_m\": {lo:.1}, \"max_height_m\": {hi:.1}}},",
        save.terrain.offset, save.terrain.rows, save.terrain.cols
    )
    .unwrap();
    writeln!(
        out,
        "  \"tiles\": {{\"section_offset\": {}, \"records\": {}, \"dynamic_entries\": {}, \"end_offset\": {}}},",
        save.tiles.section_offset,
        save.tiles.records.len(),
        save.tiles.dynamic_entries(),
        save.tiles.end_offset
    )
    .unwrap();
    writeln!(
        out,
        "  \"cities\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}}},",
        save.cities.section_offset, save.cities.capacity, save.cities.records.len(), save.cities.end_offset
    )
    .unwrap();
    writeln!(
        out,
        "  \"buildings\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}}},",
        save.buildings.section_offset,
        save.buildings.capacity,
        save.buildings.records.len(),
        save.buildings.end_offset
    )
    .unwrap();
    writeln!(
        out,
        "  \"companies\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}, \"founded_years\": {:?}, \"names\": {}}},",
        save.companies.section_offset,
        save.companies.capacity,
        save.companies.records.len(),
        save.companies.end_offset,
        founded_years,
        json_strings(&company_names)
    )
    .unwrap();
    writeln!(
        out,
        "  \"players\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}, \"names\": {}}},",
        save.players.section_offset,
        save.players.capacity,
        save.players.records.len(),
        save.players.end_offset,
        json_strings(&player_names)
    )
    .unwrap();
    writeln!(
        out,
        "  \"stations\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}, \"trailer_bytes\": {}}},",
        save.stations.section_offset,
        save.stations.capacity,
        save.stations.records.len(),
        save.stations.end_offset,
        save.stations.trailer.len()
    )
    .unwrap();
    writeln!(
        out,
        "  \"cars\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}, \"trailer_bytes\": {}}},",
        save.cars.section_offset,
        save.cars.capacity,
        save.cars.records.len(),
        save.cars.end_offset,
        save.cars.trailer.len()
    )
    .unwrap();
    writeln!(
        out,
        "  \"trains\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}, \"trailer_bytes\": {}}},",
        save.trains.section_offset,
        save.trains.capacity,
        save.trains.records.len(),
        save.trains.end_offset,
        save.trains.trailer.len()
    )
    .unwrap();
    writeln!(
        out,
        "  \"track\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}, \"trailer_bytes\": {}}},",
        save.track.section_offset,
        save.track.capacity,
        save.track.records.len(),
        save.track.end_offset,
        save.track.trailer.len()
    )
    .unwrap();
    writeln!(
        out,
        "  \"track_lines\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}, \"trailer_bytes\": {}}},",
        save.track_lines.section_offset,
        save.track_lines.capacity,
        save.track_lines.records.len(),
        save.track_lines.end_offset,
        save.track_lines.trailer.len()
    )
    .unwrap();
    writeln!(
        out,
        "  \"events\": {{\"section_offset\": {}, \"capacity\": {}, \"records\": {}, \"end_offset\": {}}}",
        save.events.section_offset, save.events.capacity, save.events.records.len(), save.events.end_offset
    )
    .unwrap();
    writeln!(out, "}}").unwrap();
    Ok(out)
}

fn print_routes(routes: &[ResolvedTrainRoute<'_>]) {
    if routes.is_empty() {
        println!("  no train routes");
    }
    for (index, route) in routes.iter().enumerate() {
        let current = route
            .current_destination
            .map_or_else(|| "none".to_string(), |index| index.to_string());
        println!("  route {index} current destination {current}");
        for destination in &route.destinations {
            match destination {
                ResolvedTrainDestination::Station {
                    station,
                    track_slot,
                } => {
                    let track =
                        track_slot.map_or_else(|| "none".to_string(), |slot| slot.to_string());
                    println!(
                        "    station slot {} name {:?} track slot {track}",
                        station.station_slot,
                        String::from_utf8_lossy(station.name_bytes)
                    );
                }
                ResolvedTrainDestination::Track { track_slot } => {
                    println!("    track waypoint slot {track_slot}");
                }
            }
        }
    }
}

fn routes_json(routes: &[ResolvedTrainRoute<'_>]) -> serde_json::Value {
    let values: Vec<_> = routes
        .iter()
        .map(|route| {
            let destinations: Vec<_> = route
                .destinations
                .iter()
                .map(|destination| match destination {
                    ResolvedTrainDestination::Station {
                        station,
                        track_slot,
                    } => serde_json::json!({
                        "kind": "station",
                        "station_slot": station.station_slot,
                        "name": String::from_utf8_lossy(station.name_bytes),
                        "track_slot": track_slot,
                    }),
                    ResolvedTrainDestination::Track { track_slot } => serde_json::json!({
                        "kind": "track",
                        "track_slot": track_slot,
                    }),
                })
                .collect();
            serde_json::json!({
                "current_destination": route.current_destination,
                "destinations": destinations,
            })
        })
        .collect();
    serde_json::Value::from(values)
}

fn json_strings(values: &[&str]) -> String {
    format!(
        "[{}]",
        values
            .iter()
            .map(|value| crate::map_cmd::json_escape(value))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_json_includes_actor_names() {
        let Some(path) = crate::fixture_path("RT3_CONTROL_SAVE") else {
            eprintln!("RT3_CONTROL_SAVE unset; skipping JSON actor check");
            return;
        };
        let bytes = fs::read(path).unwrap();
        let save = save::from_bytes(&bytes).unwrap();
        let json = render_json(&save, 9701, "control.gms", None, None, None, None).unwrap();
        assert!(json.contains("Great Republic"));
        assert!(json.contains("George Hudson"));
        assert!(json.contains("\"stations\""));
        assert!(json.contains("\"cars\""));
        assert!(json.contains("\"trains\""));
        assert!(json.contains("\"track\""));
        assert!(json.contains("\"track_lines\""));
        assert!(json.ends_with("}\n"));
    }

    #[test]
    fn invalid_actor_name_is_an_error_not_json() {
        let Some(path) = crate::fixture_path("RT3_CONTROL_SAVE") else {
            eprintln!("RT3_CONTROL_SAVE unset; skipping invalid-name JSON check");
            return;
        };
        let bytes = fs::read(path).unwrap();
        let mut save = save::from_bytes(&bytes).unwrap();
        save.companies.records[2].data[4] = 0xff;
        assert_eq!(
            render_json(&save, 9701, "control.gms", None, None, None, None),
            Err("invalid company/player name field")
        );
    }
}
