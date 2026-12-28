//! The camera with a lens: what it shows, and that every place on its picture
//! is found again.

use client_core::scene::{self, RailPoint, Raised, TerrainLayer, CELL_UNITS, FIXED_PER_UNIT};
use client_core::view::ViewState;
use raster3d::{ground_at, Camera3, Laid, Layer, DEFAULT_PITCH};

const SIDE: usize = 65;

/// Hills of up to 300 units, some of them steep.
fn hills() -> TerrainLayer {
    let height = |row: usize, col: usize| {
        let (x, z) = (col as f64 / 5.0, row as f64 / 7.0);
        ((x.sin() * z.cos() + 1.0) * 150.0 * FIXED_PER_UNIT as f64) as i64
    };
    TerrainLayer {
        rows: SIDE,
        cols: SIDE,
        heights: (0..SIDE * SIDE)
            .map(|at| height(at / SIDE, at % SIDE))
            .collect(),
        water: vec![false; SIDE * SIDE],
        by_cell: true,
    }
}

const MIDDLE: f64 = 32.0 * CELL_UNITS as f64;

fn cameras() -> impl Iterator<Item = Camera3> {
    let zooms = [2, 8, 32, 64, 128, 256];
    zooms.into_iter().flat_map(|zoom| {
        (0..32).step_by(5).flat_map(move |yaw| {
            (0..5).map(move |pitch| {
                let view = ViewState::at([MIDDLE + 37.0, MIDDLE - 210.0], zoom).unwrap();
                let camera = Camera3::new(&view, yaw, pitch, 1000, 700).unwrap();
                camera.with_lens(1.0, Some(&hills()))
            })
        })
    })
}

fn fixed([x, y, z]: [f64; 3]) -> [i64; 3] {
    [x, y, z].map(|value| (value * FIXED_PER_UNIT as f64).round() as i64)
}

#[test]
fn what_a_pixel_picks_is_on_that_pixel_and_on_the_ground() {
    let terrain = hills();
    let mut found = 0;
    for camera in cameras() {
        for (x, y) in (0..700).step_by(77).map(|y| (y as f64 * 1.4, y as f64)) {
            let Some(hit) = camera.pick(&terrain, x, y) else {
                continue;
            };
            found += 1;
            let ground = ground_at(&terrain, hit.x, hit.z).unwrap();
            assert!((ground - hit.y).abs() < 1e-3, "{ground} and {}", hit.y);
            let (px, py) = camera.pixel(fixed([hit.x, hit.y, hit.z]));
            let off = (px - x).hypot(py - y);
            // A sixteenth of a unit just under a low eye is most of a pixel.
            assert!(off < 1.0, "{off} pixels off at ({x}, {y})");
        }
    }
    assert!(found > 1000, "{found}");
}

/// The first ground there is: nothing on the way to it is under the ground.
#[test]
fn nothing_stands_before_what_is_picked() {
    let terrain = hills();
    for camera in cameras() {
        let eye = camera.sighted().unwrap().eye;
        let over = ground_at(&terrain, eye[0], eye[2]);
        assert!(over.is_none_or(|ground| eye[1] > ground + 5.0), "{eye:?}");
        for (x, y) in [(500.0, 350.0), (100.0, 600.0), (900.0, 200.0)] {
            let Some(hit) = camera.pick(&terrain, x, y) else {
                continue;
            };
            for part in 1..200 {
                let part = f64::from(part) / 200.0;
                let to = [hit.x, hit.y, hit.z];
                let at: [f64; 3] =
                    std::array::from_fn(|axis| eye[axis] + (to[axis] - eye[axis]) * part);
                if let Some(ground) = ground_at(&terrain, at[0], at[2]) {
                    assert!(at[1] > ground - 1e-3, "{part} of the way");
                }
            }
        }
    }
}

#[test]
fn a_cell_in_the_middle_is_as_wide_as_the_zoom_says_and_a_nearer_one_wider() {
    for zoom in [8, 32, 256] {
        let view = ViewState::at([MIDDLE, MIDDLE], zoom).unwrap();
        let camera = Camera3::new(&view, 0, 2, 1000, 700).unwrap();
        let camera = camera.with_lens(1.0, None);
        let wide = |z: f64| {
            let half = CELL_UNITS as f64 / 2.0;
            let [a, b] = [-half, half].map(|by| camera.pixel(fixed([MIDDLE + by, 0.0, z])));
            b.0 - a.0
        };
        assert!((wide(MIDDLE) - f64::from(zoom)).abs() < 0.2);
        let by = 2000.0 / f64::from(zoom).sqrt() / 2.0;
        let (near, far) = (wide(MIDDLE - by), wide(MIDDLE + by));
        assert!(near > wide(MIDDLE) && wide(MIDDLE) > far);
        assert_eq!(camera.pixel(fixed([MIDDLE, 0.0, MIDDLE])), (500.0, 350.0));
    }
}

#[test]
fn a_zoom_about_a_point_keeps_it_near_its_pixel_over_level_ground() {
    let mut level = hills();
    level.heights.fill(100 * scene::HEIGHT_FIXED_PER_UNIT);
    let mut view = ViewState::at([MIDDLE, MIDDLE], 32).unwrap();
    let seen = |view: &ViewState| {
        let camera = Camera3::of(view, 1000, 700).unwrap();
        camera.with_lens(1.0, Some(&level))
    };
    let hit = seen(&view).pick(&level, 700.0, 480.0).unwrap();
    view.zoom(1, seen(&view).zoom_anchor(&hit));
    let (x, y) = seen(&view).pixel(fixed([hit.x, hit.y, hit.z]));
    // The tilt goes with the zoom, and the host puts right what that moves.
    assert!((x - 700.0).hypot(y - 480.0) < 25.0, "({x}, {y})");
}

#[test]
fn what_is_behind_the_eye_is_nowhere_on_the_picture() {
    for camera in cameras() {
        let seen = camera.sighted().unwrap();
        let behind: [f64; 3] =
            std::array::from_fn(|axis| seen.eye[axis] - seen.forward[axis] * 50.0);
        let (x, y) = camera.pixel(fixed(behind));
        let on = (0.0..1000.0).contains(&x) && (0.0..700.0).contains(&y);
        assert!(!on, "({x}, {y})");
    }
}

/// The view above the horizon has no ground: it is far off, not behind.
#[test]
fn a_ray_over_the_horizon_meets_the_ground_far_ahead() {
    let view = ViewState::at([MIDDLE, MIDDLE], 32).unwrap();
    let camera = Camera3::new(&view, 0, 0, 1000, 700).unwrap();
    let camera = camera.with_lens(1.0, None);
    let [_, z] = camera.ground(500.0, 0.0, 0.0);
    assert!(z > 1.0e6, "{z}");
    assert!(camera.pick(&hills(), 500.0, 0.0).is_none());
}

/// Track is given as faces that lie on the ground, the same for every turn.
#[test]
fn track_is_laid_out_in_the_world() {
    let terrain = hills();
    let line = [[MIDDLE - 200.0, MIDDLE], [MIDDLE + 200.0, MIDDLE + 90.0]];
    let input = scene::SceneInput {
        player_track: vec![scene::PlayerPathInput {
            path: 0,
            points: line.to_vec(),
            grades: Vec::new(),
            raised: Vec::new(),
            double: Vec::new(),
        }],
        ..scene::SceneInput::default()
    };
    let scene = scene::build(&input);
    let laid = |yaw, pitch, reach| {
        let view = ViewState::at([MIDDLE, MIDDLE], 64).unwrap();
        let camera = Camera3::new(&view, yaw, pitch, 1000, 700).unwrap();
        let camera = camera.with_lens(1.0, Some(&terrain)).reaching(reach);
        raster3d::solids(&scene, Laid::Track, Some(&terrain), &camera)
    };
    let all = laid(3, 2, 5000.0);
    assert!(all.len() > 200, "{}", all.len());
    let mut high = 0;
    for solid in &all {
        for [x, y, z] in solid.corners {
            let [x, y, z] = [x, y, z].map(|value| value as f64 / FIXED_PER_UNIT as f64);
            let over = y - ground_at(&terrain, x, z).unwrap();
            // Only the buffers at the two ends stand up.
            assert!((-2.0..20.0).contains(&over), "{over} over the ground");
            high += usize::from(over > 4.0);
        }
    }
    assert!(high < 100, "{high} corners high up");
    let boxes = {
        let view = ViewState::at([MIDDLE, MIDDLE], 64).unwrap();
        let camera = Camera3::of(&view, 1000, 700).unwrap();
        let camera = camera.with_lens(1.0, Some(&terrain));
        raster3d::solids(&scene, Laid::Boxes, Some(&terrain), &camera)
    };
    assert!(boxes.is_empty(), "track is no box");
    assert_eq!(all, laid(20, 0, 5000.0));
    // Farther off than the reach nothing is laid.
    let view = ViewState::at([MIDDLE + 2500.0, MIDDLE], 64).unwrap();
    let camera = Camera3::of(&view, 1000, 700).unwrap();
    let camera = camera.with_lens(1.0, Some(&terrain)).reaching(500.0);
    assert!(raster3d::solids(&scene, Laid::Track, Some(&terrain), &camera).is_empty());
}

/// A mountain where the eye would be lifts it, and the view with it.
#[test]
fn the_eye_is_never_inside_a_mountain() {
    let mut terrain = hills();
    terrain.heights.fill(0);
    let view = ViewState::at([MIDDLE, MIDDLE], 64).unwrap();
    let low = Camera3::new(&view, 0, 1, 1000, 700).unwrap();
    let eye = low.with_lens(1.0, Some(&terrain)).sighted().unwrap().eye;
    let cell = |at: f64| (at / CELL_UNITS as f64).round() as usize;
    let (row, col) = (cell(eye[2]), cell(eye[0]));
    for north in row - 1..=row + 1 {
        for east in col - 1..=col + 1 {
            terrain.heights[north * SIDE + east] = 900 * scene::HEIGHT_FIXED_PER_UNIT;
        }
    }
    let lifted = low.with_lens(1.0, Some(&terrain)).sighted().unwrap().eye;
    assert_eq!((lifted[0], lifted[2]), (eye[0], eye[2]));
    assert!(lifted[1] > 900.0, "{} over the ground", lifted[1]);
}

/// The original's own places, read from its memory over ground 88.6 units high:
/// how high its eye was and how far down it looked.
#[test]
fn the_camera_goes_the_way_of_the_originals() {
    let mut level = hills();
    level
        .heights
        .fill((88.6 * FIXED_PER_UNIT as f64).round() as i64);
    let places = [
        (119.1, 5.7, 36.0),
        (134.4, 19.1, 140.0),
        (301.2, 27.4, 462.0),
        (653.7, 34.5, 998.0),
        (1_811.6, 45.3, 2_424.0),
        (4_076.8, 56.1, 4_805.0),
        (12_124.1, 76.0, 12_404.0),
        (33_618.9, 84.3, 33_700.0),
    ];
    for (height, down, away) in places {
        let view = ViewState::at([MIDDLE, MIDDLE], 32).unwrap();
        let camera = Camera3::new(&view, 0, DEFAULT_PITCH, 1024, 768).unwrap();
        // So large that the middle is as far away as the original's was.
        let by = raster3d::FOCAL_HEIGHTS * 768.0 / away * CELL_UNITS as f64 / 32.0;
        let seen = camera.with_lens(by, Some(&level)).sighted().unwrap();
        let tilt = (-seen.forward[1]).asin().to_degrees();
        assert!((tilt - down).abs() < 0.7, "{tilt} degrees, not {down}");
        let off = (seen.eye[1] - height).abs() / height;
        assert!(off < 0.03, "{} high, not {height}", seen.eye[1]);
    }
}

/// What is being drawn is track too, with a tint for each of its pieces.
#[test]
fn a_draft_is_tinted_piece_by_piece() {
    let terrain = hills();
    let line = |from: f64| scene::PlayerPathInput {
        path: 0,
        points: vec![[from, 800.0], [from, 1000.0]],
        grades: Vec::new(),
        raised: Vec::new(),
        double: Vec::new(),
    };
    let input = scene::SceneInput {
        player_track: vec![line(800.0)],
        draft_track: vec![line(950.0)],
        ..scene::SceneInput::default()
    };
    let scene = scene::build(&input);
    let view = ViewState::at([900.0, 900.0], 64).unwrap();
    let camera = Camera3::of(&view, 1000, 700).unwrap();
    let camera = camera.with_lens(1.0, Some(&terrain));
    let asked = std::cell::RefCell::new(Vec::new());
    let tints = |part: &raster3d::Stretch| {
        asked.borrow_mut().push(*part);
        Some([if part.draft { 200 } else { 100 }, 0, 0])
    };
    let (solids, strips) = raster3d::track_in_strips(&scene, Some(&terrain), &camera, Some(&tints));
    assert!(solids.is_empty(), "no dashes");
    let asked = asked.into_inner();
    let drafts = asked.iter().filter(|part| part.draft);
    assert_eq!((asked.len(), drafts.count()), (12, 6), "33 units each");
    for part in &asked {
        let [from, to] = part.ends;
        assert!((to[2] - from[2] - 100.0 / 3.0).abs() < 0.1);
        let ground = raster3d::ground_at(&terrain, from[0], from[2]).unwrap();
        assert!((from[1] - ground).abs() < 0.5);
    }
    let red = |face: &raster3d::Strip| face.tint.map(|tint| tint[0]);
    for face in &strips.faces {
        let draft = face.corners[0][0] > 875 * 16;
        assert_eq!(red(face), Some(if draft { 200 } else { 100 }));
    }
    assert_eq!(strips.stops.len(), 4);
}

/// With the original's sheet track lies on a bank, over hills and through a bend: gravel
/// under sleepers under rails, each at its place on the sheet, and an end that meets
/// nothing is given apart.
#[test]
fn track_is_laid_in_strips_of_the_originals_sheet() {
    let terrain = hills();
    let path = |path, points: Vec<[f64; 2]>| scene::PlayerPathInput {
        path,
        points,
        grades: Vec::new(),
        raised: Vec::new(),
        double: Vec::new(),
    };
    let line = [[600.0, 800.0], [900.0, 900.0], [1200.0, 850.0]];
    let side = [[900.0, 900.0], [900.0, 1200.0]];
    let input = scene::SceneInput {
        player_track: vec![path(0, line.to_vec()), path(1, side.to_vec())],
        ..scene::SceneInput::default()
    };
    let scene = scene::build(&input);
    let view = ViewState::at([900.0, 900.0], 64).unwrap();
    let camera = Camera3::of(&view, 1000, 700).unwrap();
    let camera = camera.with_lens(1.0, Some(&terrain));
    let (solids, strips) = raster3d::track_in_strips(&scene, Some(&terrain), &camera, None);
    assert!(solids.is_empty(), "no declared bed, rail, plate or buffer");
    let unit = |value: i64| value as f64 / 16.0;
    let mut high = [(f64::MAX, f64::MIN); 3];
    let mut across = [(1.0f32, 0.0f32); 3];
    for face in &strips.faces {
        let nth = face.layer as usize;
        for (corner, on) in face.corners.iter().zip(face.on) {
            let [x, y, z] = corner.map(unit);
            let ground = raster3d::ground_at(&terrain, x, z).expect("on the map");
            let over = y - ground;
            high[nth] = (high[nth].0.min(over), high[nth].1.max(over));
            across[nth] = (across[nth].0.min(on[0]), across[nth].1.max(on[0]));
            assert!(on[0].is_finite() && on[1].abs() < 60.0, "{on:?}");
            // No farther from its line than the bank goes, or a bend's outer corner.
            let from = [line[0], line[1], line[2], side[1]];
            let near = [(from[0], from[1]), (from[1], from[2]), (from[1], from[3])]
                .map(|(a, b)| {
                    let by = [b[0] - a[0], b[1] - a[1]];
                    let part =
                        ((x - a[0]) * by[0] + (z - a[1]) * by[1]) / (by[0] * by[0] + by[1] * by[1]);
                    let part = part.clamp(0.0, 1.0);
                    (x - a[0] - by[0] * part).hypot(z - a[1] - by[1] * part)
                })
                .into_iter()
                .fold(f64::MAX, f64::min);
            assert!(
                near < [20.5, 6.5, 6.5][nth],
                "layer {nth} is {near} from the line"
            );
        }
    }
    let [gravel, sleepers, rails] = high;
    assert!(gravel.0 >= 0.0 && gravel.1 < sleepers.0 + 0.1, "{high:?}");
    assert!(sleepers.1 < rails.0 + 0.1 && rails.1 <= 2.2, "{high:?}");
    assert!(
        across[0].0 >= 0.5 && across[0].1 <= 1.0,
        "gravel at {:?}",
        across[0]
    );
    assert!(across[1].1 < 0.125 && across[2] == across[1], "{across:?}");
    // The branch begins on the line, and three ends are free.
    let mut ends: Vec<[f64; 2]> = strips
        .stops
        .iter()
        .map(|one| [one.at[0], one.at[2]])
        .collect();
    ends.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(ends, [[600.0, 800.0], [900.0, 1200.0], [1200.0, 850.0]]);
    let north = strips.stops.iter().find(|one| one.at[2] == 1200.0).unwrap();
    assert_eq!((north.along, north.double), ([0.0, 1.0], false));
}

/// A ramp has walls from its bank down into the ground on both sides: gravel where it is
/// low, and stones where it is high.
#[test]
fn a_ramp_stands_on_walls_that_reach_the_ground() {
    let flat = TerrainLayer {
        heights: vec![0; SIDE * SIDE],
        ..hills()
    };
    let walls = |top: f64| {
        let points = [([600.0, 800.0], 0.0, 0.0), ([1000.0, 800.0], 400.0, top)];
        let points = points.map(|(at, along, height)| RailPoint { at, along, height });
        let input = scene::SceneInput {
            player_track: vec![scene::PlayerPathInput {
                path: 0,
                points: vec![[600.0, 800.0], [1000.0, 800.0]],
                grades: Vec::new(),
                raised: vec![Raised {
                    bridge: None,
                    points: points.to_vec(),
                }],
                double: Vec::new(),
            }],
            ..scene::SceneInput::default()
        };
        let view = ViewState::at([800.0, 800.0], 64).unwrap();
        let camera = Camera3::of(&view, 1000, 700).unwrap();
        let camera = camera.with_lens(1.0, Some(&flat));
        let (_, strips) =
            raster3d::track_in_strips(&scene::build(&input), Some(&flat), &camera, None);
        // What of the bank does not lie on the track's own level.
        let unit = |corner: [i64; 3]| corner.map(|value| value as f64 / 16.0);
        let over = |[x, y, _]: [f64; 3]| (x - 600.0) / 400.0 * top - y;
        let steep = strips.faces.into_iter().filter(|face| {
            face.layer == Layer::Gravel && face.corners.iter().any(|one| over(unit(*one)) > 0.5)
        });
        let corners = steep.flat_map(|face| face.corners.map(unit).into_iter().zip(face.on));
        corners.collect::<Vec<_>>()
    };
    let high = walls(60.0);
    let at_the_end = |side: f64| {
        let end = high
            .iter()
            .filter(|([x, _, z], _)| *x > 999.0 && (z - 800.0) * side > 0.0);
        let heights: Vec<f64> = end.map(|([_, y, _], _)| *y).collect();
        let [low, top] = [f64::min, f64::max].map(|pick| heights.iter().copied().reduce(pick));
        (low.unwrap(), top.unwrap())
    };
    for side in [-1.0, 1.0] {
        let (low, top) = at_the_end(side);
        assert!(low < 0.0 && low > -30.0, "its foot is at {low}");
        assert!((top - 61.4).abs() < 0.2, "its top is at {top}");
    }
    assert!(
        high.iter().all(|(_, on)| on[0] < 0.25),
        "stones, from their part of the sheet"
    );
    for ([_, y, z], _) in &high {
        let out = (z - 800.0).abs();
        assert!((11.8..45.0).contains(&out), "{out} beside the track at {y}");
    }
    let low = walls(4.0);
    assert!(
        !low.is_empty() && low.iter().all(|(_, on)| on[0] > 0.85),
        "gravel"
    );
}

/// A view that leans by a whole step of the yaw is the view of the next step, and one that is
/// raised looks steeper down at the same place.
#[test]
fn a_view_that_leans_turns_and_looks_down_about_the_same_place() {
    let terrain = hills();
    let view = ViewState::at([MIDDLE, MIDDLE], 256).unwrap();
    let camera = |yaw, lean| {
        let camera = Camera3::new(&view, yaw, DEFAULT_PITCH, 1000, 700).unwrap();
        camera.leaning(lean).with_lens(1.0, Some(&terrain))
    };
    let near = |a: Camera3, b: Camera3| {
        let (a, b) = (a.sighted().unwrap(), b.sighted().unwrap());
        (0..3).all(|axis| (a.eye[axis] - b.eye[axis]).abs() < 0.5)
    };
    assert!(near(camera(4, [11.25, 0.0]), camera(5, [0.0; 2])));
    assert!(near(camera(31, [22.5, 0.0]), camera(1, [0.0; 2])));
    let [flat, steep] = [0.0, 24.0].map(|raise| camera(4, [0.0, raise]).sighted().unwrap());
    let down = |of: raster3d::Sighted| (-of.forward[1]).asin().to_degrees();
    assert!((down(steep) - down(flat) - 24.0).abs() < 0.1);
    assert!(steep.eye[1] > flat.eye[1]);
}
