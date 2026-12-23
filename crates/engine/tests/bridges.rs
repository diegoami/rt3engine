//! Bridges over water (#377): what a path over water becomes, what it costs,
//! how high its rails lie, and where the route search takes one. The map has
//! no file: land at height 20 with water in whole columns of cells.

use engine::bridge::{bridges, grades, raised, BridgeKind, Raised};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::prices::Prices;
use engine::route::find_route;
use engine::session::{Refusal, Session, SessionOrder, SessionRules};
use engine::track::{
    path_length, BuildTrackPath, Join, OpenWater, Refusal as Track, StationRefusal, WorldPoint,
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
