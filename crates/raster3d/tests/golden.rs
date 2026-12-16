//! Milestone 10 claim C1: the 3D frame of the committed synthetic scenario
//! has one hash on every platform, and each element of the scene and each
//! turn of the camera is in it. No private fixture; it cannot skip.

use client_core::scene::SceneInput;
use client_core::view::ViewState;
use raster3d::{
    frame_hash_hex, render, render_scenario_text, Camera3, C4_SCENARIO, DEFAULT_PITCH, DEFAULT_YAW,
};

/// The golden frame hash of the committed scenario in 3D, at the isometric
/// preset and the scenario's own view.
const GOLDEN: &str = "332a105ed6be41fa23b647900a99da41bee3844e6bf307f18204e83504f6055a";

/// The milestone 9 golden hash of the same scenario in 2D, unchanged.
const GOLDEN_2D: &str = "be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63";

fn draw(edit: impl FnOnce(&mut SceneInput), yaw: u8, pitch: u8) -> String {
    let mut scenario = client_core::scenario::parse(C4_SCENARIO).expect("the committed scenario");
    edit(&mut scenario.input);
    let view = ViewState::at(scenario.view.centre, scenario.view.px_per_cell).expect("a zoom");
    let camera =
        Camera3::new(&view, yaw, pitch, scenario.view.width, scenario.view.height).expect("camera");
    frame_hash_hex(&render(
        &client_core::scene::build(&scenario.input),
        &camera,
    ))
}

fn default(edit: impl FnOnce(&mut SceneInput)) -> String {
    draw(edit, DEFAULT_YAW, DEFAULT_PITCH)
}

#[test]
fn the_committed_scenario_has_the_golden_hash() {
    let preset = render_scenario_text(C4_SCENARIO, None, None).expect("draws");
    assert_eq!(frame_hash_hex(&preset), GOLDEN);
    // Naming the preset is the same camera.
    let named =
        render_scenario_text(C4_SCENARIO, Some(DEFAULT_YAW), Some(DEFAULT_PITCH)).expect("draws");
    assert_eq!(named.rgba, preset.rgba);
    // The same scene and camera give one frame.
    assert_eq!(default(|_| {}), GOLDEN);
}

#[test]
fn the_2d_frame_of_the_same_scenario_is_milestone_9_s() {
    let flat = raster2d::render_scenario_text(C4_SCENARIO).expect("draws");
    assert_eq!(raster2d::frame_hash_hex(&flat), GOLDEN_2D);
    // And the two views of one scene are two frames.
    let preset = render_scenario_text(C4_SCENARIO, None, None).expect("draws");
    assert_ne!(preset.rgba, flat.rgba);
}

/// Each element the view draws is in the hash: a change to any one of them
/// gives another frame, so a renderer that dropped it would fail here.
#[test]
fn each_element_of_the_scene_is_in_the_hash() {
    let base = default(|_| {});
    let changed: Vec<(&str, String)> = vec![
        (
            "a terrain height",
            default(|input| input.terrain.as_mut().expect("terrain").heights[20] += 8.0),
        ),
        (
            "the water's edge",
            default(|input| input.terrain.as_mut().expect("terrain").heights[9] = 0.0),
        ),
        (
            "a saved piece",
            default(|input| input.saved_track[1].corners[0][1] += 20.0),
        ),
        (
            "the player path",
            default(|input| input.player_track[0].points[1][1] += 30.0),
        ),
        (
            "a footprint",
            default(|input| input.footprints[0].centre[0] += 40.0),
        ),
        (
            "the other footprint, turned",
            default(|input| input.footprints[1].heading += 0.5),
        ),
        ("the train", default(|input| input.trains[0].fraction = 0.2)),
    ];
    for (what, hash) in changed {
        assert_ne!(hash, base, "{what} is not drawn");
    }
}

#[test]
fn turning_the_camera_is_in_the_hash() {
    let base = default(|_| {});
    let quarter = draw(|_| {}, DEFAULT_YAW + 8, DEFAULT_PITCH);
    let steeper = draw(|_| {}, DEFAULT_YAW, DEFAULT_PITCH + 2);
    assert_ne!(quarter, base, "the yaw does not turn the view");
    assert_ne!(steeper, base, "the pitch does not tilt the view");
    assert_ne!(quarter, steeper);
}

/// The view state the 2D view uses is the camera's: a closer zoom shows the
/// ground larger, so a cell's pixels are not the same frame.
#[test]
fn the_camera_shares_the_view_state_s_zoom() {
    let scenario = client_core::scenario::parse(C4_SCENARIO).expect("the committed scenario");
    let scene = client_core::scene::build(&scenario.input);
    let mut view = ViewState::at(scenario.view.centre, scenario.view.px_per_cell).expect("a zoom");
    let frame = |view: &ViewState| {
        let camera = Camera3::new(view, DEFAULT_YAW, DEFAULT_PITCH, 128, 96).expect("camera");
        frame_hash_hex(&render(&scene, &camera))
    };
    let game = frame(&view);
    view.zoom(1, scenario.view.centre);
    assert_eq!(view.px_per_cell(), 64);
    assert_ne!(frame(&view), game);
}
