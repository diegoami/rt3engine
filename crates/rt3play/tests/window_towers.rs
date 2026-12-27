//! A service tower between two near stations, in the window
//! (`docs/evidence/income-of-a-line-v1.md`): the pane says whose travel it ends. The original
//! does not say it. Needs `RT3_HOME`.

mod common;

use client_core::Tool;
use common::*;
use engine::freight::CELL_UNITS;
use engine::services::Serves;
use engine::session::{Session, SessionOrder};
use engine::track::distance;
use rt3ctl::session_cmd::{route_order, run, Action, SessionCommand, SessionStore};
use rt3play::chrome::Control;

/// Two stations 22 terrain cells apart with track between them, kept in a folder.
fn line(dir: &std::path::Path, home: &std::path::Path) {
    let files = || ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    let [checkpoint, log] = files();
    let _ = run(SessionCommand {
        checkpoint,
        log,
        path: Some(home.to_path_buf()),
        json: false,
        action: Action::InitMap {
            map: "Louisiana".to_string(),
            months: 400,
            seed: 7,
            costs: true,
            computer_players: 0,
        },
    });
    let [checkpoint, log] = files();
    let opened = SessionStore::open(checkpoint, log, Some(home.to_path_buf()));
    let mut opened = opened.map_err(|why| why.to_string()).expect("opens");
    let mut give = |order: SessionOrder| {
        opened.session.apply(order.clone()).expect("applied");
        let kept = opened.store.commit(&opened.session, &order);
        kept.map_err(|why| why.to_string()).expect("kept");
        opened.session.clone()
    };
    let mut session = give(SessionOrder::SetHorizon { months: Some(401) });
    let of = |session: &Session, name: &str| {
        let places = session.places();
        places.iter().find(|one| one.name == name).unwrap().at
    };
    let (houston, beaumont) = (of(&session, "Houston"), of(&session, "Beaumont"));
    let part = 22.0 * CELL_UNITS / distance(houston, beaumont);
    let other = [0, 1].map(|i| houston[i] + (beaumont[i] - houston[i]) * part);
    for near in [houston, other] {
        let steps = (-24..=24).flat_map(|x| (-24..=24).map(move |z| [x, z]));
        let points = steps.map(|by| by.map(|by| f64::from(by) * 23.0));
        let mut points: Vec<[f64; 2]> = points.map(|[x, z]| [near[0] + x, near[1] + z]).collect();
        points.sort_by(|a, b| distance(*a, near).total_cmp(&distance(*b, near)));
        let fits = |at: &[f64; 2]| session.check_trackside_station(*at, 0.0).is_ok();
        let at = points.into_iter().find(fits).expect("a site");
        session = give(SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        });
    }
    give(route_order(&session, 1, 2).expect("a way"));
}

#[test]
fn the_pane_says_whose_travel_a_tower_ends() {
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the words at a tower");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-towers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    line(&dir, &home);
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("resumes");
    window.chrome.close_briefing();
    settle(&mut window, 100);
    window.read_on(150);
    window.click_control(Control::Tool(Tool::Station), 200);
    window.click_control(Control::Serve(Serves::Tower), 300);
    let session = window.host.session();
    let [a, b] = [0, 1].map(|index| session.built_stations()[index].at);
    let along = |part: f64| {
        let near = [0, 1].map(|i| a[i] + (b[i] - a[i]) * part);
        let spot = session.service_spot(Serves::Tower, near);
        spot.expect("track").0.at
    };
    let (middle, end) = (along(0.5), along(0.85));
    let mut said = Vec::new();
    for (name, place) in [("middle", middle), ("end", end)] {
        window.host.look_at(place);
        settle(&mut window, 500);
        let at = pixel_in(&window, place);
        window.poll(&pointer(Some(at), false, 0.0, 600));
        let panel = window.host.tool_panel();
        said.push(
            panel
                .lines
                .iter()
                .any(|line| line.starts_with("Ends travel from ")),
        );
        if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
            let png = raster2d::png(&window.frame());
            let file = format!("tower-{name}.png");
            std::fs::write(std::path::Path::new(&dir).join(file), png).expect("png");
        }
    }
    assert_eq!(said, [true, false]);
    let _ = std::fs::remove_dir_all(&dir);
}
