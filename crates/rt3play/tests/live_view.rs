//! Milestone 9 claim C4, slice 4 (#196): the live window draws what the
//! offscreen path draws. The window itself is not hash-checked; these tests
//! check what the host hands it. They need no display and no private
//! fixture and cannot skip.

use client_core::scenario::{self, ScenarioView};
use client_core::scene;
use client_core::view::ZoomLevel;
use rt3play::{apply_to_view, draw, pixels, view_for, HostKey, Poll, Translator, ViewError};

/// The golden frame hash of the committed scenario (`raster2d`'s C4 gate and
/// `rt3ctl render` pin it too).
const GOLDEN: &str = "be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63";

fn committed() -> scenario::Scenario {
    scenario::parse(raster2d::C4_SCENARIO).expect("the committed scenario parses")
}

#[test]
fn the_live_path_at_the_scenarios_own_view_draws_the_golden_frame() {
    let scenario = committed();
    let view = view_for(&scenario.view).expect("the committed zoom is a view level");
    let frame = draw(
        &scene::build(&scenario.input),
        &view,
        scenario.view.width,
        scenario.view.height,
    )
    .expect("drawable");
    assert_eq!(raster2d::frame_hash_hex(&frame), GOLDEN);
}

#[test]
fn the_blitted_buffer_holds_the_frames_pixels() {
    let scenario = committed();
    let view = view_for(&scenario.view).expect("view");
    let frame = draw(&scene::build(&scenario.input), &view, 256, 192).expect("drawable");
    let buffer = pixels(&frame);
    assert_eq!(buffer.len(), 256 * 192);
    for (index, word) in buffer.iter().enumerate() {
        let rgb = frame.pixel((index % 256) as u32, (index / 256) as u32);
        assert_eq!(
            *word,
            (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]),
            "pixel {index}"
        );
        assert_eq!(word >> 24, 0, "the top byte is unused");
    }
}

#[test]
fn panning_and_zooming_change_the_frame() {
    let scenario = committed();
    let scene = scene::build(&scenario.input);
    let mut view = view_for(&scenario.view).expect("view");
    let base = raster2d::frame_hash_hex(&draw(&scene, &view, 256, 192).expect("drawable"));
    let mut translator = Translator::new();
    for (key, name) in [
        (HostKey::Right, "an arrow key"),
        (HostKey::Plus, "the plus key"),
        (HostKey::Minus, "the minus key"),
    ] {
        let mut changed = view;
        let poll = Poll {
            keys: vec![key],
            ..Poll::default()
        };
        for event in translator.poll(&changed, 256, 192, &poll) {
            apply_to_view(&mut changed, &event);
        }
        let hash = raster2d::frame_hash_hex(&draw(&scene, &changed, 256, 192).expect("drawable"));
        assert_ne!(hash, base, "{name} must change what is drawn");
    }
    // A view that is not moved is the same frame.
    let again = raster2d::frame_hash_hex(&draw(&scene, &view, 256, 192).expect("drawable"));
    assert_eq!(again, base);
    view.pan(0.0, 0.0);
    assert_eq!(
        raster2d::frame_hash_hex(&draw(&scene, &view, 256, 192).expect("drawable")),
        base
    );
}

#[test]
fn every_scenario_zoom_opens_at_that_zoom() {
    let at = |px_per_cell| ScenarioView {
        centre: [100.0, 200.0],
        px_per_cell,
        width: 64,
        height: 64,
    };
    for (px, level) in [
        (1, ZoomLevel::Overview),
        (2, ZoomLevel::Overview),
        (8, ZoomLevel::Region),
        (32, ZoomLevel::Game),
        (64, ZoomLevel::Close),
    ] {
        let view = view_for(&at(px)).expect("a view level");
        assert_eq!(view.px_per_cell(), px);
        assert_eq!(view.zoom_level(), level);
        assert_eq!(view.centre(), [100.0, 200.0]);
    }
    assert_eq!(view_for(&at(3)), Err(ViewError::Zoom(3)));
}

#[test]
fn an_undrawable_size_is_refused_with_a_reason() {
    let scenario = committed();
    let view = view_for(&scenario.view).expect("view");
    let scene = scene::build(&scenario.input);
    assert!(matches!(
        draw(&scene, &view, 0, 100),
        Err(ViewError::Camera(_))
    ));
}
