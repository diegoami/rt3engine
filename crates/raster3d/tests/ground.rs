//! The painted ground (`docs/evidence/ground-picture-v1.md`) on a made-up map:
//! which way round the picture lies, its water, its light, and that a view
//! without one is drawn as before.

use client_core::scene::{build, Scene, SceneInput, TerrainInput};
use client_core::view::ViewState;
use raster3d::{backdrop, backdrop_on, Camera3, Frame, Painted, RIVER, SEA, SKY};

const CELLS: usize = 32;
const PIXELS: u32 = 8;

/// `CELLS` by `CELLS` cells of land at height 100 but for the cells `wet`.
fn scene(height: impl Fn(usize, usize) -> f64, wet: impl Fn(usize, usize) -> bool) -> Scene {
    let side = CELLS + 1;
    let vertices = || (0..side * side).map(|at| (at / side, at % side));
    build(&SceneInput {
        terrain: Some(TerrainInput {
            rows: side,
            cols: side,
            heights: vertices().map(|(row, col)| height(row, col)).collect(),
            water: Some(vertices().map(|(row, col)| wet(row, col)).collect()),
        }),
        ..SceneInput::default()
    })
}

/// Red in the north west, green in the north east, blue in the south west and
/// grey in the south east.
fn quarters() -> Vec<u8> {
    (0..64 * 64)
        .flat_map(|at| match (at / 64 < 32, at % 64 < 32) {
            (true, true) => [200, 0, 0, 60],
            (true, false) => [0, 200, 0, 60],
            (false, true) => [0, 0, 200, 60],
            (false, false) => [120, 120, 120, 60],
        })
        .collect()
}

fn grey() -> Vec<u8> {
    [120, 120, 120, 60].repeat(64 * 64)
}

/// The whole map from the south, as steep as the view goes.
fn camera() -> Camera3 {
    let middle = CELLS as f64 * 46.0;
    let mut view = ViewState::at([middle, middle], PIXELS).expect("a zoom");
    view.turn(-i32::from(view.yaw()), 4 - i32::from(view.pitch()));
    Camera3::of(&view, 400, 400).expect("a camera")
}

fn drawn(scene: &Scene, picture: &[u8], rivers: &[bool]) -> Frame {
    let terrain = scene.terrain.as_ref().expect("a terrain");
    let ground = Painted::new(64, picture, terrain, rivers).expect("a ground");
    backdrop_on(scene, &camera(), Some(&ground)).frame
}

/// The colour over a place, in cells from the south west.
fn at(frame: &Frame, east: f64, north: f64, height: f64) -> [u8; 3] {
    let point = [east * 92.0 * 16.0, height * 16.0, north * 92.0 * 16.0];
    let (x, y) = camera().pixel(point.map(|value| value as i64));
    let index = (y as usize * frame.width as usize + x as usize) * 4;
    [0, 1, 2].map(|channel| frame.rgba[index + channel])
}

#[test]
fn the_picture_lies_north_up_over_the_whole_map() {
    let frame = drawn(&scene(|_, _| 100.0, |_, _| false), &quarters(), &[]);
    let main = |colour: [u8; 3]| (0..3).max_by_key(|&channel| colour[channel]);
    assert_eq!(
        main(at(&frame, 4.0, 28.0, 100.0)),
        Some(0),
        "north west is red"
    );
    assert_eq!(
        main(at(&frame, 28.0, 28.0, 100.0)),
        Some(1),
        "north east is green"
    );
    assert_eq!(
        main(at(&frame, 4.0, 4.0, 100.0)),
        Some(2),
        "south west is blue"
    );
    let [r, g, b] = at(&frame, 28.0, 4.0, 100.0);
    assert!(
        r == g && g == b && r > 40,
        "south east is grey: {r} {g} {b}"
    );
    assert_eq!(frame.rgba[..3], SKY, "the sky's colour beyond the map");
}

#[test]
fn the_sea_and_a_river_have_the_colours_of_the_original() {
    let wet = |row: usize, col: usize| row < 8 || (14..17).contains(&col);
    let side = CELLS + 1;
    let river: Vec<bool> = (0..side * side)
        .map(|at| (14..17).contains(&(at % side)) && at / side >= 8)
        .collect();
    let frame = drawn(&scene(|_, _| 0.0, wet), &grey(), &river);
    assert_eq!(at(&frame, 4.0, 4.0, 0.0), SEA);
    assert_eq!(at(&frame, 15.5, 20.0, 0.0), RIVER);
    let land = at(&frame, 26.0, 20.0, 0.0);
    assert!(land != SEA && land != RIVER, "{land:?}");
}

/// A coast that runs slantwise: its cells are stairs, the drawn shore is not.
#[test]
fn a_slanting_shore_has_no_stairs() {
    let frame = drawn(&scene(|_, _| 0.0, |row, col| row < col), &grey(), &[]);
    // How far east the sea begins on lines a quarter of a cell apart.
    let shores: Vec<f64> = (0..32)
        .map(|step| {
            let north = 12.0 + f64::from(step) / 4.0;
            let begins = (0..320)
                .map(|east| f64::from(east) / 10.0)
                .find(|&east| at(&frame, east, north, 0.0) == SEA);
            begins.expect("sea") - north
        })
        .collect();
    let least = shores.iter().copied().fold(f64::INFINITY, f64::min);
    let most = shores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // Stairs of whole cells are a cell deep.
    assert!(most - least < 0.6, "from {least} to {most}");
}

#[test]
fn a_slope_to_the_light_is_brighter_and_one_away_darker() {
    // A ridge from south to north: its west side is in the light.
    let ridge = |_: usize, col: usize| 100.0 + 40.0 * (16.0 - (col as f64 - 16.0).abs());
    let frame = drawn(&scene(ridge, |_, _| false), &grey(), &[]);
    let level = drawn(&scene(|_, _| 100.0, |_, _| false), &grey(), &[]);
    let flat = at(&level, 8.0, 16.0, 100.0)[0];
    let west = at(&frame, 8.0, 16.0, ridge(0, 8))[0];
    let east = at(&frame, 24.0, 16.0, ridge(0, 24))[0];
    assert!(east < flat && flat < west, "{east} {flat} {west}");
}

#[test]
fn without_a_ground_that_fits_the_view_is_as_it_was() {
    let land = scene(|_, _| 100.0, |_, _| false);
    let before = backdrop(&land, &camera()).frame;
    assert_eq!(backdrop_on(&land, &camera(), None).frame.rgba, before.rgba);

    let mut smaller = land.terrain.clone().expect("a terrain");
    smaller.rows -= 1;
    smaller.heights.truncate(smaller.rows * smaller.cols);
    smaller.water.truncate(smaller.rows * smaller.cols);
    let other = Painted::new(64, &grey(), &smaller, &[]).expect("a ground");
    let frame = backdrop_on(&land, &camera(), Some(&other)).frame;
    assert_eq!(
        frame.rgba, before.rgba,
        "a ground of another size is not used"
    );

    let terrain = land.terrain.as_ref().expect("a terrain");
    assert!(Painted::new(63, &grey(), terrain, &[]).is_none());
    assert!(Painted::new(64, &grey()[1..], terrain, &[]).is_none());
}
