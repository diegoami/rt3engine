//! Shares of another company, a merger with it, what is left of one that ended, and the end of
//! the player's own (#433), over the mine and the town of the other train tests.

mod beside;
mod old_line;
mod ore;

use beside::*;
use engine::money::{Deal, Loss, MoneyNews, MoneyRefusal};
use engine::rivals::Rivals;
use engine::session::{
    CompanyNews, FoundingRefusal, Outcome, Refusal, Session, SessionOrder, TakeDown, Voice,
    BUILT_STATION_BASE,
};
use engine::standing::{Railway, Railways};
use engine::track::{BuildTrackPath, Join, Stretch};
use old_line::*;
use ore::*;
use rt3_kit::companies::{Bond, Founding, Line, Range};
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{Comparison, Effect, Operation, Trigger};
use rt3_kit::money::Bars;
use rt3_kit::rivals as kit;

/// The numbers another company's stations have.
const THEIRS: usize = BUILT_STATION_BASE + OTHERS as usize * 1_000_000;

/// The other company with the old line, and a player who put in $400,000 to buy it.
fn rich(rivals: kit::Rivals) -> Session {
    rich_with(rivals, Bars::default(), Vec::new())
}

fn rich_with(
    rivals: kit::Rivals,
    bars: Bars,
    events: Vec<rt3_kit::events::scenario::ScenarioEvent>,
) -> Session {
    let railways = Railways {
        others: vec![old_railway()],
        ..Railways::default()
    };
    let rivals = Rivals::new(rivals).expect("one is there");
    begun_with((400_000, bars), Some(rivals), railways, events)
}

/// A condition that holds for each company, or each player, by which an event finds them.
fn always(measure: Measure) -> Vec<rt3_kit::events::scenario::Condition> {
    vec![asks(measure, Comparison::AtLeast, -2_000_000_000)]
}

fn deal(session: &mut Session, deal: Deal) {
    let order = SessionOrder::Deal(deal);
    let text = order.canonical();
    session
        .apply(order)
        .unwrap_or_else(|no| panic!("{text}: {no:?}"));
}

fn refused(session: &Session, deal: Deal) -> MoneyRefusal {
    let refusal = session.quote(deal).expect_err("refused");
    let before = session.state_digest();
    let mut tried = session.clone();
    let said = tried.apply(SessionOrder::Deal(deal));
    assert_eq!(said, Err(Refusal::Money(refusal.clone())));
    assert_eq!(tried.state_digest(), before);
    refusal
}

fn cash(session: &Session) -> i64 {
    session.purse().expect("a purse").cash
}

fn offer(price: i64) -> Deal {
    Deal::OfferMerger {
        company: OTHERS,
        price,
    }
}

fn buys(shares: i64) -> Deal {
    Deal::BuySharesOf {
        company: OTHERS,
        shares,
    }
}

fn sells(shares: i64) -> Deal {
    Deal::SellSharesOf {
        company: OTHERS,
        shares,
    }
}

/// Offers the most until it is taken, a year after each refusal.
fn merge(session: &mut Session) -> i64 {
    for _ in 0..10 {
        let most = session.outlook(OTHERS, 1).expect("it can be asked").most;
        deal(session, offer(most));
        if session.last_vote().expect("a vote").carried {
            return most;
        }
        session.step_ticks(YEAR);
    }
    panic!("nobody sells");
}

/// The same orders over a new game come to the same.
fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick());
    let again = again.expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

#[test]
fn the_player_buys_and_sells_shares_of_another_company() {
    let boot = rich(others(200_000.0));
    let mut session = boot.clone();
    assert_eq!(session.shares_of(OTHERS), 0);
    deal(&mut session, Deal::SellShares(1_000));
    let (before, price) = (cash(&session), only(&session).share_price);
    assert!(before > 50_000 && price > 10, "{before} {price}");
    let quote = session.quote(buys(1_000)).expect("affordable");
    assert!(quote.price > price, "a purchase drives the price up");
    assert_eq!(
        (quote.sum, quote.fee),
        (quote.price * 1_000, quote.price * 20)
    );
    deal(&mut session, buys(1_000));
    assert_eq!(cash(&session), before - quote.sum - quote.fee);
    assert_eq!(cash(&session), quote.left);
    assert_eq!(session.shares_of(OTHERS), 1_000);
    assert_eq!(only(&session).share_price, quote.price);
    // It counts among what the player owns, and secures what they borrow.
    let own = session
        .purse()
        .unwrap()
        .net_worth(session.share_price().unwrap());
    assert_eq!(session.net_worth(), Some(own + quote.price * 1_000));
    assert_eq!(
        refused(&session, buys(2_000)),
        MoneyRefusal::BadLot { most: 1_000 }
    );
    assert_eq!(
        refused(&session, sells(500)),
        MoneyRefusal::BadLot { most: 1_000 }
    );
    let quote = session.quote(sells(1_000)).expect("held");
    deal(&mut session, sells(1_000));
    assert_eq!((cash(&session), session.shares_of(OTHERS)), (quote.left, 0));
    // Not of no company, nor by this order of the player's own.
    for company in [3, 9] {
        let other = Deal::BuySharesOf {
            company,
            shares: 1_000,
        };
        assert_eq!(refused(&session, other), MoneyRefusal::NoSuchCompany);
    }
    replays(&boot, &session);
}

#[test]
fn a_dividend_is_paid_to_all_who_hold_shares() {
    let mut rivals = others(900_000.0);
    // A young company pays one before it has earned any.
    let books = &mut rivals.companies[0].books;
    (books.dividend_rate, books.founded_year) = (1.0, 1_840);
    let mut session = rich(rivals);
    deal(&mut session, Deal::SellShares(1_000));
    deal(&mut session, buys(1_000));
    deal(&mut session, Deal::SetDividend(0));
    let holder = |session: &Session| session.holders_of(OTHERS).0;
    assert!(holder(&session).contains(&("A Holder".to_string(), 3_000)));
    // As March begins: a quarter of a dollar for each of a thousand shares, with a salary
    // of $833 a month and less than $100 of interest for what was borrowed.
    session.step_ticks(TPM);
    let before = cash(&session);
    session.step_ticks(TPM);
    let more = cash(&session) - before;
    assert!((983..1_083).contains(&more), "{more}");
}

#[test]
fn borrowed_shares_are_sold_by_the_broker() {
    let mut session = rich(others(200_000.0));
    // Bought on nothing but the own shares, as far as a broker goes.
    while session.quote(buys(1_000)).is_ok() {
        deal(&mut session, buys(1_000));
    }
    let held = session.shares_of(OTHERS);
    assert!(held >= 1_000 && cash(&session) < 0);
    let power = session.purchasing_power().unwrap();
    assert!(power >= 0);
    // The price of both falls with the economy's and the company's: here an event takes the
    // player's cash.
    let boot = rich_with(
        others(200_000.0),
        Bars::default(),
        vec![event(
            1,
            Trigger::MonthBeginning,
            always(Measure::PlayerCash),
            vec![effect(Action::PlayerCash, -600_000)],
        )],
    );
    let mut session = boot.clone();
    while session.quote(buys(1_000)).is_ok() {
        deal(&mut session, buys(1_000));
    }
    let own = session.purse().unwrap().shares;
    session.step_ticks(TPM);
    let news = |session: &Session| -> Vec<MoneyNews> {
        let news = session.news().iter();
        news.filter_map(|said| match said.voice {
            Voice::Money(news) => Some(news),
            _ => None,
        })
        .collect()
    };
    assert!(matches!(news(&session)[..], [MoneyNews::MarginCall { .. }]));
    session.step_ticks(2 * TPM);
    // The other company's go first, and all of them, before one of the player's own does.
    assert_eq!(session.shares_of(OTHERS), 0);
    let sold = news(&session)[1..].to_vec();
    assert!(
        matches!(
            sold[0],
            MoneyNews::SoldOthersByBroker {
                company: OTHERS,
                ..
            }
        ) || matches!(
            sold[1],
            MoneyNews::SoldOthersByBroker {
                company: OTHERS,
                ..
            }
        ),
        "{sold:?}"
    );
    assert!(session.purse().unwrap().shares < own);
    replays(&boot, &session);
}

#[test]
fn shareholders_vote_and_a_refusal_lasts_a_year() {
    let boot = rich(chaired(200_000.0));
    let mut session = boot.clone();
    let one = only(&session);
    let (price, shares) = (one.share_price, i64::from(one.books.shares));
    let outlook = session.outlook(OTHERS, price).expect("it can be asked");
    assert_eq!((outlook.least, outlook.most), (price, price * 2));
    assert_eq!((outlook.shares, outlook.yours), (shares, 0));
    assert_eq!(outlook.public, shares - 3_000, "the chairman has 3,000");
    // At today's price hardly anybody is for it.
    assert!(outlook.likely[1] < shares / 2, "{outlook:?}");
    for wrong in [price - 1, price * 2 + 1] {
        assert_eq!(
            refused(&session, offer(wrong)),
            MoneyRefusal::OfferOutOfRange {
                least: price,
                most: price * 2
            }
        );
    }
    let before = (session.player().cash, session.changes_by_others());
    deal(&mut session, offer(price));
    let vote = session.last_vote().expect("a vote").clone();
    assert!(!vote.carried);
    assert!(vote.votes * 2 <= vote.shares);
    let chairman = ("A Holder".to_string(), 3_000, false);
    assert_eq!(vote.players, [chairman]);
    assert_eq!(vote.votes, vote.public[1]);
    assert!((outlook.likely[0]..=outlook.likely[1]).contains(&vote.public[1]));
    assert_eq!(
        told(&session).last(),
        Some(&CompanyNews::Voted {
            company: OTHERS,
            price,
            carried: false,
            vote: 0
        })
    );
    // An offer costs nothing.
    assert_eq!((session.player().cash, session.changes_by_others()), before);
    assert_eq!(
        refused(&session, offer(price)),
        MoneyRefusal::CoolingOff { months: 12 }
    );
    session.step_ticks(11 * TPM);
    let price = only(&session).share_price;
    assert_eq!(
        refused(&session, offer(price)),
        MoneyRefusal::CoolingOff { months: 1 }
    );
    session.step_ticks(TPM);
    let price = only(&session).share_price;
    assert!(session.quote(offer(price)).is_ok());
    replays(&boot, &session);
}

#[test]
fn a_map_can_bar_a_merger_and_money_can() {
    let merging = Bars {
        merging: true,
        ..Bars::default()
    };
    let session = rich_with(others(0.0), merging, Vec::new());
    let price = only(&session).share_price;
    assert_eq!(refused(&session, offer(price)), MoneyRefusal::Barred);
    let trading = Bars {
        trading: true,
        ..Bars::default()
    };
    let session = rich_with(others(0.0), trading, Vec::new());
    assert_eq!(refused(&session, buys(1_000)), MoneyRefusal::Barred);
    assert!(session.quote(offer(price)).is_ok(), "that bars no merger");
    // $1,100,000 do not do for it.
    let rivals = Rivals::new(others(2_000_000.0)).expect("one is there");
    let session = begun_beside(Some(rivals), old_railway(), Vec::new());
    let most = session.outlook(OTHERS, 1).unwrap().most;
    let refusal = refused(&session, offer(most));
    assert!(
        matches!(&refusal, MoneyRefusal::CompanyShort(short) if short.cash == 1_100_000),
        "{refusal:?}"
    );
    // A game of the version before has none of it.
    let old = Rivals::of_version(others(0.0), 2);
    let old = begun_beside(old, old_railway(), Vec::new());
    assert!(!old.deals_in_others());
    for deal in [offer(most), buys(1_000)] {
        assert_eq!(refused(&old, deal), MoneyRefusal::NotInThisGame);
    }
}

/// All that is the other company's is the player's after a merger, and stays where it was;
/// what the player has keeps its numbers.
#[test]
fn a_merger_hands_over_track_stations_trains_and_books() {
    let mut rivals = chaired(200_000.0);
    let bond = Bond {
        principal: 500_000,
        due_year: 1_860,
        rate: 0.09,
    };
    rivals.companies[0].books.bonds = vec![bond];
    rivals.companies[0]
        .books
        .set_balance(Line::Bonds, -500_000.0);
    let boot = rich(rivals);
    let mut session = boot.clone();
    // A line of the player's own beside theirs.
    let own = [0, 1].map(|index| {
        let at = [900.0 + 1_300.0 * f64::from(index), 2_300.0];
        let order = SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        };
        session.apply(order).expect("room");
        session.built_stations().last().unwrap().id
    });
    let way = session.way_between(own[0], own[1], Default::default());
    let way = SessionOrder::BuildTrackPath(way.expect("a way"));
    session.apply(way).expect("laid");
    let train = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); 3],
    };
    session.apply(train).expect("bought");
    let sent = SessionOrder::AssignSchedule {
        train: 1,
        stops: own.to_vec(),
        dwell_ticks: 5,
    };
    session.apply(sent).expect("a way");
    session.step_ticks(45);

    let theirs = only(&session);
    let drawn = |session: &Session, id: usize| {
        let trains = session.trains();
        let train = trains.iter().find(|one| one.id == id).expect("a train");
        train.drawn.expect("under way").movement.position().1
    };
    let places: Vec<[f64; 3]> = theirs
        .trains
        .iter()
        .map(|one| one.drawn.expect("under way").movement.position().1)
        .collect();
    let (count, shares) = (places.len(), i64::from(theirs.books.shares));
    let their = |line| theirs.books.line(line, 0).unwrap();
    let worth = [Line::Cash, Line::Track, Line::Stations, Line::Trains].map(their);
    let pieces = session.others()[0].count();
    let before = session.assets();
    let paths = session.network().paths().to_vec();
    let own_place = drawn(&session, 1);
    assert_eq!(theirs.chairman, Some("A Holder"));
    let miles = session.track_pieces(None);
    let mut asked = 0;
    // The vote can go against it: then it is asked again of a copy with another price.
    let price = loop {
        let most = session.outlook(OTHERS, 1).unwrap().most - asked;
        let mut tried = session.clone();
        deal(&mut tried, offer(most));
        if tried.last_vote().unwrap().carried {
            session = tried;
            break most;
        }
        asked += 1;
        assert!(asked < 10, "nobody sells");
    };

    // The money: all shares at the price, against its cash; its bonds are the player's.
    let after = session.assets();
    assert_eq!(after.cash, before.cash - (shares * price) as f64 + worth[0]);
    assert_eq!(after.track, before.track + worth[1]);
    assert_eq!(after.stations, before.stations + worth[2]);
    assert_eq!(after.trains, before.trains + worth[3]);
    assert_eq!(after.bonds, 500_000.0);
    assert_eq!(session.books().unwrap().bonds, [bond]);
    // It is gone as a company, and its chairman was paid for their shares.
    let gone = only(&session);
    assert!(gone.ended.is_some() && gone.bought && gone.trains.is_empty());
    assert_eq!(
        (gone.miles, gone.stations.len(), gone.share_price),
        (0, 0, 0)
    );
    assert!(session.others().is_empty());
    let vote = session.last_vote().unwrap();
    assert_eq!((vote.name.as_str(), vote.shares), ("Old Line", shares));

    // What stood of theirs comes before what the player laid.
    let network = session.network();
    assert_eq!(network.standing_lines().map(|lines| lines.len()), Some(2));
    assert_eq!(network.paths()[2..], paths[..]);
    assert_eq!(session.standing_count(None), pieces);
    assert_eq!(
        session.track_pieces(None),
        miles + pieces.pieces + pieces.double
    );
    let ids: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    assert_eq!(ids, [own[0], own[1], THEIRS, THEIRS + 1]);
    assert_eq!(session.next_station_id(), own[1] + 1);
    // Every train is where it was. Theirs have the player's next numbers.
    assert_eq!(session.trains().len(), 1 + count);
    assert_eq!(drawn(&session, 1), own_place);
    for (index, place) in places.iter().enumerate() {
        assert_eq!(drawn(&session, 2 + index), *place);
    }
    replays(&boot, &session);

    // All of it works on: the trains are paid, and what serves a train serves theirs.
    let (revenue, tick) = (session.player().revenue, session.tick());
    session.step_ticks(YEAR);
    assert!(session.player().revenue > revenue && session.tick() > tick);
    assert_eq!(session.services(), [1]);
    replays(&boot, &session);
}

/// What was bought is the player's to build on, to send trains over, to undo and to take down.
#[test]
fn every_order_works_on_what_was_bought() {
    let boot = rich(others(200_000.0));
    let mut session = boot.clone();
    merge(&mut session);
    let undo = session.apply(SessionOrder::RemoveLastBuild);
    assert!(undo.is_err(), "no undo reaches a merger");
    // Track runs on from the end of their line, and is undone.
    let kept = session.network().paths().to_vec();
    let grown = SessionOrder::BuildTrackPath(BuildTrackPath {
        joins: [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
        ..onward()
    });
    session.apply(grown.clone()).expect("their line runs on");
    session
        .apply(SessionOrder::RemoveLastBuild)
        .expect("undone");
    assert_eq!(session.network().paths(), kept);
    session.apply(grown).expect("again");
    // A station on it has the player's own next number, and a train goes there.
    let end = session.network().paths()[2].clone();
    let on = SessionOrder::BuildStationOnTrack {
        path: 2,
        at: [end[1][0], end[1][1]],
        flipped: false,
        size: Default::default(),
    };
    session.apply(on).expect("room");
    let station = session.built_stations().last().unwrap().id;
    assert_eq!(station, BUILT_STATION_BASE);
    let train = session.trains()[0].id;
    let sent = SessionOrder::AssignSchedule {
        train,
        stops: vec![THEIRS, station],
        dwell_ticks: 5,
    };
    session.apply(sent).expect("their track leads there");
    // A second track beside theirs.
    let far = Stretch {
        path: 0,
        from: 2,
        to: 5,
    };
    let double = SessionOrder::DoubleTrack {
        stretches: vec![far],
    };
    let cash = session.player().cash;
    session.apply(double).expect("a second track");
    assert!(session.player().cash < cash);
    session
        .apply(SessionOrder::RemoveLastBuild)
        .expect("undone");
    assert_eq!(session.player().cash, cash);
    // The tower goes, then the branch, each for its part of what the books have.
    let before = session.assets();
    let tower = session
        .check_take_down(&TakeDown::Service(1))
        .expect("it can go");
    assert!(tower.written_off > 0.0);
    session.apply(TakeDown::Service(1).order()).expect("gone");
    assert_eq!(
        session.assets().stations,
        before.stations - tower.written_off
    );
    assert!(session.services().is_empty());
    let branch = TakeDown::Track(vec![Stretch {
        path: 1,
        from: 0,
        to: 9,
    }]);
    session.apply(branch.order()).expect("nothing runs there");
    assert_eq!(session.network().paths().len(), 2);
    let station = TakeDown::Station(THEIRS + 1);
    session.apply(station.order()).expect("theirs can go");
    assert!(session
        .built_stations()
        .iter()
        .all(|one| one.id != THEIRS + 1));
    session.step_ticks(3 * TPM);
    replays(&boot, &session);
    // A new game has them beside the player again.
    session.reset();
    assert_eq!(session.state_digest(), boot.state_digest());
}

/// The player had a railway of the map's, with a tower: both lists of buildings are one.
#[test]
fn a_railway_that_stood_takes_in_another_that_did() {
    let mut own = Railway {
        company: 3,
        lines: vec![line(|_| engine::standing::Piece::plain(), 2_600.0)],
        ..old_line()
    };
    for one in &mut own.buildings {
        one.at[1] = 2_550.0;
        one.on = one.on.map(|(line, at)| (line, [at[0], 2_600.0]));
        one.slot += 10;
    }
    let railways = Railways {
        own: Some(own),
        others: vec![old_railway()],
        ..Railways::default()
    };
    let rivals = Rivals::new(others(200_000.0)).expect("one is there");
    let bars = Bars::default();
    let boot = begun_with((400_000, bars), Some(rivals), railways, Vec::new());
    let mut session = boot.clone();
    let (trains, services) = (session.trains().len(), session.services());
    assert_eq!((trains, services), (1, vec![1]));
    let value = session.assets();
    let theirs = session.others()[0].clone();
    merge(&mut session);
    assert_eq!(session.services(), [1, 4]);
    let all = session.own_standing().expect("both");
    assert_eq!(all.buildings.len(), 6);
    assert_eq!(all.buildings[4].on.map(|(line, _)| line), Some(1));
    assert_eq!(all.buildings[4].at, theirs.buildings[1].at);
    let more = session.assets().stations - value.stations;
    assert!((more - 180_000.0).abs() < 1e-6, "{more}");
    let first: Vec<bool> = (session.built_stations().iter())
        .map(|one| session.stood(one.id))
        .collect();
    assert_eq!(first, [true, true, false, false]);
    // Two stations of one name can be told apart.
    let labels: Vec<&str> = (session.built_stations().iter())
        .map(|one| one.label.as_str())
        .collect();
    assert_eq!(labels, ["Pit", "Market", "Pit 2", "Market 2"]);
    let tower = TakeDown::Service(4);
    session.apply(tower.order()).expect("their tower goes");
    assert_eq!(session.services(), [1]);
    session.step_ticks(TPM);
    replays(&boot, &session);
}

/// What stands of a company that was wound up is sold for two thirds of what it cost.
#[test]
fn what_is_left_of_a_company_can_be_bought() {
    // An event of the second month ends it.
    let ends = Effect {
        operation: Operation::Set,
        ..effect(Action::DeactivateCompany, 1)
    };
    let mut end = event(
        1,
        Trigger::MonthBeginning,
        vec![asks(Measure::CompanyId, Comparison::Equal, OTHERS as i32)],
        vec![ends],
    );
    end.companies = rt3_kit::events::scenario::Tested::Computer;
    let boot = rich_with(others(200_000.0), Bars::default(), vec![end]);
    let mut session = boot.clone();
    let buy = Deal::BuyRailway { company: OTHERS };
    assert_eq!(refused(&session, buy), MoneyRefusal::NoSuchCompany);
    session.step_ticks(TPM);
    let one = only(&session);
    assert!(one.ended.is_some() && !one.bought && one.miles > 0);
    let price = session.price_of_what_is_left(OTHERS).expect("it stands");
    assert_eq!(price, (580_000.0 * 0.66666) as i64);
    assert_eq!(session.quote(buy).unwrap().sum, price);
    assert_eq!(refused(&session, buys(1_000)), MoneyRefusal::NoSuchCompany);
    let cash = session.player().cash;
    deal(&mut session, buy);
    assert_eq!(session.player().cash, cash - price as f64);
    let assets = session.assets();
    assert!((assets.track - 400_000.0 * 0.66666).abs() < 1e-6);
    assert!((assets.stations - 180_000.0 * 0.66666).abs() < 1e-6);
    assert_eq!(session.built_stations().len(), 2);
    assert!(session.others().is_empty() && session.trains().is_empty());
    assert_eq!(
        told(&session).last(),
        Some(&CompanyNews::Salvaged {
            company: OTHERS,
            price
        })
    );
    // Once.
    assert_eq!(refused(&session, buy), MoneyRefusal::NoSuchCompany);
    let train = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); 3],
    };
    session.apply(train).expect("bought");
    let sent = SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![THEIRS, THEIRS + 1],
        dwell_ticks: 5,
    };
    session.apply(sent).expect("trains run on it again");
    session.step_ticks(YEAR);
    assert!(session.player().trips > 0);
    replays(&boot, &session);
}

/// The company is in debt and earns nothing: two years bring the creditors' warning, and the
/// third the end.
#[test]
fn the_players_company_is_warned_and_wound_up() {
    let drained = |bars: Bars| {
        let mut costs = event(
            1,
            Trigger::MonthBeginning,
            always(Measure::CompanyCash),
            vec![effect(Action::CompanyCash, -3_000_000)],
        );
        costs.companies = rt3_kit::events::scenario::Tested::Human;
        begun_with((100_000, bars), None, Railways::default(), vec![costs])
    };
    let boot = drained(Bars::default());
    let mut session = boot.clone();
    let news = |session: &Session| -> Vec<(MoneyNews, u32)> {
        let news = session.news().iter();
        news.filter_map(|said| match said.voice {
            Voice::Money(news) => Some((news, said.date.year)),
            _ => None,
        })
        .filter(|(news, _)| {
            matches!(
                news,
                MoneyNews::ShareholdersWarn | MoneyNews::CreditorsWarn | MoneyNews::CompanyLost(_)
            )
        })
        .collect()
    };
    while session.company_lost().is_none() {
        session.step_ticks(TPM);
        assert!(session.month() < 60, "{:?}", news(&session));
    }
    let said = news(&session);
    // Told as the next year begins.
    let wanted = [
        (MoneyNews::CreditorsWarn, 1_842),
        (MoneyNews::CompanyLost(Loss::WoundUp), 1_843),
    ];
    assert_eq!(said, wanted);
    assert_eq!(session.purse().unwrap().shares, 0);
    // The scenario is not lost by it (`money` 6), and nothing else asks for more here.
    assert_eq!(session.outcome(), Outcome::Pending);
    // Nobody takes orders for a company that is gone, and the clock runs on.
    let order = SessionOrder::BuildTracksideStation {
        at: MINE_AT,
        heading: 0.0,
        size: Default::default(),
    };
    assert_eq!(session.apply(order), Err(Refusal::NoCompany));
    assert_eq!(
        refused_at(&session, Deal::IssueBond),
        MoneyRefusal::NoCompany
    );
    session.step_ticks(YEAR);
    replays(&boot, &session);
    // A map can keep both from it.
    let barred = Bars {
        dismissal: true,
        ..Bars::default()
    };
    let mut session = drained(barred);
    session.step_ticks(6 * YEAR);
    assert_eq!(session.company_lost(), None);
    assert_eq!(news(&session), []);
}

/// A railway without trains: after two years without a profit the shareholders, who have nine
/// shares in ten, give the player one more.
#[test]
fn the_player_is_dismissed_by_the_shareholders() {
    let boot = begun_with(
        (100_000, Bars::default()),
        None,
        Railways::default(),
        Vec::new(),
    );
    let mut session = boot.clone();
    for x in [900.0, 2_300.0] {
        let at = [x, 2_300.0];
        let order = SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        };
        session.apply(order).expect("room");
    }
    let train = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); 3],
    };
    session.apply(train).expect("bought");
    let mut warned = None;
    while session.company_lost().is_none() {
        session.step_ticks(YEAR);
        let last = session
            .news()
            .last()
            .map(|said| (said.voice, said.date.year));
        if let Some((Voice::Money(MoneyNews::ShareholdersWarn), year)) = last {
            warned = Some(year);
        }
        assert!(session.month() < 12 * 12, "never");
    }
    assert_eq!(session.company_lost(), Some(Loss::Dismissed));
    let date = session.company_lost_on().unwrap();
    assert_eq!((warned, date.month), (Some(date.year), 12), "a year before");
    assert_eq!(session.outcome(), Outcome::Pending);
    // The company goes on without them, and their shares are still theirs to sell.
    assert_eq!(session.trains().len(), 1);
    let (held, before) = (session.purse().unwrap().shares, cash(&session));
    assert!(held > 0);
    session.step_ticks(TPM);
    assert!((cash(&session) - before).abs() < 800, "no salary any more");
    deal(&mut session, Deal::SellShares(1_000));
    assert_eq!(session.purse().unwrap().shares, held - 1_000);
    assert_eq!(
        session.quote(Deal::BuyShares(1_000)),
        Err(MoneyRefusal::NoCompany)
    );
    replays(&boot, &session);
}

/// A company that costs $3,000,000 a month is wound up in three years. `purse` is what its
/// player has.
fn wound_up(purse: i64) -> (Session, Session) {
    let mut costs = event(
        1,
        Trigger::MonthBeginning,
        always(Measure::CompanyCash),
        vec![effect(Action::CompanyCash, -3_000_000)],
    );
    costs.companies = rt3_kit::events::scenario::Tested::Human;
    let boot = begun_with(
        (100_000, Bars::default()),
        None,
        Railways::default(),
        vec![costs, {
            let mut gift = event(
                2,
                Trigger::YearEnd,
                always(Measure::CompanyCash),
                vec![effect(Action::PlayerCash, purse as i32)],
            );
            gift.players = rt3_kit::events::scenario::Tested::Human;
            gift
        }],
    );
    let mut session = boot.clone();
    while session.company_lost().is_none() {
        session.step_ticks(TPM);
        assert!(session.month() < 60, "never");
    }
    (boot, session)
}

/// Who has lost their company founds another with what they have, and runs it as the first
/// (`docs/evidence/without-a-company-v1.md`).
#[test]
fn a_player_without_a_company_founds_another() {
    let (boot, mut session) = wound_up(200_000);
    // As a kept game has it, whose state is written down before each order: what the game
    // began with is in the digest, and not what the new company did.
    session.state_digest();
    let old = session.company_lost_on().expect("lost");
    assert!(session.may_found());
    let own = session.own_money_to_found_with().expect("enough");
    let outside = Range::outside_for(own.most, session.reputation());
    let order = |own: i64, outside: i64| SessionOrder::FoundCompany {
        own,
        outside,
        name: "Second Try".to_string(),
        emblem: 2,
    };
    let purse = session.purse().expect("a purse").cash;
    let reputation = session.reputation();
    // The public gives less to one who did badly than to somebody nobody knows.
    assert!(session.reputation() < 0, "{}", session.reputation());
    let first = Range::outside(own.most).most;
    assert!(outside.most < first, "{outside:?} and {first}");
    assert!(matches!(
        session.apply(order(own.most, first)),
        Err(Refusal::Founding(FoundingRefusal::NotOffered { .. }))
    ));
    session
        .apply(order(own.most, outside.most))
        .expect("a company");
    assert_eq!(session.company_lost(), None);
    assert_eq!(session.outcome(), Outcome::Pending);
    assert_eq!(session.company_name(), Some("Second Try"));
    assert!(!session.may_found(), "one at a time");
    let books = session.books().expect("books");
    let founding = Founding::chosen_by(purse, reputation, own.most, outside.most);
    let founding = founding.expect("as it was offered");
    assert_eq!(books.shares as i64, founding.shares);
    assert_eq!(books.cash(), founding.cash as f64);
    let now = session.purse().expect("a purse");
    assert_eq!(
        (now.cash, now.shares),
        (purse - founding.paid, founding.founders)
    );
    // It builds, buys and earns as any does.
    let built = SessionOrder::BuildTracksideStation {
        at: MINE_AT,
        heading: 0.0,
        size: Default::default(),
    };
    session.apply(built).expect("a station of the new company");
    session.step_ticks(2 * TPM);
    assert_eq!(session.company_lost(), None);
    assert!(session.date().expect("a date").year >= old.year);
    replays(&boot, &session);
}

/// Without $80,000 nobody founds one, and by the rules before `money` 6 nobody at all.
#[test]
fn a_poor_player_founds_none_and_a_kept_game_ends() {
    let (_, session) = wound_up(0);
    assert!(session.purse().expect("a purse").cash < 80_000);
    assert!(!session.may_found());
    let order = SessionOrder::FoundCompany {
        own: 80_000,
        outside: 400_000,
        name: String::new(),
        emblem: 0,
    };
    let too_late = Refusal::Founding(FoundingRefusal::TooLate);
    assert_eq!(session.clone().apply(order), Err(too_late));
}

fn refused_at(session: &Session, deal: Deal) -> MoneyRefusal {
    session.quote(deal).expect_err("refused")
}

#[test]
fn others_deal_in_the_shares_of_all_companies() {
    // A chairman with $75,000 of their own beside the company's.
    let mut rivals = chaired(900_000.0);
    rivals.players[0].cash = 75_000;
    let boot = rich(rivals.clone());
    let mut session = boot.clone();
    session.step_ticks(6 * TPM);
    let holds = |session: &Session, company: u32| -> i64 {
        let (holders, _) = session.holders_of(company);
        let held = holders.iter().filter(|(name, _)| name == "A Holder");
        held.map(|(_, shares)| *shares).sum()
    };
    let all = |session: &Session| holds(session, OTHERS) + holds(session, 3);
    assert!(
        all(&session) > 3_000,
        "they bought some of what costs less than it is worth"
    );
    session.step_ticks(2 * YEAR);
    replays(&boot, &session);
    // Not where the map bars it.
    let trading = Bars {
        trading: true,
        ..Bars::default()
    };
    let mut session = rich_with(rivals.clone(), trading, Vec::new());
    session.step_ticks(2 * YEAR - TPM);
    assert_eq!(all(&session), 3_000);
    // As the year turns the company's stock may split, its price being over $100: then what they
    // hold grows as all shares do, and by nothing else.
    let shares = |session: &Session| -> i64 {
        let one = (session.rivals().into_iter()).find(|one| one.id == OTHERS);
        i64::from(one.expect("it stands").books.shares)
    };
    let before = shares(&session);
    session.step_ticks(TPM);
    assert_eq!(all(&session) * before, 3_000 * shares(&session));
    // One without a company who means to found one keeps the money for it.
    rivals.companies[0].chairman = None;
    let mut session = rich(rivals);
    session.step_ticks(6 * TPM);
    assert_eq!(all(&session), 3_000);
}

/// A company that a chairman lost to a merger makes them a player without one.
#[test]
fn the_last_company_left_is_the_players() {
    let mut count = event(
        1,
        Trigger::MonthEnd,
        vec![asks(Measure::Companies, Comparison::Equal, 1)],
        vec![effect(Action::Win(rt3_kit::events::kind::Medal::Gold), 1)],
    );
    count.companies = rt3_kit::events::scenario::Tested::Human;
    let mut rivals = chaired(200_000.0);
    rivals.building.one_company = true;
    let mut session = rich_with(rivals, Bars::default(), vec![count]);
    session.step_ticks(TPM);
    assert_eq!(session.outcome(), Outcome::Pending);
    merge(&mut session);
    session.step_ticks(TPM);
    assert!(
        matches!(session.outcome(), Outcome::Medal { .. }),
        "{:?}",
        session.outcome()
    );
    assert_eq!(session.company_lost(), None::<Loss>);
}

/// What an event left in the books of a company that lost its railway comes with it: with the
/// thing in one hand and its value in the other, both are the buyer's in the end (#575).
#[test]
fn the_value_of_what_was_seized_comes_with_the_company() {
    use rt3_kit::events::kind::Belongings::{Stations, Track};
    let seize = |actions: Vec<Effect>| {
        let own = vec![asks(Measure::CompanyId, Comparison::Equal, 3)];
        event(1, Trigger::MonthBeginning, own, actions)
    };
    let effects = [Track, Stations].map(|what| effect(Action::Confiscate(what), 1));
    let bars = Bars::default();
    let mut session = rich_with(others(200_000.0), bars, vec![seize(effects.to_vec())]);
    session.step_ticks(TPM);
    let track = |session: &Session| session.books().unwrap().line(Line::Track, 0).unwrap();
    assert!(session.track_pieces(None) > 0, "it has the line");
    assert_eq!(track(&session), 0.0, "and none of its value");
    let theirs = only(&session).books.line(Line::Track, 0).unwrap();
    assert!(theirs > 300_000.0);
    merge(&mut session);
    assert!((track(&session) - theirs).abs() < 1e-6);
}
