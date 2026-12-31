//! The company's money and the stock market in the window (#403), by mouse at 800 × 600:
//! the original's two buttons for them, each page, the question before each deal, what
//! refuses one, and that nothing is done before it is said. Over an authored map; and over
//! *Texas Tea* with the installation's art, a test that skips itself without `RT3_HOME`.

mod common;
use common::*;
use engine::money::{Bars, Deal, Opening};
use engine::prices::{LocomotivePrice, Prices};
use engine::session::{Session, SessionOrder};
use rt3play::chrome::{Closed, Control, List, Rect};
use rt3play::clock::Speed;
use rt3play::railway::BankPage;

const COMPANY: Control = Control::Bank(BankPage::Company);
const MARKET: Control = Control::Bank(BankPage::Exchange);

/// The shared map with costs, whose player founds a company of 20,000 shares at $55 with
/// a hundred thousand of their own.
fn game(bars: Bars) -> Session {
    let engine = LocomotivePrice {
        name: "Planet Loco".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    let opening = Opening {
        railway: false,
        cash: 100_000,
        company: None,
        bars,
    };
    session()
        .with_prices(Prices::new(50_000.0, vec![engine]))
        .and_then(|session| session.with_freight(ore()))
        .and_then(Session::with_trains)
        .and_then(Session::with_events)
        .and_then(|session| session.with_money(opening))
        .expect("a game with money")
}

fn opened(bars: Bars) -> Window {
    let mut window = over(game(bars));
    window.click_control(Control::Start, 10);
    settle(&mut window, 100);
    window
}

fn has(window: &Window, control: Control) -> bool {
    window.chrome.rect_of(control).is_some()
}

fn rows(window: &Window) -> Vec<[String; 2]> {
    window.host.railway().bank.expect("a page").rows
}

fn row(window: &Window, what: &str) -> String {
    let rows = rows(window);
    let row = rows.iter().find(|row| row[0].starts_with(what));
    row.unwrap_or_else(|| panic!("{what}: {rows:?}"))[1].clone()
}

/// The question's title and what it says.
fn asked(window: &Window) -> (String, String) {
    let card = window.host.railway().deal.expect("a question");
    (card.title, card.lines.join(" "))
}

fn last(window: &Window) -> SessionOrder {
    window
        .host
        .session()
        .orders()
        .last()
        .expect("one")
        .order
        .clone()
}

/// Every button of the open sheet is inside it, and none lies on another.
fn tidy(window: &Window) {
    let sheet = window.chrome.bank_rect().expect("a sheet");
    let v = window.chrome.viewport();
    assert!(sheet.x >= 0 && sheet.y >= v.y && sheet.right() <= i64::from(WIDTH));
    assert!(sheet.bottom() <= i64::from(HEIGHT), "{sheet:?}");
    let own = |control: &Control| {
        matches!(
            control,
            Control::CloseBank
                | Control::AskDeal(_)
                | Control::MakeDeal
                | Control::LeaveAsking
                | Control::BankScroll(_)
                | Control::Trade { .. }
                | Control::ShareCurve(_)
                | Control::TurnTo(_)
        )
    };
    let controls = window.chrome.controls().into_iter();
    let placed: Vec<(Control, Rect)> = controls.filter(|(one, _)| own(one)).collect();
    assert!(!placed.is_empty());
    for (index, (control, rect)) in placed.iter().enumerate() {
        let inside = rect.x >= sheet.x
            && rect.y >= sheet.y
            && rect.right() <= sheet.right()
            && rect.bottom() <= sheet.bottom();
        assert!(inside, "{control:?} {rect:?} in {sheet:?}");
        for (other, one) in &placed[..index] {
            let apart = one.right() <= rect.x
                || rect.right() <= one.x
                || one.bottom() <= rect.y
                || rect.bottom() <= one.y;
            assert!(apart, "{control:?} on {other:?}");
        }
    }
}

/// No page and no question names a key or an order.
fn plain(window: &Window) {
    let railway = window.host.railway();
    let mut words = Vec::new();
    if let Some(page) = &railway.bank {
        words.push(page.title.clone());
        words.extend(page.rows.iter().flatten().cloned());
        words.extend(page.words.iter().cloned());
        words.extend(page.steps.iter().map(|(_, label)| label.clone()));
    }
    if let Some(card) = &railway.deal {
        words.push(card.title.clone());
        words.extend(card.lines.iter().cloned());
    }
    for text in words {
        for odd in [
            "Ctrl", "Esc", "(P)", "issue-", "repay-", "Refus", "::", "margin",
        ] {
            assert!(!text.contains(odd), "{text}");
        }
    }
}

#[test]
fn a_company_borrows_and_repays_by_mouse_and_is_asked_before() {
    let mut window = opened(Bars::default());
    window.click_control(COMPANY, 1_000);
    tidy(&window);
    plain(&window);
    assert_eq!(row(&window, "Cash"), "$1,100K");
    assert_eq!(row(&window, "Owed"), "$0");
    assert_eq!(row(&window, "Price"), "$55");
    window.click_control(Control::TurnTo(BankPage::Bonds), 1_100);
    tidy(&window);
    assert_eq!(row(&window, "Credit"), "6");
    window.click_control(Control::AskDeal(Deal::IssueBond), 1_200);
    tidy(&window);
    plain(&window);
    let (title, words) = asked(&window);
    assert_eq!(title, "Borrow $500K at 11%?");
    assert!(words.contains("The bank keeps $10K of it. The company then has $1,590K"));
    assert!(words.contains("$55K a year in interest"), "{words}");
    assert!(words.contains("due in 1870"), "{words}");
    // What it does to the credit is said before, and is so after it (#416).
    assert!(
        words.contains("Your credit goes from 6 to 3 of 10. Nobody lends below 5"),
        "{words}"
    );
    assert!(window.host.session().orders().is_empty(), "only asked");
    window.click_control(Control::LeaveAsking, 1_300);
    assert!(window.host.session().orders().is_empty(), "not done");
    window.click_control(Control::AskDeal(Deal::IssueBond), 1_400);
    window.click_control(Control::MakeDeal, 1_500);
    assert_eq!(last(&window), SessionOrder::Deal(Deal::IssueBond));
    assert_eq!(window.chrome.banner(), Some("The money is there"));
    assert_eq!(row(&window, "Owed"), "$500K");
    assert_eq!(row(&window, "Credit"), "3");
    assert_eq!(row(&window, "Interest"), "$55K");

    // A second one is refused in words, and there is nothing to press but the way out.
    window.click_control(Control::AskDeal(Deal::IssueBond), 1_600);
    let (title, words) = asked(&window);
    assert_eq!(title, "Nobody lends to the company: its credit is 3 of 10.");
    assert!(words.contains("It takes 5"), "{words}");
    assert!(!has(&window, Control::MakeDeal));
    window.click_control(Control::LeaveAsking, 1_700);

    window.click_control(Control::AskDeal(Deal::RepayBond(0)), 1_800);
    let (title, words) = asked(&window);
    assert_eq!(title, "Repay $500K now?");
    assert!(words.contains("Paying early costs $10K more"), "{words}");
    let then = window.host.session().credit_after(Deal::RepayBond(0));
    let then = then.expect("it can be repaid");
    let moves = format!("Your credit goes from 3 to {then} of 10");
    assert!(words.contains(&moves), "{words}");
    window.click_control(Control::MakeDeal, 1_900);
    assert_eq!(row(&window, "Owed"), "$0");
    assert_eq!(row(&window, "Credit"), then.to_string());
    assert_eq!(window.host.session().player().cash, 1_080_000.0);
    window.click_control(COMPANY, 2_000);
    window.click_control(Control::CloseBank, 2_100);
    assert_eq!(window.chrome.bank_rect(), None);
}

#[test]
fn shares_and_the_dividend_are_asked_about_with_what_they_mean() {
    let mut window = opened(Bars::default());
    window.click_control(COMPANY, 1_000);
    window.click_control(Control::TurnTo(BankPage::Shares), 1_100);
    tidy(&window);
    plain(&window);
    assert_eq!(row(&window, "Shares there are"), "20,000");
    assert_eq!(row(&window, "Yours"), "2,000");
    assert_eq!(row(&window, "Other"), "18,000");
    window.click_control(Control::AskDeal(Deal::IssueShares), 1_200);
    let (title, words) = asked(&window);
    assert!(title.starts_with("Sell 1,000 new shares at $5"), "{title}");
    assert!(
        words.contains("your part of the company goes from 10.0% to 9.5%"),
        "{words}"
    );
    window.click_control(Control::MakeDeal, 1_300);
    assert_eq!(last(&window), SessionOrder::Deal(Deal::IssueShares));
    window.click_control(Control::AskDeal(Deal::BuyBackShares), 1_400);
    assert!(asked(&window).0.starts_with("Buy back 1,000 shares at $5"));
    window.click_control(Control::MakeDeal, 1_500);
    assert_eq!(row(&window, "Shares there are"), "20,000");

    window.click_control(COMPANY, 1_600);
    window.click_control(Control::TurnTo(BankPage::Dividend), 1_700);
    tidy(&window);
    plain(&window);
    assert_eq!(row(&window, "Paid"), "$0.50");
    assert_eq!(row(&window, "In all"), "$10K");
    window.click_control(Control::AskDeal(Deal::SetDividend(60)), 1_800);
    let (title, words) = asked(&window);
    assert_eq!(title, "Pay $0.60 a share, a year?");
    assert!(words.contains("$12K a year"), "{words}");
    assert!(words.contains("$1,200 of that is yours"), "{words}");
    window.click_control(Control::MakeDeal, 1_900);
    assert_eq!(row(&window, "Paid"), "$0.60");
}

#[test]
fn the_player_deals_in_shares_with_their_own_money() {
    let mut window = opened(Bars::default());
    window.click_control(MARKET, 1_000);
    tidy(&window);
    plain(&window);
    let trade = |buys: bool| Control::Trade {
        company: None,
        buys,
    };
    let market = window.host.railway().exchange.expect("the market");
    assert_eq!((market.cash, market.stock), (-10_000, 110_000));
    assert_eq!((market.power, market.rows[0].price), (45_000, 55));
    assert_eq!(market.holders, [("You".to_string(), 2_000)]);
    assert_eq!(market.public, 18_000);
    let row = &market.rows[0];
    assert!(!row.buys && row.sells, "{row:?}");
    window.click_control(trade(true), 1_100);
    let (title, _) = asked(&window);
    assert_eq!(title, "They cost $55K, and you can spend $45K.");
    window.click_control(Control::LeaveAsking, 1_200);
    window.click_control(trade(false), 1_300);
    let said = window.chrome.banner().unwrap_or_default().to_string();
    assert!(said.starts_with("Sold 1,000 shares at about $5"), "{said}");
    assert_eq!(last(&window), SessionOrder::Deal(Deal::SellShares(1_000)));
    let purse = window.host.session().purse().unwrap().clone();
    assert_eq!(purse.shares, 1_000);
    assert!(purse.cash > 0);
    // With what they borrow: half of the shares they have secures it.
    window.click_control(trade(true), 1_500);
    let (title, words) = asked(&window);
    assert!(title.starts_with("Buy 1,000 shares at"), "{title}");
    assert!(
        words.contains("You borrow for it from the broker"),
        "{words}"
    );
    plain(&window);
    window.click_control(Control::MakeDeal, 1_600);
    assert_eq!(last(&window), SessionOrder::Deal(Deal::BuyShares(1_000)));
    window.click_control(Control::CloseBank, 1_700);
    // A list closes it too, and the sheet lets no click through to the map.
    window.click_control(MARKET, 1_800);
    let sheet = window.chrome.bank_rect().expect("a sheet");
    let before = window.host.session().orders().len();
    window.click((sheet.x as f32 + 4.0, sheet.y as f32 + 60.0), 1_900);
    assert_eq!(window.host.session().orders().len(), before);
    window.click_control(Control::List(List::Stations), 2_000);
    assert_eq!(window.chrome.bank_rect(), None);
}

#[test]
fn a_scenario_that_bars_deals_says_so_and_an_older_game_has_none() {
    let bars = Bars {
        trading: true,
        bonds: true,
        stock: true,
        dividend: true,
        ..Bars::default()
    };
    let mut window = opened(bars);
    window.click_control(MARKET, 1_000);
    let page = window.host.railway().exchange.expect("the market");
    assert!(page.rows.iter().all(|row| !row.buys && !row.sells));
    assert_eq!(page.words, "This scenario lets nobody buy or sell shares.");
    for (page, words) in [
        (BankPage::Bonds, "This scenario lets no company borrow."),
        (BankPage::Shares, "This scenario lets no company sell"),
        (BankPage::Dividend, "This scenario keeps the dividend"),
    ] {
        window.click_control(COMPANY, 1_100);
        window.click_control(Control::TurnTo(page), 1_200);
        let shown = window.host.railway().bank.expect("a page");
        assert!(shown.words[0].starts_with(words), "{:?}", shown.words);
        assert_eq!(shown.steps.len(), 1, "the way back alone");
    }
    let mut older = over(session());
    settle(&mut older, 10);
    for (closed, own) in [(Closed::CompanyDetail, COMPANY), (Closed::Stock, MARKET)] {
        assert!(has(&older, Control::Closed(closed)));
        assert!(!has(&older, own));
    }
}

/// After a year the company's page has a line more, for what last year earned: every sum
/// has its place over the buttons (#412).
#[test]
fn every_sum_of_the_company_is_shown_after_a_year() {
    let mut window = opened(Bars::default());
    window.click_control(COMPANY, 100);
    let mut railway = window.host.railway();
    let page = railway.bank.as_mut().expect("a page");
    let first = page.rows.len();
    assert_eq!(window.chrome.bank_rows(), (first, first));
    let last_year = ["Earned in 1840".to_string(), "$92K".to_string()];
    page.rows.insert(5, last_year);
    let rows = page.rows.len();
    assert_eq!(rows, 9);
    window.chrome.set_railway(railway, None);
    assert_eq!(window.chrome.bank_rows(), (rows, rows));
    tidy(&window);
    for page in [BankPage::Bonds, BankPage::Shares, BankPage::Dividend] {
        assert!(has(&window, Control::TurnTo(page)));
    }
}

/// Twenty bonds do not fit a page: its arrow and the wheel turn to the others.
#[test]
fn many_bonds_scroll() {
    let mut session = game(Bars::default());
    session
        .apply(SessionOrder::Deal(Deal::IssueBond))
        .expect("one");
    let mut window = over(session);
    window.click_control(Control::Start, 10);
    window.click_control(COMPANY, 100);
    window.click_control(Control::TurnTo(BankPage::Bonds), 200);
    assert!(!has(&window, Control::BankScroll(1)));
    let mut railway = window.host.railway();
    let bond = railway.bank.clone().expect("a page").steps[1].clone();
    let many = std::iter::repeat_n(bond, 20);
    railway
        .bank
        .as_mut()
        .expect("a page")
        .steps
        .splice(1..1, many);
    window.chrome.set_railway(railway.clone(), None);
    tidy(&window);
    let back = Control::TurnTo(BankPage::Company);
    let shown = |window: &Window| has(window, back);
    assert!(!shown(&window), "the way back is further down");
    for _ in 0..12 {
        let mut clock = rt3play::clock::SessionClock::new(500, true);
        Control::BankScroll(1).apply(&mut window.host, &mut clock, &mut window.chrome, 300);
        window.chrome.set_railway(railway.clone(), None);
    }
    assert!(shown(&window));
    assert!(!has(&window, Control::BankScroll(1)) && has(&window, Control::BankScroll(-1)));
}

/// What the broker, the bank and the board do is told, and the ledger has the lines.
#[test]
fn the_ledger_has_what_everything_cost() {
    let mut window = opened(Bars::default());
    window.click_control(COMPANY, 1_000);
    window.click_control(Control::TurnTo(BankPage::Bonds), 1_100);
    window.click_control(Control::AskDeal(Deal::IssueBond), 1_200);
    window.click_control(Control::MakeDeal, 1_300);
    window.click_control(Control::CloseBank, 1_400);
    window.clock.run(Speed::VeryFast, 1_500);
    let mut t = 1_500;
    let line_now = |window: &mut Window, name: &str| {
        window
            .host
            .read_ledger(Some(rt3play::railway::LedgerPage::Accounts));
        let ledger = window.host.railway().ledger;
        let row = ledger.iter().find(|row| row.name == name);
        row.map(|row| row.dollars.clone())
    };
    let mut early = None;
    while window.host.session().month() < 3 {
        // Before the first quarter's interest on the loan there is what the cash earned.
        early = early.or(line_now(&mut window, "Interest on your cash"));
        t += 400;
        settle(&mut window, t);
        window.read_on(t + 10);
    }
    window.clock.set_paused(true, t + 100);
    let rows = window.host.session().books().unwrap();
    assert!(rows.profit(0).unwrap() < 0.0);
    // The shared map carries no passengers, and so has no button for the ledger; its rows
    // are read as the window reads them.
    window
        .host
        .read_ledger(Some(rt3play::railway::LedgerPage::Accounts));
    let ledger = window.host.railway().ledger;
    let line = |name: &str| {
        ledger
            .iter()
            .find(|row| row.name == name)
            .map(|row| &row.dollars)
    };
    assert_eq!(line("Fees").unwrap(), "-$10K");
    assert_eq!(line("Office").unwrap(), "-$1,500");
    assert_eq!(line("Salaries").unwrap(), "-$2,500");
    assert!(early.expect("in the first months").starts_with('$'));
    let paid = line("Interest on what you owe").expect("a quarter of it");
    assert!(paid.starts_with("-$"), "{paid}");
    assert!(line("Left over").is_some());
}

/// Writes a private picture when `RT3_MONEY_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_MONEY_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// *Texas Tea* with the installation's art: its player starts with $100,000 and founds the
/// company of the save on record; all is reached with the mouse, and kept.
#[test]
fn texas_tea_borrows_and_deals_with_the_mouse_and_keeps_it() {
    if std::env::var_os("RT3_HOME").is_none() {
        eprintln!("RT3_HOME unset; skipping the money of Texas Tea");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rt3play-money-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let size = (WIDTH, HEIGHT);
    let mut window = Installed::open_map(&dir, "Texas Tea", size, true).expect("a game");
    window.click_control(Control::Start, 50);
    let mut t = 100;
    settle(&mut window, t);
    window.read_on(t + 50);
    let mut click = |window: &mut Window, control: Control| {
        t += 100;
        window.click_control(control, t);
        settle(window, t + 50);
    };
    click(&mut window, COMPANY);
    tidy(&window);
    assert_eq!(row(&window, "Cash"), "$1,100K");
    shot(&mut window, "books");
    click(&mut window, Control::TurnTo(BankPage::Bonds));
    tidy(&window);
    shot(&mut window, "bonds");
    click(&mut window, Control::AskDeal(Deal::IssueBond));
    tidy(&window);
    shot(&mut window, "borrow-question");
    click(&mut window, Control::MakeDeal);
    shot(&mut window, "borrowed");
    click(&mut window, Control::AskDeal(Deal::IssueBond));
    shot(&mut window, "borrow-refused");
    click(&mut window, Control::LeaveAsking);
    click(&mut window, COMPANY);
    click(&mut window, Control::TurnTo(BankPage::Shares));
    shot(&mut window, "shares");
    click(&mut window, Control::AskDeal(Deal::IssueShares));
    shot(&mut window, "issue-question");
    click(&mut window, Control::LeaveAsking);
    click(&mut window, COMPANY);
    click(&mut window, Control::TurnTo(BankPage::Dividend));
    shot(&mut window, "dividend");
    click(&mut window, MARKET);
    tidy(&window);
    shot(&mut window, "market");
    let trade = |buys: bool| Control::Trade {
        company: None,
        buys,
    };
    click(&mut window, trade(false));
    shot(&mut window, "sold");
    click(&mut window, trade(true));
    tidy(&window);
    shot(&mut window, "buy-question");
    click(&mut window, Control::LeaveAsking);
    click(&mut window, Control::CloseBank);
    let digest = window.host.session().state_digest();
    let purse = window.host.session().purse().cloned();
    window.host.save().expect("kept");
    drop(window);
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("opens");
    settle(&mut window, 10);
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.session().purse().cloned(), purse);
    assert_eq!(window.host.session().assets().bonds, 500_000.0);
    window.click_control(MARKET, 100);
    settle(&mut window, 200);
    window.click_control(Control::Ledger, 300);
    settle(&mut window, 400);
    shot(&mut window, "ledger");
    let _ = std::fs::remove_dir_all(&dir);
}
