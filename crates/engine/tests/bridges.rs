//! Bridges over water (#377): what a path over water becomes, what it costs,
//! how high its rails lie, and where the route search takes one. The map has
//! no file: land at height 20 with water in whole columns of cells.

use engine::bridge::{bridges, grades, raised, BridgeKind, Raised};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::prices::Prices;
use engine::route::find_route;
use engine::session::{Refusal, Session, SessionOrder, SessionRules};
use engine::track::{
    path_length, BuildTrackPath, Join, OpenWater, Refusal as Track, Rivers, StationRefusal,
    WorldPoint,
};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

const ROWS: usize = 60;
const COLS: usize = 60;
const CELL: f64 = 92.0;

/// A map whose height at `(row, col)` is 0 where `wet` says so.
fn map(year: u32, wet: impl Fn(usize, usize) -> bool) -> Session {
    let heights: Vec<f32> = (0..ROWS * COLS)
        .map(|index| match wet(index / COLS, index % COLS) {
            true => 0.0,
            false => 20.0,
        })
        .collect();
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: ROWS,
            cols: COLS,
            zero_cells: heights.iter().filter(|height| **height == 0.0).count(),
            heights,
            nan_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 240,
        seed: 1,
        company: CompanyRules {
            initial_cash: 5_000_000.0,
            ..CompanyRules::default()
        },
        policy: CompetitorPolicy::default(),
    };
    Session::from_map(world, year, rules)
        .unwrap()
        .with_prices(Prices::new(50_000.0, Vec::new()))
        .unwrap()
}

/// A game with bridges over open water that is `cells` cells wide, from x =
/// 20 cells on, over the whole height of the map.
fn sea(year: u32, cells: usize) -> Session {
    map(year, |_, col| (21..20 + cells).contains(&col))
        .with_bridges(OpenWater::everywhere())
        .unwrap()
}

fn lay(points: Vec<WorldPoint>) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points,
        joins: [None, None],
    })
}

/// A path over the sea whose stretch over water is `width` long, which slants
/// as far as it must.
fn over(cells: usize, width: f64) -> Vec<WorldPoint> {
    let across = cells as f64 * CELL;
    let slant = (width * width - across * across).max(0.0).sqrt() / across;
    let at = |x: f64| [x, 1000.0 + (x - 1000.0) * slant];
    vec![at(1000.0), at(3500.0)]
}

fn kinds(session: &Session, points: &[WorldPoint]) -> Vec<(BridgeKind, i64)> {
    bridges(points, &session.track_world())
        .iter()
        .map(|bridge| (bridge.kind, bridge.length().round() as i64))
        .collect()
}

#[test]
fn open_water_wider_than_twenty_pieces_takes_a_suspension_bridge() {
    let wide = sea(1900, 7);
    assert_eq!(kinds(&wide, &over(7, 665.0)), [(BridgeKind::Wood, 665)]);
    assert_eq!(
        kinds(&wide, &over(7, 667.0)),
        [(BridgeKind::Suspension, 667)]
    );
    // A river of any width is crossed on wood.
    let river = map(1850, |_, col| (21..32).contains(&col))
        .with_bridges(OpenWater::new(vec![false; ROWS * COLS], COLS).unwrap())
        .unwrap();
    assert_eq!(
        kinds(&river, &[[1000.0, 1000.0], [3500.0, 1000.0]]),
        [(BridgeKind::Wood, 12 * 92)]
    );
    // Its banks are where the ground goes under.
    let found = bridges(&over(7, 644.0), &wide.track_world());
    assert_eq!(found[0].banks, [[1840.0, 1000.0], [2484.0, 1000.0]]);
}

#[test]
fn a_path_that_only_cuts_a_wet_corner_is_no_bridge() {
    // One wet point at (30, 30) makes a hexagon of wet triangles about it.
    let session = map(1900, |row, col| (row, col) == (30, 30))
        .with_bridges(OpenWater::everywhere())
        .unwrap();
    let across = |z: f64| [[2000.0, z], [3500.0, z]];
    assert_eq!(kinds(&session, &across(30.0 * CELL)).len(), 1);
    // Aslant past its farthest corner, at (31, 31): 26 units of water.
    let corner = [[41.8, 20.0], [21.8, 40.0]].map(|at| at.map(|cells: f64| cells * CELL));
    assert!(kinds(&session, &corner).is_empty());
    assert!(raised(&corner, &session.track_world()).is_empty());
    assert_eq!(session.track_cost(&corner), 70.0 * path_length(&corner));
}

#[test]
fn open_water_waits_for_1895() {
    let mut early = sea(1894, 8);
    let wide = over(8, 736.0);
    let before = early.state_digest();
    let refused = early.apply(lay(wide.clone()));
    let Err(Refusal::Track(Track::OpenWater { length, year })) = refused else {
        panic!("{refused:?}");
    };
    assert!((length - 736.0).abs() < 1e-6);
    assert_eq!(year, 1894);
    assert_eq!(early.state_digest(), before, "a refusal changes nothing");
    // The year turns, and it is built.
    early.step_ticks(12 * 30);
    assert_eq!(early.date().unwrap().year, 1895);
    early.apply(lay(wide)).expect("1895");
    // A narrow one waits as well; a river does not.
    let narrow = over(7, 644.0);
    let refused = sea(1830, 7).apply(lay(narrow.clone()));
    assert!(matches!(
        refused,
        Err(Refusal::Track(Track::OpenWater { .. }))
    ));
    let mut river = map(1830, |_, col| (21..27).contains(&col))
        .with_bridges(OpenWater::new(vec![false; ROWS * COLS], COLS).unwrap())
        .unwrap();
    river.apply(lay(narrow)).expect("wood");
}

#[test]
fn a_bridge_costs_its_own_price_and_undo_pays_it_back() {
    for (cells, width, price) in [(7, 644.0, 150.0), (8, 736.0, 601.0)] {
        let mut session = sea(1900, cells);
        let points = over(cells, width);
        let cost = 70.0 * (path_length(&points) - width) + price * width;
        assert!((session.track_cost(&points) - cost).abs() < 1e-6);
        session.apply(lay(points)).unwrap();
        assert!((session.player().cash - (5_000_000.0 - cost)).abs() < 1e-6);
        assert!((session.assets().track - cost).abs() < 1e-6);
        assert!((session.assets().book_value() - 5_000_000.0).abs() < 1e-6);
        session.apply(SessionOrder::RemoveLastBuild).unwrap();
        assert!((session.player().cash - 5_000_000.0).abs() < 1e-6);
        assert_eq!(session.assets().track, 0.0);
    }
}

#[test]
fn a_game_with_bridges_replays_and_differs_from_one_without() {
    let mut played = sea(1893, 8);
    assert!(played.apply(lay(over(8, 736.0))).is_err());
    played.step_ticks(24 * 30 + 7);
    played.apply(lay(over(8, 736.0))).unwrap();
    played.step_ticks(50);
    let again = Session::replay(sea(1893, 8), played.orders(), played.tick()).unwrap();
    assert_eq!(again.state_digest(), played.state_digest());
    let without = map(1893, |_, col| (21..28).contains(&col));
    assert_ne!(sea(1893, 8).state_digest(), without.state_digest());
    // Which water is open is a part of the start.
    let river = map(1893, |_, col| (21..28).contains(&col))
        .with_bridges(OpenWater::new(vec![false; ROWS * COLS], COLS).unwrap())
        .unwrap();
    assert_ne!(sea(1893, 8).state_digest(), river.state_digest());
    // Bridges are a boot input: not after an order.
    assert!(played.with_bridges(OpenWater::everywhere()).is_none());
}

fn deck(raised: &[Raised]) -> &Raised {
    let mut decks = raised.iter().filter(|one| one.bridge.is_some());
    let deck = decks.next().expect("a deck");
    assert!(decks.next().is_none());
    deck
}

#[test]
fn the_deck_is_level_and_the_ramps_lead_down_to_the_ground() {
    for (cells, height) in [(3, 40.0), (7, 40.0), (9, 120.0)] {
        let session = sea(1900, cells);
        let world = session.track_world();
        let points = over(cells, 0.0);
        let found = raised(&points, &world);
        assert_eq!(found.len(), 3, "a ramp, a deck and a ramp");
        let deck = deck(&found);
        assert!(deck.points.iter().all(|point| point.height == height));
        // It reaches over both banks, by whole models.
        let bridge = bridges(&points, &world)[0];
        assert!(deck.from() <= bridge.from && deck.to() >= bridge.to);
        let pairs = (deck.to() - deck.from()) / 66.6;
        assert!((pairs - pairs.round()).abs() < 1e-6 && pairs >= 2.0);
        // The ramps touch the ground and the deck, and fall 5 a piece.
        let (up, down) = (&found[0].points, &found[2].points);
        assert_eq!((up[0].height, up[up.len() - 1].height), (20.0, height));
        assert_eq!(
            (down[0].height, down[down.len() - 1].height),
            (height, 20.0)
        );
        let steepest = grades(&points, &found, &world)[0];
        assert!((steepest - 5.0 / 33.3).abs() < 0.01, "{steepest}");
    }
}

#[test]
fn a_deck_is_lower_where_the_path_has_no_room_for_a_ramp() {
    let session = sea(1900, 9);
    let world = session.track_world();
    // The path begins 60 units before the water.
    let points = vec![[1780.0, 1000.0], [3500.0, 1000.0]];
    let found = raised(&points, &world);
    let level = deck(&found).points[0].height;
    assert!((20.0..60.0).contains(&level), "{level}");
    let steepest = grades(&points, &found, &world)[0];
    assert!(steepest <= 8.75 / 33.3 + 0.01, "{steepest}");
}

#[test]
fn nothing_stands_on_or_branches_off_a_ramp() {
    let mut session = sea(1900, 7);
    session.apply(lay(over(7, 644.0))).unwrap();
    let foot = [1750.0, 1000.0];
    assert!(matches!(
        session.check_station_on_track(0, foot, false),
        Err(StationRefusal::TrackRaised)
    ));
    let branch = |at: WorldPoint| {
        SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![at, [at[0] - 300.0, at[1] + 100.0]],
            joins: [Some(Join::Branch { path: 0 }), None],
        })
    };
    assert!(matches!(
        session.apply(branch(foot)),
        Err(Refusal::Track(Track::JunctionUnsupported { .. }))
    ));
    session.apply(branch([1400.0, 1000.0])).expect("the ground");
}

const WEST: WorldPoint = [1000.0, 2000.0];
const EAST: WorldPoint = [4000.0, 2000.0];

#[test]
fn a_route_goes_round_a_lake_where_that_is_cheaper() {
    // 5 cells of water, 3 rows high: a detour of a few cells.
    let lake = |row: usize, col: usize| (20..24).contains(&col) && (20..23).contains(&row);
    let session = map(1900, lake)
        .with_bridges(OpenWater::everywhere())
        .unwrap();
    let route = find_route(&session.track_world(), WEST, EAST).unwrap();
    assert!(kinds(&session, &route.points).is_empty());
    let without = map(1900, lake);
    assert_eq!(
        find_route(&without.track_world(), WEST, EAST),
        Some(route),
        "the way it was"
    );
}

#[test]
fn a_route_crosses_a_long_lake_where_the_way_round_costs_more() {
    // 3 cells wide and 38 rows high.
    let lake = |row: usize, col: usize| (20..22).contains(&col) && (2..40).contains(&row);
    let session = map(1900, lake)
        .with_bridges(OpenWater::everywhere())
        .unwrap();
    let route = find_route(&session.track_world(), WEST, EAST).unwrap();
    assert_eq!(kinds(&session, &route.points), [(BridgeKind::Wood, 276)]);
    let without = map(1900, lake);
    let round = find_route(&without.track_world(), WEST, EAST).unwrap();
    assert!(session.track_cost(&route.points) < session.track_cost(&round.points));
}

#[test]
fn a_route_with_no_way_by_land_takes_a_bridge_of_its_year() {
    // Water from end to end, 9 cells wide but for a strait of 4 to the north.
    let strait = |row: usize, col: usize| match row {
        40..45 => (23..26).contains(&col),
        _ => (21..29).contains(&col),
    };
    let game = |year: u32| {
        map(year, strait)
            .with_bridges(OpenWater::everywhere())
            .unwrap()
    };
    let mut session = game(1900);
    let route = find_route(&session.track_world(), WEST, EAST).expect("the strait");
    let found = kinds(&session, &route.points);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, BridgeKind::Wood, "{found:?}");
    session.apply(lay(route.points)).expect("as it was found");
    // Before 1895 not even the strait is crossed.
    assert!(find_route(&game(1894).track_world(), WEST, EAST).is_none());
    assert!(find_route(&sea(1894, 9).track_world(), WEST, EAST).is_none());
    let mut later = sea(1895, 9);
    let route = find_route(&later.track_world(), WEST, EAST).expect("suspension");
    assert_eq!(
        kinds(&later, &route.points),
        [(BridgeKind::Suspension, 828)]
    );
    later.apply(lay(route.points)).expect("as it was found");
}

/// Land at 20 with a lake in columns 20 to 23 and a river in column 40, both as high, which
/// only the map's own table shows. By the first version of the rules, and by the second,
/// where the table is what water is (#613).
fn lake_and_river(year: u32, by_table: bool) -> Session {
    let in_lake = |col: usize| (20..24).contains(&col);
    let open = (0..ROWS * COLS).map(|cell| in_lake(cell % COLS)).collect();
    let table = (0..ROWS * COLS).map(|cell| [in_lake(cell % COLS), cell % COLS == 40]);
    // Low ground at the sea's level in the last rows, which the table does not call water.
    let session = map(year, |row, _| row >= 50)
        .with_bridges(OpenWater::new(open, COLS).unwrap())
        .unwrap();
    let table = Rivers::new(table.collect(), COLS).unwrap();
    if by_table {
        session.with_water_by_table(table).unwrap()
    } else {
        session.with_rivers(table).unwrap()
    }
}

fn cells(points: &[[f64; 2]]) -> Vec<WorldPoint> {
    points.iter().map(|at| at.map(|part| part * CELL)).collect()
}

#[test]
fn a_lake_and_a_river_above_the_sea_are_water_by_the_maps_table() {
    let lake = cells(&[[15.0, 10.5], [30.0, 10.5]]);
    let river = cells(&[[35.0, 10.5], [45.0, 10.5]]);
    let before = lake_and_river(1850, false);
    let now = lake_and_river(1850, true);
    // Before, both were land: no bridge, the price of the ground, and no refusal.
    for path in [&lake, &river] {
        assert!(kinds(&before, path).is_empty());
        assert_eq!(before.track_cost(path), 70.0 * path_length(path));
        assert!(before.clone().apply(lay(path.clone())).is_ok());
    }
    // The river takes a bridge of wood at any time.
    assert_eq!(kinds(&now, &river), [(BridgeKind::Wood, 92)]);
    assert!(now.track_cost(&river) > before.track_cost(&river));
    assert!(now.clone().apply(lay(river.clone())).is_ok());
    // The lake is open water, which waits for 1895.
    let refused = now.clone().apply(lay(lake.clone()));
    let Err(Refusal::Track(Track::OpenWater { length, year })) = refused else {
        panic!("{refused:?}");
    };
    assert!((length - 4.0 * CELL).abs() < 1e-6 && year == 1850);
    assert!(lake_and_river(1895, true).apply(lay(lake)).is_ok());
    // Neither end of a path lies in either.
    for (from, to, point) in [(22.0, 30.0, 0), (30.0, 40.5, 1)] {
        let path = cells(&[[from, 10.5], [to, 10.5]]);
        let refused = now.clone().apply(lay(path));
        assert_eq!(refused, Err(Refusal::Track(Track::InWater { point })));
    }
    // Low ground that the table does not call water is dry.
    let low = cells(&[[30.0, 52.5], [35.0, 52.5]]);
    assert!(before.clone().apply(lay(low.clone())).is_err());
    assert!(now.clone().apply(lay(low)).is_ok());
}

#[test]
fn a_station_keeps_off_the_shore_of_a_lake_and_the_track_of_one_off_a_river() {
    let stands = |session: &Session, x: f64, heading: f64| {
        let at = [x, 10.5].map(|part| part * CELL);
        session.check_trackside_station(at, heading)
    };
    let turned = std::f64::consts::FRAC_PI_2;
    let before = lake_and_river(1850, false);
    let now = lake_and_river(1850, true);
    // The lake ends at 24. The building reaches 0.34 cells to either side of its middle, so
    // it lies in column 24 or beside it, or in the next.
    for x in [24.5, 25.5] {
        assert_eq!(stands(&before, x, turned), Ok(()));
    }
    assert_eq!(stands(&now, 24.5, turned), Err(StationRefusal::InWater));
    assert_eq!(stands(&now, 25.5, turned), Ok(()));
    // Its own track runs 1.3 cells to either side along x, over the river at 40 to 41.
    assert_eq!(stands(&before, 39.0, 0.0), Ok(()));
    assert_eq!(stands(&now, 39.0, 0.0), Err(StationRefusal::InWater));
    assert_eq!(stands(&now, 38.0, 0.0), Ok(()));
}

#[test]
fn a_route_goes_round_a_lake_before_1895() {
    // Water in columns 20 to 23 but for a gap in rows 40 to 44.
    let gap = |row: usize| (40..45).contains(&row);
    let wet = |cell: usize| (20..24).contains(&(cell % COLS)) && !gap(cell / COLS);
    let table = (0..ROWS * COLS).map(|cell| [wet(cell), false]).collect();
    let session = map(1850, |_, _| false)
        .with_bridges(OpenWater::new((0..ROWS * COLS).map(wet).collect(), COLS).unwrap())
        .and_then(|session| session.with_water_by_table(Rivers::new(table, COLS)?))
        .unwrap();
    let ends = [[10.0, 20.0], [34.0, 20.0]].map(|at| at.map(|part| part * CELL));
    let route = find_route(&session.track_world(), ends[0], ends[1]).expect("a way round");
    let reaches = |at: &WorldPoint| at[1] >= 40.0 * CELL;
    assert!(route.points.iter().any(reaches), "{:?}", route.points);
}
