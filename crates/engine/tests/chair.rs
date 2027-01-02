//! A vote that makes the player chairman of another company (`docs/evidence/mergers-v1.md`),
//! over the mine and the town of the other train tests.

mod beside;
mod old_line;
mod ore;

use beside::*;
use engine::money::{Deal, MoneyRefusal};
use engine::rivals::Rivals;
use engine::session::{CompanyNews, Outcome, Refusal, Session, SessionOrder, BUILT_STATION_BASE};
use ore::*;
use rt3_kit::companies::{Line, Range};
use rt3_kit::money::Bars;

/// The numbers another company's stations have, and that of the player's own.
const THEIRS: usize = BUILT_STATION_BASE + OTHERS as usize * 1_000_000;
const OWN: u32 = 3;
const CHAIR: Deal = Deal::TakeOver { company: OTHERS };

/// A chairman who does so well or badly, over a game with some bars.
fn game_with(performance: i32, bars: Bars) -> Session {
    game_of([400_000, 200_000], performance, bars)
}

/// The same for a player with so much money, and a company with so much.
fn game_of([cash, theirs]: [i64; 2], performance: i32, bars: Bars) -> Session {
    let mut rivals = chaired(theirs as f64);
    rivals.companies[0].books.performance = performance;
    let rivals = Rivals::new(rivals).expect("one is there");
    begun_with(
        (cash, bars),
        Some(rivals),
        railways_of(old_railway()),
        Vec::new(),
    )
}

fn order(session: &mut Session, order: SessionOrder) {
    let text = order.canonical();
    let done = session.apply(order);
    done.unwrap_or_else(|no| panic!("{text}: {no:?}"));
}

/// Buys so many thousand shares of the other company.
fn buy(session: &mut Session, thousands: usize) {
    for _ in 0..thousands {
        let (company, shares) = (OTHERS, 1_000);
        order(
            session,
            SessionOrder::Deal(Deal::BuySharesOf { company, shares }),
        );
    }
}

fn refused(session: &Session) -> MoneyRefusal {
    let refusal = session.quote(CHAIR).expect_err("refused");
    let mut tried = session.clone();
    let said = tried.apply(SessionOrder::Deal(CHAIR));
    assert_eq!(said, Err(Refusal::Money(refusal.clone())));
    assert_eq!(tried.state_digest(), session.state_digest());
    refusal
}

fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick());
    let again = again.expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

/// A line of the player's own with a train, beside the old one. Its stations.
fn own_line(session: &mut Session, y: f64) -> [usize; 2] {
    let own = [0, 1].map(|index| {
        let at = [900.0 + 1_300.0 * f64::from(index), y];
        let station = SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        };
        order(session, station);
        session.built_stations().last().unwrap().id
    });
    let way = session.way_between(own[0], own[1], Default::default());
    order(session, SessionOrder::BuildTrackPath(way.expect("a way")));
    own
}

fn buy_a_train(session: &mut Session, stops: [usize; 2]) -> usize {
    let train = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); 3],
    };
    order(session, train);
    let train = session.trains().iter().map(|one| one.id).max().unwrap();
    let sent = SessionOrder::AssignSchedule {
        train,
        stops: stops.to_vec(),
        dwell_ticks: 5,
    };
    order(session, sent);
    train
}

#[test]
fn a_vote_takes_a_tenth_of_the_shares_and_a_loser_waits_a_year() {
    // Nobody is against a chairman who does so well.
    let boot = game_with(90, Bars::default());
    let mut session = boot.clone();
    let shares = i64::from(only(&session).books.shares);
    let needs = (shares + 9) / 10;
    assert_eq!(refused(&session), MoneyRefusal::FewShares { needs });
    buy(&mut session, (needs as usize).div_ceil(1_000));
    let outlook = session.chair_outlook(OTHERS).expect("a company");
    assert!(
        outlook.yours >= needs && outlook.likely == [0, 0],
        "{outlook:?}"
    );
    let before = (session.player().cash, session.purse().cloned());
    order(&mut session, SessionOrder::Deal(CHAIR));
    let vote = session.last_vote().expect("a vote").clone();
    assert!(vote.chair && !vote.carried && !session.runs_another());
    assert_eq!(vote.votes, outlook.yours);
    // The chairman is always against it.
    let chairman = ("A Holder".to_string(), 3_000, false);
    assert!(vote.players.contains(&chairman), "{:?}", vote.players);
    assert_eq!((session.player().cash, session.purse().cloned()), before);
    assert!(matches!(
        told(&session).last(),
        Some(CompanyNews::Voted {
            company: OTHERS,
            carried: false,
            ..
        })
    ));
    assert_eq!(refused(&session), MoneyRefusal::VotedDown { months: 12 });
    session.step_ticks(11 * TPM);
    assert_eq!(refused(&session), MoneyRefusal::VotedDown { months: 1 });
    session.step_ticks(TPM);
    assert!(session.quote(CHAIR).is_ok());
    replays(&boot, &session);
}

/// The state of a kept game is written down before its first order; one that is replayed asks
/// for it only at the end, when the player has another company. Both are the same game.
#[test]
fn a_change_of_chairs_replays_whenever_the_state_is_asked_for() {
    let mut holders = chaired(200_000.0);
    holders.companies[0].books.performance = -90;
    holders.yours = vec![(OTHERS, 2_000)];
    let rivals = Rivals::new(holders).expect("one is there");
    let purse = (400_000, Bars::default());
    let railways = railways_of(old_railway());
    let first = begun_with(purse, Some(rivals), railways, Vec::new());
    for (boot, bought) in [(first, 0), (game_with(-90, Bars::default()), 2)] {
        let mut session = boot.clone();
        session.state_digest();
        buy(&mut session, bought);
        order(&mut session, SessionOrder::Deal(CHAIR));
        assert!(session.runs_another());
        assert_eq!(session.orders().len(), bought + 1);
        replays(&boot, &session);
    }
}

#[test]
fn a_map_can_bar_it_and_the_games_before_have_none() {
    let takeover = Bars {
        takeover: true,
        ..Bars::default()
    };
    let mut session = game_with(-90, takeover);
    buy(&mut session, 2);
    assert_eq!(refused(&session), MoneyRefusal::Barred);
    let old = Rivals::of_version(chaired(0.0), 2);
    let old = begun_beside(old, old_railway(), Vec::new());
    assert_eq!(refused(&old), MoneyRefusal::NotInThisGame);
    // Nobody asks for the chair they have, nor for one that is not there.
    let session = game_with(-90, Bars::default());
    for company in [OWN, 9] {
        let quote = session.quote(Deal::TakeOver { company });
        assert_eq!(quote, Err(MoneyRefusal::NoSuchCompany));
    }
}

/// Both companies keep all they have, and the player and the chairman what is theirs.
#[test]
fn the_player_and_the_company_change_places() {
    let boot = game_with(-90, Bars::default());
    let mut session = boot.clone();
    let own = own_line(&mut session, 2_300.0);
    buy_a_train(&mut session, own);
    session.step_ticks(45);
    buy(&mut session, 2);
    let theirs = only(&session);
    let line = |books: &rt3_kit::companies::Finance| {
        [
            Line::Cash,
            Line::Track,
            Line::Stations,
            Line::Trains,
            Line::Bonds,
        ]
        .map(|line| books.line(line, 0).unwrap())
    };
    let (their_books, their_trains) = (line(&theirs.books), theirs.trains.len());
    let stations = |all: &[engine::session::BuiltStation]| -> Vec<usize> {
        all.iter().map(|one| one.id).collect()
    };
    let their_stations = stations(theirs.stations);
    let places = |trains: &[engine::session::TrainStatus<'_>]| -> Vec<Option<[f64; 3]>> {
        let at = trains.iter().map(|one| one.drawn);
        at.map(|drawn| Some(drawn?.movement.position().1)).collect()
    };
    let their_places = places(&theirs.trains);
    let (own_books, own_places) = (line(&session.books().unwrap()), places(&session.trains()));
    let purse = session.purse().unwrap().clone();
    let held = session.shares_of(OTHERS);
    let worth = session.net_worth();

    order(&mut session, SessionOrder::Deal(CHAIR));
    assert!(session.last_vote().unwrap().carried && session.runs_another());
    assert_eq!(session.own_number(), OTHERS);
    // What was theirs is the player's, and where it was.
    assert_eq!(line(&session.books().unwrap()), their_books);
    assert_eq!(session.trains().len(), their_trains);
    assert_eq!(places(&session.trains()), their_places);
    assert_eq!(stations(session.built_stations()), their_stations);
    assert_eq!(session.player().name, "Old Line");
    // What was the player's goes on without a chairman.
    let left = only(&session);
    assert_eq!(
        (left.id, left.name, left.chairman),
        (OWN, "Your First Line", None)
    );
    assert_eq!((left.ended, left.bought), (None, false));
    assert_eq!(line(&left.books), own_books);
    assert_eq!(places(&left.trains), own_places);
    assert_eq!(stations(left.stations), own);
    assert!(left.miles > 0);
    assert_eq!(left.books.performance, 0);
    assert_eq!(session.others().len(), 1);
    assert_eq!(session.others()[0].company, OWN);
    // Cash and shares went with the player, and so did those of the chairman.
    let now = session.purse().unwrap();
    assert_eq!((now.cash, now.shares), (purse.cash, held));
    assert_eq!(session.shares_of(OWN), purse.shares);
    assert_eq!(session.shares_of(OTHERS), 0);
    assert_eq!(session.net_worth(), worth);
    let holders = session.holders_of(OTHERS).0;
    assert!(
        holders.contains(&("A Holder".to_string(), 3_000)),
        "{holders:?}"
    );
    let books = session.books().unwrap();
    assert_eq!((books.chairman, books.chairman_salary), (1, 10_000));
    assert!(session.quote(Deal::TakeOver { company: OTHERS }).is_err());
    replays(&boot, &session);

    // Both run on: the player's trains are paid, and those that were left, between places
    // that send nothing, go to and fro.
    let paid = session.player().revenue;
    let mut were = Vec::new();
    for _ in 0..6 {
        session.step_ticks(TPM);
        let left = only(&session);
        assert!(left.trains.iter().all(|train| train.route.is_some()));
        were.push(places(&left.trains)[0].map(|at| at.map(f64::round)));
    }
    assert!(session.player().revenue > paid);
    were.dedup();
    assert!(were.len() > 3, "{were:?}");
    replays(&boot, &session);

    // New stations have numbers of their own, and so has everything there was.
    let built = own_line(&mut session, 2_700.0);
    assert_eq!(built, [THEIRS + 2, THEIRS + 3]);
    buy_a_train(&mut session, built);
    session.step_ticks(14 * TPM);
    let mut all = stations(session.built_stations());
    all.extend(stations(only(&session).stations));
    let count = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), count);
    replays(&boot, &session);
}

/// The player can come back, and buy the company they left.
#[test]
fn the_company_that_was_left_can_be_had_again() {
    let boot = game_of([4_000_000, 20_000_000], -90, Bars::default());
    let mut session = boot.clone();
    let own = own_line(&mut session, 2_300.0);
    buy_a_train(&mut session, own);
    // More than half of the own shares, too, and money to buy it with.
    let mut shares = session.purse().unwrap().shares;
    let all = i64::from(session.books().unwrap().shares);
    while shares <= all / 2 {
        order(&mut session, SessionOrder::Deal(Deal::BuyShares(1_000)));
        shares += 1_000;
    }
    buy(&mut session, 2);
    order(&mut session, SessionOrder::Deal(CHAIR));
    assert!(session.runs_another());
    session.step_ticks(TPM);
    let back = Deal::TakeOver { company: OWN };
    // Who has more than half of the shares wins any vote.
    let outlook = session.chair_outlook(OWN).expect("it goes on");
    assert!(outlook.yours > outlook.shares / 2, "{outlook:?}");
    let mut returned = session.clone();
    order(&mut returned, SessionOrder::Deal(back));
    assert!(returned.last_vote().unwrap().carried);
    assert_eq!(returned.own_number(), OWN);
    assert_eq!(only(&returned).id, OTHERS);
    let ids: Vec<usize> = returned.built_stations().iter().map(|one| one.id).collect();
    assert_eq!(ids, own);
    assert_eq!(returned.next_station_id(), own[1] + 1);
    returned.step_ticks(3 * TPM);
    replays(&boot, &returned);

    let most = session.outlook(OWN, 1).expect("it goes on").most;
    let offer = Deal::OfferMerger {
        company: OWN,
        price: most,
    };
    let trains = session.trains().len() + only(&session).trains.len();
    order(&mut session, SessionOrder::Deal(offer));
    assert!(session.last_vote().unwrap().carried);
    assert_eq!(session.trains().len(), trains);
    session.step_ticks(3 * TPM);
    replays(&boot, &session);
}

/// Plays on until the shareholders dismiss a player whose company does nothing.
fn dismissed(session: &mut Session) {
    own_line(session, 2_300.0);
    while session.company_lost().is_none() {
        session.step_ticks(TPM);
        assert!(session.month() < 12 * 12, "never");
    }
    assert_eq!(session.outcome(), Outcome::Pending);
}

/// Who was dismissed can ask for the chair of another company (`money` 6), and has a company
/// again if the vote carries. The one they lost goes on without a chairman.
#[test]
fn a_player_without_a_company_takes_the_chair_of_another() {
    let boot = game_of([600_000, 200_000], -80, Bars::default());
    let mut session = boot.clone();
    let half = i64::from(only(&session).books.shares) / 2;
    buy(&mut session, (half as usize / 1_000 + 1).min(8));
    dismissed(&mut session);
    // The public wants nobody who was dismissed: it takes more than half of all shares, and
    // those can still be bought.
    // Those of the company they lost pay for them.
    while 2 * session.stakes()[0].1 <= i64::from(only(&session).books.shares) {
        let (company, shares) = (OTHERS, 1_000);
        while session
            .quote(Deal::BuySharesOf { company, shares })
            .is_err()
        {
            order(&mut session, SessionOrder::Deal(Deal::SellShares(1_000)));
        }
        buy(&mut session, 1);
    }
    let purse = session.purse().cloned().expect("a purse");
    let stakes = session.stakes();
    assert_eq!(stakes.len(), 1);
    let cash = only(&session).books.cash();
    order(&mut session, SessionOrder::Deal(CHAIR));
    let vote = session.last_vote().expect("a vote").clone();
    assert!(vote.carried, "{vote:?}");
    assert_eq!(session.company_lost(), None);
    assert!(session.runs_another());
    assert_eq!(session.player().cash, cash, "it is theirs to run");
    let now = session.purse().expect("a purse");
    // Their shares of it are those of their own company now, and the others are kept.
    assert_eq!((now.cash, now.shares), (purse.cash, stakes[0].1));
    let left = session.stakes();
    assert_eq!((left[0].0, left[0].1), (OWN, purse.shares));
    let old = session.rivals().into_iter().find(|one| one.id == OWN);
    let old = old.expect("it goes on");
    assert!(old.chairman.is_none() && old.ended.is_none(), "{old:?}");
    session.step_ticks(12 * TPM);
    replays(&boot, &session);
}

/// They can found one of their own too, beside a company of others, but not where the map lets
/// nobody found a second.
#[test]
fn a_dismissed_player_founds_beside_others_where_the_map_lets_them() {
    let mut found = Vec::new();
    for another in [false, true] {
        let bars = Bars {
            another,
            ..Bars::default()
        };
        let boot = game_of([600_000, 200_000], 90, bars);
        let mut session = boot.clone();
        dismissed(&mut session);
        assert!(session.purchasing_power() > Some(80_000));
        found.push(session.may_found());
        let own = Range::own(session.purchasing_power().expect("a purse"));
        let outside = Range::outside_for(own.least, session.reputation());
        let founds = session.apply(SessionOrder::FoundCompany {
            own: own.least,
            outside: outside.most,
            name: String::new(),
            emblem: 0,
        });
        assert_eq!(founds.is_ok(), !another, "{founds:?}");
        if !another {
            let held = session.stakes();
            assert!(held.iter().any(|(company, ..)| *company == OWN), "{held:?}");
            let line = own_line(&mut session, 2_900.0);
            buy_a_train(&mut session, line);
            session.step_ticks(12 * TPM);
            assert!(session.company_lost().is_none());
            assert_eq!(session.rivals().len(), 2);
            replays(&boot, &session);
        }
    }
    assert_eq!(found, [true, false]);
}
