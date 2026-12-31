//! Industry a company can own (#393, `docs/evidence/industry-ownership-v1.md`):
//! which types it may buy and build on a map, what a new one costs, where one
//! fits, and why an order for one is refused. What an industry makes, earns and
//! is worth is the freight model's ([`crate::freight`]).

use std::fs;
use std::path::Path;

use rt3_kit::catalogue::{self, Catalogue, Family};
use rt3_kit::recipes::{BuildingClass, Industry};
use rt3_kit::trade;
use rt3_kit::typed::{plain_name, BuildingType, TypedError};

use crate::prices::Shortfall;
use crate::site::{rectangle_by, Extents};
use crate::territory::NoRights;
use crate::track::{
    building_under, polygons_overlap, segment_crosses_polygon, Network, SessionTrackWorld,
    TrackWorld, WorldPoint, TERRAIN_CELL_UNITS,
};
use crate::world::WorldError;

/// The version of these rules a new game is started with.
pub const INDUSTRY_VERSION: u32 = 1;

/// Declared: the footprint of a built industry has this slot plus its place
/// among the buildings. A map's own have small slots and a station's begin at
/// [`crate::session::BUILT_STATION_BASE`].
pub const BUILT_WORKS_BASE: usize = 500_000;

/// What is paid for an industry that is sold, of what was paid for it
/// (`0x004b7600`).
pub const SOLD_FOR: f64 = 0.5;

/// How far the ground under a building may lie above or below its middle
/// height (`0x00415020`), in the heights' own unit: the original levels it.
const MOST_LEVELLED: f64 = 40.0;

/// A type of industry as a company deals in it.
#[derive(Debug, Clone, PartialEq)]
pub struct IndustryType {
    /// The behaviour's name, which an order gives (`FarmCattle`).
    pub name: String,
    /// The name people see (`Cattle Ranch`).
    pub label: String,
    /// What a new one costs, in dollars.
    pub cost: i64,
    /// What one that stands is priced by.
    pub base: i64,
    pub upgrade: Option<i64>,
    /// The first year it can be built.
    pub first_year: i32,
    /// The scenario has it.
    pub offered: bool,
    /// A company can build one, and buy one that stands.
    pub can_build: bool,
    pub can_buy: bool,
    /// The model a new one has, by its marker's name, and half its extents.
    pub model: String,
    pub half: [f64; 2],
}

/// What a map and the installation say of the industry a company can own: a
/// boot input of a session.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IndustryRules {
    pub types: Vec<IndustryType>,
    /// What serves a station's passengers and mail: hotels, taverns, restaurants and post
    /// offices. Not part of the boot input's text: the orders for them say all.
    pub houses: Vec<IndustryType>,
    /// The scenario forbids building new ones, or buying those that stand.
    pub bars_building: bool,
    pub bars_buying: bool,
    /// It forbids building such houses.
    pub bars_houses: bool,
}

impl IndustryRules {
    /// Reads them for `map` from the installation at `home`.
    pub fn read(map: &Path, home: &Path) -> Result<IndustryRules, WorldError> {
        let failed = |failure: TypedError| {
            WorldError::new(&home.join("Data/BuildingTypes"), failure.detail())
        };
        let industries = catalogue::industries(home).map_err(failed)?;
        let models = catalogue::buildings(home).map_err(failed)?;
        IndustryRules::of(map, &industries, &models)
    }

    /// [`IndustryRules::read`] with the typed data of a catalogue that was read.
    pub fn read_with(map: &Path, catalogue: &Catalogue) -> Result<IndustryRules, WorldError> {
        IndustryRules::of(map, &catalogue.industries, &catalogue.buildings)
    }

    fn of(
        map: &Path,
        industries: &Family<Industry>,
        models: &Family<BuildingType>,
    ) -> Result<IndustryRules, WorldError> {
        let bytes = fs::read(map).map_err(|error| WorldError::new(map, error))?;
        Self::of_bytes(map, &bytes, industries, models)
    }

    /// Reads the scenario rules from the bytes already verified for a session.
    pub fn from_bytes(map: &Path, bytes: &[u8], catalogue: &Catalogue) -> Result<Self, WorldError> {
        Self::of_bytes(map, bytes, &catalogue.industries, &catalogue.buildings)
    }

    fn of_bytes(
        map: &Path,
        bytes: &[u8],
        industries: &Family<Industry>,
        models: &Family<BuildingType>,
    ) -> Result<IndustryRules, WorldError> {
        let scenario = trade::read(bytes)
            .ok_or_else(|| WorldError::new(map, "no trade in the scenario record"))?;
        let extents = Extents::from_building_types(models);
        let (given, extents) = (&scenario, &extents);
        let of = |class: BuildingClass| {
            let all = industries.iter().map(|(_, industry)| industry);
            all.filter(move |industry| industry.class == class)
                .map(move |industry| {
                    let model = models
                        .iter()
                        .find(|(_, one)| one.behavior().eq_ignore_ascii_case(&industry.name))
                        .map(|(_, one)| one.marker_name().to_owned())
                        .unwrap_or_default();
                    IndustryType {
                        name: industry.name.clone(),
                        label: plain_name(&industry.label).to_owned(),
                        cost: i64::from(industry.build_cost()),
                        base: i64::from(industry.cost),
                        upgrade: industry.upgrade_cost().map(i64::from),
                        first_year: i32::from(industry.first_year),
                        // The map's list is of industries alone (`0x0050a196`).
                        offered: class == BuildingClass::StationSupport
                            || given.has_industry(&industry.name),
                        can_build: industry.can_build,
                        can_buy: industry.can_buy,
                        half: extents.half_extent(&model),
                        model,
                    }
                })
        };
        Ok(IndustryRules {
            types: of(BuildingClass::Industry).collect(),
            houses: of(BuildingClass::StationSupport)
                .filter(|one| one.can_build)
                .collect(),
            bars_houses: scenario.bars_houses,
            bars_building: scenario.bars_building,
            bars_buying: scenario.bars_buying,
        })
    }

    /// A type by its name. A port's or a warehouse's number does not count.
    pub fn get(&self, name: &str) -> Option<&IndustryType> {
        let same = |one: &&IndustryType, name: &str| one.name.eq_ignore_ascii_case(name);
        let plain = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let mut types = self.types.iter().chain(&self.houses);
        types
            .find(|one| same(one, name))
            .or_else(|| self.types.iter().find(|one| same(one, plain)))
    }

    /// The boot input as text, for a session's digest.
    pub(crate) fn canonical(&self) -> String {
        let mut out = format!(
            "{INDUSTRY_VERSION} {} {} {}",
            self.bars_building,
            self.bars_buying,
            self.types.len()
        );
        for one in &self.types {
            out.push_str(&format!(
                "\n{} {} {} {} {} {} {} {} {} {:016x} {:016x}",
                crate::session::escape(&one.name),
                crate::session::escape(&one.label),
                one.cost,
                one.base,
                one.upgrade.unwrap_or(-1),
                one.first_year,
                u8::from(one.offered),
                u8::from(one.can_build),
                u8::from(one.can_buy),
                one.half[0].to_bits(),
                one.half[1].to_bits(),
            ));
        }
        out
    }
}

/// Why an order for an industry was refused, in the order the session checks.
#[derive(Debug, Clone, PartialEq)]
pub enum IndustryRefusal {
    /// The game has no industry to own.
    NotInThisGame,
    /// The scenario forbids companies to build new ones.
    BuildingBarred,
    /// The scenario forbids companies to buy those that stand.
    BuyingBarred,
    /// No industry of the map has that number.
    UnknownIndustry {
        works: usize,
    },
    /// A port or a warehouse, which nobody can own.
    NotForSale {
        name: String,
    },
    /// The company has it already.
    AlreadyOwned {
        name: String,
    },
    /// The company does not have it.
    NotOwned {
        name: String,
    },
    /// Its type has no upgrade.
    NoUpgrade {
        name: String,
    },
    /// It has its upgrade already, by itself or for money.
    AlreadyUpgraded {
        name: String,
    },
    /// No type has that name, or no company builds it.
    UnknownType {
        name: String,
    },
    /// The scenario does not have the type.
    NotOffered {
        name: String,
    },
    /// The type is built from a later year on.
    NotYet {
        name: String,
        year: i32,
    },
    /// The place or the heading is not a finite number.
    BadPlacement,
    OutsideMap,
    InWater,
    /// The company has no rights in the territory.
    NoRights(NoRights),
    /// The ground under it rises or falls too much to be levelled.
    TooSteep,
    /// Something stands there, or track runs through it.
    InTheWay {
        what: String,
    },
    TooExpensive {
        name: String,
        short: Shortfall,
    },
}

impl IndustryRefusal {
    /// The reason's name, as the log and the command line show it.
    pub fn name(&self) -> &'static str {
        match self {
            IndustryRefusal::NotInThisGame => "NoIndustry",
            IndustryRefusal::BuildingBarred => "IndustryBuildingBarred",
            IndustryRefusal::BuyingBarred => "IndustryBuyingBarred",
            IndustryRefusal::UnknownIndustry { .. } => "UnknownIndustry",
            IndustryRefusal::NotForSale { .. } => "IndustryNotForSale",
            IndustryRefusal::AlreadyOwned { .. } => "IndustryAlreadyOwned",
            IndustryRefusal::NotOwned { .. } => "IndustryNotOwned",
            IndustryRefusal::NoUpgrade { .. } => "IndustryNoUpgrade",
            IndustryRefusal::AlreadyUpgraded { .. } => "IndustryAlreadyUpgraded",
            IndustryRefusal::UnknownType { .. } => "UnknownIndustryType",
            IndustryRefusal::NotOffered { .. } => "IndustryNotOffered",
            IndustryRefusal::NotYet { .. } => "IndustryNotYet",
            IndustryRefusal::BadPlacement => "IndustryBadPlacement",
            IndustryRefusal::OutsideMap => "IndustryOutsideMap",
            IndustryRefusal::InWater => "IndustryInWater",
            IndustryRefusal::NoRights(_) => "IndustryNoRights",
            IndustryRefusal::TooSteep => "IndustryTooSteep",
            IndustryRefusal::InTheWay { .. } => "IndustryInTheWay",
            IndustryRefusal::TooExpensive { .. } => "IndustryTooExpensive",
        }
    }
}

/// Whether a building of half extents `half` fits at a place: on the map, dry
/// and level enough under all of it, where the company has the rights, and clear
/// of what stands there, of the `others` and of track.
pub(crate) fn check_site(
    world: &SessionTrackWorld<'_>,
    network: &Network,
    (at, heading): (WorldPoint, f64),
    half: [f64; 2],
    others: &[(String, Vec<WorldPoint>)],
) -> Result<(), IndustryRefusal> {
    if !at.iter().all(|value| value.is_finite()) || !heading.is_finite() {
        return Err(IndustryRefusal::BadPlacement);
    }
    let polygon = rectangle_by(world.angles, at, heading, half);
    // Points half a terrain cell apart or less, the corners with them.
    let steps = half.map(|half| (4.0 * half / TERRAIN_CELL_UNITS).ceil().max(1.0) as usize);
    let across = |a: WorldPoint, b: WorldPoint, part: f64| {
        [0, 1].map(|axis| a[axis] + (b[axis] - a[axis]) * part)
    };
    let ground: Vec<WorldPoint> = (0..=steps[1])
        .flat_map(|row| {
            let part = row as f64 / steps[1] as f64;
            let (left, right) = (
                across(polygon[0], polygon[3], part),
                across(polygon[1], polygon[2], part),
            );
            (0..=steps[0]).map(move |col| across(left, right, col as f64 / steps[0] as f64))
        })
        .collect();
    if ground.iter().any(|point| !world.inside_map(*point)) {
        return Err(IndustryRefusal::OutsideMap);
    }
    if ground.iter().any(|point| world.is_water(*point)) {
        return Err(IndustryRefusal::InWater);
    }
    if let Some(none) = world.no_rights(at) {
        return Err(IndustryRefusal::NoRights(none));
    }
    let heights: Vec<f64> = ground.iter().map(|point| world.height(*point)).collect();
    let level = heights.iter().sum::<f64>() / heights.len() as f64;
    if heights.iter().any(|at| (at - level).abs() > MOST_LEVELLED) {
        return Err(IndustryRefusal::TooSteep);
    }
    let in_the_way = |what: &str| IndustryRefusal::InTheWay {
        what: what.to_string(),
    };
    if building_under(&polygon, world).is_some() {
        return Err(in_the_way("a building"));
    }
    for footprint in world.footprints() {
        if polygons_overlap(&polygon, &footprint.polygon) {
            let station = footprint.slot >= crate::session::BUILT_STATION_BASE;
            return Err(in_the_way(if station { "a station" } else { "a building" }));
        }
    }
    if let Some((name, _)) = others
        .iter()
        .find(|(_, other)| polygons_overlap(&polygon, other))
    {
        return Err(in_the_way(name));
    }
    let across = |a: WorldPoint, b: WorldPoint| segment_crosses_polygon(a, b, &polygon);
    if network.crossed_on_the_surface(across).is_some() {
        return Err(in_the_way("track"));
    }
    if let Some(owner) = crate::track::crossed_owner(world, &polygon, across) {
        return Err(in_the_way(&format!("the track of {owner}")));
    }
    Ok(())
}
