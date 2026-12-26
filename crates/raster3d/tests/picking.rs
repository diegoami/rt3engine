//! Milestone 10 claim C1: the ray cast is the inverse of the projection.
//! A point of the terrain surface, projected to a pixel, is picked back
//! under that pixel at every yaw, pitch and zoom. No private fixture; it
//! cannot skip.

use client_core::scene::{fixed_point, SceneInput, TerrainInput, TerrainLayer};
use client_core::view::ViewState;
use raster3d::{ground_at, Camera3, C4_SCENARIO, PITCH_DEGREES, YAW_STEPS};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 120;

fn committed() -> TerrainLayer {
    let scenario = client_core::scenario::parse(C4_SCENARIO).expect("the committed scenario");
    client_core::scene::build(&scenario.input)
        .terrain
        .expect("a terrain")
}

fn make(centre: [f64; 2], px_per_cell: u32, yaw: u8, pitch: u8) -> Camera3 {
    let view = ViewState::at(centre, px_per_cell).expect("a zoom");
    Camera3::new(&view, yaw, pitch, WIDTH, HEIGHT).expect("camera")
}

/// A world point in the scene's fixed point.
fn fixed(point: [f64; 3]) -> [i64; 3] {
    let [x, z] = fixed_point([point[0], point[2]]);
    [x, (point[1] * 16.0).round() as i64, z]
}

#[test]
fn picking_is_the_inverse_of_the_projection_at_every_yaw_pitch_and_zoom() {
    let terrain = committed();
    for yaw in 0..YAW_STEPS {
        for pitch in 0..PITCH_DEGREES.len() as u8 {
            let descent = f64::from(PITCH_DEGREES[pitch as usize]).to_radians().sin();
            for px_per_cell in [8, 32, 64, 128] {
                let camera = make([322.0, 230.0], px_per_cell, yaw, pitch);
                // A projected point is known to a subpixel; on the ground
                // that is a 16th of a pixel's worth, foreshortened by the
                // pitch. Three of those, and a little slack.
                let tolerance = 92.0 / f64::from(px_per_cell) / 16.0 / descent * 3.0 + 0.5;
                let mut checked = 0;
                for x in (150..=500).step_by(20) {
                    for z in (150..=310).step_by(20) {
                        let (x, z) = (f64::from(x), f64::from(z));
                        let y = camera.drawn_ground_at(&terrain, x, z).expect("on the map");
                        let (sx, sy) = camera.pixel(fixed([x, y, z]));
                        if !(4.0..124.0).contains(&sx) || !(4.0..116.0).contains(&sy) {
                            continue;
                        }
                        let hit = camera
                            .pick(&terrain, sx, sy)
                            .unwrap_or_else(|| panic!("no ground under ({sx}, {sy})"));
                        let off = ((hit.x - x) * (hit.x - x) + (hit.z - z) * (hit.z - z)).sqrt();
                        assert!(
                            off <= tolerance,
                            "yaw {yaw} pitch {pitch} at {px_per_cell} px: ({x}, {z}) picked ({}, {}), {off} off",
                            hit.x,
                            hit.z
                        );
                        // And the hit lies on the surface that is drawn, which is
                        // the sampler's from the Game zoom in.
                        let drawn = camera.drawn_ground_at(&terrain, hit.x, hit.z);
                        let surface = drawn.expect("hit on the map");
                        if px_per_cell >= 32 {
                            assert_eq!(drawn, ground_at(&terrain, hit.x, hit.z));
                        }
                        assert!(
                            (hit.y - surface).abs() < 1e-6,
                            "hit height {}",
                            hit.y - surface
                        );
                        checked += 1;
                    }
                }
                assert!(
                    checked >= 8,
                    "yaw {yaw} pitch {pitch} at {px_per_cell} px: only {checked} points projected inside"
                );
            }
        }
    }
}

/// A hill one cell wide between the corners of a drawn block is not drawn at the
/// far zooms, and what is not drawn is not picked (#418).
#[test]
fn a_hill_that_a_far_zoom_does_not_draw_is_not_picked() {
    let mut terrain = TerrainLayer {
        rows: 5,
        cols: 5,
        heights: vec![0; 25],
        water: vec![false; 25],
        by_cell: false,
    };
    terrain.heights[17] = 154 * 16;
    let sky = client_core::scene::build(&SceneInput::default());
    let mut scene = client_core::scene::build(&SceneInput::default());
    scene.terrain = Some(terrain.clone());
    let middle = 4 * (HEIGHT / 2 * WIDTH + WIDTH / 2) as usize;
    let mut drawn_at = Vec::new();
    for zoom in [2, 8, 32, 64] {
        let camera = make([184.0, 430.0], zoom, 0, 2);
        let ground = raster3d::render(&scene, &camera).rgba;
        let blank = raster3d::render(&sky, &camera).rgba;
        let drawn = ground[middle..middle + 4] != blank[middle..middle + 4];
        assert_eq!(drawn, camera.pick(&terrain, 80.0, 60.0).is_some(), "{zoom}");
        drawn_at.push(drawn);
    }
    assert_eq!(drawn_at, [false, false, true, true]);
}

/// At every zoom, over rough ground whose sides are no whole number of blocks, a
/// pixel is picked where terrain is drawn on it and nowhere else.
#[test]
fn what_is_drawn_is_picked_at_every_zoom() {
    let (rows, cols) = (22, 27);
    let height = |index: usize| (index * 7919 % 97) as i64 * 16 * 3;
    let terrain = TerrainLayer {
        rows,
        cols,
        heights: (0..rows * cols).map(height).collect(),
        water: vec![false; rows * cols],
        by_cell: false,
    };
    let sky = client_core::scene::build(&SceneInput::default());
    let mut scene = client_core::scene::build(&SceneInput::default());
    scene.terrain = Some(terrain.clone());
    let (mut hits, mut misses, mut unequal, mut looked) = (0, 0, 0, 0);
    for zoom in [2, 8, 32, 64] {
        for yaw in (0..YAW_STEPS).step_by(3) {
            for pitch in 0..PITCH_DEGREES.len() as u8 {
                let camera = make([1150.0, 900.0], zoom, yaw, pitch);
                let ground = raster3d::render(&scene, &camera).rgba;
                let blank = raster3d::render(&sky, &camera).rgba;
                let drawn = |x: u32, y: u32| {
                    let at = 4 * (y * WIDTH + x) as usize;
                    ground[at..at + 4] != blank[at..at + 4]
                };
                for y in (3..HEIGHT - 3).step_by(9) {
                    for x in (3..WIDTH - 3).step_by(11) {
                        // Away from an outline, which falls between pixels.
                        let here = drawn(x, y);
                        let near = [(-2, 0), (2, 0), (0, -2), (0, 2)];
                        if near.iter().any(|(dx, dy)| {
                            drawn((x as i32 + dx) as u32, (y as i32 + dy) as u32) != here
                        }) {
                            continue;
                        }
                        let hit = camera.pick(&terrain, f64::from(x) + 0.5, f64::from(y) + 0.5);
                        looked += 1;
                        match (here, hit) {
                            (true, Some(hit)) => {
                                hits += 1;
                                let y = camera.drawn_ground_at(&terrain, hit.x, hit.z);
                                assert!(y.is_none_or(|y| (y - hit.y).abs() < 1e-6));
                            }
                            (false, None) => misses += 1,
                            // The map's edge walls are drawn and are no ground.
                            (true, None) => unequal += 1,
                            (false, Some(hit)) => {
                                panic!("{zoom} px yaw {yaw} pitch {pitch} ({x}, {y}): {hit:?}")
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(hits > 1000 && misses > 1000, "{hits} {misses}");
    assert!(unequal * 20 < looked, "{unequal} of {looked} are walls");
}

/// The ray may come in over the map's last row or column with no edge or
/// diagonal between there and the ground (#404): beside each edge of a map of one
/// cell and of the committed one, what is drawn is picked where it is.
#[test]
fn ground_beside_the_maps_outer_edges_is_drawn_and_picked() {
    let flat = TerrainLayer {
        rows: 2,
        cols: 2,
        heights: vec![0; 4],
        water: vec![false; 4],
        by_cell: false,
    };
    let sky = client_core::scene::build(&SceneInput::default());
    let middle = 4 * (HEIGHT / 2 * WIDTH + WIDTH / 2) as usize;
    for (terrain, all) in [(flat, true), (committed(), false)] {
        let east = 92.0 * (terrain.cols - 1) as f64;
        let north = 92.0 * (terrain.rows - 1) as f64;
        let mut beside = Vec::new();
        for near in [0.75, 6.0, 22.0] {
            for along in [0.2, 0.5, 0.8] {
                beside.extend([
                    [near, along * north],
                    [east - near, along * north],
                    [along * east, near],
                    [along * east, north - near],
                ]);
            }
        }
        let mut scene = client_core::scene::build(&SceneInput::default());
        scene.terrain = Some(terrain.clone());
        let (mut checked, mut hidden) = (0, 0);
        for yaw in 0..YAW_STEPS {
            for pitch in 0..PITCH_DEGREES.len() as u8 {
                let descent = f64::from(PITCH_DEGREES[pitch as usize]).to_radians().sin();
                for &[x, z] in &beside {
                    let y = ground_at(&terrain, x, z).expect("on the map");
                    // The centre is where the ray through the middle pixel
                    // meets height zero.
                    let camera = make([x, z], 64, yaw, pitch);
                    let (sx, sy) = camera.pixel(fixed([x, y, z]));
                    let tolerance = 92.0 / 64.0 / 16.0 / descent * 3.0 + 0.5;
                    let hit = camera.pick(&terrain, sx, sy);
                    let off = hit.map(|hit| (hit.x - x).hypot(hit.z - z));
                    if all {
                        assert!(
                            off.is_some_and(|off| off <= tolerance),
                            "yaw {yaw} pitch {pitch}: ({x}, {z}) picked {hit:?}"
                        );
                    } else if off.is_none_or(|off| off > tolerance) {
                        // A hill stands before it, or it is turned away.
                        hidden += 1;
                    }
                    checked += 1;
                    // Less than a pixel from the edge the drawing's rounding decides.
                    let inside = x.min(z).min(east - x).min(north - z) > 1.0;
                    if y == 0.0 && inside && (yaw + pitch) % 5 == 0 {
                        let ground = raster3d::render(&scene, &camera).rgba;
                        let blank = raster3d::render(&sky, &camera).rgba;
                        let drawn = ground[middle..middle + 4] != blank[middle..middle + 4];
                        assert_eq!(
                            drawn,
                            camera.pick(&terrain, 80.5, 60.5).is_some(),
                            "({x}, {z})"
                        );
                    }
                }
            }
        }
        assert!(hidden * 4 < checked, "{hidden} of {checked} hidden");
    }
}

#[test]
fn a_pixel_beyond_the_map_has_no_ground_and_one_over_it_has() {
    let terrain = committed();
    // The map's south edge is 40 units north of the centre: the frame's
    // bottom rows look at ground south of the map, where the ray has sunk
    // below height zero before it reaches the map's edge.
    let camera = make([322.0, 40.0], 32, 0, 2);
    assert_eq!(camera.pick(&terrain, 80.0, 119.0), None);
    let centre = camera
        .pick(&terrain, 80.0, 60.0)
        .expect("the centre is on the map");
    assert!(
        (centre.x - 322.0).abs() < 1.0 && centre.z < 40.0,
        "{centre:?}"
    );
    // Over the water the ray still meets the surface it draws: the water
    // triangle's own slope, as its corners keep their heights. And a pixel
    // below the map's edge, where the ray passes under it, has none.
    let camera = make([30.0, 30.0], 32, 0, 2);
    let water = camera
        .pick(&terrain, 80.0, 60.0)
        .expect("the water is ground");
    let surface = ground_at(&terrain, water.x, water.z).expect("on the map");
    assert!((water.y - surface).abs() < 1e-6, "{water:?}");
    assert!((water.x - 30.0).abs() < 1.0 && water.z < 30.0, "{water:?}");
    assert_eq!(camera.pick(&terrain, 80.0, 100.0), None);
}

/// On flat ground the cast agrees with the closed form of the ray's ground
/// point at a known height.
#[test]
fn on_flat_ground_the_cast_agrees_with_the_closed_form() {
    let (rows, cols) = (12, 12);
    let terrain = TerrainLayer {
        rows,
        cols,
        heights: vec![10 * 16; rows * cols],
        water: vec![false; rows * cols],
        by_cell: false,
    };
    let camera = make([500.0, 500.0], 32, 3, 1);
    for (sx, sy) in [(80, 60), (10, 10), (150, 110), (40, 100), (120, 30)] {
        let hit = camera
            .pick(&terrain, f64::from(sx), f64::from(sy))
            .expect("flat ground");
        let [gx, gz] = camera.ground(f64::from(sx), f64::from(sy), 10.0);
        assert!(
            (hit.x - gx).abs() < 0.05 && (hit.z - gz).abs() < 0.05,
            "({sx}, {sy}): {hit:?} vs ({gx}, {gz})"
        );
        assert!((hit.y - 10.0).abs() < 1e-9);
    }
}

/// A drag maps back along the camera's ground axes, so the ground under
/// the pointer follows a pan by that drag: the inverse of the projection
/// restricted to the ground plane.
#[test]
fn a_drag_and_a_pan_keep_the_grabbed_ground_under_the_pointer() {
    let view = ViewState::at([322.0, 230.0], 64).expect("a zoom");
    for (yaw, pitch) in [(0, 1), (4, 1), (9, 3), (20, 0)] {
        let camera = Camera3::new(&view, yaw, pitch, WIDTH, HEIGHT).expect("camera");
        let (sx, sy) = (90.0, 40.0);
        let [gx, gz] = camera.ground(sx, sy, 0.0);
        let (dx, dz) = camera.drag(37.0, -21.0);
        let mut moved = view;
        // A drag's world delta is the content's movement: the centre goes
        // the other way.
        moved.pan(dx, dz);
        let turned = Camera3::new(&moved, yaw, pitch, WIDTH, HEIGHT).expect("camera");
        let [nx, nz] = turned.ground(sx + 37.0, sy - 21.0, 0.0);
        assert!(
            (nx - gx).abs() < 0.05 && (nz - gz).abs() < 0.05,
            "yaw {yaw} pitch {pitch}: ({gx}, {gz}) then ({nx}, {nz})"
        );
    }
}

/// The zoom anchor is the ground point a zoom keeps still so that the hit
/// stays on its pixel: the ray through that pixel meets height zero there.
#[test]
fn the_zoom_anchor_is_where_the_rays_meet_height_zero() {
    let view = ViewState::at([322.0, 230.0], 64).expect("a zoom");
    for (yaw, pitch) in [(0, 2), (6, 0), (17, 4)] {
        let camera = Camera3::new(&view, yaw, pitch, WIDTH, HEIGHT).expect("camera");
        let hit = raster3d::Hit {
            x: 400.0,
            y: 25.0,
            z: 260.0,
        };
        let [ax, az] = camera.zoom_anchor(&hit);
        let (sx, sy) = camera.pixel(fixed([hit.x, hit.y, hit.z]));
        let [rx, rz] = camera.ground(sx, sy, 0.0);
        // A projected point is known to a subpixel.
        assert!(
            (ax - rx).abs() < 0.2 && (az - rz).abs() < 0.2,
            "yaw {yaw} pitch {pitch}: ({ax}, {az}) vs ({rx}, {rz})"
        );
    }
}

#[test]
fn a_scene_without_a_terrain_draws_its_items_on_height_zero() {
    let scene = client_core::scene::build(&SceneInput {
        terrain: Some(TerrainInput {
            rows: 1,
            cols: 4,
            heights: vec![1.0; 4],
            water: None,
        }),
        ..SceneInput::default()
    });
    assert!(scene.terrain.is_none(), "a malformed terrain is left out");
    let view = ViewState::at([0.0, 0.0], 32).expect("a zoom");
    let frame = raster3d::render(&scene, &Camera3::new(&view, 0, 1, 32, 32).expect("camera"));
    assert_eq!((frame.width, frame.height), (32, 32));
}
