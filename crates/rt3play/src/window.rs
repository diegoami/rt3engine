//! One poll of the play window, as `rt3play`'s window loop runs it, and
//! the view a session window opens with (#315). The window's binary, the
//! window tests and the installation's journey test all drive the window
//! through [`poll`], so a test's clicks take the path the window's take.

use client_core::view::ViewState;
use client_core::Tool;
use engine::session::Session;
use engine::track::TERRAIN_CELL_UNITS;

use crate::chrome::{Chrome, ChromeState, Control, List, Routed, Typed};
use crate::clock::SessionClock;
use crate::goal;
use crate::host::SessionHost;
use crate::Poll;

/// Open an objective scenario over the first of its towns at the play zoom,
/// so that the town, its shore and a site to build on are in view (V1), a
/// sandbox over the town nearest to the map's centre, and another session at
/// that centre.
pub fn opening_view(session: &Session) -> ViewState {
    let town = goal::goal(session).and_then(|goal| {
        let name = goal.pair.first()?;
        session.places().iter().find(|place| &place.name == name)
    });
    if let Some(town) = town {
        return ViewState::new(town.at, 1);
    }
    let grid = &session.world().terrain;
    let centre = [
        grid.cols as f64 * TERRAIN_CELL_UNITS / 2.0,
        grid.rows as f64 * TERRAIN_CELL_UNITS / 2.0,
    ];
    if session.sandbox().is_some() {
        let far = |at: [f64; 2]| engine::track::distance(at, centre);
        let places = session.places().iter();
        let town = places.min_by(|a, b| far(a.at).total_cmp(&far(b.at)));
        if let Some(town) = town {
            return ViewState::new(town.at, 1);
        }
    }
    let mut view = ViewState::new(centre, 1);
    view.zoom(-1, centre);
    view
}

/// Where a name is asked for, the keys write it and do nothing else: `poll` is left without
/// them. Whether it was so.
pub fn type_in(
    chrome: &mut Chrome,
    host: &mut SessionHost,
    clock: &mut SessionClock,
    poll: &mut Poll,
    typed: &Typed,
) -> bool {
    if !chrome.is_typing() {
        return false;
    }
    if let Some(button) = chrome.type_name(typed) {
        button.apply(host, clock, chrome, poll.t_ms);
    }
    poll.keys.clear();
    true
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
    let room = chrome.viewport();
    let was = ((clock.paused(), clock.speed()), host.kept().clone());
    host.poll(&routed.world);
    if keys(host) && !chrome.menu_open() {
        clock.toggle(poll.t_ms);
    }
    for control in &routed.clicks {
        control.apply(host, clock, chrome, poll.t_ms);
    }
    if let Some(point) = routed.overview {
        chrome.navigate(point, host);
    }
    // The world has the room that the panels leave it.
    if chrome.viewport() != room {
        let room = chrome.viewport();
        host.resize(room.w as u32, room.h as u32);
    }
    // Say what the clock or the file menu just did.
    chrome.tick(poll.t_ms);
    let in_menu = |control: &Control| matches!(control, Control::Menu(_));
    let by_menu = routed.clicks.iter().any(in_menu);
    // While the bot asks the clock stands, whatever its lamps say.
    let asks = chrome.plan().is_some();
    if (clock.paused(), clock.speed()) != was.0 && !by_menu && !asks {
        let words = if clock.paused() {
            "Paused"
        } else {
            clock.speed().words()
        };
        chrome.announce(words, poll.t_ms);
    }
    let filed = routed
        .clicks
        .iter()
        .any(|control| matches!(control, Control::Save | Control::Reopen | Control::Quit));
    if let Some(label) = host
        .kept()
        .label()
        .filter(|_| filed || *host.kept() != was.1)
    {
        chrome.announce(&label, poll.t_ms);
    }
    // The clock waits while the map's news or a question is open.
    let waits = chrome.holds_the_clock();
    let mut due = clock.due(poll.t_ms);
    if waits {
        due = 0;
    }
    if chrome.plays_together() {
        // The bot looks at each month on its first day.
        due = due.min(host.left_of_the_month());
        // Also where a newspaper lay over that day: no day goes by before it has looked.
        if chrome.bot_has_to_look(host.session().month()) {
            due = 0;
        }
    }
    if due > 0 {
        host.advance(due);
    }
    chrome.set_news(host.news(chrome.wants_status()), poll.t_ms);
    chrome.tell_new(host.new_things(), poll.t_ms);
    if let Some(words) = host.new_mishaps() {
        chrome.announce_news(&words, poll.t_ms);
    }
    // Trains are drawn between the last tick and the one before it, as far as
    // the clock is on its way to the next.
    let waits = waits || chrome.holds_the_clock();
    host.set_between(if waits { 1.0 } else { clock.between(poll.t_ms) });
    if !waits && !clock.paused() || due > 0 {
        host.follow();
    }
    host.read_log();
    let state = tell(chrome, host, clock);
    chrome.set_log(host.log(), poll.t_ms);
    host.set_captions(chrome.captions());
    (routed, state)
}

/// Tells the chrome what the host shows now.
pub(crate) fn tell(
    chrome: &mut Chrome,
    host: &mut SessionHost,
    clock: &SessionClock,
) -> ChromeState {
    chrome.set_towns(host.objective_towns());
    chrome.set_findable(host.findable());
    chrome.set_tool(host.core().tool());
    chrome.set_activity(&host.tool_panel());
    chrome.set_drafts(host.drafts());
    host.read_ledger(chrome.wants_ledger());
    host.read_ledger_of(chrome.ledger_of());
    host.read_choice(chrome.wants_choice());
    host.read_market(chrome.list() == Some(List::Industry));
    host.show_works(chrome.works_page());
    host.read_stations(chrome.list() == Some(List::Stations) || chrome.tool() == Tool::Train);
    host.read_companies(chrome.list() == Some(List::Companies));
    host.read_cargo_map(chrome.mapped());
    host.read_overlook(chrome.overlooked());
    let (page, deal) = chrome.wants_bank();
    host.read_bank(page, deal);
    host.read_founding(chrome.wants_founding());
    chrome.set_railway(host.railway(), host.inspected());
    let mut state = host.chrome_state(clock.paused());
    state.speed = clock.speed();
    chrome.set_next(&state.guide.next, state.guide.town.as_deref());
    chrome.set_outcome(state.outcome_title.as_deref(), state.outcome.as_deref());
    if host.core().tool() == Tool::Train {
        chrome.set_offers(&host.offers());
    } else {
        chrome.set_offers(&[]);
    }
    state
}
