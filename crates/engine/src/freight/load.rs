//! Reads the freight model's start from a map of the installation: the ground,
//! the cargoes, the recipes, what stands on the map and what a new game adds.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use rt3_kit::calendar::Calendar;
use rt3_kit::catalogue::{self, Catalogue, Family, MOST_CARGOES};
use rt3_kit::map::GmpMap;
use rt3_kit::profile::Rules;
use rt3_kit::quarters::{self, Quarters, QUARTERS};
use rt3_kit::rail::{self, TrackStructure};
use rt3_kit::recipes::{BuildingClass, Industry, Rule};
use rt3_kit::terrain::HeightGrid;
use rt3_kit::trade::{ScenarioTrade, TRADE_SLOTS};
use rt3_kit::typed::{BuildingType, CargoType, TypedError};
use rt3_kit::{buildings, cellstate, cities, corrections, terrain, tiles, trade};

use super::draws::OpeningDraws;
use super::opening::{self, Body, Plot, Standing, Stood};
use super::settle::{Class, Model, Settlement, Town, Trait};
use super::{
    settle, sizes, BuildingKind, Cargo, Draw, Freight, FreightError, FreightMap, Ground, Land,
    Placed, Plan, Recipe, Special, CELL_UNITS, WARM_UP_YEARS,
};
use crate::standing::Service;
use crate::world::WorldError;

/// Where a file has the scenario's frame, and in it the growth of the density for each
/// decade and the special condition *Use Slow Date* (`docs/evidence/town-change-v1.md`).
const SCENARIO: usize = 974;
const GROWTH_AT: usize = 0xbe6;
const SLOW_DATE_AT: usize = 0x4aeb;
/// The scenario disables money.
const MONEYLESS_AT: usize = 0x4aef;

/// A named place, in terrain cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub name: String,
    pub x: f64,
    pub z: f64,
}

/// What of the railways on a map those who travel look at, of all companies.
#[derive(Debug, Clone, Default)]
pub(crate) struct Rails {
    /// The pieces of track.
    pieces: usize,
    /// The stations, in terrain cells, and their sizes.
    stations: Vec<([f64; 2], usize)>,
    /// The towers and sheds.
    posts: Vec<[f64; 2]>,
    /// The stations where the map lets no train take anything on.
    pub(crate) unload_only: Vec<[f64; 2]>,
}

/// The terrain cells in which track goes over a bridge, through a tunnel or over other track,
/// or up to that: while a map opens the ramps count too.
fn raised_track(bytes: &[u8]) -> BTreeSet<(i32, i32)> {
    let track = rail::track(bytes).map_or_else(Vec::new, |track| track.records);
    let cell = |piece| {
        let ground = rail::track_state(piece)?.structure == TrackStructure::Ground;
        let print = rail::track_footprint(piece).filter(|_| !ground)?;
        let [x, z] = print.anchor.map(|at| (f64::from(at) / CELL_UNITS) as i32);
        Some((x, z))
    };
    track.iter().filter_map(cell).collect()
}

impl Rails {
    fn read(bytes: &[u8]) -> Rails {
        let Some(map) = rt3_kit::standing::read(bytes) else {
            return Rails::default();
        };
        let mut rails = Rails {
            pieces: map.pieces.len(),
            ..Rails::default()
        };
        for one in &map.stations {
            let at = one.at.map(|at| at / CELL_UNITS);
            if one.unloads_only {
                rails.unload_only.push(at);
            }
            match crate::standing::service(&one.kind) {
                Service::Station(size) => rails.stations.push((at, size)),
                Service::Tower | Service::Shed => rails.posts.push(at),
            }
        }
        rails
    }

    /// Runs the years before a game with them there. The session puts its own stations up
    /// after that.
    fn warm_up(&self, freight: &mut Freight) {
        freight.count_track(self.pieces);
        // No station of a session has a number as high.
        let ids: Vec<usize> = (0..self.stations.len()).map(|n| usize::MAX - n).collect();
        for (id, (at, size)) in ids.iter().zip(&self.stations) {
            // One off the grid serves nobody.
            let _ = freight.open_stop_of(*id, *at, *size);
        }
        freight.let_serve(&self.posts);
        freight.warm_up();
        freight.let_serve(&[]);
        for id in ids {
            freight.close_stop(id);
        }
    }
}

/// A map read for the freight model.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// With the buildings that stand on the map, before a new game adds its
    /// own.
    pub map: FreightMap,
    pub land: Land,
    pub settlement: Settlement,
    /// What the buildings of a new game are drawn on.
    pub(super) plot: Plot,
    /// How the map gets denser by the decade, and whether its towns stand still
    /// ([`Plan`]).
    pub growth: [f32; 5],
    pub slow: bool,
    /// Whether it has no money.
    pub moneyless: bool,
    pub towns: Vec<Site>,
    /// What each kind of building is to passengers, mail and troops.
    pub draws: Vec<Draw>,
    /// The railways on it, as those who travel see them.
    pub(crate) rails: Rails,
    /// Which of its buildings stand upgraded, by their places in `map`.
    pub(crate) upgraded: Vec<usize>,
    /// How often each does its work before a game whose cargo is made once, likewise.
    pub(crate) first_loads: Vec<(usize, u8)>,
    /// What the map or the installation holds that the model could not use.
    pub missing: Vec<String>,
}

impl Loaded {
    /// The same map for a game that begins in another year than it proposes.
    pub fn begun_in(mut self, year: u32) -> Loaded {
        self.map.start_year = year as i32;
        self.settlement.year = self.map.start_year - WARM_UP_YEARS as i32;
        self
    }

    /// A new game at the end of its warm-up: the towns built up, three years
    /// run.
    pub fn open(&self, seed: u64) -> Result<Freight, FreightError> {
        self.open_for_builders(seed, None, false, false, [false; 4])
    }

    /// [`Loaded::open`] with passengers, mail and troops.
    pub fn open_with_express(&self, seed: u64) -> Result<Freight, FreightError> {
        self.open_for_builders(seed, None, true, false, [false; 4])
    }

    pub(crate) fn open_for_builders(
        &self,
        seed: u64,
        drawn: Option<OpeningDraws>,
        express: bool,
        record_town_loads: bool,
        [early_rails, slots, upgrades, once]: [bool; 4],
    ) -> Result<Freight, FreightError> {
        let mut freight = Freight::new(self.settled(seed, drawn), seed, WARM_UP_YEARS)?;
        if express {
            freight.let_travel(self.draws.clone(), seed);
        }
        freight.town_loads = record_town_loads.then(BTreeMap::new);
        freight.plan_towns(self.plan(seed, drawn));
        if slots {
            freight.let_reuse_slots(None);
        }
        if upgrades {
            // They stand so in the years before the game too.
            for building in &self.upgraded {
                freight.upgrade(*building);
            }
        }
        if once {
            freight.make_once(&self.first_loads);
            freight.was_made_once(&self.rails.unload_only);
        }
        if early_rails {
            self.rails.warm_up(&mut freight);
        } else {
            freight.warm_up();
        }
        Ok(freight)
    }

    /// The buildings and freight cells that already stand in an original save. Its towns go
    /// on by `density`, or by the map's own.
    pub(crate) fn open_saved(
        &self,
        saved: &tiles::TileSections,
        calendar: Calendar,
        seed: u64,
        density: Option<f32>,
    ) -> Result<Freight, FreightError> {
        let mut map = self.map.clone();
        map.start_year = i32::from(calendar.current.year);
        let mut freight = Freight::new(map, seed, 0)?;
        let within_year = (u64::from(calendar.current.month) - 1) * 28 * 1440
            + (u64::from(calendar.current.day) - 1) * 1440
            + u64::from(calendar.current.hour) * 60
            + u64::from(calendar.current.minute);
        // The existing cells are already at this quarter of the year.
        freight.quarter = within_year / 360;
        freight.warm_up = freight.quarter;
        freight.import_cells(&saved.records)?;
        let mut plan = Plan {
            seed,
            ..self.plan_as_it_is()
        };
        if let Some(density) = density {
            plan.rules.density = f64::from(density);
        }
        freight.plan_towns(plan);
        freight.let_travel(self.draws.clone(), seed);
        Ok(freight)
    }

    /// What the towns of a new game build by from its opening on.
    pub fn plan(&self, seed: u64, drawn: Option<OpeningDraws>) -> Plan {
        Plan {
            sizes: sizes(&self.land, &self.map.ground, &self.settlement, seed, drawn),
            fixed: self.map.buildings.len(),
            seed,
            ..self.plan_as_it_is()
        }
    }

    /// [`Loaded::plan`] of a saved game: its towns have the sizes they have, and nothing
    /// that stands is of the map.
    pub fn plan_as_it_is(&self) -> Plan {
        let towns = self.settlement.towns.iter();
        Plan {
            land: self.land.clone(),
            rules: self.settlement.clone(),
            sizes: towns.map(|town| town.size).collect(),
            growth: self.growth,
            slow: self.slow,
            moneyless: self.moneyless,
            fixed: 0,
            seed: 0,
        }
    }

    /// The map with the buildings a new game draws.
    pub fn settled(&self, seed: u64, drawn: Option<OpeningDraws>) -> FreightMap {
        let mut map = self.map.clone();
        let (land, rules) = (&self.land, &self.settlement);
        map.buildings = match drawn {
            Some(drawn) => {
                opening::raise(&self.plot, land, &map.ground, rules, map.buildings, drawn).0
            }
            None => settle(land, &map.ground, &map.kinds, rules, map.buildings, seed),
        };
        map
    }

    /// The buildings a new game draws and how each stands, in their order.
    pub(super) fn drawn(&self, drawn: Option<OpeningDraws>) -> Vec<(Placed, Stood)> {
        let Some(drawn) = drawn else {
            return Vec::new();
        };
        let own = self.map.buildings.clone();
        let (land, rules, ground) = (&self.land, &self.settlement, &self.map.ground);
        let (all, stood) = opening::raise(&self.plot, land, ground, rules, own, drawn);
        let all = all.into_iter().skip(self.map.buildings.len());
        all.zip(stood).collect()
    }

    /// The town nearest to a cell.
    pub fn nearest(&self, cell: usize) -> Option<&Site> {
        let (x, z) = self.map.ground.centre(cell);
        let far = |site: &Site| (site.x - x) * (site.x - x) + (site.z - z) * (site.z - z);
        self.towns.iter().min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// The index of a cargo by name.
    pub fn cargo(&self, name: &str) -> Option<usize> {
        let same = |cargo: &Cargo| cargo.name.eq_ignore_ascii_case(name);
        self.map.cargo.iter().position(same)
    }
}

/// Reads `map` and the typed data under the installation root `home`. A saved
/// game of the original reads the same way.
pub fn load(map: &Path, home: &Path) -> Result<Loaded, WorldError> {
    load_corrected(map, home, false)
}

/// [`load`], and `corrected` as the original corrects the map for a new game
/// ([`rt3_kit::corrections`]).
pub fn load_corrected(map: &Path, home: &Path, corrected: bool) -> Result<Loaded, WorldError> {
    let data = home.join("Data");
    let dir = data.join("BuildingTypes");
    let cargoes = whole(catalogue::cargoes(home), &data.join("CargoTypes"))?;
    let industries = whole(catalogue::industries(home), &dir)?;
    let buildings = whole(catalogue::buildings(home), &dir)?;
    read(
        Rules::V105,
        map,
        corrected,
        &cargoes,
        &industries,
        &buildings,
    )
}

/// [`load`] with the typed data of a catalogue that was read, for a run of these rules.
pub fn load_with(rules: Rules, map: &Path, catalogue: &Catalogue) -> Result<Loaded, WorldError> {
    load_corrected_with(rules, map, false, catalogue)
}

/// [`load_with`], and `corrected` as [`load_corrected`] has it.
pub fn load_corrected_with(
    rules: Rules,
    map: &Path,
    corrected: bool,
    catalogue: &Catalogue,
) -> Result<Loaded, WorldError> {
    let Catalogue {
        cargoes,
        industries,
        buildings,
        ..
    } = catalogue;
    read(rules, map, corrected, cargoes, industries, buildings)
}

pub(crate) fn load_saved(
    path: &Path,
    bytes: &[u8],
    catalogue: &Catalogue,
) -> Result<Loaded, WorldError> {
    check_cargo_count(catalogue.cargoes.len())?;
    let record = GmpMap::of_save(path, bytes)
        .map_err(|why| WorldError::new(path, format!("its map's record: {}", why.detail())))?;
    read_bytes(
        record,
        path,
        bytes,
        &catalogue.cargoes,
        &catalogue.industries,
        &catalogue.buildings,
    )
}

fn read(
    rules: Rules,
    map: &Path,
    corrected: bool,
    cargo_types: &Family<CargoType>,
    industries: &Family<Industry>,
    types: &Family<BuildingType>,
) -> Result<Loaded, WorldError> {
    check_cargo_count(cargo_types.len())?;
    let mut bytes = fs::read(map).map_err(|e| WorldError::new(map, e))?;
    if corrected {
        let name = map.file_stem().unwrap_or_default().to_string_lossy();
        bytes = corrections::corrected(&name, &bytes).unwrap_or(bytes);
    }
    let record = GmpMap::from_bytes_by(rules, map, &bytes).map_err(|why| {
        let why = why.detail();
        WorldError::new(map, format!("not a supported version-9701 map: {why}"))
    })?;
    read_bytes(record, map, &bytes, cargo_types, industries, types)
}

fn check_cargo_count(count: usize) -> Result<(), WorldError> {
    if count > MOST_CARGOES {
        return Err(WorldError::new(
            Path::new("Data/CargoTypes"),
            format!("{count} cargoes, and a map has room for {MOST_CARGOES}"),
        ));
    }
    Ok(())
}

fn read_bytes(
    record: GmpMap,
    map: &Path,
    bytes: &[u8],
    cargo_types: &Family<CargoType>,
    industries: &Family<Industry>,
    types: &Family<BuildingType>,
) -> Result<Loaded, WorldError> {
    let industries: Vec<&Industry> = industries.iter().map(|(_, record)| record).collect();
    let types: Vec<&BuildingType> = types.iter().map(|(_, record)| record).collect();
    let fail = |what: &str| WorldError::new(map, what);
    let grid = terrain::read_framed(bytes).ok_or_else(|| fail("no framed terrain grid"))?;
    let tile_sections = tiles::read(bytes, &grid).ok_or_else(|| fail("no tile section"))?;
    let land = read_land(bytes, &grid).ok_or_else(|| fail("no terrain cell state"))?;
    let ground = Ground::new(&land).ok_or_else(|| fail("the terrain makes no coarse grid"))?;
    if tile_sections.records.len() != ground.cells() {
        return Err(fail("the tile section does not fit the terrain"));
    }
    let scenario = trade::read(bytes).ok_or_else(|| fail("no trade in the scenario record"))?;
    let owners =
        trade::owners(bytes, &tile_sections).ok_or_else(|| fail("no owners of the cells"))?;
    let city_records = cities::read(bytes).ok_or_else(|| fail("no city collection"))?;
    let markers =
        cities::read_markers(bytes, &city_records).ok_or_else(|| fail("no city markers"))?;
    let standing = buildings::read(bytes).ok_or_else(|| fail("no building collection"))?;
    let standing_markers =
        buildings::read_markers(bytes, &standing).ok_or_else(|| fail("no building markers"))?;

    let mut missing = Vec::new();
    let places: BTreeMap<usize, cities::Place> = city_records
        .records
        .iter()
        .filter_map(|city| Some((city.slot, city.place()?)))
        .collect();
    let start_year = record.start_year() as i32;
    let offered = offered(&industries, &scenario, places.values());
    let cargo: Vec<Cargo> = cargo_types
        .iter()
        .map(|(_, kind)| {
            let express = ["Passengers", "Mail", "Troops"]
                .iter()
                .any(|name| kind.name.eq_ignore_ascii_case(name));
            Cargo {
                name: kind.name.clone(),
                price: kind.price,
                factor: kind.factor,
                from_year: kind.icon as i32,
                offered: express || offered.iter().any(|o| o.eq_ignore_ascii_case(&kind.name)),
                express,
            }
        })
        .collect();

    let mut kinds = Kinds {
        cargo: &cargo,
        kinds: Vec::new(),
        traits: Vec::new(),
        draws: Vec::new(),
        missing: &mut missing,
    };
    for &industry in &industries {
        if industry.is_port || industry.is_warehouse {
            // One kind for each slot, as `0x00412d70` makes them.
            let family = if industry.is_port {
                "Port"
            } else {
                "Warehouse"
            };
            for (slot, trade) in scenario.trades.iter().enumerate() {
                let variant = Industry {
                    name: format!("{family}{slot:02}"),
                    capacity: trade.capacity,
                    rules: trade.rules.clone(),
                    ..industry.clone()
                };
                kinds.add(&variant, true, false);
            }
        } else {
            let allowed =
                industry.class != BuildingClass::Industry || scenario.has_industry(&industry.name);
            kinds.add(industry, allowed, true);
        }
    }
    let Kinds {
        kinds,
        traits,
        draws,
        ..
    } = kinds;
    let kind = |name: &str| kinds.iter().position(|k| k.name.eq_ignore_ascii_case(name));

    let bodies: Vec<Arc<Body>> = types.iter().map(|kind| Arc::new(Body::of(kind))).collect();
    let mut placed = Vec::new();
    let mut upgraded = Vec::new();
    let mut first_loads = Vec::new();
    let mut stand = Vec::new();
    for (record, marker) in standing.records.iter().zip(&standing_markers) {
        let name = text(marker.fields[0]);
        let label = record.label_bytes().map(text).unwrap_or_default();
        let model = model_of(&types, &name, &label);
        let model = match model {
            Ok(model) => model,
            Err(why) => {
                missing.push(format!("building {name}: {why}"));
                continue;
            }
        };
        // A port's label names its slot. Every other one is the type's own name,
        // and the type says the behaviour.
        let Some(kind) = kind(&label).or_else(|| kind(model.behavior())) else {
            missing.push(format!("building {name}: no such type"));
            continue;
        };
        let town = buildings::town_slot(record).and_then(|slot| places.get(&slot));
        let body = types.iter().zip(&bodies);
        let body = body.filter(|(one, _)| std::ptr::eq(**one, model));
        stand.extend(body.map(|(_, body)| {
            Standing {
                body: body.clone(),
                crop: !model.crop.is_empty(),
                at: [marker.position[0], marker.position[2]]
                    .map(|at| (f64::from(at) / CELL_UNITS) as f32),
                turn: marker.rotation[1],
            }
        }));
        let of_industry = kinds[kind].industry;
        if of_industry && buildings::upgrade(&record.data).is_some_and(|(is, _)| is) {
            upgraded.push(placed.len());
        }
        let first = buildings::first_loads(&record.data);
        if first != 0 {
            first_loads.push((placed.len(), first));
        }
        placed.push(Placed {
            kind,
            x: f64::from(marker.position[0]) / CELL_UNITS,
            z: f64::from(marker.position[2]) / CELL_UNITS,
            size: model.size,
            town: town.map_or(0, |place| place.id),
        });
    }

    // A variant of Port and Warehouse stands in the one type of its family.
    let mut models = Vec::new();
    let (mut model_bodies, mut model_names) = (Vec::new(), Vec::new());
    let mut model_crops = Vec::new();
    for (model, body) in types.iter().zip(&bodies) {
        let family = model
            .behavior()
            .trim_end_matches(|c: char| c.is_ascii_digit());
        for (index, kind) in kinds.iter().enumerate() {
            let own = kind.name.eq_ignore_ascii_case(model.behavior());
            let slot = traits[index].slot
                && kind.name.len() == family.len() + 2
                && kind.name[..family.len()].eq_ignore_ascii_case(family);
            if own || slot {
                model_bodies.push(body.clone());
                model_names.push(model.names[2].trim_end_matches('\0').to_string());
                model_crops.push(model.crop.clone());
                models.push(Model {
                    kind: index,
                    size: model.size,
                    styles: model.u32s[2],
                    outside: !model.crop.is_empty(),
                });
            }
        }
    }

    let mut towns = Vec::new();
    let mut sites = Vec::new();
    for (city, marker) in city_records.records.iter().zip(&markers) {
        let Some(place) = places.get(&city.slot) else {
            missing.push(format!("city record {}: not readable", city.slot));
            continue;
        };
        // One shipped label starts with a control byte.
        let name = city.label_bytes().map(text).unwrap_or_default();
        let name = name.trim_start_matches(char::is_control).to_owned();
        let (x, z) = (
            f64::from(marker.position[0]) / CELL_UNITS,
            f64::from(marker.position[2]) / CELL_UNITS,
        );
        if !place.region {
            let name = name.clone();
            sites.push(Site { name, x, z });
        }
        let mut industries = Vec::new();
        for entry in &marker.behaviors {
            match kind(&text(entry.name_bytes)) {
                Some(kind) => industries.push((kind, f64::from(entry.value))),
                None => missing.push(format!("{name}: {} is no type", text(entry.name_bytes))),
            }
        }
        towns.push(Town {
            id: place.id,
            name,
            region: place.region,
            x,
            z,
            reach: f64::from(place.reach),
            size: f64::from(place.size),
            style: place.style,
            industries,
        });
    }

    let mut opening = Vec::with_capacity(ground.cells() * cargo.len());
    for cell in &tile_sections.records {
        // The original counts cargoes from 1.
        opening.extend((1..=cargo.len()).map(|slot| cell.first_u16[slot]));
    }
    // The scenario's own words, from its frame on (`gmp-format-v1.md`).
    let word = |at: usize| {
        let word = bytes.get(SCENARIO + at..SCENARIO + at + 4)?;
        Some(u32::from_le_bytes(word.try_into().ok()?))
    };
    let mut growth = [0.0; 5];
    for (decade, rate) in growth.iter_mut().enumerate() {
        let read = word(GROWTH_AT + 4 * decade).map(f32::from_bits);
        let read = read.filter(|rate| (-1.0..=1.0).contains(rate));
        *rate = read.ok_or_else(|| fail("no growth of its towns"))?;
    }
    // A map without a block has none of these beside what its towns and buildings make.
    let none = || Quarters::none(land.cols * QUARTERS, land.rows * QUARTERS);
    let streets = quarters::streets(bytes, &grid).unwrap_or_else(none);
    let taken = quarters::taken(bytes, &grid).unwrap_or_else(none);
    Ok(Loaded {
        upgraded,
        first_loads,
        rails: Rails::read(bytes),
        plot: Plot {
            heights: grid.heights,
            streets,
            taken,
            raised: raised_track(bytes),
            bodies: model_bodies,
            names: model_names,
            crops: model_crops,
            standing: stand,
        },
        growth,
        slow: word(SLOW_DATE_AT).is_some_and(|word| word != 0),
        moneyless: word(MONEYLESS_AT).is_some_and(|word| word != 0),
        settlement: Settlement {
            towns,
            owners,
            traits: traits.into_iter().map(|kind| kind.traits).collect(),
            models,
            economy: scenario.economy,
            density: f64::from(scenario.density),
            year: start_year - WARM_UP_YEARS as i32,
            campaign: rt3_kit::corrections::of_the_campaign(bytes),
        },
        map: FreightMap {
            ground,
            cargo,
            kinds,
            buildings: placed,
            start_year,
            economy: scenario.economy,
            opening,
        },
        land,
        towns: sites,
        draws,
        missing,
    })
}

struct Traits {
    traits: Trait,
    /// One of the twelve variants of its family.
    slot: bool,
}

struct Kinds<'a> {
    cargo: &'a [Cargo],
    kinds: Vec<BuildingKind>,
    traits: Vec<Traits>,
    draws: Vec<Draw>,
    missing: &'a mut Vec<String>,
}

impl Kinds<'_> {
    fn add(&mut self, industry: &Industry, allowed: bool, from_file: bool) {
        let mut recipes = Vec::with_capacity(industry.rules.len());
        for rule in &industry.rules {
            match self.recipe(rule, from_file) {
                Some(recipe) => recipes.push(recipe),
                None => self
                    .missing
                    .push(format!("{}: a rule names an unknown cargo", industry.name)),
            }
        }
        let special = match industry.name.to_ascii_lowercase().as_str() {
            "nuclear power plant" => Special::Nuclear,
            "electric plant" => Special::Electric,
            "recycling plant" => Special::Recycling,
            _ => Special::None,
        };
        let serves = industry.class == BuildingClass::StationSupport;
        self.draws.push(Draw {
            wants: industry.express.map(|[wants, _]| wants),
            sends: industry.express.map(|[_, sends]| sends),
            post: industry.support_kind == 3,
            // Their numbers are those of the chances; a restaurant has 0, as all others.
            inn: Some(usize::from(industry.support_kind))
                .filter(|kind| serves && *kind < super::express::INNS.len()),
        });
        self.traits.push(Traits {
            traits: Trait {
                class: match industry.class {
                    BuildingClass::House => Class::House,
                    BuildingClass::Industry => Class::Industry,
                    BuildingClass::Municipal => Class::Municipal,
                    _ => Class::Other,
                },
                at_shore: industry.is_port,
                first_year: i32::from(industry.first_year),
                allowed,
                most: most(industry),
                weights: industry.town_weights,
            },
            slot: !from_file,
        });
        self.kinds.push(BuildingKind {
            name: industry.name.clone(),
            industry: industry.class == BuildingClass::Industry,
            port: industry.is_port,
            special,
            capacity: f64::from(industry.capacity),
            cost: f64::from(industry.cost),
            upgradeable: industry.upgradeable,
            recipes,
        });
    }

    /// A rule of a file starts with the latest of its cargoes; a port's keeps
    /// the years the scenario gives it.
    fn recipe(&self, rule: &Rule, from_file: bool) -> Option<Recipe> {
        let known = |name: &str| {
            let same = |cargo: &Cargo| cargo.name.eq_ignore_ascii_case(name);
            self.cargo.iter().position(same)
        };
        let first = if from_file {
            rule.first_year_with(|name| known(name).map(|c| self.cargo[c].from_year as u32))
        } else {
            i64::from(rule.years.0)
        };
        let quantity =
            |q: &rt3_kit::recipes::Quantity| Some((known(&q.cargo)?, f64::from(q.loads)));
        let output = match &rule.output {
            Some(made) => Some(quantity(made)?),
            None => None,
        };
        let inputs = rule
            .inputs
            .iter()
            .map(quantity)
            .collect::<Option<Vec<_>>>()?;
        (output.is_some() || !inputs.is_empty()).then_some(Recipe {
            output,
            inputs,
            years: (first as i32, i32::from(rule.years.1)),
        })
    }
}

/// The most of a type a town takes (`0x004128e0`, table `0x005edca8`).
fn most(industry: &Industry) -> usize {
    const FEW: [(&str, usize); 15] = [
        ("AluminumMill", 2),
        ("AutoPlant", 2),
        ("Steel Mill", 2),
        ("Nuclear Power Plant", 2),
        ("Port", 2),
        ("Warehouse", 2),
        ("Toy Factory", 2),
        ("Plastics Factory", 2),
        ("Recycling Plant", 2),
        ("Church", 2),
        ("Cinema", 3),
        ("Stadium", 2),
        ("Schoolhouse", 2),
        ("Museum", 2),
        ("RadioStation", 2),
    ];
    let starts = |prefix: &str| {
        let head = industry.name.get(..prefix.len());
        head.is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    };
    match FEW.iter().find(|(prefix, _)| starts(prefix)) {
        Some((_, most)) => *most,
        None if industry.is_factory() => 3,
        None if industry.class == BuildingClass::Industry => 4,
        None => usize::MAX,
    }
}

/// The cargoes something in the scenario makes: an industry it has, or the
/// port or warehouse of one of its towns (`0x0041eac0`).
fn offered<'a>(
    industries: &[&Industry],
    scenario: &ScenarioTrade,
    places: impl Iterator<Item = &'a cities::Place>,
) -> Vec<String> {
    let made = |rules: &[Rule]| -> Vec<String> {
        rules
            .iter()
            .filter_map(|rule| rule.output.as_ref().map(|q| q.cargo.clone()))
            .collect()
    };
    let mut offered = Vec::new();
    for industry in industries {
        if industry.class == BuildingClass::Industry && scenario.has_industry(&industry.name) {
            offered.extend(made(&industry.rules));
        }
    }
    for place in places {
        if place.cells > 0 && (place.port || place.warehouse) && place.trade < TRADE_SLOTS {
            offered.extend(made(&scenario.trades[place.trade].rules));
        }
    }
    offered
}

/// The original's game cells are one fewer each way than the stored heights,
/// and the state words one more.
fn read_land(bytes: &[u8], grid: &HeightGrid) -> Option<Land> {
    let state = cellstate::read(bytes, grid)?;
    let (cols, rows) = (grid.cols.checked_sub(1)?, grid.rows.checked_sub(1)?);
    let mut land = Land {
        cols,
        rows,
        heights: Vec::with_capacity(cols * rows),
        classes: Vec::with_capacity(cols * rows),
    };
    for row in 0..rows {
        for col in 0..cols {
            land.heights.push(grid.get(row, col));
            let index = row * (grid.cols + 1) + col;
            land.classes.push(state.shore_class(index)?);
        }
    }
    Some(land)
}

fn text(field: &[u8]) -> String {
    field
        .iter()
        .take_while(|&&byte| byte != 0)
        .map(|&byte| char::from(byte))
        .collect()
}

/// The type of a building that stands on a map, by the name its marker has.
/// Several types may share a marker, as they share a model: the community
/// patch's Concrete Plant stands as a `Warehouse`. The label then tells which:
/// it is the type's own name, or for a port and a warehouse the behaviour and
/// its slot (`Warehouse03`). One that names none of them leaves it open, and it
/// is not guessed (`docs/evidence/profile-catalogues-v1.md`).
fn model_of<'a>(
    types: &[&'a BuildingType],
    marker: &str,
    label: &str,
) -> Result<&'a BuildingType, String> {
    let of_marker = |one: &&&BuildingType| one.marker_name().eq_ignore_ascii_case(marker);
    let shared: Vec<&BuildingType> = types.iter().filter(of_marker).copied().collect();
    if let [] | [_] = shared[..] {
        return shared.first().copied().ok_or("no such type".to_owned());
    }
    let family = label.trim_end_matches(|c: char| c.is_ascii_digit());
    let own = |one: &&BuildingType| one.names[0].eq_ignore_ascii_case(label);
    let slot = |one: &&BuildingType| one.behavior().eq_ignore_ascii_case(family);
    let mut found = shared.iter().copied().find(own);
    if found.is_none() && family != label {
        found = shared.iter().copied().find(slot);
    }
    found.ok_or_else(|| {
        let of: Vec<&str> = shared.iter().map(|one| one.names[0].as_str()).collect();
        format!(
            "{label:?} is none of the types that stand so: {}",
            of.join(", ")
        )
    })
}

/// A family with every file read and one at least.
fn whole<T>(read: Result<Family<T>, TypedError>, dir: &Path) -> Result<Family<T>, WorldError> {
    let records = read
        .map_err(|failure| WorldError::new(Path::new("typed data"), failure.detail().to_owned()))?;
    if records.is_empty() {
        return Err(WorldError::new(dir, "no records found"));
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn building(name: &str, behaviour: &str, marker: &str) -> BuildingType {
        let mut bytes = vec![0; 0xCF + 2 + 8 + 60 + 30 + 50];
        bytes[..4].copy_from_slice(&1004i32.to_le_bytes());
        for (at, name) in [name, behaviour, marker].iter().enumerate() {
            bytes[4 + 30 * at..][..name.len()].copy_from_slice(name.as_bytes());
        }
        bytes[0xB8..0xBB].copy_from_slice(&[1, 1, 2]);
        BuildingType::parse(Path::new("one.bty"), &bytes).expect("a type")
    }

    #[test]
    fn a_shared_marker_is_told_apart_by_the_label() {
        let types = [
            building("Concrete", "Concrete", "Warehouse"),
            building("Hospital", "Hospital", "Warehouse"),
            building("Warehouse", "Warehouse", "Warehouse"),
            building("Farm Dye", "FarmDye", "FarmCotton"),
            building("Farm Cotton", "FarmCotton", "FarmCotton"),
            building("Coal Mine", "Coal Mine", "Coalmine"),
        ];
        let types: Vec<&BuildingType> = types.iter().collect();
        let of = |marker, label| {
            let found = model_of(&types, marker, label);
            found.ok().map(|one| one.names[0].as_str())
        };
        assert_eq!(of("warehouse", "Warehouse03"), Some("Warehouse"));
        assert_eq!(of("Warehouse", "hospital"), Some("Hospital"));
        assert_eq!(of("FarmCotton", "Farm Cotton"), Some("Farm Cotton"));
        assert_eq!(of("Warehouse", "Concrete"), Some("Concrete"));
        // One alone needs no label. Of several none is picked by its place.
        assert_eq!(of("Coalmine", "Other"), Some("Coal Mine"));
        assert_eq!(of("Mill", "Warehouse"), None);
        let open = model_of(&types, "Warehouse", "Other").expect_err("open");
        assert!(open.contains("\"Other\" is none"), "{open}");
        assert!(open.ends_with("Concrete, Hospital, Warehouse"), "{open}");
    }

    #[test]
    fn more_cargoes_than_a_cell_holds_are_refused_before_the_map_is_read() {
        let cargo = |number: usize| CargoType {
            name: format!("C{number}"),
            price: 30_000.0,
            factor: 0.1,
            category: 0,
            icon: 1800,
            car_type: "BOX".to_owned(),
            index: number as i32,
        };
        let refused = |count: usize| {
            let cargoes = (0..count)
                .map(|n| (format!("C{n}.cty"), cargo(n)))
                .collect();
            let map = Path::new("no such map.gmp");
            let error = read(Rules::V105, map, false, &cargoes, &Vec::new(), &Vec::new())
                .expect_err("no map");
            error.detail().to_owned()
        };
        assert!(refused(53).contains("53 cargoes, and a map has room for 52"));
        assert!(!refused(52).contains("cargoes"), "{}", refused(52));
    }
}
