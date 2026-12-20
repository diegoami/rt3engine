//! `BuildStation` (milestone 10, claim C5, #282): a station at a picked
//! point with a chosen heading, its declared footprint and its two
//! connection points, the refusals that name their reason, no cost, the
//! digest and the replay, and the first connection between two built
//! stations: a path from one's connection point to the other's, a bought
//! train and a schedule between them.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{
    DispatchRefusal, Place, Refusal, Session, SessionOrder, SessionRules, BUILT_STATION_BASE,
};
use engine::track::{
    station_points, BuildTrackPath, Footprint, Join, Provenance, StationRefusal, TargetKind,
    TrackSite, TrackWorld, WorldPoint, STATION_CATCHMENT, STATION_HALF_EXTENT, STATION_TYPE,
};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

const SIZE: usize = 60;

/// A land grid of `SIZE` by `SIZE` corners at height 10, with the corner at
/// row 20, column 40 in water.
fn world() -> World {
    let mut heights = vec![10.0; SIZE * SIZE];
    heights[20 * SIZE + 40] = 0.0;
    World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: SIZE,
            cols: SIZE,
            heights,
            nan_cells: 0,
            zero_cells: 1,
        },
        city_records: 0,
        building_records: 1,
        cargo: Vec::new(),
    }
}

fn rules() -> SessionRules {
    SessionRules {
        ticks_per_month: 30,
        months: 12,
        seed: 1,
        company: CompanyRules {
            initial_cash: 250_000.0,
            ..CompanyRules::default()
        },
        policy: CompetitorPolicy::default(),
    }
}

/// A house at (3000, 1500).
fn site() -> TrackSite {
    TrackSite {
        footprints: vec![Footprint {
            slot: 7,
            building_type: "House".to_string(),
            provenance: Provenance::Declared,
            polygon: engine::site::rectangle([3000.0, 1500.0], 0.0, [46.0, 46.0]),
        }],
        stations: Vec::new(),
    }
}

fn places() -> Vec<Place> {
    vec![
        Place {
            name: "Alpha".to_string(),
            at: [1000.0, 1000.0],
        },
        Place {
            name: "Beta".to_string(),
            at: [2500.0, 1000.0],
        },
    ]
}

fn session() -> Session {
    Session::from_map(world(), 1840, rules())
        .unwrap()
        .with_track_site(site())
        .unwrap()
        .with_places(places())
        .unwrap()
}

fn build(at: WorldPoint, heading: f64) -> SessionOrder {
    SessionOrder::BuildStation { at, heading }
}

const A: WorldPoint = [1000.0, 1000.0];
const B: WorldPoint = [2500.0, 1000.0];

#[test]
fn a_station_is_built_at_the_picked_point_with_its_footprint_and_points() {
    let mut session = session();
    let before = session.state_digest();
    session.apply(build(A, 0.0)).expect("a station on land");
    let station = &session.built_stations()[0];
    assert_eq!(station.id, BUILT_STATION_BASE);
    assert_eq!((station.at, station.heading), (A, 0.0));
    assert_eq!(station.label, "Alpha Station");
    assert_eq!(station.serves, vec!["Alpha".to_string()]);

    // The footprint at the declared extent of the type, in the site the
    // client draws and track is validated against.
    let footprint = session
        .track_site()
        .footprints
        .iter()
        .find(|footprint| footprint.slot == station.id)
        .expect("the station's footprint");
    assert_eq!(footprint.building_type, STATION_TYPE);
    assert_eq!(footprint.provenance, Provenance::Declared);
    let [low, high] = [footprint.polygon[0], footprint.polygon[2]];
    assert!((high[0] - low[0] - 2.0 * STATION_HALF_EXTENT[0]).abs() < 1e-9);
    assert!((high[1] - low[1] - 2.0 * STATION_HALF_EXTENT[1]).abs() < 1e-9);

    // The two connection points on its axis, outside the footprint.
    let points: Vec<_> = session
        .track_site()
        .stations
        .iter()
        .map(|target| (target.at, target.kind))
        .collect();
    let [behind, ahead] = station_points(A, 0.0);
    assert_eq!(
        points,
        vec![
            (
                behind,
                TargetKind::StationPoint {
                    station: station.id,
                    point: 0
                }
            ),
            (
                ahead,
                TargetKind::StationPoint {
                    station: station.id,
                    point: 1
                }
            ),
        ]
    );
    assert_eq!(behind, [1000.0 - 42.5, 1000.0]);
    assert_eq!(ahead, [1000.0 + 42.5, 1000.0]);

    // Free, and in the digest and the log.
    assert_eq!(session.player().cash, 250_000.0);
    assert_ne!(session.state_digest(), before);
    assert_eq!(session.orders().len(), 1);
    assert_eq!(
        session.orders()[0].order.canonical(),
        "build-station 1000 1000 0"
    );
}

#[test]
fn a_turned_station_has_its_points_on_the_turned_axis() {
    let heading = std::f64::consts::FRAC_PI_2;
    let mut session = session();
    session.apply(build(A, heading)).unwrap();
    let [behind, ahead] = station_points(A, heading);
    // Local X is (cos h, -sin h): a quarter turn points it to -z.
    assert!((behind[0] - 1000.0).abs() < 1e-9 && (behind[1] - 1042.5).abs() < 1e-9);
    assert!((ahead[0] - 1000.0).abs() < 1e-9 && (ahead[1] - 957.5).abs() < 1e-9);
    let targets = &session.track_site().stations;
    assert_eq!(targets[0].at, behind);
    assert_eq!(targets[1].at, ahead);
}

#[test]
fn each_refusal_names_its_reason_and_changes_nothing() {
    let mut session = session();
    session.apply(build(A, 0.0)).unwrap();
    let before = session.state_digest();
    let site_before = session.track_site().clone();
    let mut refused = |order: SessionOrder, want: StationRefusal| {
        assert_eq!(session.apply(order), Err(Refusal::Station(want)));
        assert_eq!(session.state_digest(), before);
        assert_eq!(session.orders().len(), 1);
        assert_eq!(session.built_stations().len(), 1);
    };
    refused(build([f64::NAN, 1000.0], 0.0), StationRefusal::BadPlacement);
    refused(build(A, f64::INFINITY), StationRefusal::BadPlacement);
    // Off the map: a corner west of column 0, and past the last column.
    refused(build([10.0, 1000.0], 0.0), StationRefusal::OutsideMap);
    refused(build([-500.0, 1000.0], 0.0), StationRefusal::OutsideMap);
    refused(
        build([59.0 * 92.0 - 20.0, 1000.0], 0.0),
        StationRefusal::OutsideMap,
    );
    // In water: the corner at row 20, column 40 is water, so the triangle
    // around (40 * 92, 20 * 92) is.
    refused(
        build([40.0 * 92.0, 20.0 * 92.0], 0.0),
        StationRefusal::InWater,
    );
    // On the house, and next to it so a corner reaches it.
    refused(
        build([3000.0, 1500.0], 0.0),
        StationRefusal::OverlapsBuilding {
            slot: 7,
            building_type: "House".to_string(),
        },
    );
    refused(
        build([3000.0 - 46.0 - 20.0, 1500.0], 0.0),
        StationRefusal::OverlapsBuilding {
            slot: 7,
            building_type: "House".to_string(),
        },
    );
    // On the station already built, and touching it.
    refused(
        build([1030.0, 1000.0], 0.0),
        StationRefusal::OverlapsStation {
            slot: BUILT_STATION_BASE,
        },
    );
    refused(
        build([1000.0 + 69.0, 1000.0], 0.0),
        StationRefusal::OverlapsStation {
            slot: BUILT_STATION_BASE,
        },
    );
    assert_eq!(session.track_site(), &site_before);
    // Clear of all of it, the same call succeeds.
    session.apply(build([1000.0 + 70.0, 1000.0], 0.0)).unwrap();
}

/// The water and map rules probe the two connection points as well as the
/// centre and the four corners (#324): a station whose only offending
/// probe is a connection point is refused for that.
#[test]
fn a_connection_point_alone_in_water_or_off_the_map_is_refused() {
    let mut session = session();
    let probes = |at: WorldPoint| {
        let polygon = engine::track::station_polygon(at, 0.0);
        let [behind, ahead] = station_points(at, 0.0);
        std::iter::once(at)
            .chain(polygon.iter().copied())
            .chain([behind, ahead])
            .collect::<Vec<_>>()
    };
    // West of the water: the centre at (3545.5, 1750), its corners and its
    // behind point are on land; only the ahead point, at (3588, 1750), is
    // in the water around the corner at (3680, 1840).
    let wet = [3545.5, 1750.0];
    // At the east edge: the centre at 5390 and its corners are on the
    // grid; the ahead point, at 5432.5, is past the last column.
    let edge = [5390.0, 1000.0];
    {
        let world = session.track_world();
        let in_water: Vec<bool> = probes(wet).iter().map(|p| world.is_water(*p)).collect();
        assert_eq!(
            in_water,
            [false, false, false, false, false, false, true],
            "only the ahead point is in water"
        );
        let off_map: Vec<bool> = probes(edge).iter().map(|p| !world.inside_map(*p)).collect();
        assert_eq!(
            off_map,
            [false, false, false, false, false, false, true],
            "only the ahead point is off the map"
        );
    }
    assert_eq!(
        session.apply(build(wet, 0.0)),
        Err(Refusal::Station(StationRefusal::InWater))
    );
    assert_eq!(
        session.apply(build(edge, 0.0)),
        Err(Refusal::Station(StationRefusal::OutsideMap))
    );
    assert!(session.orders().is_empty());
}

/// A map building is a building whatever its type is called (#325): the
/// refusal names the building. Only a station this session built is
/// another station.
#[test]
fn a_map_building_named_like_a_station_is_reported_as_a_building() {
    let at = [3000.0, 1500.0];
    let mut session = Session::from_map(world(), 1840, rules())
        .unwrap()
        .with_track_site(TrackSite {
            footprints: vec![
                Footprint {
                    slot: 9,
                    building_type: "RadioStation".to_string(),
                    provenance: Provenance::Declared,
                    polygon: engine::site::rectangle(at, 0.0, [50.0, 50.0]),
                },
                // A saved station building, with its small record slot.
                Footprint {
                    slot: 3,
                    building_type: "Station".to_string(),
                    provenance: Provenance::Declared,
                    polygon: engine::site::rectangle([4000.0, 1500.0], 0.0, [50.0, 50.0]),
                },
            ],
            stations: Vec::new(),
        })
        .unwrap();
    for (at, slot, building_type) in [(at, 9, "RadioStation"), ([4000.0, 1500.0], 3, "Station")] {
        let refusal = session.apply(build(at, 0.0)).unwrap_err();
        assert_eq!(refusal.name(), "StationOverlapsBuilding", "{building_type}");
        assert_eq!(
            refusal,
            Refusal::Station(StationRefusal::OverlapsBuilding {
                slot,
                building_type: building_type.to_string(),
            })
        );
    }
    // A station this session built is another station.
    session.apply(build(A, 0.0)).unwrap();
    assert_eq!(
        session.apply(build(A, 0.0)),
        Err(Refusal::Station(StationRefusal::OverlapsStation {
            slot: BUILT_STATION_BASE,
        }))
    );
}

#[test]
fn refusals_have_names_for_the_message_area() {
    let mut session = session();
    for (order, name) in [
        (build([f64::NAN, 0.0], 0.0), "StationBadPlacement"),
        (build([-9.0, 1000.0], 0.0), "StationOutsideMap"),
        (build([40.0 * 92.0, 20.0 * 92.0], 0.0), "StationInWater"),
        (build([3000.0, 1500.0], 0.0), "StationOverlapsBuilding"),
    ] {
        assert_eq!(session.apply(order).unwrap_err().name(), name);
    }
    session.apply(build(A, 0.0)).unwrap();
    assert_eq!(
        session.apply(build(A, 0.0)).unwrap_err().name(),
        "StationOverlapsStation"
    );
}

#[test]
fn a_station_serves_the_cities_within_the_catchment_nearest_first() {
    let mut session = session();
    // Between the two cities: 1750 is 750 from each, beyond the catchment.
    const { assert!(750.0 > STATION_CATCHMENT) };
    session.apply(build([1750.0, 1000.0], 0.0)).unwrap();
    assert!(session.built_stations()[0].serves.is_empty());
    assert_eq!(session.built_stations()[0].label, "Station 1");
    // Near Beta, 100 east, and a second near it too.
    session.apply(build([2600.0, 1000.0], 0.0)).unwrap();
    assert_eq!(session.built_stations()[1].serves, ["Beta"]);
    assert_eq!(session.built_stations()[1].label, "Beta Station");
    session.apply(build([2600.0, 1200.0], 0.0)).unwrap();
    assert_eq!(session.built_stations()[2].label, "Beta Station 2");
    // Within reach of both: Beta is nearer.
    let mut close = Session::from_map(world(), 1840, rules())
        .unwrap()
        .with_places(vec![
            Place {
                name: "Far".to_string(),
                at: [1300.0, 1000.0],
            },
            Place {
                name: "Near".to_string(),
                at: [1100.0, 1000.0],
            },
        ])
        .unwrap();
    close.apply(build([1000.0, 1000.0], 0.0)).unwrap();
    assert_eq!(close.built_stations()[0].serves, ["Near", "Far"]);
    assert_eq!(close.built_stations()[0].label, "Near Station");
}

#[test]
fn the_places_are_in_the_digest_and_a_station_is_replayed() {
    let base = session().state_digest();
    let without = Session::from_map(world(), 1840, rules())
        .unwrap()
        .with_track_site(site())
        .unwrap()
        .state_digest();
    assert_ne!(base, without, "the places are a boot input");

    let mut live = session();
    live.step_ticks(10);
    live.apply(build(A, 0.3)).unwrap();
    live.step_ticks(5);
    live.apply(build(B, -1.0)).unwrap();
    live.step_ticks(20);
    let log = live.orders().to_vec();
    assert_eq!(log[0].at_tick, 10);
    let replayed = Session::replay(session(), &log, 35).expect("replay");
    assert_eq!(replayed.state_digest(), live.state_digest());
    assert_eq!(replayed.built_stations(), live.built_stations());
    assert_eq!(replayed.track_site(), live.track_site());

    // A differing heading is a differing session.
    let mut other = session();
    other.step_ticks(10);
    other.apply(build(A, 0.4)).unwrap();
    other.step_ticks(5);
    other.apply(build(B, -1.0)).unwrap();
    other.step_ticks(20);
    assert_ne!(other.state_digest(), live.state_digest());

    // Reset removes the stations.
    live.reset();
    assert!(live.built_stations().is_empty());
    assert_eq!(live.track_site(), &site());
    assert_eq!(live.state_digest(), base);
}

fn join(station: usize, point: u8) -> Option<Join> {
    Some(Join::Station { station, point })
}

/// A straight run from station A's ahead point to station B's behind point,
/// a vertex every 100 units.
fn line(from: WorldPoint, to: WorldPoint) -> Vec<WorldPoint> {
    let steps = ((to[0] - from[0]) / 100.0).ceil() as usize;
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            [
                from[0] + (to[0] - from[0]) * t,
                from[1] + (to[1] - from[1]) * t,
            ]
        })
        .collect()
}

#[test]
fn the_first_connection_runs_between_two_built_stations() {
    let mut session = session();
    let (a, b) = (BUILT_STATION_BASE, BUILT_STATION_BASE + 1);
    // On empty ground a path joined to nothing is refused.
    let free = BuildTrackPath {
        points: line([1100.0, 1200.0], [1500.0, 1200.0]),
        joins: [None, None],
    };
    assert_eq!(
        session
            .apply(SessionOrder::BuildTrackPath(free))
            .unwrap_err()
            .name(),
        "Unconnected"
    );

    session.apply(build(A, 0.0)).unwrap();
    session.apply(build(B, 0.0)).unwrap();
    let [_, a_ahead] = station_points(A, 0.0);
    let [b_behind, _] = station_points(B, 0.0);
    // Not on a chain yet: not offered as a stop.
    assert!(session.station_places().is_empty());

    session
        .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: line(a_ahead, b_behind),
            joins: [join(a, 1), join(b, 0)],
        }))
        .expect("track from one connection point to the other");
    let places = session.station_places();
    let mut offered: Vec<usize> = places.iter().map(|place| place.station).collect();
    offered.sort_unstable();
    assert_eq!(offered, [a, b]);

    // A train can be bought and dispatched between the two stations.
    session
        .apply(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".to_string(),
            cars: vec!["Boxcar".to_string()],
        })
        .unwrap();
    session
        .apply(SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![a, b],
            dwell_ticks: 2,
        })
        .expect("a schedule between the built stations");
    let (_, schedule) = session.player_route().expect("a route");
    assert_eq!(schedule.stops[0].station.label, "Alpha Station");
    assert_eq!(schedule.stops[1].station.label, "Beta Station");
    session.step_ticks(300);
    assert!(session.player().trips >= 1, "the train completes a trip");
    assert!(session.player().cash > 250_000.0 - 1.0);

    // The same session, replayed from its log.
    let replayed = Session::replay(self::session(), session.orders(), 300).expect("replay");
    assert_eq!(replayed.state_digest(), session.state_digest());
}

#[test]
fn a_schedule_needs_stations_on_a_chain() {
    let mut session = session();
    session.apply(build(A, 0.0)).unwrap();
    session.apply(build(B, 0.0)).unwrap();
    session
        .apply(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".to_string(),
            cars: Vec::new(),
        })
        .unwrap();
    assert_eq!(
        session.apply(SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![BUILT_STATION_BASE, BUILT_STATION_BASE + 1],
            dwell_ticks: 1,
        }),
        Err(Refusal::Dispatch(DispatchRefusal::StopNotOnChain {
            station: BUILT_STATION_BASE
        }))
    );
}

#[test]
fn track_may_not_pass_through_a_built_station() {
    let mut session = session();
    session.apply(build(A, 0.0)).unwrap();
    let [_, a_ahead] = station_points(A, 0.0);
    // From the ahead point back through the building: refused.
    let result = session.apply(SessionOrder::BuildTrackPath(BuildTrackPath {
        points: vec![a_ahead, [1000.0 - 100.0, 1000.0]],
        joins: [join(BUILT_STATION_BASE, 1), None],
    }));
    assert_eq!(result.unwrap_err().name(), "CrossesFootprint");
}
