//! Milestone 9 claim C4 (#186): the committed synthetic scenario draws to a
//! frame whose hash is the committed golden hash, on every platform; moving a
//! footprint, the track or the train changes it, and so does a footprint's
//! provenance tag. The test needs no private fixture and cannot skip.

use client_core::scenario::{self, Scenario};
use client_core::scene::{self, Orientation};
use raster2d::{frame_hash_hex, render, Camera, Frame};

/// The committed scenario, compiled in so the test cannot miss it.
const SCENARIO: &str = include_str!("../scenarios/c4-synthetic.txt");

/// The golden frame hash of the committed scenario.
const GOLDEN: &str = "e3415867fa9c16c869e162f359da57b4fe5873827811b3d3a62c2c3fc0aac194";

fn draw(scenario: &Scenario) -> Frame {
    let view = scenario.view;
    render(
        &scene::build(&scenario.input),
        &Camera::new(view.centre, view.px_per_cell, view.width, view.height),
    )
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
fn the_items_order_does_not_change_the_frame() {
    let base = frame_hash_hex(&draw(&committed()));
    let mut scenario = committed();
    scenario.input.footprints.reverse();
    scenario.input.saved_track.reverse();
    assert_eq!(frame_hash_hex(&draw(&scenario)), base);
}
