//! The trees of a map (`docs/evidence/woods-v1.md`) with a made-up one: stamped
//! where they stand, behind what is before them, and not where they are cleared.

use std::rc::Rc;

use client_core::scene::{build, Model, Scene, SceneInput, TerrainInput, Texture};
use client_core::view::ViewState;
use raster3d::{backdrop, Backdrop, Camera3, Grove, Planted, Rgb};

const LEAF: Rgb = [10, 200, 30];

/// A leaf 40 units wide and high that faces south, with a clear upper half.
fn tree() -> Rc<Model> {
    let texel = |at: usize| {
        let alpha = if at < 32 { 0 } else { 255 };
        [LEAF[0], LEAF[1], LEAF[2], alpha]
    };
    let texture = Texture::new(vec![(8, (0..64).flat_map(texel).collect())]).expect("a texture");
    let at = |x: i64, z: i64| [x * 16, 0, z * 16];
    let one = 1 << 20;
    let model = Model::new(
        vec![at(-20, 0), at(20, 0), at(20, 40), at(-20, 40)],
        vec![[0, 1, 2], [0, 2, 3]],
        vec![
            [[0, one - 1], [one - 1, one - 1], [one - 1, 0]],
            [[0, one - 1], [one - 1, 0], [0, 0]],
        ],
        Rc::new(texture),
    );
    Rc::new(model.expect("a model"))
}

/// Ten cells of level ground each way, with a wall of hills across the middle.
fn scene(hill: f64) -> Scene {
    let heights = (0..121).map(|at| if at / 11 == 5 { hill } else { 1.0 });
    build(&SceneInput {
        terrain: Some(TerrainInput {
            rows: 11,
            cols: 11,
            heights: heights.collect(),
            water: None,
        }),
        ..SceneInput::default()
    })
}

fn camera(px_per_cell: u32) -> Camera3 {
    let mut view = ViewState::at([460.0, 460.0], px_per_cell).expect("a zoom");
    view.turn(-i32::from(view.yaw()), -i32::from(view.pitch()));
    Camera3::of(&view, 640, 480).expect("a camera")
}

fn planted(scene: &Scene, camera: &Camera3, at: [i64; 2], cleared: bool) -> Backdrop {
    let foot = [at[0] * 16, 16, at[1] * 16];
    let grove = Grove::new(vec![Some(tree())], vec![Planted { foot, model: 0 }]);
    let mut drawn = backdrop(scene, camera);
    let terrain = scene.terrain.as_ref().expect("a terrain");
    drawn.plant(camera, terrain, &grove, &|_| cleared);
    drawn
}

/// The box of the leaf's pixels, and how many there are.
fn leaf(drawn: &Backdrop) -> Option<([usize; 4], usize)> {
    let wide = drawn.frame.width as usize;
    let pixels = drawn.frame.rgba.as_chunks::<4>().0.iter().enumerate();
    let found: Vec<[usize; 2]> = pixels
        .filter(|(_, pixel)| pixel[..3] == LEAF)
        .map(|(at, _)| [at % wide, at / wide])
        .collect();
    let of = |axis: usize| found.iter().map(move |at| at[axis]);
    let edges = [of(0).min()?, of(0).max()?, of(1).min()?, of(1).max()?];
    Some((edges, found.len()))
}

#[test]
fn a_tree_stands_on_its_place_and_its_clear_half_is_not_drawn() {
    let camera = camera(128);
    let drawn = planted(&scene(1.0), &camera, [500, 440], false);
    let ([left, right, top, bottom], count) = leaf(&drawn).expect("a tree");
    let [foot, middle] = [1.0, 21.0].map(|height| {
        let (x, y) = camera.pixel([500 * 16, (height * 16.0) as i64, 440 * 16]);
        [x, y]
    });
    let near = |value: usize, wanted: f64| (value as f64 - wanted).abs() <= 1.5;
    // Forty units at 128 pixels a cell of 92.
    let half = 20.0 * 128.0 / 92.0;
    assert!(
        near(left, foot[0] - half) && near(right, foot[0] + half),
        "{left} {right}"
    );
    assert!(
        near(bottom, foot[1]) && near(top, middle[1]),
        "{top} {bottom}"
    );
    assert_eq!(count, (right - left + 1) * (bottom - top + 1), "no holes");
}

#[test]
fn a_hill_hides_the_tree_behind_it() {
    let camera = camera(64);
    let behind = [460, 520];
    let level = leaf(&planted(&scene(1.0), &camera, behind, false));
    assert!(level.is_some_and(|(_, count)| count > 100), "{level:?}");
    assert_eq!(leaf(&planted(&scene(300.0), &camera, behind, false)), None);
    let before = leaf(&planted(&scene(300.0), &camera, [460, 340], false));
    assert!(before.is_some(), "one in front of the hill is seen");
}

#[test]
fn none_where_it_is_cleared_and_none_from_afar() {
    let level = scene(1.0);
    assert_eq!(leaf(&planted(&level, &camera(64), [460, 460], true)), None);
    let afar = camera(8);
    let drawn = planted(&level, &afar, [460, 460], false);
    assert_eq!(drawn.frame.rgba, backdrop(&level, &afar).frame.rgba);
}
