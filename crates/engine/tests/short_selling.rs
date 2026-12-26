//! Shares of another company sold by somebody who does not have them
//! (`docs/evidence/mergers-v1.md`), over the mine and the town of the other train tests.

mod beside;
mod old_line;
mod ore;

use beside::*;
use engine::money::{Deal, MoneyNews, MoneyRefusal};
use engine::rivals::Rivals;
use engine::session::{Session, SessionOrder, Voice};
use engine::standing::Railways;
use old_line::boot;
use ore::*;
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{Comparison, ScenarioEvent, Trigger};
use rt3_kit::money::Bars;
use rt3_kit::rivals as kit;

fn game(rivals: kit::Rivals, bars: Bars, events: Vec<ScenarioEvent>) -> Session {
    let railways = Railways {
        others: vec![old_railway()],
        ..Railways::default()
    };
    let rivals = Rivals::new(rivals).expect("one is there");
    begun_with((400_000, bars), Some(rivals), railways, events)
}

fn buys(shares: i64) -> Deal {
    let company = OTHERS;
    Deal::BuySharesOf { company, shares }
}

fn sells(shares: i64) -> Deal {
    let company = OTHERS;
    Deal::SellSharesOf { company, shares }
}

fn deal(session: &mut Session, deal: Deal) {
    let done = session.apply(SessionOrder::Deal(deal));
    done.unwrap_or_else(|no| panic!("{deal:?}: {no:?}"));
}

fn cash(session: &Session) -> i64 {
    session.purse().expect("a purse").cash
}

fn news(session: &Session) -> Vec<MoneyNews> {
    let news = session.news().iter();
    let money = news.filter_map(|said| match said.voice {
        Voice::Money(news) => Some(news),
        _ => None,
    });
    money.collect()
}

fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick());
    let again = again.expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

/// An event that changes something of every player each month.
fn monthly(action: Action, value: i32) -> ScenarioEvent {
    let always = vec![asks(
        Measure::PlayerCash,
        Comparison::AtLeast,
        -2_000_000_000,
    )];
    let change = vec![effect(action, value)];
    event(1, Trigger::MonthBeginning, always, change)
}

#[test]
fn shares_are_sold_short_and_bought_back() {
    let boot = game(others(200_000.0), Bars::default(), Vec::new());
    let mut session = boot.clone();
    assert!(session.can_sell_short());
    let (worth, power) = (
        session.net_worth().unwrap(),
        session.purchasing_power().unwrap(),
    );
    let (before, price) = (cash(&session), only(&session).share_price);
    let quote = session.quote(sells(1_000)).expect("it can be");
    assert!(quote.price < price, "a sale drives the price down");
    deal(&mut session, sells(1_000));
    assert_eq!(cash(&session), before + quote.price * 980);
    assert_eq!(session.shares_of(OTHERS), -1_000);
    assert_eq!(session.sold_short(OTHERS), 1_000);
    // The public has what it had, and the player no vote.
    let (holders, public) = session.holders_of(OTHERS);
    assert_eq!(holders, [("A Holder".to_string(), 3_000)]);
    assert_eq!(public, i64::from(only(&session).books.shares) - 3_000);
    // It counts once against what one is worth, and one and a half times against what one can
    // spend: only the fee and half the price are gone.
    let now = only(&session).share_price * 1_000;
    let brought = quote.price * 980;
    let own = |session: &Session| {
        let purse = session.purse().unwrap();
        (session.share_price().unwrap() * purse.shares, purse.cash)
    };
    assert_eq!(own(&session).0, own(&boot).0);
    assert_eq!(session.net_worth(), Some(worth + brought - now));
    let secured = now + now / 2;
    assert_eq!(session.purchasing_power(), Some(power + brought - secured));
    // Bought back, a thousand at a time.
    assert!(matches!(
        session.quote(buys(2_000)),
        Err(MoneyRefusal::BadLot { most: 1_000 })
    ));
    deal(&mut session, buys(1_000));
    assert_eq!(
        (session.shares_of(OTHERS), session.sold_short(OTHERS)),
        (0, 0)
    );
    assert!(cash(&session) < before, "the fees");
    replays(&boot, &session);
}

#[test]
fn a_short_sale_has_its_bounds() {
    let refused = |session: &Session, deal: Deal| session.quote(deal).expect_err("refused");
    // A game that was begun before there was any has none.
    let rivals = Rivals::new(others(200_000.0));
    let purse = (400_000, Bars::default());
    let old = begun_by(
        2,
        boot(),
        purse,
        rivals,
        railways_of(old_railway()),
        Vec::new(),
    );
    assert!(!old.can_sell_short());
    assert_eq!(refused(&old, sells(1_000)), MoneyRefusal::NoneHeld);
    let bars = Bars {
        margin: true,
        ..Bars::default()
    };
    let session = game(others(200_000.0), bars, Vec::new());
    assert!(!session.can_sell_short());
    assert_eq!(refused(&session, sells(1_000)), MoneyRefusal::ShortBarred);
    // As many as fewer than half of what the public has, or as the money secures.
    let mut session = game(others(200_000.0), Bars::default(), Vec::new());
    let public = session.holders_of(OTHERS).1;
    let last = loop {
        match session.quote(sells(1_000)) {
            Ok(_) => deal(&mut session, sells(1_000)),
            Err(no) => break no,
        }
        assert!(news(&session).is_empty(), "the broker is content");
    };
    let short = session.sold_short(OTHERS);
    match last {
        MoneyRefusal::ShortFull => assert!((public / 2 - 1_000..public / 2).contains(&short)),
        MoneyRefusal::PlayerShort(_) => assert!(short > 0 && short < public / 2),
        other => panic!("{other:?}"),
    }
    // Not of the company one runs.
    let own = Deal::SellSharesOf {
        company: session.own_number(),
        shares: 1_000,
    };
    assert_eq!(refused(&session, own), MoneyRefusal::NoSuchCompany);
}

#[test]
fn the_broker_buys_back_what_nothing_secures_any_more() {
    // An event takes the player's cash.
    let boot = game(
        others(200_000.0),
        Bars::default(),
        vec![monthly(Action::PlayerCash, -600_000)],
    );
    let mut session = boot.clone();
    deal(&mut session, sells(1_000));
    deal(&mut session, sells(1_000));
    session.step_ticks(TPM);
    assert!(matches!(news(&session)[..], [MoneyNews::MarginCall { .. }]));
    assert_eq!(session.shares_of(OTHERS), -2_000, "it waits a month");
    session.step_ticks(2 * TPM);
    assert_eq!(session.shares_of(OTHERS), 0);
    let back = MoneyNews::BoughtBackByBroker {
        company: OTHERS,
        shares: 2_000,
    };
    assert!(news(&session).contains(&back), "{:?}", news(&session));
    replays(&boot, &session);
}

#[test]
fn who_is_short_pays_dividends_and_the_price_of_a_merger() {
    // The same company with a dividend of $1 a share, with and without the short sale.
    let mut rivals = others(900_000.0);
    // A young company pays one before it has earned any.
    let books = &mut rivals.companies[0].books;
    (books.dividend_rate, books.founded_year) = (1.0, 1_840);
    let boot = game(rivals, Bars::default(), Vec::new());
    let (mut short, mut other) = (boot.clone(), boot.clone());
    deal(&mut short, sells(1_000));
    // How much more each month brings the one who is short: the interest on what the shares
    // brought, and a quarter of a dollar less for each share as March begins.
    let mut ahead = Vec::new();
    for _ in 0..4 {
        ahead.push(cash(&short) - cash(&other));
        for session in [&mut short, &mut other] {
            session.step_ticks(TPM);
        }
    }
    let more: Vec<i64> = ahead.windows(2).map(|two| two[1] - two[0]).collect();
    assert!((245..=255).contains(&(more[2] - more[1])), "{more:?}");

    let mut session = game(others(200_000.0), Bars::default(), Vec::new());
    deal(&mut session, sells(1_000));
    let price = loop {
        let price = session.outlook(OTHERS, 1).expect("it can be asked").most;
        let before = cash(&session);
        let offer = Deal::OfferMerger {
            company: OTHERS,
            price,
        };
        deal(&mut session, offer);
        let vote = session.last_vote().expect("a vote");
        assert!(vote.players.iter().all(|one| one.0 != "You"), "no vote");
        if vote.carried {
            break before - cash(&session);
        }
        session.step_ticks(YEAR);
    };
    assert_eq!(price, session.last_vote().unwrap().price * 1_000);
    assert_eq!(session.shares_of(OTHERS), 0);
}

#[test]
fn a_person_goes_on_short_from_a_save_and_is_squeezed() {
    // No save is known in which somebody is short: here the numbers are made up.
    let mut rivals = others(200_000.0);
    rivals.yours = vec![(OTHERS, -2_000)];
    let mut session = game(rivals.clone(), Bars::default(), Vec::new());
    assert_eq!(session.shares_of(OTHERS), -2_000);
    session.step_ticks(2 * TPM);
    assert_eq!(session.shares_of(OTHERS), -2_000, "nobody presses");
    // With 3,000 left to the public only one thousand can be short.
    let all = i64::from(rivals.companies[0].books.shares);
    rivals.players[0].held = vec![(OTHERS, all - 3_000)];
    let mut session = game(rivals, Bars::default(), Vec::new());
    session.step_ticks(TPM);
    assert_eq!(session.shares_of(OTHERS), -1_000);
    let squeezed = MoneyNews::Squeezed {
        company: OTHERS,
        shares: 1_000,
    };
    assert!(news(&session).contains(&squeezed), "{:?}", news(&session));
}
