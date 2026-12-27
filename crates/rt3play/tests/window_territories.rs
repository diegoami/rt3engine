//! Territories in the window (#385), by mouse at 800 × 600: the name under the
//! pointer, the border on the ground and on the radar, the refusal of a build
//! and the rights bought after a question. Over an authored map, and over *Texas
//! Tea* with the installation's art; that test skips itself without `RT3_HOME`.

mod common;
use client_core::Tool;
use common::*;
use engine::money::Deal;
use engine::prices::Prices;
use engine::session::StationSize;
use engine::session::{Session, SessionOrder};
use engine::territory::{Territories, Territory};
use engine::track::distance;
use rt3play::chrome::{Control, List, Rect};
use rt3play::railway::BankPage;

const FAR: i32 = 2;

/// The shared map with a border between its two towns; the eastern country is
/// closed.
fn parted(session: Session) -> Session {
    let one = |id, name: &str| Territory {
        id,
        name: name.to_string(),
        restricted: id == FAR,
        price: 400_000,
        drawn_as: id,
    };
    let cells = (0..39 * 39).map(|cell| if cell % 39 < 16 { 1 } else { 2 });
    let countries = vec![one(1, "Homeland"), one(FAR, "Farland")];
    let map = Territories::new(countries, cells.collect(), 39).expect("whole rows");
    session.with_territories(map).expect("a map start")
}

fn has(window: &Window, control: Control) -> bool {
    window.chrome.rect_of(control).is_some()
}

fn within(window: &Window, rect: Rect) {
    let v = window.chrome.viewport();
    assert!(rect.x >= 0 && rect.right() <= i64::from(WIDTH), "{rect:?}");
    assert!(
        rect.y >= v.y && rect.bottom() <= i64::from(HEIGHT),
        "{rect:?}"
    );
}

fn point(window: &mut Window, at: (f32, f32), t_ms: u64) -> rt3play::chrome::ChromeState {
    window.poll(&pointer(Some(at), false, 0.0, t_ms));
    window.host.chrome_state(true)
}

#[test]
fn the_strip_names_the_country_and_the_border_is_drawn() {
    let mut window = over(parted(session()));
    window.click_control(Control::Start, 50);
    let west = pixel(&mut window, [1_300.0, 1_450.0]);
    let state = point(&mut window, west, 100);
    assert_eq!(state.territory.as_deref(), Some("Homeland"));
    let east = pixel(&mut window, [1_700.0, 1_450.0]);
    let state = point(&mut window, east, 200);
    let named = state.territory.as_deref();
    assert_eq!(named, Some("Farland, where you have no rights"));
    settle(&mut window, 300);
    assert_eq!(window.host.chrome_state(true).territory, None);

    // The same world without territories has no line there, and no other.
    let mut plain = over(session());
    plain.click_control(Control::Start, 50);
    pixel(&mut plain, [1_700.0, 1_450.0]);
    settle(&mut plain, 300);
    for turned in [false, true] {
        let [with, without] = [&mut window, &mut plain].map(|window| {
            if turned {
                window.click_control(Control::View(rt3play::Projection::Planar), 400);
                settle(window, 500);
            }
            window.frame()
        });
        let v = window.chrome.viewport();
        let near = |(x, y): &(i64, i64)| {
            use rt3play::Ground;
            let ground = window.host.ground().expect("ground");
            let at = ground.world(*x as f64, (*y - v.y) as f64);
            at.is_some_and(|at| (at[0] - 16.0 * 92.0).abs() < 12.0)
        };
        let world: Vec<(i64, i64)> = changed(&without, &with)
            .into_iter()
            .filter(|(x, y)| v.contains(*x as f64, *y as f64))
            .filter(|(_, y)| *y < 320)
            .collect();
        assert!(world.len() > 30, "{}", world.len());
        assert!(world.iter().all(near), "only along the border");
        let radar = window.chrome.overview_rect().expect("a radar");
        let marks = count(&with, radar, [214, 200, 156]);
        assert!(marks as i64 > radar.h / 3, "{marks}");
        assert_eq!(count(&without, radar, [214, 200, 156]), 0);
    }
}

#[test]
fn a_build_abroad_is_refused_and_the_rights_are_taken_by_mouse() {
    let mut window = over(parted(session()));
    window.click_control(Control::Start, 50);
    assert!(
        has(&window, Control::Rights),
        "at the foot of the objective"
    );
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::Focus(1), 200);
    let site = pixel(&mut window, [1_840.0, 1_450.0]);
    point(&mut window, site, 300);
    let panel = window.host.tool_panel();
    let reason = panel.notice.expect("refused");
    assert_eq!(reason, "You have no rights in Farland");
    assert!(window.chrome.pointer_note_rect().is_some());
    window.click(site, 400);
    assert_eq!(window.host.orders().len(), 0, "nothing is built");

    // The offer stays when the pointer leaves for its button.
    let offer = window.chrome.wanted_rect().expect("the offer");
    within(&window, offer);
    window.click_control(Control::AskRights(FAR), 500);
    settle(&mut window, 600);
    within(&window, window.chrome.rights_rect().expect("the question"));
    within(&window, rect_of(&window.chrome, Control::BuyRights));
    window.click_control(Control::LeaveRights, 700);
    assert!(window.chrome.rights_rect().is_none());
    assert_eq!(window.host.orders().len(), 0, "asked, and not bought");

    window.click_control(Control::AskRights(FAR), 800);
    window.click_control(Control::BuyRights, 900);
    settle(&mut window, 1_000);
    let orders = window.host.orders();
    assert_eq!(orders[0].order, SessionOrder::BuyAccess { territory: FAR });
    assert_eq!(window.chrome.banner(), Some("You may build in Farland"));
    assert!(window.chrome.wanted_rect().is_none() && window.chrome.rights_rect().is_none());
    assert_eq!(window.host.notice(), None, "the refusal is forgotten");
    window.click(site, 1_100);
    assert_eq!(window.host.session().built_stations().len(), 1);
    window.click_control(Control::Tool(Tool::Select), 1_200);
    settle(&mut window, 1_300);
    assert!(!has(&window, Control::Rights), "nothing is left to buy");
}

/// The list of all that is for sale, from the objective's pane, and a sum the
/// company does not have.
#[test]
fn rights_too_dear_can_be_read_about_and_not_bought() {
    let priced = parted(session()).with_prices(Prices::new(0.0, Vec::new()));
    let mut window = over(priced.expect("a map start"));
    window.click_control(Control::Start, 50);
    window.click_control(Control::Rights, 100);
    settle(&mut window, 200);
    within(&window, window.chrome.rights_rect().expect("the list"));
    within(&window, rect_of(&window.chrome, Control::AskRights(FAR)));
    let digest = window.host.session().state_digest();
    window.click_control(Control::AskRights(FAR), 300);
    settle(&mut window, 400);
    assert!(!has(&window, Control::BuyRights), "it cannot be paid");
    window.click_control(Control::LeaveRights, 500);
    assert_eq!(window.host.session().state_digest(), digest);
    // Route says so too, and offers them.
    window.click_control(Control::Rights, 600);
    window.click_control(Control::Rights, 700);
    assert!(
        window.chrome.rights_rect().is_none(),
        "a second click closes it"
    );
    // A list of stations is about something else.
    window.click_control(Control::List(List::Stations), 800);
    assert!(!has(&window, Control::Rights));
}

/// Twelve are more than any offered map sells: every row stands in the sheet, apart from
/// the others and from the way out.
#[test]
fn a_long_list_of_rights_fits_the_smallest_window() {
    for count in [1, 8, 12] {
        let one = |id: i32| Territory {
            id,
            name: format!("The Great Republic No. {id}"),
            restricted: id > 1,
            price: 10_000_000,
            drawn_as: id,
        };
        let cells = (0..39 * 39).map(|cell| (cell % (count + 1) + 1) as u8);
        let countries = (1..=count as i32 + 1).map(one).collect();
        let map = Territories::new(countries, cells.collect(), 39).expect("whole rows");
        let session = session().with_territories(map).expect("a map start");
        let mut window = over(session.with_prices(Prices::new(0.0, Vec::new())).unwrap());
        window.click_control(Control::Start, 50);
        window.click_control(Control::Rights, 100);
        settle(&mut window, 200);
        shot(&mut window, &format!("rights-{count}"));
        let sheet = window.chrome.rights_rect().expect("the list");
        within(&window, sheet);
        let own =
            |control: &Control| matches!(control, Control::AskRights(_) | Control::LeaveRights);
        let rows = window.chrome.controls().into_iter();
        let rows: Vec<Rect> = rows.filter(|(one, _)| own(one)).map(|(_, r)| r).collect();
        assert_eq!(rows.len(), count + 1);
        for (index, a) in rows.iter().enumerate() {
            assert!(
                a.y > sheet.y && a.bottom() < sheet.bottom() && a.h >= 14,
                "{a:?}"
            );
            let apart = |b: &Rect| {
                a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y
            };
            assert!(rows[index + 1..].iter().all(apart), "{rows:?}");
        }
    }
}

#[test]
fn a_map_without_territories_shows_none_of_it() {
    let mut window = Window::opened();
    window.click_control(Control::Start, 50);
    assert!(!has(&window, Control::Rights));
    let at = pixel(&mut window, [1_300.0, 1_450.0]);
    assert_eq!(point(&mut window, at, 100).territory, None);
}

/// Writes a private picture when `RT3_TERRITORY_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_TERRITORY_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// The pixel nearest a town, with the view over it, where the ground will do.
fn nearest(
    window: &mut Window,
    town: [f64; 2],
    will_do: impl Fn(&Session, [f64; 2]) -> bool,
) -> (f32, f32) {
    use rt3play::Ground;
    window.host.look_at(town);
    let v = window.chrome.viewport();
    let ground = window.host.ground().expect("ground");
    let session = window.host.session();
    (20..v.h - 80)
        .step_by(4)
        .flat_map(|y| (200..v.w - 200).step_by(4).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let at = ground.world(x as f64, y as f64)?;
            let pixel = ((x + v.x) as f32, (y + v.y) as f32);
            Some((distance(at, town), at, pixel))
        })
        .filter(|(_, at, _)| will_do(session, *at))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a site in view")
        .2
}

/// *Texas Tea* with the mouse: Monterrey is refused, the rights in Mexico are
/// bought for $1,000,000, and the goal counts its coffee.
#[test]
fn texas_tea_sells_the_rights_in_mexico() {
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping Texas Tea");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-territories-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let _ = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
        checkpoint: dir.join("session.json"),
        log: dir.join("orders.jsonl"),
        path: Some(home),
        json: false,
        action: rt3ctl::session_cmd::Action::InitMap {
            map: "Texas Tea".to_string(),
            months: 600,
            seed: 7,
            costs: true,
            computer_players: 0,
        },
    });
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
    let town = |window: &Window, name: &str| {
        let places = window.host.session().places();
        places.iter().find(|p| p.name == name).expect("a town").at
    };
    let monterrey = town(&window, "Monterrey");
    settle(&mut window, 100);
    shot(&mut window, "start");
    let goal = window.host.goal().expect("a goal");
    assert_eq!(goal.steps[2].0, "0 of 30 loads of coffee from Mexico");

    // The border by McAllen.
    window.host.look_at(town(&window, "McAllen"));
    let (x, y) = window.chrome.viewport().centre();
    let state = point(&mut window, (x as f32, y as f32), 200);
    assert_eq!(state.territory.as_deref(), Some("United States"));
    shot(&mut window, "border");
    window.click_control(Control::Camera(rt3play::chrome::Camera::ZoomOut), 210);
    settle(&mut window, 220);
    shot(&mut window, "border-far");
    window.click_control(Control::View(rt3play::Projection::Planar), 230);
    settle(&mut window, 240);
    shot(&mut window, "border-plan");
    window.click_control(Control::View(rt3play::Projection::ThreeD), 250);
    window.click_control(Control::Camera(rt3play::chrome::Camera::ZoomIn), 260);

    // The rights take nearly all that the company starts with (#403): the line needs a
    // bond and new shares beside it.
    let company = Control::Bank(BankPage::Company);
    for (page, deal) in [
        (BankPage::Bonds, Deal::IssueBond),
        (BankPage::Shares, Deal::IssueShares),
        (BankPage::Shares, Deal::IssueShares),
    ] {
        window.click_control(company, 262);
        window.click_control(Control::TurnTo(page), 263);
        window.click_control(Control::AskDeal(deal), 264);
        window.click_control(Control::MakeDeal, 265);
    }
    window.click_control(Control::CloseBank, 266);

    // Monterrey lies behind a ridge: look down on it.
    for t in [270, 280] {
        window.click_control(Control::Camera(rt3play::chrome::Camera::Raise), t);
    }
    window.click_control(Control::Tool(Tool::Station), 300);
    let site = nearest(&mut window, monterrey, |_, _| true);
    point(&mut window, site, 400);
    let said = window.host.tool_panel();
    assert_eq!(said.notice.as_deref(), Some("You have no rights in Mexico"));
    let remedy = said.next.expect("a remedy");
    assert_eq!(remedy, "They cost $1,000K: click Rights.");
    window.click(site, 500);
    assert_eq!(window.host.orders().len(), 3, "the deals alone");
    shot(&mut window, "refused");
    window.click_control(Control::AskRights(2), 600);
    settle(&mut window, 700);
    shot(&mut window, "question");
    let before = window.host.session().player().cash;
    window.click_control(Control::BuyRights, 800);
    settle(&mut window, 900);
    let session = window.host.session();
    assert_eq!(session.player().cash, before - 1_000_000.0);
    assert_eq!(session.has_access(2), Some(true));
    let legal = |session: &Session, at| session.check_trackside_station(at, 0.0).is_ok();
    // Small stations, or too little is left for the line.
    window.click_control(Control::Size(StationSize::Small), 950);
    let site = nearest(&mut window, monterrey, legal);
    window.click(site, 1_000);
    let built = &window.host.session().built_stations()[0];
    assert_eq!(built.serves, ["Monterrey"]);

    // A line to Laredo, by the buttons, and its train.
    let laredo = town(&window, "Laredo");
    let site = nearest(&mut window, laredo, legal);
    window.click(site, 2_000);
    window.click_control(Control::Tool(Tool::Track), 3_000);
    window.click_control(Control::Route, 3_100);
    assert_eq!(
        window.host.session().network().commits(),
        3,
        "{:?}",
        window.host.notice()
    );
    window.click_control(Control::Tool(Tool::Train), 3_200);
    window.click_control(Control::Buy, 3_300);
    let ids: Vec<usize> = window
        .host
        .railway()
        .stations
        .iter()
        .map(|s| s.id)
        .collect();
    window.click_control(Control::AddStop(ids[0]), 3_400);
    window.click_control(Control::AddStop(ids[1]), 3_500);
    window.click_control(Control::Dispatch, 3_600);
    assert!(serve_the_trains(&mut window, 3_610) > 0);
    // The clock stops where there is news: the rights are written off, so a share falls
    // to a few dollars and the broker calls. Two years bring coffee; in the third the map's
    // own raid takes the track in Mexico, and a company that does not lay it again is wound up
    // before eight are over.
    let end = window.host.session().tick() + 360 * 2;
    while window.host.session().tick() < end {
        let left = end - window.host.session().tick();
        window.host.advance(left);
        settle(&mut window, 3_650);
        window.read_on(3_660);
    }
    window.click_control(Control::Tool(Tool::Select), 3_700);
    window.click_control(Control::Camera(rt3play::chrome::Camera::ZoomOut), 3_800);
    window.click_control(Control::Camera(rt3play::chrome::Camera::ZoomOut), 3_900);
    window.host.look_at([
        (monterrey[0] + laredo[0]) / 2.0,
        (monterrey[1] + laredo[1]) / 2.0,
    ]);
    settle(&mut window, 4_000);
    let goal = window.host.goal().expect("a goal");
    let hauled = window.host.session().hauled_by(
        2,
        engine::territory::Way::From,
        Some(b"Coffee"),
        rt3_kit::events::kind::Period::LifeToDate,
    );
    let hauled = hauled.expect("counted") as i64;
    assert!(
        hauled > 0,
        "{:?}",
        window.host.session().trip_receipts().last()
    );
    let step = format!("{hauled} of 30 loads of coffee from Mexico");
    assert_eq!(goal.steps[2].0, step);
    shot(&mut window, "goal");
    window.host.save().expect("kept");
    let digest = window.host.session().state_digest();
    drop(window);
    let window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
    assert_eq!(window.host.session().state_digest(), digest);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
