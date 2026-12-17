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
use engine::track::{station_points, Join, StationRefusal, TrackWorld};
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
            heading: 0.0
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
        session.apply(SessionOrder::BuildStation {
            at: [1010.0, 1000.0],
            heading: 0.0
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
fn a_turned_station_drafts_its_heading_and_its_path_starts_at_a_connection_point() {
    let mut session = session();
    let mut core = ClientCore::new(ViewState::new([1000.0, 1000.0], 1));
    core.select_tool(Tool::Station);
    core.turn_station(2);
    let heading = core.station_heading();
    let at = [1500.0, 1500.0];
    click(&mut core, &session.track_world(), at, 0);
    let draft = core.orders()[0].clone();
    assert_eq!(draft, OrderDraft::BuildStation { at, heading });
    session.apply(draft.to_session_order()).unwrap();

    // The Track tool starts at the station's connection point and the path
    // it drafts, from there to open ground, is accepted by the session.
    core.select_tool(Tool::Track);
    core.adopt_session(&session);
    let [_, ahead] = station_points(at, heading);
    let end = [ahead[0], ahead[1] - 300.0];
    click(&mut core, &session.track_world(), ahead, 10_000);
    click(&mut core, &session.track_world(), end, 11_000);
    let Some(Outcome::Order(path)) = core.commit(&session.track_world()) else {
        panic!("a path: {:?}", core.last_refusal());
    };
    assert_eq!(
        path.joins[0],
        Some(Join::Station {
            station: BUILT_STATION_BASE,
            point: 1
        })
    );
    session
        .apply(SessionOrder::BuildTrackPath(path))
        .expect("the session accepts the path from the connection point");
}
