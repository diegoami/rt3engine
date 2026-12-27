//! The view is the same to the bit with any number of cores
//! (`docs/evidence/raster3d-v1.md`, *Drawn by all cores*).

use std::rc::Rc;

use client_core::scene::{
    build, Beside, Model, ModelInput, Scene, SceneInput, TerrainInput, Texture,
};
use client_core::view::ViewState;
use raster3d::{backdrop_by, render_over, Camera3, Grove, Painted, Planted};

const SIDE: usize = 33;

/// A box with a texture of no two like pixels.
fn block(half: i64, high: i64) -> Rc<Model> {
    let texels = (0..32 * 32u32).flat_map(|at| {
        let mixed = at.wrapping_mul(2_654_435_761).to_le_bytes();
        [
            mixed[1],
            mixed[2],
            mixed[3],
            if at % 7 == 0 { 0 } else { 255 },
        ]
    });
    let texture = Texture::new(vec![(32, texels.collect())]).expect("a texture");
    let corner = |at: usize| {
        let side = |bit: usize| if at >> bit & 1 == 1 { half } else { -half };
        [side(0) * 16, side(1) * 16, (at >> 2) as i64 * high * 16]
    };
    let quads = [
        [0, 1, 5, 4],
        [1, 3, 7, 5],
        [3, 2, 6, 7],
        [2, 0, 4, 6],
        [4, 5, 7, 6],
    ];
    let one = 1 << 20;
    let faces = quads
        .iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
    let uv = [
        [[0, one], [one, one], [one, 0]],
        [[0, one], [one, 0], [0, 0]],
    ];
    let model = Model::new(
        (0..8).map(corner).collect(),
        faces.collect(),
        uv.into_iter().cycle().take(10).collect(),
        Rc::new(texture),
    );
    Rc::new(model.expect("a model"))
}

fn world() -> (Scene, Scene) {
    let height = |row: usize, col: usize| 60.0 + 50.0 * ((row * 7 + col * 5) as f64 * 0.21).sin();
    let vertices = || (0..SIDE * SIDE).map(|at| (at / SIDE, at % SIDE));
    let placed = |slots: std::ops::Range<usize>, model: &Rc<Model>| {
        let one = |slot: usize| ModelInput {
            beside: Beside::Footprint { slot },
            model: Rc::clone(model),
            at: [
                (slot * 389 % 2900) as f64 + 20.5,
                (slot * 617 % 2900) as f64 + 20.25,
            ],
            base: 70.0,
            along: [(slot as f64).cos(), (slot as f64).sin()],
        };
        slots.map(one).collect::<Vec<_>>()
    };
    let still = build(&SceneInput {
        terrain: Some(TerrainInput {
            rows: SIDE,
            cols: SIDE,
            heights: vertices().map(|(row, col)| height(row, col)).collect(),
            water: Some(vertices().map(|(row, col)| (row + col) % 9 < 3).collect()),
        }),
        models: placed(0..90, &block(35, 90)),
        ..SceneInput::default()
    });
    let moving = build(&SceneInput {
        models: placed(90..100, &block(12, 20)),
        ..SceneInput::default()
    });
    (still, moving)
}

#[test]
fn the_picture_is_the_same_with_any_number_of_cores() {
    let (still, moving) = world();
    let terrain = still.terrain.as_ref().expect("a terrain");
    let paint: Vec<u8> = (0..64 * 64 * 4).map(|at| (at * 37 % 251) as u8).collect();
    let ground = Painted::new(64, &paint, terrain, &[]).expect("a ground");
    let trees = (0..400).map(|nth| Planted {
        foot: [nth * 113 % 2900 * 16, 70 * 16, nth * 271 % 2900 * 16],
        model: 0,
    });
    let grove = Grove::new(vec![Some(block(6, 40))], trees.collect());
    for (zoom, yaw, pitch) in [(8, 0, 4), (32, 3, 1), (64, 17, 0), (256, 9, 2)] {
        let mut view = ViewState::at([1500.0, 1400.0], zoom).expect("a zoom");
        view.turn(yaw - i32::from(view.yaw()), pitch - i32::from(view.pitch()));
        // A height that no number of bands goes into.
        let camera = Camera3::of(&view, 500, 397).expect("a camera");
        for ground in [None, Some(&ground)] {
            let drawn = |cores: usize| {
                let mut behind = backdrop_by(cores, &still, &camera, ground);
                behind.plant(&camera, terrain, &grove, &|at| at[0] < 300.0);
                let over = render_over(&behind, Some(terrain), &moving, &camera);
                (behind.frame.rgba, over.rgba)
            };
            let one = drawn(1);
            assert!(zoom > 32 || one.0 != one.1, "something moves in the view");
            for cores in [2, 3, 5, 16] {
                assert!(
                    drawn(cores) == one,
                    "{cores} cores at {zoom}, {yaw}, {pitch}"
                );
            }
        }
    }
}
