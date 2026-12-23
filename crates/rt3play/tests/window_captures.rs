//! The native states of the screen catalog, captured at the baseline
//! window size from the authored fixture (#315): the opening, the
//! construction preview and refusals, the route setup, the medal and the
//! reload. It writes PNGs to the directory in `RT3_CAPTURES_DIR` and is
//! run on request:
//!
//! ```text
//! RT3_CAPTURES_DIR=docs/ui/captures cargo test -p rt3play --test window_captures -- --ignored
//! ```
//!
//! The frames are the ones the window shows, composed as the window
//! composes them; the catalog's rows name them.

mod common;
use client_core::Tool;
use common::*;
use rt3play::chrome::{Camera, Control, List};
use rt3play::Poll;

fn capture(window: &mut Window, name: &str) {
    let dir = std::env::var("RT3_CAPTURES_DIR").expect("RT3_CAPTURES_DIR is set");
    let frame = window.frame();
    let path = std::path::Path::new(&dir).join(format!("{name}.png"));
    std::fs::write(&path, raster2d::png(&frame)).expect("write the capture");
    println!("captured {}", path.display());
}

#[test]
#[ignore = "writes captures to RT3_CAPTURES_DIR; run it on request"]
fn the_catalog_states_are_captured_at_the_baseline_size() {
    if std::env::var_os("RT3_CAPTURES_DIR").is_none() {
        eprintln!("RT3_CAPTURES_DIR unset; nothing is captured");
        return;
    }
    let (mut window, _pair) = Window::kept();

    // UI-01: the paused opening, with the briefing over the map.
    capture(&mut window, "ui-01-opening");
    window.click_control(Control::Start, 50);
    let towns = window.host.objective_towns();
    let west = [towns[0].at[0] + 60.0, towns[0].at[1]];
    let east = [towns[1].at[0] - 60.0, towns[1].at[1]];

    // UI-04: the Station tool's preview of a site the session accepts,
    // and of one it refuses.
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Focus(0), 200);
    let legal = site(&mut window, west);
    window.poll(&pointer(Some(legal), false, 0.0, 300));
    capture(&mut window, "ui-04-station-preview");
    let water = pixel(&mut window, WATER);
    window.poll(&pointer(Some(water), false, 0.0, 400));
    capture(&mut window, "ui-04-station-refusal");

    // Both stations, by clicks on the map.
    let legal = site(&mut window, west);
    window.click(legal, 500);
    window.click_control(Control::Focus(1), 800);
    let other = site(&mut window, east);
    window.click(other, 1_100);
    let built = window.host.session().built_stations().to_vec();
    assert_eq!(built.len(), 2, "{built:?}");
    assert_eq!(built[0].serves, [towns[0].name.clone()]);
    assert_eq!(built[1].serves, [towns[1].name.clone()]);

    // UI-03: the Track tool's refusal, named in the panel with what to
    // do about it.
    window.click_control(Control::Tool(Tool::Track), 1_400);
    let open = pixel(&mut window, [1500.0, 1500.0]);
    window.click(open, 1_700);
    let in_water = pixel(&mut window, WATER);
    window.poll(&pointer(Some(in_water), false, 0.0, 2_000));
    capture(&mut window, "ui-03-track-refusal");
    window.click_control(Control::Cancel, 2_300);
    window.click_control(Control::Route, 2_600);
    assert_eq!(window.host.session().network().paths().len(), 3);

    // UI-05: the Train tool's panel with both stops chosen.
    window.click_control(Control::Tool(Tool::Train), 2_900);
    window.click_control(Control::Buy, 3_200);
    let offers = window.chrome.offers().to_vec();
    window.click_control(Control::AddStop(offers[0].0), 3_500);
    window.click_control(Control::AddStop(offers[1].0), 3_800);
    capture(&mut window, "ui-05-route-setup");

    // UI-06: the medal, over the world, with the roster row.
    window.click_control(Control::Dispatch, 4_100);
    capture(&mut window, "ui-06-medal");
    window.click_control(Control::Continue, 4_400);

    // UI-07: the reload. The session is saved, time passes, the pair is
    // reopened: the saved date, railway, train and outcome are back.
    window.host.advance(120);
    window.click_control(Control::Save, 4_700);
    window.host.advance(60);
    window.click_control(Control::Reopen, 5_000);
    assert_eq!(window.host.session().tick(), 120);
    capture(&mut window, "ui-07-reload");
}

/// The same states of *Go West!* with the installation's own art, for the
/// private comparison with the original's captures: never committed.
#[test]
#[ignore = "writes private captures to RT3_CAPTURES_DIR; run it on request"]
fn the_installed_states_are_captured() {
    let Some(dir) = std::env::var_os("RT3_CAPTURES_DIR") else {
        eprintln!("RT3_CAPTURES_DIR unset; nothing is captured");
        return;
    };
    let size = std::env::var("RT3_CAPTURES_SIZE").unwrap_or_else(|_| "800x600".to_string());
    let (width, height) = size.split_once('x').expect("a size");
    let Some(mut window) = Installed::open(
        std::path::Path::new(&dir),
        width.parse().unwrap(),
        height.parse().unwrap(),
    ) else {
        eprintln!("RT3_HOME unset; nothing is captured");
        return;
    };
    capture(&mut window, "01-opening");
    window.click_control(Control::Start, 100);
    capture(&mut window, "02-started");
    let (x, y) = rect_of(&window.chrome, Control::Tool(Tool::Station)).centre();
    window.poll(&pointer(Some((x as f32, y as f32)), false, 0.0, 200));
    capture(&mut window, "03-hammer-help");
    window.click_control(Control::File, 300);
    capture(&mut window, "04-file");
    window.click_control(Control::CloseFile, 400);
    window.click_control(Control::Tool(Tool::Station), 500);
    let towns = window.host.objective_towns();
    for (index, town) in towns.iter().enumerate() {
        let t = 1_000 * (index as u64 + 1);
        window.click_control(Control::Focus(index), t);
        let at = site(&mut window, town.at);
        window.poll(&pointer(Some(at), false, 0.0, t + 100));
        capture(&mut window, &format!("05-station-{index}"));
        window.click(at, t + 200);
        settle(&mut window, t + 300);
        close(&mut window, &format!("05-station-{index}-close"), index);
    }
    window.click_control(Control::Tool(Tool::Track), 4_000);
    capture(&mut window, "06-track");
    // A draft from Buffalo's station, then dropped.
    let end = window.host.join_points()[2];
    window.click_control(Control::Camera(Camera::ZoomIn), 4_020);
    let at = pixel_in(&window, end);
    window.click(at, 4_030);
    let free = (at.0 + 150.0, at.1 + 30.0);
    window.poll(&pointer(Some(free), false, 0.0, 4_080));
    capture(&mut window, "06-track-draft");
    window.click_control(Control::Cancel, 4_090);
    // A stretch drawn with one drag, before it is let go.
    let start = pixel_in(&window, end);
    window.poll(&pointer(Some(start), true, 0.0, 4_091));
    for step in 1..=4 {
        let at = (start.0 + step as f32 * 45.0, start.1 + step as f32 * 12.0);
        window.poll(&pointer(Some(at), true, 0.0, 4_091 + step));
    }
    capture(&mut window, "06-track-drag");
    window.poll(&Poll {
        keys: vec![rt3play::HostKey::Escape],
        ..pointer(None, false, 0.0, 4_097)
    });
    window.click_control(Control::Route, 4_100);
    capture(&mut window, "07-route");
    for index in 0..2 {
        close(&mut window, &format!("07-route-{index}-close"), index);
    }
    window.click_control(Control::Tool(Tool::Train), 4_300);
    window.click_control(Control::Buy, 4_400);
    window.click_control(Control::Dispatch, 4_450);
    settle(&mut window, 4_480);
    capture(&mut window, "08-train-refused");
    for (index, (station, _)) in window.chrome.offers().to_vec().into_iter().enumerate() {
        window.click_control(Control::AddStop(station), 4_500 + index as u64 * 100);
    }
    settle(&mut window, 6_000);
    capture(&mut window, "08-train");
    window.click_control(Control::Dispatch, 6_100);
    // The medal is judged as the month ends (#388).
    window.click_control(Control::Clock { paused: false }, 6_110);
    for step in 1..=31 {
        settle(&mut window, 6_110 + step * 500);
    }
    assert!(window.chrome.result_open());
    capture(&mut window, "09-medal");
    window.click_control(Control::Continue, 21_700);
    window.click_control(Control::Clock { paused: true }, 21_800);
    window.click_control(Control::Tool(Tool::Select), 21_900);
    settle(&mut window, 22_000);
    capture(&mut window, "10-objective");
    window.click_control(Control::List(List::Stations), 22_100);
    let first = window.host.railway().stations[0].id;
    window.click_control(Control::Station(first), 22_200);
    settle(&mut window, 22_300);
    capture(&mut window, "11-stations");
    window.click_control(Control::List(List::Trains), 22_400);
    window.click_control(Control::Follow, 22_500);
    window.click_control(Control::Clock { paused: false }, 22_600);
    for step in 0..40 {
        settle(&mut window, 22_700 + step * 500);
    }
    window.click_control(Control::Clock { paused: true }, 42_800);
    settle(&mut window, 42_900);
    capture(&mut window, "12-following");
}

/// A station up close: the building, its own track and what joins it.
fn close(window: &mut Window, name: &str, index: usize) {
    let station = window.host.session().built_stations()[index].clone();
    assert!(window.host.inspect_station(station.id));
    window.host.leave_station();
    for _ in 0..3 {
        window.click_control(Control::Camera(Camera::ZoomIn), 4_110);
    }
    window.poll(&pointer(None, false, 0.0, 4_120));
    capture(window, name);
    // From the other side too, where the platform and the track are.
    for turn in [Camera::MapLeft, Camera::MapRight] {
        for _ in 0..8 {
            window.click_control(Control::Camera(turn), 4_125);
        }
        if turn == Camera::MapLeft {
            capture(window, &format!("{name}-behind"));
        }
    }
    for _ in 0..3 {
        window.click_control(Control::Camera(Camera::ZoomOut), 4_130);
    }
}

/// How long a frame of *Go West!* takes to draw while the view pans and
/// while it follows the train (V7): printed, never asserted, since it is
/// the machine's as much as the program's.
#[test]
#[ignore = "measures frame times over the installation; run it on request with --release"]
fn frame_times_of_a_pan_and_a_followed_train() {
    for (width, height) in [(800, 600), (1280, 960)] {
        let dir = std::env::temp_dir().join(format!("rt3play-times-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let Some(mut window) = Installed::open(&dir, width, height) else {
            eprintln!("RT3_HOME unset; nothing is measured");
            return;
        };
        two_stations_and_route(&mut window);
        let mut times = Vec::new();
        let mut timed = |window: &mut Window| {
            let start = std::time::Instant::now();
            window.frame();
            times.push(start.elapsed().as_secs_f64() * 1e3);
        };
        window.click_control(Control::Focus(0), 2_000);
        for _ in 0..100 {
            let at = window.host.view().centre();
            window.host.look_at([at[0] - 40.0, at[1]]);
            timed(&mut window);
        }
        window.click_control(Control::Tool(Tool::Train), 3_000);
        window.click_control(Control::Buy, 3_100);
        for (index, station) in window.host.railway().stations.iter().enumerate() {
            window.click_control(Control::AddStop(station.id), 3_200 + 100 * index as u64);
        }
        window.click_control(Control::Dispatch, 3_500);
        window.click_control(Control::Follow, 3_700);
        window.click_control(Control::Clock { paused: false }, 3_800);
        for step in 1..=100 {
            settle(&mut window, 3_900 + 500 * step);
            if window.chrome.result_open() {
                // The medal of the first month's end.
                window.click_control(Control::Continue, 3_950 + 500 * step);
            }
            timed(&mut window);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{width}x{height}: median {:.1} ms, 95th percentile {:.1} ms, longest {:.1} ms",
            times[times.len() / 2],
            times[times.len() * 95 / 100],
            times[times.len() - 1]
        );
        drop(window);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
