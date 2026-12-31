//! The stock market as the original shows it (#764): a row for each company, with *Buy*,
//! *Sell* and *View*, one company closely with its curves, and with the shift key five times as
//! much at a click. With `RT3_EXCHANGE_SHOTS` its pictures are kept there; they show the
//! installation's art and stay private.

mod common;

use common::*;
use engine::money::Deal;
use engine::session::SessionOrder;
use rt3play::chrome::{Control, Rect};
use rt3play::railway::{BankPage, LedgerPage, MarketView};

const MARKET: Control = Control::Bank(BankPage::Exchange);

fn trade(company: Option<u32>, buys: bool) -> Control {
    Control::Trade { company, buys }
}

fn market(window: &Window) -> MarketView {
    window.host.railway().exchange.expect("the market is open")
}

fn market_shows(window: &Window) -> Option<u32> {
    market(window).shown
}

fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_EXCHANGE_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// All of the market's buttons are inside it, and none lies on another.
fn tidy(window: &Window) {
    let all = window.chrome.bank_rect().expect("it is open");
    let own = |one: &Control| {
        matches!(
            one,
            Control::CloseBank
                | Control::Trade { .. }
                | Control::TurnTo(_)
                | Control::ShareCurve(_)
                | Control::BankScroll(_)
        )
    };
    let placed = window.chrome.controls().into_iter();
    let placed: Vec<(Control, Rect)> = placed.filter(|(one, _)| own(one)).collect();
    for (nth, (control, one)) in placed.iter().enumerate() {
        let inside = one.x >= all.x
            && one.y >= all.y
            && one.right() <= all.right()
            && one.bottom() <= all.bottom();
        assert!(inside, "{control:?} {one:?} in {all:?}");
        for (other, two) in &placed[..nth] {
            let apart = one.right() <= two.x
                || two.right() <= one.x
                || one.bottom() <= two.y
                || two.bottom() <= one.y;
            assert!(apart, "{control:?} on {other:?}");
        }
    }
}

/// *France* with others in it, and some years on.
#[test]
fn every_company_is_dealt_in_from_its_row() {
    let dir = std::env::temp_dir().join(format!("rt3play-exchange-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the market of a map");
        return;
    };
    let made = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
        checkpoint: dir.join("session.json"),
        log: dir.join("orders.jsonl"),
        path: Some(home),
        json: false,
        action: rt3ctl::session_cmd::Action::InitMap {
            map: "France".to_string(),
            months: 400,
            seed: 7,
            costs: true,
            computer_players: 3,
        },
    });
    assert_eq!(
        format!("{made:?}"),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
    settle(&mut window, 10);
    window.click_control(MARKET, 100);
    settle(&mut window, 200);
    tidy(&window);
    shot(&mut window, "first-year");
    let month = u64::from(window.host.session().rules().ticks_per_month);
    let mut t = 1_000;
    for _ in 0..44 {
        window.host.advance(month);
        t += 1_000;
        settle(&mut window, t);
        window.click_control(Control::CloseBank, t + 10);
        window.read_on(t + 20);
        window.click_control(MARKET, t + 400);
        settle(&mut window, t + 500);
    }
    let shown = market(&window);
    eprintln!("{shown:?}");
    assert!(shown.years.len() >= 3, "{:?}", shown.years);
    assert!(shown.rows.len() > 1, "{:?}", shown.rows);
    let other = shown.rows[1].company.expect("another company");
    for size in [(640, 480), (800, 600), (1366, 768), (2560, 1440)] {
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        settle(&mut window, t + 600);
        tidy(&window);
        shot(&mut window, &format!("own-{}", size.0));
        window.click_control(Control::TurnTo(BankPage::Stock(other)), t + 700);
        for nth in 1..5 {
            window.click_control(Control::ShareCurve(nth), t + 700 + nth as u64 * 50);
        }
        settle(&mut window, t + 1_000);
        tidy(&window);
        assert_eq!(market(&window).shown, Some(other));
        shot(&mut window, &format!("other-{}", size.0));
        for nth in 1..5 {
            window.click_control(Control::ShareCurve(nth), t + 1_000 + nth as u64 * 50);
        }
        window.click_control(Control::TurnTo(BankPage::Exchange), t + 1_300);
        t += 2_000;
    }
    // Everybody has a face of their own, in the market as in the ledger and on their page.
    window.click_control(Control::TurnTo(BankPage::Stock(other)), t);
    settle(&mut window, t + 100);
    let shown = market(&window);
    assert_eq!(shown.faces.len(), shown.holders.len());
    let mut faces = shown.faces.clone();
    faces.push(shown.face);
    assert!(faces.iter().all(|face| *face != 0), "{faces:?}");
    faces.sort_unstable();
    faces.dedup();
    assert_eq!(faces.len(), shown.faces.len() + 1);
    for size in [(640, 480), (1366, 768)] {
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        if market_shows(&window) != Some(other) {
            window.click_control(Control::TurnTo(BankPage::Stock(other)), t + 150);
        }
        window.click_control(Control::TurnTo(BankPage::Other(other)), t + 200);
        settle(&mut window, t + 300);
        shot(&mut window, &format!("page-{}", size.0));
        window.click_control(Control::Ledger, t + 400);
        window.click_control(Control::TurnLedger(LedgerPage::Players), t + 500);
        settle(&mut window, t + 600);
        shot(&mut window, &format!("players-{}", size.0));
        window.click_control(Control::LeaveCargo, t + 700);
        window.click_control(MARKET, t + 800);
        t += 1_000;
    }
    // What the player has goes at a click; with the shift key five times as much.
    let held = |window: &Window| window.host.session().purse().expect("a purse").shares;
    let before = held(&window);
    let orders = window.host.orders().len();
    window.click_control(trade(None, false), t);
    assert_eq!(held(&window), before - 1_000);
    window.chrome.hold_many(true);
    window.click_control(trade(None, false), t + 100);
    window.chrome.hold_many(false);
    let gone = before - held(&window);
    let given = &window.host.orders()[orders..];
    let sells = |one: &SessionOrder| matches!(one, SessionOrder::Deal(Deal::SellShares(_)));
    assert!(given.iter().all(|one| sells(&one.order)));
    assert_eq!(gone, 1_000 * given.len() as i64);
    assert_eq!(gone, before.min(6_000), "five times, or all there are");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
