//! Service towers and maintenance sheds (`docs/evidence/service-buildings-v1.md`), over
//! authored ground.

mod ore;

use std::collections::BTreeMap;

use engine::prices::{LocomotivePrice, Prices};
use engine::pull::{Car, Engine, Stock};
use engine::services::Serves;
use engine::session::{Refusal, Session, SessionOrder, TakeDown, TRAINS_VERSION};
use engine::track::{StationRefusal, WorldPoint};
use ore::*;
use rt3_kit::typed::Power;

fn boot(serviced: bool, height: impl Fn(usize) -> f32) -> Session {
    boot_by(serviced, height, (TRAINS_VERSION, 48.0))
}

/// [`boot`] with the trains of a version, where the mine makes so many loads a year.
fn boot_by(serviced: bool, height: impl Fn(usize) -> f32, (version, mines): (u32, f64)) -> Session {
    let stock = Stock {
        extras: Default::default(),
        engines: vec![Engine {
            name: "Quick".to_string(),
            id: "Quick".to_string(),
            power: Power::Steam,
            top_speed: 60.0,
            weight: 40.0,
            free: 200.0,
            fiftieth: 4.0,
            gathers: 4,
            reliability: 10,
            fuel: 6.0,
        }],
        cars: vec![Car {
            kind: "HOPPER".to_string(),
            years: [1800, 9999],
            weight: 10.0,
        }],
        cargo: BTreeMap::from([("Ore".to_string(), "HOPPER".to_string())]),
    };
    let prices = Prices {
        station: 50_000.0,
        track_per_unit: 10.0,
        fare_per_car_unit: 20.0,
        upkeep_per_year: 0.05,
        locomotives: vec![LocomotivePrice {
            name: "Quick".to_string(),
            price: 30_000.0,
            upkeep: 6_000.0,
        }],
    };
    let session = over(height)
        .with_prices(prices)
        .and_then(|session| session.with_freight(opening(mines)))
        .and_then(|session| session.with_trains_of(version))
        .and_then(|session| session.with_pull(stock))
        .expect("a game with pull");
    match serviced {
        true => session.with_services().expect("with towers and sheds"),
        false => session,
    }
}

/// The line between the mine and the town, with a train on it.
fn game(serviced: bool) -> Session {
    with_a_train(boot(serviced, |_| 10.0))
}

fn with_a_train(mut session: Session) -> Session {
    railway(&mut session);
    let buy = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string(); 2],
    };
    order(&mut session, buy);
    let train = session.player_train_id();
    let assign = SessionOrder::AssignSchedule {
        train,
        stops: vec![MINE, TOWN],
        dwell_ticks: 1,
    };
    order(&mut session, assign);
    session
}

fn place(session: &Session, serves: Serves, near: WorldPoint) -> SessionOrder {
    let (spot, flipped) = session.service_spot(serves, near).expect("track");
    SessionOrder::BuildService {
        serves,
        path: spot.path,
        at: spot.at,
        flipped,
    }
}

const MIDDLE: WorldPoint = [1_600.0, 1_500.0];
const FARTHER: WorldPoint = [1_900.0, 1_500.0];

/// The least of water, sand and oil that the train had in so many months.
fn least(session: &mut Session, months: u64) -> [f64; 3] {
    let mut least = [1.0_f64; 3];
    for _ in 0..TPM * months {
        session.step();
        if let Some(haul) = session.trains().first().and_then(|train| train.haul) {
            let now = [haul.water, haul.sand, haul.oil];
            least = [0, 1, 2].map(|index| least[index].min(now[index]));
        }
    }
    least
}

#[test]
fn a_station_gives_nothing_and_a_tower_and_a_shed_give_theirs() {
    // As it was: the stations serve, and nothing can be built.
    let mut old = game(false);
    let water = least(&mut old, 60);
    assert!(water[0] > 0.5 && water[2] > 0.5, "{water:?}");
    let tower = place(&old, Serves::Tower, MIDDLE);
    let refused = old.apply(tower);
    assert_eq!(refused, Err(Refusal::Station(StationRefusal::NoServices)));

    let mut dry = game(true);
    let none = least(&mut dry, 60);
    assert_eq!([none[0], none[2]], [0.0, 0.0], "it ran out of both");

    // A tower alone: water, and no oil.
    let mut wet = game(true);
    let tower = place(&wet, Serves::Tower, MIDDLE);
    order(&mut wet, tower);
    let some = least(&mut wet, 60);
    assert!(some[0] > 0.4 && some[2] == 0.0, "{some:?}");

    let mut both = wet.clone();
    let shed = place(&both, Serves::Shed, FARTHER);
    order(&mut both, shed);
    both.step_ticks(TPM * 6);
    let all = least(&mut both, 60);
    assert!(all[0] > 0.4 && all[2] > 0.4, "{all:?}");
    // The dry one, which has run out by now, comes less far in a year.
    let runs = |session: &mut Session| {
        let far = |session: &mut Session| {
            session.step();
            session.trains()[0].moved
        };
        (0..TPM * 12).map(|_| far(session)).sum::<f64>()
    };
    let (dry, wet) = (runs(&mut dry), runs(&mut wet));
    assert!(wet > 1.05 * dry, "{wet} {dry}");
}

#[test]
fn it_is_paid_kept_undone_and_taken_down_as_a_station_is() {
    let mut session = game(true);
    let before = (session.assets(), session.yearly_upkeep());
    let was = session.network().clone();
    let tower = place(&session, Serves::Tower, MIDDLE);
    order(&mut session, tower.clone());
    let shed = place(&session, Serves::Shed, FARTHER);
    order(&mut session, shed);
    let after = session.assets();
    assert_eq!(after.cash, before.0.cash - 130_000.0);
    assert!((after.stations - before.0.stations - 130_000.0).abs() < 1e-6);
    assert!((after.track - before.0.track).abs() < 1e-6);
    assert!((session.yearly_upkeep() - before.1 - 6_500.0).abs() < 1e-6);
    let names = |session: &Session| -> Vec<String> {
        let own = session.own_standing().map_or(&[][..], |own| &own.buildings);
        let mut here = session.services().into_iter();
        std::iter::from_fn(|| here.next().map(|index| own[index].name.clone())).collect()
    };
    let named = names(&session);
    assert!(named[0].ends_with(" Service Tower"), "{named:?}");
    assert!(named[1].ends_with(" Maintenance Facility"), "{named:?}");

    // Undo takes back the shed, the tower, and then what was built before them.
    let mut undone = session.clone();
    order(&mut undone, SessionOrder::RemoveLastBuild);
    assert_eq!(names(&undone).len(), 1);
    order(&mut undone, SessionOrder::RemoveLastBuild);
    assert!(undone.services().is_empty());
    assert_eq!(undone.assets(), before.0);
    assert_eq!(undone.network(), &was);
    order(&mut undone, tower.clone());
    assert_eq!(undone.services().len(), 1);

    // A second one on the same piece or the next is refused.
    let mut close = session.clone();
    let SessionOrder::BuildService { path, at, .. } = tower else {
        unreachable!()
    };
    let again = SessionOrder::BuildService {
        serves: Serves::Tower,
        path,
        at: [at[0] + 40.0, at[1]],
        flipped: true,
    };
    let refused = close.apply(again);
    assert_eq!(refused, Err(Refusal::Station(StationRefusal::NearAnother)));

    // Taken down it is written off, and the train finds no water there any more.
    let gone = session.services()[0];
    order(&mut session, TakeDown::Service(gone).order());
    assert!((session.assets().stations - before.0.stations - 100_000.0).abs() < 1e-6);
    assert_eq!(session.services().len(), 1);
    let left = least(&mut session, 60);
    assert!(left[0] == 0.0 && left[2] > 0.4, "{left:?}");
    let boot = {
        let mut boot = session.clone();
        boot.reset();
        boot
    };
    let replayed = Session::replay(boot, session.orders(), session.tick()).expect("replays");
    assert_eq!(replayed.state_line(), session.state_line());
}

#[test]
fn a_tower_stands_on_even_ground_and_a_shed_on_a_slope_too() {
    let mut session = boot(true, |col| if col < 17 { 10.0 } else { 80.0 });
    railway(&mut session);
    // The step of 70 lies between two columns, 92 units apart.
    let at = [16.5 * 92.0, 1_500.0];
    let refusal = |serves| {
        let (spot, flipped) = session.service_spot(serves, at).expect("track");
        session.check_service(serves, (spot.path, spot.at), flipped)
    };
    assert_eq!(refusal(Serves::Tower), Err(StationRefusal::TooSteep));
    assert!(refusal(Serves::Shed).is_ok(), "{:?}", refusal(Serves::Shed));
}

/// Trains that wait for each other before the tower, and that creep up to it so that a day
/// ends a hair before it, stop at it all the same: none ever runs dry.
#[test]
fn no_train_passes_a_tower_that_it_needs() {
    let mut session = boot(true, |col| {
        10.0 + 14.0 * (col as f32 - 11.0).clamp(0.0, 14.0)
    });
    railway(&mut session);
    let send = |session: &mut Session, cars: usize| {
        let buy = SessionOrder::BuyTrain {
            locomotive: "Quick".to_string(),
            cars: vec!["Boxcar".to_string(); cars],
        };
        order(session, buy);
        let assign = SessionOrder::AssignSchedule {
            train: session.player_train_id(),
            stops: vec![MINE, TOWN],
            dwell_ticks: 1,
        };
        order(session, assign);
    };
    for cars in [8, 8, 2, 5] {
        send(&mut session, cars);
        session.step_ticks(17);
    }
    for (serves, near) in [(Serves::Tower, MIDDLE), (Serves::Shed, FARTHER)] {
        let one = place(&session, serves, near);
        order(&mut session, one);
    }
    session.step_ticks(TPM * 12);
    let mut least = 1.0_f64;
    for _ in 0..TPM * 12 * 25 {
        session.step();
        for train in session.trains().iter().filter(|one| one.route.is_some()) {
            let haul = train.haul.expect("a haul");
            least = least.min(haul.water).min(haul.oil);
        }
    }
    // From one stop at the tower to the next chance are 42 pieces, there and back.
    assert!(least > 0.6 - 43.0 * 0.0022, "{least}");
}

/// Where the guide and the scripted player want the next: one in the middle of a short
/// line, and none where a train finds enough.
#[test]
fn the_next_one_belongs_where_a_train_would_run_short() {
    let mut session = game(true);
    let train = session.player_train_id();
    for serves in Serves::ALL {
        let (spot, flipped) = session.next_service(train, serves).expect("one is wanted");
        assert!((1_600.0..1_800.0).contains(&spot.at[0]), "{spot:?}");
        let build = SessionOrder::BuildService {
            serves,
            path: spot.path,
            at: spot.at,
            flipped,
        };
        order(&mut session, build);
        assert_eq!(session.next_service(train, serves), None);
    }
    assert_eq!(game(false).next_service(train, Serves::Tower), None);
}

/// The original sets the time to unload to nothing where nothing was put down (`trains` 8), so a
/// train with nothing to load either goes on as it comes. Before, it stood some days for it.
#[test]
fn a_train_with_nothing_to_do_at_a_stop_goes_on() {
    // Without ore there is nothing to carry.
    let round = |version| {
        let mut session = with_a_train(boot_by(true, |_| 10.0, (version, 0.0)));
        let mut stood = 0;
        for _ in 0..TPM * 36 {
            session.step();
            assert!(session.aboard().is_empty());
            let trains = session.trains();
            stood += usize::from(trains[0].trip.expect("a trip").dwelling());
        }
        (stood, session.player().trips)
    };
    let ((before, fewer), (stood, more)) = (round(7), round(8));
    assert!(
        before > 10 && 4 * stood < before,
        "{stood} of {before} days"
    );
    assert!(more > fewer, "{more} and {fewer} trips");
}

/// A train that is low stands at a tower as it comes onto its piece of track (`trains` 8), as
/// the original's does, and does not creep on to the middle of it.
#[test]
fn a_train_stands_at_a_tower_before_the_middle_of_its_piece() {
    let stand = |version| {
        let mut session = with_a_train(boot_by(true, |_| 10.0, (version, 0.0)));
        let tower = place(&session, Serves::Tower, MIDDLE);
        let SessionOrder::BuildService { at, .. } = tower else {
            unreachable!()
        };
        order(&mut session, tower);
        for _ in 0..TPM * 60 {
            session.step();
            let trains = session.trains();
            let trip = trains[0].trip.expect("a trip");
            let head = trip.movement.position().1;
            let away = (head[0] - at[0]).abs();
            if trains[0].moved == 0.0 && !trip.dwelling() && away < 20.0 {
                return away;
            }
        }
        panic!("it never stood there");
    };
    let (before, now) = (stand(7), stand(8));
    assert!(before < 1.0, "{before}");
    assert!((now - engine::bridge::PIECE / 2.0).abs() < 1.0, "{now}");
}
