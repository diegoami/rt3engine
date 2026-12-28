//! Milestone 10 claim C5 (#282), through the real window host in the 3D
//! view, by pixel input: the Station tool builds a station where a click
//! falls, the heading turns by key, a refusal names its reason, the Track
//! tool starts a path from a station's connection point and ends it at the
//! other's, and the Train tool buys the first train and dispatches it
//! between the two built stations. The 3D pixels are the camera's; no
//! display and no private fixture, so it cannot skip.

use client_core::scene::{fixed_point, Item};
use client_core::session_scene::SavedTrack;
use client_core::view::ViewState;
use client_core::{Tool, WorldPoint};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{Objective, Place, Session, SessionOrder, SessionRules, BUILT_STATION_BASE};
use engine::track::{station_track, Footprint, Join, Provenance, TrackSite};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;
use rt3play::{Ground, HostKey, PointerState, Poll, Projection, SessionHost};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;
const A: WorldPoint = [1000.0, 1500.0];
const B: WorldPoint = [1900.0, 1500.0];

fn session() -> Session {
    let size = 40;
    let mut heights: Vec<f32> = (0..size * size)
        .map(|cell| 10.0 + 0.5 * (cell / size) as f32)
        .collect();
    // A water corner away from the stations.
    heights[20 * size + 14] = 0.0;
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: size,
            cols: size,
            heights,
            nan_cells: 0,
            zero_cells: 1,
        },
        city_records: 0,
        building_records: 1,
        cargo: Vec::new(),
    };
    let site = TrackSite {
        footprints: vec![Footprint {
            slot: 3,
            building_type: "House".to_string(),
            provenance: Provenance::Declared,
            polygon: engine::site::rectangle([1450.0, 2300.0], 0.0, [46.0, 46.0]),
        }],
        stations: Vec::new(),
    };
    Session::from_map(
        world,
        1840,
        SessionRules {
            ticks_per_month: 50,
            months: 24,
            seed: 1,
            company: CompanyRules {
                initial_cash: 250_000.0,
                ..CompanyRules::default()
            },
            policy: CompetitorPolicy::default(),
        },
    )
    .expect("a map start")
    .with_track_site(site)
    .expect("site")
    .with_places(vec![
        Place {
            name: "Westville".to_string(),
            at: [1000.0, 1450.0],
        },
        Place {
            name: "Eastburg".to_string(),
            at: [1900.0, 1450.0],
        },
    ])
    .expect("places")
    .with_objective(Objective {
        cities: ["Westville".to_string(), "Eastburg".to_string()],
        gold: 1841,
        silver: 1842,
        bronze: 1843,
    })
    .expect("objective")
}

fn host() -> SessionHost {
    SessionHost::new(
        session(),
        SavedTrack::new(Vec::new()),
        ViewState::new([1450.0, 1500.0], 1),
        WIDTH,
        HEIGHT,
    )
    .with_projection(Projection::ThreeD)
}

/// The pixel the window would report for a point on the ground, through the
/// 3D camera.
fn pixel(host: &SessionHost, at: WorldPoint) -> (f32, f32) {
    let terrain = host.terrain().expect("the session's terrain");
    let height = raster3d::ground_at(terrain, at[0], at[1]).expect("on the map");
    let [x, z] = fixed_point(at);
    let camera = host.camera().expect("camera");
    let (x, y) = camera.pixel([x, (height * 16.0).round() as i64, z]);
    assert!(
        (0.0..f64::from(camera.width())).contains(&x)
            && (0.0..f64::from(camera.height())).contains(&y),
        "{at:?} is in the frame, not at ({x}, {y})"
    );
    (x.round() as f32, y.round() as f32)
}

fn under(host: &SessionHost, pixel: (f32, f32)) -> WorldPoint {
    host.ground()
        .expect("ground")
        .world(f64::from(pixel.0), f64::from(pixel.1))
        .expect("the pixel is over the world")
}

fn pointer(position: Option<(f32, f32)>, primary: bool) -> PointerState {
    PointerState {
        position,
        primary,
        ..PointerState::default()
    }
}

fn click(host: &mut SessionHost, at: (f32, f32), t_ms: u64) {
    host.poll(&Poll {
        pointer: pointer(Some(at), true),
        keys: Vec::new(),
        t_ms,
    });
    host.poll(&Poll {
        pointer: pointer(Some(at), false),
        keys: Vec::new(),
        t_ms: t_ms + 40,
    });
}

fn key(host: &mut SessionHost, key: HostKey, t_ms: u64) {
    host.poll(&Poll {
        pointer: PointerState::default(),
        keys: vec![key],
        t_ms,
    });
}

fn stations_drawn(host: &SessionHost) -> usize {
    host.scene()
        .items
        .iter()
        .filter(|item| matches!(item, Item::Footprint { .. }))
        .count()
}

#[test]
fn clicks_build_two_stations_and_the_first_connection_runs_a_train() {
    let mut host = host();
    // The title shows the date, the objective and where it stands.
    let status = host.status();
    assert!(status.starts_with("January 1840 | "), "{status}");
    assert!(
        status.contains(
            "objective: connect Westville and Eastburg: gold by 1841, silver by 1842, bronze by 1843"
        ),
        "{status}"
    );
    assert!(status.ends_with("outcome: pending"), "{status}");
    let empty_frame = host.frame().expect("frame").rgba;
    let drawn_before = stations_drawn(&host);

    // Stations at the picked points, with the default heading.
    key(&mut host, HostKey::Tool(Tool::Station), 0);
    host.advance(2);
    let (a_pixel, b_pixel) = (pixel(&host, A), pixel(&host, B));
    let (a_at, b_at) = (under(&host, a_pixel), under(&host, b_pixel));
    click(&mut host, a_pixel, 100);
    assert_eq!(host.message(), None, "{}", host.status());
    host.advance(1);
    click(&mut host, b_pixel, 1_100);
    assert_eq!(host.message(), None, "{}", host.status());
    let station_orders: Vec<_> = host
        .orders()
        .iter()
        .map(|timed| (timed.at_tick, timed.order.clone()))
        .collect();
    assert_eq!(
        station_orders,
        vec![
            (
                2,
                SessionOrder::BuildTracksideStation {
                    at: a_at,
                    heading: 0.0,
                    size: Default::default()
                }
            ),
            (
                3,
                SessionOrder::BuildTracksideStation {
                    at: b_at,
                    heading: 0.0,
                    size: Default::default()
                }
            ),
        ]
    );
    let built = host.session().built_stations();
    assert_eq!(built.len(), 2);
    assert_eq!(built[0].label, "Westville Station");
    assert_eq!(built[1].label, "Eastburg Station");
    assert_eq!(host.session().player().cash, 250_000.0, "free");
    assert_ne!(host.frame().expect("frame").rgba, empty_frame);
    assert!(stations_drawn(&host) >= drawn_before + 2);

    // The same pixel again is on the first station: refused, by name, with
    // nothing ordered.
    click(&mut host, a_pixel, 2_000);
    let message = host.message().expect("a refusal");
    assert!(message.contains("OverlapsStation"), "{message}");
    assert_eq!(host.orders().len(), 2);

    // A house, and water, where the station stands as it is pointed.
    host.place_flexibly(false);
    let house = pixel(&host, [1450.0, 2300.0]);
    click(&mut host, house, 3_000);
    assert!(
        host.message().unwrap().contains("OverlapsBuilding"),
        "{}",
        host.status()
    );
    // A flexible one has a place beside the house.
    host.place_flexibly(true);
    let fit = host.station_preview().expect("a preview");
    assert_eq!(fit.refusal, None);
    host.place_flexibly(false);
    let water = pixel(&host, [14.0 * 92.0, 20.0 * 92.0]);
    click(&mut host, water, 4_000);
    assert!(
        host.message().unwrap().contains("InWater"),
        "{}",
        host.status()
    );
    assert_eq!(host.orders().len(), 2);

    // The heading turns by T and G, 45 degrees a step, and the title says so.
    key(&mut host, HostKey::TurnStation(1), 5_000);
    assert!(host.status().contains("station heading 45 deg"));
    key(&mut host, HostKey::TurnStation(-2), 5_100);
    assert!(host.status().contains("station heading 315 deg"));
    key(&mut host, HostKey::TurnStation(1), 5_200);
    assert!(host.status().contains("station heading 0 deg"));

    // From the ahead end of A's track to the behind end of B's by clicks
    // with the Track tool: a station's own track is a track target.
    key(&mut host, HostKey::Tool(Tool::Track), 6_000);
    let [_, _, a_ahead] = station_track(a_at, 0.0);
    let [b_behind, _, _] = station_track(b_at, 0.0);
    host.advance(2);
    let clicks = [
        (pixel(&host, a_ahead), 7_000),
        (pixel(&host, [1450.0, 1500.0]), 8_000),
        (pixel(&host, b_behind), 9_000),
    ];
    for (at, t_ms) in clicks {
        click(&mut host, at, t_ms);
    }
    assert_eq!(host.message(), None, "{}", host.status());
    let Some(timed) = host.orders().last() else {
        panic!("a path was ordered");
    };
    let SessionOrder::BuildTrackPath(path) = &timed.order else {
        panic!("the third order is the path: {timed:?}");
    };
    assert_eq!(
        path.joins,
        [
            Some(Join::CommittedEnd { path: 0, end: 1 }),
            Some(Join::CommittedEnd { path: 1, end: 0 }),
        ]
    );
    assert_eq!(path.points[0], a_ahead);
    assert_eq!(*path.points.last().unwrap(), b_behind);

    // Both stations are offered as stops once on a chain; the one-key buy
    // gives the first train, and a dispatch runs it between them.
    key(&mut host, HostKey::Tool(Tool::Train), 10_000);
    assert_eq!(host.offered_stops().len(), 0, "no train is picked yet");
    assert!(host.buy_like_player().is_some());
    assert_eq!(host.message(), None, "{}", host.status());
    let offered: Vec<usize> = host
        .offered_stops()
        .iter()
        .map(|place| place.station)
        .collect();
    assert_eq!(offered, [BUILT_STATION_BASE, BUILT_STATION_BASE + 1]);
    host.add_stop(offered[0]);
    host.add_stop(offered[1]);
    host.set_dwell(5);
    assert_eq!(host.dispatch(), Some(Ok(())));
    host.advance(400);
    assert!(host.session().player().trips >= 1, "the train ran a trip");
    // The connection earned its medal on the date it was dispatched, and the
    // title says so.
    let status = host.status();
    assert!(status.contains("outcome: gold in January 1840"), "{status}");
    assert!(status.starts_with("September 1840 | "), "{status}");
    let (_, schedule) = host.session().player_route().expect("a route");
    assert_eq!(schedule.stops[0].station.label, "Westville Station");
    assert_eq!(schedule.stops[1].station.label, "Eastburg Station");

    // The log replays to the played session.
    let live = host.session();
    let replayed = Session::replay(session(), live.orders(), live.tick()).expect("replays");
    assert_eq!(replayed.state_digest(), live.state_digest());
}

#[test]
fn the_station_tool_turns_only_in_its_own_tool_and_the_turn_is_kept() {
    let mut host = host();
    key(&mut host, HostKey::TurnStation(1), 0);
    assert_eq!(host.core().station_step(), 0, "ignored outside the tool");
    key(&mut host, HostKey::Tool(Tool::Station), 100);
    key(&mut host, HostKey::TurnStation(2), 200);
    let heading = host.core().station_heading();
    assert!((heading - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    host.advance(1);
    let at = pixel(&host, A);
    let world = under(&host, at);
    click(&mut host, at, 1_000);
    assert_eq!(host.message(), None, "{}", host.status());
    assert_eq!(
        host.orders()[0].order,
        SessionOrder::BuildTracksideStation {
            at: world,
            heading,
            size: Default::default()
        }
    );
    // The turned station's track runs along the turned axis, beside the
    // building.
    let [behind, _, ahead] = station_track(world, heading);
    assert_eq!(
        host.session().network().paths()[0],
        [behind, station_track(world, heading)[1], ahead]
    );
    assert!((behind[0] - ahead[0]).abs() < 1e-9 && ahead[0] - world[0] > 40.0);
    assert!(ahead[1] < world[1] && behind[1] > world[1]);
}
