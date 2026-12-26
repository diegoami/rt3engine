//! Bonds, shares and the player's own money in a session (#403), with made-up numbers:
//! each deal and what refuses it, interest and dividends on their dates, the months'
//! charges and the ledger's lines, the year's review, a margin call, what events and rules
//! ask and change, and that all of it is kept and replayed.

mod ore;

use std::collections::BTreeMap;

use engine::money::{Deal, MoneyNews, MoneyRefusal, Opening, Purse};
use engine::prices::{LocomotivePrice, Prices, Shortfall};
use engine::rules::{Rules, Verdict};
use engine::session::{
    Outcome, Refusal, ScenarioRules, Session, SessionOrder, Voice, RULES_VERSION,
};
use ore::*;
use rt3_kit::companies::{Finance, Founding, Line};
use rt3_kit::events::kind::{Action, Measure, Medal, Period};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory as Filter, Tested, Trigger,
};
use rt3_kit::money::Bars;

fn opening_of(cash: i64) -> Opening {
    Opening {
        cash,
        company: None,
        railway: false,
        bars: Bars::default(),
    }
}

fn event(id: usize, trigger: Trigger, if_: Vec<Condition>, does: Vec<Effect>) -> ScenarioEvent {
    let list = |effects| EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects,
    };
    ScenarioEvent {
        id,
        name: Vec::new(),
        text: Vec::new(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Dialog,
        trigger,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Filter::None,
        conditions: if_,
        effects: [list(does), list(vec![]), list(vec![]), list(vec![])],
    }
}

fn at_least(measure: Measure, value: i32) -> Condition {
    Condition {
        kind: 0,
        measure,
        comparison: Comparison::AtLeast,
        operand: Operand::Value(value),
        join: Fold::And,
        places: [0, 0],
        cargo: None,
    }
}

/// It holds for the company and its player.
fn always() -> Vec<Condition> {
    vec![at_least(Measure::Always, 0)]
}

fn effect(action: Action, value: i32) -> Effect {
    Effect {
        kind: 0,
        action,
        value,
        operation: Operation::Add,
        lasts: None,
        site: None,
        name: None,
    }
}

fn with_events(opening: Opening, events: Vec<ScenarioEvent>) -> Session {
    let engine = LocomotivePrice {
        name: "Quick".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    let rules = ScenarioRules {
        version: RULES_VERSION,
        rules: Rules::new(Scenario {
            events,
            end_offset: 0,
        }),
        cities: BTreeMap::new(),
        territories: Vec::new(),
    };
    plain()
        .with_prices(Prices::new(50_000.0, vec![engine]))
        .and_then(|session| session.with_freight(opening_goods()))
        .and_then(|session| session.with_trains())
        .and_then(Session::with_events)
        .and_then(|session| session.with_money(opening))
        .and_then(|session| session.with_rules(rules))
        .expect("a game with money")
}

fn opening_goods() -> engine::carriage::Opening {
    opening(6.0)
}

/// A company founded with a hundred thousand of the player's own: 20,000 shares at $55.
fn game() -> Session {
    with_events(opening_of(100_000), Vec::new())
}

fn deal(session: &mut Session, deal: Deal) {
    order(session, SessionOrder::Deal(deal));
}

fn refused(session: &Session, deal: Deal) -> MoneyRefusal {
    let asked = session.quote(deal).expect_err("refused");
    let mut other = session.clone();
    let before = other.state_line();
    let told = other.apply(SessionOrder::Deal(deal));
    assert_eq!(told, Err(Refusal::Money(asked.clone())));
    assert_eq!(other.state_line(), before, "a refusal changes nothing");
    asked
}

fn line(session: &Session, line: Line) -> f64 {
    session.books().expect("books").line(line, 0).unwrap()
}

fn purse(session: &Session) -> &Purse {
    session.purse().expect("a purse")
}

fn months(session: &mut Session, count: u64) {
    session.step_ticks(count * TPM);
}

fn told(session: &Session) -> Vec<MoneyNews> {
    let news = session.news().iter();
    news.filter_map(|said| match said.voice {
        Voice::Money(news) => Some(news),
        _ => None,
    })
    .collect()
}

/// The game goes on alike from its orders alone, and starts again alike.
fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_line(), session.state_line());
    assert_eq!(again.news(), session.news());
    let mut fresh = session.clone();
    fresh.reset();
    assert_eq!(fresh.state_line(), boot.state_line());
}

/// The train's keep is on its line as each week ends, the rest of the railway's at the
/// month's turn. The week that ends with a year is in the next one's books. What the
/// trains bring is counted in the books as in the game.
#[test]
fn the_books_have_the_trains_by_the_week_and_what_they_bring() {
    let boot = game();
    let mut session = boot.clone();
    railway(&mut session);
    let buy = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); 4],
    };
    order(&mut session, buy);
    let assign = SessionOrder::AssignSchedule {
        train: session.player_train_id(),
        stops: vec![MINE, TOWN],
        dwell_ticks: 5,
    };
    order(&mut session, assign);
    let kept = |session: &Session| -line(session, Line::TrainMaintenance);
    for week in 1..=48 {
        session.step_ticks(TPM / 4 - 1);
        assert_eq!(kept(&session), 125.0 * f64::from(week - 1));
        session.step();
        let booked = if week < 48 { week } else { 1 };
        assert_eq!(kept(&session), 125.0 * f64::from(booked), "week {week}");
        let books = session.books().expect("books");
        let brought = |period| session.hauled(None, period).expect("a count") as f32;
        assert_eq!(books.loads.this_year, brought(Period::YearToDate));
        assert_eq!(books.loads.lifetime(), brought(Period::LifeToDate));
        assert_eq!(books.freight_loads, books.loads);
        assert_eq!(books.express_loads.lifetime(), 0.0);
    }
    let books = session.books().expect("books");
    assert!(books.loads.prior_years > 1.0 && books.loads.this_year == 0.0);
    assert_eq!(books.line(Line::TrainMaintenance, 1), Some(-125.0 * 47.0));
    replays(&boot, &session);
}

#[test]
fn a_founder_starts_in_debt_to_the_broker_and_worth_what_they_put_in() {
    let session = game();
    assert_eq!(session.player().cash, 1_100_000.0);
    assert_eq!(purse(&session), &Purse::of(-10_000, 2_000));
    assert_eq!(session.share_price(), Some(55));
    assert_eq!(purse(&session).net_worth(55), 100_000);
    assert_eq!(session.credit_rating(), Some(6));
    // However the game is made up of its parts.
    let parts = session.clone().with_money(opening_of(100_000)).unwrap();
    assert_eq!(parts.state_line(), session.state_line());
    // A sandbox and a game without the maps' events have none.
    assert!(plain().with_money(opening_of(100_000)).is_none());
    assert_eq!(plain().purse(), None);
    assert_eq!(
        plain().quote(Deal::IssueBond),
        Err(MoneyRefusal::NotInThisGame)
    );
}

#[test]
fn a_company_of_the_maps_is_taken_over_with_its_cash_and_the_players_shares() {
    let founding = Founding {
        shares: 10_000,
        first_price: 50.0,
        cash: 640_000,
        ..Founding::of(100_000)
    };
    let mut company = Finance::founded(4, 1830, 0, &founding);
    company.dividend_rate = 0.1;
    let opening = Opening {
        cash: 150_000,
        company: Some((company, 3_000)),
        railway: false,
        bars: Bars::default(),
    };
    let session = with_events(opening, Vec::new());
    assert_eq!(session.player().cash, 640_000.0);
    assert_eq!(purse(&session), &Purse::of(150_000, 3_000));
    let books = session.books().unwrap();
    assert_eq!((books.shares, books.founded_year), (10_000, 1_840));
    assert_eq!(books.dividend_rate, 0.1);
}

#[test]
fn a_bond_brings_its_sum_less_a_fee_and_its_interest_is_due_by_the_quarter() {
    let boot = game();
    let mut session = boot.clone();
    let quote = session.quote(Deal::IssueBond).unwrap();
    assert_eq!(
        (quote.sum, quote.fee, quote.left),
        (500_000, 10_000, 1_590_000)
    );
    assert!((quote.rate - 0.11).abs() < 1e-6);
    deal(&mut session, Deal::IssueBond);
    assert_eq!(session.player().cash, 1_590_000.0);
    assert_eq!(session.assets().bonds, 500_000.0);
    assert_eq!(session.assets().book_value(), 1_090_000.0);
    // The company has earned nothing yet that would cover another.
    assert_eq!(
        refused(&session, Deal::IssueBond),
        MoneyRefusal::PoorCredit { rating: 3 }
    );

    // February: interest on the cash alone, three percent a year.
    months(&mut session, 1);
    let after = 1_590_000.0 - 6_000.0 / 12.0;
    let earned = after * 0.03 / 12.0;
    assert!((line(&session, Line::Interest) - earned).abs() < 0.01);
    // March: a quarter of the bond's too.
    months(&mut session, 1);
    let interest = line(&session, Line::Interest);
    assert!(
        (interest - 2.0 * earned + 13_750.0).abs() < 10.0,
        "{interest}"
    );
    // April and May bring none; June does.
    months(&mut session, 2);
    assert!(line(&session, Line::Interest) > interest);
    months(&mut session, 1);
    assert!(line(&session, Line::Interest) < interest);

    let cash = session.player().cash;
    assert_eq!(
        refused(&session, Deal::RepayBond(1)),
        MoneyRefusal::NoSuchBond
    );
    deal(&mut session, Deal::RepayBond(0));
    assert_eq!(session.player().cash, cash - 510_000.0);
    assert_eq!(session.assets().bonds, 0.0);
    assert_eq!(line(&session, Line::MiscCosts), -20_000.0);
    replays(&boot, &session);
}

#[test]
fn a_bond_runs_for_thirty_years_and_is_then_repaid_without_a_fee() {
    let mut session = game();
    deal(&mut session, Deal::IssueBond);
    months(&mut session, 30 * 12 - 1);
    assert_eq!(session.assets().bonds, 500_000.0);
    months(&mut session, 1);
    assert_eq!(session.date().map(|date| date.year), Some(1_870));
    assert_eq!(session.assets().bonds, 0.0);
    let due = MoneyNews::BondsDue {
        count: 1,
        sum: 500_000,
    };
    assert!(told(&session).contains(&due));
}

#[test]
fn the_month_is_charged_line_by_line_as_the_save_has_it() {
    // The control save's company of 1829 with $230,000 of stations: here with the four
    // that $200,000 build.
    let mut session = game();
    for at in [MINE_AT, TOWN_AT] {
        order(
            &mut session,
            SessionOrder::BuildStation { at, heading: 0.0 },
        );
    }
    let stations = session.assets().stations;
    assert_eq!(stations, 100_000.0);
    months(&mut session, 1);
    let near = |line_, wanted: f64| {
        let booked = line(&session, line_);
        assert!((booked - wanted).abs() < 0.01, "{line_:?} {booked}");
    };
    near(Line::StationMaintenance, -stations * 0.05 / 12.0);
    near(Line::Overhead, -500.0);
    near(Line::Salaries, -10_000.0 / 12.0);
    near(Line::TrackMaintenance, 0.0);
    // The chairman gets the salary, less what the broker asks.
    assert_eq!(purse(&session).cash, -10_000 + 833 - 53);
    // What the books lost is what their lines say.
    let books = session.books().unwrap();
    let lost = books.book_value(0).unwrap() - 1_100_000.0;
    assert!((lost - books.profit(0).unwrap()).abs() < 1e-6);
    let player = session.player();
    assert!((player.revenue - player.costs - lost).abs() < 1e-6);
}

#[test]
fn a_dividend_goes_to_all_who_have_shares_and_no_higher_than_the_board_allows() {
    let boot = game();
    let mut session = boot.clone();
    let most = session.most_dividend().unwrap();
    assert_eq!(most, 343, "a twentieth of $55 and a quarter more");
    assert_eq!(
        refused(&session, Deal::SetDividend(344)),
        MoneyRefusal::HighDividend { most }
    );
    deal(&mut session, Deal::SetDividend(200));
    let quote = session.quote(Deal::SetDividend(200)).unwrap();
    assert_eq!(quote.sum, 40_000);
    months(&mut session, 1);
    let (cash, own) = (session.player().cash, purse(&session).cash);
    let profit = session.books().unwrap().profit(0).unwrap();
    months(&mut session, 1);
    // March: $10,000 of it, of which the player has a tenth.
    let profit = session.books().unwrap().profit(0).unwrap() - profit;
    let paid = cash + profit - session.player().cash;
    assert!((paid - 10_000.0).abs() < 1e-6, "{paid}");
    let gained = purse(&session).cash - own;
    assert!(
        (1_000 + 833 - 53..=1_000 + 833).contains(&gained),
        "{gained}"
    );
    assert_eq!(session.books().unwrap().dividends_paid, 0.5);

    replays(&boot, &session);
}

#[test]
fn a_weak_company_pays_no_dividend() {
    let poor = event(
        1,
        Trigger::MonthEnd,
        always(),
        vec![Effect {
            operation: Operation::Set,
            ..effect(Action::CompanyCash, 0)
        }],
    );
    let mut session = with_events(opening_of(100_000), vec![poor]);
    months(&mut session, 2);
    assert!(told(&session).contains(&MoneyNews::DividendSuspended));
    assert_eq!(session.books().unwrap().dividend_rate, 0.0);
}

#[test]
fn new_shares_bring_cash_twice_a_year_and_are_bought_back() {
    let boot = game();
    let mut session = boot.clone();
    let quote = session.quote(Deal::IssueShares).unwrap();
    assert_eq!(quote.shares, 1_000);
    assert!(quote.price < 55);
    assert_eq!(quote.fee, quote.sum / 20);
    deal(&mut session, Deal::IssueShares);
    assert_eq!(session.player().cash as i64, quote.left);
    assert_eq!(session.books().unwrap().shares, 21_000);
    months(&mut session, 1);
    deal(&mut session, Deal::IssueShares);
    assert_eq!(
        refused(&session, Deal::IssueShares),
        MoneyRefusal::IssuedTwice
    );
    months(&mut session, 11);
    // A year after the first of them.
    assert!(session.quote(Deal::IssueShares).is_ok());
    let before = session.share_price().unwrap();
    let quote = session.quote(Deal::BuyBackShares).unwrap();
    assert!(quote.price > before);
    let cash = session.player().cash;
    deal(&mut session, Deal::BuyBackShares);
    let paid = (quote.sum + quote.fee) as f64;
    assert!((session.player().cash - cash + paid).abs() < 1.0);
    assert_eq!(session.books().unwrap().shares, 21_000);
    replays(&boot, &session);
}

#[test]
fn the_player_buys_on_margin_and_the_broker_calls_and_sells() {
    // A crash of the company's shares, a year on.
    let crash = event(
        1,
        Trigger::YearBeginning,
        always(),
        vec![effect(Action::Modifier("stock-price"), -88)],
    );
    let boot = with_events(opening_of(100_000), vec![crash]);
    let mut session = boot.clone();
    // Forty-five thousand can be spent, all of it borrowed: not a thousand shares more.
    assert_eq!(
        refused(&session, Deal::BuyShares(1_000)),
        MoneyRefusal::PlayerShort(Shortfall {
            cost: 55_000,
            cash: 45_000
        })
    );
    assert_eq!(
        refused(&session, Deal::BuyShares(500)),
        MoneyRefusal::BadLot { most: 1_000 }
    );
    assert_eq!(
        refused(&session, Deal::SellShares(2_000)),
        MoneyRefusal::BadLot { most: 1_000 }
    );
    let quote = session.quote(Deal::SellShares(1_000)).unwrap();
    assert!(quote.price < 55);
    deal(&mut session, Deal::SellShares(1_000));
    assert_eq!(purse(&session).shares, 1_000);
    assert_eq!(purse(&session).cash, quote.left);
    // With that cash they can be bought back.
    months(&mut session, 6);
    let quote = session.quote(Deal::BuyShares(1_000)).expect("affordable");
    assert!(quote.margin, "it takes borrowed money");
    deal(&mut session, Deal::BuyShares(1_000));
    assert_eq!(purse(&session).shares, 2_000);
    let owed = purse(&session).cash;
    assert!(owed < 0);

    // 1841: the shares fall to an eighth. The broker calls as the year begins.
    months(&mut session, 5);
    assert_eq!(purse(&session).called, None);
    months(&mut session, 1);
    assert_eq!(session.date().map(|date| date.year), Some(1_841));
    let news = told(&session);
    assert!(matches!(news.last(), Some(MoneyNews::MarginCall { short }) if *short > 0));
    assert_eq!(purse(&session).called, Some(12 + 2));
    // February goes by; as March begins the shares are sold, as many as it takes.
    let kept = session.clone();
    months(&mut session, 1);
    assert_eq!(purse(&session).shares, 2_000);
    months(&mut session, 1);
    let left = purse(&session).shares;
    assert!(left < 2_000, "{left}");
    let sold = MoneyNews::SoldByBroker {
        shares: 2_000 - left,
    };
    assert_eq!(told(&session).last(), Some(&sold));
    assert_eq!(purse(&session).called, None);
    // The open call is kept and goes on alike.
    replays(&boot, &kept);
    replays(&boot, &session);
}

#[test]
fn the_scenario_bars_its_deals_one_by_one() {
    let bars = Bars {
        trading: true,
        margin: true,
        stock: true,
        bonds: true,
        bankruptcy: true,
        dividend: true,
        ..Bars::default()
    };
    let every = [
        Deal::IssueBond,
        Deal::RepayBond(0),
        Deal::IssueShares,
        Deal::BuyBackShares,
        Deal::SetDividend(10),
        Deal::Bankruptcy,
        Deal::BuyShares(1_000),
        Deal::SellShares(1_000),
    ];
    let session = with_events(
        Opening {
            bars,
            ..opening_of(100_000)
        },
        Vec::new(),
    );
    for deal in every {
        assert_eq!(refused(&session, deal), MoneyRefusal::Barred, "{deal:?}");
    }
    // Margin alone: what the cash does for can be bought.
    let bars = Bars {
        margin: true,
        ..Bars::default()
    };
    let mut session = with_events(
        Opening {
            bars,
            ..opening_of(100_000)
        },
        Vec::new(),
    );
    deal(&mut session, Deal::SellShares(1_000));
    let refusal = refused(&session, Deal::BuyShares(1_000));
    assert!(
        matches!(refusal, MoneyRefusal::MarginBarred(_)),
        "{refusal:?}"
    );
    let empty = with_events(opening_of(0), Vec::new());
    assert_eq!(
        refused(&empty, Deal::SellShares(1_000)),
        MoneyRefusal::NoneHeld
    );
}

#[test]
fn a_judge_wants_two_years_of_losses_before_a_bankruptcy() {
    let mut session = game();
    deal(&mut session, Deal::IssueBond);
    assert_eq!(refused(&session, Deal::Bankruptcy), MoneyRefusal::NoLosses);
    months(&mut session, 24);
    // It earned a little on its cash and paid more for its bond.
    let books = session.books().unwrap();
    assert!(books.profit(1).unwrap() < 0.0 && books.profit(2).unwrap() < 0.0);
    let shares = books.shares;
    deal(&mut session, Deal::Bankruptcy);
    assert_eq!(session.player().cash, 0.0);
    assert_eq!(session.assets().bonds, 250_000.0);
    assert_eq!(session.books().unwrap().shares, shares * 3 / 2);
    assert_eq!(
        refused(&session, Deal::Bankruptcy),
        MoneyRefusal::BankruptBefore { until: 1_847 }
    );
    assert_eq!(
        refused(&session, Deal::IssueBond),
        MoneyRefusal::PoorCredit { rating: 0 }
    );
}

#[test]
fn the_overhead_and_the_salary_follow_a_railway_that_earns() {
    let mut session = game();
    railway(&mut session);
    train(&mut session, 6, &[MINE, TOWN]);
    months(&mut session, 12);
    let books = session.books().unwrap();
    let revenue = books.revenue(1).unwrap();
    assert!(revenue > 50_000.0, "{revenue}");
    assert_eq!(books.line(Line::ExpressRevenue, 1), Some(0.0));
    let sums = revenue as i32;
    let sums = (f64::from(sums) + books.profit(1).unwrap() * 1.6) as i32;
    let percent = f64::from((sums / 100_000).max(1)).sqrt();
    let overhead = (f64::from(sums) * percent * 0.01) as i32;
    assert_eq!(books.yearly_overhead, overhead.max(1_000));
    let [price, rating, _, salary] = books.figures(1).unwrap();
    assert!(price > 0.0 && (0.0..=10.0).contains(&rating));
    assert_eq!(salary, f64::from(books.chairman_salary));
    // The year is closed: the lines start again with January's charges.
    assert!(books.revenue(0).unwrap() < revenue);
    let ever = session.player().revenue;
    let lines = books.lifetime_sums()[0];
    assert!((ever - lines).abs() < 1e-6, "{ever} {lines}");
}

#[test]
fn dear_shares_are_split_and_the_player_has_as_many_more() {
    let gift = event(
        1,
        Trigger::CompanyStarted,
        always(),
        vec![effect(Action::CompanyCash, 9_000_000)],
    );
    let mut session = with_events(opening_of(100_000), vec![gift]);
    months(&mut session, 12);
    let split = told(&session).into_iter().find_map(|news| match news {
        MoneyNews::Split { into } => Some(i64::from(into)),
        _ => None,
    });
    let into = split.expect("a split");
    assert_eq!(purse(&session).shares, 2_000 * into);
    assert_eq!(i64::from(session.books().unwrap().shares), 20_000 * into);
    let price = session.share_price().unwrap();
    assert!((40..=101).contains(&price), "{price}");
    let [cash, stock] = purse(&session).years[0];
    assert!(stock > 100_000 && cash > -10_000, "{cash} {stock}");
}

#[test]
fn rules_ask_for_the_players_worth_and_events_change_it() {
    let rich = |id, medal, sum| {
        event(
            id,
            Trigger::WeekEnd,
            vec![at_least(Measure::PlayerNetWorth, sum)],
            vec![effect(Action::Win(medal), 1)],
        )
    };
    let gift = event(
        1,
        Trigger::MonthBeginning,
        vec![
            at_least(Measure::Always, 0),
            at_least(Measure::CurrentMonth, 3),
        ],
        vec![effect(Action::PlayerCash, 400_000)],
    );
    let boot = with_events(
        opening_of(100_000),
        vec![gift, rich(2, Medal::Gold, 450_000)],
    );
    assert!(boot.can_judge(Verdict::Won(Medal::Gold)));
    let standing = boot.standing(Verdict::Won(Medal::Gold));
    assert_eq!(standing[0].value, Some(100_000));
    let mut session = boot.clone();
    months(&mut session, 2);
    assert!(purse(&session).cash > 390_000);
    assert_eq!(session.outcome(), Outcome::Pending);
    months(&mut session, 1);
    let Outcome::Medal { medal, date } = session.outcome() else {
        panic!("{:?}", session.outcome());
    };
    assert_eq!((medal, date.month), (engine::session::Medal::Gold, 3));
    assert_eq!(session.left_out().unwrap().len(), 0);
    replays(&boot, &session);
}

#[test]
fn events_move_the_rates_the_credit_the_overhead_and_the_price() {
    let changes = [
        ("prime-rate", 2),
        ("credit-rating", 2),
        ("company-overhead", 50),
        ("stock-price", 10),
    ];
    let effects = changes.map(|(what, value)| effect(Action::Modifier(what), value));
    let news = event(1, Trigger::CompanyStarted, always(), effects.to_vec());
    let mut session = with_events(opening_of(100_000), vec![news]);
    assert_eq!(session.credit_rating(), Some(8));
    let quote = session.quote(Deal::IssueBond).unwrap();
    // Nine percent, and two points for the rating with the loan.
    assert!((quote.rate - 0.11).abs() < 0.011, "{}", quote.rate);
    assert_eq!(session.share_price(), Some(61));
    months(&mut session, 1);
    assert!((line(&session, Line::Overhead) + 750.0).abs() < 0.01);
}

#[test]
fn rules_know_this_years_sums_and_the_debt() {
    let measures = [
        Measure::CompanyDebt,
        Measure::CompanyTotalAssets,
        Measure::CompanyRevenue(Period::YearToDate),
        Measure::CompanyProfit(Period::YearToDate),
        Measure::PlayerCash,
        Measure::PlayerStockValue,
    ];
    let gold = event(
        1,
        Trigger::YearEnd,
        measures
            .map(|measure| at_least(measure, 2_000_000_000))
            .to_vec(),
        vec![effect(Action::Win(Medal::Gold), 1)],
    );
    let mut session = with_events(opening_of(100_000), vec![gold]);
    assert!(session.can_judge(Verdict::Won(Medal::Gold)));
    deal(&mut session, Deal::IssueBond);
    order(
        &mut session,
        SessionOrder::BuildStation {
            at: MINE_AT,
            heading: 0.0,
        },
    );
    let standing = session.standing(Verdict::Won(Medal::Gold));
    let values: Vec<i64> = standing.iter().map(|one| one.value.unwrap()).collect();
    let stock = 2_000 * session.share_price().unwrap();
    assert_eq!(values, [500_000, 50_000, 0, -10_000, -10_000, stock]);
}

/// An open bond, shares bought on margin and a year behind it: a session that is taken up
/// from its orders in the middle goes on to the same end.
#[test]
fn a_game_taken_up_in_the_middle_ends_alike() {
    let boot = game();
    let mut session = boot.clone();
    deal(&mut session, Deal::IssueBond);
    deal(&mut session, Deal::SetDividend(150));
    railway(&mut session);
    train(&mut session, 6, &[MINE, TOWN]);
    months(&mut session, 7);
    deal(&mut session, Deal::SellShares(1_000));
    session.step_ticks(TPM / 2);
    let mut again =
        Session::replay(boot.clone(), session.orders(), session.tick()).expect("replays");
    for one in [&mut session, &mut again] {
        months(one, 14);
        deal(one, Deal::IssueShares);
        months(one, 3);
    }
    assert_eq!(again.state_digest(), session.state_digest());
    replays(&boot, &session);
}
