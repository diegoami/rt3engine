//! One poll of the play window, as `rt3play`'s window loop runs it, and
//! the view a session window opens with (#315). The window's binary, the
//! window tests and the installation's journey test all drive the window
//! through [`poll`], so a test's clicks take the path the window's take.

use client_core::view::ViewState;
use client_core::Tool;
use engine::session::Session;
use engine::track::TERRAIN_CELL_UNITS;

use crate::chrome::{Chrome, ChromeState, Routed};
use crate::clock::SessionClock;
use crate::host::SessionHost;
use crate::Poll;

/// Open at the map centre. Start objective scenarios at the Overview zoom
/// so the player can find the towns before choosing where to zoom in.
pub fn opening_view(session: &Session) -> ViewState {
    let grid = &session.world().terrain;
    let centre = [
        grid.cols as f64 * TERRAIN_CELL_UNITS / 2.0,
        grid.rows as f64 * TERRAIN_CELL_UNITS / 2.0,
    ];
    let mut view = ViewState::new(centre, 1);
    let steps = if session.objective().is_some() {
        -2
    } else {
        -1
    };
    view.zoom(steps, centre);
    view
}

/// One poll of the window, and what the controls then show. The controls
/// take their own clicks and scrolls and the world sees what is left; the
/// host answers the poll, then the window's own keys (`keys`, which says
/// whether the pause key was pressed); the clicked controls act; a gesture
/// on the overview moves the view; the clock steps the session; and the
/// chrome is told what the host shows now, so that the frame drawn from it
/// is laid out for this text and these offers, and the next poll is
/// hit-tested against the same layout.
pub fn poll(
    chrome: &mut Chrome,
    host: &mut SessionHost,
    clock: &mut SessionClock,
    poll: &Poll,
    keys: &mut dyn FnMut(&mut SessionHost) -> bool,
) -> (Routed, ChromeState) {
    let routed = chrome.route(poll);
    host.poll(&routed.world);
    if keys(host) {
        clock.toggle(poll.t_ms);
    }
    for control in &routed.clicks {
        control.apply(host, clock, chrome, poll.t_ms);
    }
    if let Some(point) = routed.overview {
        chrome.navigate(point, host);
    }
    let due = clock.due(poll.t_ms);
    if due > 0 {
        host.advance(due);
    }
    chrome.set_tool(host.core().tool());
    chrome.set_activity(&host.tool_panel());
    chrome.set_train_to_pick(host.train_to_pick());
    let state = host.chrome_state(clock.paused());
    chrome.set_outcome(state.outcome_title.as_deref(), state.outcome.as_deref());
    if host.core().tool() == Tool::Train {
        chrome.set_offers(&host.offers());
        chrome.set_train_to_follow(host.session().player_route().is_some());
    } else {
        chrome.set_offers(&[]);
        chrome.set_train_to_follow(false);
    }
    (routed, state)
}
