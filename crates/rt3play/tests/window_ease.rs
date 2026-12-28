//! What stood in a new player's way (#416), by mouse at 800 × 600.

mod common;
use client_core::view::ZoomLevel;
use client_core::Tool;
use common::*;
use engine::money::Deal;
use rt3play::chrome::{Camera, Control, List};
use rt3play::railway::BankPage;

/// Writes a private picture when `RT3_EASE_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_EASE_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// The plate of a train, the amber of a station's, and a train on the radar.
const BRASS: [u8; 3] = [250, 226, 140];
const AMBER: [u8; 3] = [255, 206, 84];
const ON_RADAR: [u8; 3] = [120, 240, 232];

/// The pixels of a colour in the world's view, those that no control covers.
fn seen(window: &mut Window, colour: [u8; 3]) -> Vec<(f32, f32)> {
    let frame = window.frame();
    let v = window.chrome.viewport();
    let pixels = (v.y..v.bottom()).flat_map(|y| (v.x..v.right()).map(move |x| (x, y)));
    pixels
        .filter(|(x, y)| frame.pixel(*x as u32, *y as u32) == colour)
        .map(|(x, y)| (x as f32, y as f32))
        .collect()
}

/// How far the nearest of some pixels is from a point.
fn nearest(pixels: &[(f32, f32)], at: (f32, f32)) -> f32 {
    let far = |one: &(f32, f32)| (one.0 - at.0).hypot(one.1 - at.1);
    pixels.iter().map(far).fold(f32::INFINITY, f32::min)
}

/// A train between two towns, by the visible controls.
fn dispatched() -> Window {
    let mut window = Window::opened();
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    let stations = window.host.railway().stations;
    for (index, one) in stations.iter().enumerate() {
        window.click_control(Control::AddStop(one.id), 1_200 + 100 * index as u64);
    }
    window.click_control(Control::Dispatch, 1_500);
    if window.chrome.result_open() {
        window.click_control(Control::Continue, 1_600);
    }
    window.click_control(Control::List(List::Trains), 1_700);
    settle(&mut window, 1_800);
    window
}

/// A train has its name beside it at every zoom, and a mark on the radar; Follow comes as
/// near as the view goes. None of it is in the session.
#[test]
fn a_train_is_named_at_every_zoom_and_follow_comes_close() {
    let mut window = dispatched();
    window.host.advance(12);
    let digest = window.host.session().state_digest();
    let orders = window.host.orders().len();
    let at = window.host.train_at().expect("on its way");
    window.host.look_at([3_000.0, 600.0]);
    window.click_control(Control::Follow, 2_000);
    settle(&mut window, 2_100);
    assert_eq!(window.host.view().zoom_level(), ZoomLevel::Street);
    assert!(from_middle(&window, at) < 2.0);
    loop {
        let plate = seen(&mut window, BRASS);
        let head = pixel_in(&window, at);
        let zoom = window.host.view().zoom_level();
        assert!(plate.len() > 60, "{zoom:?}: {}", plate.len());
        assert!(nearest(&plate, head) < 4.0, "{zoom:?}: a line leads to it");
        if zoom == ZoomLevel::Overview {
            break;
        }
        window.click_control(Control::Camera(Camera::ZoomOut), 2_200);
        settle(&mut window, 2_300);
    }
    let radar = window.chrome.overview_rect().expect("a radar");
    assert_eq!(count(&window.frame(), radar, ON_RADAR), 9);
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.orders().len(), orders);
    // The player who is near already is not taken nearer.
    window.click_control(Control::Follow, 2_400);
    window.click_control(Control::Follow, 2_500);
    window.click_control(Control::Camera(Camera::ZoomOut), 2_600);
    window.click_control(Control::FocusTrain, 2_700);
    assert_eq!(window.host.view().zoom_level(), ZoomLevel::Detail);
}

/// A station has its own name under it, beside the town's.
#[test]
fn a_station_has_its_name_on_the_map() {
    let mut window = Window::opened();
    let towns = window.host.objective_towns();
    window.click_control(Control::Start, 10);
    window.click_control(Control::Focus(0), 20);
    settle(&mut window, 30);
    assert_eq!(seen(&mut window, AMBER), []);
    let at = site(&mut window, [towns[0].at[0] + 60.0, towns[0].at[1]]);
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click(at, 200);
    window.click_control(Control::Tool(Tool::Select), 300);
    settle(&mut window, 400);
    let station = window.host.session().built_stations()[0].at;
    let plate = seen(&mut window, AMBER);
    let foot = pixel_in(&window, station);
    assert!(plate.len() > 150, "{}", plate.len());
    assert!(nearest(&plate, foot) < 2.0, "a line leads to it");
    assert!(plate.iter().any(|(_, y)| *y > foot.1 + 20.0), "it is under");
}

/// The reason why a place is refused is whole in the station's pane, over the cost.
#[test]
fn a_refusal_is_whole_in_the_stations_pane() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 10);
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Flexible(false), 150);
    for at in [HOUSE, WATER] {
        let at = pixel(&mut window, at);
        window.poll(&pointer(Some(at), false, 0.0, 200));
        let notice = window.host.tool_panel().notice.expect("refused");
        let lines = window.chrome.panel_lines().expect("a pane").join(" ");
        assert!(
            lines.starts_with(&format!("Cannot build: {notice}")),
            "{lines}"
        );
    }
}

/// The pixel nearest a town, in the view as it is, where a station would be accepted, or
/// refused.
fn site_in(window: &Window, near: [f64; 2], legal: bool) -> (f32, f32) {
    site_where(window, near, |session, at| {
        session.check_trackside_station(at, 0.0).is_ok() == legal
    })
}

fn site_where(
    window: &Window,
    near: [f64; 2],
    fits: impl Fn(&engine::session::Session, [f64; 2]) -> bool,
) -> (f32, f32) {
    use rt3play::Ground;
    let v = window.chrome.viewport();
    let ground = window.host.ground().expect("ground");
    (20..v.h - 80)
        .step_by(6)
        .flat_map(|y| (200..v.w - 200).step_by(6).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let at = ground.world(x as f64, y as f64)?;
            let session = window.host.session();
            let away = engine::track::distance(at, near);
            fits(session, at).then_some((away, ((x + v.x) as f32, (y + v.y) as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a site in view")
        .1
}

#[test]
fn eastern_canada_is_clear_to_a_new_player() {
    let dir = std::env::temp_dir().join(format!("rt3play-ease-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let map = rt3play::launch::OFFERS[1].map;
    // With one train, and a second once money lies idle, the second line can be paid for with 4
    // seeds of 7 to 13, of which 10 is one.
    let Some(mut window) = Installed::open_map_of(&dir, map, (WIDTH, HEIGHT), (true, 10)) else {
        eprintln!("RT3_HOME unset; skipping Eastern Canada");
        return;
    };
    let mut t = 1_000;
    let mut click = |window: &mut Window, control: Control| {
        t += 3_000;
        window.click_control(control, t);
        settle(window, t + 2_500);
    };
    click(&mut window, Control::Start);
    // The railway that is taken over is told first (#420).
    window.read_on(5_000);
    shot(&mut window, "01-start");
    // No picture of the strip has words on it. Each says what it is beside the pointer.
    let lettered = |window: &mut Window, control: Control| {
        let rect = rect_of(&window.chrome, control);
        count(&window.frame(), rect, NOTE)
    };
    let mut rests = 6_000;
    let hammers = [Tool::Track, Tool::Station, Tool::Train].map(Control::Tool);
    let books = [BankPage::Company, BankPage::Exchange].map(Control::Bank);
    let lists = [List::Cargoes, List::Companies, List::Stations, List::Trains];
    let lists = lists.map(Control::List);
    let nine = hammers.into_iter().chain(books).chain(lists);
    for control in nine {
        // Off the button before, whose tip hangs over the row above it.
        window.poll(&pointer(None, false, 0.0, rests - 50));
        assert_eq!(lettered(&mut window, control), 0, "{control:?}");
        let (x, y) = rect_of(&window.chrome, control).centre();
        let at = Some((x as f32, y as f32));
        let tip = |window: &mut Window| {
            let state = window.host.chrome_state(true);
            let title = window.chrome.help_title(&state);
            (window.chrome.tip_rect(&state), title)
        };
        window.poll(&pointer(at, false, 0.0, rests));
        assert_eq!(tip(&mut window).0, None, "not at once");
        window.poll(&pointer(at, false, 0.0, rests + 400));
        let (shown, title) = tip(&mut window);
        let shown = shown.expect("it is told");
        assert!(!title.is_empty() && shown.h > 0, "{control:?}");
        assert!(shown.x >= 0 && shown.right() <= i64::from(WIDTH));
        assert!(count(&window.frame(), shown, NOTE) > 8, "{control:?}");
        rests += 500;
    }
    click(&mut window, Control::Bank(BankPage::Company));
    click(&mut window, Control::TurnTo(BankPage::Bonds));
    click(&mut window, Control::AskDeal(Deal::IssueBond));
    shot(&mut window, "02-loan");
    let lines = window.host.railway().deal.expect("a question").lines;
    assert!(
        lines[2].starts_with("Your credit goes from 6 to 3 of 10."),
        "{lines:?}"
    );
    click(&mut window, Control::MakeDeal);
    click(&mut window, Control::CloseBank);
    click(&mut window, Control::Tool(Tool::Station));
    let towns = window.host.objective_towns();
    click(&mut window, Control::Focus(0));
    let refused = site_in(&window, towns[0].at, false);
    window.poll(&pointer(Some(refused), false, 0.0, 40_000));
    shot(&mut window, "03-refused");
    assert_eq!(lettered(&mut window, Control::OtherBuildings), 0);
    for (index, town) in towns.iter().enumerate() {
        click(&mut window, Control::Focus(index));
        let at = site_in(&window, town.at, true);
        window.click(at, 50_000 + index as u64 * 3_000);
    }
    click(&mut window, Control::Focus(1));
    click(&mut window, Control::Tool(Tool::Track));
    click(&mut window, Control::Route);
    window.read_on(90_000);
    click(&mut window, Control::Tool(Tool::Select));
    shot(&mut window, "04-station");
    click(&mut window, Control::Tool(Tool::Train));
    click(&mut window, Control::Buy);
    // The route goes to the station that stood at Montreal, and those on it are offered.
    let stations = window.host.railway().stations;
    let joined: Vec<_> = stations.into_iter().filter(|one| one.joined).collect();
    assert_eq!(joined.len(), 2);
    for one in &joined {
        click(&mut window, Control::AddStop(one.id));
    }
    click(&mut window, Control::Cargo);
    shot(&mut window, "05-cargo");
    let cargo = window.host.railway().choice.expect("a choice").cargo;
    let waits = |name: &str| {
        let index = cargo.iter().position(|one| one == name).expect("a cargo");
        window.chrome.is_waiting(Control::TakeNamed(index))
    };
    assert_eq!(waits("Passengers"), Some(true));
    assert_eq!(waits("Troops"), Some(false));
    click(&mut window, Control::LeaveCargo);
    click(&mut window, Control::Dispatch);
    shot(&mut window, "06-dispatched");
    // The guide asks for a tower and then a shed on the line.
    assert!(window
        .host
        .guide()
        .next
        .starts_with("Next: a service tower"));
    click(&mut window, Control::Tool(Tool::Station));
    click(&mut window, Control::Serve(engine::services::Serves::Tower));
    shot(&mut window, "06b-where-a-tower-belongs");
    // The line is long for one tower.
    assert_eq!(serve_the_trains(&mut window, 120_000), 3);
    click(&mut window, Control::Focus(0));
    shot(&mut window, "07-montreal");
    window.host.advance(60);
    // The board stops the dividend that the map's company paid.
    settle(&mut window, 149_000);
    window.read_on(150_000);
    click(&mut window, Control::FocusTrain);
    shot(&mut window, "08-find");
    click(&mut window, Control::Follow);
    shot(&mut window, "09-follow");
    for (nth, name) in ["10-out", "11-out", "12-out", "13-out"].iter().enumerate() {
        let _ = nth;
        click(&mut window, Control::Camera(Camera::ZoomOut));
        shot(&mut window, name);
    }
    click(&mut window, Control::List(List::Stations));
    shot(&mut window, "14-stations");
    click(&mut window, Control::Ledger);
    shot(&mut window, "15-ledger");
    click(&mut window, Control::LeaveCargo);
    click(&mut window, Control::Tool(Tool::Select));
    click(&mut window, Control::Focus(0));
    shot(&mut window, "17-coins");
    click(&mut window, Control::List(List::Industry));
    shot(&mut window, "18-for-sale");
    let first = window.host.railway().for_sale[0].works;
    click(&mut window, Control::Works(first));
    shot(&mut window, "19-one-for-sale");
    click(&mut window, Control::LeaveDeal);
    shot(&mut window, "20-back");
    while window.host.session().asked().is_none() {
        let month = window.host.session().month();
        assert!(month < 10 * 12, "nothing was asked in ten years");
        window.host.advance(30);
        settle(&mut window, 200_000);
        if window.host.session().asked().is_none() {
            window.read_on(200_100);
        }
    }
    // A paper of the same day lies over it.
    while window.chrome.rect_of(Control::Answer(1)).is_none() {
        window.click_control(Control::CloseNews, 200_150);
    }
    shot(&mut window, "16-question");
    window.click_control(Control::Answer(1), 200_200);

    // What the guide says a line costs is what it then costs, to a tenth: it is a rough sum,
    // for the player chooses the site. So it says build with a tenth more in hand, or the station
    // may leave too little for its line. With one line in towns as wide as the original's (#616)
    // and three towers paid for (#613) that takes more than twenty years.
    let sum = |window: &Window| -> Option<f64> {
        let next = window.host.guide().next;
        let sum = next.strip_prefix("Next: build toward Quebec. Station and line cost about $");
        let sum = sum?.strip_suffix("K.")?.replace(',', "");
        Some(1_000.0 * sum.parse::<f64>().expect("a sum"))
    };
    let begun = window.host.session().month();
    let said = loop {
        let session = window.host.session();
        let (months, cash) = (session.month() - begun, session.player().cash);
        if let Some(said) = sum(&window) {
            assert!(
                cash >= 1.09 * said,
                "a tenth to spare: ${cash:.0} for ${said:.0}"
            );
            break said;
        }
        let next = window.host.guide().next;
        assert!(months < 25 * 12, "after 25 years it has ${cash:.0}: {next}");
        // Its train is gone one day, and the guide says to buy another. And with money lying
        // idle a second one runs beside it: at the loan's 11 % (`money` 4) one alone did not
        // bring in the second line in the scenario's 25 years, with any seed of 7 to 13.
        let gone = next.starts_with("Next: buy a train") && cash > 150_000.0;
        let idle = window.host.session().trains().len() == 1 && cash > 500_000.0;
        if gone || idle {
            click(&mut window, Control::Tool(Tool::Train));
            click(&mut window, Control::Buy);
            for one in &joined {
                click(&mut window, Control::AddStop(one.id));
            }
            click(&mut window, Control::Dispatch);
        }
        window.host.advance(30);
        settle(&mut window, 210_000);
        window.read_on(210_100);
    };
    let before = window.host.session().player().cash;
    click(&mut window, Control::Tool(Tool::Station));
    click(&mut window, Control::Focus(1));
    let town = window.host.objective_towns()[1].at;
    // The nearest place is shut in between houses, which a player sees.
    let at = site_where(&window, town, |session, at| {
        session.check_trackside_station(at, 0.0).is_ok() && has_a_way_out(session, at)
    });
    window.click(at, 220_000);
    click(&mut window, Control::Tool(Tool::Track));
    click(&mut window, Control::Route);
    let paid = before - window.host.session().player().cash;
    assert!(paid > 0.8 * said && paid <= 1.1 * said, "{paid} for {said}");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Words that the window shows over the world stand on a dark strip, and the names and signs
/// of the world give way under it, to come back when it goes.
#[test]
fn names_give_way_under_a_caption() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 10);
    window.click_control(Control::Focus(0), 20);
    settle(&mut window, 30);
    let bare = window.host.frame().expect("the world");
    let words = "A caption of some length. ".repeat(6);
    window.chrome.announce_news(&words, 200);
    settle(&mut window, 300);
    let v = window.chrome.viewport();
    let strip = window.chrome.banner_rect().expect("a caption");
    assert!(strip.x >= v.x && strip.right() <= v.right(), "{strip:?}");
    let own = [strip.x - v.x, strip.y - v.y, strip.w, strip.h];
    assert_eq!(window.chrome.captions(), [own]);
    // The town in the middle of the view has its name until words stand there.
    let middle = [v.w / 4, v.h / 4, v.w / 2, v.h / 2];
    window.host.set_captions(vec![middle]);
    let without = window.host.frame().expect("the world");
    let pixels = bare.rgba.chunks(4).zip(without.rgba.chunks(4));
    let gone = pixels.filter(|(before, after)| before != after).count();
    assert!(gone > 40, "{gone}");
    window.host.set_captions(Vec::new());
    assert_eq!(bare.rgba, window.host.frame().expect("the world").rgba);
}

/// The pointer that rests at the window's edge moves the view that way: not at once, not where a
/// button lies, not behind another window, and not where the option says so.
#[test]
fn the_view_moves_with_the_pointer_at_the_edge() {
    use rt3play::chrome::MenuDo;
    use rt3play::edge::Edge;
    let mut window = over(session());
    window.click_control(Control::Start, 50);
    settle(&mut window, 100);
    let (width, _) = window.chrome.size();
    let right = (width as f32 - 1.0, 200.0);
    let mut now = 1_000;
    // Half a second of polls with the pointer there: how far the view's middle went.
    let mut rest = |window: &mut Window, at: (f32, f32), active: bool| {
        let mut edge = Edge::default();
        let before = window.host.view().centre();
        for _ in 0..11 {
            now += 50;
            let poll = pointer(Some(at), false, 0.0, now);
            let (chrome, host) = (&window.chrome, &mut window.host);
            edge.look(chrome, host, (&poll.pointer, now), active);
            window.poll(&poll);
        }
        let after = window.host.view().centre();
        [after[0] - before[0], after[1] - before[1]]
    };
    let gone = rest(&mut window, right, true);
    assert!(gone[0].hypot(gone[1]) > 100.0, "{gone:?}");
    let back = rest(&mut window, (0.0, 200.0), true);
    for (one, other) in gone.iter().zip(back) {
        assert!((one + other).abs() < 1.0, "{gone:?} {back:?}");
    }
    let still = |gone: [f64; 2]| assert_eq!(gone, [0.0; 2]);
    still(rest(&mut window, right, false));
    still(rest(&mut window, (width as f32 - 10.0, 200.0), true));
    // A button at the top edge, where there is one.
    let menu = Control::Menu(MenuDo::Show(rt3play::chrome::MenuPage::Main));
    if let Some(rect) = window.chrome.rect_of(menu).filter(|rect| rect.y < 16) {
        still(rest(&mut window, (rect.x as f32 + 5.0, 0.0), true));
    }
    let mut options = window.chrome.options();
    options.edge = false;
    window.chrome.set_options(options);
    still(rest(&mut window, right, true));
}
