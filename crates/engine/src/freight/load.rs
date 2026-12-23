//! Reads the freight model's start from a map of the installation: the ground,
//! the cargoes, the recipes, what stands on the map and what a new game adds.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rt3_kit::map::GmpMap;
use rt3_kit::recipes::{BuildingClass, Industry, Rule};
use rt3_kit::terrain::HeightGrid;
use rt3_kit::trade::{ScenarioTrade, TRADE_SLOTS};
use rt3_kit::typed::{scan_family, BuildingType, CargoType, FamilyScan};
use rt3_kit::{buildings, cellstate, cities, terrain, tiles, trade};

use super::settle::{Class, Model, Settlement, Town, Trait};
use super::{
    settle, BuildingKind, Cargo, Draw, Freight, FreightError, FreightMap, Ground, Land, Placed,
    Recipe, Special, CELL_UNITS, WARM_UP_YEARS,
};
use crate::world::WorldError;

/// A named place, in terrain cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub name: String,
    pub x: f64,
    pub z: f64,
}

/// A map read for the freight model.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// With the buildings that stand on the map, before a new game adds its
    /// own.
    pub map: FreightMap,
    pub land: Land,
    pub settlement: Settlement,
    pub towns: Vec<Site>,
    /// What each kind of building is to passengers, mail and troops.
    pub draws: Vec<Draw>,
    /// What the map or the installation holds that the model could not use.
    pub missing: Vec<String>,
}

impl Loaded {
    /// A new game at the end of its warm-up: the towns built up, three years
    /// run.
    pub fn open(&self, seed: u64) -> Result<Freight, FreightError> {
        let mut freight = Freight::new(self.settled(seed), seed, WARM_UP_YEARS)?;
        freight.warm_up();
        Ok(freight)
    }

    /// [`Loaded::open`] with passengers, mail and troops.
    pub fn open_with_express(&self, seed: u64) -> Result<Freight, FreightError> {
        let mut freight = Freight::new(self.settled(seed), seed, WARM_UP_YEARS)?;
        freight.let_travel(self.draws.clone(), seed);
        freight.warm_up();
        Ok(freight)
    }

    /// The map with the buildings a new game draws.
    pub fn settled(&self, seed: u64) -> FreightMap {
        let mut map = self.map.clone();
        map.buildings = settle(
            &self.land,
            &map.ground,
            &map.kinds,
            &self.settlement,
            map.buildings,
            seed,
        );
        map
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
    let bytes = fs::read(map).map_err(|e| WorldError::new(map, e))?;
    let fail = |what: &str| WorldError::new(map, what);
    let record = GmpMap::from_bytes(map, &bytes)
        .map_err(|e| fail(&format!("not a supported version-9701 map: {}", e.detail())))?;
    let grid = terrain::read_framed(&bytes).ok_or_else(|| fail("no framed terrain grid"))?;
    let tile_sections = tiles::read(&bytes, &grid).ok_or_else(|| fail("no tile section"))?;
    let land = read_land(&bytes, &grid).ok_or_else(|| fail("no terrain cell state"))?;
    let ground = Ground::new(&land).ok_or_else(|| fail("the terrain makes no coarse grid"))?;
    if tile_sections.records.len() != ground.cells() {
        return Err(fail("the tile section does not fit the terrain"));
    }
    let scenario = trade::read(&bytes).ok_or_else(|| fail("no trade in the scenario record"))?;
    let owners =
        trade::owners(&bytes, &tile_sections).ok_or_else(|| fail("no owners of the cells"))?;
    let city_records = cities::read(&bytes).ok_or_else(|| fail("no city collection"))?;
    let markers =
        cities::read_markers(&bytes, &city_records).ok_or_else(|| fail("no city markers"))?;
    let standing = buildings::read(&bytes).ok_or_else(|| fail("no building collection"))?;
    let standing_markers =
        buildings::read_markers(&bytes, &standing).ok_or_else(|| fail("no building markers"))?;

    let data = home.join("Data");
    let dir = data.join("BuildingTypes");
    let cargo_types = by_name(
        whole(scan_family(
            &data.join("CargoTypes"),
            "cty",
            CargoType::parse,
        ))?,
        &data.join("CargoTypes"),
    )?;
    let industries = by_name(whole(scan_family(&dir, "bca", Industry::parse))?, &dir)?;
    let types = by_name(whole(scan_family(&dir, "bty", BuildingType::parse))?, &dir)?;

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
        .map(|kind| {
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
    for industry in &industries {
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

    let mut placed = Vec::new();
    for (record, marker) in standing.records.iter().zip(&standing_markers) {
        let name = text(marker.fields[0]);
        let model = types
            .iter()
            .find(|t| t.marker_name().eq_ignore_ascii_case(&name));
        let label = record.label_bytes().map(text).unwrap_or_default();
        // A port's label names its slot; every other type names its behaviour.
        let Some((model, kind)) = model.and_then(|model| {
            let kind = kind(&label).or_else(|| kind(model.behavior()))?;
            Some((model, kind))
        }) else {
            missing.push(format!("building {name}: no such type"));
            continue;
        };
        let town = buildings::town_slot(record).and_then(|slot| places.get(&slot));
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
    for model in &types {
        let family = model
            .behavior()
            .trim_end_matches(|c: char| c.is_ascii_digit());
        for (index, kind) in kinds.iter().enumerate() {
            let own = kind.name.eq_ignore_ascii_case(model.behavior());
            let slot = traits[index].slot
                && kind.name.len() == family.len() + 2
                && kind.name[..family.len()].eq_ignore_ascii_case(family);
            if own || slot {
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
    Ok(Loaded {
        settlement: Settlement {
            towns,
            owners,
            traits: traits.into_iter().map(|kind| kind.traits).collect(),
            models,
            economy: scenario.economy,
            density: f64::from(scenario.density),
            year: start_year - WARM_UP_YEARS as i32,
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
        self.draws.push(Draw {
            wants: industry.express.map(|[wants, _]| wants),
            sends: industry.express.map(|[_, sends]| sends),
            post: industry.support_kind == 3,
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
    industries: &[Industry],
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

/// A family with every file read, or the first failure.
fn whole<T>(scan: FamilyScan<T>) -> Result<Vec<(String, T)>, WorldError> {
    match scan.failures.into_iter().next() {
        Some(failure) => Err(WorldError::new(
            Path::new("typed data"),
            failure.detail().to_owned(),
        )),
        None => Ok(scan.records),
    }
}

/// The records in the order of their file names, letters of either case
/// alike, which is how the original numbers them (`0x0041ede0`).
fn by_name<T>(mut records: Vec<(String, T)>, dir: &Path) -> Result<Vec<T>, WorldError> {
    if records.is_empty() {
        return Err(WorldError::new(dir, "no records found"));
    }
    records.sort_by_cached_key(|(file, _)| file.to_ascii_lowercase());
    Ok(records.into_iter().map(|(_, record)| record).collect())
}
