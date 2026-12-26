//! Freight without a railway (#379): authored ground for each rule, then the
//! installation's maps, then a save of the original.

use std::path::{Path, PathBuf};

use engine::freight::{
    load, BuildingKind, Cargo, Freight, FreightMap, Ground, IndustryOwner, Land, Loaded, Placed,
    Recipe, Special, CELL_SIDE, WARM_UP_YEARS,
};

const ORE: usize = 0;
const TOOLS: usize = 1;
const FUEL: usize = 2;
const MAIL: usize = 3;

const MINE: usize = 0;
const WORKSHOP: usize = 1;
const TOWN: usize = 2;
const PORT: usize = 3;

fn cargo(name: &str, price: f32, express: bool) -> Cargo {
    Cargo {
        name: name.to_owned(),
        price,
        factor: 0.1,
        from_year: 1800,
        offered: true,
        express,
    }
}

fn kind(name: &str, industry: bool, capacity: f64, recipes: Vec<Recipe>) -> BuildingKind {
    BuildingKind {
        name: name.to_owned(),
        industry,
        port: false,
        special: Special::None,
        capacity,
        cost: 200_000.0,
        upgradeable: false,
        recipes,
    }
}

fn recipe(output: Option<(usize, f64)>, inputs: &[(usize, f64)]) -> Recipe {
    Recipe {
        output,
        inputs: inputs.to_vec(),
        years: (1800, 9999),
    }
}

/// Land of `cols × rows` coarse cells whose terrain cells are drawn from a
/// height and a shore class.
fn land(cols: usize, rows: usize, draw: impl Fn(usize, usize) -> (f32, u8)) -> Land {
    let (cols, rows) = (cols * CELL_SIDE, rows * CELL_SIDE);
    let cells = || (0..rows).flat_map(|row| (0..cols).map(move |col| (col, row)));
    Land {
        cols,
        rows,
        heights: cells().map(|(col, row)| draw(col, row).0).collect(),
        classes: cells().map(|(col, row)| draw(col, row).1).collect(),
    }
}

/// A building in the middle of a coarse cell.
fn at(kind: usize, col: usize, row: usize) -> Placed {
    let middle = |cell: usize| (cell * CELL_SIDE) as f64 + 2.0;
    Placed {
        kind,
        x: middle(col),
        z: middle(row),
        size: 1,
        town: 0,
    }
}

fn map(land: &Land, buildings: Vec<Placed>) -> FreightMap {
    FreightMap {
        ground: Ground::new(land).expect("ground"),
        cargo: vec![
            cargo("Ore", 30_000.0, false),
            cargo("Tools", 170_000.0, false),
            cargo("Fuel", 40_000.0, false),
            cargo("Mail", 80_000.0, true),
        ],
        kinds: vec![
            kind("Mine", true, 0.0, vec![recipe(Some((ORE, 12.0)), &[])]),
            kind(
                "Workshop",
                true,
                6.0,
                vec![
                    recipe(Some((TOOLS, 1.0)), &[(ORE, 1.0)]),
                    recipe(Some((TOOLS, 1.0)), &[(FUEL, 1.0)]),
                ],
            ),
            kind("Town", false, 0.0, vec![recipe(None, &[(ORE, 6.0)])]),
            BuildingKind {
                port: true,
                ..kind("Port", true, 0.0, vec![])
            },
        ],
        buildings,
        start_year: 1850,
        economy: 2,
        opening: Vec::new(),
    }
}

#[test]
fn the_freight_state_keeps_an_industrys_owner_and_its_old_codes() {
    let land = land(1, 1, |_, _| (0.0, 0));
    let map = map(
        &land,
        vec![at(MINE, 0, 0), at(WORKSHOP, 0, 0), at(PORT, 0, 0)],
    );
    let mut freight = Freight::new(map.clone(), 7, 0).unwrap();
    freight.keep_books();
    freight.set_owned(1, true);
    freight.set_industry_owner(2, IndustryOwner::Rival(u32::MAX));
    let state = freight.state();
    for (index, code) in [(0, 0), (1, 1), (2, u64::from(u32::MAX) + 2)] {
        assert!(state
            .lines()
            .any(|line| line.starts_with(&format!("books {index} {code} "))));
    }
    let resumed = Freight::resume(map, &state).unwrap();
    assert_eq!(resumed.industry_owner(0), Some(IndustryOwner::Unowned));
    assert_eq!(resumed.industry_owner(1), Some(IndustryOwner::Player));
    assert_eq!(
        resumed.industry_owner(2),
        Some(IndustryOwner::Rival(u32::MAX))
    );
    assert_eq!(resumed.state(), state);
}

fn flat(_: usize, _: usize) -> (f32, u8) {
    (10.0, 0)
}

/// The distances of the record's table, from the ground up.
#[test]
fn an_edge_costs_what_the_record_works_out() {
    let edge = |draw: &dyn Fn(usize, usize) -> (f32, u8)| {
        let ground = Ground::new(&land(7, 5, draw)).expect("ground");
        // From the middle of the map one cell east.
        ground.edge(2 * ground.cols + 3, 2).expect("an edge")
    };
    let climb = |step: f32| move |col: usize, _: usize| (col as f32 * step, 0);
    assert_eq!(edge(&flat), 602, "flat land");
    assert_eq!(edge(&climb(15.0)), 1103, "15 a terrain cell");
    assert_eq!(edge(&climb(30.0)), 2609, "30 a terrain cell");
    assert_eq!(
        edge(&|_, row| (0.0, if row == 8 { 2 } else { 0 })),
        215,
        "a river"
    );
    assert_eq!(
        edge(&|col, row| (0.0, if col == 13 && row < 10 { 2 } else { 0 })),
        806,
        "out of a river"
    );
    assert_eq!(edge(&|_, _| (0.0, 1)), 135, "open sea");
    let coast = |_: usize, row: usize| (0.0, u8::from(row >= 8));
    assert_eq!(edge(&coast), 86, "along a coast");
    assert!(Ground::new(&land(2, 2, flat)).unwrap().edge(0, 0).is_none());
    let mut uneven = land(2, 2, flat);
    uneven.cols -= 1;
    assert!(Ground::new(&uneven).is_none());
}

/// Months until the town at the far end has used a load of ore, and the
/// prices from the mine to it.
fn journey(draw: impl Fn(usize, usize) -> (f32, u8)) -> (u32, Vec<i32>) {
    let mut freight = Freight::new(
        map(&land(9, 3, draw), vec![at(MINE, 1, 1), at(TOWN, 7, 1)]),
        5,
        0,
    )
    .expect("freight");
    let mut months = 0;
    while freight.flow(ORE).used < 1.0 && months < 600 {
        freight.advance_month();
        months += 1;
    }
    for _ in 0..24 {
        freight.advance_month();
    }
    let row = freight.map().ground.cols;
    let prices = (1..=7).map(|col| freight.price(row + col, ORE)).collect();
    (months, prices)
}

#[test]
fn a_surplus_reaches_a_demand_sooner_by_river_than_over_a_ridge() {
    let (by_river, river) = journey(|_, row| (10.0, if row == 5 { 2 } else { 0 }));
    let (over_ridge, ridge) = journey(|col, _| {
        let up = 7 - (col as i32 - 18).unsigned_abs().min(7);
        (up as f32 * 60.0, 0)
    });
    assert!(by_river < over_ridge, "{by_river} and {over_ridge} months");
    // Dearest where it is wanted, and less with every step towards the mine.
    for prices in [&river, &ridge] {
        assert!(prices.is_sorted(), "{prices:?}");
        assert!(prices[0] < prices[6], "{prices:?}");
    }
    // The easier the way, the more of the far price the mine sees.
    assert!(river[0] > ridge[0], "{river:?} and {ridge:?}");
}

#[test]
fn goods_cross_a_shore_only_at_a_port() {
    // Two shores with a strait of two coarse cells between them.
    let strait = land(8, 3, |col, _| (0.0, u8::from((12..20).contains(&col))));
    let run = |ports: &[usize]| {
        let mut buildings = vec![at(MINE, 1, 1), at(TOWN, 6, 1)];
        buildings.extend(ports.iter().map(|&col| at(PORT, col, 1)));
        let mut freight = Freight::new(map(&strait, buildings), 5, 0).expect("freight");
        for _ in 0..60 {
            freight.advance_month();
        }
        freight
    };
    let afloat = |freight: &Freight| -> f64 {
        let ground = &freight.map().ground;
        (0..ground.cells())
            .filter(|&cell| ground.is_water(cell))
            .map(|cell| freight.stock(cell, ORE))
            .sum()
    };
    let without = run(&[]);
    assert_eq!((without.flow(ORE).used, afloat(&without)), (0.0, 0.0));
    let one = run(&[3]);
    assert!(afloat(&one) > 0.0 || one.flow(ORE).used == 0.0);
    assert_eq!(
        one.flow(ORE).used,
        0.0,
        "it cannot land without a second port"
    );
    let both = run(&[3, 5]);
    assert!(both.flow(ORE).used > 1.0, "{:?}", both.flow(ORE));
}

fn busy() -> FreightMap {
    let ground = land(12, 8, |col, row| {
        let high = ((col * 7 + row * 5) % 13) as f32;
        (high, if row == 17 { 2 } else { 0 })
    });
    let mut buildings = vec![at(WORKSHOP, 9, 4), at(TOWN, 5, 2), at(TOWN, 10, 6)];
    buildings.extend([at(MINE, 1, 1), at(MINE, 2, 6), at(MINE, 3, 4)]);
    map(&ground, buildings)
}

#[test]
fn stock_changes_only_by_what_is_made_used_and_wasted() {
    let mut freight = Freight::new(busy(), 3, 1).expect("freight");
    freight.warm_up();
    for _ in 0..48 {
        freight.advance_month();
    }
    for cargo in [ORE, TOOLS, FUEL] {
        let flow = freight.flow(cargo);
        let cells = freight.map().ground.cells();
        let stock: f64 = (0..cells).map(|cell| freight.stock(cell, cargo)).sum();
        let left = flow.made - flow.used - flow.wasted;
        assert!((stock - left).abs() < 1e-3, "{cargo}: {stock} and {left}");
    }
    let (ore, tools) = (freight.flow(ORE), freight.flow(TOOLS));
    assert!(
        ore.made > 100.0 && ore.used > 10.0 && ore.wasted > 0.0,
        "{ore:?}"
    );
    assert!(tools.made > 1.0, "{tools:?}");
    let mail = freight.price(0, MAIL);
    assert_eq!(
        (mail, freight.flow(MAIL).made),
        (80_000, 0.0),
        "mail is left alone"
    );
}

#[test]
fn the_same_seed_gives_the_same_state_and_a_stop_changes_nothing() {
    let days = 400;
    let run = |seed: u64, stop: Option<u32>| {
        let mut freight = Freight::new(busy(), seed, 1).expect("freight");
        for day in 0..days {
            if stop == Some(day) {
                let state = freight.state();
                freight = Freight::resume(busy(), &state).expect("resumed");
                assert_eq!(freight.state(), state);
            }
            freight.advance_day();
        }
        freight.state()
    };
    let whole = run(9, None);
    assert_eq!(run(9, None), whole);
    assert_ne!(run(10, None), whole);
    // In the warm-up, as it ends, and in a week of the game.
    for stop in [1, 100, 335, 336, 337, 390] {
        assert_eq!(run(9, Some(stop)), whole, "stopped on day {stop}");
    }
}

/// A station at the mine and one at the workshop, between which a train takes
/// ore once a month.
fn served(seed: u64) -> Freight {
    let mut freight = Freight::new(busy(), seed, 1).expect("freight");
    freight.warm_up();
    freight.open_stop(7, 5.5, 6.0).expect("a station");
    freight.open_stop(9, 38.0, 18.0).expect("a station");
    assert!(freight.open_stop(9, 5.0, 5.0).is_err(), "not twice");
    assert!(freight.open_stop(8, 500.0, 5.0).is_err(), "off the map");
    freight
}

fn haul(freight: &mut Freight) -> f32 {
    freight.reckon(7, 9, 4, u64::MAX);
    let loads = freight.take(7, 9, ORE, 1.0).loads;
    freight.bring(9, ORE, loads);
    loads
}

#[test]
fn a_long_run_in_one_go_is_the_same_as_in_small_steps_and_across_a_stop() {
    let run = |step: u64, stop: bool| {
        let mut freight = served(9);
        let mut hauled = 0.0;
        for month in 0..30 {
            hauled += haul(&mut freight);
            let mut quarter = month * 112;
            while quarter < (month + 1) * 112 {
                quarter = (quarter + step).min((month + 1) * 112);
                freight.advance_quarters(quarter);
            }
            if stop {
                let state = freight.state();
                freight = Freight::resume(busy(), &state).expect("resumed");
                assert_eq!(freight.state(), state);
            }
        }
        assert!(hauled > 5.0, "{hauled}");
        (freight.state(), freight.digest())
    };
    let whole = run(112, false);
    assert_eq!(run(1, false), whole);
    assert_eq!(run(5, false), whole);
    assert_eq!(run(112, true), whole);
    let mut other = served(9);
    let digest = other.digest();
    assert_eq!(served(9).digest(), digest);
    haul(&mut other);
    assert_ne!(other.digest(), digest);
}

/// The price at a station is held to where its cargo went for 24 months, and is free again on
/// one day, whether that is run in one go or day by day.
#[test]
fn a_price_that_is_free_again_does_not_hang_on_when_it_is_looked_at() {
    let run = |first: u64, step: u64, to_the_day: bool| {
        let mut freight = served(9);
        if to_the_day {
            freight.hold_to_the_day();
        }
        freight.advance_quarters(first);
        // Back from where it is dear to where it is cheap, which holds the dear price down.
        assert!(haul(&mut freight) > 0.0);
        assert!(freight.take(9, 7, ORE, 1.0).loads > 0.0);
        let mut quarter = first;
        while quarter < 27 * 112 {
            quarter = (quarter + step).min(27 * 112);
            freight.advance_quarters(quarter);
        }
        freight.digest()
    };
    for first in 0..56 {
        let whole = run(first, 112, true);
        for step in [1, 3, 4] {
            assert!(run(first, step, true) == whole, "from {first}, by {step}");
        }
    }
}

#[test]
fn a_small_station_sells_from_the_cells_within_a_cell_and_a_quarter() {
    let freight = served(9);
    let ground = &freight.map().ground;
    // It stands at (5.5, 6), in the cell (1, 1). It counts from the middle of
    // a quarter of the cell, (1.25, 1.75) in cells.
    let mut cells: Vec<(usize, usize)> = freight
        .stop_cells(7)
        .into_iter()
        .map(|cell| (cell % ground.cols, cell / ground.cols))
        .collect();
    assert_eq!(cells[0], (1, 1), "its own first");
    cells.sort_unstable();
    assert_eq!(cells, [(0, 1), (0, 2), (1, 1), (1, 2)]);
}

#[test]
fn a_line_draws_goods_from_farther_than_its_station_reaches() {
    // Two years on, the ore in the cells just out of the station's reach is
    // dearer where a train asks for more than there is.
    let price = |asked: bool| {
        let mut freight = served(9);
        for month in 1..=24 {
            if asked {
                haul(&mut freight);
            }
            freight.advance_quarters(month * 112);
        }
        let cols = freight.map().ground.cols;
        [(3, 1), (1, 3), (3, 3)].map(|(col, row)| freight.price(row * cols + col, ORE))
    };
    let (with, without) = (price(true), price(false));
    assert!(
        with.iter().sum::<i32>() > without.iter().sum(),
        "{with:?} {without:?}"
    );
}

#[test]
fn a_year_is_twelve_months_of_28_days_after_the_warm_up() {
    let mut freight = Freight::new(busy(), 9, 2).expect("freight");
    let date = |freight: &Freight| (freight.year(), freight.month(), freight.warming_up());
    assert_eq!(date(&freight), (1848, 1, true));
    freight.warm_up();
    assert_eq!(date(&freight), (1850, 1, false));
    for _ in 0..28 * 13 {
        freight.advance_day();
    }
    assert_eq!(date(&freight), (1851, 2, false));
}

/// The state after two years, the same on every platform.
#[test]
fn the_state_is_the_same_on_every_platform() {
    let mut freight = Freight::new(busy(), 9, 1).expect("freight");
    freight.warm_up();
    for _ in 0..12 {
        freight.advance_month();
    }
    let digest: String = rt3_kit::save::sha256(freight.state().as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        digest,
        "611d2ffbe119c66f1f0e0fb3aab241e4019b8999731d38c0a1031edbac377648"
    );
}

#[test]
fn a_state_of_another_map_or_cut_short_is_refused() {
    let mut freight = Freight::new(busy(), 9, 0).expect("freight");
    freight.advance_month();
    let state = freight.state();
    let lines: Vec<&str> = state.lines().collect();
    let refused = |map: FreightMap, state: &str| Freight::resume(map, state).is_err();
    assert!(refused(busy(), ""));
    assert!(refused(busy(), &lines[..lines.len() - 1].join("\n")));
    assert!(refused(
        busy(),
        &state.replacen("building 1", "building 9", 1)
    ));
    let mut later = busy();
    later.start_year += 1;
    assert!(refused(later, &state));
    let mut renamed = busy();
    renamed.cargo[ORE].name = "Coal".to_owned();
    assert!(refused(renamed, &state));
}

#[test]
fn a_map_the_model_cannot_hold_is_refused() {
    let refused = |change: &dyn Fn(&mut FreightMap)| {
        let mut map = busy();
        change(&mut map);
        Freight::new(map, 0, 0).is_err()
    };
    assert!(!refused(&|_| {}));
    assert!(refused(&|map| map.economy = 5));
    assert!(refused(&|map| map.cargo.clear()));
    assert!(refused(&|map| map.opening = vec![0; 3]));
    assert!(refused(&|map| map.buildings[0].x = -1.0));
    assert!(refused(&|map| map.buildings[0].kind = 99));
    assert!(refused(
        &|map| map.kinds[MINE].recipes[0].output = Some((40, 1.0))
    ));
}

/// Every input is asked for in full, though the recipes share the capacity
/// and one of them has nothing to work with.
#[test]
fn a_factory_asks_for_the_inputs_of_every_recipe() {
    let mut freight = Freight::new(map(&land(3, 3, flat), vec![]), 1, 0).expect("freight");
    freight.build(&at(WORKSHOP, 1, 1)).expect("built");
    let cell = 4;
    // Capacity 6 is half a run a month; the margin of either recipe is over
    // $50,000, and a new building asks for ten months.
    let near = |loads: f64, wanted: f64| (loads - wanted).abs() < 2e-3;
    assert!(near(freight.demand(cell, ORE), 5.0));
    assert!(near(freight.demand(cell, FUEL), 5.0));
    assert_eq!(freight.flow(TOOLS).made, 0.0, "nothing to work with");

    freight.add_stock(cell, ORE, 10.0);
    for _ in 0..7 {
        freight.advance_day();
    }
    let made = freight.flow(TOOLS).made;
    assert_eq!(made, 0.0, "the first building runs in the fourth week");
    for _ in 0..21 {
        freight.advance_day();
    }
    let made = freight.flow(TOOLS).made;
    // The recipe without fuel counts 0.2 and gives none of its share up.
    assert!(made > 0.2 && made <= 0.5, "{made}");
}

#[test]
fn a_factory_that_does_well_doubles_itself() {
    let mut start = map(&land(3, 3, flat), vec![]);
    start.kinds[WORKSHOP].upgradeable = true;
    // Someone to sell to.
    start.kinds[TOWN].recipes = vec![recipe(None, &[(TOOLS, 6.0)])];
    start.buildings = vec![at(TOWN, 1, 1)];
    let run = |fed: bool| {
        let mut freight = Freight::new(start.clone(), 1, 0).expect("freight");
        freight.build(&at(WORKSHOP, 1, 1)).expect("built");
        for _ in 0..240 {
            if fed {
                freight.add_stock(4, ORE, 12.0 - freight.stock(4, ORE));
            }
            freight.advance_month();
        }
        freight.upgrades()
    };
    assert_eq!((run(true), run(false)), (1, 0));
}

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the installation's freight");
    }
    home
}

fn read(home: &Path, map: &str) -> Loaded {
    load(&home.join("maps").join(format!("{map}.gmp")), home).unwrap_or_else(|e| panic!("{e}"))
}

/// Cells within a station's reach of a town: the prices there, in $1,000.
fn around(loaded: &Loaded, freight: &Freight, town: &str, cargo: &str) -> (i32, i32) {
    let cargo = loaded.cargo(cargo).expect("a cargo");
    let site = loaded
        .towns
        .iter()
        .find(|t| t.name == town)
        .expect("a town");
    let ground = &freight.map().ground;
    let near = |cell: &usize| {
        let (x, z) = ground.centre(*cell);
        (x - site.x).abs() <= 6.0 && (z - site.z).abs() <= 6.0 && !ground.is_water(*cell)
    };
    let prices: Vec<i32> = (0..ground.cells())
        .filter(near)
        .map(|cell| freight.price(cell, cargo) / 1000)
        .collect();
    let low = prices.iter().min().expect("cells");
    (*low, *prices.iter().max().expect("cells"))
}

#[test]
fn go_west_opens_with_the_prices_its_guide_shows() {
    let Some(home) = home() else { return };
    let loaded = read(&home, "Go West!");
    assert_eq!(loaded.missing, Vec::<String>::new());
    assert_eq!(loaded.map.start_year, 1840);
    // Seen at the opening: livestock $180 and iron $56 at Lowell, iron $73 at
    // Boston. A game draws its own industries, so the spread over 16 seeds is
    // in the evidence and two of them stand for it here.
    let holds = |freight: &Freight, town: &str, cargo: &str, seen: i32| {
        let (low, high) = around(&loaded, freight, town, cargo);
        low - 2 <= seen && seen <= high + 2
    };
    let mut met = [false; 3];
    for seed in [4, 8] {
        let freight = loaded.open(seed).expect("open");
        met[0] |= holds(&freight, "Lowell", "Livestock", 180);
        met[1] |= holds(&freight, "Lowell", "Iron", 56);
        met[2] |= holds(&freight, "Boston", "Iron", 73);
        let buildings = freight.map().buildings.len();
        assert!((340..=480).contains(&buildings), "{buildings} buildings");
        // Cheap where they are made and dearer than the base where wanted.
        let logs = loaded.cargo("Logs").unwrap();
        let ground = &freight.map().ground;
        let prices = (0..ground.cells())
            .filter(|&cell| !ground.is_water(cell))
            .map(|cell| freight.price(cell, logs));
        let (low, high) = prices.fold((i32::MAX, 0), |(low, high), p| (low.min(p), high.max(p)));
        assert!(low < 5_000 && high > 45_000, "{low} to {high}");
    }
    assert_eq!(met, [true; 3]);
}

#[test]
fn germantown_opens_with_freight_in_place() {
    let Some(home) = home() else { return };
    let loaded = read(&home, "Germantown");
    assert_eq!(loaded.map.start_year, 1850);
    let clock = std::time::Instant::now();
    let freight = loaded.open(1).expect("open");
    eprintln!("Germantown opens in {:?}", clock.elapsed());
    let livestock = loaded.cargo("Livestock").unwrap();
    let ground = &freight.map().ground;
    let mut prices: Vec<i32> = (0..ground.cells())
        .filter(|&cell| !ground.is_water(cell))
        .map(|cell| freight.price(cell, livestock))
        .collect();
    prices.sort_unstable();
    // The guide's pointer reads $114 at one place.
    let middle = prices[prices.len() / 4]..=prices[prices.len() * 3 / 4];
    assert!(middle.contains(&114_000), "{middle:?}");
    assert!(freight.flow(livestock).used > 1.0);
    // What only its warehouses and ports bring in is on the map.
    for name in ["Sugar", "Cotton"] {
        assert!(freight.is_traded(loaded.cargo(name).unwrap()), "{name}");
    }
}

/// The save was made as *British Isles* opened, so its cells hold what the
/// original's own warm-up left (`RT3_CONTROL_SAVE`).
#[test]
fn three_years_leave_what_the_original_left() {
    let (Some(home), Some(save)) = (home(), std::env::var_os("RT3_CONTROL_SAVE")) else {
        eprintln!("RT3_CONTROL_SAVE unset; skipping the comparison with the original");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let save = root.join(save);
    let saved = load(&save, &home).unwrap_or_else(|e| panic!("{e}"));
    let mut start = read(&home, "British Isles").map;
    start.buildings = saved.map.buildings.clone();
    assert_eq!(start.buildings.len(), 520);
    let mut freight = Freight::new(start, 1, WARM_UP_YEARS).expect("freight");
    freight.warm_up();

    let bytes = std::fs::read(&save).unwrap();
    let grid = rt3_kit::terrain::read_framed(&bytes).unwrap();
    let cells = rt3_kit::tiles::read(&bytes, &grid).unwrap().records;
    let mut compared = 0;
    for (index, cargo) in freight.map().cargo.iter().enumerate() {
        if cargo.express || !freight.is_traded(index) {
            continue;
        }
        let mut off: Vec<f64> = cells
            .iter()
            .enumerate()
            .map(|(cell, saved)| {
                let theirs = i32::from(saved.first_u16[index + 1]) * 16;
                f64::from((theirs - freight.price(cell, index)).abs()) / f64::from(cargo.price)
            })
            .collect();
        off.sort_by(f64::total_cmp);
        let (middle, most) = (off[off.len() / 2], off[off.len() * 9 / 10]);
        assert!(
            middle < 0.06 && most < 0.25,
            "{}: {middle} {most}",
            cargo.name
        );
        let theirs: f64 = cells
            .iter()
            .map(|cell| f64::from(cell.second_u16[index + 1]) / 1024.0)
            .sum();
        let ours: f64 = (0..cells.len())
            .map(|cell| freight.demand(cell, index))
            .sum();
        assert!(
            (ours / theirs - 1.0).abs() < 0.05,
            "{}: {ours} {theirs}",
            cargo.name
        );
        compared += 1;
    }
    assert_eq!(compared, 16);
}
