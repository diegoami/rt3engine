//! Milestone 10 claim C3: a model in the decoded layout is drawn textured
//! in 3D, with one frame hash on every platform, and stands in for the
//! declared geometry it is placed beside, while the 2D view keeps that
//! geometry. A committed synthetic model; no private fixture; it cannot
//! skip.

use std::rc::Rc;

use client_core::scene::{
    Beside, BuildingKind, Extent, FootprintInput, Model, ModelInput, Orientation, SceneInput,
    TerrainInput, Texture, TextureLevel, TrainInput, TEXTURE_FIXED_PER_UNIT,
};
use client_core::view::ViewState;
use raster2d::palette;
use raster3d::{frame_hash_hex, render, Camera3, DEFAULT_PITCH, DEFAULT_YAW};

/// The frame of [`scene`] at the isometric preset.
const GOLDEN: &str = "138f4e069e105fcbd192e7042b2437e5be43ea75dbbce6c13a3dd83b0cc7d1d9";

/// The frame of [`scene`] from the south at 45 degrees.
const GOLDEN_TURNED: &str = "9ddbfcc07c7fc1f7ae2716ddb4ddc25c7759271efa0a6fcbf88459a3bb9cad15";

/// The cube's side, in model units.
const SIDE: i64 = 46;
/// The texture's colours by quadrant: red, green, blue and white.
const QUADRANTS: [[u8; 3]; 4] = [[200, 40, 40], [40, 200, 40], [40, 40, 200], [230, 230, 230]];

/// A cube of side [`SIDE`] standing on `z` = 0, its eight corners and ten
/// faces seen from outside (the bottom is not), each face over the whole
/// texture. `cut` leaves the top left texel of the largest image
/// transparent.
fn cube(cut: bool) -> Model {
    let half = SIDE / 2 * 16;
    let top = SIDE * 16;
    let ring = [[-half, -half], [half, -half], [half, half], [-half, half]];
    let mut positions = Vec::new();
    for height in [top, 0] {
        for [x, y] in ring {
            positions.push([x, y, height]);
        }
    }
    let whole = TEXTURE_FIXED_PER_UNIT;
    let over = |triangle: [[i64; 2]; 3]| triangle.map(|[u, v]| [u * whole, v * whole]);
    // The top: the ring seen from above.
    let mut corners = vec![[0, 1, 2], [0, 2, 3]];
    let mut coordinates = vec![
        over([[0, 0], [1, 0], [1, 1]]),
        over([[0, 0], [1, 1], [0, 1]]),
    ];
    // A wall on each edge of the ring, bottom to bottom to top to top.
    for edge in 0..4u32 {
        let (p, q) = (edge, (edge + 1) % 4);
        corners.push([p + 4, q + 4, q]);
        coordinates.push(over([[0, 0], [1, 0], [1, 1]]));
        corners.push([p + 4, q, p]);
        coordinates.push(over([[0, 0], [1, 1], [0, 1]]));
    }
    let rgba = |side: u32| {
        let mut pixels = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let quadrant = if side < 2 {
                    0
                } else {
                    (y / (side / 2)) as usize * 2 + (x / (side / 2)) as usize
                };
                let alpha = if cut && (x, y, side) == (0, 0, 4) {
                    0
                } else {
                    255
                };
                pixels.extend_from_slice(&[
                    QUADRANTS[quadrant][0],
                    QUADRANTS[quadrant][1],
                    QUADRANTS[quadrant][2],
                    alpha,
                ]);
            }
        }
        pixels
    };
    let texture = Texture {
        levels: [4, 2, 1]
            .into_iter()
            .map(|side| TextureLevel {
                side,
                rgba: rgba(side),
            })
            .collect(),
    };
    Model::new(positions, corners, coordinates, texture).expect("a model")
}
/// Flat ground with a station's footprint and a two-vehicle train on it,
/// and the cube beside each.
fn scene(cut: bool, with_models: bool) -> SceneInput {
    let model = Rc::new(cube(cut));
    SceneInput {
        terrain: Some(TerrainInput {
            rows: 12,
            cols: 12,
            heights: vec![10.0; 144],
            water: None,
        }),
        footprints: vec![FootprintInput {
            slot: 1,
            kind: BuildingKind::Station,
            centre: [184.0, 184.0],
            heading: 0.0,
            half_extent: [46.0, 46.0],
            orientation: Orientation::Declared,
            extent: Extent::Declared,
        }],
        trains: vec![TrainInput {
            lengths: Vec::new(),
            id: 0,
            centre_line: vec![[92.0, 368.0], [460.0, 368.0]],
            fraction: 0.5,
            head_distance: Some(184.0),
            vehicles: 2,
            fallback: None,
        }],
        models: if with_models {
            vec![
                ModelInput {
                    beside: Beside::Footprint { slot: 1 },
                    model: Rc::clone(&model),
                    at: [184.0, 184.0],
                    base: 10.0,
                    along: [0.0, 1.0],
                },
                ModelInput {
                    beside: Beside::Train { id: 0 },
                    model: Rc::clone(&model),
                    at: [264.0, 368.0],
                    base: 10.0,
                    along: [1.0, 0.0],
                },
            ]
        } else {
            Vec::new()
        },
        ..SceneInput::default()
    }
}

fn camera(yaw: u8, pitch: u8) -> Camera3 {
    let view = ViewState::at([276.0, 276.0], 64).expect("a zoom");
    Camera3::new(&view, yaw, pitch, 256, 192).expect("camera")
}

fn frame(cut: bool, with_models: bool, yaw: u8, pitch: u8) -> raster2d::Frame {
    render(
        &client_core::scene::build(&scene(cut, with_models)),
        &camera(yaw, pitch),
    )
}

/// A shaded colour: `base` brought to a level of 32.
fn shaded(base: [u8; 3], level: i128) -> [u8; 3] {
    base.map(|channel| ((i128::from(channel) * level) / 32) as u8)
}

#[test]
fn the_synthetic_model_has_one_frame_hash() {
    assert_eq!(
        frame_hash_hex(&frame(false, true, DEFAULT_YAW, DEFAULT_PITCH)),
        GOLDEN
    );
    assert_eq!(frame_hash_hex(&frame(false, true, 0, 2)), GOLDEN_TURNED);
    // The same scene and camera give one frame.
    assert_eq!(
        frame(false, true, DEFAULT_YAW, DEFAULT_PITCH).rgba,
        frame(false, true, DEFAULT_YAW, DEFAULT_PITCH).rgba
    );
}

/// The model is drawn textured, and what it stands beside is not drawn as
/// declared geometry; without the model that geometry is.
#[test]
fn the_model_is_drawn_and_stands_in_for_what_it_is_beside() {
    let with = frame(false, true, DEFAULT_YAW, DEFAULT_PITCH);
    let without = frame(false, false, DEFAULT_YAW, DEFAULT_PITCH);
    assert_ne!(with.rgba, without.rgba);
    let count = |frame: &raster2d::Frame, colour: [u8; 3]| {
        frame
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[..3] == colour)
            .count()
    };
    // An up face is at level 26 and a wall at 14 or 24: the top shows two
    // shaded quadrants' worth of texels of each of the four colours.
    for base in QUADRANTS {
        let painted: usize = [26, 24, 14]
            .iter()
            .map(|&level| count(&with, shaded(base, level)))
            .sum();
        assert!(painted > 300, "{base:?} is on {painted} pixels");
    }
    // The locomotive's and the car's boxes, and the station's roof and
    // walls, are not: the models stand in for them.
    for (what, colour) in [
        ("the locomotive's box", shaded(palette::LOCOMOTIVE, 26)),
        ("the car's box", shaded(palette::CAR, 26)),
        ("the station's roof", shaded(palette::STATION_MARKER, 26)),
        ("the station's wall", shaded(palette::FOOTPRINT, 24)),
    ] {
        assert!(
            count(&without, colour) > 20,
            "{what} is drawn without the model"
        );
        assert_eq!(count(&with, colour), 0, "{what} is not drawn with it");
    }
}

/// The 2D view draws nothing for a model and keeps the declared geometry.
#[test]
fn the_2d_view_keeps_the_declared_geometry_beside_a_model() {
    let flat = |with_models: bool| {
        raster2d::render(
            &client_core::scene::build(&scene(false, with_models)),
            &raster2d::Camera::new([276.0, 276.0], 64, 256, 192).expect("camera"),
        )
    };
    assert_eq!(flat(true).rgba, flat(false).rgba);
}

/// A transparent texel is left out: what is behind the model shows there.
#[test]
fn a_transparent_texel_shows_what_is_behind() {
    let whole = frame(false, true, DEFAULT_YAW, DEFAULT_PITCH);
    let cut = frame(true, true, DEFAULT_YAW, DEFAULT_PITCH);
    let changed: Vec<usize> = (0..whole.rgba.len() / 4)
        .filter(|&index| whole.rgba[index * 4..index * 4 + 3] != cut.rgba[index * 4..index * 4 + 3])
        .collect();
    assert!(
        (16..400).contains(&changed.len()),
        "{} pixels changed",
        changed.len()
    );
    for index in &changed {
        assert_eq!(
            cut.rgba[index * 4..index * 4 + 3],
            [78, 113, 58],
            "pixel {index} shows the ground"
        );
    }
}
