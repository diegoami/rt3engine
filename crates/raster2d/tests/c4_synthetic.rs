//! Milestone 9 claim C4 (#186): the committed synthetic scenario draws to a
//! frame whose hash is the committed golden hash, on every platform; moving a
//! footprint, the track or the train changes it, and so does a footprint's
//! provenance tag. At the other zooms the design's zoom table decides what
//! is drawn. The tests need no private fixture and cannot skip.

use client_core::scenario::{self, Scenario};
use client_core::scene::{self, Orientation};
use raster2d::{frame_hash_hex, palette, render, Camera, Frame, Rgb};

/// The committed scenario, compiled in so the test cannot miss it.
const SCENARIO: &str = include_str!("../scenarios/c4-synthetic.txt");

/// The golden frame hash of the committed scenario.
const GOLDEN: &str = "4983ca02e04c03fe88c1f7fc49efbcd3d1e2d932180dbd9babda31a07057a670";

fn draw(scenario: &Scenario) -> Frame {
    let view = scenario.view;
    let camera = Camera::new(view.centre, view.px_per_cell, view.width, view.height)
        .expect("the committed view is drawable");
    render(&scene::build(&scenario.input), &camera)
}

/// The committed scenario at another zoom.
fn at_zoom(px_per_cell: u32) -> Scenario {
    let mut scenario = committed();
    scenario.view.px_per_cell = px_per_cell;
    scenario
}

fn count(frame: &Frame, colour: Rgb) -> usize {
    frame
        .rgba
        .chunks(4)
        .filter(|pixel| pixel[..3] == colour)
        .count()
}

fn committed() -> Scenario {
    scenario::parse(SCENARIO).expect("the committed scenario parses")
}

#[test]
fn the_committed_scenario_has_the_golden_hash() {
    let frame = draw(&committed());
    if let Some(path) = std::env::var_os("RT3_C4_PNG") {
        std::fs::write(path, raster2d::png(&frame)).expect("write the PNG");
    }
    assert_eq!(frame_hash_hex(&frame), GOLDEN);
}

#[test]
fn each_element_and_tag_changes_the_hash() {
    let base = frame_hash_hex(&draw(&committed()));
    let changed = |name: &str, change: &dyn Fn(&mut Scenario)| {
        let mut scenario = committed();
        change(&mut scenario);
        let hash = frame_hash_hex(&draw(&scenario));
        assert_ne!(hash, base, "{name} must change the frame");
    };
    changed("moving the rotated footprint", &|s| {
        s.input.footprints[1].centre[0] += 8.0;
    });
    changed("moving the unrotated footprint", &|s| {
        s.input.footprints[0].centre[1] += 8.0;
    });
    changed("turning the rotated footprint", &|s| {
        s.input.footprints[1].heading += 0.2;
    });
    changed("moving the player track", &|s| {
        s.input.player_track[0].points[1][1] += 8.0;
    });
    changed("moving a saved piece", &|s| {
        for corner in &mut s.input.saved_track[2].corners {
            corner[1] += 8.0;
        }
    });
    changed("moving the train", &|s| {
        s.input.trains[0].fraction = 0.6;
    });
    changed("retagging a footprint's orientation", &|s| {
        s.input.footprints[0].orientation = Orientation::Corroborated;
    });
    changed("retagging a footprint's extent", &|s| {
        s.input.footprints[1].extent = scene::Extent::Decoded;
    });
    changed("raising the terrain", &|s| {
        s.input.terrain.as_mut().expect("terrain").heights[20] += 4.0;
    });
}

#[test]
fn a_saved_piece_draws_the_same_from_any_first_corner() {
    // Round 3 of PR 187: a convex quad with a nearly flat corner that
    // rounding makes reflex; round 4: one that projection makes crossed.
    // Listed from another corner, each drew differently. Through parse,
    // build and render, every rotation and direction now draws the same
    // frame, alone and over a player path through it (the piece's painter
    // anchor no longer depends on its first corner).
    // The second is a sliver that may cover no pixel centre at all; what
    // matters is that every order draws the same.
    for (corners, shows) in [
        (
            [[-27.0, -9.0], [11.4, 10.798], [37.0, 24.0], [-40.0, 40.0]],
            true,
        ),
        (
            [[-10.0, 7.905], [8.0, 5.911], [40.0, 2.402], [38.0, 2.833]],
            false,
        ),
        (
            [[-20.0, -20.0], [20.0, -20.0], [20.0, 20.0], [-20.0, 20.0]],
            true,
        ),
    ] {
        for path in ["", "player-path 1 -30 0 30 0\n"] {
            let frame = |order: &[usize]| {
                let points: Vec<String> = order
                    .iter()
                    .map(|&i| format!("{} {}", corners[i][0], corners[i][1]))
                    .collect();
                let text = format!(
                    "rt3-scenario 1\nview 0 0 32 32 32\n{path}saved-piece 1 {}\n",
                    points.join(" ")
                );
                draw(&scenario::parse(&text).expect("a convex quad parses"))
            };
            let base = frame(&[0, 1, 2, 3]);
            // Alone, the piece shows; under the path it may be hidden.
            assert!(!shows || !path.is_empty() || count(&base, palette::SAVED_TRACK) > 0);
            for order in [
                [1, 2, 3, 0],
                [2, 3, 0, 1],
                [3, 0, 1, 2],
                [3, 2, 1, 0],
                [0, 3, 2, 1],
                [1, 0, 3, 2],
                [2, 1, 0, 3],
            ] {
                assert_eq!(
                    frame_hash_hex(&frame(&order)),
                    frame_hash_hex(&base),
                    "{corners:?} {path:?} {order:?}"
                );
            }
        }
    }
}

#[test]
fn the_items_order_does_not_change_the_frame() {
    let base = frame_hash_hex(&draw(&committed()));
    let mut scenario = committed();
    scenario.input.footprints.reverse();
    scenario.input.saved_track.reverse();
    assert_eq!(frame_hash_hex(&draw(&scenario)), base);
}

#[test]
fn z1_draws_stations_as_markers_and_no_other_building() {
    // Design section 2, *Zoom levels*: Z1 has station markers but not
    // building footprints; trains are dots.
    let base = draw(&at_zoom(8));
    let without = |slot: usize| {
        let mut scenario = at_zoom(8);
        scenario.input.footprints.retain(|f| f.slot != slot);
        frame_hash_hex(&draw(&scenario))
    };
    assert_eq!(without(1), frame_hash_hex(&base), "the house is not drawn");
    assert_ne!(without(2), frame_hash_hex(&base), "the station is marked");
    assert!(count(&base, palette::STATION_MARKER) > 0);
    assert!(count(&base, palette::LOCOMOTIVE) > 0, "the train's dot");
    assert_eq!(count(&base, palette::CAR), 0, "no consist");
}

#[test]
fn z0_draws_terrain_and_the_players_track_lines_only() {
    // Design section 2: Z0 draws the player's track as lines; track quads,
    // saved pieces among them, start at Z1 (round 2 of PR 187).
    for px_per_cell in [1, 2] {
        let base = frame_hash_hex(&draw(&at_zoom(px_per_cell)));
        let mut scenario = at_zoom(px_per_cell);
        scenario.input.footprints.clear();
        scenario.input.trains.clear();
        scenario.input.saved_track.clear();
        assert_eq!(frame_hash_hex(&draw(&scenario)), base, "zoom {px_per_cell}");
        assert_eq!(count(&draw(&at_zoom(px_per_cell)), palette::SAVED_TRACK), 0);
        scenario.input.player_track.clear();
        assert_ne!(
            frame_hash_hex(&draw(&scenario)),
            base,
            "zoom {px_per_cell}: the player's track is drawn"
        );
    }
    // At Z1 the saved pieces appear.
    let mut scenario = at_zoom(8);
    let base = frame_hash_hex(&draw(&scenario));
    assert!(count(&draw(&scenario), palette::SAVED_TRACK) > 0);
    scenario.input.saved_track.clear();
    assert_ne!(frame_hash_hex(&draw(&scenario)), base);
}

#[test]
fn z3_adds_piece_boundaries_and_badges() {
    let badges = |frame: &Frame| {
        count(frame, palette::BADGE_DECLARED) + count(frame, palette::BADGE_CONFIRMED)
    };
    let outlines_without_footprints = |px_per_cell| {
        let mut scenario = at_zoom(px_per_cell);
        scenario.input.footprints.clear();
        count(&draw(&scenario), palette::OUTLINE)
    };
    assert_eq!(badges(&draw(&at_zoom(32))), 0);
    // The station (corroborated orientation, declared extent) carries both
    // badges, each colour on its own (round 3 of PR 187).
    let close = draw(&at_zoom(64));
    assert!(count(&close, palette::BADGE_CONFIRMED) > 0);
    assert!(count(&close, palette::BADGE_DECLARED) > 0);
    assert_eq!(outlines_without_footprints(32), 0);
    assert!(outlines_without_footprints(64) > 0);
}
