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
use rt3play::chrome::Control;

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
    assert_eq!(window.host.session().network().paths().len(), 1);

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
