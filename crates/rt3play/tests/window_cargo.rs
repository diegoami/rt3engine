//! What the window says of goods (#381): what a station has and pays, what the
//! train carries and was paid, and the loads a scenario asks for. Over an
//! authored map, and over *Ireland* with the installation's art; that test
//! skips itself without `RT3_HOME`.

mod common;
use client_core::Tool;
use common::*;
use engine::carriage::Opening;
use engine::freight::{
    BuildingKind, Cargo, Freight, FreightMap, Ground as Grid, Land, Placed, Recipe, Special,
};
use engine::session::{Session, SessionOrder};
use rt3play::chrome::{Chrome, Control, List};
use rt3play::clock::SessionClock;
use rt3play::{Projection, SessionHost};
use std::collections::{BTreeMap, BTreeSet};

/// The shared scenario over a map with a pit by Westville and a market for its
/// ore in Eastburg.
fn trading() -> Window {
    let size = 40;
    let land = Land {
        cols: size,
        rows: size,
        heights: vec![10.0; size * size],
        classes: vec![0; size * size],
    };
    let kind = |name: &str, industry, output, inputs| BuildingKind {
        name: name.to_string(),
        industry,
        port: false,
        special: Special::None,
        capacity: 0.0,
        cost: 0.0,
        upgradeable: false,
        recipes: vec![Recipe {
            output,
            inputs,
            years: (1800, 9999),
        }],
    };
    let at = |kind, x: f64| Placed {
        kind,
        x: x / 92.0,
        z: 1450.0 / 92.0,
        size: 1,
        town: 0,
    };
    let cargo = |name: &str, price| Cargo {
        name: name.to_string(),
        price,
        factor: 0.1,
        from_year: 1800,
        offered: true,
        express: false,
    };
    let map = FreightMap {
        ground: Grid::new(&land).expect("ground"),
        cargo: vec![cargo("Ore", 30_000.0), cargo("Tools", 170_000.0)],
        kinds: vec![
            kind("Pit", true, Some((0, 24.0)), vec![]),
            kind("Market", false, None, vec![(0, 24.0)]),
        ],
        buildings: vec![at(0, 1000.0), at(1, 1900.0)],
        start_year: 1840,
        economy: 2,
        opening: Vec::new(),
    };
    let owners = vec![1; map.ground.cells()];
    let mut freight = Freight::new(map, 5, 1).expect("freight");
    freight.warm_up();
    let opening = Opening {
        freight,
        owners,
        regions: BTreeSet::new(),
        speeds: BTreeMap::new(),
    };
    over(session().with_freight(opening).expect("freight"))
}

fn over(session: Session) -> Window {
    let mut chrome = Chrome::new(WIDTH, HEIGHT);
    let viewport = chrome.viewport();
    let host = SessionHost::new(
        session,
        client_core::session_scene::SavedTrack::new(Vec::new()),
        client_core::view::ViewState::new([1840.0, 1840.0], 1),
        viewport.w as u32,
        viewport.h as u32,
    )
    .with_projection(Projection::ThreeD);
    chrome.show_map(host.terrain(), &host.objective_towns());
    chrome.open_briefing();
    Window {
        chrome,
        host,
        clock: SessionClock::new(500, true),
    }
}

/// Two stations, a train between them and back, by the visible controls.
fn dispatched(window: &mut Window) -> [usize; 2] {
    two_stations_and_route(window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    let stations = window.host.railway().stations;
    let [west, east] = [stations[0].id, stations[1].id];
    for (index, id) in [west, east, west].into_iter().enumerate() {
        window.click_control(Control::AddStop(id), 1_200 + 100 * index as u64);
    }
    window.click_control(Control::Dispatch, 1_600);
    [west, east]
}

fn inside(window: &Window) {
    let sheet = window.chrome.cargo_rect().expect("a sheet");
    let v = window.chrome.viewport();
    assert!(sheet.x >= v.x && sheet.right() <= v.right(), "{sheet:?}");
    assert!(
        sheet.y > v.y && sheet.bottom() < i64::from(HEIGHT),
        "{sheet:?}"
    );
}

#[test]
fn the_trains_pane_says_what_it_carries_and_what_it_was_paid() {
    let mut window = trading();
    dispatched(&mut window);
    settle(&mut window, 1_800);
    let sheet = window.chrome.cargo_sheet().expect("the train's").clone();
    assert!(
        sheet.title.starts_with("The train carries, for East"),
        "{}",
        sheet.title
    );
    let [cargo, loads, worth, _] = &sheet.rows[0];
    assert_eq!(cargo, "Ore");
    assert!(loads.parse::<f64>().expect("a number") >= 0.5, "{loads}");
    assert!(worth.starts_with('$'), "{worth}");
    inside(&window);
    let with = window.frame();
    // The world under the sheet takes no click.
    let orders = window.host.orders().len();
    let (x, y) = window.chrome.cargo_rect().expect("a sheet").centre();
    window.click((x as f32, y as f32), 1_900);
    assert_eq!(window.host.orders().len(), orders);

    while window.host.session().trip_receipts().is_empty() {
        window.host.advance(1);
    }
    settle(&mut window, 2_000);
    let sheet = window.chrome.cargo_sheet().expect("the train's");
    assert!(sheet.foot.starts_with("The last trip: "), "{}", sheet.foot);
    assert!(sheet.foot.contains(" Ore $"), "{}", sheet.foot);
    assert_ne!(window.frame().rgba, with.rgba);
    window.click_control(Control::Tool(Tool::Select), 2_100);
    settle(&mut window, 2_200);
    assert!(
        window.chrome.cargo_rect().is_none(),
        "it goes with its pane"
    );
}

#[test]
fn a_stations_goods_are_listed_with_where_they_pay_more() {
    let mut window = trading();
    let [west, east] = dispatched(&mut window);
    window.click_control(Control::List(List::Stations), 2_000);
    settle(&mut window, 2_050);
    assert!(window.chrome.cargo_sheet().is_none(), "none is chosen");
    window.click_control(Control::Station(west), 2_100);
    settle(&mut window, 2_200);
    let sheet = window.chrome.cargo_sheet().expect("the station's").clone();
    assert!(sheet.title.starts_with("West"), "{}", sheet.title);
    let ore = sheet.rows.iter().find(|row| row[0] == "Ore").expect("ore");
    assert!(ore[3].contains(" at East"), "{ore:?}");
    inside(&window);
    let said = window.host.session().goods(west);
    let ore = said.iter().find(|goods| goods.cargo == "Ore").expect("ore");
    let price = sheet.rows.iter().find(|row| row[0] == "Ore").expect("ore")[2].clone();
    assert_eq!(
        price,
        format!("${}K", (f64::from(ore.price) / 1_000.0).round())
    );
    // No tools are made here, but they have a price.
    assert!(sheet.foot.contains("Tools $"), "{}", sheet.foot);

    window.click_control(Control::Station(east), 2_300);
    settle(&mut window, 2_400);
    let sheet = window.chrome.cargo_sheet().expect("the station's");
    let ore = sheet.rows.iter().find(|row| row[0] == "Ore");
    assert!(
        ore.is_none_or(|row| row[3] == "pays best here"),
        "{sheet:?}"
    );
    // The tall list stands where the sheet would.
    window.click_control(Control::Expand(true), 2_500);
    settle(&mut window, 2_600);
    assert!(window.chrome.cargo_rect().is_none());
}

#[test]
fn a_game_with_declared_fares_shows_no_goods() {
    let mut window = Window::opened();
    let [west, _] = dispatched(&mut window);
    settle(&mut window, 1_800);
    assert!(window.chrome.cargo_sheet().is_none());
    window.click_control(Control::List(List::Stations), 2_000);
    window.click_control(Control::Station(west), 2_100);
    settle(&mut window, 2_200);
    assert!(window.chrome.cargo_sheet().is_none());
}

/// Writes a private picture when `RT3_CARGO_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_CARGO_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// *Ireland* asks for 50 loads of clothing. The orders are given to the host;
/// the panes are looked at as a player opens them.
#[test]
fn ireland_shows_its_goods_and_the_loads_it_asks_for() {
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping Ireland's goods");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-goods-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let _ = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
        checkpoint: dir.join("session.json"),
        log: dir.join("orders.jsonl"),
        path: Some(home),
        json: false,
        action: rt3ctl::session_cmd::Action::InitMap {
            map: "Ireland".to_string(),
            months: 600,
            seed: 7,
            costs: true,
        },
    });
    {
        let [checkpoint, log] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
        let opened = rt3ctl::session_cmd::SessionStore::open(checkpoint, log, None);
        let mut opened = opened
            .map_err(|refusal| refusal.to_string())
            .expect("opens");
        let mut order = |session: &mut Session, order: SessionOrder| {
            session.apply(order.clone()).expect("applied");
            let kept = opened.store.commit(session, &order);
            kept.map_err(|refusal| refusal.to_string()).expect("kept");
        };
        let session = &mut opened.session;
        for town in ["Lifford", "Coleraine"] {
            let centre = session.places().iter().find(|p| p.name == town).unwrap().at;
            let at = (0..41 * 41)
                .map(|nth| [nth % 41 - 20, nth / 41 - 20].map(f64::from))
                .map(|[dx, dz]| [centre[0] + dx * 23.0, centre[1] + dz * 23.0])
                .filter(|at| session.check_trackside_station(*at, 0.0).is_ok())
                .min_by(|a, b| {
                    let away = |at: &[f64; 2]| engine::track::distance(*at, centre);
                    away(a).total_cmp(&away(b))
                })
                .expect("a site");
            order(
                session,
                SessionOrder::BuildTracksideStation { at, heading: 0.0 },
            );
        }
        let line = rt3ctl::session_cmd::route_order(session, 1, 2).expect("a way");
        order(session, line);
    }
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    let stations = window.host.railway().stations;
    let [west, east] = [stations[0].id, stations[1].id];
    for (index, id) in [west, east, west].into_iter().enumerate() {
        window.click_control(Control::AddStop(id), 1_200 + 100 * index as u64);
    }
    window.click_control(Control::Dispatch, 1_600);
    window.host.advance(360 * 3);
    // On its way with goods.
    let under_way = |window: &Window| {
        let session = window.host.session();
        let train = session.player_train().as_ref();
        !session.aboard().is_empty() && train.is_some_and(|train| train.movement.speed > 20.0)
    };
    while !under_way(&window) {
        window.host.advance(1);
    }
    window.click_control(Control::FocusTrain, 1_650);
    settle(&mut window, 1_700);
    let sheet = window.chrome.cargo_sheet().expect("the train's");
    assert!(
        sheet.rows.iter().any(|row| row[0] == "Clothing"),
        "{sheet:?}"
    );
    assert!(sheet.foot.contains("Clothing $"), "{}", sheet.foot);
    inside(&window);
    shot(&mut window, "train");

    window.click_control(Control::Tool(Tool::Select), 1_800);
    settle(&mut window, 1_900);
    let goal = window.host.goal().expect("a goal");
    let hauled = window
        .host
        .session()
        .hauled(Some(b"Clothing"), rt3_kit::events::kind::Period::LifeToDate);
    let hauled = hauled.expect("counted") as i64;
    assert!(hauled > 0);
    assert_eq!(goal.steps[0].0, format!("{hauled} of 50 loads of clothing"));
    shot(&mut window, "goal");

    window.click_control(Control::List(List::Stations), 2_000);
    window.click_control(Control::Station(west), 2_100);
    settle(&mut window, 2_200);
    let sheet = window.chrome.cargo_sheet().expect("the station's");
    assert!(sheet.rows.len() > 3, "{sheet:?}");
    inside(&window);
    shot(&mut window, "station");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
