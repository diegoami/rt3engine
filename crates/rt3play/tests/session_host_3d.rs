//! Milestone 10 claims C2 and C8 (#279, #285): the play loop in the 3D view
//! of the real client host — track laid, a train bought and dispatched,
//! time run, the session reopened and continued — by pixel input through
//! the heightfield ray cast. The same pixels do not lay the path in the 2D
//! view, so the 3D mapping is what is exercised. No display and no private
//! fixture; it cannot skip.

use client_core::scene::{fixed_point, Item, Scene};
use client_core::session_scene::SavedTrack;
use client_core::view::{ViewState, DEFAULT_PITCH, DEFAULT_YAW};
use client_core::{Tool, WorldPoint};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{Session, SessionOrder, SessionRules, StationAttachment, TimedOrder};
use engine::track::{
    BuildTrackPath, Footprint, Join, Provenance, SnapTarget, TargetKind, TrackSite,
};
use engine::world::World;
use raster2d::palette;
use rt3_kit::rail::{TrackGraph, TrackPiece};
use rt3_kit::terrain::HeightGrid;
use std::time::Duration;

use rt3play::drawing::{Drawing, Remembered, Renderer, REMEMBERED, TRIED};
use rt3play::{draw, Ground, HostKey, PointerState, Poll, Projection, SessionHost};

/// The frame of every host in this file.
const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;
const A1: WorldPoint = [648.0, 1000.0];
const B0: WorldPoint = [1552.0, 1000.0];
const V: WorldPoint = [1100.0, 1150.0];
/// Where the train is watched from: the Close zoom over the bend. The
/// camera looks north: the station boxes then stand beside the track, not
/// between the camera and a train standing at a station.
const WATCH: WorldPoint = [1100.0, 1150.0];

fn rectangle(centre: WorldPoint, half_x: f64, half_z: f64) -> Vec<WorldPoint> {
    vec![
        [centre[0] - half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] + half_z],
        [centre[0] - half_x, centre[1] + half_z],
    ]
}

fn point(at: WorldPoint, station: usize, point: u8) -> SnapTarget {
    SnapTarget {
        at,
        kind: TargetKind::StationPoint { station, point },
    }
}

/// A 40 × 40 land grid rising half a unit a row to the north, so the ray
/// cast meets slopes; a saved chain of pieces 0–3 at z = 2000; stations A
/// and B, and a house between them.
fn session() -> Session {
    let footprint = |slot, polygon| Footprint {
        slot,
        building_type: "House".to_string(),
        provenance: Provenance::Declared,
        polygon,
    };
    let site = TrackSite {
        footprints: vec![
            footprint(1, rectangle([600.0, 1000.0], 40.0, 20.0)),
            footprint(2, rectangle([1600.0, 1000.0], 40.0, 20.0)),
            footprint(9, rectangle([1100.0, 1000.0], 50.0, 50.0)),
        ],
        stations: vec![
            point([552.0, 1000.0], 0, 0),
            point(A1, 0, 1),
            point(B0, 1, 0),
            point([1648.0, 1000.0], 1, 1),
        ],
    };
    let size = 40;
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: size,
            cols: size,
            heights: (0..size * size)
                .map(|cell| 10.0 + 0.5 * (cell / size) as f32)
                .collect(),
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 3,
        cargo: Vec::new(),
    };
    let path = Path::from_graph(&TrackGraph::from_pieces(
        (0..4)
            .map(|index| TrackPiece {
                origin: [1000.0 + 30.0 * index as f32, 2000.0, 0.0],
            })
            .collect(),
    ))
    .expect("path");
    let stop = |slot: usize, distance: f64| Stop {
        station: Station {
            slot,
            label: format!("S{slot}"),
        },
        distance,
        dwell_ticks: 0,
    };
    let schedule =
        Schedule::new(vec![stop(0, 0.0), stop(1, path.length())], path.length()).unwrap();
    Session::new(
        world,
        path,
        schedule,
        Consist {
            locomotive: "Loco".to_string(),
            cars: Vec::new(),
        },
        SessionRules {
            ticks_per_month: 50,
            months: 24,
            seed: 1,
            company: CompanyRules::default(),
            policy: CompetitorPolicy {
                start_tick: 10,
                interval_ticks: 10,
            },
        },
    )
    .expect("session")
    .with_track_site(site)
    .expect("site")
    .with_station_attachments(vec![
        StationAttachment {
            slot: 5,
            label: "Five".to_string(),
            piece: 1,
        },
        StationAttachment {
            slot: 6,
            label: "Six".to_string(),
            piece: 2,
        },
    ])
    .expect("attachments")
}

fn game_view() -> ViewState {
    ViewState::new([1500.0, 1500.0], 1)
}

fn watch_view() -> ViewState {
    let mut view = ViewState::at(WATCH, 64).expect("a zoom");
    view.turn(-(i32::from(DEFAULT_YAW)), 0);
    view
}

fn watch() -> SessionHost {
    host_3d(watch_view())
}

/// A host over the session in the 3D view, turned as a new view is.
fn host_3d(view: ViewState) -> SessionHost {
    SessionHost::new(session(), SavedTrack::new(Vec::new()), view, WIDTH, HEIGHT)
        .with_projection(Projection::ThreeD)
}

/// The pixel the window would report for a point on the ground, through the
/// 3D camera: the point lifted to the terrain surface under it.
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

/// The world point under a pixel in the host's current view: what a click
/// there means.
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

/// One click as two polls: the press, then the release 40 ms later.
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

/// A poll with the pointer away from the window and nothing pressed: the
/// host forgets the pointer, so no rubber band is drawn.
fn settle(host: &mut SessionHost, t_ms: u64) {
    host.poll(&Poll {
        pointer: PointerState::default(),
        keys: Vec::new(),
        t_ms,
    });
}

fn key(host: &mut SessionHost, key: HostKey, t_ms: u64) {
    host.poll(&Poll {
        pointer: PointerState::default(),
        keys: vec![key],
        t_ms,
    });
}

/// The design's path `A₁ → V → B₀`, by clicks in the 3D view, with the
/// session stepped between them so the order has a tick. The clicks near
/// the stations are a few units off their points, inside the snap radius.
fn draw_between_stations(host: &mut SessionHost) -> BuildTrackPath {
    key(host, HostKey::Tool(Tool::Track), 0);
    host.advance(3);
    click(host, pixel(host, [A1[0] + 5.0, A1[1] - 3.0]), 100);
    host.advance(2);
    let bend = pixel(host, V);
    click(host, bend, 1_100);
    host.advance(4);
    click(host, pixel(host, [B0[0] - 4.0, B0[1] + 6.0]), 2_100);
    BuildTrackPath {
        points: engine::curve::round(
            &[A1, under(host, bend), B0],
            None,
            None,
            &host.session().track_world(),
        ),
        joins: [
            Some(Join::Station {
                station: 0,
                point: 1,
            }),
            Some(Join::Station {
                station: 1,
                point: 0,
            }),
        ],
    }
}

/// The Train tool buys a train and dispatches it between the two stations.
fn buy_and_dispatch(host: &mut SessionHost) {
    key(host, HostKey::Tool(Tool::Train), 3_000);
    host.advance(1);
    let cars = vec!["Box".to_string(), "Tank".to_string()];
    assert_eq!(host.buy("Mogul", &cars), Some(Ok(())));
    host.add_stop(0);
    host.add_stop(1);
    host.set_dwell(5);
    assert_eq!(host.dispatch(), Some(Ok(())));
}

fn logged(host: &SessionHost) -> Vec<(u64, SessionOrder)> {
    host.orders()
        .iter()
        .map(|timed| (timed.at_tick, timed.order.clone()))
        .collect()
}

/// The design's synthetic sequence by pixel input in the 3D view: the
/// clicks lay the track, then the Train tool buys and dispatches. The log
/// is exactly those three orders at their ticks, as it is in the 2D view,
/// and replaying it over the boot session reproduces the digest.
#[test]
fn in_the_3d_view_the_sequence_yields_the_exact_orders_and_replays() {
    let boot = session();
    let mut host = host_3d(game_view());
    assert_eq!(host.projection(), Projection::ThreeD);
    assert_eq!(
        (host.view().yaw(), host.view().pitch()),
        (DEFAULT_YAW, DEFAULT_PITCH),
        "a new view opens at the isometric preset"
    );
    let path = draw_between_stations(&mut host);
    assert_eq!(host.message(), None, "{}", host.status());
    assert_eq!(host.session().tick(), 9);
    buy_and_dispatch(&mut host);
    host.advance(20);

    let cars = vec!["Box".to_string(), "Tank".to_string()];
    assert_eq!(
        logged(&host),
        vec![
            (9, SessionOrder::BuildTrackPath(path)),
            (
                10,
                SessionOrder::BuyTrain {
                    locomotive: "Mogul".to_string(),
                    cars,
                }
            ),
            (
                10,
                SessionOrder::AssignSchedule {
                    train: 1,
                    stops: vec![0, 1],
                    dwell_ticks: 5,
                }
            ),
        ]
    );
    assert_eq!(host.message(), None);

    let live = host.session();
    let replayed = Session::replay(boot, live.orders(), live.tick()).expect("replays");
    assert_eq!(replayed.state_digest(), live.state_digest());
}

/// The pixels are the 3D camera's: in the 2D view the same clicks fall
/// elsewhere and lay nothing. A host that picked in 2D while drawing in 3D
/// would pass the test above and fail this one.
#[test]
fn the_same_pixels_in_the_2d_view_lay_nothing() {
    let mut flat = SessionHost::new(
        session(),
        SavedTrack::new(Vec::new()),
        game_view(),
        WIDTH,
        HEIGHT,
    )
    .with_projection(Projection::Planar);
    let mut turned = host_3d(game_view());
    key(&mut flat, HostKey::Tool(Tool::Track), 0);
    key(&mut turned, HostKey::Tool(Tool::Track), 0);
    flat.advance(3);
    turned.advance(3);
    for at in [A1, V, B0] {
        let pixel = pixel(&turned, at);
        click(&mut flat, pixel, 100);
        click(&mut turned, pixel, 1_100);
    }
    assert!(
        flat.orders().is_empty(),
        "the 2D view does not lay these clicks: {:?}",
        logged(&flat)
    );
    assert_eq!(turned.orders().len(), 1, "{}", turned.status());
    // In the 2D view those pixels are other ground: far from the stations.
    let near_a = pixel(&turned, A1);
    assert!(
        (under(&flat, near_a)[0] - A1[0]).hypot(under(&flat, near_a)[1] - A1[1]) > 100.0,
        "in the 2D view that pixel is {:?}, far from A1",
        under(&flat, near_a)
    );
}

/// On the rising ground the ray cast puts a click where the camera's pixel
/// says: a vertex lands under the pixel it was clicked at, within a pixel
/// or two of the ground the test aimed at.
#[test]
fn a_click_on_rising_ground_lands_where_the_pixel_is() {
    let mut host = host_3d(game_view());
    key(&mut host, HostKey::Tool(Tool::Track), 0);
    // Free ground away from every snap target, up the slope.
    let aimed = [1300.0, 1250.0];
    let pixel = pixel(&host, aimed);
    click(&mut host, pixel, 100);
    let draft = host.core().track().draft().expect("a draft").points.clone();
    assert_eq!(draft.len(), 1);
    assert_eq!(draft[0], under(&host, pixel));
    let off = (draft[0][0] - aimed[0]).hypot(draft[0][1] - aimed[1]);
    assert!(
        off < 6.0,
        "{aimed:?} was clicked as {:?}, {off} off",
        draft[0]
    );
}

/// Every shade a box of `base` can show a pixel of.
fn shades(base: [u8; 3]) -> Vec<[u8; 3]> {
    [
        [0, 1, 0],
        [0, -1, 0],
        [1, 0, 0],
        [-1, 0, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .iter()
    .map(|normal| raster3d::shaded(base, normal.map(i128::from)))
    .collect()
}

/// Where the 3D camera puts the locomotive's roof, and the train's head,
/// when the player's train is in the scene and its locomotive has a body:
/// a train is drawn only while a trip is under way, and at the very start
/// of its line the locomotive has no quad yet.
/// Where the camera puts a locomotive: the pixel over its roof's centre,
/// the train's head, and how many pixels the locomotive is wide and high.
struct Locomotive {
    at: (f64, f64),
    head: [i64; 2],
    size: [f64; 2],
}

fn locomotive_pixel(host: &SessionHost, scene: &Scene) -> Option<Locomotive> {
    let terrain = host.terrain().expect("terrain");
    let item = scene.items.iter().find(
        |item| matches!(item, Item::Train { id, .. } if *id == host.session().player_train_id()),
    )?;
    let Item::Train { head, vehicles, .. } = item else {
        unreachable!()
    };
    let locomotive = vehicles.first()?;
    if locomotive.is_empty() {
        return None;
    }
    let corners: Vec<[f64; 2]> = locomotive[0]
        .iter()
        .map(|corner| [corner[0] as f64 / 16.0, corner[1] as f64 / 16.0])
        .collect();
    let centre = corners.iter().fold([0.0, 0.0], |sum, corner| {
        [sum[0] + corner[0] / 4.0, sum[1] + corner[1] / 4.0]
    });
    let roof: f64 = corners
        .iter()
        .map(|corner| {
            raster3d::ground_at(terrain, corner[0], corner[1]).expect("on the map")
                + (raster3d::VEHICLE_LIFT + raster3d::VEHICLE_HEIGHT) as f64
        })
        .sum::<f64>()
        / 4.0;
    let camera = host.camera().expect("camera");
    let at = camera.pixel(fixed_point(centre).to_3d(roof));
    // The locomotive's first quad on the screen: how many pixels it is.
    let on_screen: Vec<(f64, f64)> = corners
        .iter()
        .map(|corner| camera.pixel(fixed_point(*corner).to_3d(roof)))
        .collect();
    let xs: Vec<f64> = on_screen.iter().map(|p| p.0).collect();
    let ys: Vec<f64> = on_screen.iter().map(|p| p.1).collect();
    let size = [
        xs.iter().cloned().fold(f64::INFINITY, f64::min)
            - xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        ys.iter().cloned().fold(f64::INFINITY, f64::min)
            - ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    ];
    Some(Locomotive {
        at,
        head: *head,
        size: size.map(f64::abs),
    })
}

trait ToPoint {
    fn to_3d(self, height: f64) -> [i64; 3];
}

impl ToPoint for [i64; 2] {
    fn to_3d(self, height: f64) -> [i64; 3] {
        [self[0], (height * 16.0).round() as i64, self[1]]
    }
}

/// Time runs and the train is drawn where the 3D projection puts it: at
/// sampled ticks the pixel over its locomotive's roof is a face of the
/// locomotive's colour, and the frame changes whenever the train has moved.
#[test]
fn the_train_is_drawn_where_the_3d_projection_puts_it_and_the_frame_moves_with_it() {
    let mut host = watch();
    draw_between_stations(&mut host);
    buy_and_dispatch(&mut host);
    assert!(!host.orders().is_empty());

    let locomotive = shades(palette::LOCOMOTIVE);
    let (mut last_head, mut last_hash) = (None, String::new());
    let (mut sampled, mut moved) = (0, 0);
    for _ in 0..90 {
        host.advance(1);
        let scene = host.scene();
        // Nothing is sampled this tick when no trip is under way or the
        // locomotive is still at its line's start, when it is out of this
        // frame at the ends of the line, or when it is too small for one
        // pixel to be surely its own (a locomotive just started is shorter
        // than a vehicle). A frame is drawn when the train has moved:
        // standing at a stop it is where it was.
        let Some(Locomotive {
            at: (x, y),
            head,
            size: [wide, high],
        }) = locomotive_pixel(&host, &scene)
        else {
            continue;
        };
        let camera = host.camera().expect("camera");
        let in_frame = (0.0..f64::from(camera.width())).contains(&x)
            && (0.0..f64::from(camera.height())).contains(&y);
        if !in_frame || wide < 4.0 || high < 4.0 || Some(head) == last_head {
            continue;
        }
        let frame = host.frame().expect("drawable");
        let pixel = frame.pixel(x.floor() as u32, y.floor() as u32);
        assert!(
            locomotive.contains(&pixel),
            "tick {}: the pixel over the locomotive is {pixel:?}",
            host.session().tick()
        );
        let hash = raster3d::frame_hash_hex(&frame);
        if sampled > 0 {
            assert_ne!(hash, last_hash, "the frame follows the train");
            moved += 1;
        }
        last_head = Some(head);
        last_hash = hash;
        sampled += 1;
    }
    assert!(
        sampled >= 10 && moved >= 10,
        "the train was drawn at {sampled} ticks and moved between {moved}"
    );
}

/// Save, drop the host, reopen and continue: the session is rebuilt as the
/// store rebuilds it, from the boot session and the log, and from there it
/// runs as the uninterrupted run does — the same digest at every tick, and
/// the same 3D frame, byte for byte, at the tick of the save and after.
#[test]
fn a_saved_session_reopens_in_3d_and_continues_as_the_uninterrupted_run() {
    let boot = session();
    let mut live = watch();
    draw_between_stations(&mut live);
    buy_and_dispatch(&mut live);
    live.advance(37);

    // What a save keeps: the boot, the log and the tick; and the view.
    let (tick, digest) = (live.session().tick(), live.session().state_digest());
    let saved_frame = live.frame().expect("drawable").rgba;
    let orders: Vec<TimedOrder> = live.orders().to_vec();
    let view = *live.view();

    // Reopen from the saved things alone, as the store does: the boot
    // session with the log replayed to the saved tick, in the 3D view. The
    // host that played is not consulted.
    let reopened_session = Session::replay(boot, &orders, tick).expect("replays");
    let mut reopened = SessionHost::new(
        reopened_session,
        SavedTrack::new(Vec::new()),
        view,
        WIDTH,
        HEIGHT,
    )
    .with_projection(Projection::ThreeD);
    assert_eq!(reopened.session().tick(), tick);
    assert_eq!(reopened.session().state_digest(), digest);
    assert!(
        reopened.frame().expect("drawable").rgba == saved_frame,
        "the frame at the save tick"
    );
    assert_eq!(reopened.orders(), orders.as_slice());

    // Continue the reopened session beside the uninterrupted run.
    let mut compared = 0;
    for step in 1..=80u64 {
        live.advance(1);
        reopened.advance(1);
        assert_eq!(
            reopened.session().state_digest(),
            live.session().state_digest(),
            "tick {}",
            tick + step
        );
        if step % 20 == 0 {
            assert!(
                reopened.frame().expect("drawable").rgba == live.frame().expect("drawable").rgba,
                "the same 3D frame at tick {}",
                tick + step
            );
            compared += 1;
        }
    }
    assert_eq!(compared, 4);
    assert_ne!(reopened.session().state_digest(), digest, "time ran on");
}

/// One session, two views (claim C8): `V` switches between the 2D and the
/// 3D view and keeps the session, the orders, the tool and the view's
/// centre, zoom and turn. Each view draws what its own drawing path draws,
/// and switching back draws the same 3D frame again.
#[test]
fn v_switches_between_the_2d_and_3d_views_over_one_session() {
    let mut host = host_3d(game_view());
    draw_between_stations(&mut host);
    let (digest, orders, tool) = (
        host.session().state_digest(),
        logged(&host),
        host.core().tool(),
    );
    settle(&mut host, 8_900);
    let before = *host.view();
    let frame_3d = host.frame().expect("drawable").rgba;

    key(&mut host, HostKey::ToggleView, 9_000);
    assert_eq!(host.projection(), Projection::Planar);
    assert_eq!(host.session().state_digest(), digest);
    assert_eq!(logged(&host), orders);
    assert_eq!(host.core().tool(), tool);
    assert_eq!(
        *host.view(),
        before,
        "the centre, the zoom and the turn stay"
    );
    let frame_2d = host.frame().expect("drawable").rgba;
    assert!(
        frame_2d
            == draw(&host.scene(), host.view(), WIDTH, HEIGHT)
                .expect("drawable")
                .rgba,
        "the 2D view is the 2D drawing path"
    );
    assert_ne!(frame_2d, frame_3d);

    key(&mut host, HostKey::ToggleView, 9_100);
    assert_eq!(host.projection(), Projection::ThreeD);
    assert!(
        host.frame().expect("drawable").rgba == frame_3d,
        "the 3D frame is back"
    );
    assert_eq!(host.session().state_digest(), digest);
    // A click cannot span the switch: a press before it is a drag after.
    let at = pixel(&host, [1300.0, 1250.0]);
    host.poll(&Poll {
        pointer: pointer(Some(at), true),
        keys: Vec::new(),
        t_ms: 9_200,
    });
    key(&mut host, HostKey::ToggleView, 9_250);
    key(&mut host, HostKey::ToggleView, 9_300);
    let was = host.core().track().draft().map(|draft| draft.points.len());
    host.poll(&Poll {
        pointer: pointer(Some(at), false),
        keys: Vec::new(),
        t_ms: 9_400,
    });
    assert_eq!(
        host.core().track().draft().map(|draft| draft.points.len()),
        was,
        "the release after a switch is not a click"
    );
}

/// `Q`, `E`, `R` and `F` turn the camera by whole steps and a drag with the
/// secondary button turns it too; the session, the orders and the tool are
/// untouched, and the frame changes with the turn.
#[test]
fn the_camera_turns_by_keys_and_by_a_right_drag_without_touching_the_session() {
    let mut host = host_3d(game_view());
    draw_between_stations(&mut host);
    let (digest, orders) = (host.session().state_digest(), logged(&host));
    settle(&mut host, 8_900);
    let before = host.frame().expect("drawable").rgba;
    assert_eq!(
        (host.view().yaw(), host.view().pitch()),
        (DEFAULT_YAW, DEFAULT_PITCH)
    );

    // A press turns and raises it by 2.5 degrees, and it glides there.
    let looks = |host: &SessionHost| (host.yaw_degrees(), host.pitch_degrees());
    let near = |now: (f64, f64), to: (f64, f64)| {
        assert!(
            (now.0 - to.0).abs() < 0.01 && (now.1 - to.1).abs() < 0.01,
            "{now:?}"
        );
    };
    key(&mut host, HostKey::TurnRight, 9_000);
    key(&mut host, HostKey::TiltUp, 9_100);
    settle(&mut host, 10_000);
    near(looks(&host), (47.5, 32.5));
    let turned = host.frame().expect("drawable").rgba;
    assert_ne!(turned, before);
    key(&mut host, HostKey::TurnLeft, 10_100);
    key(&mut host, HostKey::TiltDown, 10_200);
    settle(&mut host, 11_000);
    near(looks(&host), (45.0, 30.0));

    // A right drag of 50 pixels across and 26 down turns the world with the hand, by 0.305
    // degrees for each.
    let at = pixel(&host, [1300.0, 1250.0]);
    host.poll(&Poll {
        pointer: Poll {
            pointer: pointer(Some(at), false),
            ..Poll::default()
        }
        .pointer,
        keys: Vec::new(),
        t_ms: 11_500,
    });
    let held = |at: (f32, f32), t_ms: u64| Poll {
        pointer: PointerState {
            position: Some(at),
            secondary: true,
            ..PointerState::default()
        },
        keys: Vec::new(),
        t_ms,
    };
    host.poll(&held(at, 11_600));
    host.poll(&held((at.0 + 50.0, at.1 + 26.0), 12_700));
    near(looks(&host), (45.0 - 15.25, 30.0 + 7.93));
    host.poll(&held((at.0 + 76.0, at.1 + 26.0), 13_800));
    near(looks(&host), (45.0 - 23.18, 30.0 + 7.93));
    host.poll(&Poll {
        pointer: pointer(Some((at.0 + 76.0, at.1 + 26.0)), false),
        keys: Vec::new(),
        t_ms: 13_900,
    });
    assert_eq!(host.session().state_digest(), digest);
    assert_eq!(logged(&host), orders);
    assert_eq!(host.core().tool(), Tool::Track, "a right drag is no cancel");
    assert_eq!(
        host.core().track().draft().map(|draft| draft.points.len()),
        Some(1),
        "the draft survives the turn"
    );
}

#[test]
fn the_status_line_names_the_3d_view_and_its_turn() {
    let mut host = host_3d(game_view());
    let status = host.status();
    assert!(
        status.starts_with("3D view (yaw 45 deg, pitch 30 deg) | tick 0 month 0 | "),
        "{status}"
    );
    key(&mut host, HostKey::TiltUp, 0);
    key(&mut host, HostKey::TurnLeft, 10);
    settle(&mut host, 1_000);
    assert!(
        host.status()
            .starts_with("3D view (yaw 43 deg, pitch 33 deg) | tick 0 month 0 | "),
        "{}",
        host.status()
    );
    key(&mut host, HostKey::ToggleView, 20);
    assert!(
        host.status()
            .starts_with("tick 0 month 0 | Select tool | 0 order(s)"),
        "the 2D line is as milestone 9 wrote it: {}",
        host.status()
    );
}

/// The same host with the 3D view on a graphics card, or a program that acts as
/// one; where there is neither, a line that says so.
fn host_on_card(view: ViewState) -> Option<SessionHost> {
    let mut host = host_3d(view);
    match gpu3d::Card::find(gpu3d::Which::Any) {
        Ok(card) => host.draw_on(card),
        Err(reason) => {
            println!("skipped: {reason}");
            return None;
        }
    }
    Some(host)
}

/// The whole play loop through the perspective camera: the same kind of orders,
/// which replay to the same state, and the train drawn where the camera has it.
#[test]
fn on_the_card_the_clicks_lay_the_track_and_the_train_runs_on_it() {
    let mut view = ViewState::new([1100.0, 1100.0], 1);
    // North, so that the stations stand beside the track and not before it.
    view.turn(-i32::from(DEFAULT_YAW), 0);
    let Some(mut host) = host_on_card(view) else {
        return;
    };
    let path = draw_between_stations(&mut host);
    assert_eq!(host.message(), None, "{}", host.status());
    buy_and_dispatch(&mut host);
    let orders = logged(&host);
    assert_eq!(orders.len(), 3);
    assert_eq!(orders[0], (9, SessionOrder::BuildTrackPath(path)));
    settle(&mut host, 5_000);
    let mut places = std::collections::BTreeSet::new();
    for _ in 0..3 {
        host.advance(8);
        host.look_at(host.train_at().expect("a train"));
        let frame = host.frame().expect("a picture");
        assert_eq!(host.card_failure(), None);
        let (x, y) = pixel(&host, host.train_at().expect("a train"));
        let shades: Vec<[u8; 3]> = [palette::LOCOMOTIVE, palette::CAR]
            .into_iter()
            .flat_map(shades)
            .collect();
        // Haze takes nothing from what is as near as this.
        let seen = (-20..=20).flat_map(|down| (-20..=20).map(move |right| (right, down)));
        let seen = seen.filter(|(right, down)| {
            let (x, y) = (x as i64 + right, y as i64 + down);
            let from = (y * i64::from(WIDTH) + x) as usize * 4;
            let pixel = &frame.rgba[from..from + 3];
            let near = |shade: &[u8; 3]| pixel.iter().zip(shade).all(|(a, b)| a.abs_diff(*b) < 3);
            shades.iter().any(near)
        });
        assert!(seen.count() > 8, "no train at ({x}, {y})");
        places.insert(format!("{:?}", host.train_at()));
    }
    assert_eq!(places.len(), 3, "it moves");
    let live = host.session();
    let replayed = Session::replay(session(), live.orders(), live.tick()).expect("replays");
    assert_eq!(replayed.state_digest(), live.state_digest());
}

fn off(a: WorldPoint, b: WorldPoint) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn on_the_card_the_ground_stays_under_the_pointer() {
    let Some(mut host) = host_on_card(game_view()) else {
        return;
    };
    let mut t_ms = 0;
    let mut poll = |host: &mut SessionHost, at: (f32, f32), wheel: f32, middle: bool| {
        t_ms += 20;
        host.poll(&Poll {
            pointer: PointerState {
                position: Some(at),
                wheel,
                middle,
                ..PointerState::default()
            },
            keys: Vec::new(),
            t_ms,
        });
    };
    // The wheel, in and out, over a near place and a far one.
    for at in [(620.0, 420.0), (260.0, 260.0)] {
        for wheel in [1.0, 1.0, -1.0, -1.0] {
            let before = under(&host, at);
            poll(&mut host, at, wheel, false);
            let after = under(&host, at);
            assert!(off(before, after) < 0.5, "{before:?} became {after:?}");
        }
    }
    // A drag, step by step, once the wheel has run out.
    for _ in 0..60 {
        poll(&mut host, (300.0, 200.0), 0.0, false);
    }
    let (mut at, to) = ((300.0, 200.0), (420.0, 330.0));
    poll(&mut host, at, 0.0, true);
    let grabbed = under(&host, at);
    while at != to {
        at = (at.0 + 12.0, at.1 + 13.0);
        poll(&mut host, at, 0.0, true);
    }
    // The view rises with the country under it, by a unit in each step here, so
    // a long drag loses a little: 18 units of 1,300.
    let held = under(&host, at);
    assert!(off(grabbed, held) < 30.0, "{grabbed:?} became {held:?}");
}

/// A card that fails under the game costs the perspective, not the game: the
/// very picture of the processor comes, and the reason is told once.
#[test]
fn without_its_card_the_view_is_the_processors_again() {
    let Ok(card) = gpu3d::Card::find(gpu3d::Which::Any) else {
        println!("skipped: there is no card and no program for one");
        return;
    };
    let plain = host_3d(game_view()).frame().expect("a picture");
    card.lose();
    let mut host = host_3d(game_view());
    host.draw_on(card);
    assert!(host.card_name().is_some());
    let frame = host.frame().expect("a picture all the same");
    assert!(frame == plain, "another picture than without a card");
    assert_eq!(host.card_name(), None);
    assert!(host.card_failure().is_some());
    assert_eq!(host.card_failure(), None);
    let camera = host.camera().expect("a camera");
    assert_eq!(camera.sighted(), None, "picking goes by the same camera");
}

/// The wheel goes from beside a train to the whole map and no farther, over the
/// sky too, and back to where it was.
#[test]
fn on_the_card_the_wheel_has_the_originals_range() {
    let Some(mut host) = host_on_card(game_view()) else {
        return;
    };
    let mut t_ms = 0;
    let mut turn = |host: &mut SessionHost, wheel: f32| {
        // Long enough for a step to have run out.
        t_ms += 1_000;
        host.poll(&Poll {
            pointer: PointerState {
                position: Some((400.0, 5.0)),
                wheel,
                ..PointerState::default()
            },
            keys: Vec::new(),
            t_ms,
        });
    };
    let away = |host: &SessionHost| {
        let scale = host.camera().unwrap().scale();
        raster3d::FOCAL_HEIGHTS * f64::from(HEIGHT) / scale
    };
    let eye = |host: &SessionHost| host.camera().unwrap().sighted().unwrap().eye[1];
    for _ in 0..40 {
        let before = away(&host);
        turn(&mut host, 1.0);
        let step = before / away(&host);
        assert!((0.999..1.401).contains(&step), "{step} times nearer");
    }
    assert!((away(&host) - raster3d::DISTANCES[0]).abs() < 0.1);
    assert!((25.0..90.0).contains(&eye(&host)), "{}", eye(&host));
    assert!(host.frame().is_ok());
    let steps = (0..60)
        .take_while(|_| {
            let before = away(&host);
            turn(&mut host, -1.0);
            away(&host) > before * 1.001
        })
        .count();
    assert!((18..=22).contains(&steps), "{steps} steps from end to end");
    assert!((away(&host) - raster3d::DISTANCES[1]).abs() < 50.0);
    assert!(eye(&host) > 33_000.0);
    assert!(host.frame().is_ok());
    assert_eq!(host.card_failure(), None);
}

/// A right drag up and down goes the original's way through a card: after each 50 pixels as far
/// off as its camera was, with the tilt from there, and the middle stays.
#[test]
fn on_the_card_a_drag_goes_the_originals_path() {
    let Some(mut host) = host_on_card(game_view()) else {
        return;
    };
    let away = |host: &SessionHost| {
        let scale = host.camera().unwrap().scale();
        raster3d::FOCAL_HEIGHTS * f64::from(HEIGHT) / scale
    };
    let mut t_ms = 0;
    let mut drag = |host: &mut SessionHost, y: f32, held: bool| {
        t_ms += 1_000;
        host.poll(&Poll {
            pointer: PointerState {
                position: Some((400.0, y)),
                secondary: held,
                ..PointerState::default()
            },
            keys: Vec::new(),
            t_ms,
        });
    };
    // Out to its end, and in by the hand's length again and again.
    drag(&mut host, 0.0, false);
    drag(&mut host, 0.0, true);
    drag(&mut host, 599.0, true);
    drag(&mut host, 599.0, false);
    drag(&mut host, 0.0, false);
    drag(&mut host, 0.0, true);
    drag(&mut host, 599.0, true);
    assert!((away(&host) - 33_700.0).abs() < 50.0, "{}", away(&host));
    let middle = (400.0, HEIGHT as f32 / 2.0);
    let kept = under(&host, middle);
    for (step, seen) in [
        25_330.0, 19_148.0, 14_520.0, 11_052.0, 8_444.0, 6_485.0, 5_011.0, 3_869.0, 2_893.0,
        2_058.0,
    ]
    .into_iter()
    .enumerate()
    {
        drag(&mut host, 599.0 - 50.0 * (step + 1) as f32, true);
        let now = away(&host);
        assert!((now / seen - 1.0).abs() < 0.02, "{now} for {seen}");
        assert_eq!(host.pitch_degrees(), 30.0, "no tilt of its own");
        let off = off(kept, under(&host, middle)) * host.camera().unwrap().scale();
        assert!(off < 4.0, "{off} pixels at {seen}");
    }
}

/// A flight may go to any zoom between the ends, whichever draws, and has the
/// place it goes to in the middle.
#[test]
fn a_view_from_a_zoom_is_that_zoom_as_far_as_it_goes() {
    let mut plain = host_3d(game_view());
    let on_card = host_on_card(game_view());
    plain.look_from([1500.0, 1700.0], 1.0);
    let [_, far] = plain.zoom_ends();
    assert_eq!(far, 3.0);
    assert_eq!((plain.view().px_per_cell(), plain.lens()), (8, 1.0));
    let Some(mut host) = on_card else { return };
    let [near, far] = host.zoom_ends();
    assert!((-0.5..1.0).contains(&far) && near > 9.0, "{near} to {far}");
    for (asked, given) in [
        (5.5, 5.5),
        (2.0, 2.0),
        (-3.0, far),
        (20.0, near),
        (3.0, 3.0),
    ] {
        let place = [1500.0, 1700.0];
        host.look_from(place, asked);
        let scale = host.camera().unwrap().scale() * 92.0;
        assert!((scale.log2() - given).abs() < 1e-6, "{asked}: {scale}");
        assert_eq!(host.view().centre(), place);
    }
}

/// The overview's outline ends short of the horizon, which has no end.
#[test]
fn on_the_card_the_outline_stays_near_the_view() {
    let Some(mut host) = host_on_card(game_view()) else {
        return;
    };
    key(&mut host, HostKey::TiltDown, 0);
    key(&mut host, HostKey::TiltDown, 20);
    let outline = host.view_outline();
    let far = |at: &WorldPoint| off(*at, host.view().centre());
    let farthest = outline.iter().map(far).fold(0.0, f64::max);
    assert_eq!(outline.len(), 64);
    assert!((1_000.0..4_000.0).contains(&farthest), "{farthest}");
}

/// The 2D view is the processor's with a card too, and the 3D view comes back.
#[test]
fn a_card_changes_nothing_in_the_2d_view() {
    let Some(mut host) = host_on_card(game_view()) else {
        return;
    };
    let seen = host.frame().expect("a picture");
    host.toggle_view();
    let mut flat = host_3d(game_view());
    flat.toggle_view();
    assert!(host.frame().unwrap() == flat.frame().unwrap());
    assert_eq!(host.view_outline(), flat.view_outline());
    host.toggle_view();
    assert!(host.frame().unwrap() == seen);
}

/// A folder for what is remembered, gone with the test.
struct Saves(std::path::PathBuf);

impl Saves {
    fn new(tag: &str) -> Saves {
        let name = format!("rt3play-drawing-{tag}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        Saves(dir)
    }

    fn remembered(&self) -> Remembered {
        let shelf = rt3play::launch::Shelf::new(self.0.clone(), String::new());
        Remembered::beside(Some(&shelf))
    }

    fn file(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.0.join(name)).ok()
    }
}

impl Drop for Saves {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const PICTURE: Duration = Duration::from_millis(20);

/// The key takes the card and gives it back, and the last choice is remembered.
#[test]
fn who_draws_is_changed_in_the_game_and_remembered() {
    let saves = Saves::new("change");
    let mut host = host_3d(game_view());
    if host_on_card(game_view()).is_none() {
        return;
    }
    let mut drawing = Drawing::new(Some(Renderer::Software), saves.remembered(), false);
    drawing.begin(&mut host);
    assert!(host.card_name().is_some());
    assert!(
        saves.file(TRIED).is_some(),
        "it is written down until a picture"
    );
    host.frame().expect("a picture");
    assert_eq!(drawing.after(&mut host, PICTURE), None);
    assert!(saves.file(TRIED).is_none());
    assert_eq!(saves.file(REMEMBERED), None, "nothing was chosen");
    let shown = drawing.shown(&host);
    drawing.change(&mut host);
    assert_eq!(host.card_name(), None);
    assert_ne!(drawing.shown(&host), shown, "the window draws anew");
    assert_eq!(saves.remembered().renderer(), Some(Renderer::Cpu));
    let plain = host_3d(game_view()).frame().expect("a picture");
    assert!(host.frame().expect("a picture") == plain);
    let words = drawing.change(&mut host);
    let real = gpu3d::Card::find(gpu3d::Which::Real).is_ok();
    assert_eq!(
        host.card_name().is_some(),
        real,
        "from the processor only a real card is taken: {words}"
    );
    assert_eq!(saves.remembered().renderer(), Some(Renderer::Auto));
}

/// A program that acts as a card is not taken by itself.
#[test]
fn by_itself_only_a_real_card_is_taken() {
    let real = gpu3d::Card::find(gpu3d::Which::Real).is_ok();
    let mut host = host_3d(game_view());
    let saves = Saves::new("itself");
    let mut drawing = Drawing::new(None, saves.remembered(), false);
    let line = drawing.begin(&mut host);
    assert_eq!(host.card_name().is_some(), real, "{line}");
    assert_eq!(line.contains("by the processor"), !real, "{line}");
    assert_eq!(saves.file(TRIED).is_some(), real);
}

/// A start that ended while the card was tried is not repeated by itself, but when asked.
#[test]
fn a_try_that_never_came_to_a_picture_is_not_made_again() {
    let saves = Saves::new("tried");
    std::fs::create_dir_all(&saves.0).expect("a folder");
    std::fs::write(saves.0.join(TRIED), "").expect("a file");
    let mut host = host_3d(game_view());
    let line = Drawing::new(None, saves.remembered(), false).begin(&mut host);
    assert!(line.contains("F8") && host.card_name().is_none(), "{line}");
    assert!(saves.file(TRIED).is_some(), "nor the time after");
    Drawing::new(None, saves.remembered(), false).change(&mut host);
    assert_eq!(saves.file(TRIED).is_some(), host.card_name().is_some());
}

/// Slowness is told once, after some seconds of it, and nothing is changed for it.
#[test]
fn a_slow_card_is_told_of_once_and_kept() {
    let Some(mut host) = host_on_card(game_view()) else {
        return;
    };
    let ms = Duration::from_millis;
    let told = |host: &mut SessionHost, times: &[u64]| -> Vec<String> {
        let saves = Remembered::default();
        let mut drawing = Drawing::new(Some(Renderer::Software), saves, false);
        let words = times
            .iter()
            .filter_map(|time| drawing.after(host, ms(*time)));
        words.collect()
    };
    assert!(told(&mut host, &[99; 200]).is_empty());
    // Now and then a long one, as when a month begins.
    let some: Vec<u64> = (0..200)
        .map(|nth| if nth % 3 == 0 { 400 } else { 12 })
        .collect();
    assert!(told(&mut host, &some).is_empty());
    assert!(told(&mut host, &[150; 29]).is_empty(), "not yet");
    let words = told(&mut host, &[150; 200]);
    assert_eq!(words.len(), 1);
    assert!(
        words[0].contains("150 ms") && words[0].contains("F8"),
        "{words:?}"
    );
    assert!(host.card_name().is_some());
    // The processor's own pictures are not the card's.
    host.draw_by_processor();
    assert!(told(&mut host, &[150; 200]).is_empty());
}

/// The sea moves by the window's clock, in a game that stands still too, and only where the
/// card draws it.
#[test]
fn the_sea_has_the_window_draw_again_on_the_card_alone() {
    let mut plain = host_3d(game_view());
    let on_card = host_on_card(game_view());
    settle(&mut plain, 10_000);
    assert_eq!(plain.sea(), 0);
    let Some(mut host) = on_card else { return };
    settle(&mut host, 10_000);
    let step = host.sea();
    settle(&mut host, 10_050);
    assert_eq!(host.sea(), step, "not with each poll");
    settle(&mut host, 10_100);
    assert!(host.sea() > step);
    host.toggle_view();
    assert_eq!(host.sea(), 0, "the 2D view has no waves");
}
