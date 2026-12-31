//! Milestone 9 claim C4 (#186), round 2 of PR 187: each terrain pixel shows
//! the triangle the engine's track world puts the pixel's centre in: water
//! exactly where `SessionTrackWorld::is_water` says so, background exactly
//! off the map, at every zoom and at pans of a fraction of a pixel. Exactly
//! on a diagonal the frame follows the exact rule, where the engine's `f64`
//! division may round either way (docs/evidence/raster2d-v1.md).

use client_core::scene::{self, SceneInput, TerrainInput};
use engine::laying::Laying;
use engine::track::{SessionTrackWorld, TrackSite, TrackWorld};
use raster2d::{palette, render, Camera};
use rt3_kit::terrain::HeightGrid;

/// A 5 × 6 heightfield whose zeros leave many cells with one water and one
/// land triangle, either way round.
const ROWS: usize = 5;
const COLS: usize = 6;
const HEIGHTS: [f32; ROWS * COLS] = [
    4.0, 0.0, 6.0, 8.0, 10.0, 12.0, //
    5.0, 7.0, 9.0, 0.0, 11.0, 13.0, //
    0.0, 8.0, 10.0, 12.0, 14.0, 0.0, //
    6.0, 9.0, 0.0, 13.0, 15.0, 17.0, //
    7.0, 10.0, 12.0, 14.0, 0.0, 18.0, //
];

#[test]
fn terrain_pixels_follow_the_engine_at_any_pan() {
    let grid = HeightGrid {
        offset: 0,
        rows: ROWS,
        cols: COLS,
        heights: HEIGHTS.to_vec(),
        nan_cells: 0,
        zero_cells: HEIGHTS.iter().filter(|height| **height == 0.0).count(),
    };
    let site = TrackSite::default();
    let world = SessionTrackWorld {
        angles: Default::default(),
        bridges: None,
        rivers: None,
        by_table: false,
        rights: None,
        pieces: None,
        funds: None,
        terrain: &grid,
        chain: &[],
        site: &site,
        others: &[],
        shares: false,
        laying: Laying::default(),
        network: None,
        track_left: None,
        build_bars: Default::default(),
        steepest: None,
        covered: None,
    };
    let scene = scene::build(&SceneInput {
        terrain: Some(TerrainInput {
            rows: ROWS,
            cols: COLS,
            heights: HEIGHTS.iter().map(|height| f64::from(*height)).collect(),
            water: None,
        }),
        ..SceneInput::default()
    });
    let (mut water, mut land, mut off, mut ties) = (0, 0, 0, 0);
    for (px_per_cell, side) in [(1u32, 12u32), (2, 16), (8, 56), (32, 200), (64, 360)] {
        // Pans of −7 to 15 sixteenths of a unit each way on each axis, from
        // a centre that puts the whole grid in the frame: signed, so that
        // samples land just either side of the edges and diagonals.
        for step_x in [-7.0, -1.0, 0.0, 1.0, 3.0, 15.0] {
            for step_z in [-7.0, -1.0, 0.0, 1.0, 3.0, 15.0] {
                let centre = [230.0 + step_x / 16.0, 184.0 - step_z / 16.0];
                let camera = Camera::new(centre, px_per_cell, side, side).expect("camera");
                let frame = render(&scene, &camera);
                // Each pixel centre in world units: exact here, since the
                // centre is in sixteenths and a pixel is 92/k units.
                let per_pixel = 92.0 / f64::from(px_per_cell);
                let half = f64::from(side) / 2.0;
                for y in 0..side {
                    for x in 0..side {
                        let at = [
                            centre[0] + (f64::from(x) + 0.5 - half) * per_pixel,
                            centre[1] - (f64::from(y) + 0.5 - half) * per_pixel,
                        ];
                        let pixel = frame.pixel(x, y);
                        let context =
                            format!("k {px_per_cell}, centre {centre:?}, ({x}, {y}) at {at:?}");
                        // Exactly on a diagonal (u = v; `%` is exact), the
                        // engine's f64 division may round u and v apart,
                        // and the frame follows the exact rule: the upper
                        // triangle, through (r, c + 1).
                        let (u, v) = (at[0] % 92.0, at[1] % 92.0);
                        if world.inside_map(at) && u == v {
                            ties += 1;
                            let (r, c) = ((at[1] / 92.0) as usize, (at[0] / 92.0) as usize);
                            let upper_water = [(r, c), (r, c + 1), (r + 1, c + 1)]
                                .iter()
                                .any(|&(r, c)| grid.get(r, c) == 0.0);
                            assert_eq!(pixel == palette::WATER, upper_water, "{context}");
                        } else if !world.inside_map(at) {
                            off += 1;
                            assert_eq!(pixel, palette::BACKGROUND, "{context}");
                        } else if world.is_water(at) {
                            water += 1;
                            assert_eq!(pixel, palette::WATER, "{context}");
                        } else {
                            land += 1;
                            assert_ne!(pixel, palette::WATER, "{context}");
                            assert_ne!(pixel, palette::BACKGROUND, "{context}");
                        }
                    }
                }
            }
        }
    }
    assert!(
        water > 0 && land > 0 && off > 0 && ties > 0,
        "{water} {land} {off} {ties}"
    );
}
