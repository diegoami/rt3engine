//! `rt3ctl sim boot` — start the native session from an original save
//! (milestone 8, claims C1–C4).
//!
//! The run takes the world's terrain and city/building counts, the track graph
//! and the station records from the save, declares the rest (seed, cash,
//! consist, station labels and competitor policy), continues the joined
//! economy and rail scenario for a bounded number of months, and reports what
//! it used, what it declared and what the save carries that the engine cannot
//! read yet. The rules and gaps are recorded in `docs/evidence/save-entry-v1.md`.

use std::fs;
use std::path::{Path as FsPath, PathBuf};
use std::process::ExitCode;

use engine::carriage::{Extras, Opening, SavedTowns, Wanted};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::exact::Angles;
use engine::freight::TOWNS_NAMED_VERSION;
use engine::industry::IndustryRules;
use engine::level::Level;
use engine::movement::Path;
use engine::schedule::Consist;
use engine::session::{
    save_matches_consist, SaveConsistMode, SaveStart, SavedPlacement, SavedPositionBasis, Session,
    SessionRules, CORRECTED_SINCE,
};
use engine::world;
use rt3_kit::calendar::{self, Calendar};
use rt3_kit::corrections;
use rt3_kit::profile::{Identity, Rules};
use rt3_kit::rail::{self, TrackGraph};
use rt3_kit::save;
use serde_json::{json, Value};

use crate::company_cmd::{catalogue_consist, load_consist_catalogue};
use crate::profile::{Choice, Source};
use crate::session_cmd::{
    ImportedRules, BARS_SINCE, BOOKS_SINCE, CARS_SINCE, DENSITY_SINCE, ECONOMY_SINCE, EXTRAS_SINCE,
    HELD_SINCE, OBSTACLES_SINCE, SHARED_SINCE, UPGRADES_SINCE, WARNED_SINCE,
};
use crate::sim_cmd::file_label;

/// Declared ticks per simulated month, as in the M5–M7 runs.
const TICKS_PER_MONTH: u32 = 30;

/// Arguments of `rt3ctl sim boot`.
pub struct Boot {
    pub save: PathBuf,
    pub path: Option<PathBuf>,
    pub months: u32,
    pub seed: u64,
    /// Station-DB slots used as the origin and destination, in stop order.
    pub stations: Vec<(usize, String)>,
    pub calendar: bool,
    pub saved_consist: bool,
    pub saved_route: bool,
    /// Start the boot trip at the saved train's position.
    pub saved_position: bool,
    pub json: bool,
}

/// Parses the arguments after `sim boot`.
pub fn parse<'a, I>(args: I) -> Result<Boot, String>
where
    I: Iterator<Item = &'a String>,
{
    parse_named("sim boot", args)
}

/// Parses `sim boot`'s options for `command`, which names it in messages.
pub(crate) fn parse_named<'a, I>(command: &str, args: I) -> Result<Boot, String>
where
    I: Iterator<Item = &'a String>,
{
    let mut save = None;
    let mut path = None;
    let mut months = None;
    let mut seed = 0u64;
    let mut stations: Vec<(usize, String)> = Vec::new();
    let mut calendar = false;
    let mut saved_consist = false;
    let mut saved_route = false;
    let mut saved_position = false;
    let mut json = false;
    let mut rest = args;
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--calendar" => calendar = true,
            "--saved-consist" => saved_consist = true,
            "--saved-route" => saved_route = true,
            "--saved-position" => saved_position = true,
            "--json" => json = true,
            "--save" => {
                let value = rest
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("{command}: --save needs a value"))?;
                save = Some(PathBuf::from(value));
            }
            "--path" => {
                let value = rest
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("{command}: --path needs a value"))?;
                path = Some(PathBuf::from(value));
            }
            "--months" => {
                let value = rest
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("{command}: --months needs a value"))?;
                let parsed = value.parse::<u32>().map_err(|_| {
                    format!("{command}: --months needs a whole number, got {value}")
                })?;
                if parsed == 0 {
                    return Err(format!("{command}: --months must be at least 1"));
                }
                months = Some(parsed);
            }
            "--seed" => {
                let value = rest
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("{command}: --seed needs a value"))?;
                seed = value
                    .parse::<u64>()
                    .map_err(|_| format!("{command}: --seed needs a whole number, got {value}"))?;
            }
            "--station" => {
                let value = rest
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("{command}: --station needs <slot>:<label>"))?;
                let Some((slot, label)) = value.split_once(':') else {
                    return Err(format!(
                        "{command}: --station needs <slot>:<label>, got {value}"
                    ));
                };
                let slot = slot.parse::<usize>().map_err(|_| {
                    format!("{command}: --station slot must be a whole number, got {slot}")
                })?;
                if label.is_empty() {
                    return Err(format!("{command}: --station {slot}: needs a label"));
                }
                if stations.iter().any(|(used, _)| *used == slot) {
                    return Err(format!("{command}: --station slot {slot} is given twice"));
                }
                if stations.len() == 2 {
                    return Err(format!("{command}: at most two --station options are used"));
                }
                stations.push((slot, label.to_string()));
            }
            other if other.starts_with("--") => {
                return Err(format!("{command}: unknown option {other}"));
            }
            other => return Err(format!("{command}: unexpected argument {other}")),
        }
    }
    let save = save.ok_or_else(|| format!("{command} needs --save <file>"))?;
    let months = months.ok_or_else(|| format!("{command} needs --months <n>"))?;
    if saved_route && !stations.is_empty() {
        return Err(format!(
            "{command}: --saved-route cannot be combined with --station"
        ));
    }
    Ok(Boot {
        save,
        path,
        months,
        seed,
        stations,
        calendar,
        saved_consist,
        saved_route,
        saved_position,
        json,
    })
}

/// Runs `rt3ctl sim boot`.
pub fn run(boot: Boot, choice: &Choice) -> ExitCode {
    let source = match choice.open(boot.path.clone()) {
        Ok(source) => source,
        Err(none) => {
            eprintln!("rt3ctl: {}", none.message);
            return ExitCode::from(none.exit_code());
        }
    };
    let label = file_label(&boot.save);
    let bytes = match fs::read(&boot.save) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("rt3ctl: cannot read {label}: {error}");
            return ExitCode::from(1);
        }
    };
    let save = match save::from_bytes_or_why(&bytes) {
        Ok(save) => save,
        Err(why) => {
            eprintln!("rt3ctl: {label}: {}", crate::save_cmd::refusal(why));
            return ExitCode::from(1);
        }
    };
    if let Err(strange) = source.refuse_strange(&save, &bytes, &label) {
        eprintln!("rt3ctl: {strange}");
        return ExitCode::from(1);
    }
    let calendar = if boot.calendar {
        let Some(calendar) = calendar::read(&bytes) else {
            eprintln!("rt3ctl: {label}: invalid scenario calendar");
            return ExitCode::from(1);
        };
        if calendar.current.checked_add_months(boot.months).is_none() {
            eprintln!(
                "rt3ctl: {label}: calendar horizon exceeds year {}",
                u16::MAX
            );
            return ExitCode::from(1);
        }
        Some(calendar)
    } else {
        None
    };
    let inputs = BootInputs {
        months: boot.months,
        seed: boot.seed,
        stations: boot.stations.clone(),
        saved_consist: boot.saved_consist,
        saved_route: boot.saved_route,
        saved_position: boot.saved_position,
        angles: Angles::default(),
    };
    let Started {
        mut session,
        start,
        saved,
        placement,
    } = match start_session(
        &source,
        &label,
        &save,
        &bytes,
        &inputs,
        SavedPositionBasis::LeadCar,
    ) {
        Ok(started) => started,
        Err(failure) => {
            eprintln!("rt3ctl: {}", failure.message());
            return ExitCode::from(1);
        }
    };

    let start_digest = hex(&session.state_digest());
    let mut monthly = Vec::new();
    for month in 1..=boot.months {
        let target = u64::from(month) * u64::from(TICKS_PER_MONTH);
        while session.tick() < target && !session.finished() {
            session.step();
        }
        monthly.push((month, session.tick(), hex(&session.state_digest())));
    }
    let end = EndState {
        tick: session.tick(),
        month: session.month(),
        digest: hex(&session.state_digest()),
        finished: session.finished(),
    };

    if boot.json {
        let mut report = report_json(&save, &start, &start_digest, &monthly, &end, calendar);
        if let Some(saved) = &saved {
            add_saved_consist(&mut report, &start, saved);
        }
        add_saved_route(&mut report, &start, &session);
        if let Some(placement) = &placement {
            add_saved_position(&mut report, placement);
        }
        if let Some(profile) = source.report() {
            report["profile"] = profile;
        }
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("rt3ctl: cannot render the report: {error}");
                return ExitCode::from(1);
            }
        }
    } else {
        println!("boot {label}");
        println!(
            "source_map {} save_sha256 {}",
            start.source_map,
            save.sha256_hex()
        );
        println!(
            "used terrain {}x{} cities {} buildings {} companies {} players {} stations {} cars {} trains {} track_pieces {} track_edges {}",
            start.terrain_cols,
            start.terrain_rows,
            start.cities,
            start.buildings,
            start.companies,
            start.players,
            start.stations,
            start.cars,
            start.trains,
            start.track_pieces,
            start.track_edges
        );
        print!(
            "declared seed {} months {} ticks_per_month {} initial_cash {}",
            start.declared.seed,
            start.declared.months,
            start.declared.ticks_per_month,
            start.declared.initial_cash,
        );
        if start.saved_route.is_none() {
            print!(
                " station {}:{} station {}:{}",
                start.declared.station_slots[0],
                start.declared.station_labels[0],
                start.declared.station_slots[1],
                start.declared.station_labels[1],
            );
        }
        if let Some(saved) = &saved {
            println!();
            println!(
                "saved consist {} [{}] vehicles [{}]",
                start.declared.locomotive,
                start.declared.cars.join(", "),
                saved.vehicle_type_ids.join(", ")
            );
        } else {
            println!(
                " consist {} [{}]",
                start.declared.locomotive,
                start.declared.cars.join(", ")
            );
        }
        if let Some(route) = &start.saved_route {
            print!("saved route");
            let stops = session
                .schedule()
                .map_or(&[][..], |schedule| &schedule.stops);
            for (stop, track_slot) in stops.iter().zip(&route.track_slots) {
                print!(
                    " station {}:{:?} track {track_slot}",
                    stop.station.slot, stop.station.label
                );
            }
            print!(
                " path_pieces {}",
                session.path().map_or(0, |path| path.pieces.len())
            );
            if !route.track_waypoints.is_empty() {
                let waypoints = route
                    .track_waypoints
                    .iter()
                    .map(|point| format!("{}:{}", point.destination_index, point.track_slot))
                    .collect::<Vec<_>>()
                    .join(", ");
                print!(" track_waypoints [{waypoints}]");
            }
            println!();
        }
        if let Some(placement) = &placement {
            println!(
                "start position saved train ({:.2}, {:.2}) cells piece {} path_point {} distance {:.1} gap {:.3} cells",
                placement.position[0],
                placement.position[1],
                placement.piece,
                placement.point,
                placement.distance,
                placement.gap_cells,
            );
        }
        if let Some(calendar) = calendar {
            println!(
                "calendar scenario_start {} saved_current {} stored_minutes {}",
                calendar.start, calendar.current, calendar.minutes
            );
        }
        let date_label = |month| {
            calendar.map_or_else(String::new, |calendar| {
                format!(" date {}", projected_date(calendar, month))
            })
        };
        println!("start tick 0{} state_sha256 {start_digest}", date_label(0));
        for (month, tick, digest) in &monthly {
            println!(
                "month {month} tick {tick}{} state_sha256 {digest}",
                date_label(*month)
            );
        }
        println!("state_sha256 {}", end.digest);
        if end.finished {
            println!(
                "stop horizon {} ticks reached",
                session.horizon_ticks().unwrap_or(session.tick())
            );
        }
    }
    ExitCode::SUCCESS
}

/// The inputs that, with a save and an installation, determine a booted
/// session; `sim session` records them in its checkpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootInputs {
    pub months: u32,
    pub seed: u64,
    pub stations: Vec<(usize, String)>,
    pub saved_consist: bool,
    pub saved_route: bool,
    /// The boot trip starts at the saved train's position.
    pub saved_position: bool,
    /// Whose sines and angles the game goes by: ours in every new one (`angles` 1).
    pub angles: Angles,
}

fn by_angles(session: Session, angles: Angles) -> Option<Session> {
    match angles {
        Angles::Rounded => Some(session),
        Angles::Platform => session.with_platform_angles(),
    }
}

/// A booted session with what it took from the save.
pub(crate) struct Started {
    pub session: Session,
    pub start: SaveStart,
    saved: Option<SavedComposition>,
    placement: Option<SavedPlacement>,
}

/// Why a session could not start.
#[derive(Debug)]
pub(crate) enum StartFailure {
    /// The save's source map is not in the installation.
    MapNotInstalled(String),
    /// Any other reason, already worded for the user.
    Other(String),
}

impl StartFailure {
    pub(crate) fn message(&self) -> &str {
        match self {
            StartFailure::MapNotInstalled(message) | StartFailure::Other(message) => message,
        }
    }
}

/// Reads a save that a session of these rules can begin from, or says to the player why
/// none can (`docs/evidence/save-formats-v1.md`).
pub(crate) fn state_of(rules: Rules, bytes: &[u8]) -> Result<save::SaveGame, String> {
    use rt3_kit::formats::{new_in_1_06, V9801, V9901};
    let version = rt3_kit::map::GmpMap::peek_version(bytes);
    match (version, rules) {
        (Some(V9901), Rules::V105) => {
            return Err(
                "this is a save of the community patch 1.06, and 1.05 does not open \
                        those: name a profile of 1.06"
                    .to_string(),
            )
        }
        // One of 9701 is opened by 1.06 as it is, and written again with the same in it.
        (Some(V9801), Rules::Community106) => {
            return Err(
                "this is a save of 1.05 with one of its eight late locomotives. That 1.06 \
                        opens those was not seen yet, so none is played by it: leave the \
                        profile out"
                    .to_string(),
            )
        }
        (Some(V9901), Rules::Community106) => {
            // One that is damaged says so below.
            let whole = save::inventory(bytes).is_ok();
            if let Some(what) = new_in_1_06(bytes).filter(|_| whole) {
                return Err(format!(
                    "this save has {what}, which only 1.06 knows and which is not played yet"
                ));
            }
        }
        _ => {}
    }
    save::state_from_bytes(rules, bytes).map_err(crate::save_cmd::refusal)
}

/// Starts a save with its own calendar, freight, companies and cash, by the
/// versions of the rules and the level that its boot names.
pub(crate) fn import_session(
    source: &Source,
    path: &FsPath,
    save: &save::SaveGame,
    bytes: &[u8],
    rules: ImportedRules,
    (months, seed, angles): (u32, u64, Angles),
) -> Result<Session, StartFailure> {
    let ImportedRules {
        state,
        trains,
        events,
        level,
        towns,
        money: of_money,
        rivals: of_rivals,
        bridges,
        freight: of_freight,
        services,
        community,
        counts,
        rules: judged,
    } = rules;
    let label = file_label(path);
    let fail = |detail: &str| StartFailure::Other(format!("{label}: {detail}"));
    let calendar = calendar::read(bytes).ok_or_else(|| fail("the saved calendar does not read"))?;
    let local;
    let catalogue = match source.catalogue() {
        Some(catalogue) => catalogue,
        None => {
            local = rt3_kit::catalogue::Catalogue::read(source.root())
                .map_err(|why| fail(&why.to_string()))?;
            &local
        }
    };
    let cargo = catalogue
        .cargoes
        .iter()
        .map(|(_, kind)| kind.clone())
        .collect();
    let world = world::from_save(save, cargo);
    let names = Names::by(Some(towns));
    let places =
        map_places(bytes, names).ok_or_else(|| fail("the saved city markers do not read"))?;
    let site = engine::site::site_of(angles, bytes, &source.extents())
        .ok_or_else(|| fail("the saved building markers do not read"))?;
    let freight = Opening::from_saved_cells(
        path,
        bytes,
        save,
        calendar,
        catalogue,
        seed,
        SavedTowns {
            loads: counts >= Some(engine::session::TOWNS_COUNT_SINCE),
            density: state >= DENSITY_SINCE,
            books: state >= BOOKS_SINCE,
            upgrades: state >= UPGRADES_SINCE,
            first_loads: state >= SHARED_SINCE,
            waiting: of_freight >= engine::carriage::TRAVELLERS_VERSION,
            slots: of_freight >= engine::carriage::SLOTS_VERSION,
        },
    )
    .map_err(|why| fail(&why.to_string()))?;
    let money = rt3_kit::money::read_saved(bytes, save)
        .map(engine::money::Opening::from)
        .ok_or_else(|| fail("the saved player and company accounts do not read"))?;
    // The player founds one as the game begins, as in a new game of the map.
    let founds =
        (money.company.is_none()).then(|| rt3_kit::trade::limits_track(bytes) == Some(true));
    let rivals = rt3_kit::rivals::read_saved(bytes)
        .ok_or_else(|| fail("the saved rival companies do not read"))?;
    // There may be none at all, as on *Eastern China*.
    let rivals = engine::rivals::Rivals::of_version(rivals, of_rivals);
    let rail_catalogue = RailwayCatalogue::read(source, &world.cargo).map_err(|why| fail(&why))?;
    let mut railways = engine::standing::read(bytes, &rail_catalogue)
        .ok_or_else(|| fail("the saved railways do not read"))?;
    railways.choose_by_car(state >= CARS_SINCE);
    if state < HELD_SINCE {
        railways.forget_what_holds_trains();
    }
    if state < EXTRAS_SINCE {
        let all = railways.own.iter_mut().chain(&mut railways.others);
        let trains = all.flat_map(|railway| &mut railway.trains);
        trains.for_each(|train| {
            train.extras.clear();
            train.along = Extras::default();
        });
    }
    let open = open_water(bytes, &world.terrain)
        .ok_or_else(|| fail("the saved shore state does not read"))?;
    let by_table = bridges >= engine::bridge::TABLE_VERSION;
    let steep = bridges >= engine::bridge::STEEP_VERSION;
    let by_rivers = by_table || of_rivals >= engine::rivals::RIVERS_VERSION;
    let rivers = by_rivers.then(|| rivers(bytes, &world.terrain)).flatten();
    let market = load_market(source, bytes, &world.terrain).map_err(|why| fail(&why))?;
    let industry =
        IndustryRules::from_bytes(path, bytes, catalogue).map_err(|why| fail(&why.to_string()))?;
    let prices = load_prices(source).map_err(|why| fail(&why))?;
    let stock = engine::pull::Stock::read_with(catalogue);
    let territories = counts
        .map(|_| map_territories(bytes).ok_or_else(|| fail("the saved territories do not read")))
        .transpose()?;
    let scenario = judged
        .map(|version| {
            let rules = map_rules(bytes, version, None, names)
                .ok_or_else(|| fail("the saved events do not read"))?;
            let before = rt3_kit::events::progress::read(bytes)
                .ok_or_else(|| fail("what the saved events have done does not read"))?;
            let before = engine::session::Before::of(before, catalogue, source.rules())
                .ok_or_else(|| {
                    fail("an effect stands for goods or a locomotive that is not there")
                })?;
            let before = match founds {
                Some(limits) => before.and_found_a_company(limits),
                None => before,
            };
            Ok((rules, before))
        })
        .transpose()?;
    let rules = SessionRules {
        months,
        seed,
        ..SessionRules::default()
    };
    let driven = (state >= ECONOMY_SINCE).then(|| rt3_kit::trade::economy_driven(bytes));
    let driven = driven.flatten().unwrap_or_default();
    let bars = (state >= BARS_SINCE).then(|| rt3_kit::trade::build_bars(bytes));
    // What a save's map says of replacing and retiring is not held in a game that begins from it.
    let bars = rt3_kit::trade::BuildBars {
        replacing: false,
        retiring: false,
        ..bars.flatten().unwrap_or_default()
    };
    let bodies = (state >= OBSTACLES_SINCE).then(|| freight.bodies.clone());
    let bodies = bodies.flatten();
    Session::from_map(world, u32::from(calendar.start.year), rules)
        .and_then(|session| by_angles(session, angles))
        .and_then(|session| session.with_saved_calendar(calendar))
        .and_then(|session| session.with_saved_economy(driven))
        .and_then(|session| session.with_prices(prices))
        .and_then(|session| session.with_bridges(open))
        .and_then(|session| match rivers {
            Some(rivers) if by_table => session.with_water_by_table(rivers),
            Some(rivers) => session.with_rivers(rivers),
            None => Some(session),
        })
        .and_then(|session| match steep {
            true => session.with_steep_ground(),
            false => Some(session),
        })
        .and_then(|session| session.with_freight(freight))
        .and_then(|session| session.with_freight_of(of_freight))
        .and_then(|session| session.with_towns_of(towns))
        .and_then(|session| match community {
            Some(version) => session.with_community(version),
            None => Some(session),
        })
        .and_then(|session| session.with_trains_of(trains))
        .and_then(|session| session.with_pull(stock))
        .and_then(|session| match services {
            Some(_) => session.with_services(),
            None => Some(session),
        })
        .and_then(|session| session.with_industry(industry))
        .and_then(|session| session.with_market(market))
        .and_then(|session| match level {
            Some(level) => session.with_level(level),
            None => Some(session),
        })
        .and_then(|session| match territories {
            Some(territories) => session.with_territories(territories),
            None => Some(session),
        })
        .and_then(|session| session.with_events_of(events))
        .and_then(|session| session.with_money_of(money, of_money))
        .and_then(|session| match counts {
            Some(version) => session.with_counts_of_the_save(version),
            None => Some(session),
        })
        .and_then(|session| session.with_track_site(site))
        .and_then(|session| session.with_places(places))
        .and_then(|session| match state >= SHARED_SINCE {
            true => session
                .with_shared_track()?
                .with_city_bonus(city_offers(bytes, names)?)?
                .with_weather(saved_spell(bytes)),
            false => Some(session),
        })
        .and_then(|session| session.with_railways(railways))
        .and_then(|session| match rivals {
            Some(rivals) => session.with_rivals(rivals),
            None => Some(session),
        })
        .and_then(|session| match scenario {
            Some((rules, before)) => session.with_rules_of_the_save(rules, before),
            None => Some(session),
        })
        .and_then(|session| session.with_build_bars(bars))
        .and_then(|session| match bodies {
            Some(bodies) => session.with_obstacles(bodies),
            None => Some(session),
        })
        .and_then(|session| match state >= WARNED_SINCE {
            true => session.with_the_warning_of_the_save(),
            false => Some(session),
        })
        .ok_or_else(|| fail("could not restore the saved state"))
}

/// Boots the session `inputs` declare from `save`, reading the source map,
/// the cargo table and the consist catalogue from the installation at
/// `root`. `label` names the save in messages.
pub(crate) fn start_session(
    source: &Source,
    label: &str,
    save: &save::SaveGame,
    bytes: &[u8],
    inputs: &BootInputs,
    saved_position_basis: SavedPositionBasis,
) -> Result<Started, StartFailure> {
    let map = source.root().join("maps").join(&save.source_map);
    if !map.is_file() {
        return Err(StartFailure::MapNotInstalled(format!(
            "{label}: source map {} is not in the installation",
            save.source_map
        )));
    }
    if world::load_map_by(source.rules(), &map).is_err() {
        return Err(StartFailure::Other(format!(
            "{label}: source map {} is not a readable version-9701 map",
            save.source_map
        )));
    }
    let has_path = TrackGraph::from_collection(&save.track)
        .and_then(|graph| Path::from_graph(&graph))
        .is_some();
    if !has_path {
        return Err(StartFailure::Other(format!(
            "{label}: the save's track section yields no path"
        )));
    }
    let stops = if inputs.saved_route {
        None
    } else {
        Some(
            declared_stops(&inputs.stations)
                .map_err(|detail| StartFailure::Other(format!("{label}: {detail}")))?,
        )
    };
    let cargo = source
        .cargo()
        .map_err(|error| StartFailure::Other(error.to_string()))?;
    let composition = if inputs.saved_consist {
        load_saved_consist(source, save).map(|(consist, saved)| (consist, Some(saved)))
    } else {
        catalogue_consist(source).map(|consist| (consist, None))
    };
    let (mut consist, mut saved) = composition.map_err(StartFailure::Other)?;
    if saved.is_none() && !save_matches_consist(save, &consist) {
        // The declared consist does not describe this save: run the save's own.
        match load_saved_consist(source, save) {
            Ok((own, composition)) => {
                consist = own;
                saved = Some(composition);
            }
            Err(detail) => {
                return Err(StartFailure::Other(format!(
                    "{label}: the save carries {} car and {} train records; the declared consist is {} cars on one train, and the save's own consist cannot be run: {detail}",
                    save.cars.records.len(),
                    save.trains.records.len(),
                    consist.car_count()
                )));
            }
        }
    }
    let rules = SessionRules {
        ticks_per_month: TICKS_PER_MONTH,
        months: inputs.months,
        seed: inputs.seed,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let site = engine::site::site_of(inputs.angles, bytes, &source.extents()).ok_or_else(|| {
        StartFailure::Other(format!("{label}: the save's building markers do not read"))
    })?;
    let started = match (stops, &saved) {
        (Some(stops), Some(saved)) => Session::from_save_with_resolved_consist(
            save,
            cargo,
            consist,
            saved.tender_type_id.is_some(),
            stops,
            rules,
        ),
        (Some(stops), None) => Session::from_save(save, cargo, consist, stops, rules),
        (None, saved) => {
            let mode = saved.as_ref().map_or(SaveConsistMode::Declared, |saved| {
                SaveConsistMode::Resolved {
                    has_tender: saved.tender_type_id.is_some(),
                }
            });
            Session::from_save_with_saved_route(save, cargo, consist, mode, rules)
        }
    };
    let Some((session, start)) = started else {
        if inputs.saved_route {
            return Err(StartFailure::Other(format!(
                "{label}: cannot start session from saved route (expected attached station endpoints and ordered waypoints within each leg)"
            )));
        }
        let declared = if saved.is_some() {
            "declared stations and saved consist"
        } else {
            "declared stations and consist"
        };
        return Err(StartFailure::Other(format!(
            "{label}: cannot start a session from this save with the {declared}"
        )));
    };
    let session = by_angles(session, inputs.angles);
    let mut session = session
        .and_then(|session| session.with_track_site(site))
        .ok_or_else(|| {
            StartFailure::Other(format!("{label}: a new session refused its track site"))
        })?;
    let placement = if inputs.saved_position {
        let placement = match saved_position_basis {
            SavedPositionBasis::LeadCar => session.start_at_saved_lead_car(save),
            SavedPositionBasis::TrainAnchor => session.start_at_saved_train(save),
        };
        Some(placement.map_err(|detail| StartFailure::Other(format!("{label}: {detail}")))?)
    } else {
        None
    };
    Ok(Started {
        session,
        start,
        saved,
        placement,
    })
}

/// What kind of game a map start is: with costs or a sandbox, judged by the
/// map's own rules with the facts of a version, with bridges, with the map's
/// freight on its trains in place of declared fares, with several trains, with
/// the map's territories, with industry the company can own, with the
/// original's market, with the map's news, choices and effects, with passengers, mail and
/// troops, with bonds, shares and the player's own money, with locomotives that differ in
/// pull, with towers and sheds to serve them, with the railways that stand on the map, with a limit to the track that is laid,
/// with other companies that do business, and with towns that change.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MapGame {
    pub angles: Angles,
    pub costs: bool,
    pub rules: Option<u32>,
    pub bridges: Option<u32>,
    pub freight: Option<u32>,
    /// By the rules of a version.
    pub trains: Option<u32>,
    pub territories: bool,
    pub industry: bool,
    pub market: bool,
    pub events: Option<u32>,
    pub express: bool,
    /// By the rules of a version.
    pub money: Option<u32>,
    pub pull: bool,
    pub services: Option<u32>,
    pub standing: bool,
    pub track_limit: bool,
    /// By the rules of a version.
    pub build_bars: Option<u32>,
    /// Whether the buildings the game draws are in the way.
    pub obstacles: bool,
    /// Whether track may join another company's.
    pub shared_track: bool,
    /// Whether cities offer a bonus to who connects them.
    pub city_bonus: bool,
    /// Whether bad weather slows trains.
    pub weather: bool,
    pub map_upgrades: bool,
    /// Whether the map's cargo is made once, before the game.
    pub first_loads: bool,
    /// By the rules of a version.
    pub rivals: Option<u32>,
    pub computer_players: u8,
    /// By the rules of a version.
    pub towns: Option<u32>,
    /// From what its towns are drawn, else by the engine's own generator.
    pub opening: Option<engine::freight::OpeningDraws>,
    /// By this version of 1.06's own rules, else by those of 1.05.
    pub community: Option<u32>,
    /// On a level of difficulty, else as before there were any.
    pub level: Option<Level>,
    /// In another year than the map proposes.
    pub start_year: Option<u32>,
    pub sandbox: Option<engine::session::Sandbox>,
}

/// Starts a session from a shipped map with no save (milestone 10, claim
/// C4): the world and economy as the map gives them, the calendar at the
/// map's start year, the player's company with the declared starting cash,
/// and no track, station or train. `bytes` are the map's bytes, read from
/// `maps/<name>.gmp` of the installation.
pub(crate) fn start_map_session(
    source: &Source,
    name: &str,
    bytes: &[u8],
    months: u32,
    seed: u64,
    MapGame {
        angles,
        costs,
        rules,
        bridges,
        freight,
        trains,
        territories,
        industry,
        market,
        events,
        express,
        money,
        pull,
        services,
        standing,
        track_limit,
        build_bars,
        obstacles,
        shared_track,
        city_bonus,
        weather,
        map_upgrades,
        first_loads,
        rivals,
        computer_players,
        towns,
        opening,
        community,
        level,
        start_year,
        sandbox,
    }: MapGame,
) -> Result<Session, StartFailure> {
    let file = FsPath::new(name).with_extension("gmp");
    let corrected = rules.is_some_and(|version| version >= CORRECTED_SINCE);
    let title = file.file_stem().unwrap_or_default().to_string_lossy();
    let other = corrected
        .then(|| corrections::corrected(&title, bytes))
        .flatten();
    let bytes = other.as_deref().unwrap_or(bytes);
    let mut world = world::load_map_bytes_by(source.rules(), &file, bytes)
        .map_err(|error| StartFailure::Other(format!("{name}: {}", error.detail())))?;
    world.cargo = (source.cargo()).map_err(|error| StartFailure::Other(error.to_string()))?;
    let map = rt3_kit::map::GmpMap::from_bytes_by(source.rules(), &file, bytes)
        .map_err(|error| StartFailure::Other(format!("{name}: {}", error.detail())))?;
    let names = Names::by(towns);
    let scenario = match rules {
        None => None,
        Some(version) => {
            let title = corrected.then_some(&*title);
            Some(map_rules(bytes, version, title, names).ok_or_else(|| {
                StartFailure::Other(format!("{name}: the map has no rules that read"))
            })?)
        }
    };
    let rules = SessionRules {
        ticks_per_month: TICKS_PER_MONTH,
        months,
        seed,
        company: CompanyRules {
            initial_cash: if costs {
                engine::prices::START_CASH
            } else {
                engine::session::SCENARIO_START_CASH
            },
            ..CompanyRules::default()
        },
        policy: CompetitorPolicy::default(),
    };
    let site = engine::site::site_of(angles, bytes, &source.extents()).ok_or_else(|| {
        StartFailure::Other(format!("{name}: the map's building markers do not read"))
    })?;
    let places = map_places(bytes, names).ok_or_else(|| {
        StartFailure::Other(format!("{name}: the map's city markers do not read"))
    })?;
    let by_table = bridges.is_some_and(|version| version >= engine::bridge::TABLE_VERSION);
    let steep = bridges.is_some_and(|version| version >= engine::bridge::STEEP_VERSION);
    let open = bridges.map(|_| {
        let cells = open_water(bytes, &world.terrain);
        cells.unwrap_or_else(engine::track::OpenWater::everywhere)
    });
    let by_rivers =
        by_table || rivals.is_some_and(|version| version >= engine::rivals::RIVERS_VERSION);
    let rivers = by_rivers.then(|| rivers(bytes, &world.terrain)).flatten();
    let of_freight = freight.unwrap_or(1);
    let freight = freight
        .map(|_| {
            opened_freight(
                source,
                &source.root().join("maps").join(&file),
                seed,
                Wanted {
                    drawn: opening,
                    express,
                    town_loads: rivals
                        .is_some_and(|version| version >= engine::rivals::TOWN_LOADS_VERSION),
                    corrected,
                    early_rails: of_freight >= engine::carriage::TRAVELLERS_VERSION,
                    slots: of_freight >= engine::carriage::SLOTS_VERSION,
                    upgrades: map_upgrades,
                    first_loads,
                    year: start_year,
                },
            )
        })
        .transpose()
        .map_err(|error| StartFailure::Other(format!("{name}: {}", error.detail())))?;
    let bodies = freight.as_ref().filter(|_| obstacles);
    let bodies = bodies.and_then(|opening| opening.bodies.clone());
    let territories = territories
        .then(|| {
            map_territories(bytes).ok_or_else(|| {
                StartFailure::Other(format!("{name}: the map's territories do not read"))
            })
        })
        .transpose()?;
    let industry = industry
        .then(|| {
            let map = source.root().join("maps").join(&file);
            match source.catalogue() {
                None => IndustryRules::read(&map, source.root()),
                Some(catalogue) => IndustryRules::read_with(&map, catalogue),
            }
        })
        .transpose()
        .map_err(|error| StartFailure::Other(format!("{name}: {}", error.detail())))?;
    let market = market
        .then(|| load_market(source, bytes, &world.terrain))
        .transpose()
        .map_err(|error| StartFailure::Other(format!("{name}: {error}")))?;
    let railways = standing
        .then(|| {
            let catalogue = RailwayCatalogue::read(source, &world.cargo)?;
            let mut read = engine::standing::read(bytes, &catalogue);
            // No map of the installation has such a stop.
            if let Some(railways) = &mut read {
                railways.choose_by_car(false);
                // Two trains of *Japan Trembles* are stopped on it.
                railways.forget_what_holds_trains();
            }
            read.ok_or("the railways that stand on it do not read".to_string())
        })
        .transpose()
        .map_err(|error| StartFailure::Other(format!("{name}: {error}")))?;
    let rivals = rivals
        .map(|version| {
            let read = if version >= engine::rivals::SEATING_VERSION {
                rt3_kit::rivals::read_start(bytes, computer_players)
            } else {
                rt3_kit::rivals::read(bytes)
            };
            let mut read = read.ok_or_else(|| {
                StartFailure::Other(format!("{name}: the map's other companies do not read"))
            })?;
            if version >= engine::rivals::DRAWN_VERSION {
                let pool = rt3_kit::rivals::pool(bytes);
                engine::rivals::draw_characters(&mut read.players, pool, seed);
            }
            Ok(engine::rivals::Rivals::of_version(read, version))
        })
        .transpose()?
        .flatten();
    let runs = railways.as_ref().is_some_and(|all| all.own.is_some());
    // In place of the cash every company was given: what this map's player has.
    let money = money
        .map(|version| {
            let start = rt3_kit::money::read(bytes).map(engine::money::Opening::from);
            let start = start.map(|start| engine::money::Opening {
                railway: runs,
                ..start
            });
            let start = start.map(|start| (start, version));
            start.ok_or_else(|| {
                StartFailure::Other(format!("{name}: the map's players and money do not read"))
            })
        })
        .transpose()?;
    let stock = pull
        .then(|| match source.catalogue() {
            None => engine::pull::Stock::read(source.root()),
            Some(catalogue) => Ok(engine::pull::Stock::read_with(catalogue)),
        })
        .transpose()
        .map_err(|error| StartFailure::Other(format!("{name}: {}", error.detail())))?;
    let prices = costs
        .then(|| load_prices(source))
        .transpose()
        .map_err(StartFailure::Other)?;
    let counts = scenario.as_ref().map_or(0, |scenario| scenario.version);
    let sown = counts >= engine::session::RULES_COUNTING_POWER && rt3_kit::trade::seeds_land(bytes);
    let barren = sown.then(|| barren(bytes, &world.terrain));
    let seats = (counts >= engine::session::RULES_COUNTING_POWER)
        .then(|| rt3_kit::seats::read(bytes))
        .flatten()
        .map(|seats| {
            let seat = |one: rt3_kit::seats::Seat| engine::session::Seat {
                company: one.company,
                player: one.player,
                name: one.name,
                access: one.access,
            };
            seats.into_iter().map(seat).collect()
        });
    Session::from_map(world, start_year.unwrap_or(map.start_year()), rules)
        .and_then(|session| by_angles(session, angles))
        .and_then(|session| match sandbox {
            Some(chosen) => session.with_sandbox(chosen),
            None => Some(session),
        })
        .and_then(|session| match prices {
            Some(prices) => session.with_prices(prices),
            None => Some(session),
        })
        .and_then(|session| match open {
            Some(open) => session.with_bridges(open),
            None => Some(session),
        })
        .and_then(|session| match rivers {
            Some(rivers) if by_table => session.with_water_by_table(rivers),
            Some(rivers) => session.with_rivers(rivers),
            None => Some(session),
        })
        .and_then(|session| match steep {
            true => session.with_steep_ground(),
            false => Some(session),
        })
        .and_then(|session| match freight {
            Some(freight) => session
                .with_freight(freight)
                .and_then(|session| session.with_freight_of(of_freight)),
            None => Some(session),
        })
        .and_then(|session| match towns {
            Some(version) => session.with_towns_of(version),
            None => Some(session),
        })
        .and_then(|session| match community {
            Some(version) => session.with_community(version),
            None => Some(session),
        })
        .and_then(|session| match trains {
            Some(version) => session.with_trains_of(version),
            None => Some(session),
        })
        .and_then(|session| match stock {
            Some(stock) => session.with_pull(stock),
            None => Some(session),
        })
        .and_then(|session| match services {
            Some(_) => session.with_services(),
            None => Some(session),
        })
        .and_then(|session| match territories {
            Some(territories) => session.with_territories(territories),
            None => Some(session),
        })
        .and_then(|session| match industry {
            Some(industry) => session.with_industry(industry),
            None => Some(session),
        })
        .and_then(|session| match market {
            Some(market) => session.with_market(market),
            None => Some(session),
        })
        .and_then(|session| match level {
            Some(level) => session.with_level(level),
            None => Some(session),
        })
        .and_then(|session| match events {
            Some(version) => session.with_events_of(version),
            None => Some(session),
        })
        .and_then(|session| match track_limit {
            true => session.with_track_limit(),
            false => Some(session),
        })
        .and_then(|session| match build_bars {
            Some(version) => {
                let mut bars = rt3_kit::trade::build_bars(bytes)?;
                bars.replacing &= version >= 2;
                bars.retiring &= version >= 2;
                session.with_build_bars(bars)
            }
            None => Some(session),
        })
        .and_then(|session| match obstacles {
            true => session.with_obstacles(bodies?),
            false => Some(session),
        })
        .and_then(|session| match shared_track {
            true => session.with_shared_track(),
            false => Some(session),
        })
        .and_then(|session| match city_bonus {
            true => session.with_city_bonus(city_offers(bytes, names)?),
            false => Some(session),
        })
        .and_then(|session| match weather {
            true => session.with_weather(None),
            false => Some(session),
        })
        .and_then(|session| match money {
            Some((money, version)) => session.with_money_of(money, version),
            None => Some(session),
        })
        .and_then(|session| session.with_track_site(site))
        .and_then(|session| {
            let objective = map_objective(bytes, &places);
            let session = session.with_places(places)?;
            let session = match railways {
                Some(railways) => session.with_railways(railways)?,
                None => session,
            };
            let session = match barren {
                Some(barren) => session.with_seeding(barren?)?,
                None => session,
            };
            let session = match seats {
                Some(seats) => session.with_seats(seats)?,
                None => session,
            };
            let session = match rivals {
                Some(rivals) => session.with_rivals(rivals)?,
                None => session,
            };
            match (scenario, objective) {
                (Some(scenario), _) => session.with_rules(scenario),
                (None, Some(objective)) => session.with_objective(objective),
                (None, None) => Some(session),
            }
        })
        .ok_or_else(|| StartFailure::Other(format!("{name}: cannot start a session from this map")))
}

/// A map's freight at the opening of a game. The last one is kept: a new game
/// is made and then opened, and loading a save begins at the same place. In a
/// run that names its profile it is kept under the content's identity too, so
/// that no other content in the same folder is served with it.
fn opened_freight(
    source: &Source,
    map: &FsPath,
    seed: u64,
    wanted: Wanted,
) -> Result<Opening, world::WorldError> {
    type Key = (PathBuf, u64, Wanted, Option<Identity>);
    type Kept = Option<(Key, Opening)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|broken| broken.into_inner());
    let key = (map.to_path_buf(), seed, wanted, source.identity());
    if let Some((_, opening)) = kept.as_ref().filter(|(at, _)| *at == key) {
        return Ok(opening.clone());
    }
    let opening = match source.catalogue() {
        None => Opening::read_wanted(map, source.root(), seed, wanted)?,
        Some(catalogue) => Opening::read_wanted_with(source.rules(), map, catalogue, seed, wanted)?,
    };
    *kept = Some((key, opening.clone()));
    Ok(opening)
}

/// The cells of a map that hold open water: the shore classes 1, 3, 4 and 5 of
/// its own table (`docs/evidence/terrain-cell-state-v1.md`). `None` for a map
/// whose table does not read; all of its water is then open.
fn open_water(
    bytes: &[u8],
    grid: &rt3_kit::terrain::HeightGrid,
) -> Option<engine::track::OpenWater> {
    let state = rt3_kit::cellstate::read(bytes, grid)?;
    // The table has a row and a column more than the heights.
    let cells = (0..grid.rows)
        .flat_map(|row| (0..grid.cols).map(move |col| row * (grid.cols + 1) + col))
        .map(|index| matches!(state.shore_class(index), Some(1 | 3 | 4 | 5)))
        .collect();
    engine::track::OpenWater::new(cells, grid.cols)
}

/// The land of a map that trains sow, and how much track the company that stands there may lay
/// before an event says so.
fn barren(bytes: &[u8], grid: &rt3_kit::terrain::HeightGrid) -> Option<engine::session::Barren> {
    let state = rt3_kit::cellstate::read(bytes, grid)?;
    let cells = (0..grid.rows)
        .flat_map(|row| (0..grid.cols).map(move |col| row * (grid.cols + 1) + col))
        .map(|index| !matches!(state.shore_class(index), Some(1 | 3 | 4 | 5)))
        .collect();
    let company = rt3_kit::money::read(bytes).and_then(|start| start.company);
    // One without a limit has a number under nothing in its record.
    let left = company.and_then(|(finance, _)| finance.track_left);
    Some(engine::session::Barren {
        cells,
        cols: grid.cols,
        track_left: left.map_or(-1, |left| i32::try_from(left).unwrap_or(i32::MAX)),
    })
}

/// The cells of a map that its own table calls water, for rivals that go by it. `None` for a
/// map whose table does not read: its rivers then are what the heights show.
fn rivers(bytes: &[u8], grid: &rt3_kit::terrain::HeightGrid) -> Option<engine::track::Rivers> {
    let state = rt3_kit::cellstate::read(bytes, grid)?;
    let cells = (0..grid.rows)
        .flat_map(|row| (0..grid.cols).map(move |col| row * (grid.cols + 1) + col))
        .map(|index| Some([state.shore_class(index)? != 0, state.is_flagged(index)?]))
        .collect::<Option<_>>()?;
    engine::track::Rivers::new(cells, grid.cols)
}

/// The prices of a game with costs: the small station's and every
/// locomotive's as the installation has them, the other rates declared
/// (`docs/evidence/costs-v1.md`).
fn load_prices(source: &Source) -> Result<engine::prices::Prices, String> {
    use rt3_kit::typed::{BuildingBehavior, Locomotive};
    if let Some(catalogue) = source.catalogue() {
        let mut stations = catalogue.industries.iter();
        let station = stations.find(|(file, _)| file.eq_ignore_ascii_case("Small Station.bca"));
        let (_, station) = station.ok_or("Small Station.bca: not in the installation")?;
        let priced = |(file, engine): &(String, Locomotive)| engine::prices::LocomotivePrice {
            name: file[..file.len() - 4].to_string(),
            price: f64::from(engine.price()),
            upkeep: f64::from(engine.yearly_upkeep()),
        };
        let mut locomotives: Vec<_> = catalogue.locomotives.iter().map(priced).collect();
        locomotives.sort_by(|a, b| a.name.cmp(&b.name));
        return Ok(engine::prices::Prices::new(
            f64::from(station.cost),
            locomotives,
        ));
    }
    let root = source.root();
    let path = root.join("Data/BuildingTypes/Small Station.bca");
    let bytes = std::fs::read(&path).map_err(|error| format!("Small Station.bca: {error}"))?;
    let station = BuildingBehavior::parse(&path, &bytes)
        .map_err(|error| format!("Small Station.bca: {}", error.detail()))?;
    let dir = root.join("Data/EngineTypes");
    let mut locomotives = Vec::new();
    let entries = std::fs::read_dir(&dir).map_err(|error| format!("Data/EngineTypes: {error}"))?;
    for entry in entries {
        let path = entry
            .map_err(|error| format!("Data/EngineTypes: {error}"))?
            .path();
        let shown = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if !shown.to_ascii_lowercase().ends_with(".lco") {
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|error| format!("{shown}: {error}"))?;
        let engine = Locomotive::parse(&path, &bytes)
            .map_err(|error| format!("{shown}: {}", error.detail()))?;
        locomotives.push(engine::prices::LocomotivePrice {
            name: shown[..shown.len() - 4].to_string(),
            price: f64::from(engine.price()),
            upkeep: f64::from(engine.yearly_upkeep()),
        });
    }
    // The directory's own order is the machine's.
    locomotives.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(engine::prices::Prices::new(
        f64::from(station.cost),
        locomotives,
    ))
}

/// The types the original reads after all others, whatever their names
/// (`0x0041d7c0`). It changes only which of two equals comes first.
const READ_LAST: [&str; 8] = [
    "u1l",
    "gp35l",
    "class_460",
    "class_p8l",
    "class_a1l",
    "class_qjl",
    "242_a1_l",
    "zephyrl",
];

/// The locomotives of the installation as a map sells them, and the map's trees
/// (`docs/evidence/locomotives-on-sale-v1.md`).
fn load_market(
    source: &Source,
    bytes: &[u8],
    grid: &rt3_kit::terrain::HeightGrid,
) -> Result<engine::market::Market, String> {
    let allowed = rt3_kit::locomotives::read(bytes);
    let allowed = allowed.ok_or("the map's list of locomotives does not read")?;
    let trees = rt3_kit::trees::read(bytes, grid).ok_or("the map's trees do not read")?;
    let (engines, cars) = (source.locomotives(), source.cars());
    let failed = engines.failures.iter().chain(&cars.failures).next();
    if let Some(failure) = failed {
        return Err(format!("Data/EngineTypes: {}", failure.detail()));
    }
    let mut models = Vec::new();
    for (file, engine) in &engines.records {
        let name = &file[..file.len() - 4];
        // A descriptor without a body is no type that can be bought.
        let body = cars.records.iter().find(|(_, car)| {
            car.flag == LOCOMOTIVE_KIND && car.lco_name.eq_ignore_ascii_case(name)
        });
        let (Some((_, car)), Some(power)) = (body, engine.power()) else {
            continue;
        };
        let regions = engine.regions();
        models.push(engine::market::Model {
            name: name.to_string(),
            title: car.display_name.clone(),
            id: engine.name.clone(),
            years: car.years(),
            power,
            top_speed: f64::from(engine.top_speed()),
            price: f64::from(engine.price()),
            upkeep: f64::from(engine.yearly_upkeep()),
            allowed: allowed.allows(&car.display_name, regions),
            in_region: allowed.every == [false; 3] || allowed.of_a_region(regions),
        });
    }
    models.sort_by_key(|model| {
        let name = model.name.to_ascii_lowercase();
        (READ_LAST.contains(&name.as_str()), name)
    });
    Ok(engine::market::Market {
        models,
        any_time: allowed.any_time,
        trees,
    })
}

/// The locomotives by the id a map's trains name them by, and the cargoes by number.
struct RailwayCatalogue {
    /// Vehicle id, catalogue name and price.
    locomotives: Vec<(String, String, f64)>,
    cargoes: Vec<String>,
}

impl RailwayCatalogue {
    fn read(source: &Source, cargo: &[rt3_kit::typed::CargoType]) -> Result<Self, String> {
        let (engines, cars) = (source.locomotives(), source.cars());
        let failed = engines.failures.iter().chain(&cars.failures).next();
        if let Some(failure) = failed {
            return Err(format!("Data/EngineTypes: {}", failure.detail()));
        }
        let mut locomotives = Vec::new();
        for (_, car) in &cars.records {
            let engine = engines.records.iter().find(|(file, _)| {
                car.flag == LOCOMOTIVE_KIND
                    && file[..file.len() - 4].eq_ignore_ascii_case(&car.lco_name)
            });
            if let Some((file, engine)) = engine {
                let name = file[..file.len() - 4].to_string();
                locomotives.push((car.id_name.clone(), name, f64::from(engine.price())));
            }
        }
        // The original numbers them in the order of their names.
        let mut cargoes: Vec<String> = cargo.iter().map(|one| one.name.clone()).collect();
        cargoes.sort_by_key(|name| name.to_ascii_lowercase());
        Ok(RailwayCatalogue {
            locomotives,
            cargoes,
        })
    }
}

impl engine::standing::Catalogue for RailwayCatalogue {
    fn locomotive(&self, id: &str) -> Option<(String, f64)> {
        let mut known = self.locomotives.iter();
        let found = known.find(|(own, ..)| own.eq_ignore_ascii_case(id));
        found.map(|(_, name, price)| (name.clone(), *price))
    }

    fn cargo(&self, number: i32) -> Option<String> {
        let index = usize::try_from(number).ok()?.checked_sub(1)?;
        self.cargoes.get(index).cloned()
    }
}

/// The cities a station of a map may serve: every record of the city
/// collection with its marker's position, except the 24 region markers
/// (the first 24 records, all at column 4 of the map in every shipped
/// version-9701 map; `docs/evidence/m10-scenario-start-v1.md`).
fn map_places(bytes: &[u8], names: Names) -> Option<Vec<engine::session::Place>> {
    let places = placed_cities(bytes, names)?.into_iter();
    Some(places.map(|(place, _)| place).collect())
}

/// The bad weather a save is in, or that comes next.
fn saved_spell(bytes: &[u8]) -> Option<engine::weather::Spell> {
    let ([begins, full, fades, ends], strength) = rt3_kit::calendar::spell(bytes)?;
    Some(engine::weather::Spell {
        begins,
        full,
        fades,
        ends,
        strength,
    })
}

/// What cities offer to who connects them as a map or a save begins, and which have paid.
fn city_offers(bytes: &[u8], names: Names) -> Option<engine::session::CityOffers> {
    let mut offers = engine::session::CityOffers::default();
    for (city, (_, record)) in placed_cities(bytes, names)?.iter().enumerate() {
        let (sum, paid) = record.connection_bonus()?;
        if sum > 0 {
            offers.open.push((city, i64::from(sum)));
        }
        if paid {
            offers.paid.push(city);
        }
    }
    Some(offers)
}

/// How the names of a map's towns are read.
#[derive(Debug, Clone, Copy)]
enum Names {
    AsTheyAre,
    /// As in games from before #780, whose state has the name without the letter.
    WithoutLetters,
}

impl Names {
    /// By the rules for towns of a game.
    fn by(towns: Option<u32>) -> Names {
        match towns {
            Some(version) if version >= TOWNS_NAMED_VERSION => Names::AsTheyAre,
            _ => Names::WithoutLetters,
        }
    }

    fn of(self, record: &rt3_kit::cities::CityRecord) -> Option<String> {
        match self {
            Names::AsTheyAre => record.label(),
            Names::WithoutLetters => record.label_without_letters(),
        }
    }
}

/// The rules for towns that a new game of a map, or of a save, goes by.
pub(crate) fn towns_version(bytes: &[u8]) -> u32 {
    let cities = rt3_kit::cities::read(bytes).map_or(Vec::new(), |cities| cities.records);
    let beyond = |name: String| !name.is_ascii();
    match cities.iter().filter_map(|one| one.label()).any(beyond) {
        true => TOWNS_NAMED_VERSION,
        false => engine::freight::TOWNS_VERSION,
    }
}

/// The cities that stand on the map, with their records.
fn placed_cities(
    bytes: &[u8],
    names: Names,
) -> Option<Vec<(engine::session::Place, rt3_kit::cities::CityRecord)>> {
    let collection = rt3_kit::cities::read(bytes)?;
    let markers = rt3_kit::cities::read_markers(bytes, &collection)?;
    Some(
        collection
            .records
            .iter()
            .zip(&markers)
            .filter(|(_, marker)| marker.position[0] / 92.0 != 4.0)
            .filter_map(|(record, marker)| {
                let name = names.of(record)?;
                let place = engine::session::Place {
                    name,
                    at: [f64::from(marker.position[0]), f64::from(marker.position[2])],
                };
                (!place.name.is_empty()).then(|| (place, record.clone()))
            })
            .collect(),
    )
}

/// Whether a new game of a map is judged by the map's own rules: they read and
/// give a medal.
pub(crate) fn has_own_rules(bytes: &[u8]) -> bool {
    map_rules(
        bytes,
        engine::session::RULES_VERSION,
        None,
        Names::AsTheyAre,
    )
    .is_some_and(|scenario| {
        scenario
            .rules
            .verdicts()
            .iter()
            .any(|verdict| matches!(verdict, engine::rules::Verdict::Won(_)))
    })
}

/// Whether a map is milestone 10's scenario, *Go West!*, known by the objective
/// its older games are judged by. It has its own rules since the owner's decision
/// of 2026-12-23, and keeps its fares and its one train.
pub(crate) fn is_first_scenario(bytes: &[u8]) -> bool {
    let places = map_places(bytes, Names::AsTheyAre).unwrap_or_default();
    map_objective(bytes, &places).is_some()
}

/// The version of the facts that a new game of a map is judged by.
pub(crate) fn rules_version(bytes: &[u8]) -> u32 {
    let rules = map_rules(
        bytes,
        engine::session::RULES_VERSION,
        None,
        Names::AsTheyAre,
    );
    rules.map_or(engine::session::RULES_VERSION, |scenario| {
        engine::session::rules_for(&scenario.rules)
    })
}

/// A map's own rules, with its city names by slot and the territories that
/// hold land (`docs/evidence/scenario-rules-v1.md`). Those of a map of this name are
/// corrected as the original corrects them for a new game.
fn map_rules(
    bytes: &[u8],
    version: u32,
    corrected: Option<&str>,
    names: Names,
) -> Option<engine::session::ScenarioRules> {
    let mut scenario = rt3_kit::events::read_scenario(bytes)?;
    if let Some(name) = corrected {
        corrections::correct_events(name, bytes, &mut scenario);
    }
    let rules = engine::rules::Rules::new(scenario);
    let cities = rt3_kit::cities::read(bytes)?
        .records
        .iter()
        .filter_map(|record| {
            let name = names.of(record)?;
            (!name.is_empty()).then_some((record.slot as i32, name))
        })
        .collect();
    let territories = rt3_kit::territories::read(bytes)?
        .iter()
        .filter(|territory| territory.land_cells() > 0)
        .map(|territory| territory.id())
        .collect();
    Some(engine::session::ScenarioRules {
        version,
        rules,
        cities,
        territories,
    })
}

/// A map's territories with the cells they hold
/// (`docs/evidence/territory-rules-v1.md`). A price is rounded as the original
/// quotes it, with no effect of an event on it.
fn map_territories(bytes: &[u8]) -> Option<engine::territory::Territories> {
    let map = rt3_kit::territories::read_map(bytes)?;
    let records = rt3_kit::territories::read(bytes)?
        .iter()
        .map(|record| engine::territory::Territory {
            id: record.id(),
            name: String::from_utf8_lossy(record.name_bytes()).into_owned(),
            restricted: record.restricted(),
            price: record.quoted_access_price(1.0),
            drawn_as: record.border_territory(),
        })
        .collect();
    let cells = (0..map.rows).flat_map(|row| (0..map.cols).map(move |col| (col, row)));
    let cells = cells.filter_map(|(col, row)| Some(map.cell(col, row)? >> 3));
    engine::territory::Territories::new(records, cells.collect(), map.cols)
}

/// The years of a medal apart: gold to silver to bronze (declared, from the
/// scenario guide and the 5 years of the map's own "no gold" event).
const MEDAL_SPACING_YEARS: u32 = 5;

/// The objective a map's own event collection carries
/// (`docs/evidence/m10-objective-v1.md`): the four medal and lose events
/// (`SP - Gold`, `SP - Silver`, `SP - Bronze`, `SP - Lose`), and an event
/// named for the two cities to connect (`Boston/Buffalo`, both names of the
/// map's places). The bronze year is the one the briefing event gives
/// ("until 1866 for Bronze"); silver and gold come five years apart before
/// it. `None` for a map that does not have all of it.
fn map_objective(
    bytes: &[u8],
    places: &[engine::session::Place],
) -> Option<engine::session::Objective> {
    let events = rt3_kit::events::read(bytes)?;
    let name = |record: &rt3_kit::events::EventRecord| {
        let field = rt3_kit::events::name_bytes(record)?;
        let used = field.split(|byte| *byte == 0).next()?;
        Some(String::from_utf8_lossy(used).into_owned())
    };
    let names: Vec<String> = events.records.iter().filter_map(name).collect();
    for needed in ["SP - Gold", "SP - Silver", "SP - Bronze", "SP - Lose"] {
        if !names.iter().any(|name| name == needed) {
            return None;
        }
    }
    let cities = names.iter().find_map(|name| {
        let (a, b) = name.split_once('/')?;
        let known = |city: &str| places.iter().any(|place| place.name == city);
        (known(a) && known(b)).then(|| [a.to_string(), b.to_string()])
    })?;
    let bronze = events
        .records
        .iter()
        .find_map(|record| bronze_year(&record.data))?;
    let silver = bronze.checked_sub(MEDAL_SPACING_YEARS)?;
    Some(engine::session::Objective {
        cities,
        gold: silver.checked_sub(MEDAL_SPACING_YEARS)?,
        silver,
        bronze,
    })
}

/// The year in the text "until YYYY for Bronze" of an event record, in any
/// letter case.
fn bronze_year(data: &[u8]) -> Option<u32> {
    let lower: Vec<u8> = data.iter().map(u8::to_ascii_lowercase).collect();
    let needle = b"until ";
    let tail = b" for bronze";
    (0..lower.len().saturating_sub(needle.len() + 4 + tail.len())).find_map(|at| {
        let rest = &lower[at..];
        if !rest.starts_with(needle) || !rest[needle.len() + 4..].starts_with(tail) {
            return None;
        }
        let digits = &rest[needle.len()..needle.len() + 4];
        std::str::from_utf8(digits).ok()?.parse().ok()
    })
}

const ORDINARY_CAR_KIND: u32 = 1;
const LOCOMOTIVE_KIND: u32 = 2;
const TENDER_KIND: u32 = 3;

struct SavedComposition {
    vehicle_type_ids: Vec<String>,
    tender_type_id: Option<String>,
}

fn load_saved_consist(
    source: &Source,
    save: &save::SaveGame,
) -> Result<(Consist, SavedComposition), String> {
    let chains =
        rail::train_consists(&save.trains, &save.cars).ok_or("invalid saved train consist")?;
    let [chain] = chains.as_slice() else {
        return Err("saved consist boot requires exactly one train".to_string());
    };
    if chain.len() != save.cars.records.len() {
        return Err("saved consist boot requires every vehicle to belong to the train".to_string());
    }

    let catalogue = load_consist_catalogue(source)?;
    let types = chain
        .iter()
        .map(|vehicle| {
            let matches =
                catalogue.cars.records.iter().filter(|(_, car)| {
                    car.id_name.as_bytes().eq_ignore_ascii_case(vehicle.type_id)
                });
            unique(matches).map(|(_, car)| car).ok_or_else(|| {
                format!(
                    "unknown or ambiguous saved vehicle type {:?}",
                    String::from_utf8_lossy(vehicle.type_id)
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Some((lead, trailing)) = types
        .split_first()
        .filter(|(lead, _)| lead.flag == LOCOMOTIVE_KIND)
    else {
        return Err("saved consist must start with a locomotive".to_string());
    };
    let locomotive_matches = catalogue.locomotives.records.iter().filter(|(file, _)| {
        FsPath::new(file)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| stem.eq_ignore_ascii_case(&lead.lco_name))
    });
    let (_, locomotive) = unique(locomotive_matches).ok_or_else(|| {
        format!(
            "unknown or ambiguous locomotive descriptor {:?}",
            lead.lco_name
        )
    })?;
    let vehicle_type_ids: Vec<_> = chain
        .iter()
        .map(|vehicle| String::from_utf8_lossy(vehicle.type_id).into_owned())
        .collect();
    let (cars, tender_type_id) = match trailing {
        [first, rest @ ..] if first.flag == TENDER_KIND => {
            (rest, Some(vehicle_type_ids[1].clone()))
        }
        _ => (trailing, None),
    };
    if let Some(unsupported) = cars.iter().find(|car| car.flag != ORDINARY_CAR_KIND) {
        return Err(format!(
            "unsupported saved trailing vehicle type {:?}",
            unsupported.id_name
        ));
    }
    let consist = Consist {
        locomotive: locomotive.name.clone(),
        cars: cars.iter().map(|car| car.display_name.clone()).collect(),
    };
    Ok((
        consist,
        SavedComposition {
            vehicle_type_ids,
            tender_type_id,
        },
    ))
}

fn unique<T>(mut matches: impl Iterator<Item = T>) -> Option<T> {
    let found = matches.next()?;
    matches.next().is_none().then_some(found)
}

struct EndState {
    tick: u64,
    month: u32,
    digest: String,
    finished: bool,
}

fn declared_stops(stations: &[(usize, String)]) -> Result<[(usize, &str); 2], String> {
    let mut stops: [(usize, &str); 2] = [(0, "station 0"), (1, "station 1")];
    for (slot, label) in stations {
        let index = match slot {
            0 => 0,
            1 => 1,
            other => {
                return Err(format!(
                    "station slot {other} is out of the declared 0 and 1 slots"
                ))
            }
        };
        stops[index].1 = label.as_str();
    }
    if stops[0].0 == stops[1].0 {
        return Err("the two stops must use different station slots".to_string());
    }
    Ok(stops)
}

fn report_json(
    save: &save::SaveGame,
    start: &SaveStart,
    start_digest: &str,
    monthly: &[(u32, u64, String)],
    end: &EndState,
    calendar: Option<Calendar>,
) -> Value {
    let mut report = json!({
        "command": "sim boot",
        "save": {
            "source_map": save.source_map,
            "sha256": save.sha256_hex(),
            "bytes": save.file_bytes,
        },
        "used": {
            "terrain_rows": start.terrain_rows,
            "terrain_cols": start.terrain_cols,
            "cities": start.cities,
            "buildings": start.buildings,
            "companies": start.companies,
            "players": start.players,
            "stations": start.stations,
            "cars": start.cars,
            "trains": start.trains,
            "track_pieces": start.track_pieces,
            "track_edges": start.track_edges,
        },
        "declared": {
            "station_slots": start.declared.station_slots,
            "station_labels": start.declared.station_labels,
            "locomotive": start.declared.locomotive,
            "cars": start.declared.cars,
            "seed": start.declared.seed,
            "ticks_per_month": start.declared.ticks_per_month,
            "months": start.declared.months,
            "initial_cash": start.declared.initial_cash,
            "competitor": {
                "start_tick": start.declared.competitor_start,
                "interval_ticks": start.declared.competitor_interval,
            },
        },
        "missing": missing_fields(calendar.is_some()),
        "start": {
            "tick": 0,
            "month": 0,
            "state_sha256": start_digest,
        },
        "monthly": monthly.iter().map(|(month, tick, digest)| json!({
            "month": month,
            "tick": tick,
            "state_sha256": digest,
        })).collect::<Vec<_>>(),
        "end": {
            "tick": end.tick,
            "month": end.month,
            "state_sha256": end.digest,
            "finished": end.finished,
        },
        "months": start.declared.months,
    });
    if let Some(calendar) = calendar {
        add_calendar(&mut report, calendar, monthly, end.month);
    }
    report
}

fn add_saved_position(report: &mut Value, placement: &SavedPlacement) {
    let basis = match placement.basis {
        SavedPositionBasis::LeadCar => "lead_car",
        SavedPositionBasis::TrainAnchor => "train_anchor",
    };
    report["start_position"] = json!({
        "source": "save",
        "basis": basis,
        "x": placement.position[0],
        "z": placement.position[1],
        "path_point": placement.point,
        "piece": placement.piece,
        "distance": placement.distance,
        "gap_cells": placement.gap_cells,
    });
}

fn add_saved_route(report: &mut Value, start: &SaveStart, session: &Session) {
    let Some(route) = &start.saved_route else {
        return;
    };
    let stops = session
        .schedule()
        .map_or(&[][..], |schedule| &schedule.stops);
    report["route"] = json!({
        "station_slots": stops.iter().map(|stop| stop.station.slot).collect::<Vec<_>>(),
        "station_labels": stops.iter().map(|stop| &stop.station.label).collect::<Vec<_>>(),
        "track_slots": route.track_slots,
        "saved_current_destination": route.current_destination,
        "path_length": session.path().map(|path| path.length()),
        "path_pieces": session.path().map(|path| path.pieces.len()),
    });
    if !route.track_waypoints.is_empty() {
        report["route"]["track_waypoints"] = json!(route.track_waypoints.iter().map(|point| {
            json!({"destination_index": point.destination_index, "track_slot": point.track_slot})
        }).collect::<Vec<_>>());
    }
    if let Some(declared) = report["declared"].as_object_mut() {
        declared.remove("station_slots");
        declared.remove("station_labels");
    }
    if let Some(gap) = report["missing"].as_array_mut().and_then(|gaps| {
        gaps.iter_mut()
            .find(|gap| gap["field"] == "station_identity")
    }) {
        gap["cause"] = json!("saved names and track attachments place stops at declared piece origins. Native station positions remain open");
    }
}

fn add_saved_consist(report: &mut Value, start: &SaveStart, saved: &SavedComposition) {
    report["consist"] = json!({
        "source": "save",
        "locomotive": start.declared.locomotive,
        "cars": start.declared.cars,
        "vehicle_type_ids": saved.vehicle_type_ids,
        "tender_type_id": saved.tender_type_id,
    });
    if let Some(declared) = report["declared"].as_object_mut() {
        declared.remove("locomotive");
        declared.remove("cars");
    }
    if let Some(missing) = report["missing"].as_array_mut() {
        missing.retain(|gap| gap["field"] != "consist_types");
    }
}

fn add_calendar(
    report: &mut Value,
    calendar: Calendar,
    monthly: &[(u32, u64, String)],
    end_month: u32,
) {
    report["calendar"] = json!({
        "scenario_start": calendar.start.to_string(),
        "saved_current": calendar.current.to_string(),
        "stored_minutes": calendar.minutes,
    });
    report["start"]["date"] = json!(projected_date(calendar, 0));
    for (index, (month, _, _)) in monthly.iter().enumerate() {
        report["monthly"][index]["date"] = json!(projected_date(calendar, *month));
    }
    report["end"]["date"] = json!(projected_date(calendar, end_month));
}

fn projected_date(calendar: Calendar, month: u32) -> String {
    calendar
        .current
        .checked_add_months(month)
        .expect("the calendar horizon was validated")
        .to_string()
}

/// Every save field the engine cannot read yet, with its cause.
///
/// The list is fixed: it names the original state the simulation cannot restore.
fn missing_fields(has_calendar: bool) -> Value {
    let calendar_cause = if has_calendar {
        "the saved date anchors the report; the simulation still starts at elapsed month 0"
    } else {
        "the save's date fields are not decoded; the run starts at month 0"
    };
    json!([
        {
            "field": "calendar_date",
            "cause": calendar_cause,
            "issue": Value::Null,
        },
        {
            "field": "company_finance",
            "cause": "company records expose only names and founding years; cash, revenue and costs start from the declared rules",
            "issue": Value::Null,
        },
        {
            "field": "company_binding",
            "cause": "the save's companies are not bound to the player or competitor; both start from the declared rules",
            "issue": Value::Null,
        },
        {
            "field": "cargo_state",
            "cause": "the save's cargo stocks and prices are not decoded; the economy starts from the declared initial stock and seed",
            "issue": Value::Null,
        },
        {
            "field": "consist_types",
            "cause": "car and train record fields are not decoded; the consist is declared and matched to the save's record counts",
            "issue": 62,
        },
        {
            "field": "station_identity",
            "cause": "station record names, positions and the station-to-path link are not decoded; the slots, labels and stop distances are declared",
            "issue": 62,
        },
        {
            "field": "rail_fields",
            "cause": "piece orientation and endpoint fields remain open; the path comes from the declared track-graph rule",
            "issue": 62,
        },
        {
            "field": "player_state",
            "cause": "player records expose only names; the run's player is the declared player company",
            "issue": Value::Null,
        },
        {
            "field": "ai_state",
            "cause": "the save's AI state is not decoded; the competitor runs the declared v0 policy",
            "issue": Value::Null,
        },
        {
            "field": "campaign_state",
            "cause": "the save's campaign objectives and progress are not decoded",
            "issue": Value::Null,
        },
    ])
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
