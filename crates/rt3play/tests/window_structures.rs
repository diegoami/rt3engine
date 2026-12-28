//! Double track, bridges of steel and stone, tunnels and overpasses by mouse at 800 × 600
//! (#427): the track pane's buttons, what is said before a line is laid, a second track
//! beside one that is there, and what is drawn. Over an authored map with a river and a
//! ridge; with an installation it has the original's art and models.

mod common;
use std::path::PathBuf;
use std::rc::Rc;

use client_core::session_scene::SavedTrack;
use client_core::view::ViewState;
use client_core::Tool;
use common::*;
use engine::bridge::BridgeKind;
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::laying::{BridgeChoice, Tunnels};
use engine::market::Market;
use engine::prices::Prices;
use engine::session::{Session, SessionOrder, SessionRules};
use engine::track::{station_track, OpenWater};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;
use rt3_kit::trees::Trees;
use rt3play::assets::Assets;
use rt3play::chrome::{Chrome, Closed, Control, Only};
use rt3play::clock::SessionClock;
use rt3play::skin::Skin;
use rt3play::{Projection, SessionHost};

const ROWS: usize = 45;
const COLS: usize = 70;
const Z: f64 = 1_800.0;
const WEST: [f64; 2] = [1_500.0, Z];
const MIDDLE: [f64; 2] = [3_600.0, Z];

/// A river of three cells from x = 24 on and a steep ridge from x = 48 to 52, and two
/// stations on either side of the river.
fn country(year: u32, bridges: bool) -> Session {
    country_of(year, bridges, false)
}

/// The same with locomotives on sale and track at the original's prices.
fn country_of(year: u32, bridges: bool, market: bool) -> Session {
    land(year, bridges, market, |col| match col {
        25..=27 => 0.0,
        48..=52 => 240.0,
        _ => 20.0,
    })
}

/// A country by its height from west to east.
fn land(year: u32, bridges: bool, market: bool, height: fn(usize) -> f32) -> Session {
    let heights: Vec<f32> = (0..ROWS * COLS).map(|index| height(index % COLS)).collect();
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: ROWS,
            cols: COLS,
            zero_cells: heights.iter().filter(|height| **height == 0.0).count(),
            heights,
            nan_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: 50,
        months: 24,
        seed: 1,
        company: CompanyRules {
            initial_cash: 9_000_000.0,
            ..CompanyRules::default()
        },
        policy: CompetitorPolicy::default(),
    };
    let session = Session::from_map(world, year, rules)
        .and_then(|session| session.with_prices(Prices::new(50_000.0, Vec::new())));
    let session = session.and_then(|session| match bridges {
        true => session.with_bridges(OpenWater::new(vec![false; ROWS * COLS], COLS)?),
        false => Some(session),
    });
    let session = session.and_then(|session| match market {
        true => session.with_market(Market {
            models: Vec::new(),
            any_time: true,
            trees: Trees {
                counts: vec![0; ROWS * COLS],
                cols: COLS,
            },
        }),
        false => Some(session),
    });
    let mut session = session.expect("a game");
    for at in [WEST, MIDDLE] {
        let order = SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        };
        session.apply(order).expect("a station");
    }
    session
}

/// The window over it, with the installation's art where there is one.
fn at_work(session: Session) -> Window {
    let mut chrome = Chrome::new(WIDTH, HEIGHT);
    let viewport = chrome.viewport();
    let view = ViewState::at([2_600.0, Z], 32).expect("a zoom");
    let mut host = SessionHost::new(
        session,
        SavedTrack::new(Vec::new()),
        view,
        viewport.w as u32,
        viewport.h as u32,
    )
    .with_projection(Projection::ThreeD);
    if let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) {
        let skin = Rc::new(Skin::load(&home).expect("the art"));
        chrome = chrome.with_skin(Rc::clone(&skin));
        host = host
            .with_skin(skin)
            .with_assets(Rc::new(Assets::load(&home, &[]).expect("the models")));
    }
    chrome.show_map(host.terrain(), &host.objective_towns());
    let mut window = Window {
        chrome,
        host,
        clock: SessionClock::new(500, true),
    };
    window.click_control(Control::Tool(Tool::Track), 100);
    settle(&mut window, 150);
    window
}

/// A viewing aid when a directory is named; never committed.
fn dump(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        let png = raster2d::png(&window.frame());
        std::fs::write(dir.join(format!("{name}.png")), png).expect("png");
    }
}

/// Presses at one place of the world and holds at another; [`let_go`] ends it.
fn pull(window: &mut Window, from: [f64; 2], to: [f64; 2], t_ms: u64) -> (f32, f32) {
    let middle = [0, 1].map(|axis| (from[axis] + to[axis]) / 2.0);
    window.host.look_at(middle);
    let (from, to) = (pixel_in(window, from), pixel_in(window, to));
    window.poll(&pointer(Some(from), false, 0.0, t_ms));
    for at in [from, to, to] {
        window.poll(&pointer(Some(at), true, 0.0, t_ms + 40));
    }
    to
}

fn let_go(window: &mut Window, at: (f32, f32), t_ms: u64) {
    window.poll(&pointer(Some(at), false, 0.0, t_ms));
    settle(window, t_ms + 10);
}

fn end(at: [f64; 2], east: bool) -> [f64; 2] {
    station_track(at, 0.0)[if east { 2 } else { 0 }]
}

fn close_look(window: &mut Window, at: [f64; 2], px: u32, name: &str) {
    let turn = window.host.core().view().yaw();
    let session = window.host.session().clone();
    let v = window.chrome.viewport();
    let mut view = ViewState::at(at, px).expect("a zoom");
    view.turn(i32::from(turn) - i32::from(view.yaw()), 0);
    let mut host = SessionHost::new(
        session,
        SavedTrack::new(Vec::new()),
        view,
        v.w as u32,
        v.h as u32,
    )
    .with_projection(Projection::ThreeD);
    if let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) {
        host = host.with_assets(Rc::new(Assets::load(&home, &[]).expect("the models")));
    }
    std::mem::swap(&mut window.host, &mut host);
    dump(window, name);
    std::mem::swap(&mut window.host, &mut host);
}

fn kinds(session: &Session, path: usize) -> Vec<BridgeKind> {
    let world = session.track_world();
    let raised = session.network().raised(path, &world);
    raised.iter().filter_map(|one| one.bridge).collect()
}

/// Every button of the pane is whole, apart from the others, and says what it does.
#[test]
fn the_pane_has_the_originals_buttons_for_its_year() {
    let shown = |window: &Window, controls: &[Control]| {
        let pane = window.chrome.activity_rect().expect("the pane");
        let rects: Vec<_> = controls
            .iter()
            .map(|control| (*control, rect_of(&window.chrome, *control)))
            .collect();
        for (index, (control, rect)) in rects.iter().enumerate() {
            assert!(
                rect.x >= pane.x - 8 && rect.right() <= WIDTH as i64,
                "{control:?}"
            );
            assert!(rect.bottom() <= pane.bottom() + 8, "{control:?} {rect:?}");
            for (other, beside) in &rects[..index] {
                let apart = rect.x >= beside.right()
                    || beside.x >= rect.right()
                    || rect.y >= beside.bottom()
                    || beside.y >= rect.bottom();
                assert!(apart, "{control:?} lies on {other:?}");
            }
        }
    };
    let always = [
        Control::Only(Only::SingleTrack),
        Control::LayDouble,
        Control::TakeDown,
        Control::Bridge(BridgeChoice::Wood),
        Control::Bridge(BridgeChoice::Stone),
        Control::Tunnels,
        Control::Valleys,
        Control::Overpasses,
        Control::Undo,
        Control::Route,
        Control::Commit,
        Control::Cancel,
    ];
    let mut early = at_work(country(1864, true));
    shown(&early, &always);
    let steel = Control::Bridge(BridgeChoice::Steel);
    assert!(early.chrome.rect_of(steel).is_none());
    dump(&mut early, "1-pane-1864");
    let mut later = at_work(country(1865, true));
    shown(&later, &[&always[..], &[steel]].concat());
    dump(&mut later, "2-pane-1865");
    // A railway begun before there were bridges has none, and says so.
    let old = at_work(country(1870, false));
    assert!(old.chrome.rect_of(steel).is_none());
    assert!(old.chrome.rect_of(Control::Tunnels).is_none());
    assert!(old.chrome.rect_of(Control::Valleys).is_none());
    let wood = Control::Closed(Closed::WoodenBridge);
    assert!(old.chrome.rect_of(wood).is_some());
    // The four settings of the original, one after the other.
    let mut now = 300;
    for tunnels in [
        Tunnels::Rare,
        Tunnels::Never,
        Tunnels::Common,
        Tunnels::Average,
    ] {
        later.click_control(Control::Tunnels, now);
        settle(&mut later, now + 50);
        assert_eq!(later.host.laid_as().tunnels, tunnels);
        later.click_control(Control::Valleys, now + 60);
        settle(&mut later, now + 90);
        assert_eq!(later.host.laid_as().valleys, tunnels);
        now += 100;
    }
}

#[test]
fn a_double_line_with_a_steel_bridge_is_laid_with_one_drag() {
    let mut window = at_work(country(1870, true));
    window.click_control(Control::LayDouble, 200);
    window.click_control(Control::Bridge(BridgeChoice::Steel), 300);
    settle(&mut window, 350);
    let cash = window.host.session().player().cash;
    let to = pull(&mut window, end(WEST, true), end(MIDDLE, false), 400);
    let panel = window.host.tool_panel();
    let hint = panel.hint.clone().expect("what it comes to");
    assert!(hint.contains("double track, steel bridge"), "{hint}");
    let cost = panel.cost.clone().expect("a price");
    dump(&mut window, "3-dragging-double-over-the-river");
    let before = window.host.session().orders().len();
    assert_eq!(before, 2, "nothing before it is let go");
    let_go(&mut window, to, 600);
    let session = window.host.session();
    let paid = cash - session.player().cash;
    assert_eq!(
        cost,
        format!("${},{}K", 0, 0).replace("$0,0K", &rough(paid))
    );
    assert_eq!(kinds(session, 2), [BridgeKind::Steel]);
    let count = session.track_count(None);
    assert!(count.double > 40, "{count:?}");
    dump(&mut window, "4-double-laid");
    close_look(&mut window, [2_430.0, Z + 50.0], 64, "5-steel-bridge-close");
    close_look(
        &mut window,
        [1_900.0, Z + 50.0],
        128,
        "6-double-track-close",
    );
    // Its price comes back with one click.
    window.click_control(Control::Undo, 800);
    assert_eq!(window.host.session().player().cash, cash);
}

fn rough(paid: f64) -> String {
    let thousands = (paid / 1_000.0).round() as i64;
    match thousands >= 1_000 {
        true => format!("${},{:03}K", thousands / 1_000, thousands % 1_000),
        false => format!("${thousands}K"),
    }
}

#[test]
fn a_line_that_is_there_gets_a_second_track_and_is_asked_about_first() {
    let mut window = at_work(country(1870, true));
    window.click_control(Control::Bridge(BridgeChoice::Stone), 200);
    settle(&mut window, 250);
    let to = pull(&mut window, end(WEST, true), end(MIDDLE, false), 300);
    let_go(&mut window, to, 500);
    assert_eq!(kinds(window.host.session(), 2), [BridgeKind::Stone]);
    window.click_control(Control::LayDouble, 700);
    settle(&mut window, 750);
    let cash = window.host.session().player().cash;
    // A drag along a part of it.
    let line = end(WEST, true)[1];
    let to = pull(&mut window, [2_850.0, line], [3_250.0, line], 800);
    let hint = window.host.tool_panel().hint.expect("what letting go does");
    assert!(hint.starts_with("Let go for a second track"), "{hint}");
    dump(&mut window, "7-dragging-along-the-line");
    let_go(&mut window, to, 1_000);
    let card = window.host.railway().take.expect("it asks");
    assert!(card.sure && card.second && card.line, "{card:?}");
    assert!(
        card.title.starts_with("Lay a second track beside 14"),
        "{card:?}"
    );
    assert_eq!(window.host.session().player().cash, cash, "not yet");
    dump(&mut window, "8-asked-about-a-second-track");
    assert!(window.chrome.take_spare() >= 0);
    // Not now; then all of it, with a click.
    window.click_control(Control::LeaveTake, 1_100);
    settle(&mut window, 1_150);
    assert!(window.host.railway().take.is_none());
    let spot = pixel(&mut window, [2_100.0, line]);
    window.click(spot, 1_200);
    settle(&mut window, 1_250);
    let card = window.host.railway().take.expect("it asks");
    assert!(card.sure && !card.line, "{card:?}");
    dump(&mut window, "9-asked-about-the-whole-line");
    assert!(window.chrome.take_spare() >= 0);
    window.click_control(Control::SecondNow, 1_300);
    settle(&mut window, 1_350);
    assert_eq!(window.chrome.banner(), Some("It has two tracks now"));
    let session = window.host.session();
    assert!(session.player().cash < cash);
    let count = session.track_count(None);
    assert_eq!(count.double + count.transition, count.pieces, "{count:?}");
    close_look(
        &mut window,
        [2_430.0, line],
        64,
        "10-stone-bridge-with-two-tracks",
    );
    // A line that has two takes no third: the click lays instead.
    let spot = pixel(&mut window, [2_100.0, line]);
    window.click(spot, 1_500);
    settle(&mut window, 1_550);
    assert!(window.host.railway().take.is_none());
    window.click_control(Control::Cancel, 1_600);
    window.click_control(Control::Undo, 1_700);
    assert_eq!(window.host.session().player().cash, cash);
}

#[test]
fn a_line_goes_through_the_ridge_and_over_another() {
    let mut window = at_work(country(1870, true));
    let from = end(MIDDLE, true);
    let to = pull(&mut window, from, [5_200.0, from[1]], 200);
    dump(&mut window, "11-dragging-through-the-ridge");
    let hint = window.host.tool_panel().hint.expect("what it comes to");
    assert!(hint.contains("tunnel"), "{hint}");
    dump(&mut window, "11-dragging-through-the-ridge");
    let_go(&mut window, to, 400);
    assert_eq!(kinds(window.host.session(), 2), [BridgeKind::Tunnel]);
    close_look(&mut window, [4_380.0, from[1]], 64, "12-tunnel-portal");
    // Turned off, the same drag goes over the ridge.
    window.click_control(Control::Undo, 500);
    for t_ms in [600, 700] {
        window.click_control(Control::Tunnels, t_ms);
    }
    settle(&mut window, 750);
    assert_eq!(window.host.laid_as().tunnels, Tunnels::Never);
    let to = pull(&mut window, from, [5_200.0, from[1]], 800);
    let_go(&mut window, to, 1_000);
    assert!(kinds(window.host.session(), 2).is_empty());
    window.click_control(Control::Undo, 1_100);

    // A line from the middle station's east end runs about and comes back over the line
    // between the two stations.
    let line = end(WEST, true);
    let to = pull(&mut window, line, end(MIDDLE, false), 1_200);
    let_go(&mut window, to, 1_400);
    let turn = [4_250.0, from[1] - 500.0];
    let to = pull(&mut window, from, turn, 1_500);
    let_go(&mut window, to, 1_700);
    let back = [3_250.0, from[1] - 700.0];
    let to = pull(&mut window, turn, back, 1_800);
    let_go(&mut window, to, 2_000);
    let across = [3_000.0, from[1] + 500.0];
    let to = pull(&mut window, back, across, 2_100);
    let hint = window.host.tool_panel().hint.expect("what it comes to");
    assert!(hint.contains("overpass"), "{hint}");
    dump(&mut window, "13-dragging-over-the-line");
    let_go(&mut window, to, 2_300);
    let session = window.host.session();
    let last = session.network().paths().len() - 1;
    assert_eq!(kinds(session, last), [BridgeKind::Overpass]);
    dump(&mut window, "14-overpass");
    close_look(&mut window, [3_100.0, from[1]], 64, "15-overpass-close");
}

/// Track goes over a dry valley with steep sides on the chosen bridge, and says so before the
/// button is let go; with *Never* it goes down into it.
#[test]
fn a_line_goes_over_a_dry_valley() {
    let dry = land(1870, true, true, |col| match col {
        46..=52 => 110.0,
        _ => 220.0,
    });
    let mut window = at_work(dry);
    let from = end(MIDDLE, true);
    let to = pull(&mut window, from, [5_600.0, from[1]], 200);
    let hint = window.host.tool_panel().hint.expect("what it comes to");
    assert!(hint.contains("wooden bridge"), "{hint}");
    dump(&mut window, "16-dragging-over-the-valley");
    let_go(&mut window, to, 400);
    let path = window.host.session().network().paths().len() - 1;
    assert_eq!(kinds(window.host.session(), path), [BridgeKind::Wood]);
    let paid = window.host.session().assets().track;
    dump(&mut window, "17-over-the-valley");
    close_look(&mut window, [4_550.0, from[1]], 64, "18-the-bridge-close");
    window.click_control(Control::Undo, 500);
    // From *Average* down over *Rare*.
    for t_ms in [600, 700] {
        window.click_control(Control::Valleys, t_ms);
    }
    settle(&mut window, 750);
    assert_eq!(window.host.laid_as().valleys, Tunnels::Never);
    let to = pull(&mut window, from, [5_600.0, from[1]], 800);
    let_go(&mut window, to, 1_000);
    assert!(kinds(window.host.session(), path).is_empty());
    // The two steep sides are dearer still than the wooden bridge.
    assert_ne!(window.host.session().assets().track, paid);
}

/// The original's switch and its button with the lightning, from 1904 on.
#[test]
fn electric_track_is_laid_and_hung_by_mouse() {
    let mut early = at_work(country_of(1903, true, true));
    early.click_control(Control::Tool(Tool::Track), 100);
    settle(&mut early, 150);
    let there = |window: &Window, control| window.chrome.rect_of(control).is_some();
    assert!(!there(&early, Control::Electric) && !there(&early, Control::WireAll));

    let mut window = at_work(country_of(1904, true, true));
    let cash = window.host.session().player().cash;
    window.click_control(Control::Tool(Tool::Track), 100);
    window.click_control(Control::Electric, 200);
    settle(&mut window, 250);
    assert!(window.host.laid_as().electric);
    // New track has it at once.
    let from = end(WEST, true);
    let to = pull(&mut window, from, end(MIDDLE, false), 300);
    let_go(&mut window, to, 500);
    let count = |window: &Window| window.host.session().track_count(None);
    let laid = count(&window).electric;
    assert!(laid > 40, "{laid}");
    dump(&mut window, "16-electric-track");
    close_look(&mut window, [1_950.0, from[1]], 32, "17-the-wire");

    // The stations' own track has none: the button asks for all of it.
    window.click_control(Control::WireAll, 800);
    settle(&mut window, 850);
    let card = window.host.railway().take.expect("a question");
    assert!(card.sure && card.wire && !card.second, "{card:?}");
    assert!(card.title.starts_with("Hang a wire over all"), "{card:?}");
    assert!(card.lines[0].contains("% of your track is electric now"));
    dump(&mut window, "18-all-of-it-is-asked-about");
    let before = window.host.session().player().cash;
    window.click_control(Control::WireNow, 900);
    settle(&mut window, 950);
    assert_eq!(count(&window).electric, count(&window).pieces);
    assert!(window.host.session().player().cash < before);
    window.click_control(Control::WireAll, 1_000);
    settle(&mut window, 1_050);
    let card = window.host.railway().take.expect("why not");
    assert!(!card.sure && card.title.contains("electric already"));
    window.click_control(Control::LeaveTake, 1_100);
    window.click_control(Control::Undo, 1_200);
    window.click_control(Control::Undo, 1_300);
    assert_eq!(window.host.session().player().cash, cash);

    // Plain track gets it by a click on the line, which is asked about.
    window.click_control(Control::Electric, 1_400);
    settle(&mut window, 1_450);
    let to = pull(&mut window, from, end(MIDDLE, false), 1_500);
    let_go(&mut window, to, 1_700);
    assert_eq!(count(&window).electric, 0);
    window.click_control(Control::Electric, 1_800);
    settle(&mut window, 1_850);
    let spot = pixel(&mut window, [1_950.0, from[1]]);
    window.click(spot, 1_900);
    settle(&mut window, 1_950);
    let card = window.host.railway().take.expect("a question");
    assert!(card.sure && card.wire, "{card:?}");
    window.click_control(Control::WireNow, 2_000);
    settle(&mut window, 2_050);
    assert!(count(&window).electric > 40);
    let last = &window.host.session().orders().last().expect("one").order;
    assert!(matches!(last, SessionOrder::Electrify { .. }));
}
