//! #227: a player path draws in the declared grade bands. The colour changes
//! across `EASY_GRADE` and `RED_GRADE` on an accepted and a refused segment,
//! the hatch (a second channel) changes with it, and a path with no grades
//! keeps the one declared player style, so the C4 golden hash is untouched.

use client_core::scenario;
use client_core::scene::{self, PlayerPathInput, SceneInput};
use engine::track::{EASY_GRADE, RED_GRADE};
use raster2d::{palette, render, Camera, Frame, Rgb};

/// A frame of one straight path carrying `grade` (or none), drawn in the
/// committed scenario's view.
fn frame_of(grade: Option<f64>) -> Frame {
    let view = scenario::parse(raster2d::C4_SCENARIO)
        .expect("the committed scenario parses")
        .view;
    let [cx, cz] = view.centre;
    let input = SceneInput {
        player_track: vec![PlayerPathInput {
            double: Vec::new(),
            path: 0,
            points: vec![[cx - 300.0, cz], [cx + 300.0, cz]],
            grades: grade.into_iter().collect(),
            raised: Vec::new(),
        }],
        ..SceneInput::default()
    };
    let camera = Camera::new(view.centre, view.px_per_cell, view.width, view.height)
        .expect("the committed view is drawable");
    render(&scene::build(&input), &camera)
}

fn count(frame: &Frame, colour: Rgb) -> usize {
    frame
        .rgba
        .chunks(4)
        .filter(|pixel| pixel[..3] == colour)
        .count()
}

/// Which of the three band colours the frame has, and how many pixels each.
fn bands(frame: &Frame) -> [usize; 3] {
    [
        count(frame, palette::GRADE_GREEN),
        count(frame, palette::GRADE_YELLOW),
        count(frame, palette::GRADE_RED),
    ]
}

#[test]
fn the_colour_changes_across_the_declared_grades() {
    let eps = 1e-6;
    // Accepted segments: up to and including the easy grade is green, above
    // it up to the maximum is yellow. A refused one is above the maximum.
    let cases = [
        (0.0, 0),
        (EASY_GRADE, 0),
        (EASY_GRADE + eps, 1),
        (RED_GRADE, 1),
        (RED_GRADE + eps, 2),
        (0.3, 2),
    ];
    for (grade, band) in cases {
        let counts = bands(&frame_of(Some(grade)));
        assert!(counts[band] > 0, "grade {grade}: {counts:?}");
        for other in (0..3).filter(|&other| other != band) {
            assert_eq!(counts[other], 0, "grade {grade}: {counts:?}");
        }
        assert_eq!(count(&frame_of(Some(grade)), palette::PLAYER_TRACK), 0);
    }
}

/// Colour is not the only channel: the hatch widens green, yellow, red, so
/// the same segment covers more pixels as it steepens.
#[test]
fn the_hatch_widens_with_the_band() {
    let [green, ..] = bands(&frame_of(Some(0.0)));
    let [_, yellow, _] = bands(&frame_of(Some(0.03)));
    let [_, _, red] = bands(&frame_of(Some(0.1)));
    assert!(green < yellow && yellow < red, "{green} {yellow} {red}");
}

#[test]
fn a_path_without_grades_keeps_the_declared_player_style() {
    let frame = frame_of(None);
    assert!(count(&frame, palette::PLAYER_TRACK) > 0);
    assert_eq!(bands(&frame), [0, 0, 0]);
}
