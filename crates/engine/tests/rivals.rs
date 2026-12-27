//! Another company that does business (#429), made up over the mine and the town of the
//! other train tests: its trains run on its own railway by the player's rules, it has books
//! and a month's turn of its own, it can end, and events and rules know it.

mod beside;
mod old_line;
mod ore;

use std::collections::BTreeMap;

use beside::*;
use engine::rivals::Rivals;
use engine::rules::Verdict;
use engine::session::{CompanyNews, Outcome, Session, SessionOrder, COMMUNITY_VERSION};
use old_line::*;
use ore::*;
use rt3_kit::companies::Line;
use rt3_kit::events::kind::{Action, Belongings, Measure, Medal, Period};
use rt3_kit::events::scenario::{Comparison, ScenarioEvent, Territory as Filter, Tested, Trigger};
use rt3_kit::money::Bars;
use rt3_kit::rivals::{self as kit};

fn digest(session: &Session) -> [u8; 32] {
    session.state_digest()
}

#[test]
fn its_trains_run_on_its_own_railway_and_are_paid() {
    let mut session = game(others(100_000.0));
    let mut idle = begun(None, old_railway(), Vec::new());
    let start = only(&session);
    assert_eq!((start.trains.len(), start.stations.len()), (1, 2));
    assert_eq!(start.miles, old_line().count().pieces.div_ceil(2));
    assert_eq!((start.name, start.chairman), ("Old Line", None));
    let own = (session.player().cash, session.trains().len());
    session.step_ticks(TPM * 4);
    idle.step_ticks(TPM * 4);
    let one = only(&session);
    // It loads, is paid and burns coal, as the player's would.
    assert!(one.loads > 0.0, "it hauled something");
    let line = |line| one.books.line(line, 0).unwrap();
    assert!(line(Line::FreightRevenue) > 0.0);
    assert!(line(Line::Fuel) < 0.0 && line(Line::TrainMaintenance) < 0.0);
    assert!(line(Line::TrackMaintenance) < 0.0 && line(Line::Overhead) < 0.0);
    let trip = one.trains[0].drawn.expect("it is drawn");
    let [x, z, _] = trip.movement.position().1;
    assert!((WEST..=EAST_END[0]).contains(&x) && z == Z);
    // Nothing of it is the player's.
    assert_eq!(session.trains().len(), own.1);
    assert_eq!(session.hauled(None, Period::LifeToDate), Some(0.0));
    assert_eq!(session.player().cash, idle.player().cash);
    assert_ne!(
        session.player().cash,
        own.0,
        "their own overhead and interest"
    );
    assert!(session.built_stations().is_empty());
    // Where nobody does business it stands idle.
    assert!(idle.rivals().is_empty() && !idle.has_rivals());
}

/// The mine's ore goes to whoever's train comes first (`0x0047e9a0`): both sell from the
/// same ground.
#[test]
fn it_takes_goods_from_places_both_serve() {
    let left = |rivals: Option<kit::Rivals>| {
        let mut session = begun(rivals, old_railway(), Vec::new());
        session.step_ticks(TPM * 6);
        session.goods_at(MINE_AT, "Ore").expect("ore").loads
    };
    let (alone, shared) = (left(None), left(Some(others(100_000.0))));
    assert!(shared < alone, "{shared} of {alone}");
}

#[test]
fn it_buys_trains_for_what_its_stations_have_and_renews_old_ones() {
    let mut railway = old_railway();
    // It begins without a train: it gets one for the best way as the first month ends.
    railway.trains.clear();
    let mut session = begun(Some(others(200_000.0)), railway, Vec::new());
    assert!(only(&session).trains.is_empty());
    session.step_ticks(TPM);
    let one = only(&session);
    assert!((1..=2).contains(&one.trains.len()));
    let stops = one.trains[0].route.expect("it has a way").1.stops.len();
    assert_eq!(stops, 3, "there and back");
    let trains = one.trains.len() as f64;
    let paid = one.books.line(Line::Trains, 0).unwrap();
    assert_eq!(paid, 30_000.0 * trains);
    assert!(one.books.cash() < 200_000.0 - paid + 5_000.0);
    // One of 1805 is replaced as the first month ends, and its price is a cost.
    let mut railway = old_railway();
    railway.trains[0].bought = 1_805;
    let mut session = begun(Some(others(200_000.0)), railway, Vec::new());
    session.step_ticks(TPM);
    let one = only(&session);
    assert_eq!(one.trains[0].haul.expect("it pulls").bought, 1_840);
    assert_eq!(one.books.line(Line::MiscCosts, 0), Some(-30_000.0));
}

/// Takes the ore from around the mine but for so many loads.
fn leave_at_the_mine(session: &Session, loads: f64) {
    let mut freight = session.freight().expect("freight");
    let [id, to] = [0, 1].map(|index| only(session).stations[index].id);
    freight.take(id, to, ORE, 1_000.0);
    let home = freight.stop_cell(id).expect("a cell");
    freight.add_stock(home, ORE, loads);
}

/// The boundary of rule D in `docs/evidence/rules-106-v1.md`: a rival's new train is at
/// its first stop, and there are 0.4 loads of ore. By 1.05 it leaves without a car, by
/// 1.06 it stands until there is half a load, and then takes it.
#[test]
fn by_the_rules_of_1_06_a_rivals_train_waits_for_a_car() {
    for (community, waits) in [
        (None, false),
        (Some(1), false),
        (Some(2), false),
        (Some(3), true),
        (Some(COMMUNITY_VERSION), true),
    ] {
        let mut railway = old_railway();
        railway.trains.clear();
        // The mine is all but worked out: what is there is what the test puts there.
        let mut session = begun_from(
            boot_with(0.001),
            (100_000, Bars::default()),
            Rivals::new(others(200_000.0)),
            railways_of(railway),
            Vec::new(),
        );
        if let Some(version) = community {
            session = session.with_community(version).expect("before any order");
        }
        // It gets its train as the first month ends.
        while only(&session).trains.is_empty() {
            assert!(session.tick() < TPM * 2, "no train");
            leave_at_the_mine(&session, 0.4);
            session.step();
        }
        let at_the_first = |session: &Session| -> Vec<bool> {
            let trains = only(session).trains.into_iter();
            let trips = trains.map(|train| train.trip.expect("a trip"));
            trips
                .map(|trip| trip.stops.len() == 1 && trip.stops[0].departure.is_none())
                .collect()
        };
        let mine = only(&session).stations[0].id;
        let trains = only(&session).trains.len();
        for train in &only(&session).trains {
            let first = &train.route.expect("a way").1.stops[0];
            assert_eq!(first.station.slot, mine, "it begins at the mine");
        }
        for _ in 0..TPM - 1 {
            leave_at_the_mine(&session, 0.4);
            session.step();
        }
        assert_eq!(at_the_first(&session), vec![waits; trains], "{community:?}");
        assert_eq!(only(&session).loads, 0.0, "{community:?}");
        let marks = session.state_line().matches(" waits ").count();
        assert_eq!(marks, if waits { trains } else { 0 });
        if !waits {
            continue;
        }
        // Enough for one car: the train that has it leaves, and only that one.
        leave_at_the_mine(&session, 0.6);
        session.step();
        let ids: Vec<usize> = only(&session).trains.iter().map(|train| train.id).collect();
        let has = |id: &usize| !session.aboard_of(OTHERS, *id).is_empty();
        let left: Vec<bool> = ids.iter().map(has).collect();
        assert_eq!(left.iter().filter(|has| **has).count(), 1, "one car");
        for _ in 0..TPM / 2 {
            leave_at_the_mine(&session, 0.4);
            session.step();
        }
        let stands: Vec<bool> = left.iter().map(|left| !left).collect();
        assert_eq!(at_the_first(&session)[..trains], stands);
        session.step_ticks(TPM);
        assert!(only(&session).loads > 0.0, "and is paid for at the town");
    }
}

#[test]
fn one_that_is_overdrawn_for_a_train_borrows() {
    let mut railway = old_railway();
    railway.trains.clear();
    let mut session = begun(Some(others(-20_000.0)), railway, Vec::new());
    session.step_ticks(TPM);
    let one = only(&session);
    assert_eq!(one.books.bonds.len(), 1);
    assert!(one.books.cash() > 300_000.0);
}

/// Four years of loss end a company with a chairman, three one that nobody runs.
#[test]
fn a_company_that_fails_is_wound_up_and_its_railway_stands_idle() {
    let mut poor = others(-900_000.0);
    // The bank gives it no more, and it cannot start anew.
    poor.companies[0].books.bankruptcy_year = 1_839;
    poor.companies[0].books.yearly_overhead = 300_000;
    let mut railway = old_railway();
    railway.trains.clear();
    railway.lines.pop();
    // Without stations it can buy no train.
    railway.buildings.clear();
    let track = railway.count().pieces;
    let mut session = begun(Some(poor), railway, Vec::new());
    assert_eq!(session.others()[0].count().pieces, track);
    let mut years = 0;
    while only(&session).ended.is_none() {
        session.step_ticks(YEAR);
        years += 1;
        assert!(years < 12, "{:?}", only(&session).books.cash());
    }
    assert!(years >= 3);
    let one = only(&session);
    assert_eq!(one.ended.map(|date| date.month), Some(12));
    assert_eq!((one.trains.len(), one.share_price), (0, 0));
    assert_eq!(
        told(&session).last(),
        Some(&CompanyNews::Ended {
            company: OTHERS,
            failed: true
        })
    );
    // It is still there and in the way, and nothing more happens to its books.
    assert_eq!(session.others()[0].count().pieces, track);
    assert!(session.others_track([1_700.0, Z], 5.0).is_some());
    let cash = one.books.cash();
    session.step_ticks(TPM * 2);
    assert_eq!(only(&session).books.cash(), cash);
}

#[test]
fn an_event_ends_it_or_destroys_part_of_it() {
    let computers = |mut one: ScenarioEvent| {
        one.companies = Tested::Computer;
        one
    };
    let here = asks(Measure::CompanyId, Comparison::Equal, OTHERS as i32);
    // All of its track east of the border as the second month begins.
    let mut quake = computers(event(
        1,
        Trigger::MonthBeginning,
        vec![
            here.clone(),
            asks(Measure::ForceTerritories, Comparison::Equal, 1),
        ],
        vec![effect(Action::Destroy(Belongings::Track), 1)],
    ));
    quake.territory = Filter::One(2);
    let gift = computers(event(
        2,
        Trigger::ScenarioStart,
        vec![here.clone()],
        vec![effect(Action::CompanyCash, 50_000)],
    ));
    let end = computers(event(
        3,
        Trigger::MonthEnd,
        vec![here, asks(Measure::CurrentMonth, Comparison::Equal, 3)],
        vec![effect(Action::DeactivateCompany, 1)],
    ));
    let mut session = begun(
        Some(others(100_000.0)),
        old_railway(),
        vec![quake, gift, end],
    );
    assert_eq!(only(&session).books.cash(), 150_000.0);
    assert_eq!(session.player().cash, 1_100_000.0, "not the player's");
    let pieces = |session: &Session| session.others()[0].count();
    let before = pieces(&session);
    session.step_ticks(TPM);
    let after = pieces(&session);
    // The tunnel lies in the east, and the market with its station.
    assert!(after.pieces < before.pieces && after.tunnel == 0 && after.bridge == before.bridge);
    let one = only(&session);
    assert_eq!(one.stations.len(), 1);
    // The tower stood within two pieces of the track that went.
    assert_eq!(session.others()[0].buildings.len(), 1);
    assert!(session.others_track([2_300.0, Z], 5.0).is_none());
    assert!(session.others_track([1_000.0, Z], 5.0).is_some());
    assert!(
        session.left_out().is_some_and(BTreeMap::is_empty),
        "all of it is applied"
    );
    session.step_ticks(TPM * 2);
    assert!(only(&session).ended.is_some());
    assert_eq!(
        told(&session),
        [CompanyNews::Ended {
            company: OTHERS,
            failed: false
        }]
    );
}

/// A gold medal for the company with the highest book value, silver for the only one.
#[test]
fn rules_compare_all_companies_where_all_are_known() {
    let gold = |companies| {
        let highest = asks(Measure::CompanyBookValue, Comparison::Highest, 7);
        let win = vec![effect(Action::Win(Medal::Gold), 1)];
        let mut one = event(1, Trigger::MonthEnd, vec![highest], win);
        one.companies = companies;
        one
    };
    let alone = || {
        let count = asks(Measure::Companies, Comparison::Equal, 1);
        event(
            2,
            Trigger::YearEnd,
            vec![count],
            vec![effect(Action::Win(Medal::Silver), 1)],
        )
    };
    let by = |rivals: kit::Rivals, version| {
        let events = vec![gold(Tested::Human), alone()];
        begun_beside(Rivals::of_version(rivals, version), old_railway(), events)
    };
    let of = |rivals: kit::Rivals| by(rivals, engine::rivals::RIVALS_VERSION);
    let (first, second) = (Verdict::Won(Medal::Gold), Verdict::Won(Medal::Silver));
    // $1.1M against $0.7M: the player's is the highest, and not the only one.
    let mut session = of(others(100_000.0));
    assert!(session.can_judge(first) && session.can_judge(second));
    session.step_ticks(TPM);
    assert!(matches!(session.outcome(), Outcome::Medal { .. }));
    // Against $5.6M it is not.
    let mut session = of(others(5_000_000.0));
    session.step_ticks(YEAR);
    assert_eq!(session.outcome(), Outcome::Pending);
    let shown = session.standing(second);
    assert_eq!((shown[0].value, shown[0].holds), (Some(2), Some(false)));
    // Somebody with the money for a company of their own founds one, in a game where they do.
    let mut founder = others(100_000.0);
    founder.players[0].cash = 100_000;
    let session = of(founder.clone());
    assert!(session.can_judge(first) && session.can_judge(second));
    // In a game of the version before nobody does, and so nobody knows.
    let mut session = by(founder.clone(), 1);
    assert!(!session.can_judge(first) && !session.can_judge(second));
    session.step_ticks(YEAR);
    assert_eq!(session.outcome(), Outcome::Pending);
    // Unless the map keeps them from it.
    founder.bars.founding = true;
    assert!(by(founder, 1).can_judge(first));
}

/// What a line that asks for the highest of all players sees.
#[test]
fn players_are_compared_by_what_they_own() {
    let richest = asks(Measure::PlayerNetWorth, Comparison::Highest, 0);
    let win = vec![effect(Action::Win(Medal::Gold), 1)];
    let mut one = event(1, Trigger::MonthBeginning, vec![richest], win);
    one.players = Tested::Human;
    let run = |cash: i64| {
        let mut rivals = chaired(100_000.0);
        rivals.players[0].cash = cash;
        let mut session = begun(Some(rivals), old_railway(), vec![one.clone()]);
        assert_eq!(only(&session).chairman, Some("A Holder"));
        session.step_ticks(TPM);
        session.outcome() != Outcome::Pending
    };
    assert!(run(-100_000) && !run(5_000_000));
}

#[test]
fn a_game_with_rivals_replays_and_starts_again() {
    for community in [None, Some(COMMUNITY_VERSION)] {
        replays_with_rivals(&|| {
            let session = game(chaired(100_000.0));
            match community {
                Some(version) => session.with_community(version).expect("before any order"),
                None => session,
            }
        });
    }
    // It is a boot input: one that stands idle, or has other books, is another game.
    let first = digest(&game(chaired(100_000.0)));
    let idle = begun(None, old_railway(), Vec::new());
    assert_ne!(digest(&idle), first);
    assert_ne!(digest(&game(chaired(100_001.0))), first);
}

fn replays_with_rivals(begin: &dyn Fn() -> Session) {
    let mut session = begin();
    let first = digest(&session);
    session.step_ticks(YEAR + 5);
    let track = SessionOrder::BuildTracksideStation {
        at: [1_100.0, 1_900.0],
        heading: 0.0,
        size: Default::default(),
    };
    order(&mut session, track);
    session.step_ticks(YEAR);
    let (end, tick) = (digest(&session), session.tick());
    assert_ne!(first, end);
    // A copy goes on alike.
    let (mut one, mut other) = (session.clone(), session.clone());
    one.step_ticks(TPM);
    for _ in 0..TPM {
        other.step();
    }
    assert_eq!(digest(&one), digest(&other));
    let orders = session.orders().to_vec();
    let again = Session::replay(begin(), &orders, tick).expect("it replays");
    assert_eq!(digest(&again), end);
    session.reset();
    assert_eq!(digest(&session), first);
}

#[test]
fn rivals_need_a_game_with_money_before_its_first_order() {
    let rivals = || Rivals::new(others(100_000.0)).expect("one is there");
    assert!(boot().with_rivals(rivals()).is_none(), "without money");
    let mut late = game(others(100_000.0));
    late.step();
    assert!(late.with_rivals(rivals()).is_none());
    let nobody = kit::Rivals::default();
    assert!(Rivals::new(nobody).is_none());
}
