//! The Station tool (milestone 10, claim C5, #282): a click is a
//! `BuildStation` at the clicked point with the tool's heading, judged by
//! the session's own rule; the heading turns in 45-degree steps; a refusal
//! is the session's, by name; the order the core drafts is the one the
//! session accepts, and a path from the station's connection point follows.

use client_core::input::{Button, InputEvent};
use client_core::track::Outcome;
use client_core::view::ViewState;
use client_core::{ClientCore, OrderDraft, Tool, WorldPoint};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{Refusal, Session, SessionOrder, SessionRules, BUILT_STATION_BASE};
use engine::track::{station_track, Join, StationRefusal, TrackWorld};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

fn session() -> Session {
    let size = 30;
    let mut heights = vec![10.0_f32; size * size];
    heights[10 * size + 20] = 0.0;
    Session::from_map(
        World {
            map_name: "synthetic".to_string(),
            terrain: HeightGrid {
                offset: 0,
                rows: size,
                cols: size,
                heights,
                nan_cells: 0,
                zero_cells: 1,
            },
            city_records: 0,
            building_records: 0,
            cargo: Vec::new(),
        },
        1840,
        SessionRules {
            ticks_per_month: 30,
            months: 12,
            seed: 0,
            company: CompanyRules::default(),
            policy: CompetitorPolicy::default(),
        },
    )
    .unwrap()
}

fn click(core: &mut ClientCore, world: &dyn TrackWorld, at: WorldPoint, t: u64) -> Option<Outcome> {
    let down = InputEvent::PointerDown {
        id: 1,
        world: at,
        button: Button::Primary,
        t_ms: t,
    };
    assert_eq!(core.input(down, world), None);
    core.input(
        InputEvent::PointerUp {
            id: 1,
            world: at,
            t_ms: t + 40,
        },
        world,
    )
}

#[test]
fn a_click_in_the_station_tool_drafts_a_build_station_the_session_accepts() {
    let mut session = session();
    let mut core = ClientCore::new(ViewState::new([1000.0, 1000.0], 1));
    // Nothing is drafted in the Select tool.
    assert_eq!(
        click(&mut core, &session.track_world(), [1000.0, 1000.0], 0),
        None
    );
    assert!(core.orders().is_empty());

    core.select_tool(Tool::Station);
    let outcome = click(&mut core, &session.track_world(), [1000.0, 1000.0], 1_000);
    assert_eq!(
        outcome,
        Some(Outcome::Station {
            at: [1000.0, 1000.0],
            heading: 0.0
        })
    );
    let draft = core.orders()[0].clone();
    assert_eq!(
        draft,
        OrderDraft::BuildStation {
            at: [1000.0, 1000.0],
            heading: 0.0,
            size: Default::default()
        }
    );
    session.apply(draft.to_session_order()).expect("accepted");

    // The core's next click judges against the session's world: the same
    // place is now a station, which the core refuses as the session would.
    let again = click(&mut core, &session.track_world(), [1010.0, 1000.0], 5_000);
    let Some(Outcome::StationRefused(StationRefusal::OverlapsStation { slot })) = again else {
        panic!("refused as overlapping: {again:?}");
    };
    assert_eq!(slot, BUILT_STATION_BASE);
    assert_eq!(
        core.last_refusal(),
        Some(&Refusal::Station(StationRefusal::OverlapsStation {
            slot: BUILT_STATION_BASE
        }))
    );
    assert_eq!(core.orders().len(), 1, "a refusal drafts nothing");
    // The session says the same of the same order.
    assert_eq!(
        session.apply(SessionOrder::BuildTracksideStation {
            at: [1010.0, 1000.0],
            heading: 0.0,
            size: Default::default()
        }),
        Err(Refusal::Station(StationRefusal::OverlapsStation {
            slot: BUILT_STATION_BASE
        }))
    );

    // Water, off the map.
    let water = click(
        &mut core,
        &session.track_world(),
        [20.0 * 92.0, 10.0 * 92.0],
        9_000,
    );
    assert_eq!(
        water,
        Some(Outcome::StationRefused(StationRefusal::InWater))
    );
    let off = click(&mut core, &session.track_world(), [-300.0, 500.0], 12_000);
    assert_eq!(
        off,
        Some(Outcome::StationRefused(StationRefusal::OutsideMap))
    );
}

#[test]
fn the_heading_turns_in_steps_of_45_degrees_and_wraps() {
    let mut core = ClientCore::new(ViewState::new([0.0, 0.0], 1));
    core.turn_station(1);
    assert_eq!(core.station_step(), 0, "only the Station tool turns");
    core.select_tool(Tool::Station);
    for (turn, step, degrees) in [
        (1, 1, 45.0),
        (3, 4, 180.0),
        (-5, 7, 315.0),
        (1, 0, 0.0),
        (-1, 7, 315.0),
    ] {
        core.turn_station(turn);
        assert_eq!(core.station_step(), step);
        assert!((core.station_heading().to_degrees() - degrees).abs() < 1e-9);
    }
}

#[test]
fn a_turned_station_drafts_its_heading_and_a_path_joins_its_track() {
    let mut session = session();
    let mut core = ClientCore::new(ViewState::new([1000.0, 1000.0], 1));
    core.select_tool(Tool::Station);
    core.turn_station(2);
    let heading = core.station_heading();
    let at = [1500.0, 1500.0];
    click(&mut core, &session.track_world(), at, 0);
    let draft = core.orders()[0].clone();
    assert_eq!(
        draft,
        OrderDraft::BuildStation {
            at,
            heading,
            size: Default::default()
        }
    );
    session.apply(draft.to_session_order()).unwrap();

    // The Track tool knows the station's track at once, with no session to
    // adopt: a click beside its end, or anywhere on it, takes that end.
    core.select_tool(Tool::Track);
    let [behind, _, ahead] = station_track(at, heading);
    let world = session.track_world();
    for (from, to) in [(0.45, behind), (0.7, ahead)] {
        let on = [0, 1].map(|axis| behind[axis] + from * (ahead[axis] - behind[axis]));
        assert_eq!(core.track().snap_at(on, &world, 1.0).0, to);
    }
    // A bend that folds back over the station's track is refused when it is
    // drawn, not only at the end.
    let end = [ahead[0], ahead[1] - 300.0];
    click(&mut core, &session.track_world(), ahead, 8_000);
    let back = [ahead[0] + 60.0, ahead[1] + 40.0];
    let refused = click(&mut core, &session.track_world(), back, 9_000);
    assert!(
        matches!(
            refused,
            Some(Outcome::Refused(engine::track::Refusal::TooSharp {
                vertex: 0,
                ..
            }))
        ),
        "{refused:?}"
    );
    click(&mut core, &session.track_world(), end, 11_000);
    let Some(Outcome::Order(path)) = core.commit(&session.track_world()) else {
        panic!("a path: {:?}", core.last_refusal());
    };
    assert_eq!(path.joins[0], Some(Join::CommittedEnd { path: 0, end: 1 }));
    session
        .apply(SessionOrder::BuildTrackPath(path))
        .expect("the session accepts the path from the station's track");
    assert_eq!(core.track().network(), session.network());

    // Two undos take the path and then the station; the next station is
    // again the session's.
    for _ in 0..2 {
        core.undo(&session).unwrap();
        session.apply(SessionOrder::RemoveLastBuild).unwrap();
        assert_eq!(core.track().network(), session.network());
    }
    core.select_tool(Tool::Station);
    click(&mut core, &session.track_world(), at, 20_000);
    let draft = core.orders().last().unwrap().to_session_order();
    session.apply(draft).unwrap();
    assert_eq!(core.track().network(), session.network());
}

/// The player's track and the station track it joins are drawn as one line,
/// so the rails run on through the join; track that joins nothing is its own.
#[test]
fn track_that_joins_a_station_is_drawn_as_one_line_with_the_stations_track() {
    let mut session = session();
    let (a, b) = ([1000.0, 1000.0], [1000.0, 2000.0]);
    for at in [a, b] {
        session
            .apply(SessionOrder::BuildTracksideStation {
                at,
                heading: 0.0,
                size: Default::default(),
            })
            .unwrap();
    }
    let saved = client_core::session_scene::SavedTrack::default();
    let lines = |session: &Session| {
        client_core::session_scene::scene_input(session, &saved)
            .player_track
            .into_iter()
            .map(|line| {
                assert_eq!(line.grades.len(), line.points.len() - 1);
                (line.path, line.points)
            })
            .collect::<Vec<_>>()
    };
    let (track_a, track_b) = (station_track(a, 0.0), station_track(b, 0.0));
    assert_eq!(
        lines(&session),
        [(0, track_a.to_vec()), (1, track_b.to_vec())]
    );
    let end = [track_a[0][0] - 300.0, track_a[0][1]];
    session
        .apply(SessionOrder::BuildTrackPath(
            engine::track::BuildTrackPath {
                points: vec![end, track_a[0]],
                joins: [None, Some(Join::CommittedEnd { path: 0, end: 0 })],
            },
        ))
        .unwrap();
    let drawn = lines(&session);
    assert_eq!(drawn.len(), 2);
    assert_eq!((drawn[0].0, drawn[0].1.len()), (0, 4));
    assert!(drawn[0].1.contains(&end) && drawn[0].1.contains(&track_a[1]));
    assert_eq!(drawn[1], (1, track_b.to_vec()));
}

/// A flexible station turns, or moves a little, to where it can stand; what it is shown as
/// is what the click builds. It is set down ashore too.
/// A station in the way is told.
#[test]
fn a_flexible_station_is_fitted_beside_what_is_in_its_way() {
    let mut session = session();
    let mut core = ClientCore::new(ViewState::new([1000.0, 1000.0], 1));
    core.select_tool(Tool::Station);
    let wet = [20.0 * 92.0, 10.0 * 92.0];
    // Dry ground from where the station as it is turned would reach into the water.
    let world = session.track_world();
    let refused = |at: WorldPoint| {
        !world.is_water(at)
            && session.check_trackside_station(at, 0.0) == Err(StationRefusal::InWater)
    };
    let shore = (0..60)
        .map(|step| [wet[0] - 5.0 * f64::from(step), wet[1]])
        .find(|at| refused(*at))
        .expect("a shore");
    let locked = click(&mut core, &world, shore, 0);
    let in_water = Some(Outcome::StationRefused(StationRefusal::InWater));
    assert_eq!(locked, in_water);

    core.set_flexible(true);
    let ashore = core.station_fit(wet, &world).at;
    assert!(!world.is_water(ashore), "set down on the shore");
    let fit = core.station_fit(shore, &world);
    assert!(engine::track::distance(fit.at, shore) <= client_core::FIT_REACH + 1e-9);
    let (at, heading) = (fit.at, fit.heading);
    let built = click(&mut core, &world, shore, 5_000);
    assert_eq!(built, Some(Outcome::Station { at, heading }));
    let order = core.orders()[0].to_session_order();
    session.apply(order).expect("the session takes it");

    // A second click there builds no second one beside it.
    let again = click(&mut core, &session.track_world(), at, 9_000);
    assert!(
        matches!(again, Some(Outcome::StationRefused(_))),
        "{again:?}"
    );
}
