//! Double track, stone and steel bridges, tunnels and overpasses the player lays (#427):
//! what each costs and when it comes, where it is taken, what follows for books, miles,
//! speeds and trains, and that all of it is undone, taken down and replayed.

mod old_line;
mod ore;

use engine::bridge::{raised, BridgeKind, PIECE};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::laying::{BridgeChoice, Laying, Tunnels, STEEL_YEAR};
use engine::market::Market;
use engine::prices::Prices;
use engine::session::{
    DoubleRefusal, Refusal, Session, SessionOrder, SessionRules, TakeDown, UndoRefusal, WireRefusal,
};
use engine::standing::Train;
use engine::track::{
    BuildTrackPath, Join, OpenWater, Refusal as Track, Rivers, StationRefusal, Stretch, WorldPoint,
};
use engine::world::World;
use old_line::*;
use ore::order;
use rt3_kit::terrain::HeightGrid;
use rt3_kit::trees::Trees;

const ROWS: usize = 60;
const COLS: usize = 80;
const CELL: f64 = 92.0;
/// The plain lies so high, and the level row the tests lay their track on.
const PLAIN: f32 = 20.0;
const Z: f64 = 1_000.0;

/// A map of a year, `height` by column and by row, with the original's prices.
fn map(year: u32, height: impl Fn(usize, usize) -> f32) -> Session {
    let heights: Vec<f32> = (0..ROWS * COLS)
        .map(|index| height(index % COLS, index / COLS))
        .collect();
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: ROWS,
            cols: COLS,
            zero_cells: heights.iter().filter(|height| **height == 0.0).count(),
            heights,
            nan_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 240,
        seed: 1,
        company: CompanyRules {
            initial_cash: 20_000_000.0,
            ..CompanyRules::default()
        },
        policy: CompetitorPolicy::default(),
    };
    let trees = Trees {
        counts: vec![0; ROWS * COLS],
        cols: COLS,
    };
    let market = Market {
        models: Vec::new(),
        any_time: true,
        trees,
    };
    Session::from_map(world, year, rules)
        .and_then(|session| session.with_prices(Prices::new(50_000.0, Vec::new())))
        .and_then(|session| session.with_bridges(OpenWater::new(vec![false; ROWS * COLS], COLS)?))
        .and_then(|session| session.with_market(market))
        .expect("a game")
}

/// A plain with a river of four cells from x = 30 cells on.
fn river(year: u32) -> Session {
    map(
        year,
        |col, _| if (31..34).contains(&col) { 0.0 } else { PLAIN },
    )
}

/// A plain with a ridge across it, `high` over the plain, with steep faces.
fn ridge(high: f32) -> Session {
    map(1870, move |col, _| match col {
        30..=40 => PLAIN + high,
        _ => PLAIN,
    })
}

fn path(points: Vec<WorldPoint>) -> BuildTrackPath {
    BuildTrackPath {
        points,
        joins: [None, None],
    }
}

fn straight() -> BuildTrackPath {
    path(vec![[1_000.0, Z], [5_000.0, Z]])
}

fn lay(session: &mut Session, path: BuildTrackPath, laying: Laying) -> f64 {
    let said = session.track_cost_for(&path.points, laying);
    let before = session.player().cash;
    session
        .apply(session.order_for(path, laying))
        .unwrap_or_else(|refusal| panic!("{refusal:?}"));
    let paid = before - session.player().cash;
    assert_eq!(paid, said, "what is said is paid");
    paid
}

fn double() -> Laying {
    Laying {
        double: true,
        ..Laying::default()
    }
}

fn on(bridge: BridgeChoice) -> Laying {
    Laying {
        bridge,
        ..Laying::default()
    }
}

fn with(tunnels: Tunnels) -> Laying {
    Laying {
        tunnels,
        ..Laying::default()
    }
}

fn over() -> Laying {
    Laying {
        overpasses: true,
        ..Laying::default()
    }
}

fn kinds(session: &Session, path: usize) -> Vec<BridgeKind> {
    let world = session.track_world();
    let raised = session.network().raised(path, &world);
    raised.iter().filter_map(|one| one.bridge).collect()
}

/// The orders over a new game come to the same, and so do they after a reset.
fn replays(session: &Session, boot: Session) {
    let again = Session::replay(boot, session.orders(), session.tick()).expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
    assert_eq!(again.network(), session.network());
    assert_eq!(again.assets(), session.assets());
    let mut reset = session.clone();
    reset.reset();
    let again = Session::replay(reset, session.orders(), session.tick()).expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

fn stretch(path: usize, from: usize, to: usize) -> Vec<Stretch> {
    vec![Stretch { path, from, to }]
}

#[test]
fn double_track_costs_the_tables_part_more_and_counts_twice() {
    let boot = map(1850, |_, _| PLAIN);
    let mut session = boot.clone();
    let single = session.track_cost(&straight().points);
    // 121 pieces of $1,162, at nine tenths on Easy: $1,045; double 1.666 times, $1,741.
    assert_eq!(single, 121.0 * 1_045.0);
    let paid = lay(&mut session, straight(), double());
    assert_eq!(paid, 121.0 * 1_741.0);
    assert_eq!(session.assets().track, paid);
    // Two to a mile, a double one twice.
    assert_eq!(session.track_pieces(None), 2 * 121);
    let count = session.track_count(None);
    assert_eq!(
        (count.pieces, count.double, count.transition),
        (121, 121, 0)
    );
    // The order says no more than it does, and a plain path is the plain order.
    let last = &session.orders()[0].order;
    assert!(matches!(last, SessionOrder::LayTrack { laying, .. } if *laying == double()));
    let all = Laying {
        double: false,
        bridge: BridgeChoice::Stone,
        tunnels: Tunnels::Common,
        valleys: Tunnels::Common,
        overpasses: true,
        electric: false,
        rivers: false,
    };
    let plain = session.order_for(straight(), all);
    assert_eq!(plain, SessionOrder::BuildTrackPath(straight()));
    replays(&session, boot.clone());
    // Single track goes on from it: the last piece is one between the two.
    let onward = BuildTrackPath {
        points: vec![[5_000.0, Z], [5_333.0, Z]],
        joins: [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
    };
    order(&mut session, SessionOrder::BuildTrackPath(onward));
    let count = session.track_count(None);
    assert_eq!(
        (count.pieces, count.double, count.transition),
        (131, 120, 1)
    );
    for _ in 0..2 {
        order(&mut session, SessionOrder::RemoveLastBuild);
    }
    assert_eq!(session.assets(), boot.assets());
    assert_eq!(session.network(), boot.network());
}

#[test]
fn stone_is_built_at_any_time_and_steel_from_1865() {
    let early = river(STEEL_YEAR - 1);
    let order = |bridge| SessionOrder::LayTrack {
        path: straight(),
        laying: on(bridge),
    };
    let since = STEEL_YEAR;
    assert_eq!(
        early.clone().apply(order(BridgeChoice::Steel)),
        Err(Refusal::Track(Track::BridgeNotYet { since }))
    );
    assert_eq!(early.clone().apply(order(BridgeChoice::Stone)), Ok(()));
    // Where nothing is bridged the kind says nothing.
    let mut dry = map(STEEL_YEAR - 1, |_, _| PLAIN);
    lay(&mut dry, straight(), on(BridgeChoice::Steel));

    let boot = river(STEEL_YEAR);
    let price = |bridge| {
        let mut session = boot.clone();
        let paid = lay(&mut session, straight(), on(bridge));
        assert_eq!(kinds(&session, 0), [bridge.kind()]);
        assert_eq!(session.assets().track, paid);
        replays(&session, boot.clone());
        paid
    };
    let [wood, stone, steel] = BridgeChoice::ALL.map(price);
    // Six pairs of pieces of deck, at $4,500, $13,500 and $9,000 each on Easy. A stone deck
    // lies ten higher, so its ramps are longer.
    assert_eq!(steel - wood, 12.0 * 4_500.0);
    assert!(stone - wood > 12.0 * 9_000.0, "{}", stone - wood);
    let height = |bridge| {
        let world = boot.track_world_for(on(bridge));
        let found = raised(&straight().points, &world);
        let deck = found
            .iter()
            .find(|one| one.bridge.is_some())
            .expect("a deck");
        deck.points[0].height
    };
    assert_eq!(BridgeChoice::ALL.map(height), [40.0, 50.0, 40.0]);
}

#[test]
fn a_wooden_bridge_keeps_one_track_and_the_others_take_two() {
    let boot = river(1870);
    let pieces = |bridge| {
        let mut session = boot.clone();
        let laying = Laying { bridge, ..double() };
        lay(&mut session, straight(), laying);
        let count = session.track_count(None);
        assert_eq!(count.pieces, 121);
        (count.double, count.transition)
    };
    // Twelve of deck, and one on either side between single and double.
    let (doubled, between) = pieces(BridgeChoice::Wood);
    assert_eq!(between, 2);
    assert!((106..=108).contains(&doubled), "{doubled}");
    assert_eq!(pieces(BridgeChoice::Steel), (121, 0));
    assert_eq!(pieces(BridgeChoice::Stone), (121, 0));
}

#[test]
fn a_second_track_costs_half_as_much_again_as_at_once() {
    let boot = river(1870);
    let mut session = boot.clone();
    lay(&mut session, straight(), on(BridgeChoice::Steel));
    let ground = stretch(0, 0, 9);
    let said = session.check_double(&ground).expect("free to");
    // (1,741 − 1,045) × 1.5 for each.
    assert_eq!((said.pieces, said.on_wood), (10, 0));
    assert_eq!(said.cost, 10.0 * 1_044.0);
    assert_eq!(said.miles, [60, 65]);
    assert!((said.upkeep[1] - said.upkeep[0] - 0.05 * said.cost).abs() < 1e-6);
    let before = session.clone();
    order(
        &mut session,
        SessionOrder::DoubleTrack {
            stretches: ground.clone(),
        },
    );
    assert_eq!(session.player().cash, before.player().cash - said.cost);
    assert_eq!(session.assets().track, before.assets().track + said.cost);
    let count = session.track_count(None);
    assert_eq!((count.double, count.transition), (9, 1));
    // It has two now.
    assert_eq!(
        session.check_double(&ground),
        Err(DoubleRefusal::NothingSingle { wood: false })
    );
    // A bridge gets it as a whole: 1.5 × (16,660 − 10,000) × 0.9 for each piece.
    let deck = |session: &Session| {
        let world = session.track_world();
        let raised = session.network().raised(0, &world);
        let deck = raised.iter().find(|one| one.bridge.is_some());
        (deck.expect("a deck").from() / (4_000.0 / 121.0)) as usize + 2
    };
    let at = deck(&session);
    let said = session.check_double(&stretch(0, at, at)).expect("free to");
    assert_eq!((said.pieces, said.cost), (12, 12.0 * 8_991.0));
    order(
        &mut session,
        SessionOrder::DoubleTrack {
            stretches: said.track,
        },
    );
    replays(&session, boot.clone());
    // Undone one after the other.
    order(&mut session, SessionOrder::RemoveLastBuild);
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.network(), before.network());
    assert_eq!(session.assets(), before.assets());

    // On a wooden one it says why not, and what lies beside it gets it.
    let mut session = boot.clone();
    lay(&mut session, straight(), Laying::default());
    let at = deck(&session);
    assert_eq!(
        session.check_double(&stretch(0, at, at)),
        Err(DoubleRefusal::NothingSingle { wood: true })
    );
    let said = session.check_double(&stretch(0, 0, 120)).expect("the rest");
    assert_eq!(said.pieces + said.on_wood, 121);
    assert!((11..=12).contains(&said.on_wood), "{}", said.on_wood);
    assert_eq!(
        session.check_double(&stretch(0, 0, 121)),
        Err(DoubleRefusal::UnknownTrack)
    );
    assert_eq!(session.check_double(&[]), Err(DoubleRefusal::NothingNamed));
}

#[test]
fn a_second_track_goes_with_its_piece_and_leaves_the_books() {
    let boot = map(1850, |_, _| PLAIN);
    let mut session = boot.clone();
    lay(&mut session, straight(), Laying::default());
    let stretches = stretch(0, 100, 109);
    order(&mut session, SessionOrder::DoubleTrack { stretches });
    let before = session.assets();
    let what = TakeDown::Track(stretch(0, 90, 104));
    let said = session.check_take_down(&what).expect("free to go");
    // Fifteen pieces of $1,045, five of them with a second track of $1,044.
    assert_eq!((said.pieces, said.cost), (15, 7_500.0));
    assert!((said.written_off - 15.0 * 1_045.0 - 5.0 * 1_044.0).abs() < 1e-6);
    order(&mut session, what.order());
    let after = session.assets();
    assert!((before.track - after.track - said.written_off).abs() < 1e-6);
    // The rest of it lies where it lay, on what is now a path of its own.
    let two = session.network().double_track(1);
    assert_eq!(two.len(), 1);
    assert!(two[0][0].abs() < 1e-6 && (two[0][1] - 5.0 * 4_000.0 / 121.0).abs() < 1e-6);
    assert_eq!(session.check_undo(), Err(UndoRefusal::NothingToRemove));
    // What is laid beside it later is undone, and no more.
    let stretches = stretch(1, 5, 7);
    order(&mut session, SessionOrder::DoubleTrack { stretches });
    let with = session.assets().track;
    assert!((with - after.track - 3.0 * 1_044.0).abs() < 1e-6);
    let mut undone = session.clone();
    order(&mut undone, SessionOrder::RemoveLastBuild);
    assert!((undone.assets().track - after.track).abs() < 1e-6);
    assert_eq!(undone.network().double_track(1), two);
    // Taken down again, both are in the books, once.
    let what = TakeDown::Track(stretch(1, 10, 10));
    let last = session.assets();
    order(&mut session, what.order());
    assert!((last.track - session.assets().track - 1_045.0).abs() < 1e-6);
    replays(&session, boot);
}

#[test]
fn a_railway_that_stood_takes_a_second_track_and_its_trains_pass() {
    let boot = || {
        let mut own = old_line();
        own.trains = vec![
            train_to_town(Some([1_400.0, old_line::Z])),
            Train {
                next: Some(0),
                ..train_to_town(Some([2_000.0, old_line::Z]))
            },
        ];
        self::old_line::boot()
            .with_railways(railways(own))
            .expect("it stands")
    };
    let waits = |session: &mut Session| {
        let mut waits = 0;
        for _ in 0..200 {
            session.step();
            let trains = session.trains();
            waits += trains.iter().filter(|train| train.waiting).count();
        }
        waits
    };
    assert!(waits(&mut boot()) > 0);
    let mut session = boot();
    let said = session.check_double(&stretch(0, 0, PIECES - 1)).unwrap();
    assert_eq!((said.pieces, said.on_wood), (PIECES, 0));
    // $10 a unit of ground, $300 of steel and $751 of tunnel, and 0.999 of it again.
    let plain = 10.0 * LONG * (PIECES - 5) as f64;
    let built = LONG * (2.0 * 10_000.0 + 3.0 * 25_000.0) / PIECE;
    assert!((said.cost - 0.999 * (plain + built)).abs() < 1e-6);
    order(
        &mut session,
        SessionOrder::DoubleTrack {
            stretches: said.track,
        },
    );
    assert_eq!(waits(&mut session), 0);
    let count = session.standing_count(None);
    assert_eq!((count.double, count.transition), (PIECES, 0));
    replays(&session, boot());
    // Undone under them: they wait for each other again, and go on.
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.standing_count(None).double, 0);
    session.step_ticks(2_000);
    assert!(session.player().trips > 0);

    // The middle alone: a stretch of a line that is one leg to the trains.
    let mut session = boot();
    let stretches = stretch(0, along(1_400.0), along(1_960.0));
    order(&mut session, SessionOrder::DoubleTrack { stretches });
    let two = session.network().double_track(0);
    assert_eq!(two, [[800.0, 1_400.0]]);
}

#[test]
fn a_line_goes_through_a_hill_that_is_steep_and_high_enough() {
    // The ridge rises over one cell: 200 in 92 is steeper than any setting.
    let boot = ridge(200.0);
    let mut session = boot.clone();
    let over = session.track_cost(&straight().points);
    let paid = lay(&mut session, straight(), with(Tunnels::Average));
    assert_eq!(kinds(&session, 0), [BridgeKind::Tunnel]);
    let world = session.track_world();
    let raised = session.network().raised(0, &world);
    let [tunnel] = raised.as_slice() else {
        panic!("one tunnel and no ramps: {raised:?}");
    };
    // From the foot of the ridge at 29 cells, to within a piece, to its foot at 41.
    let (from, to) = (tunnel.from() + 1_000.0, tunnel.to() + 1_000.0);
    assert!(
        (29.0 * CELL - PIECE..=29.0 * CELL + PIECE).contains(&from),
        "{from}"
    );
    assert!((40.0 * CELL..=41.0 * CELL + PIECE).contains(&to), "{to}");
    let count = session.track_count(None);
    // The line's own pieces are a little shorter.
    let pieces = (to - from) / (4_000.0 / 121.0);
    assert!((count.tunnel as f64 - pieces).abs() <= 1.0, "{pieces}");
    // $22,500 a piece on Easy, where the hill was dear as well.
    assert!(paid > 22_500.0 * count.tunnel as f64 && paid > over);
    // Nothing leaves it or stands on it, and a building may stand over it.
    let middle = [(from + to) / 2.0, Z];
    assert_eq!(
        session.check_station_on_track(0, middle, false),
        Err(StationRefusal::TrackRaised)
    );
    let clear = session.check_trackside_station([middle[0], Z + 20.0], 0.0);
    assert_eq!(clear, Ok(()));
    let mut open = boot.clone();
    lay(&mut open, straight(), Laying::default());
    let blocked = open.check_trackside_station([middle[0], Z + 20.0], 0.0);
    assert_eq!(blocked, Err(StationRefusal::OverlapsTrack { path: 0 }));
    // It goes as a whole.
    let what = TakeDown::Track(stretch(0, 60, 60));
    let said = session.check_take_down(&what).expect("free to go");
    assert!(said.pieces >= count.tunnel);
    replays(&session, boot.clone());

    // Too low a hill, no tunnels wanted, or no way out of it: over the ground.
    let none = |session: &Session, path: BuildTrackPath, laying| {
        assert_eq!(
            session.order_for(path.clone(), laying),
            SessionOrder::BuildTrackPath(path)
        );
    };
    none(&ridge(170.0), straight(), with(Tunnels::Common));
    none(&boot, straight(), Laying::default());
    let up = path(vec![[1_000.0, Z], [35.0 * CELL, Z]]);
    none(&boot, up, with(Tunnels::Common));
    // A slope the setting does not mind: 60 % is less than *rare* asks for.
    let gentle = map(1870, |col, _| {
        let up = (col as f32 - 28.0).clamp(0.0, 4.0) * 55.0;
        let down = (col as f32 - 38.0).clamp(0.0, 4.0) * 55.0;
        PLAIN + up - down
    });
    none(&gentle, straight(), with(Tunnels::Rare));
    let mut average = gentle.clone();
    lay(&mut average, straight(), with(Tunnels::Average));
    assert_eq!(kinds(&average, 0), [BridgeKind::Tunnel]);
}

#[test]
fn a_line_goes_over_another_it_crosses() {
    let boot = map(1870, |_, _| PLAIN);
    let mut session = boot.clone();
    lay(&mut session, straight(), Laying::default());
    // The second starts at the end of the first, turns about and comes back across it, at
    // `angle` degrees to it and `beyond` units further.
    let across = |angle: f64, beyond: f64| {
        const RADIUS: f64 = 600.0;
        let whole = 180.0 + angle;
        let turn = |degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            [5_000.0 + RADIUS * sin, Z + RADIUS * (1.0 - cos)]
        };
        let mut points: Vec<WorldPoint> = (0..=20)
            .map(|step| turn(whole * f64::from(step) / 20.0))
            .collect();
        points[0] = [5_000.0, Z];
        let [x, z] = points[20];
        let (sin, cos) = whole.to_radians().sin_cos();
        let on = (z - Z) / -sin + beyond;
        points.push([x + cos * on, z + sin * on]);
        BuildTrackPath {
            points,
            joins: [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
        }
    };
    let line = across(80.0, 600.0);
    let mut level = session.clone();
    let plain = lay(&mut level, line.clone(), Laying::default());
    let before = session.clone();
    let paid = lay(&mut session, line, over());
    assert_eq!(kinds(&session, 1), [BridgeKind::Overpass]);
    let world = session.track_world();
    let found = session.network().raised(1, &world);
    let deck = &found[1];
    assert_eq!((found[0].bridge, found[2].bridge), (None, None));
    assert!((deck.to() - deck.from() - 3.0 * PIECE).abs() < 1e-6);
    assert_eq!(deck.points[0].height, f64::from(PLAIN) + 31.0);
    // Its ramps fall 5 a piece: 31 in seven of them.
    let ramp = found[0].to() - found[0].from();
    assert!((206.0..225.0).contains(&ramp), "{ramp}");
    assert_eq!(session.track_count(None).overpass, 3);
    assert!(paid > plain + 3.0 * 3_400.0, "{paid} {plain}");
    // The line below may go: the other stays as it was built.
    let mut later = session.clone();
    let what = TakeDown::Track(stretch(0, 40, 80));
    order(&mut later, what.order());
    assert_eq!(kinds(&later, 2), [BridgeKind::Overpass]);
    replays(&later, boot.clone());
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.network(), before.network());

    // Too nearly along the other, or without room for a ramp: on the level.
    for level in [across(30.0, 1_200.0), across(80.0, 120.0)] {
        assert_eq!(
            before.order_for(level.clone(), over()),
            SessionOrder::BuildTrackPath(level)
        );
    }
    let laid = before.order_for(across(40.0, 1_200.0), over());
    assert!(matches!(laid, SessionOrder::LayTrack { laying, .. } if laying == over()));
}

/// [`map`] with the original's bound on the ground under plain track (`bridges` 3).
fn bound(height: impl Fn(usize, usize) -> f32) -> Session {
    let dry = Rivers::new(vec![[false; 2]; ROWS * COLS], COLS).expect("a table");
    map(1870, height)
        .with_water_by_table(dry)
        .and_then(Session::with_steep_ground)
        .expect("before any order")
}

#[test]
fn plain_track_lies_on_no_ground_that_is_too_steep() {
    let hill = |high: f32| {
        move |col: usize, _| {
            if (30..=40).contains(&col) {
                PLAIN + high
            } else {
                PLAIN
            }
        }
    };
    let boot = bound(hill(200.0));
    let mut session = boot.clone();
    let before = session.state_digest();
    let refused = session.apply(SessionOrder::BuildTrackPath(straight()));
    let Err(Refusal::Track(Track::TooSteep { at, grade })) = refused else {
        panic!("{refused:?}");
    };
    // The first piece that lies partly on the slope of 200 in 92.
    assert!((1.03..2.2).contains(&grade), "{grade}");
    assert!((28.0 * CELL..=30.0 * CELL).contains(&at[0]), "{at:?}");
    assert_eq!(session.state_digest(), before);
    // A tunnel takes it through, where it is wanted.
    lay(&mut session, straight(), with(Tunnels::Average));
    assert_eq!(kinds(&session, 0), [BridgeKind::Tunnel]);
    replays(&session, boot.clone());
    // 103 % is the bound: 94 in 92 lies, and 96 does not.
    let lies = |high: f32| {
        let mut session = bound(hill(high));
        session
            .apply(SessionOrder::BuildTrackPath(straight()))
            .is_ok()
    };
    assert!(lies(94.0) && !lies(96.0));
    // Without the bound it lies as it did.
    lay(&mut ridge(200.0), straight(), Laying::default());
    // The first piece of a line is not asked.
    let mut session = boot;
    let down = path(vec![[29.3 * CELL, Z], [20.0 * CELL, Z]]);
    session
        .apply(SessionOrder::BuildTrackPath(down))
        .expect("the first piece is free");
}

#[test]
fn the_search_for_a_way_takes_a_slope_aslant_or_leads_round_it() {
    // A ridge so high, with a level gap in it to the north.
    let gap = |high: f32| {
        move |col: usize, row: usize| {
            let ridge = (30..=40).contains(&col) && !(46..=52).contains(&row);
            PLAIN + if ridge { high } else { 0.0 }
        }
    };
    let (from, to) = ([11.0 * CELL, 11.0 * CELL], [55.0 * CELL, 11.0 * CELL]);
    let route = |session: &Session| {
        let found = engine::route::find_route(&session.track_world(), from, to);
        found.expect("a way").points
    };
    // 110 % straight up and 78 % aslant.
    let low = bound(gap(101.0));
    let steep = |points: &[WorldPoint]| engine::bridge::too_steep(points, &low.track_world());
    assert!(steep(&route(&map(1870, gap(101.0)))).is_some());
    let aslant = route(&low);
    assert_eq!(steep(&aslant), None);
    assert!(aslant.iter().all(|at| at[1] < 20.0 * CELL), "{aslant:?}");
    // 217 % and 154 %.
    let high = bound(gap(200.0));
    let round = route(&high);
    let through = round
        .iter()
        .any(|at| (46.0..=53.0).contains(&(at[1] / CELL)));
    assert!(through, "{round:?}");
    assert_eq!(engine::bridge::too_steep(&round, &high.track_world()), None);
}

/// Electric track: seen in the original in August 1910 on 164 pieces of plain ground, on a
/// level where a company pays a tenth more. All of it was $162,360, and 17 pieces $16,830.
#[test]
fn a_wire_costs_what_it_does_in_the_original_and_half_as_much_again_later() {
    let boot = map(1910, |_, _| PLAIN);
    let wired = Laying {
        electric: true,
        ..Laying::default()
    };
    // At once $600 a piece, at nine tenths on Easy.
    let mut session = boot.clone();
    let plain = session.track_cost(&straight().points);
    let paid = lay(&mut session, straight(), wired);
    assert_eq!(paid, plain + 121.0 * 540.0);
    assert_eq!(session.track_count(None).electric, 121);
    assert_eq!(session.network().wire_over(0), [[0.0, 4_000.0]]);
    assert_eq!(
        session.check_wire(&session.all_track()),
        Err(WireRefusal::NothingBare)
    );
    replays(&session, boot.clone());
    // On double track $999.60.
    let mut session = boot.clone();
    let two = session.track_cost_for(&straight().points, double());
    let both = Laying {
        electric: true,
        ..double()
    };
    let more = lay(&mut session, straight(), both) - two;
    assert!((899.0..=900.0).contains(&(more / 121.0)), "{more}");

    // Later 1.5 times the $540, which is $990 where a tenth more is paid.
    let mut session = boot.clone();
    lay(&mut session, straight(), Laying::default());
    let before = session.clone();
    let part = session.check_wire(&stretch(0, 10, 26)).expect("free to");
    assert_eq!((part.pieces, part.cost), (17, 17.0 * 810.0));
    assert!((part.upkeep[1] - part.upkeep[0] - 0.05 * part.cost).abs() < 1e-6);
    let some = SessionOrder::Electrify {
        stretches: stretch(0, 10, 26),
    };
    order(&mut session, some);
    assert_eq!(session.player().cash, before.player().cash - part.cost);
    assert_eq!(session.assets().track, before.assets().track + part.cost);
    let stretches = session.all_track();
    let rest = session.check_wire(&stretches).expect("the rest of it");
    assert_eq!((rest.pieces, rest.cost), (104, 104.0 * 810.0));
    order(&mut session, SessionOrder::Electrify { stretches });
    assert_eq!(session.track_count(None).electric, 121);
    // A second track beside it has a wire as well, and that is paid with it:
    // (1,741 + 900 - 1,045 - 540) x 1.5.
    let said = session.check_double(&stretch(0, 0, 0)).expect("free to");
    assert!((1_582.0..=1_586.0).contains(&said.cost), "{}", said.cost);
    replays(&session, boot.clone());
    // What is taken down leaves the wire over the rest.
    let mut cut = session.clone();
    let down = SessionOrder::TakeDownTrack {
        stretches: stretch(0, 50, 59),
    };
    order(&mut cut, down);
    assert_eq!(cut.track_count(None).electric, 111);
    assert!(cut.network().wires(0).iter().all(|wired| *wired));
    // Undone one after the other.
    order(&mut session, SessionOrder::RemoveLastBuild);
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.network(), before.network());
    assert_eq!(session.assets(), before.assets());
}

#[test]
fn a_wire_comes_in_1904_and_a_bridge_gets_it_as_a_whole() {
    let since = 1904;
    let mut early = river(since - 1);
    let wired = Laying {
        electric: true,
        ..Laying::default()
    };
    let (path, laying) = (straight(), wired);
    let laid = early.apply(SessionOrder::LayTrack { path, laying });
    assert_eq!(laid, Err(Refusal::Track(Track::WireNotYet { since })));
    lay(&mut early, straight(), Laying::default());
    let all = early.all_track();
    assert_eq!(early.check_wire(&all), Err(WireRefusal::NotYet { since }));

    let mut session = river(since);
    assert!(session.wire_is_known());
    assert_eq!(session.check_wire(&[]), Err(WireRefusal::NothingNamed));
    lay(&mut session, straight(), Laying::default());
    let none = session.check_wire(&stretch(0, 0, 121));
    assert_eq!(none, Err(WireRefusal::UnknownTrack));
    // A wooden bridge takes no second track, and a wire like any other.
    let world = session.track_world();
    let raised = session.network().raised(0, &world);
    let deck = raised.iter().find(|one| one.bridge.is_some());
    let at = (deck.expect("a deck").from() / (4_000.0 / 121.0)) as usize + 2;
    let said = session.check_wire(&stretch(0, at, at)).expect("free to");
    assert_eq!(said.cost, said.pieces as f64 * 810.0);
    assert!((11..=12).contains(&said.pieces), "{}", said.pieces);
}

fn valleys(often: Tunnels) -> Laying {
    Laying {
        valleys: often,
        ..Laying::default()
    }
}

/// A plain with a dry valley of ten cells across it, `deep` under the plain, whose sides are
/// one cell wide.
fn gorge(deep: f32) -> Session {
    map(1870, move |col, _| match col {
        31..=40 => 220.0 - deep,
        _ => 220.0,
    })
}

/// The settings by the falls the original compares with (`0x005f33f4`): 0.4, 0.7 and 1 rad,
/// which are 38.9, 77.5 and 143.3 units over a cell of 92.
#[test]
fn a_dry_valley_is_bridged_by_how_steep_its_side_is() {
    for (deep, bridged) in [
        (36.0, [false, false, false]),
        (42.0, [false, false, true]),
        (74.0, [false, false, true]),
        (81.0, [false, true, true]),
        (139.0, [false, true, true]),
        (150.0, [true, true, true]),
    ] {
        let boot = gorge(deep);
        let laid = |often| {
            let world = boot.track_world_for(valleys(often));
            let raised = raised(&straight().points, &world);
            raised
                .iter()
                .any(|one| one.bridge == Some(BridgeKind::Wood))
        };
        assert!(!laid(Tunnels::Never));
        let found = [Tunnels::Rare, Tunnels::Average, Tunnels::Common].map(laid);
        assert_eq!(found, bridged, "{deep}");
    }
}

/// The deck is level, ten over the highest ground on its way, from where the ground falls to
/// where it is as high again, and is paid as any bridge of its kind.
#[test]
fn a_bridge_over_a_dry_valley_is_built_paid_for_and_replayed() {
    let boot = gorge(100.0);
    let mut session = boot.clone();
    let laying = Laying {
        bridge: BridgeChoice::Stone,
        ..valleys(Tunnels::Average)
    };
    // As much track on the level: 121 pieces.
    let plain = 121.0 * 1_045.0;
    let paid = lay(&mut session, straight(), laying);
    assert_eq!(kinds(&session, 0), [BridgeKind::Stone]);
    let world = session.track_world();
    let found = session.network().raised(0, &world);
    let [up, deck, down] = &found[..] else {
        panic!("a deck between two ramps: {found:?}");
    };
    assert!(deck.points.iter().all(|point| point.height == 230.0));
    // The valley is from x = 30 cells to 41, 1,012 units; an odd number of pieces, by hand.
    let pieces = (deck.to() - deck.from()) / PIECE;
    assert!((pieces - 31.0).abs() < 1e-6, "{pieces}");
    // The path begins at 1,000.
    let bank = [30.0 * CELL - 1_000.0, 41.0 * CELL - 1_000.0];
    assert!(deck.from() <= bank[0] + 1.5 * PIECE && deck.to() >= bank[1]);
    assert_eq!([up.bridge, down.bridge], [None, None]);
    // $13,500 a piece on Easy for $1,045, and the two low ramps beside that.
    let more = paid - plain - 31.0 * (13_500.0 - 1_045.0);
    assert!((0.0..40_000.0).contains(&more), "{more}");
    let last = &session.orders()[0].order;
    assert!(matches!(last, SessionOrder::LayTrack { laying: said, .. } if *said == laying));
    replays(&session, boot.clone());
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.assets(), boot.assets());
}

/// No far side as high as the near one, no bridge: a step down stays one. And ground too steep
/// for a plain piece can be crossed by a bridge alone.
#[test]
fn a_step_down_is_no_valley_and_a_steep_one_is_crossed_by_a_bridge_alone() {
    let step = map(1870, |col, _| if col < 31 { 220.0 } else { 120.0 });
    let world = step.track_world_for(valleys(Tunnels::Common));
    assert!(raised(&straight().points, &world).is_empty());

    let table = Rivers::new(vec![[false; 2]; ROWS * COLS], COLS).expect("a table");
    let steep = gorge(110.0).with_water_by_table(table);
    let steep = steep.and_then(Session::with_steep_ground).expect("a game");
    let lay = |often| {
        let order = steep.order_for(straight(), valleys(often));
        steep.clone().apply(order)
    };
    assert!(matches!(
        lay(Tunnels::Never),
        Err(Refusal::Track(Track::TooSteep { .. }))
    ));
    assert_eq!(lay(Tunnels::Average), Ok(()));
}

/// A river at the bottom of the valley lies under the same bridge.
#[test]
fn a_river_in_a_valley_lies_under_the_one_bridge() {
    let boot = map(1870, |col, _| match col {
        31..=33 | 38..=40 => 110.0,
        34..=37 => 0.0,
        _ => 220.0,
    });
    let mut session = boot.clone();
    lay(&mut session, straight(), valleys(Tunnels::Average));
    assert_eq!(kinds(&session, 0), [BridgeKind::Wood]);
    let world = session.track_world();
    let found = session.network().raised(0, &world);
    let deck = found.iter().find(|one| one.bridge.is_some());
    assert_eq!(deck.expect("one").points[0].height, 230.0);
    replays(&session, boot);
}
