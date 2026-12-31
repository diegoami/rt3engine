//! The window that tells of a new locomotive, a new kind of industry and industry that works
//! in another way (#764). With `RT3_NEW_SHOTS=<folder>` it leaves pictures there. They hold
//! the original's art: look at them, never commit them.

mod common;

use client_core::Tool;
use common::{settle, wander, Installed, Window};
use rt3play::chrome::{Control, List};
use rt3play::novelty::About;
use rt3play::options::Options;

/// A few days, with the first answer to what the map asks and its news read. `false` at the
/// end of the game.
fn days(window: &mut Window, now: &mut u64) -> bool {
    *now += 400;
    settle(window, *now);
    for close in [Control::CloseNews, Control::Continue, Control::Answer(0)] {
        if window.chrome.rect_of(close).is_some() {
            window.click_control(close, *now + 50);
            return true;
        }
    }
    let before = window.host.session().tick();
    if window.chrome.novelty_rect().is_none() {
        window.host.advance(10);
    }
    window.chrome.novelty_rect().is_some() || window.host.session().tick() > before
}

/// The clock runs until something new is told; `None` when nothing was for so many months.
fn until_new(window: &mut Window, now: &mut u64, months: u32) -> Option<About> {
    let end = window.host.session().month() + months;
    while window.host.session().month() < end && days(window, now) {
        if let Some(new) = window.chrome.novelty() {
            return Some(new.about.clone());
        }
    }
    None
}

fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_NEW_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

fn open(name: &str, map: &str, size: (u32, u32)) -> Option<(Window, std::path::PathBuf)> {
    let dir = std::env::temp_dir().join(format!("rt3play-new-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let window = Installed::open_map(&dir, map, size, true);
    if window.is_none() {
        eprintln!("RT3_HOME unset; skipping what is new");
    }
    let mut window = window?;
    window.click_control(Control::Start, 10);
    Some((window, dir))
}

/// Each window as it comes: whole, by itself, with its frame's buttons, and the clock waits.
#[test]
fn what_is_new_opens_a_window_at_every_size() {
    let sizes = [(640, 480), (800, 600), (1366, 768), (2560, 1440)];
    let mut kinds = std::collections::BTreeSet::new();
    for (nth, size) in sizes.into_iter().enumerate() {
        let map = ["France", "Mississippi Valley"][nth % 2];
        let Some((mut window, dir)) = open(&format!("{}", size.0), map, size) else {
            return;
        };
        let mut now = 1_000;
        for shown in 0..12 {
            let Some(about) = until_new(&mut window, &mut now, 120) else {
                break;
            };
            let kind = match about {
                About::Engine(_) => "engine",
                About::Industry { .. } => "industry",
                About::Recipes => "recipes",
                About::Year(_) => "year",
                About::Record(_) => "record",
            };
            kinds.insert(kind);
            shot(&mut window, &format!("{}-{shown}-{kind}", size.0));
            let _ = window.frame();
            let cut = window.chrome.skin().cut();
            assert!(cut.is_empty(), "{size:?}: cut off: {cut:?}");
            let cramped = window.chrome.skin().cramped();
            assert!(cramped.is_empty(), "{size:?}: no room: {cramped:?}");
            assert!(wander::on_each_other(&window.chrome).is_empty());
            let spare = window.chrome.novelty_spare().expect("it is open");
            assert!(kind == "year" || spare >= 0, "{size:?}: {spare}");
            assert!(window.chrome.holds_the_clock());
            let rect = window.chrome.novelty_rect().expect("it is open");
            assert!(
                rect.y >= 0 && rect.bottom() <= i64::from(size.1),
                "{rect:?}"
            );
            window.click_control(Control::LeaveNew, now + 100);
        }
        drop(window);
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(
        kinds.contains("engine") && kinds.contains("year"),
        "{kinds:?}"
    );
}

/// Its button opens the train window with that locomotive chosen, and buys nothing.
#[test]
fn a_new_locomotive_is_looked_at_and_not_bought() {
    let Some((mut window, dir)) = open("look", "France", (1024, 768)) else {
        return;
    };
    let mut now = 1_000;
    let name = loop {
        match until_new(&mut window, &mut now, 240).expect("one comes") {
            About::Engine(name) => break name,
            _ => drop(window.click_control(Control::LeaveNew, now + 100)),
        }
    };
    let orders = window.host.orders().len();
    assert!(
        window.chrome.rect_of(Control::NewTrains).is_none(),
        "none to replace"
    );
    window.click_control(Control::NewLook, now + 100);
    settle(&mut window, now + 200);
    assert!(window.chrome.novelty_rect().is_none());
    assert_eq!(window.chrome.tool(), Tool::Train);
    let engines = window.host.railway().engines;
    let chosen = engines.iter().find(|one| one.chosen).expect("one");
    assert_eq!(chosen.name, name);
    assert_eq!(window.host.orders().len(), orders);
    shot(&mut window, "looked-at");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A station at each of two towns, and the line between them.
fn joined(window: &mut Window, towns: [&str; 2]) {
    let places = window.host.session().places();
    let of = |name: &str| {
        let one = places.iter().find(|one| one.name == name);
        one.expect("a town").at
    };
    let towns = towns.map(of);
    let mut now = 100;
    while days(window, &mut now) && window.host.session().tick() == 0 {}
    window.click_control(Control::Tool(Tool::Station), 1_600);
    for at in towns {
        window.host.look_at(at);
        settle(window, 1_700);
        let pixel = common::in_view(window, at, true);
        window.click(pixel, 1_800);
    }
    window.click_control(Control::Tool(Tool::Track), 1_850);
    window.click_control(Control::Route, 1_900);
}

/// A train that sets a record of speed: its window comes on the day, names it and leads to
/// it; its star stands in the list, and its name can be changed at once.
#[test]
fn a_record_of_speed_is_told_and_the_train_named() {
    let Some((mut window, dir)) = open("record", "Germantown", (1366, 768)) else {
        return;
    };
    joined(&mut window, ["Springfield", "St. Louis"]);
    // Somebody waits by then.
    let mut now = 2_000;
    let start = window.host.session().month() + 5;
    while window.host.session().month() < start {
        days(&mut window, &mut now);
        window.leave_new(now);
    }
    window.click_control(Control::Tool(Tool::Train), now + 200);
    let sold = window.host.session().on_sale().expect("a market");
    let fast = sold
        .iter()
        .max_by(|a, b| a.top_speed.total_cmp(&b.top_speed));
    let fast = fast.expect("one is on sale").name.clone();
    window.host.choose_engine(&fast);
    window.click_control(Control::Buy, now + 300);
    for stop in window.host.railway().stations {
        window.click_control(Control::AddStop(stop.id), now + 400);
    }
    // Only a train with passengers, mail or troops sets a record.
    window.click_control(Control::Cargo, now + 420);
    window.click_control(Control::TakeExpress, now + 440);
    window.click_control(Control::TakeAtMost(1), now + 450);
    window.click_control(Control::LeaveCargo, now + 460);
    window.click_control(Control::Dispatch, now + 500);
    let train = window.host.session().trains()[0].id;
    now += 1_000;
    loop {
        match until_new(&mut window, &mut now, 60).expect("a record") {
            About::Record(of) => break assert_eq!(of, train),
            _ => drop(window.click_control(Control::LeaveNew, now + 100)),
        }
    }
    let name = window
        .host
        .session()
        .train_name(train)
        .expect("a name")
        .to_string();
    for size in [(640, 480), (1366, 768), (2560, 1440)] {
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        settle(&mut window, now + 200);
        assert!(window.chrome.novelty_spare() >= Some(0));
        shot(&mut window, &format!("record-{}", size.0));
        let cut = window.chrome.skin().cut();
        assert!(cut.is_empty(), "{cut:?}");
    }
    let words = window.chrome.novelty().expect("open").words.join(" ");
    assert!(words.contains(&name), "{words}");
    window.click_control(Control::NewName, now + 300);
    settle(&mut window, now + 400);
    assert!(window.chrome.is_typing());
    shot(&mut window, "record-name");
    window.click_control(Control::LeaveName, now + 500);
    window.click_control(Control::List(List::Trains), now + 600);
    settle(&mut window, now + 700);
    assert!(window.host.railway().trains[0].look.famous);
    shot(&mut window, "record-star");
    // Its arrows: green where it goes, and a click on the other sends it there at once.
    window.click_control(Control::Train(train), now + 800);
    settle(&mut window, now + 900);
    let bound = |window: &Window| window.host.session().bound_for(train).expect("a stop");
    while window.host.session().trains()[0]
        .trip
        .is_some_and(|trip| trip.dwelling())
    {
        days(&mut window, &mut now);
        window.leave_new(now);
    }
    settle(&mut window, now + 910);
    let (to, orders) = (bound(&window), window.host.orders().len());
    let route = window.host.railway().route;
    assert_eq!(route.iter().position(|stop| stop.current), Some(to));
    for size in [(640, 480), (1366, 768)] {
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        settle(&mut window, now + 920);
        assert!(wander::on_each_other(&window.chrome).is_empty());
        shot(&mut window, &format!("arrows-{}", size.0));
    }
    window.click_control(Control::HeadFor(1 - to), now + 950);
    settle(&mut window, now + 1_000);
    assert_eq!(bound(&window), 1 - to);
    assert_eq!(window.host.orders().len(), orders + 1);
    // Where it goes already a click does nothing.
    window.click_control(Control::HeadFor(1 - to), now + 1_050);
    settle(&mut window, now + 1_100);
    assert_eq!(window.host.orders().len(), orders + 1);
    shot(&mut window, "arrows-sent");
    // It is told once.
    let before = window.host.session().fames().len();
    for _ in 0..20 {
        days(&mut window, &mut now);
        assert!(window.chrome.novelty().is_none_or(|one| {
            !matches!(one.about, About::Record(_)) || window.host.session().fames().len() > before
        }));
    }
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Beside the player's own, with the way to the trains it could serve, the oldest first.
#[test]
fn a_new_locomotive_stands_beside_ones_own() {
    let Some((mut window, dir)) = open("own", "France", (640, 480)) else {
        return;
    };
    joined(&mut window, ["Paris", "Amiens"]);
    window.click_control(Control::Tool(Tool::Train), 2_000);
    let slowest = window.host.railway().engines;
    let slowest = slowest.last().expect("one is on sale").name.clone();
    window.host.choose_engine(&slowest);
    window.click_control(Control::Buy, 2_100);
    assert_eq!(window.host.session().trains().len(), 1);
    window.click_control(Control::LeaveTrain, 2_200);
    let mut now = 3_000;
    loop {
        match until_new(&mut window, &mut now, 240).expect("one comes") {
            About::Engine(_) => break,
            _ => drop(window.click_control(Control::LeaveNew, now + 100)),
        }
    }
    shot(&mut window, "beside");
    let cut = window.chrome.skin().cut();
    assert!(cut.is_empty(), "{cut:?}");
    assert!(window.chrome.novelty_spare() >= Some(0));
    let new = window.chrome.novelty().expect("open").clone();
    assert_eq!(new.slower, 1, "{new:?}");
    assert!(
        new.figures.iter().all(|[_, _, own]| !own.is_empty()),
        "{new:?}"
    );
    window.click_control(Control::NewTrains, now + 100);
    settle(&mut window, now + 200);
    assert_eq!(window.chrome.list(), Some(List::Trains));
    assert!(window.chrome.novelty_rect().is_none());
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// As a year ends the ledger lies there with the year on its cover: a click opens it, the
/// clock waits until it is read, and one who does not want that sets it.
#[test]
fn the_ledger_comes_as_a_year_ends() {
    let Some((mut window, dir)) = open("year", "Mississippi Valley", (1024, 768)) else {
        return;
    };
    let started = window.host.session().date().expect("a date").year as i32;
    let mut now = 1_000;
    let next = |window: &mut Window, now: &mut u64| loop {
        match until_new(window, now, 40).expect("a year ends") {
            About::Year(year) => return year,
            _ => drop(window.click_control(Control::LeaveNew, *now + 100)),
        }
    };
    assert_eq!(next(&mut window, &mut now), started);
    let date = window.host.session().date().expect("a date");
    assert_eq!((date.year as i32, date.month), (started + 1, 1));
    shot(&mut window, "cover");
    window.click_control(Control::NewLook, now + 100);
    settle(&mut window, now + 200);
    assert!(window.chrome.wants_ledger().is_some() && window.chrome.holds_the_clock());
    shot(&mut window, "opened");
    window.click_control(Control::LeaveCargo, now + 300);
    settle(&mut window, now + 400);
    // What else came with the year waits for its turn.
    assert!(window.chrome.wants_ledger().is_none());
    // One that the player opens stops nothing, as before.
    while window.chrome.novelty_rect().is_some() {
        window.click_control(Control::LeaveNew, now + 500);
    }
    window.click_control(Control::Ledger, now + 600);
    settle(&mut window, now + 700);
    assert!(!window.chrome.holds_the_clock());
    window.click_control(Control::LeaveCargo, now + 800);
    now += 1_000;
    // The ribbon leaves it shut.
    assert_eq!(next(&mut window, &mut now), started + 1);
    window.click_control(Control::LeaveNew, now + 100);
    assert!(window.chrome.wants_ledger().is_none());
    window.chrome.set_options(Options {
        yearly_ledger: false,
        ..Options::default()
    });
    let end = window.host.session().month() + 13;
    while window.host.session().month() < end {
        if let Some(about) = until_new(&mut window, &mut now, 1) {
            assert!(!matches!(about, About::Year(_)));
            window.click_control(Control::LeaveNew, now + 100);
        }
    }
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Where no window is wanted a line says it, and nothing waits.
#[test]
fn a_switch_leaves_it_to_the_corner() {
    let Some((mut window, dir)) = open("line", "France", (1024, 768)) else {
        return;
    };
    window.chrome.set_options(Options {
        new_engines: false,
        new_industry: false,
        new_recipes: false,
        yearly_ledger: false,
        records: false,
        ..Options::default()
    });
    let mut now = 1_000;
    let mut told = false;
    while !told && days(&mut window, &mut now) {
        assert!(window.chrome.novelty_rect().is_none());
        let banner = window.chrome.banner().unwrap_or_default();
        told = banner.starts_with("New locomotive: ");
    }
    assert!(told);
    // The page of the options that says so, whole at the smallest size.
    use rt3play::chrome::{MenuDo, MenuPage};
    rt3play::launch::resize(&mut window.chrome, &mut window.host, (640, 480));
    window.click_control(Control::File, now + 100);
    window.click_control(Control::Settings, now + 200);
    let show = |page| Control::Menu(MenuDo::Show(page));
    window.click_control(show(MenuPage::Options), now + 300);
    settle(&mut window, now + 350);
    let menu = window.chrome.menu_rect().expect("the options");
    assert!(menu.y >= 0 && menu.bottom() <= 480, "{menu:?}");
    shot(&mut window, "options");
    // The light can be held at any hour, round the clock.
    window.click_control(Control::Menu(MenuDo::Light), now + 360);
    assert_eq!(window.chrome.options().hour, Some(12));
    for _ in 0..13 {
        window.click_control(Control::Menu(MenuDo::Later), now + 370);
    }
    assert_eq!(window.chrome.options().hour, Some(1));
    settle(&mut window, now + 380);
    shot(&mut window, "hour");
    let cut = window.chrome.skin().cut();
    assert!(cut.is_empty(), "{cut:?}");
    window.click_control(Control::Menu(MenuDo::Light), now + 390);
    assert_eq!(window.chrome.options().hour, None);
    window.click_control(show(MenuPage::Windows), now + 400);
    settle(&mut window, now + 450);
    shot(&mut window, "windows");
    window.click_control(Control::Menu(MenuDo::NewEngines), now + 500);
    assert!(window.chrome.options().new_engines);
    assert_ne!(window.chrome.list(), Some(List::Trains));
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
