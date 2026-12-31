//! Passengers and mail in the window (#399), by mouse at 800 × 600: who waits at a
//! station for where, what a train takes on, what it brought, and the ledger by year.
//! Over an authored map, and over *Ireland* with the installation's art; that test
//! skips itself without `RT3_HOME`.

mod common;
use std::collections::BTreeMap;

use client_core::Tool;
use common::*;
use engine::carriage::{CarChoice, CargoChoice, Opening};
use engine::freight::{Draw, Freight, Placed};
use engine::industry::{IndustryRules, IndustryType};
use engine::session::{Session, SessionOrder, COMMUNITY_VERSION};
use engine::track::distance;
use rt3play::chrome::{Closed, Control, List, Rect};
use rt3play::log::Topic;
use rt3play::railway::LedgerPage;
use rt3play::{Ground, HostKey, PointerState, Poll};

/// The shared map's pit and market with a street of houses in each town, whose people
/// and letters go to the other, and so many further cargoes to name.
fn towns(more: usize) -> Opening {
    towns_by(more, false)
}

/// And with a hotel among the types of buildings, that nobody has put up.
fn towns_by(more: usize, hotel: bool) -> Opening {
    let mut opening = ore();
    let mut map = opening.freight.map().clone();
    let template = map.cargo[0].clone();
    let mut cargo = |name: &str, express: bool| {
        let mut one = template.clone();
        (one.name, one.express) = (name.to_string(), express);
        map.cargo.push(one);
    };
    cargo("Mail", true);
    cargo("Passengers", true);
    for nth in 0..more {
        cargo(&format!("Ware {nth}"), false);
    }
    let mut house = map.kinds[1].clone();
    (house.name, house.recipes) = ("House".to_string(), Vec::new());
    map.kinds.push(house.clone());
    if hotel {
        (house.name, house.cost) = ("Hotel".to_string(), 100_000.0);
        map.kinds.push(house);
    }
    // More than a walk apart, each in its station's cell.
    for (town, x, z) in [(1, 8.0, 12.5), (2, 23.0, 15.5)] {
        map.buildings.push(Placed {
            kind: 3,
            x,
            z,
            size: 1,
            town,
        });
    }
    let mut freight = Freight::new(map, 5, 1).expect("freight");
    let street = Draw {
        wants: [1.0; 3],
        sends: [60.0, 40.0, 0.0],
        post: false,
        inn: None,
    };
    let mut draws = vec![Draw::default(); 3];
    draws.push(street);
    if hotel {
        draws.push(Draw {
            inn: Some(1),
            ..Draw::default()
        });
    }
    freight.let_travel(draws, 5);
    freight.warm_up();
    opening.freight = freight;
    opening.names = BTreeMap::from([(1, "Westville".to_string()), (2, "Eastburg".to_string())]);
    opening
}

fn game(more: usize) -> Window {
    let session = session().with_freight(towns(more));
    over(session.and_then(Session::with_trains).expect("a game"))
}

/// A train between the two towns, by the visible controls, and its pane.
fn dispatched(window: &mut Window) -> [usize; 2] {
    two_stations_and_route(window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    let stations = window.host.railway().stations;
    let ends = [stations[0].id, stations[1].id];
    for (index, id) in ends.into_iter().enumerate() {
        window.click_control(Control::AddStop(id), 1_200 + 100 * index as u64);
    }
    window.click_control(Control::Dispatch, 1_600);
    settle(window, 1_700);
    if window.chrome.result_open() {
        window.click_control(Control::Continue, 1_750);
    }
    ends
}

fn whole(rect: Rect) {
    assert!(rect.x >= 0 && rect.right() <= i64::from(WIDTH), "{rect:?}");
    assert!(
        rect.y >= 0 && rect.bottom() <= i64::from(HEIGHT),
        "{rect:?}"
    );
}

fn has(window: &Window, control: Control) -> bool {
    window.chrome.rect_of(control).is_some()
}

fn told(window: &Window) -> (CargoChoice, Vec<(usize, CargoChoice)>) {
    let trains = window.host.session().trains();
    let choices = trains[0].choices.expect("several trains").clone();
    (choices.all, choices.at.into_iter().collect())
}

/// The place of a cargo on the sheet, by its name.
fn named(window: &Window, name: &str) -> Control {
    let view = window.host.railway().choice.expect("a train");
    let index = view.cargo.iter().position(|one| one == name);
    Control::TakeNamed(index.expect("on the map"))
}

#[test]
fn a_station_lists_who_waits_for_where_and_what_they_pay() {
    let mut window = game(0);
    two_stations(&mut window);
    let west = window.host.railway().stations[0].id;
    window.click_control(Control::List(List::Stations), 1_000);
    window.click_control(Control::Station(west), 1_100);
    settle(&mut window, 1_200);
    let sheet = window.chrome.cargo_sheet().expect("a table").clone();
    assert!(sheet.rows.iter().all(|row| row[0] != "Passengers"));
    assert!(
        sheet
            .foot
            .contains("go where no line of yours leads, most to Eastburg"),
        "{}",
        sheet.foot
    );
    window.click_control(Control::Tool(Tool::Track), 1_300);
    window.click_control(Control::Route, 1_400);
    window.click_control(Control::List(List::Stations), 1_500);
    window.click_control(Control::Station(west), 1_600);
    settle(&mut window, 1_700);
    let sheet = window.chrome.cargo_sheet().expect("a table").clone();
    let waiting = window.host.session().travellers(west);
    for kind in ["Passengers", "Mail"] {
        let row = sheet.rows.iter().find(|row| row[0] == kind).expect(kind);
        let there = waiting.iter().find(|one| one.cargo == kind).expect(kind);
        assert_eq!(row[1], format!("{:.1}", there.loads));
        assert_eq!(row[2], format!("${}K", (there.fare / 1_000.0).round()));
        assert_eq!(row[3], "to Eastburg");
    }
    assert!(!sheet.foot.contains("no line of yours"), "{}", sheet.foot);
}

/// A hotel is on top of the list of the other buildings, says which stations it serves before
/// it is paid, and what it earned on its sheet.
#[test]
fn a_hotel_is_built_by_a_station_by_mouse_and_lives_by_its_passengers() {
    let hotel = IndustryType {
        name: "Hotel".to_string(),
        label: "Hotel".to_string(),
        cost: 100_000,
        base: 100_000,
        upgrade: None,
        first_year: 1830,
        offered: true,
        can_build: true,
        can_buy: true,
        model: "Hotel".to_string(),
        half: [40.0, 40.0],
    };
    let rules = IndustryRules {
        types: vec![IndustryType {
            name: "Forge".to_string(),
            label: "Forge".to_string(),
            ..hotel.clone()
        }],
        houses: vec![hotel],
        ..IndustryRules::default()
    };
    let session = session().with_freight(towns_by(0, true));
    let session = session.and_then(|one| one.with_industry(rules));
    let session = session.and_then(Session::with_trains).expect("a game");
    let mut window = over(session.clone());
    window.click_control(Control::Start, 50);
    // Before there is a station it is no use anywhere.
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::OtherBuildings, 200);
    window.click_control(Control::PickIndustry(0), 300);
    let v = window.chrome.viewport();
    let middle = ((v.x + v.w / 2) as f32, (v.y + v.h / 3) as f32);
    window.poll(&pointer(Some(middle), false, 0.0, 400));
    let said = window.host.tool_panel().lines;
    assert_eq!(said[2], "No station stands near enough: it is no use here.");

    let mut window = over(session);
    dispatched(&mut window);
    window.click_control(Control::Tool(Tool::Station), 2_000);
    window.click_control(Control::OtherBuildings, 2_100);
    settle(&mut window, 2_150);
    let rows = window.host.railway().industries;
    let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(labels, ["Hotel", "Forge"]);
    let does = "Lives by passengers, most where they change trains";
    assert_eq!(rows[0].trade, does);
    window.click_control(Control::PickIndustry(0), 2_200);
    // A place by a station that nothing stands on.
    let session = window.host.session();
    let west = session.built_stations()[0].clone();
    let near = {
        let v = window.chrome.viewport();
        let ground = window.host.ground().expect("ground");
        let spots = (100..v.h - 60).step_by(6);
        let mut spots = spots.flat_map(|y| (150..v.w - 150).step_by(6).map(move |x| (x, y)));
        spots.find_map(|(x, y)| {
            let at = ground.world(x as f64, y as f64)?;
            let near = distance(west.at, at) < 6.0 * 92.0;
            let fits = near && session.check_build_industry("Hotel", at, 0.0).is_ok();
            fits.then_some(((x + v.x) as f32, (y + v.y) as f32))
        })
    };
    let near = near.expect("a place");
    window.poll(&pointer(Some(near), false, 0.0, 2_400));
    let said = window.host.tool_panel().lines;
    let serves = format!("It serves {}.", west.label);
    assert_eq!((said[1].as_str(), &said[2]), (does, &serves));
    window.click(near, 2_500);
    settle(&mut window, 2_600);
    let asked = window.host.railway().site.expect("a question");
    assert!(asked.lines.contains(&serves), "{:?}", asked.lines);
    let needs = asked
        .lines
        .iter()
        .any(|line| line.contains("loads of passengers a year"));
    assert!(needs, "{:?}", asked.lines);
    window.click_control(Control::DealNow, 2_700);
    settle(&mut window, 2_800);
    assert_eq!(window.host.session().industries_owned(), 1);

    let end = window.host.session().tick() + 30 * 24;
    while window.host.session().tick() < end {
        window.host.advance(end - window.host.session().tick());
        window.read_on(2_900);
    }
    let one = window.host.session().industries().pop().expect("the hotel");
    let earned: f32 = one.books.revenue.iter().sum();
    assert!(earned > 0.0 && earned % 1_800.0 == 0.0, "{earned}");
    window.click_control(Control::Tool(Tool::Select), 3_000);
    window.click(near, 3_100);
    settle(&mut window, 3_200);
    let sheet = window.host.railway().works.expect("its sheet");
    assert!(sheet.title.starts_with("Hotel near "), "{}", sheet.title);
    assert_eq!(sheet.lines[..2], [format!("{does}."), serves]);
    assert!(!sheet.lines.iter().any(|line| line.contains("loads a year")));
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let png = raster2d::png(&window.frame());
        std::fs::write(std::path::Path::new(&dir).join("hotel.png"), png).expect("png");
    }
}

/// The original's *Custom Consist*: the names add a car each, a click on a car takes it out,
/// and with eight there is no place for more.
#[test]
fn a_player_chooses_each_car_by_mouse() {
    let mut window = game(0);
    let [west, _] = dispatched(&mut window);
    window.click_control(Control::TakesOn, 2_000);
    window.click_control(Control::TurnChoice(1), 2_050);
    settle(&mut window, 2_100);
    let place = window.chrome.rect_of(Control::DropCar(0));
    assert!(place.is_none() && has(&window, Control::TakeAtMost(0)));
    // It begins with as many cars as the train takes, of what it takes.
    window.click_control(Control::CarByCar, 2_200);
    let cars = |window: &Window| match told(window).1.first() {
        Some((station, CargoChoice::Cars(cars))) if *station == west => cars.clone(),
        other => panic!("{other:?}"),
    };
    let had = cars(&window);
    assert!(!had.is_empty() && had.iter().all(|car| *car == CarChoice::Any));
    assert!(!has(&window, Control::TakeAtMost(0)));
    for nth in (0..had.len()).rev() {
        let control = Control::DropCar(nth);
        whole(rect_of(&window.chrome, control));
        window.click_control(control, 2_300 + 50 * nth as u64);
    }
    assert_eq!(cars(&window), []);
    let [ore, mail] = ["Ore", "Mail"].map(|name| named(&window, name));
    for (nth, control) in [ore, ore, mail, Control::TakeGoods].into_iter().enumerate() {
        window.click_control(control, 3_000 + 50 * nth as u64);
    }
    let one = |name: &str| CarChoice::One(name.to_string());
    let four = [one("Ore"), one("Ore"), one("Mail"), CarChoice::Goods];
    assert_eq!(cars(&window), four);
    let takes = window.host.railway().takes.expect("it was told");
    assert!(takes.contains("2 ore, 1 mail, 1 any freight"), "{takes}");
    window.click_control(Control::DropCar(1), 3_300);
    assert_eq!(cars(&window).len(), 3);
    // It cannot be told to wait for more than those.
    assert!(has(&window, Control::LeaveWith(3)) && !has(&window, Control::LeaveWith(4)));
    for nth in 0..7 {
        window.click_control(ore, 3_400 + 50 * nth);
    }
    assert_eq!(cars(&window).len(), 8);
    settle(&mut window, 3_900);
    let rects = (0..8).map(|nth| rect_of(&window.chrome, Control::DropCar(nth)));
    let rects: Vec<Rect> = rects.collect();
    rects.iter().for_each(|rect| whole(*rect));
    assert!(rects.windows(2).all(|pair| pair[0].right() < pair[1].x));
    // Off again: any cargo.
    window.click_control(Control::CarByCar, 4_000);
    assert_eq!(told(&window).1, [(west, CargoChoice::AsItComes)]);
    assert!(has(&window, Control::TakeAtMost(0)));
}

#[test]
fn a_player_chooses_a_trains_cargo_by_mouse() {
    let mut window = game(0);
    let [west, east] = dispatched(&mut window);
    let before = window.frame();
    assert!(window.host.railway().takes.is_none());
    window.click_control(Control::TakesOn, 2_000);
    settle(&mut window, 2_050);
    let sheet = window.chrome.cargo_desk_rect().expect("the sheet");
    whole(sheet);
    for control in [
        Control::TakeAny,
        Control::TakeGoods,
        Control::TakeExpress,
        Control::TurnChoice(1),
        Control::TurnChoice(-1),
        Control::LeaveCargo,
        named(&window, "Ore"),
        named(&window, "Passengers"),
    ] {
        let rect = rect_of(&window.chrome, control);
        whole(rect);
        assert!(rect.w >= 20 && rect.h >= 14, "{control:?} {rect:?}");
    }
    let open = window.frame();
    assert_ne!(open.rgba, before.rgba);
    // What waits at its stops is told from what does not (#416).
    let waits = |window: &Window, name: &str| window.chrome.is_waiting(named(window, name));
    for (name, there) in [("Ore", true), ("Passengers", true), ("Tools", false)] {
        assert_eq!(waits(&window, name), Some(there), "{name}");
    }
    assert_eq!(window.chrome.is_waiting(Control::TakeAny), None);
    let brass = |name: &str| {
        let rect = rect_of(&window.chrome, named(&window, name));
        count(&open, rect, [214, 192, 112])
    };
    assert!(brass("Ore") > 100 && brass("Tools") == 0, "it is darker");

    window.click_control(Control::TakeExpress, 2_100);
    settle(&mut window, 2_150);
    assert_eq!(told(&window), (CargoChoice::Express, Vec::new()));
    assert_ne!(window.frame().rgba, open.rgba, "the button is lit");
    // One stop alone: the second of them, by the arrow.
    window.click_control(Control::TurnChoice(1), 2_200);
    window.click_control(Control::TurnChoice(1), 2_300);
    let ware = named(&window, "Ore");
    window.click_control(ware, 2_400);
    let letters = named(&window, "Mail");
    window.click_control(letters, 2_500);
    let two = CargoChoice::Named(vec!["Mail".to_string(), "Ore".to_string()]);
    assert_eq!(told(&window), (CargoChoice::Express, vec![(east, two)]));
    // A second click leaves a name out.
    window.click_control(letters, 2_600);
    let one = CargoChoice::Named(vec!["Ore".to_string()]);
    assert_eq!(told(&window), (CargoChoice::Express, vec![(east, one)]));
    window.click_control(Control::LeaveCargo, 2_700);
    settle(&mut window, 2_800);
    assert!(window.chrome.cargo_desk_rect().is_none());
    let says = window.host.railway().takes.expect("it was told");
    assert_eq!(says, "Takes passengers, mail and troops; at Eastburg ore");
    let _ = west;
    let orders = window.host.orders().len();
    // The last click on a name takes the choice back.
    window.click_control(Control::TakesOn, 2_900);
    window.click_control(Control::TakeAny, 3_000);
    assert_eq!(told(&window), (CargoChoice::AsItComes, Vec::new()));
    assert_eq!(window.host.orders().len(), orders + 1);
    // Another list closes the sheet.
    window.click_control(Control::LeaveCargo, 3_100);
    window.click_control(Control::List(List::Stations), 3_200);
    assert!(!has(&window, Control::TakeAny));
}

#[test]
fn the_originals_cargo_button_opens_the_choice_for_a_train_that_is_there() {
    let mut window = game(0);
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    settle(&mut window, 1_050);
    assert!(!has(&window, Control::Closed(Closed::Cargo)));
    window.click_control(Control::Cargo, 1_100);
    assert!(
        window.chrome.cargo_desk_rect().is_none(),
        "nobody has it yet"
    );
    assert_eq!(
        window.chrome.banner(),
        Some("Buy the train first: then choose its cargo")
    );
    window.click_control(Control::Buy, 1_200);
    window.click_control(Control::Cargo, 1_300);
    window.click_control(Control::TakeGoods, 1_400);
    assert_eq!(told(&window).0, CargoChoice::Goods);
    assert!(!has(&window, Control::TurnChoice(1)), "it has no stops yet");
    let ware = named(&window, "Ore");
    assert_eq!(window.chrome.is_waiting(ware), None, "nor anything there");
    window.click_control(Control::LeaveCargo, 1_500);
    // Its stops come after, and the choice holds from its first loading.
    let stations = window.host.railway().stations;
    window.click_control(Control::AddStop(stations[0].id), 1_600);
    window.click_control(Control::AddStop(stations[1].id), 1_700);
    window.click_control(Control::Cargo, 1_710);
    assert_eq!(window.chrome.is_waiting(ware), Some(true), "at the draft's");
    window.click_control(Control::LeaveCargo, 1_720);
    window.click_control(Control::Dispatch, 1_800);
    let aboard = window.host.session().aboard_train(1);
    assert!(aboard.iter().all(|line| line.cargo == "Ore"), "{aboard:?}");
}

#[test]
fn a_train_says_what_it_carries_and_the_ledger_what_each_year_brought() {
    let mut window = game(0);
    dispatched(&mut window);
    window.click_control(Control::TakesOn, 2_000);
    window.click_control(Control::TakeExpress, 2_100);
    window.click_control(Control::LeaveCargo, 2_200);
    let trips = |window: &Window| window.host.session().trip_receipts().len();
    while trips(&window) < 2 {
        window.host.advance(1);
    }
    settle(&mut window, 2_300);
    let sheet = window.chrome.cargo_sheet().expect("a table").clone();
    assert!(
        sheet.rows.iter().any(|row| row[0] == "Passengers"),
        "{sheet:?}"
    );
    assert!(sheet.foot.contains("Passengers $"), "{}", sheet.foot);

    assert!(!has(&window, Control::Closed(Closed::Ledger)));
    window.click_control(Control::Ledger, 2_400);
    settle(&mut window, 2_450);
    settle(&mut window, 2_460);
    // It opens with the company at a glance.
    window.click_control(Control::TurnLedger(LedgerPage::Accounts), 2_470);
    settle(&mut window, 2_480);
    whole(window.chrome.cargo_desk_rect().expect("the ledger"));
    let rows = window.host.railway().ledger;
    assert!(rows[0].head && rows[0].name.starts_with("18"), "{rows:?}");
    let year = &window.host.session().takings()[0];
    let paid = |cargo: &str| {
        let line = year.lines.iter().find(|line| line.cargo == cargo);
        line.map(|line| format!("${}K", (line.dollars / 1_000.0).round()))
    };
    let row = rows
        .iter()
        .find(|row| row.name == "Passengers")
        .expect("a row");
    assert_eq!(Some(&row.dollars), paid("Passengers").as_ref());
    window.click_control(Control::LeaveCargo, 2_500);
    settle(&mut window, 2_600);
    assert!(
        window.host.railway().ledger.is_empty(),
        "read only while open"
    );
}

/// The ledger's lists of trains and stations (#693): what they say is what was paid, a click on
/// a heading sorts by it, the largest first, and another turns that round, and a click on a row
/// goes to what it is of.
#[test]
fn the_ledger_lists_trains_and_stations_and_sorts_them_by_any_heading() {
    let mut window = game(0);
    let [west, east] = dispatched(&mut window);
    let trips = |window: &Window| window.host.session().trip_receipts().len();
    while trips(&window) < 3 {
        window.host.advance(1);
    }
    window.click_control(Control::Ledger, 2_400);
    settle(&mut window, 2_450);
    assert!(
        window.host.railway().lists.lines.is_empty(),
        "read only while open"
    );
    window.click_control(Control::TurnLedger(LedgerPage::Stations), 2_500);
    settle(&mut window, 2_600);
    settle(&mut window, 2_700);
    let session = window.host.session();
    let went = [west, east].map(|id| session.traffic(id).expect("a game with freight"));
    let paid: f64 = session.takings()[0]
        .lines
        .iter()
        .map(|line| line.dollars)
        .sum();
    for way in [0, 1].map(|way| went.map(|one| [one.out, one.into][way])) {
        let sum: f64 = way.iter().map(|one| one[1]).sum();
        assert!((sum - paid).abs() < 1.0 && paid > 0.0, "{sum} for {paid}");
    }
    assert!((went[0].out[0] - went[1].into[0]).abs() < 1e-9);

    let ids = |window: &Window| -> Vec<usize> {
        let lines = window.chrome.ledger_lines().into_iter();
        lines.map(|line| line.id).collect()
    };
    assert_eq!(ids(&window), [west, east], "as they were built");
    window.click_control(Control::SortLedger(5), 2_800);
    settle(&mut window, 2_900);
    let first = ids(&window);
    let into = |id: usize| window.host.session().traffic(id).expect("freight").into[1];
    assert!(into(first[0]) >= into(first[1]));
    window.click_control(Control::SortLedger(5), 3_000);
    settle(&mut window, 3_100);
    assert_eq!(ids(&window), [first[1], first[0]], "turned round");
    window.click_control(Control::LedgerRow(east), 3_200);
    settle(&mut window, 3_300);
    let sheet = window.chrome.cargo_sheet().expect("the station's sheet");
    assert_eq!(sheet.station, Some(east));
    assert!(
        window.chrome.cargo_desk_rect().is_some(),
        "the book stays open"
    );

    window.click_control(Control::TurnLedger(LedgerPage::Trains), 3_400);
    settle(&mut window, 3_500);
    settle(&mut window, 3_600);
    let lists = window.host.railway().lists;
    let session = window.host.session();
    let train = &session.trains()[0];
    let (own, all) = (
        train.operating.expect("its account"),
        train.profits.expect("sums"),
    );
    assert_eq!(all, (None, own.profit()), "its first year");
    assert_eq!(lists.lines.len(), 1);
    assert_eq!(lists.heads.len(), lists.lines[0].cells.len());
    let id = train.id;
    window.click_control(Control::LedgerRow(id), 3_700);
    settle(&mut window, 3_800);
    assert!(has(&window, Control::AllTrains), "the train's own pane");
    whole(window.chrome.cargo_desk_rect().expect("the ledger"));
}

/// By the rules of 1.06 a train told to take one cargo alone takes it at a loss: the sheet
/// says so before, and the pane when it is aboard and when it was paid for.
#[test]
fn a_loss_is_told_before_and_after_it_happens() {
    for community in [None, Some(COMMUNITY_VERSION)] {
        let mut session = session()
            .with_freight(towns(0))
            .and_then(Session::with_trains)
            .expect("a game");
        if let Some(version) = community {
            session = session.with_community(version).expect("before any order");
        }
        let mut window = over(session);
        let [_, east] = dispatched(&mut window);
        {
            let mut freight = window.host.session().freight().expect("freight");
            let cell = freight.stop_cell(east).expect("a cell");
            freight.add_stock(cell, 0, 5.0);
        }
        window.click_control(Control::TakesOn, 2_000);
        settle(&mut window, 2_050);
        assert_eq!(window.chrome.loss_told(), None);
        // At the second stop, from where it is worth less.
        window.click_control(Control::TurnChoice(1), 2_100);
        window.click_control(Control::TurnChoice(1), 2_200);
        let ware = named(&window, "Ore");
        window.click_control(ware, 2_300);
        settle(&mut window, 2_350);
        let told = window.chrome.loss_told();
        if community.is_none() {
            assert_eq!(told, None);
            continue;
        }
        let (words, fits) = told.expect("it is told");
        assert!(words.starts_with("Ore alone loses $"), "{words}");
        assert!(words.ends_with(" a load to Westville."), "{words}");
        assert!(fits, "{words}");
        shot(&mut window, "loss");
        // Not of two names, which are taken for a gain alone.
        let letters = named(&window, "Mail");
        window.click_control(letters, 2_400);
        settle(&mut window, 2_450);
        assert_eq!(window.chrome.loss_told(), None);
        window.click_control(letters, 2_500);
        window.click_control(Control::LeaveCargo, 2_600);

        let ore = |window: &Window| {
            let sheet = window.chrome.cargo_sheet().expect("a table").clone();
            let row = sheet.rows.into_iter().find(|row| row[0] == "Ore");
            (row.map(|row| row[2].clone()), sheet.foot)
        };
        let mut seen = false;
        for step in 0..2_000 {
            window.host.advance(1);
            settle(&mut window, 3_000 + step);
            let (aboard, foot) = ore(&window);
            seen |= aboard.is_some_and(|sum| sum.starts_with("-$"));
            if foot.contains("Ore -$") {
                assert!(seen, "it was aboard at a loss first");
                break;
            }
            assert!(step < 1_999, "no loss was paid: {foot}");
        }
    }
}

#[test]
fn a_long_list_of_cargoes_scrolls_by_arrow_and_wheel() {
    let mut window = game(50);
    dispatched(&mut window);
    window.click_control(Control::TakesOn, 2_000);
    let last = named(&window, "Ware 49");
    assert!(!has(&window, last), "it is below the page");
    let down = |window: &Window| {
        let controls = window.chrome.controls().into_iter();
        let mut down = controls.filter_map(|(control, _)| match control {
            Control::CargoScroll(by) if by > 0 => Some(control),
            _ => None,
        });
        down.next()
    };
    let arrow = down(&window).expect("an arrow");
    window.click_control(arrow, 2_100);
    let (x, y) = window.chrome.cargo_desk_rect().expect("open").centre();
    for turn in 0..10 {
        let at = Some((x as f32, y as f32));
        window.poll(&pointer(at, false, -1.0, 2_200 + 10 * turn));
    }
    assert!(has(&window, last));
    assert_eq!(down(&window), None, "no further than its end");
    window.click_control(last, 2_400);
    assert_eq!(
        told(&window).0,
        CargoChoice::Named(vec!["Ware 49".to_string()])
    );
}

#[test]
fn a_game_with_goods_alone_has_neither() {
    let session = session().with_freight(ore()).and_then(Session::with_trains);
    let mut window = over(session.expect("a game"));
    dispatched(&mut window);
    assert!(!has(&window, Control::TakesOn) && !has(&window, Control::Ledger));
    assert!(has(&window, Control::Closed(Closed::Ledger)));
    window.click_control(Control::Tool(Tool::Train), 2_000);
    settle(&mut window, 2_100);
    assert!(has(&window, Control::Closed(Closed::Cargo)));
}

/// Writes a private picture when `RT3_EXPRESS_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_EXPRESS_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// A line of three towns in *Ireland* with a train on it: the panes a player opens,
/// with the installation's art.
#[test]
fn ireland_shows_its_passengers() {
    let dir = std::env::temp_dir().join(format!("rt3play-express-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(window) = Installed::open_map(&dir, "Ireland", (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping Ireland's passengers");
        return;
    };
    drop(window);
    {
        let [checkpoint, log] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
        let opened = rt3ctl::session_cmd::SessionStore::open(checkpoint, log, None);
        let mut opened = opened
            .map_err(|refusal| refusal.to_string())
            .expect("opens");
        let session = &mut opened.session;
        let mut order = |session: &mut Session, order: SessionOrder| {
            session.apply(order.clone()).expect("applied");
            let kept = opened.store.commit(session, &order);
            kept.map_err(|refusal| refusal.to_string()).expect("kept");
        };
        // Two towns between which many travel: the train is to have some of them aboard soon,
        // though another company is founded on the way (#431).
        for town in ["Waterford", "Wexford"] {
            let centre = session.places().iter().find(|p| p.name == town).unwrap().at;
            let points = (0..41 * 41)
                .map(|nth| [nth % 41 - 20, nth / 41 - 20].map(f64::from))
                .map(|[dx, dz]| [centre[0] + dx * 23.0, centre[1] + dz * 23.0]);
            let away = |at: &[f64; 2]| engine::track::distance(*at, centre);
            let at = points
                .filter(|at| session.check_trackside_station(*at, 0.0).is_ok())
                .min_by(|a, b| away(a).total_cmp(&away(b)))
                .expect("a site");
            order(
                session,
                SessionOrder::BuildTracksideStation {
                    at,
                    heading: 0.0,
                    size: Default::default(),
                },
            );
        }
        let line = rt3ctl::session_cmd::route_order(session, 1, 2).expect("a way");
        order(session, line);
    }
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
    let stations = window.host.railway().stations;
    let ends = [stations[0].id, stations[1].id];
    window.click_control(Control::List(List::Stations), 1_000);
    window.click_control(Control::Station(ends[0]), 1_100);
    settle(&mut window, 1_200);
    let sheet = window.chrome.cargo_sheet().expect("a table").clone();
    assert!(
        sheet
            .rows
            .iter()
            .any(|row| row[3].starts_with("to Wexford")),
        "{sheet:?}"
    );
    shot(&mut window, "station");
    window.click_control(Control::Tool(Tool::Train), 1_300);
    window.click_control(Control::Buy, 1_400);
    window.click_control(Control::AddStop(ends[0]), 1_500);
    window.click_control(Control::AddStop(ends[1]), 1_600);
    settle(&mut window, 1_650);
    shot(&mut window, "train-window");
    window.click_control(Control::Dispatch, 1_700);
    settle(&mut window, 1_800);
    window.click_control(Control::TakesOn, 1_900);
    window.click_control(Control::TakeExpress, 2_000);
    settle(&mut window, 2_100);
    shot(&mut window, "cargo-choice");
    // The numbers of the least cars, with the original's letters, and what waiting means.
    window.click_control(Control::LeaveWith(2), 2_110);
    settle(&mut window, 2_120);
    whole(rect_of(&window.chrome, Control::LeaveWith(0)));
    let (words, fits) = window.chrome.wait_told().expect("it is told");
    assert_eq!(words, "Waits for 2 loaded cars, maybe for ever.");
    assert!(fits, "{words}");
    shot(&mut window, "least-cars");
    window.click_control(Control::CarByCar, 2_125);
    for (nth, name) in ["Mail", "Coal", "Coal"].into_iter().enumerate() {
        let control = named(&window, name);
        window.click_control(control, 2_126 + nth as u64);
    }
    window.click_control(Control::TakeAny, 2_130);
    window.click_control(Control::DropCar(0), 2_131);
    window.click_control(Control::TakeGoods, 2_132);
    settle(&mut window, 2_135);
    shot(&mut window, "car-by-car");
    window.click_control(Control::CarByCar, 2_136);
    window.click_control(Control::LeaveWith(0), 2_130);
    window.click_control(Control::LeaveCargo, 2_200);
    let carries = |window: &Window| {
        let aboard = window.host.session().aboard_train(1);
        let runs = window.host.session().trains()[0]
            .trip
            .is_some_and(|t| t.movement.speed > 20.0);
        runs && aboard.iter().any(|line| line.cargo == "Passengers")
    };
    let paid = |window: &Window| {
        let years = window.host.session().takings().into_iter();
        let mut lines = years.flat_map(|year| year.lines);
        lines.any(|line| line.cargo == "Passengers")
    };
    while !carries(&window) {
        window.host.advance(1);
    }
    settle(&mut window, 2_250);
    window.read_on(2_260);
    window.click_control(Control::FocusTrain, 2_300);
    settle(&mut window, 2_400);
    let sheet = window.chrome.cargo_sheet().expect("a table");
    assert!(
        sheet.rows.iter().any(|row| row[0] == "Passengers"),
        "{sheet:?}"
    );
    shot(&mut window, "train");
    // They have arrived, and the ledger has them.
    while !paid(&window) {
        window.host.advance(1);
    }
    window.click_control(Control::Ledger, 2_500);
    settle(&mut window, 2_600);
    settle(&mut window, 2_700);
    // It opens with the company at a glance.
    window.click_control(Control::TurnLedger(LedgerPage::Accounts), 2_710);
    settle(&mut window, 2_720);
    assert!(window
        .host
        .railway()
        .ledger
        .iter()
        .any(|row| row.name == "Passengers"));
    shot(&mut window, "ledger");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The original's row of the least cars, on the sheet of what a train takes on: for all stops
/// or one, and the window says that the train waits, and for how long.
#[test]
fn a_train_is_told_to_wait_for_cars_and_is_seen_to_wait() {
    let mut window = game(0);
    let [west, _] = dispatched(&mut window);
    window.click_control(Control::TakesOn, 2_000);
    let cars = window.host.session().trains()[0].consist.car_count();
    for count in 0..=cars.min(8) {
        whole(rect_of(&window.chrome, Control::LeaveWith(count)));
    }
    assert!(!has(&window, Control::LeaveWith(cars + 1)));
    let least = |window: &Window| {
        let trains = window.host.session().trains();
        trains[0].least.expect("it can wait").clone()
    };
    window.click_control(Control::LeaveWith(cars), 2_100);
    assert_eq!((least(&window).all, least(&window).at.len()), (cars, 0));
    assert_eq!(
        window.host.railway().choice.expect("a train").places[1].least,
        cars
    );
    // It may be told to take more than it was bought with, up to the original's eight, and no
    // stop waits for more than it takes.
    let most = |window: &Window, station: usize| {
        let trains = window.host.session().trains();
        let one = trains[0];
        let choices = one.choices.expect("it is told what to take");
        choices.most.at(station, one.consist.car_count())
    };
    assert_eq!(most(&window, west), cars);
    for count in 0..=8 {
        whole(rect_of(&window.chrome, Control::TakeAtMost(count)));
    }
    window.click_control(Control::TakeAtMost(8), 2_110);
    assert_eq!(most(&window, west), 8);
    assert!(has(&window, Control::LeaveWith(8)));
    window.click_control(Control::TurnChoice(1), 2_120);
    window.click_control(Control::TakeAtMost(0), 2_130);
    assert_eq!(most(&window, west), 0);
    assert!(!has(&window, Control::LeaveWith(1)));
    let takes = window.host.railway().takes.expect("it was told something");
    assert!(
        takes.contains("; 8 cars at most; 0 cars at most at "),
        "{takes}"
    );
    window.click_control(Control::TurnChoice(-1), 2_140);
    window.click_control(Control::TakeAtMost(8), 2_142);
    // A caboose and a dining car, each in the place of a loaded one, and gone again.
    let along = |window: &Window| {
        let choice = window.host.railway().choice.expect("a train");
        let place = &choice.places[0];
        (place.most, place.extras.caboose, place.extras.dining)
    };
    for control in [Control::Caboose, Control::DiningCar] {
        whole(rect_of(&window.chrome, control));
    }
    window.click_control(Control::Caboose, 2_143);
    assert_eq!(along(&window), (7, true, false));
    window.click_control(Control::DiningCar, 2_144);
    assert_eq!(along(&window), (6, true, true));
    assert!(!has(&window, Control::TakeAtMost(7)) && has(&window, Control::TakeAtMost(6)));
    let takes = window.host.railway().takes.expect("it was told something");
    assert!(takes.contains("; a caboose and a dining car"), "{takes}");
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let png = raster2d::png(&window.frame());
        std::fs::write(std::path::Path::new(&dir).join("caboose.png"), png).expect("png");
    }
    window.click_control(Control::Caboose, 2_145);
    window.click_control(Control::DiningCar, 2_146);
    assert_eq!(along(&window), (8, false, false));
    window.click_control(Control::TakeAtMost(cars), 2_150);
    assert_eq!(most(&window, west), cars);
    // One stop is told something else, and all of them take that back.
    window.click_control(Control::TurnChoice(1), 2_200);
    window.click_control(Control::LeaveWith(1), 2_300);
    assert_eq!(least(&window).at(west), 1);
    assert_eq!(least(&window).all, cars);
    let takes = window.host.railway().takes.expect("it was told something");
    assert!(
        takes.contains(&format!("leaves with {cars} cars or more")),
        "{takes}"
    );
    assert!(takes.contains("with 1 car or more"), "{takes}");
    window.click_control(Control::TurnChoice(-1), 2_400);
    window.click_control(Control::TakeNamed(0), 2_450);
    window.click_control(Control::LeaveWith(cars), 2_500);
    assert_eq!(least(&window).at.len(), 0);
    window.click_control(Control::LeaveCargo, 2_600);

    // It comes to stand somewhere with less than it wants.
    let waits = |window: &Window| window.host.session().trains()[0].waits_for_cars;
    for _ in 0..720 {
        if waits(&window) {
            break;
        }
        window.host.advance(1);
    }
    assert!(waits(&window), "it stands");
    window.click_control(Control::List(List::Trains), 3_000);
    settle(&mut window, 3_100);
    let state = window.host.railway().trains[0].state.clone();
    assert!(state.starts_with("Waiting for cars at "), "{state}");
    assert!(state.ends_with(&format!(" of {cars}")), "{state}");

    // A click lets it go.
    window.click_control(Control::Train(1), 3_150);
    window.click_control(Control::TakesOn, 3_200);
    window.click_control(Control::LeaveWith(0), 3_300);
    window.host.advance(2);
    assert!(!waits(&window));
}

/// A game that was begun before trains could wait shows no row of numbers.
#[test]
fn an_older_game_has_no_numbers_to_wait_for() {
    let session = session().with_freight(towns(0));
    let mut window = over(
        session
            .and_then(|one| one.with_trains_of(8))
            .expect("a game"),
    );
    dispatched(&mut window);
    window.click_control(Control::TakesOn, 2_000);
    assert!(has(&window, Control::TakeAny));
    assert!(!has(&window, Control::LeaveWith(0)));
}

/// What happened stands in the corner for a while, and all of it in the log: by one key or
/// one click, with the arrivals only where they are asked for, and a row leads to its place.
#[test]
fn what_happened_is_told_in_the_corner_and_kept_in_the_log() {
    let mut window = game(0);
    dispatched(&mut window);
    while window.host.session().arrivals_after(0).0 == 0 {
        window.host.advance(1);
    }
    settle(&mut window, 2_000);
    let latest = window.chrome.latest();
    let arrival = |line: &String| line.starts_with("Train 1 arrives at ") && line.contains("  +$");
    assert!(latest.iter().any(arrival), "{latest:?}");
    let digest = window.host.session().state_digest();

    // One key opens it, and the newest is first. The arrivals wait to be asked for.
    let key = |t_ms| Poll {
        keys: vec![HostKey::Log],
        t_ms,
        ..Poll::default()
    };
    window.poll(&key(2_100));
    settle(&mut window, 2_150);
    let panel = window.chrome.log_rect().expect("the panel");
    whole(panel);
    let words = window.chrome.log_words();
    assert!(words.len() >= 4, "{words:?}");
    assert!(
        words.last().unwrap().ends_with("The game begins"),
        "{words:?}"
    );
    assert!(
        !words.iter().any(|row| row.contains("arrives")),
        "{words:?}"
    );
    let bought = "Train 1 is bought, from Westville to Eastburg";
    assert!(words.iter().any(|row| row.contains(bought)), "{words:?}");
    assert!(
        words.iter().any(|row| row.contains("Track from ")),
        "{words:?}"
    );
    window.click_control(Control::LogTopic(Topic::Arrivals), 2_200);
    settle(&mut window, 2_250);
    let with = window.chrome.log_words();
    assert!(with[0].contains("Train 1 arrives at Eastburg"), "{with:?}");
    // Everything of it can be hidden.
    for (index, topic) in Topic::ALL.into_iter().enumerate() {
        window.click_control(Control::LogTopic(topic), 2_300 + 10 * index as u64);
    }
    settle(&mut window, 2_400);
    assert!(window.chrome.log_words().is_empty());
    for (index, topic) in Topic::ALL.into_iter().enumerate() {
        window.click_control(Control::LogTopic(topic), 2_410 + 10 * index as u64);
    }

    // The wheel turns to what is older, and not the world under it.
    let view = *window.host.view();
    let (x, y) = panel.centre();
    let wheel = Poll {
        pointer: PointerState {
            position: Some((x as f32, y as f32)),
            wheel: -1.0,
            ..PointerState::default()
        },
        t_ms: 2_500,
        ..Poll::default()
    };
    window.poll(&wheel);
    settle(&mut window, 2_550);
    assert_eq!(window.chrome.log_words()[0], with[2]);
    assert_eq!(*window.host.view(), view);

    // A row leads to where it was.
    window.click_control(Control::LogTopic(Topic::Arrivals), 2_560);
    settle(&mut window, 2_570);
    window.host.look_at([0.0, 0.0]);
    let away = *window.host.view();
    let rows = window.chrome.controls();
    let mut rows = rows.iter().map(|(control, _)| *control);
    let row = rows.find(|control| matches!(control, Control::LogRow(_)));
    window.click_control(row.expect("a row with a place"), 2_600);
    settle(&mut window, 2_650);
    assert_ne!(*window.host.view(), away);

    // The corner is empty after a while, and one click closes the log.
    settle(&mut window, 60_000);
    assert!(
        window.chrome.latest().is_empty(),
        "{:?}",
        window.chrome.latest()
    );
    window.click_control(Control::Log, 60_100);
    settle(&mut window, 60_200);
    assert!(window.chrome.log_rect().is_none());
    assert_eq!(window.host.session().state_digest(), digest);
}

/// All panels are put away by one key and by one button, and are back as they were; what has to
/// be seen comes all the same.
#[test]
fn the_panels_are_put_away_and_come_back_as_they_were() {
    let mut window = game(0);
    dispatched(&mut window);
    window.click_control(Control::Tool(Tool::Select), 2_000);
    window.click_control(Control::List(List::Trains), 2_050);
    settle(&mut window, 2_100);
    window.click_control(Control::Log, 2_150);
    settle(&mut window, 2_200);
    let key = |t_ms| Poll {
        keys: vec![HostKey::Panels],
        t_ms,
        ..Poll::default()
    };
    let digest = window.host.session().state_digest();
    let before = window.chrome.controls();
    let (view, room) = (*window.host.view(), window.chrome.viewport());

    window.poll(&key(3_000));
    settle(&mut window, 3_050);
    assert!(window.chrome.bare());
    let whole = Rect {
        x: 0,
        y: 0,
        w: i64::from(WIDTH),
        h: i64::from(HEIGHT),
    };
    assert_eq!(window.chrome.viewport(), whole, "the world has all of it");
    let world = window.host.frame().expect("the world");
    assert_eq!((world.width, world.height), (WIDTH, HEIGHT));
    assert_eq!(window.chrome.banner(), Some("Tab brings the panels back"));
    // The way back is all that is left, and goes after a while; it is there again for a pointer
    // at the top.
    let left = |window: &Window| -> Vec<Control> {
        let left = window.chrome.controls().into_iter();
        left.map(|(control, _)| control).collect()
    };
    assert_eq!(left(&window), [Control::Panels]);
    settle(&mut window, 40_000);
    assert_eq!(left(&window), []);
    assert_eq!(window.chrome.banner(), None);
    let at = |y: f32, t_ms| Poll {
        pointer: PointerState {
            position: Some((300.0, y)),
            ..PointerState::default()
        },
        t_ms,
        ..Poll::default()
    };
    window.poll(&at(10.0, 40_100));
    assert_eq!(left(&window), [Control::Panels]);
    // Where the strip was, the pointer is over the world now.
    let below = window.poll(&at(HEIGHT as f32 - 20.0, 40_200));
    assert!(below.world.pointer.position.is_some());
    assert_eq!(left(&window), []);
    // The log can be opened over the bare world.
    let log = Poll {
        keys: vec![HostKey::Log],
        t_ms: 40_300,
        ..Poll::default()
    };
    window.poll(&log);
    settle(&mut window, 40_350);
    let panel = window.chrome.log_rect().expect("the log");
    assert!(panel.bottom() > room.bottom() && panel.bottom() <= i64::from(HEIGHT));
    window.poll(&Poll {
        t_ms: 40_400,
        ..log
    });

    window.poll(&key(41_000));
    settle(&mut window, 41_050);
    assert!(!window.chrome.bare());
    assert_eq!(window.chrome.viewport(), room);
    assert_eq!(window.chrome.controls(), before);
    assert_eq!(*window.host.view(), view);

    // The button does it too.
    window.click_control(Control::Panels, 42_000);
    settle(&mut window, 42_050);
    assert!(window.chrome.bare());
    window.click_control(Control::Panels, 42_100);
    settle(&mut window, 42_150);
    assert!(!window.chrome.bare());
    assert_eq!(window.host.session().state_digest(), digest);
}

/// `Esc` closes what is open, one after another, and then opens the menu: the game waits, all
/// shortcuts are listed, what is set is kept, and it goes on as it was.
#[test]
fn esc_closes_what_is_open_and_then_opens_the_menu() {
    use rt3play::chrome::{MenuDo, MenuPage, Wish};
    let mut window = game(0);
    dispatched(&mut window);
    window.click_control(Control::Tool(Tool::Select), 2_000);
    window.click_control(Control::List(List::Trains), 2_050);
    window.click_control(Control::Log, 2_100);
    window.click_control(Control::Clock { paused: false }, 2_150);
    settle(&mut window, 2_200);
    assert!(!window.clock.paused());
    let press = |window: &mut Window, key, t_ms| {
        window.poll(&Poll {
            keys: vec![key],
            t_ms,
            ..Poll::default()
        });
        settle(window, t_ms + 5);
    };
    // The log first, then the list, and only then the menu.
    press(&mut window, HostKey::Escape, 2_300);
    assert!(!window.chrome.log_open() && !window.chrome.menu_open());
    press(&mut window, HostKey::Escape, 2_400);
    assert_eq!(window.chrome.list(), None);
    assert!(!window.chrome.menu_open());
    press(&mut window, HostKey::Escape, 2_500);
    assert!(window.chrome.menu_open() && window.clock.paused());
    whole(window.chrome.menu_rect().expect("the menu"));

    // Nothing else answers, by pointer or key.
    let tick = window.host.session().tick();
    let menu = |what| Control::Menu(what);
    let open = window.chrome.controls();
    assert!(open.iter().all(|(one, _)| matches!(one, Control::Menu(_))));
    let view = *window.host.view();
    press(&mut window, HostKey::Left, 2_600);
    press(&mut window, HostKey::Panels, 2_610);
    press(&mut window, HostKey::Log, 2_620);
    assert_eq!(*window.host.view(), view);
    assert!(!window.chrome.bare() && !window.chrome.log_open());

    // Each page is whole, with its buttons, and `Esc` leads back one step.
    for (index, page) in [MenuPage::Options, MenuPage::Shortcuts]
        .into_iter()
        .enumerate()
    {
        let at = 2_700 + 100 * index as u64;
        window.click_control(menu(MenuDo::Show(page)), at);
        settle(&mut window, at + 20);
        let sheet = window.chrome.menu_rect().expect("the page");
        whole(sheet);
        for (control, rect) in window.chrome.controls() {
            let inside = rect.x >= sheet.x && rect.right() <= sheet.right();
            assert!(inside && rect.bottom() <= sheet.bottom(), "{control:?}");
        }
        press(&mut window, HostKey::Escape, at + 50);
        assert!(window.chrome.menu_open());
    }
    window.click_control(menu(MenuDo::Show(MenuPage::Options)), 3_000);
    window.click_control(menu(MenuDo::Lines), 3_010);
    window.click_control(menu(MenuDo::Faster), 3_020);
    window.click_control(menu(MenuDo::Times), 3_030);
    settle(&mut window, 3_050);
    let lines = window.chrome.options().lines;
    assert_eq!(lines, rt3play::options::Lines::WithoutArrivals);
    assert_eq!(window.clock.speed(), rt3play::clock::Speed::Fast);
    assert!(window.clock.paused(), "it waits all the same");
    assert_eq!(window.chrome.take_wish(), Some(Wish::Times));
    assert_eq!(window.chrome.take_wish(), None, "once");

    press(&mut window, HostKey::Escape, 3_100);
    assert_eq!(window.host.session().tick(), tick);
    press(&mut window, HostKey::Escape, 3_200);
    assert!(!window.chrome.menu_open());
    assert!(!window.clock.paused(), "it goes on as it was");

    // One that stood stands afterwards, and the way out is told from quitting.
    window.click_control(Control::Clock { paused: true }, 3_300);
    press(&mut window, HostKey::Escape, 3_400);
    assert!(window.chrome.menu_open());
    window.click_control(menu(MenuDo::GoOn), 3_440);
    settle(&mut window, 3_460);
    assert!(window.clock.paused());
    assert!(!window.chrome.quitting());
}

/// A game of the campaign can be given up after a question, and one that has ended leads back;
/// another has neither.
#[test]
fn the_menu_leads_back_to_the_campaign() {
    use rt3play::chrome::{MenuDo, MenuPage};
    let menu = |what| Control::Menu(what);
    let ask = menu(MenuDo::Show(MenuPage::Resign));
    let mut window = game(0);
    // The first closes the briefing.
    for t_ms in [200, 220] {
        window.poll(&Poll {
            keys: vec![HostKey::Escape],
            t_ms,
            ..Poll::default()
        });
        settle(&mut window, t_ms + 5);
    }
    assert!(window.chrome.menu_open());
    assert!(!has(&window, ask) && !has(&window, menu(MenuDo::Campaign)));
    window.chrome.tell_campaign(Some(true));
    assert!(has(&window, menu(MenuDo::Campaign)) && !has(&window, ask));
    window.chrome.tell_campaign(Some(false));
    assert!(has(&window, ask) && !has(&window, menu(MenuDo::Campaign)));
    whole(window.chrome.menu_rect().expect("the menu"));
    window.click_control(ask, 300);
    settle(&mut window, 350);
    whole(window.chrome.menu_rect().expect("the question"));
    // Back, and nothing was given up.
    window.click_control(menu(MenuDo::Show(MenuPage::Main)), 400);
    settle(&mut window, 450);
    assert!(!window.chrome.quitting());
    window.click_control(ask, 500);
    settle(&mut window, 550);
    window.click_control(menu(MenuDo::Resign), 600);
    settle(&mut window, 650);
    assert!(window.chrome.quitting() && window.chrome.leaves_for_start());
    assert_eq!(window.chrome.leaves_for_the_campaign(), Some(true));
}

/// The folder's sheet asks the same question in a game of the campaign that goes on. In any
/// other its button is closed.
#[test]
fn the_folder_gives_up_a_game_of_the_campaign_alone() {
    use rt3play::chrome::{Closed, MenuDo, MenuPage};
    let mut window = game(0);
    window.click_control(Control::Start, 100);
    window.click_control(Control::File, 200);
    settle(&mut window, 250);
    let closed = Control::Closed(Closed::Resign);
    for campaign in [None, Some(true)] {
        window.chrome.tell_campaign(campaign);
        assert!(has(&window, closed) && !has(&window, Control::Resign));
    }
    window.chrome.tell_campaign(Some(false));
    assert!(has(&window, Control::Resign) && !has(&window, closed));
    window.click_control(Control::Resign, 300);
    settle(&mut window, 350);
    assert!(window.chrome.file_rect().is_none());
    assert!(has(&window, Control::Menu(MenuDo::Resign)), "it is asked");
    window.click_control(Control::Menu(MenuDo::Show(MenuPage::Main)), 400);
    settle(&mut window, 450);
    assert!(!window.chrome.quitting(), "nothing was given up");
}

/// Every page of the ledger in the installed *Britain*, some years on: what it says is what
/// the books say, no two columns lie on each other, and a further click on a page that is of
/// one company goes to the next.
#[test]
fn every_page_of_the_ledger_is_read() {
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the pages of the ledger");
        return;
    };
    let made = rt3ctl::session_cmd::new_map_session(&home, "Britain", 400, 7, true);
    let mut session = made.expect("a new game");
    while session.month() < 38 {
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let order = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(order).expect("an answer");
        }
        session.step();
    }
    let rivals: Vec<(String, f64)> = session
        .rivals()
        .iter()
        .map(|one| {
            (
                one.name.to_string(),
                one.books.book_value(0).expect("its worth"),
            )
        })
        .collect();
    assert!(!rivals.is_empty());
    let digest = session.state_digest();
    let mut window = over(session);
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    window.read_on(70);
    window.click_control(Control::Ledger, 100);
    settle(&mut window, 120);
    let mut t_ms = 200;
    for page in LedgerPage::ALL {
        window.click_control(Control::TurnLedger(page), t_ms);
        settle(&mut window, t_ms + 20);
        t_ms += 100;
        window.frame();
        let lists = window.host.railway().lists;
        for line in &lists.lines {
            assert_eq!(line.cells.len(), lists.heads.len(), "{page:?}");
        }
        // The headings are as wide as what stands under them.
        let heads = (0..lists.heads.len())
            .filter_map(|column| window.chrome.rect_of(Control::SortLedger(column)));
        let heads: Vec<_> = heads.collect();
        // The rows of a table have an order of their own, and no heading changes it.
        let sorted = match page.is_a_table() || page == LedgerPage::Accounts {
            true => 0,
            false => lists.heads.len(),
        };
        assert_eq!(heads.len(), sorted, "{page:?}");
        for pair in heads.windows(2) {
            assert!(pair[0].right() <= pair[1].x + 12, "{page:?}: {pair:?}");
        }
        match page {
            LedgerPage::Balance => {
                assert_eq!(lists.title, "Your company");
                assert_eq!(lists.lines.len(), 4, "now and three years");
                let now: Vec<f64> = lists.lines[0]
                    .cells
                    .iter()
                    .filter_map(|one| one.value)
                    .collect();
                let has: f64 = now[1..7].iter().sum();
                assert!((has - now[7]).abs() < 1.0, "{now:?}");
                for (name, worth) in &rivals {
                    window.click_control(Control::TurnLedger(page), t_ms);
                    settle(&mut window, t_ms + 20);
                    t_ms += 100;
                    let lists = window.host.railway().lists;
                    assert_eq!(&lists.title, name);
                    assert_eq!(lists.lines[0].cells[7].value, Some(*worth));
                }
                window.click_control(Control::TurnLedger(page), t_ms);
                settle(&mut window, t_ms + 20);
                t_ms += 100;
                assert_eq!(window.host.railway().lists.title, "Your company");
            }
            LedgerPage::Shares => {
                assert!(
                    lists.title.starts_with("Your company: $"),
                    "{}",
                    lists.title
                );
                assert_eq!(lists.lines.len(), 3);
                assert_eq!(lists.curves.len(), 5);
                // The last year stands first in the rows and last in the curves.
                let last = lists.curves[0].1.last().copied();
                assert_eq!(lists.lines[0].cells[1].value, last);
            }
            LedgerPage::Overview => {
                assert!(lists.title.starts_with("Investors are "), "{}", lists.title);
                assert!(lists.title.contains(" Economy: "), "{}", lists.title);
                assert_eq!(lists.heads.len(), 4, "three years");
            }
            LedgerPage::Haulage => {
                assert_eq!(lists.heads.len(), 5, "three years, and all of them");
                // No train ran.
                assert_eq!(lists.lines[0].cells[1].words, "0");
            }
            LedgerPage::Companies => {
                assert_eq!(lists.lines[0].cells[0].words, "Your company");
                let running = window.host.session().rivals();
                let running = running.iter().filter(|one| one.ended.is_none());
                assert_eq!(lists.lines.len(), running.count() + 1);
            }
            LedgerPage::Cargo => {
                let names = window.host.railway().cargo_names.len();
                assert_eq!(lists.lines.len(), names);
            }
            LedgerPage::Players => {
                assert_eq!(lists.lines[0].cells[0].words, "You");
                assert!(lists.lines.len() > rivals.len());
            }
            _ => {}
        }
    }
    assert_eq!(window.host.session().state_digest(), digest);
}

/// The words over the map name a town, and a click on them leads there; words that name none
/// are no button.
#[test]
fn a_click_on_what_to_do_next_leads_to_the_town_it_names() {
    let mut window = game(0);
    window.click_control(Control::Start, 50);
    settle(&mut window, 100);
    let state = window.host.chrome_state(true);
    let town = state.guide.town.clone().expect("a town is named");
    assert!(state.guide.next.contains(&town), "{}", state.guide.next);
    let places = window.host.session().places();
    let at = places.iter().find(|one| one.name == town).unwrap().at;
    window.host.look_at([at[0] + 2_000.0, at[1] + 2_000.0]);
    let rect = window.chrome.rect_of(Control::FindNext).expect("a button");
    for (control, other) in window.chrome.controls() {
        let apart = rect.right() <= other.x || other.right() <= rect.x || rect.bottom() <= other.y;
        assert!(control == Control::FindNext || apart, "{control:?}");
    }
    window.click_control(Control::FindNext, 200);
    settle(&mut window, 250);
    let centre = window.host.view().centre();
    assert!(
        engine::track::distance(centre, at) < 400.0,
        "{centre:?} {at:?}"
    );
    assert!(window.host.orders().is_empty());
    // Words that name no town are no button.
    window
        .chrome
        .set_next("Next: buy a train (the train hammer).", None);
    assert!(!has(&window, Control::FindNext));
}
