//! The camera with a lens: what it shows, and that every place on its picture
//! is found again.

use client_core::scene::{self, TerrainLayer, CELL_UNITS, FIXED_PER_UNIT};
use client_core::view::ViewState;
use raster3d::{ground_at, Camera3, Laid};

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
            assert!(off < 0.6, "{off} pixels off at ({x}, {y})");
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
fn a_zoom_about_a_point_keeps_it_on_its_pixel_over_level_ground() {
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
    assert!((x - 700.0).hypot(y - 480.0) < 0.5, "({x}, {y})");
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
