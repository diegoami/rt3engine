//! Stations of three sizes in the window, by mouse at 800 × 600
//! (`docs/evidence/station-sizes-v1.md`).

mod common;

use client_core::Tool;
use common::*;
use engine::prices::Prices;
use engine::session::{Session, SessionOrder, StationSize};
use rt3play::chrome::{Control, List};

fn game(cash: f64) -> Window {
    let prices = Prices::new(50_000.0, Vec::new());
    let session = session_with(cash).with_prices(prices);
    let session = session.and_then(|session| session.with_freight(ore()));
    let mut window = over(session.expect("a game"));
    window.click_control(Control::Start, 50);
    window.click_control(Control::Tool(Tool::Station), 100);
    settle(&mut window, 150);
    window
}

/// A viewing aid when a directory is named; never committed.
fn dump(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        let png = raster2d::png(&window.frame());
        std::fs::write(dir.join(format!("{name}.png")), png).expect("png");
    }
}

fn session_of(window: &Window) -> &Session {
    window.host.session()
}

/// What the pane says with the pointer at a place, and the price beside it.
fn said(window: &mut Window, at: (f32, f32), t_ms: u64) -> (Vec<String>, String) {
    window.poll(&pointer(Some(at), false, 0.0, t_ms));
    let panel = window.host.tool_panel();
    assert_eq!(panel.notice, None, "{panel:?}");
    (panel.lines, panel.cost.expect("a price"))
}

/// The size is chosen before the place, and the pane says what it costs and how many
/// buildings it reaches where the pointer is. The larger one reaches further on the map.
#[test]
fn a_station_is_built_in_the_size_that_is_chosen() {
    let mut window = game(1e6);
    // By the pit at Westville.
    let at = site(&mut window, [1_100.0, 1_450.0]);
    let mut reached = Vec::new();
    for (nth, (size, price)) in StationSize::ALL
        .into_iter()
        .zip(["$50K", "$100K", "$200K"])
        .enumerate()
    {
        let now = 1_000 * (nth as u64 + 1);
        window.click_control(Control::Size(size), now);
        settle(&mut window, now + 50);
        assert_eq!(window.host.railway().station_size, size);
        let (lines, cost) = said(&mut window, at, now + 100);
        assert_eq!(cost, price);
        let line = lines.iter().find(|line| line.starts_with("Reaches "));
        reached.push(line.expect("what it reaches").clone());
        dump(&mut window, &format!("size-{}", size.name()));
    }
    // The market at the other end is in the large one's reach alone.
    assert!(reached[0].ends_with(", 1 other"), "{reached:?}");
    assert!(reached[2].ends_with(", 2 others"), "{reached:?}");
    let cash = session_of(&window).player().cash;
    window.click(at, 5_000);
    let SessionOrder::BuildTracksideStation { size, .. } =
        &window.host.orders().last().expect("an order").order
    else {
        panic!("{:?}", window.host.orders());
    };
    assert_eq!(*size, StationSize::Large);
    assert_eq!(cash - session_of(&window).player().cash, 200_000.0);
}

/// A size there is no money for is refused with the reason, and a click builds nothing.
#[test]
fn a_size_that_cannot_be_paid_is_refused_at_the_pointer() {
    let mut window = game(150_000.0);
    let at = site(&mut window, HOUSE);
    window.click_control(Control::Size(StationSize::Large), 1_000);
    window.poll(&pointer(Some(at), false, 0.0, 1_100));
    let notice = window.host.tool_panel().notice.expect("a reason");
    assert!(notice.contains("cannot pay"), "{notice}");
    window.click(at, 1_200);
    assert!(session_of(&window).built_stations().is_empty());
    window.click_control(Control::Size(StationSize::Medium), 2_000);
    window.click(at, 2_100);
    assert_eq!(
        session_of(&window)
            .built_stations()
            .last()
            .expect("one")
            .size,
        1
    );
}

/// A small station is made larger from its sheet, at the full price, and at once large;
/// then there is no larger one to offer.
#[test]
fn a_station_is_made_larger_from_its_sheet() {
    let mut window = game(1e6);
    let at = site(&mut window, HOUSE);
    window.click(at, 1_000);
    let id = session_of(&window).built_stations().last().expect("one").id;
    window.click_control(Control::Tool(Tool::Select), 2_000);
    window.click_control(Control::List(List::Stations), 2_100);
    window.click_control(Control::Station(id), 2_200);
    settle(&mut window, 2_300);
    dump(&mut window, "enlarge");
    let sheet = window.chrome.cargo_rect().expect("its sheet");
    for (size, label) in [
        (StationSize::Medium, "Make medium $100K"),
        (StationSize::Large, "Make large $200K"),
    ] {
        let controls = window.chrome.controls();
        let button = controls
            .iter()
            .find(|(control, _)| *control == Control::Enlarge(id, size));
        let (_, r) = button.expect("a button");
        let sheet_of = window.host.railway().goods.expect("its goods");
        assert!(sheet_of.larger.iter().any(|one| one.label == label));
        // It is drawn, and not only there to be clicked.
        let before = window.frame();
        let (x, y) = r.centre();
        window.poll(&pointer(Some((x as f32, y as f32)), false, 0.0, 2_400));
        let drawn = changed(&before, &window.frame()).into_iter();
        let drawn = drawn.filter(|(x, y)| r.contains(*x as f64, *y as f64));
        assert!(drawn.count() > 20, "{label}");
        assert!(r.x >= sheet.x && r.right() <= sheet.right());
        assert!(r.y > sheet.y && r.bottom() <= sheet.bottom());
    }
    let cash = session_of(&window).player().cash;
    window.click_control(Control::Enlarge(id, StationSize::Large), 3_000);
    settle(&mut window, 3_100);
    assert_eq!(
        session_of(&window)
            .built_stations()
            .last()
            .expect("one")
            .size,
        2
    );
    assert_eq!(cash - session_of(&window).player().cash, 200_000.0);
    let left = window.chrome.controls().into_iter();
    let left = left.filter(|one| matches!(one.0, Control::Enlarge(..)));
    assert_eq!(left.count(), 0);
}

/// Over the original's art and on a town of a real map: the larger the station, the more
/// houses it says it reaches, and both the choice and the sheet are drawn.
#[test]
fn a_larger_station_reaches_more_houses_of_a_town() {
    let dir = std::env::temp_dir().join(format!("rt3play-sizes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let size = (WIDTH, HEIGHT);
    let Some(mut window) = Installed::open_map(&dir, "Eastern Canada", size, true) else {
        eprintln!("RT3_HOME unset; skipping the sizes over a real town");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    window.read_on(70);
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Focus(0), 200);
    settle(&mut window, 250);
    let town = window.host.objective_towns()[0].at;
    let at = in_view(&window, town, true);
    let mut houses = Vec::new();
    for (nth, size) in StationSize::ALL.into_iter().enumerate() {
        let now = 1_000 * (nth as u64 + 1);
        window.click_control(Control::Size(size), now);
        settle(&mut window, now + 50);
        let (lines, _) = said(&mut window, at, now + 100);
        let line = lines.iter().find_map(|line| line.strip_prefix("Reaches "));
        let many = line.expect("what it reaches").split(' ').next();
        houses.push(
            many.and_then(|many| many.parse::<usize>().ok())
                .expect("a number"),
        );
        dump(&mut window, &format!("town-{}", size.name()));
    }
    assert!(houses[0] < houses[1] && houses[1] < houses[2], "{houses:?}");
    window.click_control(Control::Size(StationSize::Small), 5_000);
    window.click(at, 5_100);
    let id = session_of(&window).built_stations().last().expect("one").id;
    window.click_control(Control::Tool(Tool::Select), 6_000);
    window.click_control(Control::List(List::Stations), 6_100);
    window.click_control(Control::Station(id), 6_200);
    settle(&mut window, 6_300);
    dump(&mut window, "town-enlarge");
    window.click_control(Control::Enlarge(id, StationSize::Medium), 7_000);
    settle(&mut window, 7_100);
    assert_eq!(
        session_of(&window)
            .built_stations()
            .last()
            .expect("one")
            .size,
        1
    );
    window.click_control(Control::Tool(Tool::Station), 8_000);
    window.poll(&pointer(None, false, 0.0, 8_100));
    let place = session_of(&window).built_stations().last().expect("one").at;
    window.host.look_at(place);
    settle(&mut window, 8_200);
    dump(&mut window, "town-enlarged");
    let _ = std::fs::remove_dir_all(&dir);
}
