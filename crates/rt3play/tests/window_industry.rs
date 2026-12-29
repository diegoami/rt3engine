//! Industry in the window (#393), by mouse at 800 × 600: what the pointer is on,
//! a purchase and a sale after a question, and a new one chosen from the station
//! pane's list and placed. Over an authored map, and over *Germantown* with the
//! installation's art; that test skips itself without `RT3_HOME`.

mod common;
use client_core::scene::Item;
use client_core::Tool;
use common::*;
use engine::freight::{Class, Land, Plan, Settlement, Town, Trait, TOWNS_VERSION};
use engine::industry::{IndustryRules, IndustryType, BUILT_WORKS_BASE};
use engine::prices::Prices;
use engine::session::StationSize;
use engine::session::{Session, SessionOrder};
use engine::track::distance;
use rt3play::chrome::{Control, List, Rect};
use rt3play::railway::WorksPage;
use rt3play::{HostKey, Poll};

/// The pit by Westville, the first building of the map.
const PIT: usize = 0;
const PIT_AT: [f64; 2] = [1_000.0, 1_450.0];
/// Open ground by the pit.
const FREE: [f64; 2] = [1_250.0, 1_200.0];

fn kinds() -> IndustryRules {
    let kind = |name: &str, base: i64, can_build| IndustryType {
        name: name.to_string(),
        label: name.to_string(),
        cost: base,
        base,
        upgrade: None,
        first_year: 1800,
        offered: true,
        can_build,
        can_buy: true,
        model: name.to_string(),
        half: [60.0, 60.0],
    };
    IndustryRules {
        types: vec![kind("Pit", 200_000, false), kind("Forge", 400_000, true)],
        ..IndustryRules::default()
    }
}

/// A game with costs, whose company has `cash` to begin with.
fn game(cash: f64, rules: IndustryRules) -> Window {
    let plain = session();
    let mut own = *plain.rules();
    own.company.initial_cash = cash;
    let places = plain.places().to_vec();
    let session = Session::from_map(plain.world().clone(), 1840, own)
        .and_then(|one| one.with_places(places))
        .and_then(|one| one.with_objective(plain.objective().expect("one").clone()))
        .and_then(|one| one.with_prices(Prices::new(50_000.0, Vec::new())))
        .and_then(|one| one.with_freight(ore()))
        .and_then(|one| one.with_industry(rules))
        .expect("a map start");
    let mut window = over(session);
    window.click_control(Control::Start, 50);
    window
}

/// What the pit's town builds by: it wants nothing, so the pit goes in time.
fn wants_nothing(seed: u64) -> Plan {
    let size = 40;
    let of = |class| Trait {
        class,
        at_shore: false,
        first_year: 1800,
        allowed: true,
        most: 9,
        weights: [0; 5],
    };
    let town = Town {
        id: 0,
        name: "Westville".to_string(),
        region: false,
        x: 10.0,
        z: 15.0,
        reach: 8.0,
        size: 100.0,
        style: 0,
        industries: vec![(PIT, 1.0)],
    };
    Plan {
        land: Land {
            cols: size,
            rows: size,
            heights: vec![10.0; size * size],
            classes: vec![0; size * size],
        },
        rules: Settlement {
            towns: vec![town],
            owners: vec![0; 100],
            traits: vec![of(Class::Industry), of(Class::Other), of(Class::Industry)],
            models: Vec::new(),
            economy: 2,
            density: 0.0,
            year: 1840,
            campaign: false,
        },
        sizes: vec![100.0],
        growth: [0.0; 5],
        slow: false,
        moneyless: false,
        fixed: 0,
        seed,
    }
}

/// [`game`], whose town takes the pit down within its months, with the map's news.
fn closing() -> Window {
    let mut all = (0..40).map(closing_by);
    let goes = |window: &Window| last_tick(window.host.session()).is_some();
    all.find(goes).expect("a seed by which the pit goes")
}

fn closing_by(seed: u64) -> Window {
    let mut opening = ore();
    opening.freight.plan_towns(wants_nothing(seed));
    let plain = session();
    let mut own = *plain.rules();
    own.company.initial_cash = 100_000_000.0;
    let session = Session::from_map(plain.world().clone(), 1840, own)
        .and_then(|one| one.with_places(plain.places().to_vec()))
        .and_then(|one| one.with_objective(plain.objective().expect("one").clone()))
        .and_then(|one| one.with_prices(Prices::new(50_000.0, Vec::new())))
        .and_then(|one| one.with_freight(opening))
        .and_then(|one| one.with_towns_of(TOWNS_VERSION))
        .and_then(|one| one.with_industry(kinds()))
        .and_then(Session::with_events)
        .expect("a map start");
    let mut window = over(session);
    window.click_control(Control::Start, 50);
    window
}

/// The tick at whose end the pit is gone, if it goes.
fn last_tick(session: &Session) -> Option<u64> {
    let mut ahead = session.clone();
    while ahead.industry(PIT).is_some() {
        if ahead.finished() {
            return None;
        }
        ahead.step();
    }
    Some(ahead.tick())
}

/// Steps to a tick, past all that is said on the way.
fn go_to(window: &mut Window, tick: u64) {
    while window.host.session().tick() < tick {
        let left = tick - window.host.session().tick();
        window.host.advance(left);
    }
}

/// An industry that its town takes down leaves the picture, the list, the radar and the
/// sheet with the month, though no building came (#494).
#[test]
fn an_industry_that_closes_is_gone_from_the_window_at_once() {
    let mut window = closing();
    let end = last_tick(window.host.session()).expect("it goes");
    go_to(&mut window, end - 1);
    let at = pixel(&mut window, PIT_AT);
    window.poll(&pointer(Some(at), false, 0.0, 90));
    assert_eq!(window.host.pointed_industry(), Some(PIT));
    window.click(at, 100);
    settle(&mut window, 200);
    // The list is read as if it were open; in the window it takes the sheet's place.
    window.host.read_market(true);
    let drawn = |window: &Window| {
        let scene = window.host.scene();
        let mut all = scene.items.iter();
        let pit = BUILT_WORKS_BASE + PIT;
        all.any(|one| matches!(one, Item::Footprint { slot, .. } if *slot == pit))
    };
    assert_eq!(card(&window).title, "Pit near Westville");
    assert!(drawn(&window));
    assert_eq!(window.host.industry_place(PIT), Some(PIT_AT));
    assert!(window
        .host
        .railway()
        .for_sale
        .iter()
        .any(|row| row.works == PIT));
    assert_eq!(window.host.chrome_state(true).works.len(), 1);
    let there = window
        .host
        .session()
        .freight()
        .unwrap()
        .map()
        .buildings
        .len();

    window.host.advance(1);
    let session = window.host.session();
    let now = session.freight().unwrap().map().buildings.len();
    assert_eq!(now, there, "nothing came in its place");
    assert!(session.industry(PIT).is_none());
    assert!(!drawn(&window));
    assert_eq!(window.host.industry_place(PIT), None);
    assert!(window.host.railway().works.is_none(), "its sheet");
    assert!(window.host.railway().for_sale.is_empty());
    assert!(window.host.chrome_state(true).works.is_empty());
    window.poll(&pointer(Some(at), false, 0.0, 300));
    assert_eq!(window.host.pointed_industry(), None);
    assert!(window.host.tool_panel().note.is_empty());
    // No station of the player's is there: nothing is said.
    assert!(window.host.news(false).cards.is_empty());
}

/// Where a station of the player's reaches it, the news says so in a line that asks nothing,
/// and the game is the same to the digest.
#[test]
fn the_news_says_that_an_industry_you_serve_has_closed() {
    let mut window = closing();
    let build = SessionOrder::BuildStation {
        at: [PIT_AT[0] + 200.0, PIT_AT[1]],
        heading: 0.0,
    };
    let mut session = window.host.session().clone();
    session.apply(build).expect("built");
    let digest_after = |mut session: Session, tick| {
        session.step_ticks(tick);
        session.state_digest()
    };
    let end = last_tick(&session).expect("it goes");
    let expected = digest_after(session.clone(), end);
    window = over(session);
    go_to(&mut window, end - 1);
    assert!(window.host.news(false).cards.is_empty());
    window.host.advance(1);
    let news = window.host.news(false);
    let [card] = news.cards.as_slice() else {
        panic!("{:?}", news.cards);
    };
    assert_eq!(card.words, "The pit near Westville has closed.");
    assert_eq!(card.kind, rt3play::news::Kind::Message);
    assert!(!news.asks);
    settle(&mut window, 100);
    assert_eq!(window.host.session().state_digest(), expected);
}

fn grouped(thousands: i64) -> String {
    match thousands / 1_000 {
        0 => format!("{thousands}"),
        whole => format!("{whole},{:03}", thousands % 1_000),
    }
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

fn card(window: &Window) -> rt3play::railway::IndustryCard {
    let railway = window.host.railway();
    railway.site.or(railway.works).expect("a sheet")
}

#[test]
fn pointing_at_an_industry_says_what_it_is_and_what_it_costs() {
    let mut window = game(1_000_000.0, kinds());
    window.host.advance(50 * 12);
    let at = pixel(&mut window, PIT_AT);
    window.poll(&pointer(Some(at), false, 0.0, 100));
    let note = window.host.tool_panel().note;
    let one = window.host.session().industry(PIT).expect("the pit");
    assert_eq!(note[0], "Pit");
    assert_eq!(note[1], "Makes ore");
    assert!(note[2].starts_with("Last year it earned $"), "{note:?}");
    let price = grouped(one.price.expect("for sale") / 1_000);
    assert_eq!(note[3], format!("Nobody owns it; for sale at ${price}K"));
    let rect = window
        .chrome
        .pointer_note_rect()
        .expect("beside the pointer");
    within(&window, rect);
    let with = window.frame();
    let aside = pixel_in(&window, FREE);
    window.poll(&pointer(Some(aside), false, 0.0, 200));
    assert!(window.host.tool_panel().note.is_empty());
    assert_ne!(window.frame().rgba, with.rgba);
    // Another tool is about something else.
    window.click_control(Control::Tool(Tool::Track), 300);
    window.poll(&pointer(Some(at), false, 0.0, 400));
    assert!(window.host.tool_panel().note.is_empty());
}

#[test]
fn an_industry_is_bought_and_sold_after_a_question_each() {
    let mut window = game(10_000_000.0, kinds());
    window.host.advance(50 * 12);
    let at = pixel(&mut window, PIT_AT);
    window.click(at, 100);
    settle(&mut window, 200);
    within(&window, window.chrome.industry_rect().expect("the sheet"));
    let sheet = card(&window);
    assert_eq!(sheet.title, "Pit near Westville");
    assert_eq!(sheet.deal.as_deref(), Some("Buy"));
    window.click_control(Control::Deal, 300);
    settle(&mut window, 400);
    within(
        &window,
        window.chrome.industry_rect().expect("the question"),
    );
    let price = window.host.session().check_buy_industry(PIT).unwrap();
    let left = 10_000_000 - price;
    let asked = card(&window).question;
    assert_eq!(asked[0], "Buy the pit?");
    let money = format!(
        "It costs ${}K. You have $10,000K, and then ${}K.",
        grouped(price / 1_000),
        grouped(left / 1_000)
    );
    assert_eq!(asked[1], money);
    // Not now goes back to the sheet, and closes that.
    window.click_control(Control::LeaveDeal, 500);
    settle(&mut window, 550);
    assert!(has(&window, Control::Deal));
    window.click_control(Control::LeaveDeal, 600);
    settle(&mut window, 650);
    assert!(window.chrome.industry_rect().is_none());
    assert_eq!(window.host.orders().len(), 0, "asked, and not bought");

    window.click(at, 1_000);
    window.click_control(Control::Deal, 1_100);
    window.click_control(Control::DealNow, 1_200);
    settle(&mut window, 1_300);
    let buy = SessionOrder::BuyIndustry { works: PIT };
    assert_eq!(window.host.orders()[0].order, buy);
    assert_eq!(window.host.session().player().cash, left as f64);
    assert_eq!(window.chrome.banner(), Some("It is yours"));
    let sheet = card(&window);
    assert_eq!(sheet.deal.as_deref(), Some("Sell"));
    window.click_control(Control::Deal, 1_400);
    window.click_control(Control::DealNow, 1_500);
    settle(&mut window, 1_600);
    let session = window.host.session();
    assert_eq!(session.player().cash, (left + price / 2) as f64);
    assert_eq!(session.industries_owned(), 0);
}

/// What is for sale has a coin on the map and a row in a list, which leads to it (#416).
#[test]
fn what_is_for_sale_is_listed_and_has_a_coin_on_the_map() {
    const PAYABLE: [u8; 3] = [255, 214, 92];
    const DEAR: [u8; 3] = [150, 132, 88];
    const OWN: [u8; 3] = [132, 226, 150];
    let coins = |window: &mut Window, colour| {
        let world = window.chrome.viewport();
        count(&window.frame(), world, colour)
    };
    let market = Control::List(List::Industry);
    let mut window = game(10_000_000.0, kinds());
    window.host.advance(50 * 12);
    pixel(&mut window, PIT_AT);
    settle(&mut window, 100);
    assert!(coins(&mut window, PAYABLE) > 40);
    assert!(window.host.railway().for_sale.is_empty(), "read when open");
    let digest = window.host.session().state_digest();
    window.click_control(market, 200);
    settle(&mut window, 300);
    let rows = window.host.railway().for_sale;
    let price = window.host.session().check_buy_industry(PIT).unwrap();
    assert_eq!(rows[0].works, PIT);
    let name = format!("Pit near Westville: ${}K", grouped(price / 1_000));
    assert_eq!(rows[0].name, name);
    assert!(rows[0].about.starts_with("Makes ore; earned $"), "{rows:?}");
    let marks = window.host.chrome_state(true).works;
    assert_eq!(marks.len(), rows.len(), "on the radar");
    within(&window, rect_of(&window.chrome, Control::Works(PIT)));

    // A click on the coin, which hangs over the pit, is one on the pit.
    let frame = window.frame();
    let v = window.chrome.viewport();
    let mut pixels = (v.y..v.bottom()).flat_map(|y| (0..v.w).map(move |x| (x as u32, y as u32)));
    let coin = pixels.find(|(x, y)| frame.pixel(*x, *y) == PAYABLE);
    let (x, y) = coin.expect("a coin");
    window.click((x as f32, y as f32 + 1.0), 310);
    assert_eq!(card(&window).title, "Pit near Westville");
    window.click_control(Control::LeaveDeal, 360);

    // A click on the row goes there: the pit stands beside its sheet.
    window.host.look_at([3_000.0, 3_000.0]);
    window.click_control(Control::Works(PIT), 400);
    settle(&mut window, 500);
    let sheet = window.chrome.industry_rect().expect("the sheet");
    assert_eq!(card(&window).title, "Pit near Westville");
    let (x, y) = pixel_in(&window, PIT_AT);
    assert!(!sheet.contains(f64::from(x), f64::from(y)));
    assert_eq!(window.chrome.control_at(f64::from(x), f64::from(y)), None);
    assert_eq!(window.host.session().state_digest(), digest);
    window.click_control(Control::Deal, 600);
    window.click_control(Control::DealNow, 700);
    window.click_control(Control::LeaveDeal, 800);
    settle(&mut window, 900);
    let rows = window.host.railway().for_sale;
    assert!(rows.iter().all(|row| row.works != PIT), "{rows:?}");
    assert!(coins(&mut window, OWN) > 40, "it is yours");
    // It is no part of the world: another tool has none.
    window.click_control(Control::Tool(Tool::Track), 1_000);
    settle(&mut window, 1_100);
    assert_eq!(coins(&mut window, OWN), 0);

    // What is too dear says so, and has a darker coin.
    let mut window = game(100_000.0, kinds());
    pixel(&mut window, PIT_AT);
    window.click_control(market, 200);
    settle(&mut window, 300);
    let rows = window.host.railway().for_sale;
    assert!(rows[0].name.ends_with("; more than you have"), "{rows:?}");
    assert!(coins(&mut window, DEAR) > 40);
    assert_eq!(coins(&mut window, PAYABLE), 0);

    // Where nobody may buy there is neither.
    let barred = IndustryRules {
        bars_buying: true,
        ..kinds()
    };
    let mut window = game(10_000_000.0, barred);
    pixel(&mut window, PIT_AT);
    settle(&mut window, 100);
    assert!(!has(&window, market));
    assert_eq!(coins(&mut window, PAYABLE), 0);
}

/// What the company owns is a page of the same list, which opens first once there is any
/// (#676): what each is worth and earned, and what all come to.
#[test]
fn ones_own_industries_are_listed_with_what_they_come_to() {
    let list = Control::List(List::Industry);
    let mut window = game(10_000_000.0, kinds());
    window.host.advance(50 * 12);
    window.click_control(list, 100);
    settle(&mut window, 150);
    // Nothing is owned: what is for sale shows, and the other page says that there is none.
    window.click_control(Control::Works(PIT), 200);
    window.click_control(Control::LeaveDeal, 250);
    window.click_control(Control::OwnWorks(WorksPage::Own), 300);
    settle(&mut window, 350);
    assert!(!has(&window, Control::Works(PIT)));
    assert_eq!(window.host.railway().own_works.count, 0);

    window.click_control(Control::OwnWorks(WorksPage::ForSale), 360);
    window.click_control(Control::Works(PIT), 370);
    window.click_control(Control::Deal, 380);
    window.click_control(Control::DealNow, 390);
    window.click_control(Control::LeaveDeal, 395);
    window.host.advance(50 * 14);
    window.click_control(Control::Tool(Tool::Select), 400);
    settle(&mut window, 450);
    let closed = window.host.railway().own_works;
    assert_eq!(
        (closed.count, closed.rows.len()),
        (1, 0),
        "read when it is open"
    );
    let digest = window.host.session().state_digest();
    // One click.
    window.click_control(list, 500);
    settle(&mut window, 550);
    let mine = window.host.railway().own_works;
    let session = window.host.session();
    let worth = session.industry_worth(PIT).expect("it is owned");
    let one = session.industry(PIT).expect("the pit");
    let worth = format!("worth ${}K", grouped(worth / 1_000));
    assert_eq!(mine.rows.len(), 1);
    assert_eq!(mine.rows[0].name, format!("Pit near Westville: {worth}"));
    assert_eq!(mine.worth, worth);
    assert_eq!(mine.rows[0].about, mine.earned, "one is all there is");
    assert!(one.last_year() > 0.0);
    assert!(mine.earned.starts_with("earned $"), "{mine:?}");
    assert!(mine.earned.ends_with(" last"), "{mine:?}");
    // The two pages stand beside each other over the rows, and the row leads there.
    within(
        &window,
        rect_of(&window.chrome, Control::OwnWorks(WorksPage::Own)),
    );
    within(
        &window,
        rect_of(&window.chrome, Control::OwnWorks(WorksPage::ForSale)),
    );
    assert_eq!(
        window.host.chrome_state(true).works,
        [one.at],
        "on the radar"
    );
    window.host.look_at([3_000.0, 3_000.0]);
    window.click_control(Control::Works(PIT), 600);
    settle(&mut window, 650);
    assert_eq!(card(&window).title, "Pit near Westville");
    assert_eq!(card(&window).deal.as_deref(), Some("Sell"));
    let price = window.host.session().check_sell_industry(PIT).unwrap();
    let sale = format!("A sale brings ${}K.", grouped(price / 1_000));
    let lines = card(&window).lines;
    assert!(lines.iter().any(|line| line.ends_with(&sale)), "{lines:?}");
    window.click_control(Control::LeaveDeal, 700);
    // Every other list leads there with one click, and the key does from everywhere.
    for (step, other) in [List::Stations, List::Trains].into_iter().enumerate() {
        let at = 701 + 10 * step as u64;
        window.click_control(Control::List(other), at);
        within(&window, rect_of(&window.chrome, list));
        window.click_control(list, at + 3);
        assert!(has(&window, Control::Works(PIT)), "{other:?}");
        window.click_control(Control::List(other), at + 6);
        let keys = Poll {
            keys: vec![HostKey::Industry],
            t_ms: at + 9,
            ..Poll::default()
        };
        window.poll(&keys);
        assert!(has(&window, Control::Works(PIT)), "{other:?}, by the key");
    }
    window.click_control(Control::OwnWorks(WorksPage::ForSale), 750);
    settle(&mut window, 800);
    assert!(!has(&window, Control::Works(PIT)), "it is not for sale");
    assert_eq!(window.host.session().state_digest(), digest);
}

#[test]
fn a_new_industry_is_chosen_from_the_list_and_placed_after_a_question() {
    let mut window = game(1_000_000.0, kinds());
    window.click_control(Control::Tool(Tool::Station), 100);
    window.click_control(Control::OtherBuildings, 200);
    settle(&mut window, 250);
    let row = rect_of(&window.chrome, Control::PickIndustry(0));
    within(&window, row);
    let rows = window.host.railway().industries;
    assert_eq!(rows.len(), 1, "a pit is not built");
    assert_eq!(rows[0].label, "Forge");
    assert_eq!(rows[0].trade, "Makes tools from ore");
    window.click_control(Control::PickIndustry(0), 300);
    assert_eq!(window.host.siting(), Some("Forge"));
    let at = pixel(&mut window, FREE);
    window.poll(&pointer(Some(at), false, 0.0, 400));
    let panel = window.host.tool_panel();
    assert_eq!(panel.lines[0], "Forge");
    assert_eq!(panel.cost.as_deref(), Some("$400K"));
    assert_eq!(panel.notice, None);
    window.click(at, 500);
    settle(&mut window, 600);
    assert_eq!(window.host.orders().len(), 0, "it asks first");
    let asked = card(&window);
    assert_eq!(asked.title, "Build a forge here?");
    let money = "You have $1,000K, and then $600K.";
    assert_eq!(asked.lines[..2], ["It costs $400K.", money]);
    within(
        &window,
        window.chrome.industry_rect().expect("the question"),
    );
    window.click_control(Control::LeaveDeal, 700);
    settle(&mut window, 750);
    assert!(window.chrome.industry_rect().is_none());
    assert_eq!(window.host.siting(), Some("Forge"), "another place will do");
    window.click(at, 1_200);
    window.click_control(Control::DealNow, 1_300);
    settle(&mut window, 1_400);
    let session = window.host.session();
    assert_eq!(session.player().cash, 600_000.0);
    let built = &session.built_industries()[0];
    assert_eq!(built.kind, "Forge");
    assert!(distance(built.at, FREE) < 20.0, "{:?}", built.at);
    assert_eq!(window.chrome.banner(), Some("It is built, and yours"));

    // The place is taken now, and the note says so.
    window.poll(&pointer(Some(at), false, 0.0, 1_500));
    let panel = window.host.tool_panel();
    assert_eq!(panel.notice.as_deref(), Some("A building is in the way"));
    window.click(at, 1_600);
    assert!(window.chrome.industry_rect().is_none(), "nothing to ask");
    // The small station's button goes back to stations.
    window.click_control(Control::Size(StationSize::Small), 1_700);
    assert_eq!(window.host.siting(), None);
    settle(&mut window, 1_800);
    assert!(has(&window, Control::Size(StationSize::Small)));
}

#[test]
fn what_cannot_be_paid_or_is_forbidden_says_so_and_what_to_do() {
    let mut window = game(100_000.0, kinds());
    let at = pixel(&mut window, PIT_AT);
    window.click(at, 100);
    settle(&mut window, 200);
    let sheet = card(&window);
    assert_eq!(sheet.deal, None, "it cannot be bought");
    let last = sheet.lines.last().expect("a reason");
    assert!(last.contains("and you have $100K"), "{last}");
    assert!(last.contains("let a train earn first"), "{last}");
    window.click_control(Control::LeaveDeal, 250);
    window.click_control(Control::Tool(Tool::Station), 300);
    window.click_control(Control::OtherBuildings, 400);
    window.click_control(Control::PickIndustry(0), 500);
    let free = pixel(&mut window, FREE);
    window.poll(&pointer(Some(free), false, 0.0, 600));
    let panel = window.host.tool_panel();
    let notice = panel.notice.expect("refused");
    assert_eq!(notice, "It costs $400K, and you have $100K");
    window.click(free, 700);
    assert_eq!(window.host.orders().len(), 0);

    let barred = IndustryRules {
        bars_building: true,
        bars_buying: true,
        ..kinds()
    };
    let mut window = game(1_000_000.0, barred);
    let at = pixel(&mut window, PIT_AT);
    window.click(at, 100);
    settle(&mut window, 200);
    let sheet = card(&window);
    let last = sheet.lines.last().expect("a reason");
    assert!(last.starts_with("No company may buy industry"), "{last}");
    window.click_control(Control::Tool(Tool::Station), 300);
    window.click_control(Control::OtherBuildings, 400);
    settle(&mut window, 500);
    assert!(!has(&window, Control::PickIndustry(0)));
    let said = window.host.railway().no_industries.expect("a reason");
    assert!(said.starts_with("No company may build industry"), "{said}");
}

#[test]
fn a_game_without_industry_has_the_button_closed() {
    let mut window = over(session().with_freight(ore()).expect("freight"));
    window.click_control(Control::Start, 50);
    let at = pixel(&mut window, PIT_AT);
    window.poll(&pointer(Some(at), false, 0.0, 100));
    assert!(window.host.tool_panel().note.is_empty());
    window.click(at, 200);
    assert!(window.chrome.industry_rect().is_none());
    window.click_control(Control::Tool(Tool::Station), 300);
    assert!(!has(&window, Control::OtherBuildings));
    let closed = Control::Closed(rt3play::chrome::Closed::OtherBuilding);
    assert!(has(&window, closed));
}

/// Writes a private picture when `RT3_INDUSTRY_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_INDUSTRY_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// The pixel over a place, with the view on it: hills move it far on the screen.
fn on_the_ground(window: &mut Window, at: [f64; 2]) -> (f32, f32) {
    use rt3play::Ground;
    window.host.look_at(at);
    let v = window.chrome.viewport();
    let ground = window.host.ground().expect("ground");
    let pixels = (0..v.h).step_by(5);
    let pixels = pixels.flat_map(|y| (0..v.w).step_by(8).map(move |x| (x, y)));
    pixels
        .filter_map(|(x, y)| {
            let away = distance(ground.world(x as f64, y as f64)?, at);
            Some((away, ((x + v.x) as f32, (y + v.y) as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("in view")
        .1
}

/// *Germantown* with the mouse: an industry by Columbus is bought, a factory is
/// built, both work for a year, and the pair opens to the same state.
#[test]
fn germantown_sells_an_industry_and_takes_a_new_one() {
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping Germantown");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-industry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let _ = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
        checkpoint: dir.join("session.json"),
        log: dir.join("orders.jsonl"),
        path: Some(home),
        json: false,
        action: rt3ctl::session_cmd::Action::InitMap {
            map: "Germantown".to_string(),
            months: 600,
            // With the towns of seed 7 (#616) no place in view takes a mill.
            seed: 8,
            costs: true,
            computer_players: 0,
        },
    });
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
    settle(&mut window, 10);
    window.read_on(20);
    let session = window.host.session();
    // What earned most of what it costs, and can be paid.
    let cash = session.player().cash;
    let best = session
        .industries()
        .into_iter()
        .filter(|one| one.price.is_some_and(|price| (price as f64) < cash / 3.0))
        .max_by(|a, b| {
            let part = |one: &engine::session::IndustryView| {
                one.last_year() / one.price.unwrap_or(1) as f64
            };
            part(a).total_cmp(&part(b))
        })
        .expect("one for sale");
    let at = on_the_ground(&mut window, best.at);
    window.poll(&pointer(Some(at), false, 0.0, 100));
    let note = window.host.tool_panel().note;
    assert_eq!(note[0], best.label);
    assert!(note[2].starts_with("Last year it earned $"), "{note:?}");
    shot(&mut window, "pointing");
    window.click(at, 200);
    settle(&mut window, 300);
    shot(&mut window, "sheet");
    window.click_control(Control::Deal, 400);
    settle(&mut window, 500);
    shot(&mut window, "purchase");
    window.click_control(Control::DealNow, 600);
    settle(&mut window, 700);
    assert_eq!(window.host.session().industries_owned(), 1);
    window.click_control(Control::LeaveDeal, 800);

    window.click_control(Control::Tool(Tool::Station), 1_000);
    window.click_control(Control::OtherBuildings, 1_100);
    settle(&mut window, 1_200);
    shot(&mut window, "list");
    window.click_control(Control::Expand(true), 1_300);
    settle(&mut window, 1_400);
    shot(&mut window, "list-tall");
    let rows = window.host.railway().industries;
    let mill = rows.iter().position(|row| row.kind == "Textile Mill");
    let mill = mill.expect("the guide's mill");
    assert_eq!(rows[mill].price.as_deref(), Some("$1,200K"));
    assert!(
        !rows.iter().any(|row| row.kind == "Steel Mill"),
        "from 1856"
    );
    while !has(&window, Control::PickIndustry(mill)) {
        window.click_control(Control::Scroll(1), 1_500);
        settle(&mut window, 1_600);
    }
    window.click_control(Control::PickIndustry(mill), 1_700);
    settle(&mut window, 1_800);
    // A free place in view, by what the session accepts.
    let free = {
        use rt3play::Ground;
        let v = window.chrome.viewport();
        let ground = window.host.ground().expect("ground");
        let session = window.host.session();
        (100..v.h - 60)
            .step_by(8)
            .flat_map(|y| (150..v.w - 150).step_by(8).map(move |x| (x, y)))
            .find_map(|(x, y)| {
                let at = ground.world(x as f64, y as f64)?;
                let fits = session.check_build_industry("Textile Mill", at, 0.0);
                fits.ok()?;
                Some(((x + v.x) as f32, (y + v.y) as f32))
            })
            .expect("a place in view")
    };
    window.poll(&pointer(Some(free), false, 0.0, 1_900));
    shot(&mut window, "placing");
    window.click(free, 2_000);
    settle(&mut window, 2_100);
    shot(&mut window, "building");
    let cash = window.host.session().player().cash;
    window.click_control(Control::DealNow, 2_200);
    let session = window.host.session();
    assert_eq!(session.player().cash, cash - 1_200_000.0);
    assert_eq!(session.industries_owned(), 2);

    // It stops wherever the map says something, which is read.
    let end = window.host.session().tick() + 30 * 13;
    while window.host.session().tick() < end {
        window.host.advance(end - window.host.session().tick());
        settle(&mut window, 2_250);
        window.read_on(2_260);
    }
    let earned = window.host.session().industry_profit(false).unwrap();
    assert_ne!(earned, 0.0);
    window.click_control(Control::Tool(Tool::Select), 2_300);
    let at = on_the_ground(&mut window, best.at);
    window.click(at, 2_400);
    settle(&mut window, 2_500);
    shot(&mut window, "owned");
    window.click_control(Control::LeaveDeal, 2_600);
    let mill = window.host.session().built_industries()[0].at;
    let at = on_the_ground(&mut window, mill);
    window.click(at, 2_700);
    settle(&mut window, 2_800);
    shot(&mut window, "mill");
    // A mill has an upgrade, which is more than is left.
    let lines = card(&window).lines;
    let dear = |line: &String| line.starts_with("An upgrade costs $");
    assert!(lines.iter().any(dear), "{lines:?}");
    window.host.save().expect("kept");
    let digest = window.host.session().state_digest();
    drop(window);
    let window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
    assert_eq!(window.host.session().state_digest(), digest);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An industry of one's own is upgraded from its sheet: beside *Sell*, after a question.
#[test]
fn ones_own_industry_is_upgraded_after_a_question() {
    let rules = || {
        let mut rules = kinds();
        for kind in &mut rules.types {
            kind.upgrade = Some(130_000);
        }
        rules
    };
    let mut window = game(10_000_000.0, rules());
    let at = pixel(&mut window, PIT_AT);
    window.click(at, 100);
    settle(&mut window, 200);
    assert!(!has(&window, Control::Upgrade), "it is not one's own yet");
    window.click_control(Control::Deal, 300);
    window.click_control(Control::DealNow, 400);
    settle(&mut window, 500);
    let cash = window.host.session().player().cash;
    let sheet = window.chrome.industry_rect().expect("the sheet");
    let three = [Control::Deal, Control::Upgrade, Control::LeaveDeal];
    let three = three.map(|control| rect_of(&window.chrome, control));
    assert!(three[0].right() <= three[1].x && three[1].right() <= three[2].x);
    assert!(sheet.x < three[0].x && three[2].right() < sheet.right());
    shot(&mut window, "upgrade");

    // It asks first, and nothing is done until it is told to.
    let orders = window.host.orders().len();
    window.click_control(Control::Upgrade, 600);
    settle(&mut window, 650);
    assert!(!has(&window, Control::Deal) && !has(&window, Control::DealNow));
    let asked = card(&window).upgrade;
    assert_eq!(asked[0], "Upgrade the pit?");
    assert!(
        asked[1].starts_with("It costs $130K. You have $"),
        "{asked:?}"
    );
    window.click_control(Control::LeaveDeal, 700);
    settle(&mut window, 750);
    assert_eq!(window.host.orders().len(), orders);
    assert!(has(&window, Control::Upgrade), "back at the sheet");
    window.click_control(Control::Upgrade, 800);
    window.click_control(Control::UpgradeNow, 900);
    settle(&mut window, 950);
    assert_eq!(window.chrome.banner(), Some("It is upgraded"));
    let session = window.host.session();
    assert_eq!(session.player().cash, cash - 130_000.0);
    assert!(session.industry(PIT).unwrap().upgraded);
    assert!(!has(&window, Control::Upgrade), "once is all");
    let log = window.host.log();
    let told = |words: &str| log.borrow().events().iter().any(|one| one.words == words);
    assert!(told("The pit near Westville is upgraded"));
    assert!(has(&window, Control::Deal));
    let lines = card(&window).lines;
    let large = "It was enlarged to twice its size.";
    assert!(lines.iter().any(|line| line == large), "{lines:?}");

    // What it would cost is said where it cannot be paid.
    let price = window.host.session().industry(PIT).unwrap().owned.unwrap() - 130_000.0;
    let mut window = game(price + 50_000.0, rules());
    let at = pixel(&mut window, PIT_AT);
    window.click(at, 100);
    settle(&mut window, 200);
    window.click_control(Control::Deal, 300);
    window.click_control(Control::DealNow, 400);
    settle(&mut window, 500);
    assert!(!has(&window, Control::Upgrade));
    let lines = card(&window).lines;
    let dear = "An upgrade costs $130K, and you have $50K.";
    assert!(lines.iter().any(|line| line == dear), "{lines:?}");
}
