//! The other companies on a map, in the window (#429), by mouse at 800 × 600: their trains
//! run and are told apart, the original's button for companies lists them, a page says what
//! each has, and the end of one is told. Over an authored map; and over *East Coast, USA*
//! with the installation's art, a test that skips itself without `RT3_HOME`.

mod common;
use std::path::PathBuf;

use client_core::session_scene::{rivals_train, rivals_train_id};
use client_core::view::ZoomLevel;
use common::old_line::said_at;
use common::*;
use engine::money::{Bars, Deal, Opening};
use engine::prices::{LocomotivePrice, Prices};
use engine::rivals::Rivals;
use engine::session::{CompanyNews, Session, SessionOrder, Voice};
use engine::standing::{Building, Cargo, Line, Piece, Railway, Railways, Service, Train};
use rt3_kit::companies::{Finance, Founding, Line as Ledger, MONTH_MINUTES};
use rt3_kit::rivals::{self as kit, Company, Rival};
use rt3play::chrome::{Camera, Control, List, Rect};
use rt3play::railway::BankPage;

const LIST: Control = Control::List(List::Companies);
const OTHER: u32 = 2;
const Z: f64 = 1_200.0;

/// The railway of Rival & Sons, with a train between its two stations.
fn railway() -> Railway {
    let x = |index: usize| 600.0 + 40.0 * index as f64;
    let line = Line::new(
        (0..=40).map(|index| [x(index), Z]).collect(),
        vec![14.5; 41],
        vec![Piece::plain(); 40],
        [None, None],
    );
    let building = |name: &str, x: f64, slot| Building {
        name: name.to_string(),
        service: Service::Station(0),
        slot,
        at: [x, Z - 50.0],
        heading: 0.0,
        on: Some((0, [x, Z])),
        built: 1_830,
    };
    Railway {
        company: OTHER,
        name: "Rival & Sons".to_string(),
        lines: vec![line.expect("a line")],
        buildings: vec![
            building("Westville Yard", 1_000.0, 91),
            building("Eastburg Yard", 1_880.0, 92),
        ],
        trains: vec![Train {
            locomotive: "Planet Loco".to_string(),
            cars: 3,
            cargo: vec![Cargo::Any; 2],
            least: vec![0; 2],
            stops: vec![0, 1],
            next: None,
            bought: 1_836,
            water: 1.0,
            sand: 1.0,
            oil: 1.0,
            at: None,
            paid: 10_000.0,
            speed: 0.0,
            run: 0.0,
            extras: Vec::new(),
            along: Default::default(),
            goods: Vec::new(),
            priority: Default::default(),
            trouble: None,
            famous: None,
            mean: 0.0,
            books: Default::default(),
        }],
        ..Railway::default()
    }
}

fn game(chairman: bool, cash: f64) -> Session {
    game_of(100_000, chairman, cash)
}

/// The same with a player who has so much money for a company.
fn game_of(own: i64, chairman: bool, cash: f64) -> Session {
    let minutes = 1836 * 12 * MONTH_MINUTES;
    let mut books = Finance::founded(OTHER, 1836, minutes, &Founding::of(100_000));
    for (line, sum) in [
        (Ledger::Cash, cash),
        (Ledger::Track, 300_000.0),
        (Ledger::Stations, 100_000.0),
        (Ledger::Trains, 10_000.0),
    ] {
        books.set_balance(line, sum);
    }
    let rivals = kit::Rivals {
        player_company: 1,
        companies: vec![Company {
            id: OTHER,
            name: "Rival & Sons".to_string(),
            books,
            chairman: chairman.then_some(2),
            leans: 0.0,
        }],
        players: vec![Rival {
            id: 2,
            name: "Jay Doe".to_string(),
            cash: 10_000,
            held: vec![(OTHER, 2_000)],
            character: 0,
        }],
        bars: kit::Bars::default(),
        ..kit::Rivals::default()
    };
    let engine = LocomotivePrice {
        name: "Planet Loco".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    let opening = Opening {
        railway: false,
        cash: own,
        company: None,
        bars: Bars::default(),
    };
    session()
        .with_prices(Prices::new(50_000.0, vec![engine]))
        .and_then(|session| session.with_freight(ore()))
        .and_then(Session::with_trains)
        .and_then(Session::with_events)
        .and_then(|session| session.with_money(opening))
        .and_then(|session| {
            session.with_railways(Railways {
                others: vec![railway()],
                ..Railways::default()
            })
        })
        .and_then(|session| session.with_rivals(Rivals::new(rivals).expect("one is there")))
        .expect("a game with a rival")
}

/// Started, and the first card read.
fn opened(session: Session) -> Window {
    let mut window = over(session);
    window.click_control(Control::Start, 10);
    window.read_on(60);
    settle(&mut window, 100);
    window
}

/// The rows of the list and of an open page, as they are written.
fn rows(window: &Window) -> Vec<[String; 2]> {
    window.host.railway().bank.expect("a page").rows
}

fn row(window: &Window, what: &str) -> String {
    let rows = rows(window);
    let row = rows.iter().find(|row| row[0].starts_with(what));
    row.unwrap_or_else(|| panic!("{what}: {rows:?}"))[1].clone()
}

/// The sheet and its buttons are whole in the window and lie on nothing of each other, and
/// every row of the page has room.
/// Writes a picture when `RT3_SCENARIO_SHOTS` names a directory.
fn picture(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_SCENARIO_SHOTS") {
        let path = PathBuf::from(dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

fn tidy(window: &Window) {
    let sheet = window.chrome.bank_rect().expect("a sheet");
    assert!(sheet.x >= 0 && sheet.right() <= i64::from(WIDTH));
    assert!(sheet.y >= 0 && sheet.bottom() <= i64::from(HEIGHT));
    let controls = window.chrome.controls().into_iter();
    let own = |control: &Control| {
        matches!(
            control,
            Control::CloseBank
                | Control::FindCompany(_)
                | Control::TurnTo(_)
                | Control::AskDeal(_)
                | Control::MakeDeal
                | Control::LeaveAsking
                | Control::BankScroll(_)
        )
    };
    let placed: Vec<(Control, Rect)> = controls.filter(|(one, _)| own(one)).collect();
    assert!(!placed.is_empty());
    for (index, (one, a)) in placed.iter().enumerate() {
        assert!(a.x >= 0 && a.right() <= i64::from(WIDTH), "{one:?}");
        assert!(a.y >= 0 && a.bottom() <= i64::from(HEIGHT), "{one:?}");
        for (other, b) in &placed[index + 1..] {
            let apart =
                a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
            assert!(apart, "{one:?} and {other:?}");
        }
    }
    if matches!(window.chrome.wants_bank(), (_, Some(_))) {
        return;
    }
    let (shown, all) = window.chrome.bank_rows();
    assert_eq!(shown, all, "every row is seen");
}

#[test]
fn its_trains_run_and_are_no_trains_of_the_players() {
    let mut window = opened(game(false, 100_000.0));
    let ends = |window: &Window| window.host.motion();
    let before = ends(&window);
    let id = rivals_train_id(OTHER, 1);
    assert_eq!(rivals_train(id), Some((OTHER, 1)));
    assert!(before.iter().any(|(one, _)| *one == id), "{before:?}");
    let mut t_ms = 1_000;
    window.click_control(Control::Clock { paused: false }, t_ms);
    for _ in 0..200 {
        t_ms += 100;
        window.poll(&pointer(None, false, 0.0, t_ms));
    }
    assert_ne!(ends(&window), before, "it moved");
    // It is on nothing of the player's: not in their list, and not to be followed.
    assert!(window.host.railway().trains.is_empty());
    assert!(window.host.train_at().is_none());
    // On the radar it is marked apart.
    let state = window.host.chrome_state(false);
    assert_eq!((state.trains.len(), state.rivals.len()), (0, 1));
}

#[test]
fn the_pointer_says_whose_train_and_track_it_is() {
    let mut window = opened(game(false, 100_000.0));
    let note = said_at(&mut window, [1_000.0, Z], 200);
    assert_eq!(note[0], "A train of Rival & Sons");
    assert_eq!(note[1], "At Westville Yard");
    assert!(note[2].starts_with("It carries"), "{note:?}");
    let track = said_at(&mut window, [1_500.0, Z], 300);
    let words = ["The track of Rival & Sons", "Single track, on the ground"];
    assert_eq!(track[..2], words);
    assert_eq!(track[2], "1 train on it");
}

#[test]
fn every_company_is_listed_and_its_page_says_what_it_has() {
    let mut window = opened(game(true, 100_000.0));
    window.click_control(LIST, 200);
    settle(&mut window, 260);
    let listed = window.host.railway().companies;
    let names: Vec<&str> = listed.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Your company", "Rival & Sons"]);
    assert!(listed[1]
        .about
        .starts_with("1 train, 2 stations, 20 miles; $"));
    // The player's own row opens their company's money, as the button does.
    window.click_control(Control::Firm(None), 300);
    assert_eq!(window.chrome.wants_bank().0, Some(BankPage::Company));
    window.click_control(Control::CloseBank, 400);
    window.click_control(Control::Firm(Some(OTHER)), 500);
    settle(&mut window, 560);
    tidy(&window);
    assert_eq!(row(&window, "Run by"), "Jay Doe");
    assert_eq!(row(&window, "Trains, stations"), "1, 2, 20");
    assert_eq!(row(&window, "Cash"), "$100K");
    assert_eq!(row(&window, "Worth"), "$510K");
    // Its button leads there, and nothing was ordered by any of it.
    window.host.look_at([3_000.0, 3_000.0]);
    window.click_control(Control::FindCompany(OTHER), 700);
    settle(&mut window, 760);
    assert!(window.chrome.bank_rect().is_none());
    assert!(!said_at(&mut window, [1_100.0, Z], 800).is_empty());
    assert!(window.host.orders().is_empty());
}

/// Shares of another company bought and sold, an offer that is voted down and one that is
/// carried, all by clicks; and the player's own company with what it bought.
#[test]
fn a_company_is_bought_with_the_mouse() {
    let mut window = opened(game_of(400_000, true, 100_000.0));
    let mut t = 200;
    let mut click = |window: &mut Window, control: Control| {
        t += 100;
        window.click_control(control, t);
        settle(window, t + 50);
    };
    let last = |window: &Window| window.host.orders().last().map(|one| one.order.clone());
    click(&mut window, LIST);
    click(&mut window, Control::Firm(Some(OTHER)));
    tidy(&window);
    let stock = BankPage::Stock(OTHER);
    click(&mut window, Control::TurnTo(stock));
    tidy(&window);
    let held = |window: &Window| window.host.session().shares_of(OTHER);
    let market = |window: &Window| window.host.railway().exchange.expect("the market");
    let shown = market(&window);
    assert_eq!((shown.shown, shown.rows.len()), (Some(OTHER), 2));
    assert_eq!(shown.holders, [("Jay Doe".to_string(), 2_000)]);
    assert_eq!((shown.public, held(&window)), (18_000, 0));
    // The first thousand. It would be paid with borrowed money, which is asked about.
    let buy = Deal::BuySharesOf {
        company: OTHER,
        shares: 1_000,
    };
    let company = Some(OTHER);
    let trade = |buys: bool| Control::Trade { company, buys };
    click(&mut window, trade(true));
    tidy(&window);
    let card = window.host.railway().deal.expect("a question");
    assert!(card.title.starts_with("Buy 1,000 shares at $"), "{card:?}");
    assert!(card.lines[1].contains("5.0% of Rival & Sons"), "{card:?}");
    click(&mut window, Control::LeaveAsking);
    assert!(
        window.host.orders().is_empty(),
        "nothing is bought by asking"
    );
    click(&mut window, trade(true));
    click(&mut window, Control::MakeDeal);
    assert_eq!(last(&window), Some(SessionOrder::Deal(buy)));
    assert_eq!(held(&window), 1_000);
    // The market opens with the player's own company, and lists this one.
    click(&mut window, Control::Bank(BankPage::Exchange));
    tidy(&window);
    assert_eq!(market(&window).shown, None);
    assert_eq!(market(&window).rows[1].held, 1_000);
    click(&mut window, Control::TurnTo(stock));
    let sell = Deal::SellSharesOf {
        company: OTHER,
        shares: 1_000,
    };
    click(&mut window, trade(false));
    assert_eq!(last(&window), Some(SessionOrder::Deal(sell)), "at once");
    assert_eq!(held(&window), 0);

    // The same button sells what the player does not have, after a question that says so.
    click(&mut window, trade(false));
    assert_eq!(held(&window), 0);
    tidy(&window);
    picture(&mut window, "short-question");
    let card = window.host.railway().deal.expect("a question");
    let title = "Sell 1,000 shares you do not have, at $";
    assert!(card.title.starts_with(title), "{card:?}");
    assert!(card.lines[0].contains("owe 1,000 shares"), "{card:?}");
    click(&mut window, Control::MakeDeal);
    tidy(&window);
    picture(&mut window, "short-page");
    assert_eq!(held(&window), -1_000);
    click(&mut window, trade(true));
    assert_eq!(last(&window), Some(SessionOrder::Deal(buy)));
    assert_eq!(held(&window), 0);

    // An offer: first at the least there can be, which nobody takes.
    let page = |window: &Window| match window.chrome.wants_bank().0 {
        Some(BankPage::Offer(_, price)) => price,
        other => panic!("{other:?}"),
    };
    let steps = |window: &Window| -> Vec<Control> {
        let controls = window.chrome.controls().into_iter();
        controls.map(|(control, _)| control).collect()
    };
    let turn = |window: &Window, up: bool| {
        let now = page(window);
        steps(window).into_iter().find(|control| match control {
            Control::TurnTo(BankPage::Offer(_, price)) => (*price > now) == up,
            _ => false,
        })
    };
    let offer = |window: &Window| {
        let asks =
            |control: &Control| matches!(control, Control::AskDeal(Deal::OfferMerger { .. }));
        steps(window)
            .into_iter()
            .find(asks)
            .expect("it can be asked")
    };
    click(&mut window, Control::TurnTo(BankPage::Other(OTHER)));
    let first = steps(&window).into_iter();
    let mut first = first.filter(|one| matches!(one, Control::TurnTo(BankPage::Offer(..))));
    let first = first.next_back().expect("a button for it");
    click(&mut window, first);
    tidy(&window);
    while let Some(less) = turn(&window, false) {
        click(&mut window, less);
        tidy(&window);
    }
    let cash = window.host.session().player().cash;
    let asked = offer(&window);
    click(&mut window, asked);
    tidy(&window);
    let card = window.host.railway().deal.expect("a question");
    assert!(card.title.starts_with("Offer $"), "{card:?}");
    assert_eq!(card.word.as_deref(), Some("Offer"));
    click(&mut window, Control::MakeDeal);
    let title = |window: &Window| {
        let cards = window.host.news(false).cards;
        cards.last().and_then(|card| card.title.clone())
    };
    assert_eq!(
        title(&window).as_deref(),
        Some("Rival & Sons is not for sale")
    );
    assert!(window.chrome.news_sheet().is_some(), "it is told at once");
    assert_eq!(window.host.session().player().cash, cash);
    window.read_on(9_000);
    settle(&mut window, 9_100);
    // The page says when it can be asked again, and offers no button that does nothing.
    let mut t = 9_200;
    let mut click = |window: &mut Window, control: Control| {
        t += 100;
        window.click_control(control, t);
        settle(window, t + 50);
    };
    let again = |control: &Control| matches!(control, Control::AskDeal(_));
    assert!(!steps(&window).iter().any(again), "{:?}", steps(&window));
    tidy(&window);
    click(&mut window, Control::CloseBank);
    // A year later, for the most there can be; more than once if chance is against it.
    for _ in 0..8 {
        let year = window.host.session().month() + 12;
        while window.host.session().month() < year {
            window.host.advance(30);
            window.read_on(12_000);
        }
        click(&mut window, LIST);
        if window.host.railway().companies.is_empty() {
            click(&mut window, LIST);
        }
        click(&mut window, Control::Firm(Some(OTHER)));
        let first = steps(&window).into_iter();
        let mut first = first.filter(|one| matches!(one, Control::TurnTo(BankPage::Offer(..))));
        let first = first.next_back().expect("a button for it");
        click(&mut window, first);
        while let Some(more) = turn(&window, true) {
            click(&mut window, more);
        }
        let asked = offer(&window);
        click(&mut window, asked);
        click(&mut window, Control::MakeDeal);
        window.read_on(12_000);
        if window.host.session().last_vote().expect("a vote").carried {
            break;
        }
        click(&mut window, Control::CloseBank);
    }
    assert_eq!(title(&window).as_deref(), Some("Rival & Sons is yours"));
    let session = window.host.session();
    assert_eq!(session.built_stations().len(), 2);
    assert!(session.others().is_empty());
    let trains = window.host.railway().trains.len();
    assert!(trains >= 1);
    // The page that is still open says so; so does the list, and the pointer on the track.
    assert!(
        rows(&window).iter().any(|row| row[0] == "Yours since"),
        "{:?}",
        rows(&window)
    );
    click(&mut window, Control::CloseBank);
    let listed = window.host.railway().companies;
    assert!(listed.is_empty() || listed[1].about.starts_with("Bought by you in"));
    let note = said_at(&mut window, [1_500.0, Z], 60_000);
    assert_eq!(note[0], "Your track, from before it was yours");
}

/// The player asks for the chair of another company, too soon and then with most of its
/// shares, and the window goes on with what they run then.
#[test]
fn a_chair_is_taken_with_the_mouse() {
    let mut window = opened(game_of(9_000_000, true, 100_000.0));
    let mut t = 200;
    let mut click = |window: &mut Window, control: Control| {
        t += 100;
        window.click_control(control, t);
        settle(window, t + 50);
    };
    let vote = Deal::TakeOver { company: OTHER };
    click(&mut window, LIST);
    click(&mut window, Control::Firm(Some(OTHER)));
    tidy(&window);
    click(&mut window, Control::AskDeal(vote));
    let card = window.host.railway().deal.expect("a question");
    assert_eq!(card.title, "It takes 2,000 of its shares to ask.");
    assert_eq!(card.word, None);
    click(&mut window, Control::LeaveAsking);
    click(&mut window, Control::TurnTo(BankPage::Stock(OTHER)));
    while window.host.session().shares_of(OTHER) <= 10_000 {
        let company = Some(OTHER);
        click(
            &mut window,
            Control::Trade {
                company,
                buys: true,
            },
        );
        if window.chrome.wants_bank().1.is_some() {
            click(&mut window, Control::MakeDeal);
        }
    }
    let held = window.host.session().shares_of(OTHER);
    click(&mut window, Control::TurnTo(BankPage::Other(OTHER)));
    tidy(&window);
    picture(&mut window, "chair-page");
    click(&mut window, Control::AskDeal(vote));
    tidy(&window);
    let card = window.host.railway().deal.expect("a question");
    let title = "Call a vote to become chairman of Rival & Sons?";
    assert_eq!(card.title, title);
    assert!(card.lines[0].starts_with("It takes over 10,000 votes."));
    picture(&mut window, "chair-question");
    click(&mut window, Control::MakeDeal);
    assert_eq!(
        window.host.orders().last().map(|one| one.order.clone()),
        Some(SessionOrder::Deal(vote))
    );
    let cards = window.host.news(false).cards;
    let told = cards.last().expect("a paper");
    let title = told.title.as_deref();
    assert_eq!(title, Some("You are chairman of Rival & Sons"));
    assert!(told.words.contains("were for you"), "{}", told.words);
    let log = window.host.log();
    let asks = "The chairman asks to run the Rival & Sons";
    let asked = log.borrow().events().iter().any(|one| one.words == asks);
    assert!(asked);
    picture(&mut window, "chair-paper");
    window.read_on(90_000);
    settle(&mut window, 90_100);
    window.click_control(Control::CloseBank, 90_200);
    // Its trains are the player's to see to, and the one they left is among the others.
    let session = window.host.session();
    assert_eq!(session.purse().expect("a purse").shares, held);
    assert_eq!(window.host.railway().trains.len(), 1);
    assert_eq!(window.host.railway().stations.len(), 2);
    let rivals = session.rivals();
    let names: Vec<&str> = rivals.iter().map(|one| one.name).collect();
    assert_eq!(names, ["Your First Line"]);
    let note = said_at(&mut window, [1_500.0, Z], 90_300);
    assert!(note[0].starts_with("Your track"), "{note:?}");
    window.click_control(LIST, 90_400);
    settle(&mut window, 90_500);
    let listed = window.host.railway().companies;
    let names: Vec<&str> = listed.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Rival & Sons, yours", "Your First Line"]);
    window.host.advance(200);
    settle(&mut window, 90_600);
    picture(&mut window, "chair-after");
}

/// A window whose player did nothing for years, was warned and then dismissed: where its last
/// news is still open, and when that is.
fn dismissed(session: Session) -> (Window, u64) {
    let long = engine::session::Objective {
        cities: ["Westville".to_string(), "Eastburg".to_string()],
        gold: 1841,
        silver: 1842,
        bronze: 1850,
    };
    let mut session = session.with_objective(long).expect("later");
    let years = SessionOrder::SetHorizon { months: None };
    session.apply(years).expect("as long as the scenario");
    // It borrows what it can, and does nothing with it.
    while session.apply(SessionOrder::Deal(Deal::IssueBond)).is_ok() {}
    let mut window = opened(session);
    let mut warned = false;
    let mut t = 1_000;
    while window.host.session().company_lost().is_none() {
        // To the end of the month, or to the next news.
        window.host.advance(50);
        t += 100;
        settle(&mut window, t);
        if window.chrome.news_sheet().is_some() {
            warned |= last_title(&window).starts_with("Your shareholders are angry");
            if window.host.session().company_lost().is_none() {
                window.read_on(t + 10);
            }
        }
        assert!(!window.host.session().finished(), "never");
    }
    assert!(warned);
    (window, t)
}

fn last_title(window: &Window) -> String {
    let cards = window.host.news(false).cards;
    let card = cards.last().expect("a card").clone();
    card.title.unwrap_or(card.words)
}

/// A player who does nothing for years is warned and then dismissed: each is told in a card,
/// and what the scenario came to after that. Shares can still be sold, and nothing is built.
#[test]
fn an_idle_player_is_warned_and_dismissed() {
    let (mut window, t) = dismissed(game(false, 100_000.0));
    assert_eq!(last_title(&window), "Your shareholders dismiss you");
    assert!(window.chrome.news_sheet().is_some() && !window.chrome.result_open());
    window.read_on(t + 100);
    settle(&mut window, t + 200);
    assert!(!window.chrome.result_open(), "the scenario goes on");
    let next = window.host.guide().next;
    assert!(next.starts_with("You run no company any more"), "{next}");
    let sell = Deal::SellShares(1_000);
    window.click_control(Control::Bank(BankPage::Exchange), t + 400);
    settle(&mut window, t + 450);
    let trade = |buys: bool| Control::Trade {
        company: None,
        buys,
    };
    window.click_control(trade(true), t + 500);
    settle(&mut window, t + 550);
    let card = window.host.railway().deal.expect("why not");
    assert_eq!(card.title, "You have no company any more.");
    assert_eq!(card.word, None);
    window.click_control(Control::LeaveAsking, t + 600);
    window.click_control(trade(false), t + 700);
    settle(&mut window, t + 750);
    let last = window.host.orders().last().expect("an order");
    assert_eq!(last.order, SessionOrder::Deal(sell));
    picture(&mut window, "alone-market");
    // What is open to them stands where their company's page was, with the way to each.
    window.click_control(Control::Bank(BankPage::Company), t + 800);
    settle(&mut window, t + 850);
    tidy(&window);
    let view = window.host.railway().bank.expect("the page");
    assert_eq!(view.title, "You run no company");
    assert!(window.chrome.rect_of(Control::Found).is_none(), "too poor");
    picture(&mut window, "alone-poor");
}

/// Who has more left founds another company from there, and plays on.
#[test]
fn a_dismissed_player_founds_another_with_the_mouse() {
    let (mut window, t) = dismissed(game_of(400_000, false, 100_000.0));
    window.read_on(t + 100);
    settle(&mut window, t + 200);
    window.click_control(Control::Bank(BankPage::Company), t + 800);
    settle(&mut window, t + 850);
    tidy(&window);
    picture(&mut window, "alone");
    window.click_control(Control::Found, t + 900);
    settle(&mut window, t + 950);
    assert!(window.chrome.holds_the_clock());
    picture(&mut window, "alone-founding");
    // They have less than the first time, and so do those who know them.
    window.click_control(Control::OwnMoney(0), t + 960);
    settle(&mut window, t + 970);
    window.click_control(Control::FoundNow, t + 980);
    settle(&mut window, t + 1_000);
    assert!(window.host.session().company_lost().is_none());
    let last = window.host.orders().last().expect("an order");
    assert!(matches!(last.order, SessionOrder::FoundCompany { .. }));
    window.click_control(Control::Bank(BankPage::Company), t + 1_100);
    settle(&mut window, t + 1_150);
    let view = window.host.railway().bank.expect("the page");
    assert_ne!(view.title, "You run no company");
    picture(&mut window, "founded-again");
}

#[test]
fn a_company_that_fails_is_told_of_and_stays_on_the_list() {
    let minutes = 1836 * 12 * MONTH_MINUTES;
    let mut books = Finance::founded(OTHER, 1836, minutes, &Founding::of(100_000));
    books.set_balance(Ledger::Cash, -50_000_000.0);
    books.bankruptcy_year = 1_839;
    let rivals = kit::Rivals {
        player_company: 1,
        companies: vec![Company {
            id: OTHER,
            name: "Rival & Sons".to_string(),
            books,
            chairman: None,
            leans: 0.0,
        }],
        ..kit::Rivals::default()
    };
    let mut railway = railway();
    railway.buildings.clear();
    railway.trains.clear();
    let engine = LocomotivePrice {
        name: "Planet Loco".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    let opening = Opening {
        railway: false,
        cash: 100_000,
        company: None,
        bars: Bars::default(),
    };
    let mut session = plain_start()
        .with_prices(Prices::new(50_000.0, vec![engine]))
        .and_then(|session| session.with_freight(ore()))
        .and_then(Session::with_trains)
        .and_then(Session::with_events)
        .and_then(|session| session.with_money(opening))
        .and_then(|session| {
            session.with_railways(Railways {
                others: vec![railway],
                ..Railways::default()
            })
        })
        .and_then(|session| session.with_rivals(Rivals::new(rivals).expect("one is there")))
        .expect("a game with a rival");
    while session.rivals()[0].ended.is_none() {
        session.step();
        assert!(!session.finished(), "it never ends");
    }
    let mut window = over(session);
    settle(&mut window, 60);
    let cards = window.host.news(false).cards;
    let card = cards.last().expect("it is told");
    assert_eq!(card.title.as_deref(), Some("Rival & Sons is no more"));
    assert!(card.words.contains("its creditors wind it up"));
    assert!(card.words.contains("stands idle"), "{}", card.words);
    window.read_on(100);
    window.click_control(LIST, 400);
    settle(&mut window, 460);
    let about = window.host.railway().companies[1].about.clone();
    assert!(about.starts_with("Wound up in December"), "{about}");
    window.click_control(Control::Firm(Some(OTHER)), 500);
    settle(&mut window, 560);
    tidy(&window);
    let words = window.host.railway().bank.expect("a page").words.join(" ");
    assert!(words.contains("20 miles of track"), "{words}");
    let track = said_at(&mut window, [1_500.0, Z], 700);
    assert!(track.is_empty() || track[2].starts_with("Wound up in December"));
}

/// The shared map without an objective, whose last date would end the game first.
fn plain_start() -> Session {
    use engine::company::{CompanyRules, CompetitorPolicy};
    use engine::session::SessionRules;
    let rules = SessionRules {
        ticks_per_month: 50,
        months: 240,
        seed: 1,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let world = session().world().clone();
    Session::from_map(world, 1840, rules).expect("a map start")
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

#[test]
fn the_companies_of_a_map_are_shown_with_its_art() {
    let dir = std::env::temp_dir().join(format!("rt3play-rivals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let map = "East Coast, USA";
    let Some(mut window) = Installed::open_map(&dir, map, (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping the companies of a map");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    let first = window.host.news(false).cards[0].words.clone();
    assert!(first.contains("Their trains run beside yours"), "{first}");
    dump(&mut window, "1-start");
    window.read_on(100);
    window.click_control(Control::Clock { paused: false }, 200);
    let mut t_ms = 200;
    for _ in 0..600 {
        t_ms += 100;
        window.poll(&pointer(None, false, 0.0, t_ms));
    }
    window.click_control(Control::Clock { paused: true }, t_ms);
    t_ms += 100;
    window.click_control(LIST, t_ms);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "2-list");
    let listed = window.host.railway().companies;
    assert_eq!(listed.len(), 3);
    let id = listed[1].id.expect("another's");
    t_ms += 200;
    window.click_control(Control::Firm(Some(id)), t_ms);
    settle(&mut window, t_ms + 60);
    tidy(&window);
    dump(&mut window, "3-page");
    t_ms += 200;
    window.click_control(Control::FindCompany(id), t_ms);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "4-there");
    // One of its trains from near, and what the pointer says of it.
    let head = {
        let trains = window.host.session().rivals_trains();
        let trip = trains[0].1.drawn.expect("it runs");
        let [x, z, _] = trip.movement.position().1;
        [x, z]
    };
    while window.host.view().zoom_level() != ZoomLevel::Detail {
        window.host.move_camera(Camera::ZoomIn);
    }
    window.host.look_at(head);
    t_ms += 200;
    settle(&mut window, t_ms);
    let spot = pixel_in(&window, head);
    window.poll(&pointer(Some(spot), false, 0.0, t_ms + 100));
    let note = window.host.tool_panel().note;
    dump(&mut window, "5-train");
    assert!(note[0].starts_with("A train of "), "{note:?}");
    // Saved and opened again, they are where they were.
    let trains = |window: &Window| {
        let trains = window.host.session().rivals_trains();
        let at = trains.iter().map(|(id, train)| {
            let trip = train.trip.expect("a trip");
            (*id, trip.movement.distance.to_bits())
        });
        at.collect::<Vec<_>>()
    };
    let before = trains(&window);
    window.host.save().expect("saved");
    drop(window);
    let again = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    assert_eq!(trains(&again), before);
    let _ = std::fs::remove_dir_all(&dir);
}

/// *Britain*, where two chairmen found companies in the first year: the paper that tells of
/// it, the line on the map, the list of companies, the page of the new one, and
/// what the pointer says of its track and station; and a line that is opened later is told in
/// the corner. Saved and opened again, all of it stands.
#[test]
fn a_company_that_is_founded_is_told_of_and_shown() {
    let dir = std::env::temp_dir().join(format!("rt3play-founded-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let Some(window) = Installed::open_map(&dir, "Britain", (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping the founding of a company");
        return;
    };
    // When the first is founded, and when a line is opened after that.
    let mut ahead = window.host.session().clone();
    let told = |session: &Session, wanted: fn(&CompanyNews) -> bool| {
        let news = session.news().iter();
        news.filter(|said| matches!(&said.voice, Voice::Company(news) if wanted(news)))
            .count()
    };
    let founded = |news: &CompanyNews| matches!(news, CompanyNews::Founded { .. });
    let opened = |news: &CompanyNews| matches!(news, CompanyNews::Opened { .. });
    let until = |ahead: &mut Session, wanted: fn(&CompanyNews) -> bool| {
        while told(ahead, wanted) == 0 {
            if let Some(event) = ahead.asked().map(|asked| asked.event.id) {
                let answer = SessionOrder::AnswerChoice { event, answer: 1 };
                ahead.apply(answer).expect("an answer");
            }
            ahead.step();
            assert!(ahead.tick() < 1_000, "nobody does");
        }
        ahead.tick()
    };
    let first = until(&mut ahead, founded);
    let later = until(&mut ahead, opened);
    drop(window);
    let step = |ticks: u64| {
        let made = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
            checkpoint: dir.join("session.json"),
            log: dir.join("orders.jsonl"),
            path: std::env::var_os("RT3_HOME").map(PathBuf::from),
            json: false,
            action: rt3ctl::session_cmd::Action::Step { ticks },
        });
        let good = std::process::ExitCode::SUCCESS;
        assert_eq!(format!("{made:?}"), format!("{good:?}"));
    };
    let run = |window: &mut Window, tick: u64, from_ms: u64| {
        let mut t_ms = from_ms;
        window.click_control(Control::Clock { paused: false }, t_ms);
        while window.host.session().tick() < tick {
            t_ms += 100;
            window.poll(&pointer(None, false, 0.0, t_ms));
            assert!(t_ms < from_ms + 60_000, "the clock stands");
        }
        t_ms
    };
    step(first - 2);
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    settle(&mut window, 100);
    assert!(window.host.session().others().is_empty());
    let t_ms = run(&mut window, first, 200);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "f1-founded");
    let cards = window.host.news(false).cards;
    let card = cards.last().expect("it is told");
    let title = card.title.clone().expect("a headline");
    assert!(title.ends_with(" founds a company"), "{title}");
    assert!(!title.contains("Unassigned"), "{title}");
    let one = window.host.session().rivals()[0].name.to_string();
    assert!(card.words.contains(&one), "{}", card.words);
    assert!(window.chrome.news_sheet().is_some(), "it is shown at once");
    window.read_on(t_ms + 200);
    let mut t_ms = t_ms + 1_000;
    window.click_control(Control::Clock { paused: true }, t_ms);
    t_ms += 200;
    window.click_control(LIST, t_ms);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "f2-list");
    let id = window.host.railway().companies[1].id.expect("another's");
    t_ms += 200;
    window.click_control(Control::Firm(Some(id)), t_ms);
    settle(&mut window, t_ms + 60);
    tidy(&window);
    dump(&mut window, "f3-page");
    t_ms += 200;
    window.click_control(Control::FindCompany(id), t_ms);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "f4-there");
    // Its track is on the map of the routes, and the pointer knows it and its station.
    assert!(!window.host.railway().others.is_empty());
    let (station, name) = {
        let session = window.host.session();
        // The second one: over the first the pointer is on an industry too, which comes first.
        let building = &session.others()[0].buildings[1];
        (building.at, building.name.clone())
    };
    window.host.look_at(station);
    settle(&mut window, t_ms + 100);
    // By its place in the 3D view: this one stands on high ground.
    let spot = pixel_in(&window, station);
    window.poll(&pointer(Some(spot), false, 0.0, t_ms + 200));
    let note = window.host.tool_panel().note;
    assert_eq!(note[..2], [name, format!("Owned by {one}")]);
    // So it does the service tower on the line.
    let (tower, name) = {
        let theirs = &window.host.session().others()[0].buildings;
        let tower = theirs.iter().find(|one| one.service == Service::Tower);
        let tower = tower.expect("a tower");
        (tower.at, tower.name.clone())
    };
    window.host.look_at(tower);
    settle(&mut window, t_ms + 220);
    dump(&mut window, "f4b-tower");
    let spot = pixel_in(&window, tower);
    window.poll(&pointer(Some(spot), false, 0.0, t_ms + 300));
    let note = window.host.tool_panel().note;
    assert_eq!(note[..2], [name, format!("Owned by {one}")]);
    let middle = {
        let lines = window.host.session().others()[0].lines.iter();
        let line = lines
            .max_by_key(|line| line.points().len())
            .expect("a line");
        // Away from its shed and tower, which are near the middle.
        line.points()[line.points().len() / 4]
    };
    window.host.look_at(middle);
    settle(&mut window, t_ms + 400);
    // Project the exact point on the new route into the 3D view.
    let spot = pixel_in(&window, middle);
    window.poll(&pointer(Some(spot), false, 0.0, t_ms + 500));
    let note = window.host.tool_panel().note;
    assert_eq!(
        note.first(),
        Some(&format!("The track of {one}")),
        "{note:?}"
    );
    dump(&mut window, "f5-track");
    // The next line is told in the corner, and the clock runs on.
    window.host.save().expect("saved");
    drop(window);
    step(later - first - 2 - 40);
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    let count = window.host.session().others().len();
    let ticks = window.host.session().tick();
    drop(window);
    step((later - 2).saturating_sub(ticks));
    window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    settle(&mut window, 100);
    let t_ms = run(&mut window, later, 200);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "f6-opened");
    assert!(window.host.session().others().len() >= count);
    let cards = window.host.news(false).cards;
    let said = &cards.last().expect("it is told").words;
    assert!(said.contains(" opens a line from "), "{said}");
    assert!(window.chrome.news_sheet().is_none(), "it stops nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The medals that compare the player with everybody else are judged where rivals found
/// companies (#431), and what they ask is said before the game: whole, in the briefing.
#[test]
fn medals_that_ask_about_the_others_are_judged_and_said() {
    let dir = std::env::temp_dir().join(format!("rt3play-others-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for (map, asked, hint) in [
        ("Britain", "no other company", true),
        ("Germantown", "no other company", true),
        (
            "Third Republic",
            "the highest fortune of all players",
            false,
        ),
    ] {
        let Some(mut window) = Installed::open_map(&dir, map, (WIDTH, HEIGHT), true) else {
            eprintln!("RT3_HOME unset; skipping the medals about others");
            return;
        };
        let goal = window.host.goal().expect("a goal");
        assert_eq!(goal.medals.len(), 3, "{map}: {goal:?}");
        assert!(goal.medals[0].contains(asked), "{map}: {:?}", goal.medals);
        assert_eq!(goal.unjudged.is_some(), hint, "{map}: {goal:?}");
        assert!(window.chrome.briefing_open());
        settle(&mut window, 60);
        dump(&mut window, &format!("m-{map}"));
        let state = window.host.chrome_state(true);
        assert!(
            window.chrome.briefing_spare(&state) >= 0,
            "{map}: a line is cut"
        );
        window.click_control(Control::Start, 100);
        window.read_on(200);
        settle(&mut window, 300);
        dump(&mut window, &format!("n-{map}"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The seats of *Third Republic* name nobody. The original draws who sits there from the
/// characters that its map checks, and so does the window: each founder has a name of their
/// own, from that list, and the same one whenever the game is opened.
#[test]
fn a_seat_without_a_name_gets_one_from_the_maps_own_list() {
    let founders = |name: &str| {
        let dir = std::env::temp_dir().join(format!("rt3play-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let window = Installed::open_map(&dir, "Third Republic", (WIDTH, HEIGHT), true);
        let mut window = window?;
        for _ in 0..60 {
            while window.host.session().asked().is_some() {
                window.host.answer(1).expect("an answer");
            }
            window.host.advance(6);
        }
        let cards = window.host.news(false).cards;
        let titles = cards.iter().filter_map(|card| card.title.as_deref());
        let who = titles.filter_map(|title| title.strip_suffix(" founds a company"));
        let who = who.map(str::to_string).collect::<Vec<_>>();
        let _ = std::fs::remove_dir_all(&dir);
        Some(who)
    };
    let Some(who) = founders("names-1") else {
        eprintln!("RT3_HOME unset; skipping the names of the founders");
        return;
    };
    assert!(who.len() > 1, "{who:?}");
    let checked = [
        "Isambard Kingdom Brunel",
        "Henckel von Donnersmarck",
        "Adolph von Hansemann",
        "George Platner",
        "George Hudson",
        "Napoleon III",
        "Clement Attlee",
    ];
    for (nth, one) in who.iter().enumerate() {
        assert!(checked.contains(&one.as_str()), "{one}");
        assert!(!who[..nth].contains(one), "{who:?}");
    }
    assert_eq!(founders("names-2"), Some(who));
}

/// Some maps do not forgive that the player runs no company (#754). Where it is looked at as a
/// year begins, the scenario is lost at the turn of the year that took the company; where each
/// month, the window says so for the month that is left.
#[test]
fn where_a_map_asks_for_a_company_the_window_says_when_it_is_lost() {
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the maps that ask for a company");
        return;
    };
    let dismissed = |map: &str| {
        let begun = rt3ctl::session_cmd::new_map_session(&home, map, 1_200, 7, true);
        let mut session = begun.expect("a game");
        while session.company_lost().is_none() {
            session.step_ticks(1);
            // The clock stands still before a question.
            if let Some(event) = session.asked().map(|asked| asked.event.id) {
                let answer = SessionOrder::AnswerChoice { event, answer: 1 };
                session.apply(answer).expect("answered");
            }
            assert!(
                session.month() < 240,
                "{map}: nobody dismisses who does nothing"
            );
        }
        session
    };
    let pending = engine::session::Outcome::Pending;
    let session = dismissed("California Island");
    assert!(session.outcome().describe().starts_with("lost in January"));

    let mut session = dismissed("Orient Express");
    assert_eq!(session.outcome(), pending);
    let next = opened(session.clone()).host.guide().next;
    let words = "Without one this map is lost as this month ends.";
    assert!(next.ends_with(words), "{next}");
    let month = session.month();
    while session.outcome() == pending {
        session.step_ticks(1);
        assert!(session.month() <= month + 1, "not lost");
    }
}
