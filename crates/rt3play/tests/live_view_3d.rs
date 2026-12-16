//! Milestone 10 claim C1: the window host's 3D drawing path draws what the
//! offscreen command hashes. The window itself is not hash-checked; these
//! tests check what the host hands it. They need no display and no private
//! fixture and cannot skip.

use client_core::scene;
use client_core::view::ViewState;
use client_core::WorldPoint;
use raster3d::{DEFAULT_PITCH, DEFAULT_YAW};
use rt3play::{apply_to_view, draw_3d, pixels, view_for, HostKey, Poll, Translator, ViewError};

/// The golden frame hash of the committed scenario in 3D at the isometric
/// preset (`raster3d`'s gate and `rt3ctl render --3d` pin it too).
const GOLDEN: &str = "332a105ed6be41fa23b647900a99da41bee3844e6bf307f18204e83504f6055a";

fn committed() -> client_core::scenario::Scenario {
    client_core::scenario::parse(raster2d::C4_SCENARIO).expect("the committed scenario parses")
}

#[test]
fn the_3d_path_at_the_scenarios_own_view_draws_the_golden_frame() {
    let scenario = committed();
    let view = view_for(&scenario.view).expect("the committed zoom is a view level");
    let frame = draw_3d(
        &scene::build(&scenario.input),
        &view,
        DEFAULT_YAW,
        DEFAULT_PITCH,
        scenario.view.width,
        scenario.view.height,
    )
    .expect("drawable");
    assert_eq!(raster3d::frame_hash_hex(&frame), GOLDEN);
    // The pixels a window blits are the frame's.
    let buffer = pixels(&frame);
    assert_eq!(buffer.len(), 256 * 192);
    let rgb = frame.pixel(128, 96);
    assert_eq!(
        buffer[96 * 256 + 128],
        (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2])
    );
}

/// Every zoom opens at that zoom, the two the 3D view added included.
#[test]
fn every_scenario_zoom_opens_at_that_zoom() {
    let at = |px_per_cell| client_core::scenario::ScenarioView {
        centre: [100.0, 200.0],
        px_per_cell,
        width: 64,
        height: 64,
    };
    for (px, level) in [
        (128, client_core::view::ZoomLevel::Detail),
        (256, client_core::view::ZoomLevel::Street),
    ] {
        let view = view_for(&at(px)).expect("a view level");
        assert_eq!(view.px_per_cell(), px);
        assert_eq!(view.zoom_level(), level);
        assert_eq!(view.centre(), [100.0, 200.0]);
    }
    assert!(view_for(&at(3)).is_err());
}

/// The 2D view's keys move the 3D view too: the view state is the camera's.
#[test]
fn the_2d_keys_change_the_3d_frame() {
    let scenario = committed();
    let scene = scene::build(&scenario.input);
    let view = view_for(&scenario.view).expect("view");
    let mut translator = Translator::new();
    let hash = |view: &ViewState| {
        let frame = draw_3d(&scene, view, DEFAULT_YAW, DEFAULT_PITCH, 256, 192).expect("drawable");
        raster3d::frame_hash_hex(&frame)
    };
    let base = hash(&view);
    for (key, name) in [
        (HostKey::Up, "an arrow key"),
        (HostKey::Right, "another arrow key"),
        (HostKey::Plus, "the plus key"),
    ] {
        let mut changed = view;
        let poll = Poll {
            keys: vec![key],
            ..Poll::default()
        };
        for event in translator.poll(&changed, 256, 192, &poll) {
            apply_to_view(&mut changed, &event);
        }
        assert_ne!(hash(&changed), base, "{name} must change what is drawn");
    }
    // A view that is not moved is the same frame.
    let mut still = view;
    still.zoom(0, WorldPoint::from(view.centre()));
    assert_eq!(hash(&still), base);
}

#[test]
fn an_undrawable_size_is_refused_with_a_reason() {
    let scenario = committed();
    let view = view_for(&scenario.view).expect("view");
    let scene = scene::build(&scenario.input);
    assert!(matches!(
        draw_3d(&scene, &view, DEFAULT_YAW, DEFAULT_PITCH, 0, 100),
        Err(ViewError::Camera(_))
    ));
}
