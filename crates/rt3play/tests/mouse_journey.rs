//! The first playable build's journey (V7) over the installation: *Go
//! West!* from the briefing to a moving train with the mouse alone, closed
//! and opened again before the train is bought. Every step is a pointer
//! poll at a control's or a site's pixel: no key, no title, no host call.
//! It skips itself without `RT3_HOME`.

mod common;
use client_core::Tool;
use common::*;
use engine::session::Outcome;
use rt3play::chrome::{Control, List};

#[test]
fn go_west_is_played_with_the_mouse_and_resumed_before_the_purchase() {
    let dir = std::env::temp_dir().join(format!("rt3play-journey-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(mut window) = Installed::open(&dir, 800, 600) else {
        eprintln!("RT3_HOME unset; skipping the mouse journey");
        return;
    };
    assert!(window.chrome.briefing_open() && window.clock.paused());
    window.click_control(Control::Start, 100);
    window.click_control(Control::Tool(Tool::Station), 200);
    let towns = window.host.objective_towns();

    // A site in the water is refused beside the pointer and orders nothing.
    window.click_control(Control::Focus(0), 300);
    let water = in_view(&window, towns[0].at, false);
    window.poll(&pointer(Some(water), false, 0.0, 400));
    assert!(window.chrome.pointer_note_rect().is_some());
    window.click(water, 450);
    assert!(window.host.orders().is_empty());

    // Both stations, without choosing the tool again.
    for (index, town) in towns.iter().enumerate() {
        let t = 1_000 * (index as u64 + 1);
        window.click_control(Control::Focus(index), t);
        let at = in_view(&window, town.at, true);
        window.click(at, t + 200);
        assert_eq!(window.host.orders().len(), index + 1);
        assert!(window.host.guide().served[index], "{}", town.name);
        assert_eq!(window.chrome.tool(), Tool::Station);
    }
    window.click_control(Control::Tool(Tool::Track), 4_000);
    window.click_control(Control::Route, 4_100);
    assert!(window.host.guide().joined);

    // Save and quit: the window is gone, its locks with it.
    window.click_control(Control::Save, 4_200);
    window.click_control(Control::Quit, 4_300);
    assert!(window.chrome.quitting());
    record(&window, "before-purchase.txt");
    let digest = window.host.session().state_digest();
    drop(window);

    // Opened again: the same railway, date and pending objective.
    let mut window = Installed::resume(&dir, 800, 600).expect("the pair opens");
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.orders().len(), 3);
    assert_eq!(window.host.session().outcome(), Outcome::Pending);
    let guide = window.host.guide();
    assert!(guide.joined && !guide.train && guide.next.contains("train"));

    // One train, a one-stop refusal, the second stop, and the medal.
    window.click_control(Control::Tool(Tool::Train), 5_000);
    window.click_control(Control::Buy, 5_100);
    let ids: Vec<usize> = window
        .host
        .railway()
        .stations
        .iter()
        .map(|s| s.id)
        .collect();
    window.click_control(Control::AddStop(ids[0]), 5_200);
    window.click_control(Control::Dispatch, 5_300);
    assert_eq!(window.host.orders().len(), 4);
    window.click_control(Control::AddStop(ids[1]), 5_400);
    window.click_control(Control::Dispatch, 5_500);
    assert_eq!(window.host.orders().len(), 5);
    assert!(matches!(
        window.host.session().outcome(),
        Outcome::Medal { .. }
    ));
    assert!(window.chrome.result_open());
    window.click_control(Control::Continue, 5_600);

    // The medal is not the end: the train runs, is followed and paused.
    window.click_control(Control::List(List::Trains), 5_700);
    window.click_control(Control::Follow, 5_800);
    let start = window.host.train_at().expect("the train");
    window.click_control(Control::Clock { paused: false }, 5_900);
    for step in 1..=20 {
        settle(&mut window, 6_000 + 500 * step);
    }
    let now = window.host.train_at().expect("the train");
    assert!(
        engine::track::distance(start, now) > 100.0,
        "{start:?} {now:?}"
    );
    pixel_in(&window, now);
    window.click_control(Control::Clock { paused: true }, 17_000);
    let railway = window.host.railway();
    assert_eq!(railway.route.iter().filter(|stop| stop.current).count(), 1);
    window.click_control(Control::List(List::Stations), 17_100);
    window.click_control(Control::Station(ids[1]), 17_200);
    assert_eq!(window.host.orders().len(), 5, "looking orders nothing");
    window.click_control(Control::Quit, 17_300);
    record(&window, "after-resume.txt");
    let (digest, tick) = (
        window.host.session().state_digest(),
        window.host.session().tick(),
    );
    drop(window);
    let window = Installed::resume(&dir, 800, 600).expect("the pair opens");
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.session().tick(), tick);
    assert_eq!(window.host.railway().route.len(), 2);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pixel nearest a point, in the view as it is, where a station would
/// be accepted, or refused. The view does not move: a player's hand could
/// not move it either without a click.
fn in_view(window: &Window, near: [f64; 2], legal: bool) -> (f32, f32) {
    use rt3play::Ground;
    let v = window.chrome.viewport();
    let ground = window.host.ground().expect("ground");
    (20..v.h - 80)
        .step_by(6)
        .flat_map(|y| (200..v.w - 200).step_by(6).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let at = ground.world(x as f64, y as f64)?;
            let accepted = window
                .host
                .session()
                .check_trackside_station(at, 0.0)
                .is_ok();
            let away = engine::track::distance(at, near);
            (accepted == legal).then_some((away, ((x + v.x) as f32, (y + v.y) as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a site in view")
        .1
}

/// Writes the clicks of a part of the journey for the native window to be
/// driven with, when `RT3_JOURNEY_CLICKS` names a directory.
fn record(window: &Window, part: &str) {
    let Some(dir) = std::env::var_os("RT3_JOURNEY_CLICKS") else {
        return;
    };
    let lines: String = window
        .clicked
        .iter()
        .map(|(x, y)| format!("{x} {y}\n"))
        .collect();
    std::fs::write(std::path::Path::new(&dir).join(part), lines).expect("written");
}
