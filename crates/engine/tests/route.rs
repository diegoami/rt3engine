//! The declared route search (milestone 10, claim C6, #283) on a synthetic
//! map: around a lake and a building, over a ridge only where it must, and
//! accepted by the session as a path between two built stations, steepness
//! and all.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::route::find_route;
use engine::session::{Place, Session, SessionOrder, SessionRules, BUILT_STATION_BASE};
use engine::track::{
    grade_band, station_points, BuildTrackPath, Footprint, GradeBand, Join, Provenance, TrackSite,
    TrackWorld, WorldPoint, RED_GRADE,
};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

const ROWS: usize = 40;
const COLS: usize = 60;

/// Land at height 10, a lake (height 0) over columns 20 to 22 and rows 5 to
/// 30, and a ridge at columns 40 to 41 that rises 60 units over the
/// columns, all rows.
fn world(ridge: bool) -> World {
    let mut heights = vec![10.0_f32; ROWS * COLS];
    for row in 5..=30 {
        for col in 20..=22 {
            heights[row * COLS + col] = 0.0;
        }
    }
    if ridge {
        for row in 0..ROWS {
            heights[row * COLS + 40] = 40.0;
            heights[row * COLS + 41] = 70.0;
            heights[row * COLS + 42] = 40.0;
        }
    }
    World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: ROWS,
            cols: COLS,
            heights,
            nan_cells: 0,
            zero_cells: 78,
        },
        city_records: 0,
        building_records: 1,
        cargo: Vec::new(),
    }
}

fn session(ridge: bool) -> Session {
    // A building on the straight line between the stations, before the lake.
    let site = TrackSite {
        footprints: vec![Footprint {
            slot: 1,
            building_type: "House".to_string(),
            provenance: Provenance::Declared,
            polygon: engine::site::rectangle([1800.0, 1750.0], 0.0, [100.0, 100.0]),
        }],
        stations: Vec::new(),
    };
    Session::from_map(
        world(ridge),
        1840,
        SessionRules {
            ticks_per_month: 30,
            months: 12,
            seed: 0,
            company: CompanyRules::default(),
            policy: CompetitorPolicy::default(),
        },
    )
    .unwrap()
    .with_track_site(site)
    .unwrap()
    .with_places(vec![Place {
        name: "Nowhere".to_string(),
        at: [0.0, 0.0],
    }])
    .unwrap()
}

const A: WorldPoint = [800.0, 1750.0];
const B: WorldPoint = [4500.0, 1750.0];

#[test]
fn the_route_goes_round_the_lake_and_the_building_and_the_session_accepts_it() {
    let mut session = session(false);
    session
        .apply(SessionOrder::BuildStation {
            at: A,
            heading: 0.0,
        })
        .unwrap();
    session
        .apply(SessionOrder::BuildStation {
            at: B,
            heading: 0.0,
        })
        .unwrap();
    let [_, from] = station_points(A, 0.0);
    let [to, _] = station_points(B, 0.0);
    let route = find_route(&session.track_world(), from, to).expect("a route");
    assert_eq!(route.points[0], from);
    assert_eq!(*route.points.last().unwrap(), to);
    // Longer than the straight line, which the lake and the house block.
    let straight = engine::track::distance(from, to);
    assert!(route.length > straight, "{} {}", route.length, straight);
    assert!(route.length < 1.3 * straight);
    // Flat land: green.
    assert_eq!(route.steepest_grade, 0.0);
    // No vertex in water, none off the map.
    for point in &route.points {
        assert!(!session.track_world().is_water(*point), "{point:?}");
        assert!(session.track_world().inside_map(*point));
    }
    // The session judges it as any path.
    session
        .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: route.points.clone(),
            joins: [
                Some(Join::Station {
                    station: BUILT_STATION_BASE,
                    point: 1,
                }),
                Some(Join::Station {
                    station: BUILT_STATION_BASE + 1,
                    point: 0,
                }),
            ],
        }))
        .expect("the session accepts the found route");
}

#[test]
fn a_ridge_across_the_whole_map_is_crossed_and_its_grade_is_banded_red() {
    let mut session = session(true);
    for at in [A, B] {
        session
            .apply(SessionOrder::BuildStation { at, heading: 0.0 })
            .unwrap();
    }
    let [_, from] = station_points(A, 0.0);
    let [to, _] = station_points(B, 0.0);
    let route = find_route(&session.track_world(), from, to).expect("a route over the ridge");
    assert!(route.steepest_grade > RED_GRADE, "{}", route.steepest_grade);
    assert_eq!(grade_band(route.steepest_grade), GradeBand::Red);
    // M9 refused every such path; now the session takes it.
    session
        .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: route.points,
            joins: [
                Some(Join::Station {
                    station: BUILT_STATION_BASE,
                    point: 1,
                }),
                Some(Join::Station {
                    station: BUILT_STATION_BASE + 1,
                    point: 0,
                }),
            ],
        }))
        .expect("a steep path is accepted");
}

#[test]
fn a_walled_in_start_has_no_route() {
    let session = session(false);
    // The point is inside the lake: nothing around it is land.
    let from = [21.0 * 92.0, 15.0 * 92.0];
    assert!(find_route(&session.track_world(), from, [4500.0, 1750.0]).is_none());
}
