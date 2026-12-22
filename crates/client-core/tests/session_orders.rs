//! Milestone 9 claim C5, slice 1 (#164): the client core drafts against a
//! session's own track world, and the session applies what it drafts; a
//! draft the core refuses is refused by the session for the same reason.

use client_core::input::{Button, InputEvent};
use client_core::track::{Join, Outcome, TrackWorld};
use client_core::view::ViewState;
use client_core::{ClientCore, OrderDraft, Tool, WorldPoint};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{Refusal, Session, SessionOrder, SessionRules};
use engine::track::{
    BuildTrackPath, Footprint, Provenance, SnapTarget, TargetKind, TrackSite, TERRAIN_CELL_UNITS,
};
use engine::world::World;
use rt3_kit::rail::{TrackGraph, TrackPiece};
use rt3_kit::terrain::HeightGrid;

const A1: WorldPoint = [648.0, 1000.0];
const B0: WorldPoint = [1552.0, 1000.0];
const V: WorldPoint = [1100.0, 1150.0];
const CHAIN_END: WorldPoint = [1090.0, 2000.0];

fn rectangle(centre: WorldPoint, half_x: f64, half_z: f64) -> Vec<WorldPoint> {
    vec![
        [centre[0] - half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] + half_z],
        [centre[0] - half_x, centre[1] + half_z],
    ]
}

/// A 40 × 40 land grid at height 10, a saved chain of pieces 0–3 at
/// z = 2000, stations A and B, and a house between them.
fn session() -> Session {
    let footprint = |slot, polygon| Footprint {
        slot,
        building_type: "House".to_string(),
        provenance: Provenance::Declared,
        polygon,
    };
    let site = TrackSite {
        footprints: vec![
            footprint(1, rectangle([600.0, 1000.0], 40.0, 20.0)),
            footprint(2, rectangle([1600.0, 1000.0], 40.0, 20.0)),
            footprint(9, rectangle([1100.0, 1000.0], 50.0, 50.0)),
        ],
        stations: vec![
            point([552.0, 1000.0], 0, 0),
            point(A1, 0, 1),
            point(B0, 1, 0),
            point([1648.0, 1000.0], 1, 1),
        ],
    };
    session_with(site)
}

fn point(at: WorldPoint, station: usize, point: u8) -> SnapTarget {
    SnapTarget {
        at,
        kind: TargetKind::StationPoint { station, point },
    }
}

/// The same grid and chain with a declared site.
fn session_with(site: TrackSite) -> Session {
    session_spaced(site, 30.0)
}

/// The same grid with the four saved pieces `spacing` apart.
fn session_spaced(site: TrackSite, spacing: f32) -> Session {
    let size = 40;
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: size,
            cols: size,
            heights: vec![10.0; size * size],
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 3,
        cargo: Vec::new(),
    };
    let path = Path::from_graph(&TrackGraph::from_pieces(
        (0..4)
            .map(|index| TrackPiece {
                origin: [1000.0 + spacing * index as f32, 2000.0, 0.0],
            })
            .collect(),
    ))
    .expect("path");
    let stop = |slot: usize, distance: f64| Stop {
        station: Station {
            slot,
            label: format!("S{slot}"),
        },
        distance,
        dwell_ticks: 0,
    };
    let schedule =
        Schedule::new(vec![stop(0, 0.0), stop(1, path.length())], path.length()).unwrap();
    Session::new(
        world,
        path,
        schedule,
        Consist {
            locomotive: "Loco".to_string(),
            cars: Vec::new(),
        },
        SessionRules {
            ticks_per_month: 50,
            months: 1,
            seed: 1,
            company: CompanyRules::default(),
            policy: CompetitorPolicy {
                start_tick: 10,
                interval_ticks: 10,
            },
        },
    )
    .expect("session")
    .with_track_site(site)
    .expect("site")
}

fn new_core() -> ClientCore {
    let mut core = ClientCore::new(ViewState::new([1500.0, 1500.0], 1));
    core.select_tool(Tool::Track);
    core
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

fn as_order(draft: &OrderDraft) -> SessionOrder {
    draft.to_session_order()
}

#[test]
fn the_session_applies_what_the_core_drafts_on_its_world() {
    let mut session = session();
    let mut core = new_core();
    {
        let world = session.track_world();
        // Off-target clicks snap onto the session's station points.
        click(&mut core, &world, [A1[0] + 5.0, A1[1] - 3.0], 0);
        click(&mut core, &world, V, 1_000);
        let outcome = click(&mut core, &world, [B0[0] - 4.0, B0[1] + 6.0], 2_000);
        assert_eq!(
            outcome,
            Some(Outcome::Order(BuildTrackPath {
                points: engine::curve::round(&[A1, V, B0], None, None, &world),
                joins: [
                    Some(Join::Station {
                        station: 0,
                        point: 1
                    }),
                    Some(Join::Station {
                        station: 1,
                        point: 0
                    }),
                ],
            }))
        );
    }
    for draft in core.orders() {
        session
            .apply(as_order(draft))
            .expect("the session accepts it");
    }

    // The chain's end, as the session reports it, is a snap target too.
    let mut core = new_core();
    {
        let world = session.track_world();
        click(
            &mut core,
            &world,
            [CHAIN_END[0] + 3.0, CHAIN_END[1]],
            10_000,
        );
        click(&mut core, &world, [1300.0, 2200.0], 11_000);
        click(&mut core, &world, [1300.0, 2200.0], 11_100);
    }
    let draft = core.orders().last().expect("an extension");
    let OrderDraft::BuildTrackPath(path) = draft else {
        panic!("a track path");
    };
    assert_eq!(path.points[0], CHAIN_END);
    assert_eq!(path.joins[0], Some(Join::ChainEnd { piece: 3, chain: 0 }));
    session
        .apply(as_order(draft))
        .expect("the session accepts it");
    assert_eq!(session.network().commits(), 2);
}

#[test]
fn the_core_and_the_session_refuse_alike() {
    let mut session = session();
    let world = session.track_world();
    let mut core = new_core();
    // Straight from A's east point to B's west point crosses the house.
    click(&mut core, &world, A1, 0);
    let Some(Outcome::Refused(core_refusal)) = click(&mut core, &world, B0, 1_000) else {
        panic!("the core refuses the straight path");
    };
    let order = SessionOrder::BuildTrackPath(BuildTrackPath {
        points: vec![A1, B0],
        joins: [
            Some(Join::Station {
                station: 0,
                point: 1,
            }),
            Some(Join::Station {
                station: 1,
                point: 0,
            }),
        ],
    });
    assert_eq!(session.apply(order), Err(Refusal::Track(core_refusal)));
    // The session's terrain cell is the client view's.
    assert_eq!(client_core::view::CELL_WORLD_UNITS, TERRAIN_CELL_UNITS);
}

/// A free end on the saved chain between two pieces: the core, at Close
/// zoom, snaps to the nearer piece and the session finds the same contact on the declared leg
/// (round 2 of PR #165).
#[test]
fn a_click_between_saved_pieces_is_refused_alike() {
    let mut session = session();
    let world = session.track_world();
    // At Close zoom the snap radius (23 units) reaches the interior pieces
    // 1 and 2 (15 units) but not the chain ends (45 units).
    let mut core = close_core();
    let between = [1045.0, 2000.0];
    click(&mut core, &world, B0, 0);
    let Some(Outcome::Refused(core_refusal)) = click(&mut core, &world, between, 1_000) else {
        panic!("the core refuses a junction on the chain");
    };
    let order = SessionOrder::BuildTrackPath(BuildTrackPath {
        points: vec![B0, between],
        joins: [
            Some(Join::Station {
                station: 1,
                point: 0,
            }),
            None,
        ],
    });
    assert_eq!(session.apply(order), Err(Refusal::Track(core_refusal)));
}

/// Two stations' points share a point: the core snaps to the first, and the
/// session accepts only the join the core makes, including the next start
/// after a commit (round 2 of PR #165).
#[test]
fn coincident_targets_resolve_alike() {
    const P: WorldPoint = [500.0, 600.0];
    const X: WorldPoint = [900.0, 600.0];
    let mut session = session_with(TrackSite {
        footprints: Vec::new(),
        stations: vec![point(P, 0, 0), point(X, 0, 1), point(X, 1, 0)],
    });
    let station = |station, point| Some(Join::Station { station, point });
    let mut core = new_core();
    {
        let world = session.track_world();
        click(&mut core, &world, P, 0);
        let Some(Outcome::Refused(core_refusal)) = click(&mut core, &world, X, 1_000) else {
            panic!("the core refuses a loop through station 0");
        };
        let own = SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![P, X],
            joins: [station(0, 0), station(0, 1)],
        });
        assert_eq!(session.apply(own), Err(Refusal::Track(core_refusal)));
    }
    let other = SessionOrder::BuildTrackPath(BuildTrackPath {
        points: vec![P, X],
        joins: [station(0, 0), station(1, 0)],
    });
    assert_eq!(
        session.apply(other),
        Err(Refusal::Track(engine::track::Refusal::JoinMismatch {
            end: 1
        }))
    );

    let mut core = new_core();
    {
        let world = session.track_world();
        click(&mut core, &world, [500.0, 900.0], 10_000);
        click(&mut core, &world, X, 11_000);
        click(&mut core, &world, [1300.0, 600.0], 12_000);
        click(&mut core, &world, [1300.0, 600.0], 12_100);
    }
    let drafts = core.orders();
    assert_eq!(drafts.len(), 2);
    let OrderDraft::BuildTrackPath(next) = &drafts[1] else {
        panic!("a track path");
    };
    assert_eq!(next.joins[0], Some(Join::CommittedEnd { path: 0, end: 1 }));
    for draft in drafts {
        session
            .apply(as_order(draft))
            .expect("the session accepts what the core drafts");
    }
}

/// A core at Close zoom: the snap radius is 23 world units.
fn close_core() -> ClientCore {
    let mut view = ViewState::new([1500.0, 1500.0], 1);
    view.zoom(1, [1500.0, 1500.0]);
    let mut core = ClientCore::new(view);
    core.select_tool(Tool::Track);
    core
}

/// Saved pieces 60 units apart, a leg longer than twice the Close snap
/// radius. The leg's midpoint is 30 units from both pieces, out of snap
/// range of either, yet the core and the session both find it on the chain
/// (one rule, `Network::snap_candidates`). Thirty units beside the leg is
/// out of range of everything: the core commits a free end there and the
/// session applies it (round 3 of PR #165).
#[test]
fn a_long_saved_leg_is_one_rule_for_core_and_session() {
    let site = TrackSite {
        footprints: Vec::new(),
        stations: vec![point(B0, 1, 0)],
    };
    let mut session = session_spaced(site, 60.0);
    let midpoint = [1090.0, 2000.0];
    let mut core = close_core();
    {
        let world = session.track_world();
        click(&mut core, &world, B0, 0);
        let Some(Outcome::Refused(core_refusal)) = click(&mut core, &world, midpoint, 1_000) else {
            panic!("the core refuses a junction on the leg");
        };
        assert_eq!(
            core_refusal,
            engine::track::Refusal::JunctionUnsupported {
                contact: engine::track::Contact::Piece { piece: 1, chain: 0 }
            }
        );
        assert!(core.orders().is_empty());
        let order = SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![B0, midpoint],
            joins: [
                Some(Join::Station {
                    station: 1,
                    point: 0,
                }),
                None,
            ],
        });
        assert_eq!(session.apply(order), Err(Refusal::Track(core_refusal)));
    }

    // One unit beside the leg: the core's snap radius still takes the click
    // onto piece 1, while the session, which has no pixel radius, takes the
    // same coordinate as a free end (track-orders-v1.md, *The guarantee is
    // world-space*).
    let near = [1090.0, 2001.0];
    let mut core = close_core();
    {
        let world = session.track_world();
        click(&mut core, &world, B0, 5_000);
        let Some(Outcome::Refused(core_refusal)) = click(&mut core, &world, near, 6_000) else {
            panic!("the core snaps a click one unit beside the leg");
        };
        assert_eq!(
            core_refusal,
            engine::track::Refusal::JunctionUnsupported {
                contact: engine::track::Contact::Piece { piece: 1, chain: 0 }
            }
        );
    }
    let mut probe = session.clone();
    probe
        .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![B0, near],
            joins: [
                Some(Join::Station {
                    station: 1,
                    point: 0,
                }),
                None,
            ],
        }))
        .expect("the session takes the coordinate as a free end");

    let beside = [1090.0, 2030.0];
    let mut core = close_core();
    {
        let world = session.track_world();
        click(&mut core, &world, B0, 10_000);
        click(&mut core, &world, beside, 11_000);
        click(&mut core, &world, beside, 11_100);
    }
    let [draft] = core.orders() else {
        panic!("the core commits the path beside the leg");
    };
    let OrderDraft::BuildTrackPath(path) = draft else {
        panic!("a track path");
    };
    assert_eq!(path.points, [B0, beside]);
    assert_eq!(path.joins[1], None);
    session
        .apply(as_order(draft))
        .expect("the session applies what the core drafts");
}

/// A core started over a session that already has a path (a resumed one)
/// adopts its network: it refuses to lay the same path again as the session
/// does, its undo removes the session's last path, and afterwards the same
/// drawing is accepted by both (#197).
#[test]
fn a_core_that_adopts_a_session_is_in_step_with_its_history() {
    let mut session = session();
    let draw = |core: &mut ClientCore, session: &Session| -> Option<Outcome> {
        let world = session.track_world();
        click(core, &world, [A1[0] + 5.0, A1[1] - 3.0], 0);
        click(core, &world, V, 1_000);
        click(core, &world, [B0[0] - 4.0, B0[1] + 6.0], 2_000)
    };
    let mut first = new_core();
    let Some(Outcome::Order(path)) = draw(&mut first, &session) else {
        panic!("the first drawing is an order");
    };
    session
        .apply(SessionOrder::BuildTrackPath(path))
        .expect("the first build");

    // A core that did not adopt does not know the path: it drafts it again,
    // and only the session refuses.
    let mut stranger = new_core();
    assert!(matches!(
        draw(&mut stranger, &session),
        Some(Outcome::Order(_))
    ));

    let mut core = new_core();
    core.adopt_session(&session);
    // It draws for the track that is there: the used station points are no
    // longer targets, so the first click takes the path's end and the second
    // branches off the path, which the session takes too.
    let world = session.track_world();
    click(&mut core, &world, [A1[0] + 5.0, A1[1] - 3.0], 0);
    let Some(Outcome::Order(other)) = click(&mut core, &world, V, 1_000) else {
        panic!("an adopting core joins the track it knows");
    };
    assert_eq!(
        other.joins,
        [
            Some(Join::CommittedEnd { path: 0, end: 0 }),
            Some(Join::Branch { path: 0 })
        ]
    );
    let mut with_branch = session.clone();
    with_branch
        .apply(SessionOrder::BuildTrackPath(other))
        .expect("the session agrees");
    assert_eq!(core.track().network(), with_branch.network());
    let again = match stranger.orders().last() {
        Some(OrderDraft::BuildTrackPath(path)) => SessionOrder::BuildTrackPath(path.clone()),
        other => panic!("{other:?}"),
    };
    let commits = session.network().commits();
    assert!(matches!(session.apply(again), Err(Refusal::Track(_))));
    assert_eq!(session.network().commits(), commits);

    // Undo: the core's drafts and the session agree again.
    let mut core = new_core();
    core.adopt_session(&session);
    assert_eq!(core.undo(&session), Ok(()));
    session
        .apply(core.orders()[0].to_session_order())
        .expect("the undo");
    assert!(session.network().paths().is_empty());
    let Some(Outcome::Order(path)) = draw(&mut core, &session) else {
        panic!("after the undo the same drawing is an order again");
    };
    session
        .apply(SessionOrder::BuildTrackPath(path))
        .expect("the second build");
}
