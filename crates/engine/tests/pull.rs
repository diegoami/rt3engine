//! Locomotives that differ in pull, over authored ground (#413): each rule with numbers
//! that are made up.

mod ore;

use std::collections::BTreeMap;

use engine::bridge::PIECE;
use engine::carriage::Extras;
use engine::prices::{LocomotivePrice, Prices};
use engine::pull::{
    at_the_station, mean_age, older, quicker, would_run, Car, Engine, Haul, Load, Outside, Puller,
    Slopes, Stock, Under, BRAKED_OVER, BRAKES_OVER,
};
use engine::session::{
    Overlook, Priority, Refusal, ReplaceRefusal, Sandbox, SandboxRefusal, Session, SessionOrder,
    TrainStatus, TRAINS_VERSION,
};
use engine::track::BuildTrackPath;
use ore::*;
use rt3_kit::typed::Power;

fn engine(name: &str, top_speed: f64, free: f64) -> Engine {
    Engine {
        name: name.to_string(),
        id: name.to_string(),
        power: Power::Steam,
        top_speed,
        weight: 40.0,
        free,
        fiftieth: 4.0,
        gathers: 4,
        reliability: 5,
        fuel: 6.0,
    }
}

fn stock() -> Stock {
    let car = |kind: &str, years, weight| Car {
        kind: kind.to_string(),
        years,
        weight,
    };
    Stock {
        extras: [
            vec![
                car("CaboA", [1800, 1850], 7.0),
                car("CaboB", [1850, 1900], 13.0),
            ],
            vec![car("DinerA", [1800, 1849], 6.0)],
            vec![car("SeederA", [1800, 9999], 9.0)],
        ],
        engines: vec![engine("Quick", 60.0, 20.0), engine("Strong", 30.0, 200.0)],
        cars: vec![
            car("HOPPER", [1800, 1849], 10.0),
            car("HOPPER", [1850, 9999], 20.0),
            car("BOX", [1800, 9999], 8.0),
            car("PASSENGER", [1800, 9999], 5.0),
        ],
        cargo: BTreeMap::from([("Ore".to_string(), "HOPPER".to_string())]),
    }
}

fn at_work(engine: &Engine, age: i32) -> Puller<'_> {
    Puller {
        engine,
        age,
        outside: Outside::of_year(1840),
    }
}

fn level(length: f64) -> Slopes {
    Slopes::of(length, |along| ([along, 0.0], 10.0, 1.0))
}

/// A way that climbs `grade` units for each one along.
fn climb(length: f64, grade: f64) -> Slopes {
    Slopes::of(length, |along| ([along, 0.0], grade * along, 1.0))
}

fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}

#[test]
fn weight_over_what_it_pulls_freely_takes_a_fiftieth_for_each_part() {
    let quick = engine("Quick", 60.0, 20.0);
    let puller = at_work(&quick, 0);
    // 20 tons are free, and each 4 more take 2 % of what is left.
    near(puller.on_a_grade(0.0, 0.0), 60.0, 1e-9);
    near(puller.on_a_grade(20.0, 0.0), 60.0, 1e-9);
    near(puller.on_a_grade(24.0, 0.0), 60.0 * 0.98, 1e-4);
    near(puller.on_a_grade(40.0, 0.0), 60.0 * 0.98_f64.powi(5), 1e-4);
    near(
        puller.on_a_grade(30.0, 0.0),
        60.0 * 0.98_f64.powf(2.5),
        1e-4,
    );
    // Ten years cost 5 % more drag: 80 tons are 84, and 24 of them are over.
    let old = at_work(&quick, 10);
    near(old.on_a_grade(40.0, 0.0), 60.0 * 0.98_f64.powi(6), 1e-4);
    // Half the power makes twice the weight of it.
    let mut weak = puller;
    weak.outside.power = 0.5;
    near(weak.on_a_grade(0.0, 0.0), 60.0 * 0.98_f64.powi(5), 1e-4);
    // Nothing brings it under a mile an hour, and events change its speed.
    assert_eq!(puller.on_a_grade(1e6, 0.0), 1.0);
    let mut fast = puller;
    fast.outside.speed = 1.5;
    near(fast.on_a_grade(0.0, 0.0), 90.0, 1e-9);
}

#[test]
fn a_climb_weighs_more_and_a_fall_less() {
    let quick = engine("Quick", 60.0, 20.0);
    let puller = at_work(&quick, 0);
    // A slope counts with 0.18 of its angle, and its weight with the square.
    let counts = |grade: f64| {
        let part = grade.atan() * 0.18 / std::f64::consts::FRAC_PI_2 * 24.5 + 1.0;
        part * part
    };
    for grade in [0.02, 0.05, 0.2] {
        let over = 80.0 * counts(grade) - 60.0;
        let speed = 60.0 * 0.98_f64.powf(over.max(0.0) / 4.0);
        near(puller.on_a_grade(40.0, grade), speed, 1e-3);
    }
    let down = puller.on_a_grade(40.0, -0.05);
    assert!(down > puller.on_a_grade(40.0, 0.0), "{down}");
    // Without sand it climbs as if it were twice as steep, and falls the same.
    let load = Load::of(&quick, [40.0], 0.0);
    let sandless = puller.reach(&load, &climb(3_000.0, 0.1), 1_500.0, false);
    let sanded = puller.reach(&load, &climb(3_000.0, 0.1), 1_500.0, true);
    assert!(sandless.pulled < sanded.pulled);
}

#[test]
fn only_what_stands_on_the_slope_is_slowed_by_it() {
    let quick = engine("Quick", 60.0, 20.0);
    let puller = at_work(&quick, 0);
    let load = Load::of(&quick, [20.0, 20.0], 28.0);
    // Level, then a climb from 1,000 on.
    let way = Slopes::of(2_997.0, |along| {
        ([along, 0.0], (along - 999.0).max(0.0) * 0.2, 1.0)
    });
    let at = |head: f64| puller.reach(&load, &way, head, true).pulled;
    near(at(990.0), puller.on_a_grade(40.0, 0.0), 1e-9);
    let (part, all) = (at(1_020.0), at(1_200.0));
    assert!(at(990.0) > part && part > all, "{part} {all}");
    near(all, puller.on_a_grade(40.0, 0.2), 1e-6);
}

#[test]
fn bends_and_bridges_take_their_part_and_a_turn_round_does_not() {
    let quick = engine("Quick", 60.0, 100.0);
    let puller = at_work(&quick, 0);
    let load = Load::of(&quick, [10.0], 28.0);
    // A corner of 30 degrees after 999 units.
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    let corner = Slopes::of(1_998.0, |along| {
        let on = (along - 999.0).max(0.0);
        ([along.min(999.0) + on * cos, on * sin], 0.0, 1.0)
    });
    let straight = puller.reach(&load, &corner, 500.0, true);
    assert_eq!(straight.bent(50.0), 0.0);
    let bent = puller.reach(&load, &corner, 1_020.0, true);
    assert!(bent.bent(5.0) > 0.05 && bent.bent(5.0) < bent.bent(50.0));
    assert!(bent.bent(500.0) <= 0.8 && bent.limit(50.0) < 60.0);
    // There and back: the line turns by half a circle and is straight.
    let back = Slopes::of(1_998.0, |along| {
        ([999.0 - (along - 999.0).abs(), 0.0], 0.0, 1.0)
    });
    near(
        puller.reach(&load, &back, 1_010.0, true).bent(50.0),
        0.0,
        1e-9,
    );
    // Both parts of the train on a wooden bridge: half.
    let bridge = Slopes::of(999.0, |along| ([along, 0.0], 0.0, 0.5));
    near(
        puller.reach(&load, &bridge, 500.0, true).limit(50.0),
        30.0,
        1e-6,
    );
}

#[test]
fn speed_is_gathered_by_the_class_in_the_same_time_whatever_it_is() {
    let day = 1_440.0;
    let quick = engine("Quick", 60.0, 100.0);
    let puller = at_work(&quick, 0);
    // Class 4: 37 days to what it can reach, 60 or 10.
    for limit in [60.0, 10.0] {
        let mut speed = 0.0;
        for _ in 0..36 {
            speed = puller.after(speed, limit, 0.0, day, false);
        }
        near(speed, limit * 36.0 / 37.0, 1e-9);
        assert_eq!(puller.after(speed, limit, 0.0, 5.0 * day, false), limit);
    }
    // Quicker down a slope, and with an event's help.
    let on_level = puller.after(0.0, 60.0, 0.0, day, false);
    near(
        puller.after(0.0, 60.0, -0.01, day, false),
        on_level / 0.7,
        1e-9,
    );
    let mut helped = puller;
    helped.outside.acceleration = 2.0;
    near(
        helped.after(0.0, 60.0, 0.0, day, false),
        on_level * 2.0,
        1e-9,
    );
    // What is over what it can reach goes by a part each minute, quicker in later years.
    let slower = puller.after(50.0, 20.0, 0.0, 100.0, false);
    near(slower, 50.0 - 100.0 / (2_052.0 * 1.1) * 30.0, 1e-9);
    let mut late = puller;
    late.outside.year = 1960;
    assert!(late.after(50.0, 20.0, 0.0, 100.0, false) < slower);
}

#[test]
fn a_train_too_heavy_for_a_slope_creeps_up_and_never_stands() {
    let weak = Engine {
        fiftieth: 0.5,
        ..engine("Weak", 20.0, 5.0)
    };
    let puller = at_work(&weak, 0);
    let load = Load::of(&weak, [60.0; 8], 28.0);
    let way = climb(999.0, 0.3);
    let haul = Haul::new(1840);
    let (mut at, mut speed, mut days) = (0.0, 0.0, 0);
    while at < 999.0 {
        let next = puller.run(&load, &way, &haul, (at, speed), 999.0, 1_440.0);
        assert!(next.0 > at, "it moves on day {days}");
        assert!(next.1 <= 1.0 + 1e-9, "{}", next.1);
        ((at, speed), days) = (next, days + 1);
    }
    // At a mile an hour that is 5.5 units a day.
    assert!((180..260).contains(&days), "{days}");
}

#[test]
fn water_sand_and_oil_are_used_by_the_piece_and_filled_at_a_stop() {
    let quick = engine("Quick", 60.0, 100.0);
    let puller = at_work(&quick, 0);
    let load = Load::of(&quick, [10.0], 28.0);
    let way = Slopes::from_pieces(10.0, vec![piece(0.1); 1_000]);
    let mut haul = Haul::new(1840);
    let draw = || panic!("a new locomotive does not break down");
    haul.pass(&puller, &load, &way, (0.0, 1_000.0), (1, 1, false), draw);
    near(haul.water, 1.0 - 100.0 * 0.0022, 1e-9);
    near(haul.oil, 1.0 - 100.0 * 0.000_82, 1e-9);
    near(haul.sand, 1.0 - 100.0 * 0.1 * 0.011 * 1.12, 1e-9);
    assert_eq!(haul.wants_service(1.0), 0.0);
    let draw = || panic!("a new locomotive does not break down");
    haul.pass(
        &puller,
        &load,
        &way,
        (1_000.0, 6_000.0),
        (1, 1, false),
        draw,
    );
    assert_eq!(haul.water, 0.0);
    // Dry, it reaches half.
    let level = level(6_000.0);
    let run = |haul: &Haul| {
        puller
            .run(&load, &level, haul, (0.0, 60.0), 6_000.0, 1_440.0)
            .1
    };
    assert!(run(&haul) < 50.0 && run(&Haul::new(1840)) > 59.9);
    // Ten days fill it.
    near(haul.wants_service(1.0), 14_400.0, 1e-9);
    haul.serve(7_200.0, 1.0);
    near(haul.water, 0.5, 1e-9);
    haul.serve(7_200.0, 0.5);
    assert_eq!((haul.water, haul.oil), (1.0, 1.0));
    // A diesel takes no water.
    let diesel = Engine {
        power: Power::Diesel,
        ..quick.clone()
    };
    let mut haul = Haul::new(1840);
    let draw = || panic!("new");
    haul.pass(
        &at_work(&diesel, 0),
        &load,
        &way,
        (0.0, 9_000.0),
        (1, 1, false),
        draw,
    );
    assert_eq!(haul.water, 1.0);
}

fn piece(slope: f64) -> Under {
    Under {
        slope,
        bend: 0.0,
        deck: 1.0,
    }
}

#[test]
fn a_train_breaks_down_by_age_weight_oil_and_make() {
    let quick = engine("Quick", 60.0, 100.0);
    let haul = Haul::new(1840);
    let risk = |age| haul.risk(&at_work(&quick, age), 50.0);
    // 0.00035 × 40/30 × 200/200, with 0.8 and 0.85 of it.
    near(risk(10), 0.000_35 * 40.0 / 30.0 * 0.68, 1e-12);
    near(risk(0), 0.000_35 * 0.3 * 0.68, 1e-12);
    near(risk(1), 0.000_35 * 31.0 / 30.0 * 0.6 * 0.68, 1e-12);
    let bad = Engine {
        reliability: 1,
        ..quick.clone()
    };
    near(haul.risk(&at_work(&bad, 10), 50.0), risk(10) * 3.0, 1e-12);
    let mut helped = at_work(&bad, 10);
    helped.outside.reliability = 4;
    near(haul.risk(&helped, 50.0), risk(10), 1e-12);

    // It is looked at every 40 pieces, stands for 29 days and goes on.
    let load = Load::of(&quick, [50.0], 28.0);
    let way = Slopes::from_pieces(10.0, vec![piece(0.0); 1_000]);
    let mut haul = Haul::new(1830);
    let old = at_work(&quick, 10);
    let mut asked = 0;
    let mut draws = [0.9, 0.0, 0.9].into_iter();
    haul.pass(&old, &load, &way, (0.0, 1_000.0), (1, 1, false), || {
        asked += 1;
        draws.next().expect("no more than two looks")
    });
    assert_eq!(asked, 3, "two looks, and whether it crashed");
    let trouble = haul.trouble.expect("it broke down");
    assert!(!trouble.crash);
    let mut days = 0;
    while !haul.suffer(1_440.0) {
        days += 1;
    }
    assert_eq!((days, haul.trouble), (28, None));
    // One draw lower and it is a crash, which only an old one has.
    haul.pass(&old, &load, &way, (1_000.0, 1_800.0), (1, 1, false), || 0.0);
    assert!(haul.trouble.expect("again").crash);
}

/// A train slows for its stop from three pieces before it, or five in games of before, in
/// proportion to the way that is left (#567).
#[test]
fn a_train_brakes_over_three_pieces_and_did_over_five() {
    let quick = engine("Quick", 60.0, 100.0);
    let puller = at_work(&quick, 0);
    let load = Load::of(&quick, [], 28.0);
    let way = Slopes::from_pieces(PIECE, vec![piece(0.0); 100]);
    let stop = 100.0 * PIECE;
    // The speed after a moment, so far from the stop, of one that ran 60 mph as it came near.
    let then = |over: f64, left: f64| {
        let mut haul = Haul::braking_over(over, 1840);
        haul.nears(left, 60.0);
        puller
            .run(&load, &way, &haul, (stop - left, 60.0), stop, 0.01)
            .1
    };
    for (over, pieces) in [(BRAKES_OVER, 3.0), (BRAKED_OVER, 5.0)] {
        near(over, pieces * PIECE, 1e-9);
        near(then(over, over), 60.0, 1e-9);
        assert!(then(over, over - 0.1) < 60.0, "{pieces} pieces");
        near(then(over, over / 2.0), 30.0, 0.01);
        near(then(over, over / 100.0), 1.0, 1e-9);
    }
    near(then(BRAKES_OVER, 4.0 * PIECE), 60.0, 1e-9);
    near(then(BRAKED_OVER, 4.0 * PIECE), 48.0, 0.01);
    let minutes = |over| would_run(&puller, over, &[], &way, stop, 28.0).0;
    assert!(minutes(BRAKES_OVER) < minutes(BRAKED_OVER));
}

/// The version of a game says how its trains brake, of new ones and of renewed ones.
#[test]
fn a_games_version_says_how_its_trains_brake() {
    let day_of_arrival = |version: u32| {
        let mut session = game_of(version, |_| 10.0);
        let id = send(&mut session, "Strong", 1);
        while status(&session, id).trip.expect("a trip").dwelling() {
            session.step();
        }
        let left = session.tick();
        while !status(&session, id).trip.expect("a trip").dwelling() {
            session.step();
        }
        session.tick() - left
    };
    assert_eq!(
        day_of_arrival(2),
        day_of_arrival(3),
        "both over five pieces"
    );
    assert!(day_of_arrival(4) < day_of_arrival(3));
}

#[test]
fn fuel_is_paid_by_weight_and_way_and_upkeep_by_age() {
    let quick = engine("Quick", 60.0, 100.0);
    let mut haul = Haul::new(1840);
    haul.weight = 100.0;
    let load = Load::of(&quick, [60.0], 28.0);
    let way = Slopes::from_pieces(10.0, vec![piece(0.0); 1_000]);
    haul.pass(
        &at_work(&quick, 0),
        &load,
        &way,
        (0.0, 300.0),
        (1, 1, false),
        || 1.0,
    );
    near(
        haul.bill(&at_work(&quick, 0)),
        30.0 * 100.0 * 6.0 * 0.031,
        1e-9,
    );
    assert_eq!(haul.bill(&at_work(&quick, 0)), 0.0);
    haul.pass(
        &at_work(&quick, 0),
        &load,
        &way,
        (300.0, 400.0),
        (1, 1, false),
        || 1.0,
    );
    let old = haul.bill(&at_work(&quick, 20));
    near(old, 10.0 * 100.0 * 6.0 * 0.031 * 1.44, 1e-9);
    assert_eq!(
        (older(0, 1.0), older(25, 1.0), older(25, 0.0)),
        (1.0, 4.0, 12.0)
    );
    near(mean_age(2), (1.0 + 1.04 * 1.04) / 2.0, 1e-12);
    near(
        at_the_station(Some(2.0), 3, 1.0),
        11.0 * 1_152.0 + 8_064.0 + 6_912.0,
        1e-9,
    );
    // One that comes in empty is seen to. One that was put here has nothing to unload.
    near(at_the_station(Some(0.0), 1, 1.0), 11_520.0, 1e-9);
    near(at_the_station(None, 1, 1.0), 8_064.0, 1e-9);
    assert_eq!(at_the_station(None, 0, 1.0), 0.0);
    assert_eq!((quicker(1830), quicker(2100)), (1.0, 0.33));
    near(quicker(1925), 0.665, 1e-9);
}

#[test]
fn cars_weigh_by_what_they_hold_and_when_they_are_loaded() {
    let stock = stock();
    assert_eq!(
        (stock.car("Ore", 1840), stock.car("Ore", 1850)),
        (10.0, 20.0)
    );
    assert_eq!(stock.usual_cars(1840), [8.0, 5.0]);
    let both = Extras {
        caboose: true,
        dining: true,
    };
    let weigh = |extras, year| stock.extra(extras, year).collect::<Vec<f64>>();
    assert_eq!(weigh(both, 1840), [7.0, 6.0]);
    assert_eq!(
        weigh(
            Extras {
                dining: false,
                ..both
            },
            1851
        ),
        [13.0]
    );
    assert!(weigh(Extras::default(), 1840).is_empty());
}

#[test]
fn a_caboose_halves_the_danger() {
    let quick = engine("Quick", 60.0, 100.0);
    let old = at_work(&quick, 10);
    let way = Slopes::from_pieces(10.0, vec![piece(0.0); 1_000]);
    let breaks = |caboose, draw: f64| {
        let load = Load {
            caboose,
            ..Load::of(&quick, [50.0], 28.0)
        };
        let mut haul = Haul::new(1830);
        haul.pass(&old, &load, &way, (0.0, 400.0), (1, 1, false), || draw);
        haul.trouble.is_some()
    };
    let risk = Haul::new(1830).risk(&old, 50.0) * 40.0;
    assert!(breaks(false, risk * 0.9) && !breaks(true, risk * 0.9));
    assert!(breaks(true, risk * 0.45) && !breaks(false, risk * 1.1));
}

/// Both cars are put on as the train leaves a stop, take the place of two loaded ones, weigh
/// what they weigh, and go at the next.
#[test]
fn a_train_takes_a_caboose_and_a_dining_car_along() {
    let boot = game(|_| 10.0);
    let run = |told: &[(Option<usize>, Extras)]| {
        let mut session = boot.clone();
        let id = send(&mut session, "Strong", 8);
        // What it loaded before it was told stays aboard: it is told on its first way.
        let gone = |session: &Session| {
            let one = status(session, id);
            one.trip.is_some_and(|trip| !trip.dwelling())
        };
        while !gone(&session) {
            session.step_ticks(1);
        }
        for (station, extras) in told {
            let (station, extras) = (*station, *extras);
            let add = SessionOrder::AddCars {
                train: id,
                station,
                extras,
            };
            order(&mut session, add);
        }
        // What it weighs and holds as it leaves the mine and as it leaves the town.
        let (mut left, mut stood) = ([(0.0_f64, 0_usize); 2], None);
        for _ in 0..TPM * 24 {
            session.step_ticks(1);
            let one = status(&session, id);
            let trip = one.trip.or(one.drawn).expect("on its way");
            let at = trip.dwelling().then(|| trip.stops.last().unwrap().slot);
            if let (Some(from), None) = (stood, at) {
                let weight = one.haul.expect("it is pulled").weight;
                let most = &mut left[usize::from(from == TOWN)];
                *most = (most.0.max(weight), most.1.max(one.loaded));
            }
            stood = at;
        }
        // The track was laid by orders as well: from before them all.
        let mut fresh = session.clone();
        fresh.reset();
        let again = Session::replay(fresh, session.orders(), session.tick());
        let again = again.expect("it replays");
        assert_eq!(again.state_digest(), session.state_digest());
        left
    };
    let both = Extras {
        caboose: true,
        dining: true,
    };
    let plain = run(&[]);
    assert_eq!(plain[0].1, 8, "eight cars of ore: {plain:?}");
    let told = run(&[(None, both)]);
    assert_eq!(told[0].1, 6);
    // Two hoppers of 10 less, and 7 and 6 more.
    assert_eq!(told[0].0, plain[0].0 - 20.0 + 13.0);
    // Empty back, with both.
    assert_eq!(told[1].0, plain[1].0 + 13.0);
    // From one station alone.
    let caboose = Extras {
        dining: false,
        ..both
    };
    let one = run(&[(Some(TOWN), caboose)]);
    assert_eq!((one[0], one[1].0), (plain[0], plain[1].0 + 7.0));
    assert_eq!(run(&[(None, both), (None, Extras::default())]), plain);
}

// ---- in a session ------------------------------------------------------------

/// A game over ground whose height is told by column.
fn game(height: impl Fn(usize) -> f32) -> Session {
    game_of(TRAINS_VERSION, height)
}

fn game_of(version: u32, height: impl Fn(usize) -> f32) -> Session {
    let price = |name: &str, price, upkeep| LocomotivePrice {
        name: name.to_string(),
        price,
        upkeep,
    };
    let prices = Prices {
        station: 50_000.0,
        track_per_unit: 10.0,
        fare_per_car_unit: 20.0,
        upkeep_per_year: 0.05,
        locomotives: vec![
            price("Quick", 30_000.0, 6_000.0),
            price("Strong", 10_000.0, 2_000.0),
        ],
    };
    let mut session = over(height)
        .with_prices(prices)
        .and_then(|session| session.with_freight(opening(48.0)))
        .and_then(|session| session.with_trains_of(version))
        .and_then(|session| session.with_pull(stock()))
        .expect("a game with pull");
    railway(&mut session);
    session
}

/// A hill between the mine and the town: columns 13 to 24 lie on the line.
fn hill(steep: f32) -> impl Fn(usize) -> f32 {
    move |col| {
        let up = (col as f32 - 14.0).clamp(0.0, 4.0);
        let down = (col as f32 - 19.0).clamp(0.0, 4.0);
        10.0 + (up - down) * 92.0 * steep
    }
}

fn send(session: &mut Session, locomotive: &str, cars: usize) -> usize {
    let buy = SessionOrder::BuyTrain {
        locomotive: locomotive.to_string(),
        cars: vec!["Boxcar".to_string(); cars],
    };
    order(session, buy);
    let train = session.player_train_id();
    let assign = SessionOrder::AssignSchedule {
        train,
        stops: vec![MINE, TOWN],
        dwell_ticks: 5,
    };
    order(session, assign);
    train
}

fn status(session: &Session, id: usize) -> TrainStatus<'_> {
    let trains = session.trains();
    *trains.iter().find(|train| train.id == id).expect("a train")
}

#[test]
fn fare_fuel_and_upkeep_are_attributed_to_each_train() {
    // It runs in that week by the seventh rules, and stands in it by the eighth.
    for version in [2, 7, TRAINS_VERSION] {
        attributes(version);
    }
}

fn attributes(version: u32) {
    let boot = game_of(version, |_| 10.0);
    let mut session = boot.clone();
    let running = send(&mut session, "Strong", 4);
    order(
        &mut session,
        SessionOrder::BuyTrain {
            locomotive: "Quick".to_string(),
            cars: vec!["Boxcar".to_string()],
        },
    );
    let idle = session.player_train_id();
    let company_before = session.player().clone();
    let monthly = session.yearly_upkeep() / 12.0;
    session.step_ticks(3 * TPM);
    let account =
        |session: &Session, train| status(session, train).operating.expect("train account");
    let [earning, idle_account] = [running, idle].map(|id| account(&session, id));
    assert!(earning.revenue > 0.0);
    assert!(earning.fuel > 0.0);
    assert_eq!(idle_account.revenue, 0.0);
    assert_eq!(idle_account.fuel, 0.0);
    near(earning.upkeep, 2_000.0 / 4.0, 1e-8);
    near(idle_account.upkeep, 6_000.0 / 4.0, 1e-8);
    near(
        earning.revenue,
        session.player().revenue - company_before.revenue,
        1e-8,
    );
    near(
        earning.fuel,
        session.player().costs - company_before.costs - monthly * 3.0,
        1e-8,
    );
    near(idle_account.profit(), -1_500.0, 1e-8);
    // What it was paid came to its stops and left them, whichever way it went.
    let stops = {
        let train = status(&session, running);
        let (_, plan) = train.route.expect("a way");
        [0, 1].map(|nth| plan.stops[nth].station.slot)
    };
    let went = stops.map(|stop| session.traffic(stop).expect("freight"));
    near(went[0].out[1] + went[1].out[1], earning.revenue, 1e-6);
    near(went[0].into[1] + went[1].into[1], earning.revenue, 1e-6);
    assert!(went[1].into[0] > 0.0);

    let since_boot = &session.orders()[boot.orders().len()..];
    let replayed = Session::replay(boot, since_boot, session.tick()).expect("replayed");
    assert_eq!(replayed.state_digest(), session.state_digest());
    for id in [running, idle] {
        assert_eq!(account(&replayed, id), account(&session, id));
    }

    // By the week, the bill for a year's last is in the next year's account, at the
    // train's next age.
    session.step_ticks(9 * TPM - 8);
    let head = |session: &Session| {
        let trip = status(session, running).trip.expect("a trip");
        trip.movement.distance
    };
    // Whether the other train ran at all in that week: it is billed for what it ran.
    let mut ran = false;
    for _ in 0..7 {
        let before = head(&session);
        session.step();
        ran |= head(&session) != before;
    }
    let old = account(&session, idle);
    let before = head(&session);
    session.step();
    ran |= head(&session) != before;
    let new = account(&session, idle);
    let weeks = if version < 3 { 0.0 } else { 1.0 };
    near(new.upkeep, weeks * 6_000.0 / 48.0 * 1.04 * 1.04, 1e-8);
    assert_eq!((new.revenue, new.fuel), (0.0, 0.0));
    let months = if version < 3 { 11.0 } else { 11.75 };
    near(old.upkeep, 6_000.0 * months / 12.0, 1e-8);
    assert_eq!(account(&session, running).fuel > 0.0, version >= 3 && ran);
    let (last_year, all) = status(&session, idle).profits.expect("its years");
    let last_year = last_year.expect("a year that is over");
    // The last step of the year may have brought its bill too.
    let bill = 6_000.0 / 12.0 * 1.1;
    assert!(
        (old.profit() - bill..=old.profit()).contains(&last_year),
        "{last_year}"
    );
    near(all, last_year + new.profit(), 1e-8);

    // What came longer than twelve months ago is not told any more.
    let stopped = Priority::Stopped;
    for train in [running, idle] {
        order(
            &mut session,
            SessionOrder::SetPriority {
                train,
                priority: stopped,
            },
        );
    }
    session.step_ticks(13 * TPM);
    let went = stops.map(|stop| session.traffic(stop).expect("freight"));
    assert_eq!(went, [Default::default(); 2]);
}

/// $125 on the 8th, 15th and 22nd and as the month turns, where it was $500 then.
#[test]
fn a_train_is_kept_by_the_week() {
    let paid = |version: u32| {
        let mut session = game_of(version, |_| 10.0);
        let railway = session.yearly_upkeep() / 12.0;
        let quick = SessionOrder::BuyTrain {
            locomotive: "Quick".to_string(),
            cars: vec!["Boxcar".to_string()],
        };
        order(&mut session, quick);
        let mut last = session.player().costs;
        let steps = (1..=TPM).filter_map(|tick| {
            session.step();
            let more = session.player().costs - last;
            last += more;
            let kept = if tick == TPM { more - railway } else { more };
            (kept.abs() > 1e-6).then_some((tick, kept.round()))
        });
        steps.collect::<Vec<_>>()
    };
    let weeks = [7, 14, 21, 28].map(|tick| (tick, 125.0));
    assert_eq!(paid(TRAINS_VERSION), weeks);
    assert_eq!(paid(2), [(TPM, 500.0)]);
}

/// A train that was bought and sent stands for its cars alone; one that comes in, for what
/// it brought too.
#[test]
fn the_first_loading_has_nothing_to_unload() {
    let left = |version: u32| {
        let mut session = game_of(version, |_| 10.0);
        let id = send(&mut session, "Strong", 1);
        let cars = session.aboard_train(id).len();
        while status(&session, id).trip.expect("a trip").dwelling() {
            session.step();
        }
        (cars, session.tick())
    };
    // A tick is a day here. One car takes 8,064 minutes, 5.6 days, and 3,456 more were for nothing.
    assert_eq!(left(TRAINS_VERSION), (1, 6));
    assert_eq!(left(2), (1, 8));
}

#[test]
fn a_climb_takes_longer_and_the_strong_one_loses_less_by_it() {
    let session = game(|col| 10.0 + (col as f32 - 13.0).clamp(0.0, 10.0) * 92.0 * 0.15);
    let minutes = |line: [[f64; 2]; 2], name: &str| {
        let line = session.slopes_over(&line).expect("slopes");
        session
            .would_run(name, 0, &[10.0; 8], &line)
            .expect("a run")
            .0
    };
    let flat = game(|_| 10.0);
    let mut lost = Vec::new();
    for name in ["Quick", "Strong"] {
        let level = flat.slopes_over(&[MINE_AT, TOWN_AT]).expect("slopes");
        let level = flat
            .would_run(name, 0, &[10.0; 8], &level)
            .expect("a run")
            .0;
        let up = minutes([MINE_AT, TOWN_AT], name);
        let down = minutes([TOWN_AT, MINE_AT], name);
        assert!(down < level && level <= up, "{name}: {down} {level} {up}");
        lost.push(up / level);
    }
    assert!(lost[0] > lost[1], "{lost:?}");
    // What the window is told before the purchase.
    let reach = |name: &str, cars: f64, grade| session.would_reach(name, cars * 10.0, grade);
    assert!(reach("Quick", 2.0, 0.0) > reach("Strong", 2.0, 0.0));
    assert!(reach("Quick", 8.0, 0.2) < reach("Strong", 8.0, 0.2));
    assert_eq!(reach("Nobody", 2.0, 0.0), None);
}

#[test]
fn a_train_says_why_it_is_slow() {
    let mut session = game(hill(0.3));
    let id = send(&mut session, "Quick", 6);
    let (mut slowest, mut least) = (f64::INFINITY, 1.0_f64);
    for _ in 0..TPM * 6 {
        session.step();
        let Some(pace) = session.pace(id) else {
            continue;
        };
        assert!(pace.level <= pace.top && pace.speed <= pace.top + 1e-9);
        slowest = slowest.min(pace.reach / pace.level);
        least = least.min(pace.oil).min(pace.sand);
    }
    assert!(slowest < 0.8, "it was slowed by the hill: {slowest}");
    assert!(least < 1.0, "it uses up what it takes along");
    // Fuel is billed, and nothing is taken for the trip as such.
    let last = status(&session, id).last.expect("a trip");
    assert_eq!((last.tick_cost, last.distance_cost), (0.0, 0.0));
    let kept = session.yearly_upkeep();
    session.step_ticks(TPM * 12 * 10);
    // Ten years more: 1.4 squared, against 1.
    let track = kept - 6_000.0;
    near((session.yearly_upkeep() - track) / 6_000.0, 1.96, 0.1);
}

#[test]
fn a_game_on_a_slope_is_the_same_whenever_it_was_saved_and_whatever_was_built() {
    let mut whole = game(hill(0.25));
    send(&mut whole, "Quick", 5);
    send(&mut whole, "Strong", 8);
    // Somewhere on the hill, not at a stop.
    whole.step_ticks(TPM * 5 + 3);
    let branch: BuildTrackPath = branch(&whole);
    order(&mut whole, SessionOrder::BuildTrackPath(branch));
    whole.step_ticks(TPM * 3);
    while whole.check_undo().is_err() {
        whole.step();
    }
    order(&mut whole, SessionOrder::RemoveLastBuild);
    whole.step_ticks(TPM * 12 * 8);
    let mut again = whole.clone();
    again.reset();
    assert_eq!(again.tick(), 0);
    let mut parts = again.clone();
    for one in whole.orders().to_vec() {
        parts.step_ticks(one.at_tick - parts.tick());
        order(&mut parts, one.order.clone());
        // A copy in the middle goes on alike.
        parts = parts.clone();
    }
    while parts.tick() < whole.tick() {
        parts.step();
    }
    assert_eq!(parts.state_line(), whole.state_line());
    assert!(whole.state_line().contains("\nhaul "));
}

#[test]
fn a_train_that_breaks_down_holds_the_line_and_then_goes_on_or_is_gone() {
    let mut session = game(|_| 10.0);
    let first = send(&mut session, "Quick", 4);
    let second = send(&mut session, "Quick", 4);
    let (mut broke, mut gone, mut passed) = (0, false, false);
    let mut before = session.mishaps().len();
    for _ in 0..TPM * 12 * 40 {
        session.step();
        let trains = session.trains();
        let broken = trains
            .iter()
            .find(|one| one.haul.is_some_and(|haul| haul.trouble.is_some()));
        if let Some(broken) = broken {
            let trouble = broken.haul.and_then(|haul| haul.trouble).expect("broken");
            if trouble.runs_out == 0.0 && broken.moved == 0.0 {
                passed |= trains.iter().any(|one| one.id != broken.id && one.waiting);
            }
        }
        if session.mishaps().len() > before {
            (before, broke) = (session.mishaps().len(), broke + 1);
        }
        gone |= session.trains().len() < 2;
    }
    assert!(broke > 5, "over forty years they break down: {broke}");
    assert!(passed, "one waited behind another that stood");
    let crashed = session.mishaps().iter().any(|one| one.crash);
    assert_eq!(gone, crashed, "a train is lost by a crash alone");
    assert!([first, second].contains(&session.mishaps()[0].train));
}

#[test]
fn a_game_without_pull_knows_nothing_of_it() {
    let plain = plain()
        .with_freight(opening(48.0))
        .and_then(Session::with_trains)
        .expect("a game");
    assert!(!plain.has_pull() && plain.pace(1).is_none() && plain.mishaps().is_empty());
    assert!(plain.would_reach("Quick", 10.0, 0.0).is_none());
    let mut late = plain.clone();
    late.step();
    assert!(late.with_pull(stock()).is_none(), "it is a boot input");
    let with = plain
        .clone()
        .with_pull(stock())
        .expect("before the first tick");
    assert_ne!(with.state_digest(), plain.state_digest());
}

/// Another locomotive is new and has all it takes along, wherever the train is: what it
/// carries stays, and weighs with the new one. One that has broken down keeps its own until
/// it runs again.
#[test]
fn another_locomotive_is_new_and_full_and_pulls_what_the_old_one_did() {
    let mut session = game(|_| 10.0);
    let id = send(&mut session, "Strong", 4);
    let replace = |name: &str| SessionOrder::ReplaceLocomotive {
        train: id,
        locomotive: name.to_string(),
    };
    let on_its_way = |session: &Session| {
        let train = status(session, id);
        let haul = train.haul.expect("it pulls");
        train.loaded > 0 && train.moved > 0.0 && haul.water < 1.0 && haul.trouble.is_none()
    };
    while !on_its_way(&session) {
        session.step();
        assert!(session.month() < 60, "it runs with a load");
    }
    let before = status(&session, id);
    let (loaded, stops) = (
        before.loaded,
        session.stops_of(id).expect("stops").0.to_vec(),
    );
    let weight = before.haul.expect("it pulls").weight;
    order(&mut session, replace("Quick"));
    let after = status(&session, id);
    let haul = after.haul.expect("it pulls");
    assert_eq!([haul.water, haul.sand, haul.oil], [1.0; 3]);
    assert_eq!(after.loaded, loaded);
    assert_eq!(session.stops_of(id).expect("stops").0, stops);
    let heavier = |name: &str| {
        let stock = stock();
        stock.engine(name).expect("an engine").weight
    };
    near(
        haul.weight - weight,
        heavier("Quick") - heavier("Strong"),
        1e-9,
    );
    let pace = session.pace(id).expect("it runs");
    near(pace.weight, haul.weight, 1e-9);

    while status(&session, id)
        .haul
        .expect("it pulls")
        .trouble
        .is_none()
    {
        session.step();
        assert!(session.month() < 1_200, "one day it breaks down");
    }
    let broken = Refusal::Replace(ReplaceRefusal::BrokenDown { train: id });
    assert_eq!(session.apply(replace("Strong")), Err(broken));
}

/// What ran over the track is counted and fades by the month; what stands is whose it is; and
/// looking changes nothing, nor does the count reach the digest.
#[test]
fn the_overviews_tell_traffic_and_holdings_and_change_nothing() {
    let mut session = game(|_| 10.0);
    let busy = |session: &Session| -> Vec<f64> {
        let track = session.overlook(Overlook::Traffic).track;
        track.into_iter().map(|(_, share)| share).collect()
    };
    let before = busy(&session);
    assert!(!before.is_empty() && before.iter().all(|share| *share == 1.0));
    let id = send(&mut session, "Strong", 4);
    session.step_ticks(12 * TPM);
    let digest = session.state_digest();
    let after = busy(&session);
    let least = after.iter().copied().fold(1.0, f64::min);
    assert_eq!(least, 0.0, "the busiest is all red");
    assert_eq!(session.state_digest(), digest);

    // Without trains it fades, and once little is left the scale stands still.
    order(&mut session, SessionOrder::RetireTrain { train: id });
    session.step_ticks(240 * TPM);
    let least = busy(&session).into_iter().fold(1.0, f64::min);
    assert!(least > 0.9, "{least}");

    let id = send(&mut session, "Strong", 4);
    let own = session.overlook(Overlook::Holdings(None));
    assert_eq!(own.places.len(), session.built_stations().len());
    assert_eq!(own.trains, [((None, id), 1.0)]);
    assert!(own.track.iter().all(|(_, share)| *share == 1.0));
    let theirs = session.overlook(Overlook::Holdings(Some(2)));
    assert!(theirs.track.iter().all(|(_, share)| *share == 0.0));
    let grade = session.overlook(Overlook::Grade).track;
    assert!(!grade.is_empty() && grade.iter().all(|(_, share)| *share == 1.0));
    let profit = session.overlook(Overlook::Profit);
    assert_eq!(profit.trains.len(), 1);
}

/// In a sandbox trains do not break down but where it was asked for, and what is chosen can be
/// changed in the running game, which replays (#764).
#[test]
fn trains_break_down_in_a_sandbox_where_it_is_asked_for() {
    let sandbox = |breakdowns| Sandbox {
        breakdowns,
        ..Sandbox::default()
    };
    let priced = game(|_| 10.0);
    assert!(priced.sandbox().is_none());
    let refused = priced
        .clone()
        .apply(SessionOrder::SetSandbox(sandbox(true)));
    assert_eq!(refused, Err(Refusal::Sandbox(SandboxRefusal::NoSandbox)));
    assert!(priced.with_sandbox(sandbox(true)).is_none(), "it has costs");
    let years = |session: &mut Session, years: u64| {
        session.step_ticks(TPM * 12 * years);
        session.mishaps().len()
    };
    let begin = |breakdowns| {
        let free = over(|_| 10.0)
            .with_freight(opening(48.0))
            .and_then(Session::with_trains)
            .and_then(|session| session.with_pull(stock()))
            .and_then(|session| session.with_sandbox(sandbox(breakdowns)));
        let boot = free.expect("a sandbox");
        let mut session = boot.clone();
        railway(&mut session);
        send(&mut session, "Quick", 4);
        (boot, session)
    };
    let (_, mut breaks) = begin(true);
    assert!(years(&mut breaks, 30) > 0);
    let (boot, mut session) = begin(false);
    assert_eq!(years(&mut session, 30), 0);
    let before = session.state_digest();
    order(&mut session, SessionOrder::SetSandbox(sandbox(true)));
    assert_eq!(session.sandbox(), Some(sandbox(true)));
    assert_ne!(session.state_digest(), before);
    assert!(years(&mut session, 30) > 0);
    // Whether what it began with is asked for before the change or only after it.
    let again = Session::replay(boot, session.orders(), session.tick()).expect("a replay");
    assert_eq!(again.state_line(), session.state_line());
}
