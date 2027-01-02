//! The declared route search (milestone 10, claim C6, #283) on a synthetic
//! map: around a lake and a building, over a ridge only where it must, and
//! accepted by the session as a path between two built stations, steepness
//! and all.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::route::find_route;
use engine::session::{Place, Session, SessionOrder, SessionRules, BUILT_STATION_BASE};
use engine::track::{
    grade_band, station_points, BuildTrackPath, Footprint, GradeBand, Join, Provenance, TrackSite,
    TrackWorld, WorldPoint, EASY_GRADE,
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
fn a_ridge_across_the_whole_map_is_crossed_and_its_grade_is_banded_yellow() {
    let mut session = session(true);
    for at in [A, B] {
        session
            .apply(SessionOrder::BuildStation { at, heading: 0.0 })
            .unwrap();
    }
    let [_, from] = station_points(A, 0.0);
    let [to, _] = station_points(B, 0.0);
    let route = find_route(&session.track_world(), from, to).expect("a route over the ridge");
    assert!(
        route.steepest_grade > EASY_GRADE,
        "{}",
        route.steepest_grade
    );
    assert_eq!(grade_band(route.steepest_grade), GradeBand::Yellow);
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

/// A flat 40 × 40 map with no water and no building.
fn flat() -> Session {
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 40,
            cols: 40,
            heights: vec![10.0_f32; 40 * 40],
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    Session::from_map(
        world,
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
    .with_track_site(TrackSite::default())
    .unwrap()
}

/// Two stations on the flat map, the route the search finds from the
/// first station's ahead point to the second's behind point, and what the
/// session says of that route as a path. `None` when the second station
/// cannot be built there; `Some(None)` when the search finds no route.
fn routed(a: WorldPoint, b: WorldPoint, heading: f64) -> Option<Option<Result<(), String>>> {
    let mut session = flat();
    session
        .apply(SessionOrder::BuildStation {
            at: a,
            heading: 0.0,
        })
        .expect("the first station");
    if session
        .apply(SessionOrder::BuildStation { at: b, heading })
        .is_err()
    {
        return None;
    }
    let [_, from] = station_points(a, 0.0);
    let [to, _] = station_points(b, heading);
    let route = find_route(&session.track_world(), from, to)?;
    Some(Some(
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
            .map_err(|refusal| format!("{refusal:?}")),
    ))
}

/// The route search never returns a path whose last turn the session
/// refuses as `TooSharp` (#323): the pair from the milestone review, whose
/// last vertex turned 46.52°.
#[test]
fn a_route_never_ends_in_a_turn_the_session_refuses() {
    for heading in [std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_4] {
        let verdict = routed([1000.0, 1000.0], [1300.0, 880.0], heading)
            .expect("the second station is legal")
            .expect("a route between the stations");
        assert_eq!(verdict, Ok(()), "heading {heading}");
    }
}

/// Every route the search returns, over a sweep of second stations and
/// headings on the flat map, is accepted by the session as a path.
#[test]
fn every_route_the_search_returns_is_accepted_by_the_session() {
    let (mut routes, mut none, mut skipped) = (0, 0, 0);
    for step in 0..8 {
        let heading = f64::from(step) * std::f64::consts::FRAC_PI_4;
        for ix in 0..9 {
            for iz in 0..10 {
                let b = [900.0 + 100.0 * f64::from(ix), 600.0 + 100.0 * f64::from(iz)];
                match routed([1000.0, 1000.0], b, heading) {
                    Some(Some(Ok(()))) => routes += 1,
                    Some(Some(Err(refusal))) => panic!("{b:?} heading {heading}: {refusal}"),
                    Some(None) => none += 1,
                    None => skipped += 1,
                }
            }
        }
    }
    assert!(
        routes > 600,
        "{routes} routes, {none} without one, {skipped} skipped"
    );
}

/// The search turns by an eighth of a circle, the most the rules allow, from
/// wherever a station's track begins. Rounding must not make that too much
/// (#374: a line in *Eastern Canada* was refused at 45.000000000005 degrees).
#[test]
fn a_lattice_corner_is_not_too_sharp_by_rounding() {
    use engine::track::{turn_degrees, validate_prefix, MAX_TURN_DEGREES};
    let session = session(false);
    let world = session.track_world();
    let mut over = 0;
    for step in 0..400 {
        let from = [
            2600.0 + f64::from(step) * 0.324_855_062_65,
            1500.0 + f64::from(step) * 0.725_663_290_72,
        ];
        // The curves that round a corner off work out their own vertices.
        let turned = |angle: f64, at: [f64; 2]| {
            let angle = (f64::from(step) * 7.0 + angle).to_radians();
            [at[0] + 92.0 * angle.cos(), at[1] + 92.0 * angle.sin()]
        };
        let middle = turned(0.0, from);
        let points = [from, middle, turned(45.0, middle)];
        over += usize::from(turn_degrees(points[0], points[1], points[2]) > MAX_TURN_DEGREES);
        assert_eq!(validate_prefix(&points, &world), Ok(()), "{points:?}");
    }
    assert!(over > 0, "the rounding is met");
}

#[test]
fn one_search_finds_the_ways_to_several_places() {
    use engine::route::{find_route_within, find_routes_to, Bounds, Lines};
    let session = session(true);
    let world = session.track_world();
    let from = (A, Some([1.0, 0.0]));
    // Three places near each other, one on the lake and one far behind them.
    let near = [[4400.0, 1700.0], [4500.0, 1750.0], [4450.0, 1850.0]];
    let lake = [2100.0, 1500.0];
    let far = [5500.0, 900.0];
    let bounds = Bounds {
        margin: 60,
        states: usize::MAX,
        tries: 1,
        haste: 1.0,
    };
    let lines = Lines::new(std::iter::empty());
    let alone = |to: WorldPoint| find_route_within(&world, [from, (to, None)], &lines, bounds);
    // To one place it is the same search.
    for to in near {
        let one = find_routes_to(&world, from, &[(to, None)], (60, 1.0));
        assert!(one[0].is_some());
        assert_eq!(one, [alone(to)]);
    }
    // To several it finds each of them that the cheapest way leads near to.
    let to: Vec<_> = near.iter().chain([&lake]).map(|to| (*to, None)).collect();
    let all = find_routes_to(&world, from, &to, (60, 1.0));
    assert_eq!(all[3], None, "no way leads into the lake");
    for (to, one) in near.into_iter().zip(&all) {
        let one = one.as_ref().unwrap();
        assert_eq!(one.points.last(), Some(&to));
        assert_eq!(one.length, alone(to).unwrap().length);
    }
    // Who is in reach of none of them has no way, and no search goes on without end.
    let none = find_routes_to(&world, (lake, None), &[(far, None)], (60, 1.0));
    assert_eq!(none, [None]);
}
