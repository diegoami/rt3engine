//! Passengers, mail and troops (#399, `docs/evidence/express-v1.md`), over authored
//! maps: towns in a row on level ground, a small station at each.

mod ore;

use std::collections::BTreeMap;

use engine::carriage::{CarChoice, CargoChoice, Extras, Opening};
use engine::freight::{Draw, Freight, Output, Outside, Party, Placed, INNS};
use engine::industry::{IndustryRules, IndustryType};
use engine::prices::{LocomotivePrice, Prices};
use engine::rules::{Rules, Verdict};
use engine::session::{
    CargoRefusal, Outcome, Refusal, ScenarioRules, Session, SessionOrder, RULES_VERSION,
};
use engine::track::{station_points, BuildTrackPath, Join, WorldPoint};
use ore::*;
use rt3_kit::events::kind::{Action, Haul, Measure, Medal, Period};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory, Tested, Trigger,
};

/// Terrain columns of three stations in row 10. The third is further than a small
/// station of the second reaches.
const PLACES: [f64; 3] = [6.0, 26.0, 50.0];
const PASSENGERS: usize = 0;
const MAIL: usize = 1;

/// Who sends out and who invites: a house of so much for each of the three.
fn house(wants: [f32; 3], sends: [f32; 3]) -> Draw {
    Draw {
        wants,
        sends,
        post: false,
        inn: None,
    }
}

/// A map whose first kind stands at the first place, the second at the second and so
/// on, and what each is to the three; one year of warm-up, so nobody waits longer.
fn towns(draws: [Draw; 3], seed: u64) -> Freight {
    let mut map = map(0.0);
    map.cargo[2].name = "Mail".to_string();
    for (name, year) in [("Passengers", 1800), ("Troops", 1848)] {
        let mut cargo = map.cargo[2].clone();
        cargo.name = name.to_string();
        cargo.from_year = year;
        map.cargo.push(cargo);
    }
    // They make and want nothing else.
    for kind in &mut map.kinds {
        kind.industry = false;
        kind.recipes.clear();
    }
    let at = |kind, x| Placed {
        kind,
        x,
        z: 10.0,
        size: 1,
        town: kind as u16 + 1,
    };
    map.buildings = (0..3).map(|kind| at(kind, PLACES[kind])).collect();
    let mut freight = Freight::new(map, seed, 1).expect("freight");
    freight.let_travel(draws.to_vec(), seed);
    freight
}

const QUIET: Draw = Draw {
    wants: [0.0; 3],
    sends: [0.0; 3],
    post: false,
    inn: None,
};

/// A new building takes the place in the list of one that is gone, and who sets out goes by
/// the list (`freight` 5). At its end it drew all who had passed the others by.
#[test]
fn a_new_house_takes_the_slot_of_one_that_is_gone() {
    let to_the_new = |slots: bool| {
        let mut freight = towns(
            [
                house([0.0; 3], [400.0, 0.0, 0.0]),
                house([50.0; 3], [0.0; 3]),
                QUIET,
            ],
            5,
        );
        let mut placed = |kind: usize, x: f64| {
            let one = Placed {
                kind,
                x,
                z: 10.0,
                size: 1,
                town: 1,
            };
            freight.build(&one).expect("a building")
        };
        // Twenty that nobody goes to stand behind the old house.
        for _ in 0..20 {
            placed(2, PLACES[2]);
        }
        if slots {
            freight.let_reuse_slots(None);
        }
        freight.lose_buildings(&[2]);
        let new = Placed {
            kind: 1,
            x: PLACES[1] + 1.0,
            z: 10.0,
            size: 1,
            town: 1,
        };
        let new = freight.build(&new).expect("a house");
        let state = freight.state();
        let listed = state.lines().find(|line| line.starts_with("slots"));
        assert_eq!(listed.is_some(), slots);
        if let Some(listed) = listed {
            assert!(
                listed.starts_with(&format!("slots 0 1 {new} 3 ")),
                "{listed}"
            );
        }
        for _ in 0..56 {
            freight.advance_day();
        }
        let groups = of(&freight, PASSENGERS);
        let new = groups.iter().filter(|party| party.to == new).count();
        new as f64 / groups.len() as f64
    };
    // Of 23 places to begin at one leads to the new house by the original's list, and all but
    // two by the other.
    let (listed, last) = (to_the_new(true), to_the_new(false));
    assert!((0.01..0.12).contains(&listed), "{listed}");
    assert!(last > 0.8, "{last}");
}

/// Everybody at the first place wants to go to the last, a lot of them.
fn far_travel() -> Freight {
    towns(
        [house([0.0; 3], [40.0; 3]), QUIET, house([1.0; 3], [0.0; 3])],
        1,
    )
}

fn open_all(freight: &mut Freight) {
    for (id, x) in PLACES.into_iter().enumerate() {
        freight.open_stop(id, x, 10.0).expect("a station");
    }
}

fn of(freight: &Freight, kind: usize) -> Vec<Party> {
    let all = freight.parties().iter();
    all.filter(|party| party.kind == kind).copied().collect()
}

#[test]
fn groups_set_out_by_the_weight_of_their_house_and_wait_so_many_weeks() {
    let mut freight = far_travel();
    freight.warm_up();
    // Nobody lost patience in a year: 40 × 0.25 × 0.5 a month, and as many again of the
    // others by their own rates.
    for (kind, rate, weeks) in [(0, 5.0, 72), (1, 2.4, 62), (2, 26.0, 102)] {
        let count = of(&freight, kind).len() as f64;
        assert!((count - 12.0 * rate).abs() <= 6.0, "{kind}: {count}");
        let most = of(&freight, kind).iter().map(|p| p.patience).max();
        assert!(most.is_some_and(|most| most < weeks && most > weeks - 5));
    }
    // After two years more as many are gone as came.
    freight.advance_quarters(2 * 12 * 112);
    let count = of(&freight, PASSENGERS).len();
    assert!(
        (85..=95).contains(&count),
        "18 months of them wait: {count}"
    );
    let mail = of(&freight, MAIL).len();
    assert!((33..=42).contains(&mail), "15 and a half: {mail}");
}

#[test]
fn a_group_pays_by_the_distance_and_the_year_alone() {
    let mut freight = far_travel();
    freight.advance_quarters(0);
    freight.warm_up();
    // 44 cells. In 1839 the speed of the time is 36.7 miles an hour.
    let usual = 36.7 * 0.9;
    let fare = 44.0 * (50.0 / usual * 0.7 + 0.3) * 75.0 + 1_000.0;
    for party in of(&freight, PASSENGERS) {
        assert!((f64::from(party.value) - fare).abs() < 0.5, "{party:?}");
        assert_eq!(
            (party.goal, party.to),
            (freight.map().ground.cell_at(50.0, 10.0).unwrap(), 2)
        );
    }
}

#[test]
fn nobody_goes_to_a_place_in_walking_distance_or_one_station_serves() {
    let near = |x: f64| {
        let mut freight = far_travel();
        let mut map = freight.map().clone();
        map.buildings[2].x = PLACES[0] + x;
        freight = Freight::new(map, 1, 1).expect("freight");
        let draws = [house([0.0; 3], [40.0; 3]), QUIET, house([1.0; 3], [0.0; 3])];
        freight.let_travel(draws.to_vec(), 1);
        freight.warm_up();
        freight.parties().len()
    };
    assert_eq!(near(15.9), 0);
    assert!(near(16.0) > 100);
}

/// A tower or a shed is a large station more to those who choose where to go: nobody sets out
/// for a place that is in reach of the same one, though no train calls at it.
#[test]
fn a_tower_between_two_near_towns_keeps_their_people_at_home() {
    // Two towns 16 cells apart, and a post so far from the first.
    let set_out = |post: Option<f64>| {
        let mut map = far_travel().map().clone();
        map.buildings[2].x = PLACES[0] + 16.0;
        let mut freight = Freight::new(map, 1, 1).expect("freight");
        let draws = [house([0.0; 3], [40.0; 3]), QUIET, house([1.0; 3], [0.0; 3])];
        freight.let_travel(draws.to_vec(), 1);
        let posts: Vec<[f64; 2]> = post.iter().map(|by| [PLACES[0] + by, 10.0]).collect();
        freight.let_serve(&posts);
        freight.warm_up();
        freight.parties().len()
    };
    assert!(set_out(None) > 100);
    // In the middle it reaches both; beyond the second it reaches that one alone.
    assert_eq!(set_out(Some(8.0)), 0);
    assert!(set_out(Some(24.0)) > 100);
}

#[test]
fn a_train_takes_who_comes_nearer_the_dearest_first_and_each_pays_its_part() {
    let mut freight = far_travel();
    freight.warm_up();
    open_all(&mut freight);
    // No train goes on from the middle: nobody boards for it.
    assert_eq!(freight.would_board(0, 1, PASSENGERS), (0.0, 0.0));
    // Straight there all of the fare is paid.
    let waiting = of(&freight, PASSENGERS);
    let (loads, value) = freight.would_board(0, 2, PASSENGERS);
    assert_eq!(loads, 1.0);
    assert!((value - 5.0 * waiting[0].value).abs() < 1.0);
    let some = freight.would_board(0, 2, 2);
    assert!(some.1 < value, "troops pay less");

    // A way on from the middle is known, but none from here to the end: they change.
    freight.learn_way(1, 2, [true, false, false], 5_000.0);
    let (loads, part) = freight.would_board(0, 1, PASSENGERS);
    assert_eq!(loads, 1.0);
    // 20 of 44 cells, cut to 255 parts.
    let share = (20.0f32 / 44.0 * 255.0).floor() / 255.0;
    assert!((part - share * value).abs() < 1.0, "{part} of {value}");
    assert_eq!(
        freight.would_board(0, 1, MAIL).0,
        0.0,
        "no mail train goes on"
    );
    // Once a quicker way from here is known, nobody takes the detour.
    freight.learn_way(0, 2, [true, false, false], 4_000.0);
    assert_eq!(freight.would_board(0, 1, PASSENGERS).0, 0.0);
}

#[test]
fn who_changes_waits_at_the_station_and_pays_no_part_twice() {
    let mut freight = far_travel();
    freight.warm_up();
    open_all(&mut freight);
    freight.learn_way(1, 2, [true; 3], 5_000.0);
    let before = freight.parties().len();
    let (first, aboard) = freight.board((0, 1), PASSENGERS, 1.0, 1.0);
    assert_eq!((aboard.len(), freight.parties().len()), (5, before - 5));
    let full: f32 = aboard.iter().map(|party| party.value).sum();
    freight.alight(1, aboard);
    assert_eq!(
        freight.parties().len(),
        before,
        "they wait for the next train"
    );
    let (second, aboard) = freight.board((1, 2), PASSENGERS, 1.0, 1.0);
    assert_eq!(aboard.len(), 5);
    assert!(
        (first + second - full).abs() < full * 0.01,
        "{first} + {second} of {full}"
    );
    freight.alight(2, aboard);
    assert_eq!(freight.parties().len(), before - 5, "they are there");
}

#[test]
fn a_post_office_lets_mail_alone_wait_longer() {
    let waiting = |post: bool| {
        let mut draws = [house([0.0; 3], [40.0; 3]), QUIET, house([1.0; 3], [0.0; 3])];
        draws[0].post = post;
        let mut freight = towns(draws, 1);
        freight.open_stop(0, PLACES[0], 10.0).expect("a station");
        freight.warm_up();
        freight.advance_quarters(4 * 12 * 112);
        [PASSENGERS, MAIL].map(|kind| of(&freight, kind).len())
    };
    let ([some, mail], [same, more]) = (waiting(false), waiting(true));
    assert_eq!(some, same);
    // It loses a week every other week.
    assert!(
        (mail * 19 / 10..=mail * 21 / 10).contains(&more),
        "{mail} and {more}"
    );
}

#[test]
fn events_make_more_or_fewer_of_one_kind_set_out() {
    let sent = |factor: f32| {
        let mut freight = far_travel();
        let mut cargo = vec![1.0; freight.map().cargo.len()];
        let mail = (freight.map().cargo.iter()).position(|cargo| cargo.name == "Mail");
        cargo[mail.expect("mail")] = factor;
        let output = || Output {
            all: [1.0; 2],
            cargo: cargo.clone(),
        };
        freight.set_outside(Some(Outside {
            price: vec![1.0; cargo.len()],
            made: BTreeMap::from([((false, 0), output()), ((true, 0), output())]),
            lands: BTreeMap::new(),
        }));
        freight.warm_up();
        [PASSENGERS, MAIL].map(|kind| of(&freight, kind).len())
    };
    let ([_, usual], [passengers, double], [_, none]) = (sent(1.0), sent(2.0), sent(0.0));
    assert!(
        (usual * 17 / 10..=usual * 23 / 10).contains(&double),
        "{usual} and {double}"
    );
    assert_eq!(none, 0);
    assert!(passengers > 40);
}

#[test]
fn more_track_lets_more_travel() {
    let sent = |pieces| {
        let mut freight = far_travel();
        freight.count_track(pieces);
        freight.warm_up();
        freight.parties().len() as f64
    };
    let (few, many) = (sent(149), sent(1_900 - 1));
    assert!((many / few - 0.92 / 0.5).abs() < 0.1, "{few} and {many}");
}

#[test]
fn a_state_with_groups_and_ways_goes_on_to_the_bit() {
    let mut freight = far_travel();
    freight.warm_up();
    open_all(&mut freight);
    freight.count_track(700);
    freight.learn_way(0, 1, [true, false, true], 9_000.0);
    freight.learn_way(1, 2, [true; 3], 5_000.0);
    freight.advance_quarters(500);
    let (map, state) = (freight.map().clone(), freight.state());
    let draws = vec![house([0.0; 3], [40.0; 3]), QUIET, house([1.0; 3], [0.0; 3])];
    let mut again = Freight::resume_with(map.clone(), Some(draws), &state).expect("resumed");
    assert_eq!(
        (again.state(), again.digest()),
        (state.clone(), freight.digest())
    );
    for model in [&mut freight, &mut again] {
        model.advance_quarters(3_000);
    }
    assert_eq!(again.state(), freight.state());
    assert!(
        Freight::resume(map.clone(), &state).is_err(),
        "without them"
    );
    let foreign = state.replace("party 0 ", "party 3 ");
    let draws = vec![QUIET; 3];
    assert!(Freight::resume_with(map, Some(draws), &foreign).is_err());
}

const FAR_AT: WorldPoint = [4000.0, 1500.0];
const FAR: usize = MINE + 1;
const MIDDLE: usize = MINE + 2;

/// [`ore`]'s mine and town with a third place behind them: the mine sends out ore and
/// people who go to the third place, which sends people back.
fn travelling(mines: f64, people: f32) -> Session {
    travelling_by(mines, people, 3, Vec::new())
}

/// The same with types of houses that nobody has built, each with what it is to the three.
fn travelling_by(mines: f64, people: f32, seed: u64, houses: Vec<(&str, f64, Draw)>) -> Session {
    let mut map = map(mines);
    let mut cargo = map.cargo[2].clone();
    cargo.name = "Passengers".to_string();
    map.cargo.push(cargo);
    let mut far = map.kinds[1].clone();
    (far.name, far.recipes) = ("Resort".to_string(), Vec::new());
    map.kinds.push(far);
    for (name, cost, _) in &houses {
        let mut kind = map.kinds[3].clone();
        (kind.name, kind.cost) = (name.to_string(), *cost);
        map.kinds.push(kind);
    }
    map.buildings.push(Placed {
        kind: 3,
        x: FAR_AT[0] / 92.0,
        z: FAR_AT[1] / 92.0,
        size: 1,
        town: 7,
    });
    let mut freight = Freight::new(map, seed, 1).expect("freight");
    let source = house([1.0; 3], [people, 0.0, 0.0]);
    let mut draws = vec![source, QUIET, QUIET, source];
    draws.extend(houses.into_iter().map(|(_, _, draw)| draw));
    freight.let_travel(draws, seed);
    freight.warm_up();
    let mut opening: Opening = opened(freight);
    opening.names = BTreeMap::from([(7, "Seaside".to_string())]);
    opening.looks = BTreeMap::from([("Quick".to_string(), 3)]);
    let session = plain().with_freight(opening).and_then(Session::with_trains);
    session.expect("a game with passengers")
}

/// A line from the mine to the third place, with a station beside it on the way.
fn line(session: &mut Session) {
    for at in [MINE_AT, FAR_AT] {
        order(session, SessionOrder::BuildStation { at, heading: 0.0 });
    }
    let [_, ahead] = station_points(MINE_AT, 0.0);
    let [behind, _] = station_points(FAR_AT, 0.0);
    let join = |station, point| Some(Join::Station { station, point });
    let path = BuildTrackPath {
        points: vec![ahead, [TOWN_AT[0], ahead[1]], behind],
        joins: [join(MINE, 1), join(FAR, 0)],
    };
    order(session, SessionOrder::BuildTrackPath(path));
    let beside = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [TOWN_AT[0], ahead[1]],
        flipped: false,
        size: Default::default(),
    };
    order(session, beside);
}

fn choose(train: usize, station: Option<usize>, cargo: CargoChoice) -> SessionOrder {
    SessionOrder::ChooseCargo {
        train,
        station,
        cargo,
    }
}

fn named(names: &[&str]) -> CargoChoice {
    CargoChoice::Named(names.iter().map(|name| name.to_string()).collect())
}

fn digest(session: &Session) -> String {
    let bytes = session.state_digest();
    bytes.map(|byte| format!("{byte:02x}")).concat()
}

fn loads(session: &Session, cargo: &str) -> f64 {
    let hauled = session.hauled(Some(cargo.as_bytes()), Period::LifeToDate);
    hauled.expect("counted")
}

#[test]
fn passengers_are_carried_paid_and_counted_by_the_year() {
    let mut session = travelling(0.0, 60.0);
    line(&mut session);
    let there = session.travellers(MINE);
    assert_eq!(there.len(), 1, "all go to one town: {there:?}");
    assert_eq!(
        (there[0].cargo.as_str(), there[0].to.as_str()),
        ("Passengers", "Seaside")
    );
    assert!(there[0].loads > 5.0 && there[0].fare > 5_000.0);
    assert_eq!(there[0].stations, [FAR]);
    train(&mut session, 2, &[MINE, FAR]);
    let aboard = session.aboard();
    assert_eq!(aboard.len(), 1);
    assert_eq!(
        (aboard[0].cargo.as_str(), aboard[0].loads),
        ("Passengers", 2.0)
    );
    // A quick look at the new stations' terms, 1.15 each, and at the locomotive, 1.2.
    let fare = 2.0 * there[0].fare * 1.2;
    assert!(
        (aboard[0].dollars / fare - 1.0).abs() < 0.05,
        "{} of {fare}",
        aboard[0].dollars
    );
    let cash = session.player().cash;
    session.step_ticks(TPM * 24);
    let trip = session.trains()[0].last.expect("a trip").clone();
    assert!(trip
        .cargo
        .iter()
        .all(|line| line.cargo == "Passengers" && line.dollars > 0.0));
    assert!(session.player().cash > cash);
    assert_eq!(session.player().revenue, {
        let years = session.takings();
        years
            .iter()
            .flat_map(|year| &year.lines)
            .map(|line| line.dollars)
            .sum::<f64>()
    });
    let years = session.takings();
    assert_eq!(
        years.iter().map(|year| year.year).collect::<Vec<_>>(),
        [1841, 1840]
    );
    let sum: f64 = years
        .iter()
        .flat_map(|year| &year.lines)
        .map(|line| line.loads)
        .sum();
    assert!((sum - loads(&session, "passengers")).abs() < 0.01);
}

#[test]
fn passengers_change_trains_where_no_train_goes_the_whole_way() {
    let mut session = travelling(0.0, 60.0);
    line(&mut session);
    train(&mut session, 2, &[MINE, MIDDLE]);
    assert_eq!(session.aboard(), [], "nobody goes to the middle");
    train(&mut session, 2, &[MIDDLE, FAR]);
    session.step_ticks(TPM * 36);
    for train in session.trains() {
        let trip = train.last.expect("both came round");
        assert_eq!(trip.cargo[0].cargo, "Passengers", "train {}", train.id);
    }
}

#[test]
fn a_train_takes_what_it_is_told_to_from_its_next_loading_on() {
    let taken = |cargo: Option<CargoChoice>| {
        let mut session = travelling(60.0, 60.0);
        line(&mut session);
        train(&mut session, 4, &[MINE, FAR]);
        if let Some(cargo) = cargo {
            order(&mut session, choose(1, None, cargo));
            // The choice does not empty the train that has loaded.
            assert!(!session.aboard().is_empty());
        }
        session.step_ticks(TPM * 60);
        [loads(&session, "Ore"), loads(&session, "Passengers")]
    };
    let [_, people] = taken(None);
    let [ore, none] = taken(Some(CargoChoice::Goods));
    let [some, travellers] = taken(Some(CargoChoice::Express));
    let [named_ore, _] = taken(Some(named(&["ore"])));
    assert!(people > 10.0 && travellers > 10.0);
    // What was aboard when it was told is all of the other kind.
    assert!(none <= 4.0 && some <= 4.0, "{none} and {some}");
    assert_eq!(ore, named_ore, "ore is all the goods there are");
}

#[test]
fn a_stations_own_choice_holds_there_alone() {
    let mut session = travelling(60.0, 60.0);
    line(&mut session);
    train(&mut session, 4, &[MINE, FAR]);
    order(&mut session, choose(1, Some(FAR), named(&["Tools"])));
    session.step_ticks(TPM * 40);
    let from = |session: &Session| {
        let choices = session.trains()[0].choices.expect("choices").clone();
        (choices.all, choices.at)
    };
    let (all, at) = from(&session);
    assert_eq!(all, CargoChoice::AsItComes);
    assert_eq!(at, BTreeMap::from([(FAR, named(&["Tools"]))]));
    // Empty back: its trips brought one way's passengers.
    let trip = session.trains()[0].last.expect("a trip").clone();
    assert!(trip.cargo[0].loads <= 4.0);
    // New stops without the station leave its choice behind; one for all takes it back.
    let assign = |stops: Vec<usize>| SessionOrder::AssignSchedule {
        train: 1,
        stops,
        dwell_ticks: 5,
    };
    order(&mut session, assign(vec![FAR, MIDDLE]));
    assert_eq!(from(&session).1.len(), 1);
    order(&mut session, assign(vec![MINE, MIDDLE]));
    assert_eq!(from(&session).1.len(), 0);
}

#[test]
fn a_choice_that_cannot_be_is_refused_and_changes_nothing() {
    let mut session = travelling(12.0, 60.0);
    line(&mut session);
    let refused = |session: &mut Session, order: SessionOrder| {
        let before = digest(session);
        let refusal = session.apply(order).expect_err("refused");
        assert_eq!(digest(session), before);
        match refusal {
            Refusal::Cargo(reason) => reason,
            other => panic!("{other:?}"),
        }
    };
    let none = refused(&mut session, choose(1, None, CargoChoice::Goods));
    assert_eq!(none, CargoRefusal::UnknownTrain { train: 1 });
    train(&mut session, 2, &[MINE, FAR]);
    for (order, reason) in [
        (
            choose(1, Some(MIDDLE), CargoChoice::Goods),
            CargoRefusal::NoStop { station: MIDDLE },
        ),
        (choose(1, None, named(&[])), CargoRefusal::NothingNamed),
        (
            choose(1, None, CargoChoice::Cars(vec![CarChoice::Any; 9])),
            CargoRefusal::TooManyCars,
        ),
        (
            choose(1, None, CargoChoice::Cars(vec![one("Spice")])),
            CargoRefusal::NotTraded {
                cargo: "Spice".to_string(),
            },
        ),
        (
            choose(1, None, named(&["Ore", "Spice"])),
            CargoRefusal::NotTraded {
                cargo: "Spice".to_string(),
            },
        ),
    ] {
        assert_eq!(refused(&mut session, order), reason);
    }
    // A game with goods alone.
    let mut older = plain()
        .with_freight(opening(12.0))
        .and_then(Session::with_trains);
    let older = older.as_mut().expect("a game");
    railway(older);
    train(older, 1, &[MINE, TOWN]);
    let reason = refused(older, choose(1, None, CargoChoice::Goods));
    assert_eq!(reason, CargoRefusal::GoodsAlone);
    assert!(!older.has_express() && older.travellers(MINE).is_empty());
}

fn one(cargo: &str) -> CarChoice {
    CarChoice::One(cargo.to_string())
}

/// Two of ore and one of whatever travels: so many cars the train has, whatever pays more,
/// and one place finds nothing without keeping the next empty.
#[test]
fn each_car_can_be_chosen_by_itself() {
    // The most of each it left the mine with, and the most cars.
    let left = |cars: Option<Vec<CarChoice>>| {
        let boot = travelling(60.0, 60.0);
        let mut session = boot.clone();
        line(&mut session);
        train(&mut session, 4, &[MINE, FAR]);
        if let Some(cars) = cars {
            order(&mut session, choose(1, Some(MINE), CargoChoice::Cars(cars)));
            // From its next loading on.
            session.step_ticks(TPM * 24);
        }
        let mut most = [0.0_f64; 3];
        for _ in 0..TPM * 60 {
            session.step_ticks(1);
            let status = session.trains()[0];
            let trip = status.trip.expect("a trip");
            if trip.dwelling() || trip.stops.last().map(|stop| stop.slot) != Some(MINE) {
                continue;
            }
            most[2] = most[2].max(status.loaded as f64);
            for (nth, cargo) in ["Ore", "Passengers"].into_iter().enumerate() {
                let lines = session.aboard();
                let line = lines.iter().find(|line| line.cargo == cargo);
                most[nth] = most[nth].max(line.map_or(0.0, |line| line.loads));
            }
        }
        let again = Session::replay(boot, session.orders(), session.tick()).expect("replays");
        assert_eq!(digest(&again), digest(&session));
        most
    };
    let [ore, people, cars] = left(None);
    assert!(ore > 2.0 || people > 1.0, "{ore} and {people}");
    assert_eq!(cars, 4.0, "as many as it was bought with");
    let [ore, people, cars] = left(Some(vec![
        one("Mail"),
        one("Ore"),
        one("ore"),
        CarChoice::Express,
    ]));
    assert!(ore > 1.0 && ore <= 2.0, "{ore}");
    assert!(people > 0.0 && people <= 1.0, "{people}");
    assert_eq!(cars, 3.0, "no mail travels");
    // More cars than it was bought with, and none at all.
    let [ore, people, cars] = left(Some(vec![CarChoice::Goods; 6]));
    assert!(ore > 4.0 && people == 0.0, "{ore} and {people}");
    assert_eq!(cars, 6.0);
    assert_eq!(left(Some(Vec::new())), [0.0; 3]);
}

fn wait(train: usize, station: Option<usize>, cars: usize) -> SessionOrder {
    SessionOrder::WaitForCars {
        train,
        station,
        cars,
    }
}

#[test]
fn a_train_waits_for_its_least_number_of_cars_for_as_long_as_it_takes() {
    // How many cars it had each time it left the mine and the third place, and its trips.
    let left = |told: Option<(Option<usize>, usize)>| {
        let mut session = travelling(3.0, 12.0);
        line(&mut session);
        train(&mut session, 4, &[MINE, FAR]);
        if let Some((station, cars)) = told {
            order(&mut session, wait(1, station, cars));
        }
        let (mut left, mut stood) = ([Vec::new(), Vec::new()], None);
        for _ in 0..TPM * 60 {
            session.step_ticks(1);
            let status = session.trains()[0];
            let trip = status.trip.expect("a trip");
            let at = trip.dwelling().then(|| trip.stops.last().unwrap().slot);
            if let (Some(from), None) = (stood, at) {
                left[usize::from(from == FAR)].push(status.loaded);
                assert!(!status.waits_for_cars);
            }
            stood = at;
        }
        let least = |side: usize| left[side].iter().copied().min().expect("it left");
        (least(0), least(1), left[0].len())
    };
    let (mine, far, trips) = left(None);
    assert!(mine < 3 && far < 3, "{mine} and {far}");
    assert_eq!(left(Some((None, 0))), (mine, far, trips), "as if not told");
    let (told_mine, told_far, fewer) = left(Some((None, 3)));
    assert!(
        told_mine >= 3 && told_far >= 3,
        "{told_mine} and {told_far}"
    );
    assert!(fewer < trips && fewer > 1, "{fewer} trips for {trips}");
    let (_, there, _) = left(Some((Some(FAR), 3)));
    assert!(there >= 3, "{there}");
    let (here, _, _) = left(Some((Some(FAR), 3)));
    assert!(here < 3, "the other station is not told: {here}");
}

#[test]
fn a_train_that_waits_for_what_never_comes_stands_until_it_is_told_otherwise() {
    let mut session = travelling(0.0, 60.0);
    line(&mut session);
    train(&mut session, 4, &[MINE, FAR]);
    order(&mut session, wait(1, None, 1));
    order(&mut session, choose(1, Some(FAR), named(&["Ore"])));
    session.step_ticks(TPM * 60);
    let stands = |session: &Session| {
        let status = session.trains()[0];
        let trip = status.trip.expect("a trip");
        (status.waits_for_cars, trip.stops.last().unwrap().slot)
    };
    assert_eq!(stands(&session), (true, FAR));
    let kept = session.trains()[0].least.expect("told").clone();
    assert_eq!((kept.all, kept.at.len()), (1, 0));
    order(&mut session, wait(1, Some(FAR), 0));
    session.step_ticks(2);
    assert!(!session.trains()[0].trip.expect("a trip").dwelling());
    // New stops without the station leave its number behind.
    let assign = SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![MINE, MIDDLE],
        dwell_ticks: 5,
    };
    order(&mut session, assign);
    let least = session.trains()[0].least.expect("told");
    assert!(least.at.is_empty());
}

/// A dining car has passengers pay a fifth more, and nobody else (`0x0041bf90`).
#[test]
fn passengers_pay_a_fifth_more_with_a_dining_car() {
    let trips = |dining: bool| {
        let mut session = travelling(96.0, 12.0);
        line(&mut session);
        train(&mut session, 6, &[MINE, MIDDLE, FAR]);
        if dining {
            let caboose = false;
            let extras = Extras { caboose, dining };
            let (train, station) = (1, None);
            order(
                &mut session,
                SessionOrder::AddCars {
                    train,
                    station,
                    extras,
                },
            );
        }
        let paid = |session: &Session, passengers: bool| -> f64 {
            let trips = session.trip_receipts().iter();
            let lines = trips.flat_map(|trip| &trip.cargo);
            let of = lines.filter(|one| (one.cargo == "Passengers") == passengers);
            of.map(|one| one.dollars).sum()
        };
        // As long as nothing hangs on the money, the two games are one but for that.
        session.step_ticks(TPM * 12);
        [true, false].map(|passengers| paid(&session, passengers))
    };
    let ([people, rest], [dined, other]) = (trips(false), trips(true));
    assert!(people > 0.0 && rest > 0.0, "{people} and {rest}");
    assert!((dined / people - 1.2).abs() < 1e-9, "{dined} and {people}");
    assert_eq!(other, rest);
}

const HOTEL: usize = 1;

/// What the houses are to the three, by the place of each among [`INNS`]; the last is a post
/// office.
fn houses() -> Vec<(&'static str, f64, Draw)> {
    let inn = |inn| Draw {
        inn: Some(inn),
        ..QUIET
    };
    let post = Draw {
        post: true,
        ..QUIET
    };
    vec![
        ("Restaurant", 50_000.0, inn(0)),
        ("Hotel", 100_000.0, inn(HOTEL)),
        ("Saloon", 50_000.0, inn(2)),
        ("PostOffice", 25_000.0, post),
    ]
}

fn sold(bars_houses: bool) -> IndustryRules {
    let types = houses().into_iter().map(|(name, cost, _)| IndustryType {
        name: name.to_string(),
        label: name.to_string(),
        cost: cost as i64,
        base: cost as i64,
        upgrade: None,
        first_year: if name == "Hotel" { 1830 } else { 0 },
        offered: true,
        can_build: true,
        can_buy: true,
        model: name.to_string(),
        half: [30.0, 30.0],
    });
    IndustryRules {
        houses: types.collect(),
        bars_houses,
        ..IndustryRules::default()
    }
}

/// Costs of nothing but the houses.
fn free() -> Prices {
    let engine = LocomotivePrice {
        name: "Quick".to_string(),
        price: 0.0,
        upkeep: 0.0,
    };
    Prices::new(0.0, vec![engine])
}

/// The game of [`travelling`] with money, and a train between the first place and the third.
fn with_houses(seed: u64) -> Session {
    let session = travelling_by(12.0, 60.0, seed, houses());
    let session = session.with_prices(free()).expect("prices");
    let mut session = session.with_industry(sold(false)).expect("industry");
    line(&mut session);
    train(&mut session, 4, &[MINE, FAR]);
    session
}

fn put_up(kind: &str, at: WorldPoint) -> SessionOrder {
    SessionOrder::BuildIndustry {
        kind: kind.to_string(),
        at,
        heading: 0.0,
    }
}

/// So far off a station's middle, clear of the station and of the line.
fn off(station: WorldPoint, cells: f64) -> WorldPoint {
    [station[0], station[1] - cells * 92.0]
}

/// Hotels, taverns and restaurants live by the passengers of the stations within 7 cells
/// (`0x00467a10`, `0x0040d380`).
#[test]
fn a_hotel_takes_the_money_of_groups_at_a_station_near_it() {
    // By house, the times that groups left money in it, over some games.
    let mut times = [0.0; 3];
    let mut groups = 0.0;
    for seed in 1..=6 {
        let mut session = with_houses(seed);
        let cash = session.player().cash;
        for kind in ["Restaurant", "Hotel", "Saloon"] {
            let by = ["Restaurant", "Hotel", "Saloon"]
                .iter()
                .position(|one| *one == kind);
            let at = off(FAR_AT, 3.0);
            let at = [at[0] + 80.0 * by.unwrap() as f64, at[1]];
            order(&mut session, put_up(kind, at));
        }
        assert_eq!(session.player().cash, cash - 200_000.0);
        assert_eq!(session.industries_owned(), 3);
        session.step_ticks(TPM * 24);
        let mut earned = 0.0;
        for one in session.industries() {
            let (_, left) = INNS[(one.works - 3).min(2)];
            let books = one.books;
            let revenue: f64 = books.revenue.iter().map(|sum| f64::from(*sum)).sum();
            assert_eq!(revenue % left, 0.0, "{}: {revenue}", one.kind);
            times[one.works - 3] += revenue / left;
            // A quarter of a hundredth of its cost each month.
            let overhead: f64 = books.overhead.iter().map(|sum| f64::from(*sum)).sum();
            let cost = if one.kind == "Hotel" {
                100_000.0
            } else {
                50_000.0
            };
            assert_eq!(overhead, cost * 0.0025 * 24.0, "{}", one.kind);
            earned += revenue - overhead;
        }
        // All of it is the company's, as profits of its industry.
        let profit = session.industry_profit(false).expect("industry");
        assert!((profit - earned).abs() < 1e-6, "{profit} and {earned}");
        // Who gets off at the third place has arrived, and who boards there sets out.
        let trips = session.trip_receipts().iter().flat_map(|trip| &trip.cargo);
        let people = trips.filter(|one| one.cargo == "Passengers");
        groups += people.map(|one| one.loads * 5.0).sum::<f64>();

        let mut fresh = session.clone();
        fresh.reset();
        let again = Session::replay(fresh, session.orders(), session.tick());
        let again = again.expect("it replays");
        assert_eq!(again.state_digest(), session.state_digest());
    }
    // As many set out as arrive, near enough: 30 % at the restaurant, 20 % at the hotel and
    // 35 % at the tavern.
    let shares = times.map(|times| times / groups);
    for (share, chance) in shares.iter().zip([0.3, 0.2, 0.35]) {
        assert!((share - chance).abs() < 0.05, "{shares:?} of {groups}");
    }
}

/// One further than 7 cells gets nothing; of two the nearer gets more, and one at the edge
/// not all of it.
#[test]
fn a_house_far_off_gets_less_and_then_nothing() {
    let earned = |places: &[f64]| -> Vec<f64> {
        let mut sums = vec![0.0; places.len()];
        for seed in 1..=4 {
            let mut session = with_houses(seed);
            for away in places {
                order(&mut session, put_up("Saloon", off(FAR_AT, *away)));
            }
            session.step_ticks(TPM * 24);
            for (sum, one) in sums.iter_mut().zip(session.industries()) {
                let books = one.books.revenue.iter();
                *sum += books.map(|sum| f64::from(*sum)).sum::<f64>();
            }
        }
        sums
    };
    assert_eq!(earned(&[7.1]), [0.0]);
    let (near, edge) = (earned(&[1.9])[0], earned(&[6.9])[0]);
    // (6.9 + 3) × 1 to 1,000 is under 5,000 every other time.
    assert!((edge / near - 0.505).abs() < 0.12, "{edge} of {near}");
    let both = earned(&[2.0, 6.5]);
    assert!(both[0] > 1.5 * both[1] && both[1] > 0.0, "{both:?}");
}

/// *Orient Express* has guests pay 15 % more. Nothing in a game's text tells of it: games
/// that were kept before there were hotels stay what they were.
#[test]
fn an_event_can_have_guests_pay_more() {
    let after = |more: i32| {
        let effect = Effect {
            kind: 0,
            action: Action::Modifier("hotel-revenue"),
            value: more,
            operation: Operation::Add,
            lasts: None,
            site: None,
            name: None,
        };
        let session = travelling_by(12.0, 60.0, 3, houses());
        let mut session = (session.with_prices(free()))
            .and_then(|one| one.with_industry(sold(false)))
            .and_then(Session::with_events)
            .and_then(|one| one.with_rules(gives(effect, 0, RULES_VERSION)))
            .expect("a game with events");
        line(&mut session);
        train(&mut session, 4, &[MINE, FAR]);
        session.step_ticks(TPM * 3);
        session
    };
    let sessions = [after(0), after(15)];
    let [plain, more] = sessions.map(|mut session| {
        order(&mut session, put_up("Hotel", off(FAR_AT, 3.0)));
        let digest = session.state_digest();
        session.step_ticks(TPM * 8);
        let revenue = session.industries()[0].books.revenue[0];
        (digest, f64::from(revenue))
    });
    assert_eq!(plain.0, more.0);
    assert!(
        (more.1 / plain.1 - 1.15).abs() < 1e-4 && plain.1 > 0.0,
        "{plain:?} {more:?}"
    );
}

#[test]
fn a_scenario_can_bar_the_houses_and_one_that_is_sold_earns_nobody_a_thing() {
    let session = travelling_by(12.0, 60.0, 3, houses());
    let session = session.with_prices(free()).unwrap();
    let mut barred = session.clone().with_industry(sold(true)).unwrap();
    assert!(barred.houses_to_build().is_empty());
    let refusal = barred.apply(put_up("Hotel", off(FAR_AT, 3.0)));
    assert_eq!(refusal.unwrap_err().name(), "IndustryBuildingBarred");

    let mut session = with_houses(3);
    let names = session.houses_to_build();
    let names: Vec<&str> = names.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Hotel", "PostOffice", "Restaurant", "Saloon"]);
    assert!(session.industries_to_build().is_empty());
    order(&mut session, put_up("Hotel", off(FAR_AT, 3.0)));
    let works = session.industries()[0].works;
    let cash = session.player().cash;
    order(&mut session, SessionOrder::SellIndustry { works });
    assert_eq!(session.player().cash, cash + 50_000.0);
    let before = session.industry_profit(false);
    session.step_ticks(TPM * 24);
    assert_eq!(session.industry_profit(false), before);
    // Its books go on, and anybody may buy it.
    let one = session.industry(works).expect("it stands");
    assert!(one.books.revenue.iter().sum::<f32>() > 0.0 && one.price.is_some());
}

#[test]
fn a_wait_that_cannot_be_is_refused() {
    let mut session = travelling(12.0, 60.0);
    line(&mut session);
    let refused = |session: &mut Session, order| match session.apply(order) {
        Err(Refusal::Cargo(reason)) => reason,
        other => panic!("{other:?}"),
    };
    let nobody = refused(&mut session, wait(1, None, 1));
    assert_eq!(nobody, CargoRefusal::UnknownTrain { train: 1 });
    train(&mut session, 2, &[MINE, FAR]);
    let (many, there) = (wait(1, None, 3), wait(1, Some(MIDDLE), 1));
    assert_eq!(
        refused(&mut session, many),
        CargoRefusal::TooFewCars { cars: 2 }
    );
    assert_eq!(
        refused(&mut session, there),
        CargoRefusal::NoStop { station: MIDDLE }
    );
    // A game that was begun before knows no such order.
    let older = plain().with_freight(opening(12.0));
    let mut older = older.and_then(|game| game.with_trains_of(8)).expect("game");
    railway(&mut older);
    train(&mut older, 2, &[MINE, TOWN]);
    assert_eq!(
        refused(&mut older, wait(1, None, 1)),
        CargoRefusal::NoWaiting
    );
    assert!(older.trains()[0].least.is_none());
}

#[test]
fn a_game_with_passengers_aboard_replays_to_its_digest() {
    let mut session = travelling(24.0, 60.0);
    let boot = session.clone();
    line(&mut session);
    train(&mut session, 3, &[MINE, MIDDLE]);
    train(&mut session, 3, &[FAR, MIDDLE]);
    order(&mut session, choose(2, None, CargoChoice::Express));
    order(
        &mut session,
        choose(1, Some(MINE), named(&["Passengers", "Ore"])),
    );
    session.step_ticks(TPM * 7 + 3);
    let aboard = |session: &Session| {
        let trains = session.trains();
        let lines = trains
            .iter()
            .flat_map(|train| session.aboard_train(train.id));
        lines.filter(|line| line.cargo == "Passengers").count()
    };
    while aboard(&session) == 0 {
        session.step();
    }
    let kept = session.tick();
    let mut again = Session::replay(boot.clone(), session.orders(), kept).expect("replayed");
    assert_eq!(digest(&again), digest(&session));
    for session in [&mut session, &mut again] {
        session.step_ticks(TPM * 30);
    }
    assert_eq!(digest(&again), digest(&session));
    // A choice and those aboard are part of the state.
    let mut other = Session::replay(boot, session.orders(), session.tick()).expect("replayed");
    order(&mut other, choose(1, None, CargoChoice::AsItComes));
    assert_ne!(digest(&other), digest(&session));
    session.reset();
    assert_eq!(session.travellers(MINE), []);
}

#[test]
fn a_medal_for_passengers_is_judged_where_they_travel() {
    let gold = Verdict::Won(Medal::Gold);
    let ruled = |session: Session, version| session.with_rules(asks_for(6, version)).unwrap();
    let older = ruled(plain().with_freight(opening(12.0)).unwrap(), 6);
    assert!(!older.can_judge(gold));
    let mut session = ruled(travelling(0.0, 60.0), RULES_VERSION);
    assert!(session.can_judge(gold));
    line(&mut session);
    train(&mut session, 2, &[MINE, FAR]);
    while session.outcome() == Outcome::Pending {
        assert!(loads(&session, "Passengers") < 8.0);
        session.step();
        assert!(session.month() < 200);
    }
    assert!(loads(&session, "Passengers") >= 6.0);
}

/// Gold at any week's end with so many loads of passengers hauled.
fn asks_for(loads: i32, version: u32) -> ScenarioRules {
    let gold = Effect {
        kind: 0,
        action: Action::Win(Medal::Gold),
        value: 1,
        operation: Operation::Flag,
        lasts: None,
        site: None,
        name: None,
    };
    gives(gold, loads, version)
}

fn gives(effect: Effect, loads: i32, version: u32) -> ScenarioRules {
    let none = || EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects: Vec::new(),
    };
    let gold = EffectList {
        effects: vec![effect],
        ..none()
    };
    let event = ScenarioEvent {
        id: 1,
        name: Vec::new(),
        text: Vec::new(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Dialog,
        trigger: Trigger::WeekEnd,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Territory::All,
        conditions: vec![Condition {
            kind: 0,
            measure: Measure::CargoLoads(Haul::Company, Period::LifeToDate, 1),
            comparison: Comparison::AtLeast,
            operand: Operand::Value(loads),
            join: Fold::And,
            places: [0, 0],
            cargo: Some(b"Passengers".to_vec()),
        }],
        effects: [gold, none(), none(), none()],
    };
    ScenarioRules {
        version,
        rules: Rules::new(Scenario {
            events: vec![event],
            end_offset: 0,
        }),
        cities: BTreeMap::new(),
        territories: vec![1],
    }
}

/// Steps until a trip has ended.
fn a_trip(session: &mut Session) {
    let trips = session.player().trips;
    while session.player().trips == trips {
        assert!(session.tick() < TPM * 24, "no trip in two years");
        session.step();
    }
}

/// The boundary of rule F in `docs/evidence/rules-106-v1.md`, and the case both original
/// programs have played (`docs/evidence/named-car-v1.md`): a train is told to take ore by
/// name to where it is worth less. 1.05 leaves it, 1.06 takes it and pays for it.
#[test]
fn by_the_rules_of_1_06_one_cargo_by_name_is_taken_at_a_loss() {
    let (ore, both) = (|| named(&["Ore"]), || named(&["Ore", "Tools"]));
    let loaded = |community: Option<u32>, choice: CargoChoice, stops: [usize; 2]| {
        let mut session = travelling(24.0, 0.0);
        if let Some(version) = community {
            session = session.with_community(version).unwrap();
        }
        line(&mut session);
        for station in stops {
            let mut freight = session.freight().unwrap();
            let cell = freight.stop_cell(station).unwrap();
            freight.add_stock(cell, ORE, 5.0);
        }
        let buy = SessionOrder::BuyTrain {
            locomotive: "Quick".to_string(),
            cars: vec!["Boxcar".to_string()],
        };
        order(&mut session, buy);
        let id = session.player_train_id();
        order(&mut session, choose(id, None, choice.clone()));
        let assign = SessionOrder::AssignSchedule {
            train: id,
            stops: stops.to_vec(),
            dwell_ticks: 5,
        };
        let lost = session.would_lose(&choice, stops[0], stops[1]);
        order(&mut session, assign);
        (session, lost)
    };
    let down = [TOWN, MINE];
    // Without the rule, or with more than one name or none, it stays where it is.
    for (community, choice) in [
        (None, ore()),
        (Some(3), ore()),
        (Some(4), both()),
        (Some(4), CargoChoice::Goods),
        (Some(4), CargoChoice::AsItComes),
    ] {
        let (mut session, lost) = loaded(community, choice, down);
        assert_eq!(
            (session.aboard(), lost),
            (Vec::new(), None),
            "{community:?}"
        );
        a_trip(&mut session);
        assert_eq!(session.player().revenue, 0.0);
    }
    let (mut session, lost) = loaded(Some(4), ore(), down);
    let lost = lost.expect("it is told before");
    let [line] = &session.aboard()[..] else {
        panic!("one cargo");
    };
    let promised = line.dollars;
    assert!(
        (promised + lost * line.loads).abs() < 0.01,
        "{promised}, {lost}"
    );
    // As a gain is, by the easy game and two towns in their first year.
    let gap = lost / (1.37 * 1.15 * 1.15);
    assert!((1_000.0..1_500.0).contains(&gap), "{gap}");
    let cash = session.player().cash;
    while session.player().revenue == 0.0 {
        assert!(session.tick() < TPM * 24, "it does not arrive");
        session.step();
    }
    // It keeps as goods do: what is lost is a little less on arrival. The company pays.
    let paid = session.player().revenue;
    assert!(
        paid < promised * 0.95 && paid > promised,
        "{paid} of {promised}"
    );
    assert!(session.player().cash <= cash + paid + 0.01);

    // The other way it gains less than $1,500: left before, taken now, and no loss is
    // told of.
    for (community, cars) in [(None, 0), (Some(3), 0), (Some(4), 1)] {
        let (session, lost) = loaded(community, ore(), [MINE, TOWN]);
        assert_eq!(
            (session.aboard().len(), lost),
            (cars, None),
            "{community:?}"
        );
    }
}

/// The map of a cargo (#684, `docs/evidence/cargo-map-v1.md`) says of a place what a station
/// there has, marks who makes it, and changes nothing.
#[test]
fn the_map_of_a_cargo_shows_its_price_and_where_it_lies() {
    let session = travelling(60.0, 60.0);
    let before = digest(&session);
    let map = session.cargo_map(Some("Ore")).expect("ore is traded");
    let at = MINE_AT.map(|part| part / 92.0);
    let mine = map.cell_at(at[0], at[1]).expect("on the map");
    let goods = session.goods_at(MINE_AT, "Ore").expect("a price");
    assert_eq!(map.prices[mine], goods.price);
    assert!(map.loads[mine] > 0.0 && f64::from(map.loads[mine]) <= goods.loads + 1e-6);
    assert_eq!(map.makes, [mine]);
    let dearest = map.dearest.expect("a dry cell");
    assert!(map.share(dearest) >= map.share(mine));
    assert!(map.prices.iter().all(|price| *price <= map.prices[dearest]));
    // People have no price, and all cargo is what lies there together.
    let people = session.cargo_map(Some("Passengers")).expect("they travel");
    assert!(people.prices.is_empty() && people.dearest.is_none());
    let all = session.cargo_map(None).expect("a game with goods");
    assert!(all.loads[mine] >= map.loads[mine] && all.share(mine).is_none());
    assert!(session.cargo_map(Some("Spice")).is_none());
    assert_eq!(digest(&session), before);
}
