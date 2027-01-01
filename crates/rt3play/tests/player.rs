//! The scripted player (#387): that it earns on an authored map, keeps to what the
//! session allows and plays the same twice; and its results on scenarios of the
//! installation, which skip themselves without `RT3_HOME`. The other plays are in
//! `docs/evidence/scenario-plays-v1.md`.

mod common;
use common::*;
use engine::money::Deal;
use engine::prices::{LocomotivePrice, Prices};
use engine::session::{Medal, Outcome, Place, Session, SessionOrder};
use rt3_kit::events::kind::Period;
use rt3ctl::session_cmd::{new_map_session, SessionStore};
use rt3play::player::{bot, play, play_on, Style};
use std::path::PathBuf;

/// The shared map with costs, its pit and its market, and a company with `cash`.
fn authored(cash: f64) -> Session {
    let shared = session();
    let mut rules = *shared.rules();
    rules.company.initial_cash = cash;
    let planet = LocomotivePrice {
        name: "Planet Loco".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    let places = [("Westville", 1_000.0), ("Eastburg", 2_050.0)];
    let places = places.map(|(name, x)| Place {
        name: name.to_string(),
        at: [x, 1_450.0],
    });
    let session = Session::from_map(shared.world().clone(), 1840, rules).expect("a start");
    let session = session.with_track_site(shared.track_site().clone());
    let session = session
        .expect("a site")
        .with_prices(Prices::new(50_000.0, vec![planet]));
    let session = session.and_then(|session| session.with_freight(ore()));
    let session = session.and_then(|session| session.with_trains());
    let session = session.and_then(|session| session.with_places(places.to_vec()));
    session.expect("a map start")
}

#[test]
fn it_lays_the_line_that_pays_and_plays_the_same_twice() {
    let poor = play_on(authored(0.0), "authored", 1, &Style::default()).expect("a play");
    assert_eq!(poor.orders().len(), 0, "without money nothing is ordered");

    let rich = || play_on(authored(1e6), "authored", 1, &Style::default()).expect("a play");
    let first = rich();
    let (stations, trains) = (
        first.session.built_stations().len(),
        first.session.trains().len(),
    );
    assert_eq!(stations, 2, "{:?}", first.diary);
    assert!(trains >= 1);
    assert!(first.session.player().revenue > 0.0);
    assert!(first.goods.contains_key("Ore"));
    let digest = |play: &rt3play::player::Play| play.session.state_digest();
    assert_eq!(digest(&first), digest(&rich()));
}

/// The script reckons freight by the level of its game (#594). In one made before there were
/// levels it gives the orders that it gave when it reckoned with a number of its own.
#[test]
fn a_game_without_a_level_is_played_as_it_was() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the play of a kept game");
        return;
    };
    let kept = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/fixtures/session-vanilla-105-no-level");
    let dir = std::env::temp_dir().join(format!("rt3play-no-level-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let [checkpoint, log] = ["session.json", "orders.jsonl"].map(|name| {
        std::fs::copy(kept.join(name), dir.join(name)).expect("copied");
        dir.join(name)
    });
    let opened = SessionStore::open(checkpoint, log, Some(home)).map_err(|why| why.to_string());
    let session = opened.expect("opens").session;
    assert_eq!((session.level(), session.freight_pays()), (None, 1.37));
    let before = session.orders().len();
    let play = play_on(session, "Germantown", 7, &Style::default()).expect("a play");
    let _ = std::fs::remove_dir_all(&dir);
    let digest: String = (play.session.state_digest().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    println!("{} {digest}", play.outcome.describe());
    assert!(play.orders().len() > before + 50, "{}", play.orders().len());
    // Such a game reckons by the platform's sines, as when it was begun: played on, it comes to
    // a state of its own on another system (docs/evidence/same-on-every-machine-v1.md, #768).
    if cfg!(target_os = "linux") {
        assert_eq!(
            digest,
            "40f1bd35680e814d2171ca381f2dc641341d69e5f286c177c121abb138b9e3be"
        );
    }
}

/// *Eastern Canada* for its gold, with industry bought on the way, and played again
/// from its orders alone; *East Coast, USA*, whose gold industry earns; *War Effort*, whose map forbids industry and whose
/// ammunition only the original's own mode gives, to its loss.
#[test]
fn scenarios_end_as_the_record_says() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the scripted player's scenarios");
        return;
    };
    let window = Style::default();
    let canada = play(&home, "Eastern Canada", 8, &window).expect("a play");
    let gold = |outcome| {
        matches!(
            outcome,
            Outcome::Medal {
                medal: Medal::Gold,
                ..
            }
        )
    };
    println!("{} {:?}", canada.outcome.describe(), canada.years.last());
    // The plays on record are of `trains` 3 and of no level of difficulty. With `trains` 4 (#567)
    // it was won in October 1896, with 9 second tracks and 7 works; on *Normal* (#577) it takes
    // four years more: until August 1900 while the script reckoned freight a fifth too high (#594).
    // Its lakes and rivers were land to the track until #613: with them bridged, or gone
    // round, it was December 1904. On towns drawn as the original's (#616) and with towers and
    // sheds to build, none of 16 seeds won gold with small stations alone; with stations by
    // the size of a town 15 do. Trying again a line that was only too dear saves three months.
    // Since trains leave a stop when their work is done (`trains` 6) and towers count for those
    // who travel (`freight` 3) it is won eight years sooner; and as late as before now that a
    // mine or a farm that brings more than the best line is bought first. With trains judged by
    // their account and forecast by what comes in a year it is a year and two months sooner,
    // and half a year more since trains go on where they have nothing to do (`trains` 8). Its
    // loans are a young company's, and dearer, since `money` 4: ten months later. And a year
    // sooner again since a new building stands in the list as in the original (`freight` 5).
    // Since houses stand in the way of track (`obstacles` 1) seed 7, which stood here, comes to
    // silver in December 1918 alone; of seeds 7 to 18 most still win gold
    // (`docs/evidence/bot-houses-v1.md`), and seed 11 was one of them. Since storms slow trains
    // and cities pay (`weather` 1, `city_bonus` 1) that one comes to silver, and of seeds 7 to 14
    // three win gold: 8, 10 and 14. With every building where the original puts it
    // (`opening` 2) seed 8 comes to it a year and two months sooner.
    // And five months later since a train can be famous (`trains` 11): without that rule the
    // same program still wins it in February 1912.
    assert!(gold(canada.outcome), "{}", canada.outcome.describe());
    assert_eq!(canada.outcome.describe(), "gold in July 1912");
    // The map asks once on the way, and is answered (#397).
    let answers = canada.orders().iter();
    let answers = answers.filter(|one| matches!(one.order, SessionOrder::AnswerChoice { .. }));
    assert_eq!(answers.count(), 1);
    // What the window sold in 1893 and after, and never a *Planet*.
    for timed in canada.orders() {
        if let SessionOrder::BuyTrain { locomotive, cars } = &timed.order {
            assert_ne!(locomotive, "Planet Loco");
            // As many as its locomotive pulls best over the line (#413).
            assert!([4, 6, 8].contains(&cars.len()));
        }
    }
    // Of the railway it took over it gave up what no train used (#425).
    let gone = canada.orders().iter();
    let gone = gone.filter(|one| matches!(one.order, SessionOrder::TakeDownTrack { .. }));
    assert_eq!(gone.count(), 2);
    // It laid second tracks where its trains had waited (#427).
    let second = canada.orders().iter();
    let second = second.filter(|one| matches!(one.order, SessionOrder::DoubleTrack { .. }));
    assert_eq!(second.count(), 11);
    // It has bought works by the time it wins.
    assert_eq!(canada.session.industries_owned(), 36);
    assert!(canada.session.industry_profit(false) > Some(0.0));
    // It borrowed for its lines and put its own money into the company (#403).
    let deals = |wanted: fn(&Deal) -> bool| {
        let orders = canada.orders().iter();
        let deals =
            orders.filter(|one| matches!(&one.order, SessionOrder::Deal(deal) if wanted(deal)));
        deals.count()
    };
    assert!(deals(|deal| matches!(deal, Deal::IssueBond)) >= 2);
    assert!(deals(|deal| matches!(deal, Deal::BuyShares(_))) >= 1);
    assert_eq!(deals(|deal| matches!(deal, Deal::IssueShares)), 0);
    assert!(canada.session.purse().expect("a purse").cash >= 0);
    // Passengers and mail paid most of it (#399), near half since towers and sheds end some of
    // the travel (`freight` 3), and a third since it has forty works beside its lines.
    let last = canada.years.last().expect("a year");
    assert!(last.express > 0.25 * last.revenue, "{last:?}");
    let boot = new_map_session(&home, "Eastern Canada", 1_200, 8, true).expect("a start");
    let ticks = canada.session.tick();
    let again = Session::replay(boot, canada.orders(), ticks).expect("replays");
    assert_eq!(again.state_digest(), canada.session.state_digest());

    // Its gold asks for $5M that industry earned.
    let coast = play(&home, "East Coast, USA", 7, &window).expect("a play");
    assert!(gold(coast.outcome), "{}", coast.outcome.describe());
    assert!(coast.session.industries_owned() > 10);
    assert!(coast.session.industry_profit(false) > Some(1_000_000.0));

    // Its map limits how much track is laid (#427): no more, and none beside another.
    let central = play(&home, "Central Pacific", 7, &window).expect("a play");
    // Lost or silver on the towns of #616 while all stations were small; gold in May 1873 until
    // `trains` 8, then silver, and lost since houses stand in the way of its lines (`obstacles` 1).
    // Silver again on the towns of `opening` 2.
    assert_eq!(central.outcome.describe(), "silver in December 1875");
    assert!(central.session.track_left().is_some());
    let second =
        |one: &engine::session::TimedOrder| matches!(one.order, SessionOrder::DoubleTrack { .. });
    assert!(!central.orders().iter().any(second));
    // It keeps back what the goal's line takes and the map will not give in time. This one
    // was lost with $11M in hand and too little track left for the last stretch.
    // It was gold until the map's rule was kept that all track joins: since then no station can be
    // built to look and taken back, and this script plans without the travellers it read there
    // (`docs/evidence/bot-joined-v1.md`: of twelve starts 8 gold before, and 1 since).
    let other = play(&home, "Central Pacific", 8, &window).expect("a play");
    // Lost since storms slow its trains (`weather` 1), and silver on the towns of `opening` 2.
    assert_eq!(other.outcome.describe(), "silver in December 1875");

    let war = play(&home, "War Effort", 7, &window).expect("a play");
    assert_eq!(war.outcome.describe(), "lost in January 1949");
    // This map keeps the player from track, stations and trains of its own (`build_bars`), as in
    // the original: nothing of the kind is ordered, and so no ammunition is hauled.
    let hauled = |cargo: &[u8]| war.session.hauled(Some(cargo), Period::LifeToDate);
    assert_eq!(hauled(b"Ammunition"), Some(0.0));
    let bars = war.session.build_bars();
    assert!(bars.track && bars.stations && bars.trains);
    let barred = |one: &engine::session::TimedOrder| {
        matches!(
            one.order,
            SessionOrder::BuyTrain { .. }
                | SessionOrder::BuildTrackPath(_)
                | SessionOrder::LayTrack { .. }
                | SessionOrder::BuildTracksideStation { .. }
                | SessionOrder::BuildStationOnTrack { .. }
        )
    };
    assert!(!war.orders().iter().any(barred));
}

/// The bronze of *Rhodes Unfinished* is given from 1928 on, and the scenario lost in 1933.
/// The script took the first year for the last: it bought nothing from then on, and before
/// it saved for a line that it could not come to. Its railway ran down to three trains.
#[test]
fn a_medal_that_is_given_from_a_year_on_is_still_played_for_after_it() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the medal that is given from a year on");
        return;
    };
    // Since houses stand in the way of track (`obstacles` 1) the script, which knows nothing of
    // who wants to travel, loses this map on every start from 7 to 18. The bot whose wins count
    // still comes to a medal on three of them (`docs/evidence/bot-houses-v1.md`). With version
    // 11 (`docs/evidence/bot-branch-v1.md`) those are seeds 8, 10 and 13. Seed 10, which stood
    // here with a silver in September 1929, has it in January 1928, on the first day that gives
    // medals, and shows nothing of what is meant here any more; seed 8 has a silver in the fifth
    // and last year that gives them. With version 14 (`docs/evidence/bot-yield-v1.md`) seed 10
    // alone of these comes to a medal, a gold in December 1927. Of the four starts of its trial
    // three do, and seed 462, with a silver in the second year that gives them, shows it now.
    // With famous trains (`trains` 11) beside it that silver comes in March and not in June.
    let start = new_map_session(&home, "Rhodes Unfinished", 1_200, 462, true).expect("a start");
    let watched = bot(start, "Rhodes Unfinished", 462, &mut |_, _| true);
    let (rhodes, _) = watched.expect("a play");
    assert_eq!(rhodes.outcome().describe(), "silver in March 1929");
    // In its last five years it goes on buying and does not run down.
    let from = rhodes.tick() - 5 * 12 * 30;
    let orders = rhodes.orders().iter().filter(|one| one.at_tick >= from);
    let bought = orders.filter(|one| matches!(one.order, SessionOrder::BuyTrain { .. }));
    let (bought, trains) = (bought.count(), rhodes.trains().len());
    assert!(
        bought >= 5 && trains > 15,
        "{bought} bought, {trains} there"
    );
}

/// *Britain* (#433): two chairmen found companies, and the player buys both, by the vote of
/// those who have their shares. It was won in gold by that until trains were judged by their
/// account, and is not since: a loss, not yet explained (`docs/evidence/bot-trains-v1.md`). Played again from its orders alone it is the same;
/// and what was bought can be taken down and built on, and is not undone.
#[test]
fn in_britain_the_others_are_bought() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the play that buys the others");
        return;
    };
    let britain = play(&home, "Britain", 7, &Style::default()).expect("a play");
    // The rivals' opening lines can change when the player can buy them: in November 1841 by
    // their sixth rules, in October 1842 by the seventh, with dearer lines and larger
    // stations, and in 1843 by the eighth, whose lines run as the original's (#538). With
    // the map's own water (#613) it was November 1842, with towers and sheds October 1843, and
    // on towns drawn as the original's (#616) 1850. Since the rivals' own towers stand
    // (`rivals` 10) it was January 1848, with `trains` 6 and `freight` 3 April 1850, and with
    // their later lines where the original's can lie (`rivals` 11) January 1846.
    // With a mine bought before a line that brings less it was June 1844. With trains judged by
    // their account both are still bought, and it is a bronze at the end, on 24 starts of 24.
    assert_eq!(britain.outcome.describe(), "bronze in December 1865");
    let offers = britain.orders().iter();
    let offers =
        offers.filter(|one| matches!(one.order, SessionOrder::Deal(Deal::OfferMerger { .. })));
    let offers: Vec<u64> = offers.map(|one| one.at_tick).collect();
    let votes = britain.session.votes();
    assert_eq!((offers.len(), votes.len()), (2, 2));
    assert!(votes
        .iter()
        .all(|vote| vote.carried && vote.votes * 2 > vote.shares));
    let session = &britain.session;
    assert!(session.others().is_empty());
    assert!(session.rivals().iter().all(|one| one.bought));
    let boot = new_map_session(&home, "Britain", 1_200, 7, true).expect("a start");
    let again = Session::replay(boot, britain.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_digest(), session.state_digest());

    // Everything the first company had goes on: the trains of both run on the way they were.
    let boot = new_map_session(&home, "Britain", 1_200, 7, true).expect("a start");
    let first = britain
        .orders()
        .iter()
        .position(|one| matches!(one.order, SessionOrder::Deal(Deal::OfferMerger { .. })));
    let first = first.expect("an offer");
    let orders = &britain.orders()[..first];
    let mut session = Session::replay(boot, orders, offers[0]).expect("replays");
    let Deal::OfferMerger { company, .. } = deal_of(&britain.orders()[first].order) else {
        panic!("an offer");
    };
    let places = |session: &Session| -> Vec<[f64; 2]> {
        let own = session.trains().into_iter().map(|one| one.drawn);
        let others = session.rivals_trains().into_iter();
        let others = others
            .filter(|(id, _)| *id == company)
            .map(|one| one.1.drawn);
        let at = |trip: &engine::schedule::Train| {
            let [x, z, _] = trip.movement.position().1;
            [x, z]
        };
        own.chain(others).flatten().map(at).collect()
    };
    let (stood, stations) = (places(&session), session.built_stations().len());
    let theirs = session.rivals().into_iter().find(|one| one.id == company);
    let theirs = theirs.expect("it is there").stations.len();
    let bought = britain.orders()[first].order.clone();
    session.apply(bought).expect("an offer");
    // Their way is measured from another end now, which can round the last bit otherwise.
    let stand = places(&session);
    assert_eq!(stand.len(), stood.len());
    let moved = stand.iter().zip(&stood).map(|(now, then)| {
        let [x, z] = [now[0] - then[0], now[1] - then[1]];
        x.abs().max(z.abs())
    });
    assert!(moved.fold(0.0, f64::max) < 1e-9, "no train moved");
    assert_eq!(session.built_stations().len(), stations + theirs);
    assert!(session.apply(SessionOrder::RemoveLastBuild).is_err());
    // Its towers and sheds came with it (`rivals` 10), and can be taken down.
    let own = session.own_standing().expect("a railway");
    let service = |one: &engine::standing::Building| {
        !matches!(one.service, engine::standing::Service::Station(_))
    };
    let came = |one: &engine::standing::Building| {
        service(one) && one.slot / 1_000 == 700 + company as usize
    };
    let building = own.buildings.iter().rposition(came).expect("a tower");
    let slot = own.buildings[building].slot;
    let prints = |session: &Session| {
        let all = session.track_site().footprints.iter();
        all.filter(|one| one.slot == slot).count()
    };
    assert_eq!(prints(&session), 1);
    let take = SessionOrder::TakeDownService { building };
    session.apply(take).expect("theirs is the player's");
    assert_eq!(prints(&session), 0);
    // A station of theirs goes, and its trains with nowhere to go wait for stops.
    let last = session.built_stations().last().unwrap().id;
    let take = SessionOrder::TakeDownStation { station: last };
    session.apply(take).expect("it is the player's");
    assert_eq!(session.built_stations().len(), stations + theirs - 1);
    session.step_ticks(60);
}

fn deal_of(order: &SessionOrder) -> Deal {
    match order {
        SessionOrder::Deal(deal) => *deal,
        other => panic!("{other:?}"),
    }
}
