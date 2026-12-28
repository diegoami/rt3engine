//! Authored ground for the tests of trains and their cargo: a mine at one end
//! of a line and a town that wants its ore at the other. No one file of tests
//! uses all of it.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use engine::carriage::Opening;
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::freight::{
    BuildingKind, Cargo, Freight, FreightMap, Ground, Land, Placed, Recipe, Special,
};
use engine::session::{Place, Session, SessionOrder, SessionRules, BUILT_STATION_BASE};
use engine::track::{station_points, BuildTrackPath, Join, WorldPoint};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

pub const TPM: u64 = 28;
pub const COLS: usize = 60;
pub const ROWS: usize = 40;
pub const MINE_AT: WorldPoint = [1000.0, 1500.0];
pub const TOWN_AT: WorldPoint = [2400.0, 1500.0];
pub const MINE: usize = BUILT_STATION_BASE;
pub const TOWN: usize = BUILT_STATION_BASE + 1;
pub const ORE: usize = 0;
pub const TOOLS: usize = 1;

/// `mines` is the loads the mine makes in a year.
pub fn opening(mines: f64) -> Opening {
    let mut freight = Freight::new(map(mines), 3, 1).expect("freight");
    freight.warm_up();
    opened(freight)
}

/// What a game starts from besides its freight.
pub fn opened(freight: Freight) -> Opening {
    let cells = freight.map().ground.cells();
    Opening {
        bodies: None,
        freight,
        owners: (0..cells).map(|cell| (cell % 15 / 5) as u16 + 1).collect(),
        regions: BTreeSet::from([2]),
        speeds: BTreeMap::from([("Quick".to_string(), 20.0)]),
        looks: BTreeMap::new(),
        names: BTreeMap::new(),
    }
}

/// The map of [`opening`].
pub fn map(mines: f64) -> FreightMap {
    let land = Land {
        cols: COLS,
        rows: ROWS,
        heights: vec![10.0; COLS * ROWS],
        classes: vec![0; COLS * ROWS],
    };
    let cargo = |name: &str, price, express| Cargo {
        name: name.to_string(),
        price,
        factor: 0.1,
        from_year: 1800,
        offered: true,
        express,
    };
    let kind = |name: &str, industry, output, inputs| BuildingKind {
        name: name.to_string(),
        industry,
        port: false,
        special: Special::None,
        capacity: 0.0,
        cost: 0.0,
        upgradeable: false,
        recipes: vec![Recipe {
            output,
            inputs,
            years: (1800, 9999),
        }],
    };
    let at = |kind, place: WorldPoint| Placed {
        kind,
        x: place[0] / 92.0,
        z: place[1] / 92.0,
        size: 1,
        town: 0,
    };
    FreightMap {
        ground: Ground::new(&land).expect("ground"),
        cargo: vec![
            cargo("Ore", 30_000.0, false),
            cargo("Tools", 170_000.0, false),
            cargo("Mail", 80_000.0, true),
        ],
        kinds: vec![
            kind("Mine", true, Some((ORE, mines)), vec![]),
            kind("Town", false, None, vec![(ORE, 24.0)]),
            // No map has one until somebody builds it.
            BuildingKind {
                capacity: 6.0,
                cost: 400_000.0,
                ..kind("Smithy", true, Some((TOOLS, 1.0)), vec![(ORE, 1.0)])
            },
        ],
        buildings: vec![at(0, MINE_AT), at(1, TOWN_AT)],
        start_year: 1840,
        economy: 2,
        opening: Vec::new(),
    }
}

pub fn plain() -> Session {
    over(|_| 10.0)
}

/// [`plain`], with the ground as high as given at each column of the terrain.
pub fn over(height: impl Fn(usize) -> f32) -> Session {
    over_in(1840, height)
}

/// The same in a year.
pub fn over_in(year: u32, height: impl Fn(usize) -> f32) -> Session {
    let heights = (0..ROWS * COLS).map(|cell| height(cell % COLS)).collect();
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: ROWS,
            cols: COLS,
            heights,
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: TPM as u32,
        months: 2_000,
        seed: 0,
        company: CompanyRules {
            initial_cash: 1_000_000.0,
            ..CompanyRules::default()
        },
        policy: CompetitorPolicy::default(),
    };
    let place = |name: &str, at| Place {
        name: name.to_string(),
        at,
    };
    Session::from_map(world, year, rules)
        .and_then(|session| {
            session.with_places(vec![place("Pit", MINE_AT), place("Market", TOWN_AT)])
        })
        .expect("a map start")
}

pub fn order(session: &mut Session, order: SessionOrder) {
    session.apply(order).expect("applied");
}

/// Both stations and the line between them.
pub fn railway(session: &mut Session) {
    for at in [MINE_AT, TOWN_AT] {
        order(session, SessionOrder::BuildStation { at, heading: 0.0 });
    }
    let [_, ahead] = station_points(MINE_AT, 0.0);
    let [behind, _] = station_points(TOWN_AT, 0.0);
    let join = |station, point| Some(Join::Station { station, point });
    let path = BuildTrackPath {
        points: vec![ahead, behind],
        joins: [join(MINE, 1), join(TOWN, 0)],
    };
    order(session, SessionOrder::BuildTrackPath(path));
}

pub fn train(session: &mut Session, cars: usize, stops: &[usize]) {
    let buy = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); cars],
    };
    order(session, buy);
    let assign = SessionOrder::AssignSchedule {
        train: session.player_train_id(),
        stops: stops.to_vec(),
        dwell_ticks: 5,
    };
    order(session, assign);
}

/// A branch off the line, which clears the route as every build does.
pub fn branch(session: &Session) -> BuildTrackPath {
    let (at, join, way) = session.branch_toward(MINE, [1700.0, 2100.0])[0];
    let off = |along: f64, aside: f64| [at[0] + way[0] * along, at[1] + aside];
    BuildTrackPath {
        points: vec![at, off(100.0, 30.0), off(200.0, 100.0), off(300.0, 200.0)],
        joins: [Some(join), None],
    }
}
