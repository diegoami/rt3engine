//! The button for a train's priority in the list, a train the player stops there, and the names
//! of trains and stations as the window shows them (#693, `docs/evidence/train-priority-v1.md`).
//! Over the installation's *Germantown*; skips itself without `RT3_HOME`.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use engine::freight::CELL_UNITS;
use engine::session::{Priority, Session, SessionOrder};
use rt3ctl::session_cmd::{self, route_order, Action, SessionCommand, SessionStore};
use rt3play::chrome::{Control, List, Named, Typed};
use rt3play::{window, HostKey, Poll};

fn dump(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        let png = raster2d::png(&window.frame());
        std::fs::write(dir.join(format!("{name}.png")), png).expect("png");
    }
}

/// Two stations with a line between them and two trains on it, kept in a folder.
fn railway(dir: &Path, home: &Path) {
    let [checkpoint, log] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    let _ = session_cmd::run(SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.to_path_buf()),
        json: false,
        action: Action::InitMap {
            map: "Germantown".to_string(),
            months: 600,
            seed: 7,
            costs: true,
            computer_players: 0,
        },
    });
    let opened = SessionStore::open(checkpoint, log, None);
    let mut opened = opened.map_err(|why| why.to_string()).expect("opens");
    let mut order = |session: &mut Session, order: SessionOrder| {
        session.apply(order.clone()).expect("applied");
        let kept = opened.store.commit(session, &order);
        kept.map_err(|why| why.to_string()).expect("kept");
    };
    let session = &mut opened.session;
    while let Some(event) = session.asked().map(|asked| asked.event.id) {
        order(session, SessionOrder::AnswerChoice { event, answer: 1 });
    }
    let towns: Vec<[f64; 2]> = session.places().iter().map(|town| town.at).collect();
    let far = |(a, b): &([f64; 2], [f64; 2])| engine::track::distance(*a, *b) / CELL_UNITS;
    let pairs = towns
        .iter()
        .flat_map(|a| towns.iter().map(move |b| (*a, *b)));
    let pair = pairs
        .filter(|pair| (15.0..60.0).contains(&far(pair)))
        .min_by(|a, b| far(a).total_cmp(&far(b)));
    let (a, b) = pair.expect("two towns");
    for town in [a, b] {
        let steps = (0..41 * 41).map(|nth| [nth % 41 - 20, nth / 41 - 20].map(f64::from));
        let sites = steps.map(|[dx, dz]| [town[0] + dx * 23.0, town[1] + dz * 23.0]);
        let at = sites
            .filter(|at| session.check_trackside_station(*at, 0.0).is_ok())
            .min_by(|a, b| {
                let away = |at: &[f64; 2]| engine::track::distance(*at, town);
                away(a).total_cmp(&away(b))
            });
        let station = SessionOrder::BuildTracksideStation {
            at: at.expect("a site"),
            heading: 0.0,
            size: Default::default(),
        };
        order(session, station);
    }
    let way = route_order(session, 1, 2).expect("a way");
    order(session, way);
    let stops: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    // The cheapest that is sold and can be paid.
    let models = &session.market().expect("a market").models;
    let sold = models.iter().map(|one| one.name.clone());
    let locomotive = sold
        .filter(|name| session.check_buy(name, &[]).is_ok())
        .min_by(|a, b| {
            let price = |name: &str| {
                let prices = session.prices().expect("prices");
                let one = prices.locomotives.iter().find(|one| one.name == name);
                one.map_or(f64::MAX, |one| one.price)
            };
            price(a).total_cmp(&price(b))
        });
    let locomotive = locomotive.expect("a locomotive");
    let cars = vec!["Boxcar".to_string(); 4];
    for turned in [false, true] {
        order(
            session,
            SessionOrder::BuyTrain {
                locomotive: locomotive.clone(),
                cars: cars.clone(),
            },
        );
        let mut stops = stops.clone();
        if turned {
            stops.reverse();
        }
        let train = session.player_train_id();
        order(
            session,
            SessionOrder::AssignSchedule {
                train,
                stops,
                dwell_ticks: 5,
            },
        );
    }
    let saved = opened.store.save(&opened.session);
    saved.map_err(|why| why.to_string()).expect("saved");
}

#[test]
fn a_click_before_a_train_gives_it_the_next_priority_and_stops_it() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the priority of trains");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-priority-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    railway(&dir, &home);
    let mut window = Installed::resume(&dir, 1024, 768).expect("the installation");
    window.read_on(40);
    settle(&mut window, 100);
    window.click_control(Control::List(List::Trains), 200);
    let ids: Vec<usize> = (window.host.session().trains().iter())
        .map(|train| train.id)
        .collect();
    let first = ids[0];
    let button = Control::Priority(first);
    let priority = |window: &Window| window.host.session().trains()[0].priority;
    assert_eq!(priority(&window), Some(Priority::Normal));
    // The button lies in the row, and a click on it does not open the train.
    let [row, own] = [Control::Train(first), button].map(|one| window.chrome.rect_of(one));
    let (row, own) = (row.expect("its row"), own.expect("its button"));
    assert!(own.x >= row.x && own.right() < row.x + row.w / 4 && own.bottom() <= row.bottom());
    let orders = window.host.orders().len();
    window.click_control(button, 300);
    assert_eq!(priority(&window), Some(Priority::High));
    assert_eq!(window.host.orders().len(), orders + 1);
    assert!(window.chrome.rect_of(button).is_some(), "still the list");
    dump(&mut window, "priority-high");
    window.click_control(button, 400);
    assert_eq!(priority(&window), Some(Priority::Stopped));
    settle(&mut window, 500);
    dump(&mut window, "priority-stopped");
    window.click_control(button, 600);
    window.click_control(button, 700);
    assert_eq!(priority(&window), Some(Priority::Normal));
    // The same button stands in the train's own pane, and a click leaves the pane open.
    window.click_control(Control::Train(first), 800);
    settle(&mut window, 850);
    assert!(window.chrome.rect_of(Control::Train(first)).is_none());
    window.click_control(button, 900);
    assert_eq!(priority(&window), Some(Priority::High));
    assert!(window.chrome.rect_of(Control::Retire).is_some(), "its pane");
    settle(&mut window, 1_000);
    dump(&mut window, "priority-pane");
    // On one day the log has only where the button ended.
    let log = window.host.log();
    let log = log.borrow();
    let words = log.events().iter().map(|one| one.words.clone());
    let words: Vec<String> = words.filter(|one| one.contains("priority")).collect();
    assert_eq!(words, ["Train 1 has a high priority"]);
    drop(log);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Writes in the box, as the program does with the keys that were pressed; the keys that would
/// do something else are pressed with them.
fn write(window: &mut Window, typed: Typed, t_ms: u64) {
    let mut poll = Poll {
        keys: vec![HostKey::Plus, HostKey::Left],
        ..pointer(None, false, 0.0, t_ms)
    };
    let (chrome, host, clock) = (&mut window.chrome, &mut window.host, &mut window.clock);
    assert!(window::type_in(chrome, host, clock, &mut poll, &typed));
    assert!(poll.keys.is_empty(), "they do nothing else");
    window.poll(&poll);
}

#[test]
fn a_train_and_a_station_get_names_from_the_keyboard() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the names");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    railway(&dir, &home);
    let mut window = Installed::resume(&dir, 1024, 768).expect("the installation");
    window.read_on(40);
    settle(&mut window, 100);
    window.click_control(Control::List(List::Trains), 200);
    let train = window.host.session().trains()[0].id;
    window.click_control(Control::Train(train), 300);
    settle(&mut window, 400);
    dump(&mut window, "names-train");
    let view = window.host.view().centre();
    let say = |text: &str| Typed {
        text: text.to_string(),
        ..Typed::default()
    };
    let enter = || Typed {
        done: true,
        ..Typed::default()
    };
    window.click_control(Control::Name(Named::Train(train)), 1_000);
    write(&mut window, say("The Flyerr"), 1_100);
    let back = Typed {
        back: 1,
        ..Typed::default()
    };
    write(&mut window, back, 1_200);
    dump(&mut window, "names-box");
    let orders = window.host.orders().len();
    write(&mut window, enter(), 1_300);
    assert!(!window.chrome.is_typing());
    assert_eq!(window.host.session().train_name(train), Some("The Flyer"));
    assert_eq!(window.host.orders().len(), orders + 1);
    assert_eq!(window.host.view().centre(), view, "no key moved the map");
    // Given up, and a number alone, which is refused and stays to be changed.
    window.click_control(Control::Name(Named::Train(train)), 2_000);
    write(&mut window, say(" II"), 2_100);
    let gives_up = Typed {
        gives_up: true,
        ..Typed::default()
    };
    write(&mut window, gives_up, 2_200);
    assert_eq!(window.host.session().train_name(train), Some("The Flyer"));
    window.click_control(Control::Name(Named::Train(train)), 3_000);
    let number = Typed {
        back: 30,
        text: "7".to_string(),
        ..Typed::default()
    };
    write(&mut window, number, 3_100);
    write(&mut window, enter(), 3_200);
    assert!(window.chrome.is_typing(), "it is refused");
    window.click_control(Control::LeaveName, 3_300);
    // A station from its own sheet.
    window.click_control(Control::List(List::Stations), 4_000);
    let station = window.host.session().built_stations()[0].id;
    window.click_control(Control::Station(station), 4_100);
    settle(&mut window, 4_200);
    dump(&mut window, "names-station");
    window.click_control(Control::Name(Named::Station(station)), 5_000);
    // No more than thirty letters go in.
    write(&mut window, say(&"Union ".repeat(9)), 5_100);
    write(&mut window, enter(), 5_200);
    let name = "Union ".repeat(5);
    let given = window.host.session().station_name(station);
    assert_eq!(given, Some(name.trim()));
    window.click_control(Control::List(List::Trains), 6_000);
    settle(&mut window, 6_100);
    dump(&mut window, "names-list");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
