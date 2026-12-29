//! The camera by hand (`docs/evidence/camera-motion-v1.md`): a drag turns with each pixel, a
//! held key evenly, the height stops at its ends, and all of it by time.

mod common;

use client_core::view::PITCH_DEGREES;
use common::*;
use rt3play::chrome::{Camera, Control};
use rt3play::{HostKey, PointerState, Poll};

fn turning(at: Option<(f32, f32)>, held: bool, t_ms: u64) -> Poll {
    Poll {
        pointer: PointerState {
            position: at,
            secondary: held,
            ..PointerState::default()
        },
        t_ms,
        ..Poll::default()
    }
}

fn opened() -> Window {
    let mut window = over(session());
    window.click_control(Control::Start, 50);
    settle(&mut window, 1_000);
    window
}

/// By how many degrees and which way the view turned.
fn turned(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

#[test]
fn a_drag_turns_and_raises_with_each_pixel() {
    let mut window = opened();
    let (yaw, pitch) = (window.host.yaw_degrees(), window.host.pitch_degrees());
    let mut t = 2_000;
    let mut drag = |window: &mut Window, x: f32, y: f32, held: bool| {
        t += 16;
        window.poll(&turning(Some((x, y)), held, t));
        (window.host.yaw_degrees(), window.host.pitch_degrees())
    };
    drag(&mut window, 400.0, 200.0, false);
    drag(&mut window, 400.0, 200.0, true);
    // One pixel moves it, and a hundred move it by no more at once than they came.
    let one = drag(&mut window, 401.0, 200.0, true);
    assert!(turned(yaw, one.0) < 0.0 && one.1 == pitch, "{one:?}");
    let (mut last, mut largest) = (one, 0.0_f64);
    for step in 2..=100 {
        let now = drag(
            &mut window,
            400.0 + step as f32,
            200.0 + step as f32 / 4.0,
            true,
        );
        largest = largest.max(turned(last.0, now.0).abs());
        assert!(turned(last.0, now.0) < 0.0 && now.1 >= last.1);
        last = now;
    }
    assert!(largest < 0.32, "{largest}");
    // It runs out after the hand, to 0.305 degrees a pixel, and stands.
    for _ in 0..60 {
        last = drag(&mut window, 500.0, 225.0, true);
    }
    assert!((turned(yaw, last.0) + 30.5).abs() < 0.01, "{last:?}");
    assert!((last.1 - pitch - 25.0 * 0.305).abs() < 0.01, "{last:?}");
    assert!(!window.host.is_moving());
}

#[test]
fn the_height_stops_at_its_ends() {
    let mut window = opened();
    let ends = [PITCH_DEGREES[0], PITCH_DEGREES[4]].map(f64::from);
    let mut t = 2_000;
    window.poll(&turning(Some((400.0, 50.0)), false, t));
    window.poll(&turning(Some((400.0, 50.0)), true, t));
    for (y, end) in [(350.0, ends[1]), (20.0, ends[0])] {
        for _ in 0..60 {
            t += 16;
            window.poll(&turning(Some((400.0, y)), true, t));
            let now = window.host.pitch_degrees();
            assert!((ends[0] - 1e-6..=ends[1] + 1e-6).contains(&now), "{now}");
        }
        assert!((window.host.pitch_degrees() - end).abs() < 0.01);
    }
}

/// Holds a key for a time with so many milliseconds a picture, and lets it run out.
fn held(key: HostKey, each: u64) -> Vec<(f64, f64, [f64; 2])> {
    let mut window = opened();
    let see = |window: &Window| {
        let host = &window.host;
        (
            host.yaw_degrees(),
            host.pitch_degrees(),
            host.view().centre(),
        )
    };
    let mut seen = vec![see(&window)];
    window.poll(&turning(None, false, 2_000));
    let mut t = 2_000;
    while t < 3_600 {
        // As the window tells it: down for 800 ms, with a press as it goes down and repeats.
        let down = t < 2_800;
        window.host.hold(&[key][..usize::from(down)]);
        let press = down && (t == 2_000 || (t > 2_240 && t % 48 == 0));
        t += each;
        window.poll(&Poll {
            keys: if press { vec![key] } else { Vec::new() },
            ..turning(None, false, t)
        });
        seen.push(see(&window));
    }
    assert!(!window.host.is_moving());
    seen
}

#[test]
fn a_held_key_turns_evenly_and_as_far_at_any_number_of_pictures() {
    let ways: Vec<f64> = [8, 16, 32, 80]
        .into_iter()
        .map(|each| {
            let seen = held(HostKey::TurnRight, each);
            let steps: Vec<f64> = (seen.windows(2))
                .map(|pair| turned(pair[0].0, pair[1].0))
                .collect();
            assert!(steps.iter().all(|step| *step >= 0.0));
            // Never more than the even rate and the way of one press.
            let most = steps.iter().copied().fold(0.0, f64::max);
            assert!(most < 0.12 * each as f64 + 2.5, "{most} in {each} ms");
            steps.iter().sum()
        })
        .collect();
    // 120 degrees a second for 800 ms, and one press.
    for way in &ways {
        assert!((way - 98.5).abs() < 0.05, "{ways:?}");
    }
}

#[test]
fn a_tap_turns_a_little_and_a_button_a_whole_step() {
    let mut window = opened();
    let yaw = window.host.yaw_degrees();
    let tap = Poll {
        keys: vec![HostKey::TurnRight],
        ..turning(None, false, 2_000)
    };
    window.poll(&tap);
    for t in 0..60 {
        window.poll(&turning(None, false, 2_016 + 16 * t));
    }
    assert!((turned(yaw, window.host.yaw_degrees()) - 2.5).abs() < 0.01);
    let pitch = window.host.pitch_degrees();
    window.click_control(Control::Camera(Camera::Raise), 4_000);
    settle(&mut window, 5_000);
    assert_eq!(pitch, 30.0);
    assert!((window.host.pitch_degrees() - 45.0).abs() < 0.01);
    window.click_control(Control::Camera(Camera::Reset), 6_000);
    settle(&mut window, 7_000);
    let host = &window.host;
    assert!((host.yaw_degrees() - 45.0).abs() < 0.01 && (host.pitch_degrees() - 30.0).abs() < 0.01);
}

#[test]
fn an_arrow_goes_evenly_and_as_far_at_any_number_of_pictures() {
    let ways: Vec<f64> = [8, 16, 32]
        .into_iter()
        .map(|each| {
            let seen = held(HostKey::Right, each);
            let gone = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
            let steps: Vec<f64> = (seen.windows(2))
                .map(|two| gone(two[0].2, two[1].2))
                .collect();
            let still = steps.iter().skip(4).take(600 / each as usize).copied();
            let (low, high) = still.fold((f64::MAX, 0.0_f64), |(low, high), one| {
                (low.min(one), high.max(one))
            });
            assert!(low > 0.5 * high, "{low} and {high} in {each} ms");
            gone(seen[0].2, seen[seen.len() - 1].2)
        })
        .collect();
    assert!(ways[0] > 0.0);
    assert!(
        ways.iter().all(|way| (way / ways[0] - 1.0).abs() < 0.01),
        "{ways:?}"
    );
}

/// The ground in the middle stays there while the view turns, on high ground too.
#[test]
fn the_view_turns_about_the_ground_in_its_middle() {
    let mut window = opened();
    let room = window.chrome.viewport();
    let (x, y) = (room.w as f64 / 2.0, room.h as f64 / 2.0);
    let middle = |window: &Window| {
        use rt3play::Ground;
        window
            .host
            .ground()
            .expect("a view")
            .world(x, y)
            .expect("ground")
    };
    let before = middle(&window);
    let per_px = window.host.view().world_per_px();
    window.poll(&turning(Some((400.0, 200.0)), false, 2_000));
    window.poll(&turning(Some((400.0, 200.0)), true, 2_010));
    for step in 1..=60 {
        window.poll(&turning(
            Some((400.0 + 4.0 * step as f32, 200.0)),
            true,
            2_010 + 16 * step,
        ));
        let now = middle(&window);
        let off = (now[0] - before[0]).hypot(now[1] - before[1]) / per_px;
        assert!(off < 2.0, "{off} pixels at {step}");
    }
}
