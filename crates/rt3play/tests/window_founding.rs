//! The window in which the player founds their company (#764): opened from the briefing, its
//! sums, its name by the keys and its emblem, and where that company's name stands after it.
//! With `RT3_FOUNDING_SHOTS` its pictures are kept there; they stay private.

mod common;

use common::*;
use engine::money::Deal;
use engine::session::{Outcome, SessionOrder};
use rt3play::chrome::{Control, List, Typed};
use rt3play::railway::BankPage;
use rt3play::{window, Poll};

fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FOUNDING_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

fn open(tag: &str, map: &str) -> Option<(Window, std::path::PathBuf)> {
    let dir = std::env::temp_dir().join(format!("rt3play-founding-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let window = Installed::open_map(&dir, map, (WIDTH, HEIGHT), true);
    if window.is_none() {
        eprintln!("RT3_HOME unset; skipping the founding of a company");
    }
    let mut window = window?;
    settle(&mut window, 10);
    Some((window, dir))
}

fn write(window: &mut Window, typed: Typed, t_ms: u64) {
    let mut poll = Poll {
        t_ms,
        ..Poll::default()
    };
    let (chrome, host, clock) = (&mut window.chrome, &mut window.host, &mut window.clock);
    assert!(window::type_in(chrome, host, clock, &mut poll, &typed));
}

#[test]
fn a_company_is_founded_as_the_player_likes() {
    let Some((mut window, dir)) = open("own", "British Isles") else {
        return;
    };
    window.click_control(Control::Found, 100);
    settle(&mut window, 200);
    assert!(!window.chrome.briefing_open());
    let draft = window.chrome.wants_founding().expect("open").clone();
    assert_eq!(
        (draft.own, draft.outside),
        (100_000, 1_000_000),
        "all of it"
    );
    assert!(!draft.name.is_empty());
    // It leads back to where it came from, and has done nothing.
    window.click_control(Control::LeaveFounding, 300);
    settle(&mut window, 350);
    assert!(window.chrome.briefing_open() && window.host.orders().is_empty());
    window.click_control(Control::Found, 400);
    settle(&mut window, 450);
    window.click_control(Control::OtherName, 500);
    settle(&mut window, 550);
    let other = window.chrome.wants_founding().expect("open").name.clone();
    assert_ne!(other, draft.name);
    // With less of one's own the investors have less too.
    window.click_control(Control::OwnMoney(0), 600);
    settle(&mut window, 650);
    let now = window.chrome.wants_founding().expect("open").clone();
    assert_eq!((now.own, now.outside), (80_000, 800_000));
    window.click_control(Control::OutsideMoney(0), 700);
    window.click_control(Control::Emblem(5), 800);
    let typed = Typed {
        text: "Night Mail".to_string(),
        back: other.chars().count(),
        ..Typed::default()
    };
    write(&mut window, typed, 850);
    settle(&mut window, 900);
    for size in [(640, 480), (800, 600), (1366, 768), (2560, 1440)] {
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        settle(&mut window, 950);
        assert!(window.chrome.founding_spare() >= Some(0), "{size:?}");
        shot(&mut window, &format!("window-{}", size.0));
        let cut = window.chrome.skin().cut();
        assert!(cut.is_empty(), "{cut:?}");
    }
    let done = Typed {
        done: true,
        ..Typed::default()
    };
    write(&mut window, done, 1_000);
    settle(&mut window, 1_100);
    assert!(window.chrome.wants_founding().is_none() && !window.chrome.briefing_open());
    let last = window.host.orders().last().expect("an order").order.clone();
    let company = SessionOrder::FoundCompany {
        own: 80_000,
        outside: 400_000,
        name: "Night Mail".to_string(),
        emblem: 5,
    };
    assert_eq!(last, company);
    // It is called so, and is not founded once more.
    let page = Control::Bank(BankPage::Company);
    window.click_control(page, 1_200);
    settle(&mut window, 1_300);
    let view = window.host.railway().bank.expect("the page");
    assert_eq!(view.title, "Night Mail");
    assert!(window.chrome.rect_of(Control::Found).is_none());
    shot(&mut window, "page");
    window.click_control(Control::Bank(BankPage::Exchange), 1_400);
    settle(&mut window, 1_500);
    let market = window.host.railway().exchange.expect("the market");
    assert_eq!(market.rows[0].name, "Night Mail");
    shot(&mut window, "market");
    window.click_control(Control::List(List::Companies), 1_600);
    settle(&mut window, 1_700);
    let named = &window.host.railway().companies[0].name;
    assert_eq!(named, "Night Mail, yours");
    shot(&mut window, "list");
    // It runs on, and is the same when it is opened again.
    window.host.advance(60);
    window.host.save().expect("kept");
    let digest = window.host.session().state_digest();
    drop(window);
    let window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.session().company_name(), Some("Night Mail"));
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// *Start* takes what is proposed at one click; after it the company's page has the way there
/// until something is done. Where a map gives a company there is none.
#[test]
fn a_quick_start_is_one_click() {
    let Some((mut window, dir)) = open("quick", "British Isles") else {
        return;
    };
    shot(&mut window, "briefing");
    window.click_control(Control::Start, 100);
    settle(&mut window, 200);
    assert!(window.chrome.open().is_empty() && window.host.orders().is_empty());
    window.click_control(Control::Bank(BankPage::Company), 300);
    settle(&mut window, 400);
    shot(&mut window, "page-before");
    window.click_control(Control::Found, 500);
    settle(&mut window, 600);
    assert!(window.chrome.founding_rect().is_some());
    window.click_control(Control::LeaveFounding, 700);
    settle(&mut window, 800);
    assert!(!window.chrome.briefing_open());
    window.host.advance(1);
    window.click_control(Control::Bank(BankPage::Company), 900);
    settle(&mut window, 1_000);
    assert!(window.chrome.rect_of(Control::Found).is_none(), "too late");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
    let (window, dir) = open("given", "Eastern Canada").expect("the installation");
    assert!(window.chrome.rect_of(Control::Found).is_none());
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A game beside so many others whose player squanders what the company has, until it is lost:
/// where it is kept, and when that is.
fn without_a_company(
    tag: &str,
    map: &str,
    computer_players: u8,
) -> Option<(Window, std::path::PathBuf, u64)> {
    let dir = std::env::temp_dir().join(format!("rt3play-alone-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping a second company");
        return None;
    };
    let _ = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
        checkpoint: dir.join("session.json"),
        log: dir.join("orders.jsonl"),
        path: Some(home),
        json: false,
        action: rt3ctl::session_cmd::Action::InitMap {
            map: map.to_string(),
            months: 400,
            seed: 7,
            costs: true,
            computer_players,
        },
    });
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
    settle(&mut window, 10);
    window.click_control(Control::Clock { paused: true }, 20);
    settle(&mut window, 100);
    window.read_on(200);
    // Their own shares are sold in time, and what the company has goes to those who sell their shares, and it earns nothing.
    while window.host.make_deal(Deal::SellShares(1_000)).is_ok() {}
    while window.host.make_deal(Deal::BuyBackShares).is_ok() {}
    let month = u64::from(window.host.session().rules().ticks_per_month);
    let mut t = 1_000;
    while window.host.session().company_lost().is_none() {
        window.host.advance(month);
        t += 1_000;
        settle(&mut window, t);
        window.read_on(t + 10);
        while window.host.make_deal(Deal::BuyBackShares).is_ok() {}
        assert!(window.host.session().month() < 20 * 12, "never");
    }
    window.read_on(t + 100);
    Some((window, dir, t))
}

/// On *France*, beside three others: a player who squanders what the company has is dismissed, sees what is open
/// to them, founds another company and has the clock run with it.
#[test]
fn who_lost_their_company_founds_another() {
    let Some((mut window, dir, mut t)) = without_a_company("france", "France", 3) else {
        return;
    };
    for size in [(640, 480), (1366, 768)] {
        t += 1_000;
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        settle(&mut window, t);
        window.click_control(Control::Bank(BankPage::Company), t + 100);
        settle(&mut window, t + 200);
        let (shown, all) = window.chrome.bank_rows();
        assert_eq!(shown, all, "{size:?}");
        shot(&mut window, &format!("alone-{}", size.0));
        window.click_control(Control::Found, t + 300);
        settle(&mut window, t + 400);
        shot(&mut window, &format!("alone-founding-{}", size.0));
        if size.0 == 640 {
            window.click_control(Control::LeaveFounding, t + 500);
        }
    }
    let purse = window.host.session().purse().expect("a purse").clone();
    window.click_control(Control::FoundNow, t + 600);
    settle(&mut window, t + 700);
    assert!(window.host.session().company_lost().is_none());
    assert_ne!(window.host.session().purse().expect("a purse"), &purse);
    let before = window.host.session().tick();
    let month = u64::from(window.host.session().rules().ticks_per_month);
    window.host.advance(month);
    assert!(window.host.session().tick() > before);
    window.click_control(Control::Bank(BankPage::Exchange), t + 800);
    settle(&mut window, t + 900);
    shot(&mut window, "alone-then-market");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// *Orient Express* is lost from 1881 on by who runs no company: the news of the loss says so,
/// and the page for one without.
#[test]
fn a_map_that_asks_for_a_company_says_so() {
    let Some((mut window, dir, t)) = without_a_company("asked", "Orient Express", 0) else {
        return;
    };
    assert_eq!(window.host.session().outcome(), Outcome::Pending);
    let cards = window.host.news(false).cards;
    let mut cards = cards
        .iter()
        .filter(|card| card.words.contains("Without a company"));
    let told = &cards.next().expect("the news of it").words;
    let lost = "without a medal this map is lost within a month, if you run no company.";
    assert!(told.ends_with(lost), "{told}");
    window.click_control(Control::Bank(BankPage::Company), t + 100);
    settle(&mut window, t + 200);
    shot(&mut window, "alone-asked");
    let words = window.host.railway().bank.expect("a page").words;
    let lost = "Without a medal the scenario is lost within a month, if you run no company.";
    assert_eq!(words[0], lost);
    // The map looks as the month ends, and not before.
    let month = u64::from(window.host.session().rules().ticks_per_month);
    window.host.advance(month - 1);
    assert_eq!(window.host.session().outcome(), Outcome::Pending);
    window.host.advance(1);
    assert!(matches!(
        window.host.session().outcome(),
        Outcome::Lost { .. }
    ));
    window.click_control(Control::Bank(BankPage::Company), t + 1_000);
    settle(&mut window, t + 1_100);
    let words = window.host.railway().bank.expect("a page").words;
    assert_ne!(words[0], lost);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
