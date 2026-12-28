//! The buildings that a new game draws stand in the way of track (`obstacles` 1,
//! `docs/evidence/track-laying-rules-v1.md`), and can be taken down
//! (`docs/evidence/taking-down-v1.md`). Needs `RT3_HOME`.

use std::path::PathBuf;

use engine::freight::CELL_UNITS;
use engine::route::find_route;
use engine::session::{Refusal, Session, SessionOrder, TakeDown, TakeDownRefusal};
use engine::track::{
    distance, inside_polygon, BuildTrackPath, Refusal as Track, StationRefusal, WorldPoint,
    DRAWN_BASE,
};
use rt3ctl::session_cmd::new_map_session;

fn game() -> Option<Session> {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the buildings in the way");
        return None;
    };
    Some(new_map_session(&home, "Britain", 12, 1, true).expect("a new game"))
}

/// Whether a line may be laid, and why not.
fn check(session: &Session, points: &[WorldPoint]) -> Result<(), Track> {
    let line = BuildTrackPath {
        points: points.to_vec(),
        joins: [None, None],
    };
    session.network().check_order(&line, &session.track_world())
}

fn path(points: Vec<WorldPoint>) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points,
        joins: [None, None],
    })
}

/// A house by itself on level ground that nothing else keeps a line from passing: its number,
/// its middle, and the two ends of a line right through it. The line beside it is free.
fn lone_house(session: &Session) -> (usize, WorldPoint, [WorldPoint; 2]) {
    // The model is let go of before the session is asked: it asks the model too.
    let all: Vec<(usize, WorldPoint)> = {
        let freight = session.freight().expect("goods");
        let map = freight.map();
        let houses = (freight.standing()).filter(|(_, one)| map.kinds[one.kind].name == "House");
        let at = |x: f64, z: f64| [x * CELL_UNITS, z * CELL_UNITS];
        houses
            .map(|(building, one)| (building, at(one.x, one.z)))
            .collect()
    };
    let found = all.into_iter().find_map(|(building, middle)| {
        let ends = [-3.0, 3.0].map(|x| [middle[0] + x * CELL_UNITS, middle[1]]);
        let beside = ends.map(|end| [end[0], end[1] + CELL_UNITS]);
        let through = check(session, &ends);
        let slot = matches!(
            through,
            Err(Track::CrossesFootprint { slot, .. }) if slot == DRAWN_BASE + building
        );
        let free = check(session, &beside).is_ok();
        // Some have a yard in their middle.
        let solid = session.building_at(middle).is_some();
        (slot && free && solid).then_some((building, middle, ends))
    });
    found.expect("a house by itself")
}

#[test]
fn track_goes_round_a_house_and_not_through_it() {
    let Some(session) = game() else {
        return;
    };
    let (building, middle, [from, to]) = lone_house(&session);
    let there = session.building_at(middle).expect("the house");
    assert_eq!((there.building, there.kind.as_str()), (building, "House"));
    assert_eq!(
        session.building_at([middle[0], middle[1] + CELL_UNITS]),
        None
    );
    // The search bends round it, and what it finds is allowed.
    let route = find_route(&session.track_world(), from, to).expect("a way round");
    assert!(distance(from, to) < engine::track::path_length(&route.points));
    check(&session, &route.points).expect("the way round is free");
    let (_, corners) = session.building_ground(building).expect("its ground");
    assert!(inside_polygon(middle, &corners));
    assert!(route.points.iter().all(|at| !inside_polygon(*at, &corners)));
    // Track is as wide as a piece is long: beside the house, but not at its wall.
    let wall = corners.iter().map(|at| at[1]).fold(f64::MIN, f64::max);
    let past = |away: f64| {
        let line = [from, to].map(|end| [end[0], wall + away]);
        check(&session, &line).is_ok()
    };
    assert!(!past(10.0) && past(24.0));
    // No station stands on it, and the nearest that may is not far.
    assert!(matches!(
        session.check_trackside_station(middle, 0.0),
        Err(StationRefusal::OverlapsBuilding { slot, .. }) if slot == DRAWN_BASE + building
    ));
    let near = session.station_near(middle, 0.0, 6.0 * CELL_UNITS);
    let near = near.expect("a place beside it");
    assert_eq!(session.check_trackside_station(near, 0.0), Ok(()));
}

#[test]
fn a_house_is_taken_down_for_what_it_would_cost_and_the_way_is_free() {
    let Some(boot) = game() else {
        return;
    };
    let (building, middle, ends) = lone_house(&boot);
    let mut session = boot.clone();
    let what = TakeDown::Building(building);
    let said = session.check_take_down(&what).expect("nobody owns it");
    // As the original asked for one (Badajoz, January 1876).
    assert_eq!(said.cost, 20_000.0);
    assert_eq!(session.building_at(middle).unwrap().cost, Some(20_000.0));
    let cash = session.player().cash;
    session.apply(what.clone().order()).expect("it goes");
    assert_eq!(cash - session.player().cash, 20_000.0);
    assert_eq!(session.building_at(middle), None);
    session.apply(path(ends.to_vec())).expect("the way is free");
    assert_eq!(
        session.apply(what.order()),
        Err(Refusal::TakeDown(TakeDownRefusal::UnknownBuilding {
            building
        }))
    );
    // Played again from its orders it comes to the same.
    let mut again = boot;
    for order in session.orders() {
        again.apply(order.order.clone()).expect("the same order");
    }
    assert_eq!(again.state_digest(), session.state_digest());
}

/// Whatever way the search finds between two places the game then allows: it looks at all the
/// ground the track covers, and the order at some of it.
#[test]
fn every_way_the_search_finds_may_be_laid() {
    let Some(session) = game() else {
        return;
    };
    let world = session.track_world();
    let mut towns: Vec<WorldPoint> = session.places().iter().map(|town| town.at).collect();
    towns.truncate(40);
    let mut found = 0;
    for (index, town) in towns.iter().enumerate() {
        let near = |a: &&WorldPoint, b: &&WorldPoint| {
            distance(**a, *town).total_cmp(&distance(**b, *town))
        };
        let others = towns
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index);
        let to = others.map(|(_, at)| at).min_by(near).expect("another town");
        let free = |at: WorldPoint| session.station_near(at, 0.0, 8.0 * CELL_UNITS);
        let (Some(from), Some(to)) = (free(*town), free(*to)) else {
            continue;
        };
        if let Some(route) = find_route(&world, from, to) {
            found += 1;
            let said = check(&session, &route.points);
            let house =
                matches!(&said, Err(Track::CrossesFootprint { slot, .. }) if *slot >= DRAWN_BASE);
            assert!(!house, "{from:?} to {to:?}: {said:?}");
        }
    }
    assert!(found > 25, "{found} ways");
}

/// In a game that goes on from an original save the save's own houses are in the way, as they
/// stand turned there, and can be taken down.
#[test]
fn a_saves_own_houses_stop_track() {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let (Some(home), Some(save)) = (env("RT3_HOME"), env("RT3_CONTROL_SAVE_105")) else {
        eprintln!("RT3_HOME or RT3_CONTROL_SAVE_105 unset; skipping a save's own houses");
        return;
    };
    let session = rt3ctl::session_cmd::new_imported_save_session(&home, &save, 12, 1);
    let mut session = session.expect("the save goes on");
    assert!(session.has_obstacles());
    let houses: Vec<(usize, WorldPoint)> = {
        let freight = session.freight().expect("goods");
        let map = freight.map();
        let all = freight.standing();
        let houses = all.filter(|(_, one)| map.kinds[one.kind].name.starts_with("House"));
        let at = |x: f64, z: f64| [x * CELL_UNITS, z * CELL_UNITS];
        houses
            .map(|(building, one)| (building, at(one.x, one.z)))
            .collect()
    };
    assert!(houses.len() > 100, "{}", houses.len());
    let known = |(building, at): &&(usize, WorldPoint)| {
        session.building_at(*at).map(|one| one.building) == Some(*building)
    };
    assert!(houses.iter().filter(known).count() * 10 > houses.len() * 9);
    // One that a line would run through, which is free without it.
    let stands_alone = |(building, at): &&(usize, WorldPoint)| {
        let line = [-2.0, 2.0].map(|x| [at[0] + x * CELL_UNITS, at[1]]);
        let mut without = session.clone();
        let refused = matches!(
            check(&session, &line),
            Err(Track::CrossesFootprint { slot, .. })
                if slot == DRAWN_BASE + building || slot < DRAWN_BASE
        );
        let gone = TakeDown::Building(*building).order();
        refused && without.apply(gone).is_ok() && check(&without, &line).is_ok()
    };
    let (building, at) = *houses.iter().find(stands_alone).expect("a house by itself");
    let cash = session.player().cash;
    let what = TakeDown::Building(building);
    let cost = session.check_take_down(&what).expect("nobody owns it").cost;
    session.apply(what.order()).expect("it goes");
    assert_eq!(cash - session.player().cash, cost);
    assert_eq!(session.building_at(at), None);
}

#[test]
fn a_farm_that_the_game_drew_knows_its_field() {
    let Some(session) = game() else {
        return;
    };
    let digest = session.state_digest();
    let fields = session.fields();
    assert!(!fields.is_empty(), "Britain has farms");
    let mut sown = std::collections::BTreeSet::new();
    for (building, crop, field) in &fields {
        assert!(!crop.is_empty());
        let cells: Vec<[i32; 2]> = field.sown().collect();
        assert!(!cells.is_empty());
        for cell in cells {
            assert!(sown.insert(cell), "two fields share {cell:?}");
        }
        // The farm stands within the square, for its first cell is the third of each side.
        let freight = session.freight().expect("goods");
        let farm = &freight.map().buildings[*building];
        let within = |at: f64, first: i32| (0.0..8.0).contains(&(at - f64::from(first)));
        assert!(within(farm.x, field.first[0]) && within(farm.z, field.first[1]));
    }
    // It is only remembered.
    assert_eq!(session.state_digest(), digest);
}
