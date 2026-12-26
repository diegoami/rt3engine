//! Milestone 10 claim C1: depth and coverage. A volume stands where its
//! projection puts it and hides what is behind it; the terrain covers the
//! ground it is seen over without gaps. No private fixture; it cannot skip.

use client_core::scene::{
    fixed_point, BuildingKind, Extent, FootprintInput, Item, Orientation, SceneInput, TerrainInput,
};
use client_core::view::ViewState;
use raster2d::palette;
use raster3d::{
    frame_hash_hex, ground_at, render, shaded, Camera3, C4_SCENARIO, VEHICLE_HEIGHT, VEHICLE_LIFT,
};

/// The outward normal of a roof.
const UP: [i128; 3] = [0, 1, 0];
/// The outward normal of a wall facing south.
const SOUTH: [i128; 3] = [0, 0, -1];
/// The outward normal of a wall facing west.
const WEST: [i128; 3] = [-1, 0, 0];

fn scene() -> client_core::scene::Scene {
    let scenario = client_core::scenario::parse(C4_SCENARIO).expect("the committed scenario");
    client_core::scene::build(&scenario.input)
}

fn make(centre: [f64; 2], px_per_cell: u32, yaw: u8, pitch: u8, size: u32) -> Camera3 {
    let view = ViewState::at(centre, px_per_cell).expect("a zoom");
    Camera3::new(&view, yaw, pitch, size, size).expect("camera")
}

/// The colour of `base` under any of the `normals`.
fn shades(base: [u8; 3], normals: &[[i128; 3]]) -> Vec<[u8; 3]> {
    normals.iter().map(|normal| shaded(base, *normal)).collect()
}

/// Every train of the scene is drawn where its projection puts it: the
/// pixel over each vehicle's roof centre is that vehicle's roof colour.
#[test]
fn the_train_is_drawn_where_its_projection_puts_it() {
    let scene = scene();
    let terrain = scene.terrain.as_ref().expect("terrain");
    let scenario = client_core::scenario::parse(C4_SCENARIO).expect("the committed scenario");
    let view = ViewState::at(scenario.view.centre, scenario.view.px_per_cell).expect("a zoom");
    for (yaw, pitch) in [
        (raster3d::DEFAULT_YAW, raster3d::DEFAULT_PITCH),
        (0, 2),
        (11, 0),
        (25, 4),
    ] {
        let camera = Camera3::new(&view, yaw, pitch, scenario.view.width, scenario.view.height)
            .expect("camera");
        let frame = render(&scene, &camera);
        let trains: Vec<_> = scene
            .items
            .iter()
            .filter(|item| matches!(item, Item::Train { .. }))
            .collect();
        assert_eq!(trains.len(), 1);
        let Item::Train { vehicles, .. } = trains[0] else {
            unreachable!()
        };
        assert!(vehicles.len() >= 2, "a locomotive and cars");
        for (index, quads) in vehicles.iter().enumerate() {
            let base = if index == 0 {
                palette::LOCOMOTIVE
            } else {
                palette::CAR
            };
            for quad in quads {
                // The roof's centre: the mean of its corners, each over the
                // ground at that corner as the volume stands.
                let corners: Vec<[f64; 2]> = quad
                    .iter()
                    .map(|corner| [corner[0] as f64 / 16.0, corner[1] as f64 / 16.0])
                    .collect();
                let centre = corners.iter().fold([0.0, 0.0], |sum, corner| {
                    [sum[0] + corner[0] / 4.0, sum[1] + corner[1] / 4.0]
                });
                let roof: f64 = corners
                    .iter()
                    .map(|corner| {
                        ground_at(terrain, corner[0], corner[1]).expect("on the map")
                            + (VEHICLE_LIFT + VEHICLE_HEIGHT) as f64
                    })
                    .sum::<f64>()
                    / 4.0;
                let (sx, sy) = camera.pixel(fixed_point(centre).to_3d(roof));
                let (x, y) = (sx.floor() as u32, sy.floor() as u32);
                assert!(
                    x < frame.width && y < frame.height,
                    "yaw {yaw} pitch {pitch}: vehicle {index} at ({sx}, {sy}) is off the frame"
                );
                // At the steepest pitch the roof is its widest, and the
                // pixel over its centre is the roof. At the shallow pitches
                // the roof is a sliver under two pixels deep, so the pixel
                // may fall on a face of the same vehicle.
                let pixel = frame.pixel(x, y);
                if pitch == 4 {
                    assert_eq!(
                        pixel,
                        shaded(base, UP),
                        "yaw {yaw} pitch {pitch}: vehicle {index} at ({x}, {y})"
                    );
                } else {
                    let faces = shades(base, &[UP, SOUTH, WEST]);
                    assert!(
                        faces.contains(&pixel),
                        "yaw {yaw} pitch {pitch}: vehicle {index} at ({x}, {y}): {pixel:?}"
                    );
                }
            }
        }
    }
}

/// Two corners of a world point on the ground, as the camera takes them.
trait ToPoint {
    fn to_3d(self, height: f64) -> [i64; 3];
}

impl ToPoint for [i64; 2] {
    fn to_3d(self, height: f64) -> [i64; 3] {
        [self[0], (height * 16.0).round() as i64, self[1]]
    }
}

/// A nearer volume hides the one behind it: the pixel over the far
/// building's roof shows the station in front of it, and the building once
/// the station is gone.
#[test]
fn a_nearer_volume_hides_the_one_behind_it() {
    let footprint =
        |slot: usize, kind: BuildingKind, centre: [f64; 2], half: [f64; 2]| FootprintInput {
            slot,
            kind,
            centre,
            heading: 0.0,
            half_extent: half,
            orientation: Orientation::Declared,
            extent: Extent::Declared,
        };
    let terrain = SceneInput {
        terrain: Some(TerrainInput {
            rows: 20,
            cols: 20,
            heights: vec![10.0; 400],
            water: None,
        }),
        ..SceneInput::default()
    };
    let (building, station) = (
        footprint(1, BuildingKind::Building, [500.0, 305.0], [22.0, 16.0]),
        footprint(2, BuildingKind::Station, [500.0, 300.0], [30.0, 12.0]),
    );
    let camera = make([500.0, 290.0], 128, 0, 1, 160);
    let roof = fixed_point([500.0, 305.0]).to_3d(10.0 + raster3d::BUILDING_HEIGHT as f64);
    let (sx, sy) = camera.pixel(roof);
    let (x, y) = (sx.floor() as u32, sy.floor() as u32);

    let both = render(
        &client_core::scene::build(&SceneInput {
            footprints: vec![building.clone(), station.clone()],
            ..terrain.clone()
        }),
        &camera,
    );
    let station_faces = shades(palette::STATION_MARKER, &[UP, SOUTH]);
    assert!(
        station_faces.contains(&both.pixel(x, y)),
        "behind the station the pixel is the station's: {:?}",
        both.pixel(x, y)
    );
    let alone = render(
        &client_core::scene::build(&SceneInput {
            footprints: vec![building.clone()],
            ..terrain.clone()
        }),
        &camera,
    );
    assert_eq!(alone.pixel(x, y), shaded(palette::FOOTPRINT_HATCH, UP));
    assert_ne!(frame_hash_hex(&both), frame_hash_hex(&alone));
}

/// The terrain fills the frame where the frame is over it, at the zooms
/// that decimate the mesh as well as those that do not: a pixel whose ray
/// meets the ground well inside the map shows ground, never the
/// background.
#[test]
fn the_terrain_covers_the_ground_without_gaps() {
    let scene = scene();
    let terrain = scene.terrain.as_ref().expect("terrain");
    for (px_per_cell, size) in [(1, 64), (8, 96), (64, 96), (256, 160)] {
        let camera = make([322.0, 300.0], px_per_cell, 0, 1, size);
        let frame = render(&scene, &camera);
        let mut over = 0;
        for y in 0..size {
            for x in 0..size {
                let Some(hit) = camera.pick(terrain, f64::from(x) + 0.5, f64::from(y) + 0.5) else {
                    continue;
                };
                // A cell inside the border, clear of the silhouette.
                let inside = hit.x > 92.0 && hit.z > 92.0 && hit.x < 552.0 && hit.z < 368.0;
                if !inside {
                    continue;
                }
                over += 1;
                assert_ne!(
                    frame.pixel(x, y),
                    palette::BACKGROUND,
                    "{px_per_cell} px per cell: a gap at ({x}, {y}) over {:?}",
                    (hit.x, hit.z)
                );
            }
        }
        assert!(
            over >= 6,
            "{px_per_cell} px per cell: only {over} pixels over the map"
        );
    }
}

/// The map's edge walls close the slab: seen from outside its south edge,
/// the pixels under the edge are the wall, not the background.
#[test]
fn the_map_s_edge_walls_close_the_slab() {
    let scene = scene();
    // The centre sits on the south edge, so the rows under it look at the
    // wall's outside, below the ground.
    let camera = make([322.0, 20.0], 32, 0, 2, 96);
    let frame = render(&scene, &camera);
    let wall = shades([40, 44, 52], &[SOUTH, [1, 0, 0], [-1, 0, 0], UP]);
    let painted = (48..96)
        .flat_map(|y| (32..64).map(move |x| (x, y)))
        .filter(|(x, y)| wall.contains(&frame.pixel(*x, *y)))
        .count();
    assert!(
        painted > 100,
        "the south wall is drawn below the edge: {painted}"
    );
    // Seen from the north side, the same wall is a back face: the frame's
    // bottom rows there are background or ground, never the wall's outside.
    let camera = make([322.0, 440.0], 32, 16, 2, 96);
    let frame = render(&scene, &camera);
    let painted = (48..96)
        .flat_map(|y| (32..64).map(move |x| (x, y)))
        .filter(|(x, y)| wall.contains(&frame.pixel(*x, *y)))
        .count();
    assert_eq!(painted, 0, "the south wall is not seen from the north");
}
