//! Milestone 9 claims C2 and C5 (#178): the client core's Train tool,
//! purchase, dispatch and undo produce the session's orders, judged by the
//! session's own checks; the design's synthetic sequence yields exactly
//! three orders, and the session's log replays to its digest.

use client_core::input::{Button, InputEvent};
use client_core::track::{End, Join, Outcome, TrackWorld};
use client_core::view::ViewState;
use client_core::{ClientCore, OrderDraft, Tool, WorldPoint};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{
    BuyRefusal, DispatchRefusal, Refusal, Session, SessionOrder, SessionRules, StationAttachment,
    UndoRefusal,
};
use engine::track::{Footprint, Provenance, SnapTarget, TargetKind, TrackSite};
use engine::world::World;
use rt3_kit::rail::{TrackGraph, TrackPiece};
use rt3_kit::terrain::HeightGrid;

const A1: WorldPoint = [648.0, 1000.0];
const B0: WorldPoint = [1552.0, 1000.0];
const V: WorldPoint = [1100.0, 1150.0];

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

/// The session with saved stations 5 and 6 on pieces 1 and 2.
fn attached() -> Session {
    session()
        .with_station_attachments(vec![
            StationAttachment {
                slot: 5,
                label: "Five".to_string(),
                piece: 1,
            },
            StationAttachment {
                slot: 6,
                label: "Six".to_string(),
                piece: 2,
            },
        ])
        .expect("no order yet")
}

/// The host: applies every draft the core has produced since the last
/// call, in order, as the session's orders.
fn apply_new(core: &ClientCore, session: &mut Session, applied: &mut usize) {
    for draft in &core.orders()[*applied..] {
        session
            .apply(draft.to_session_order())
            .expect("the session accepts what the core drafts");
    }
    *applied = core.orders().len();
}

/// The design's path `A₁ → V → B₀`, drawn with the Track tool; the second
/// click of the double click on B₀ is absorbed.
fn draw_between_stations(core: &mut ClientCore, session: &Session) {
    core.select_tool(Tool::Track);
    let world = session.track_world();
    click(core, &world, [A1[0] + 5.0, A1[1] - 3.0], 0);
    click(core, &world, V, 1_000);
    let outcome = click(core, &world, [B0[0] - 4.0, B0[1] + 6.0], 2_000);
    assert!(matches!(outcome, Some(Outcome::Order(_))), "{outcome:?}");
    assert_eq!(click(core, &world, [B0[0] - 4.0, B0[1] + 6.0], 2_200), None);
}

fn without_orders(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with("order"))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// Design section 4, *End-to-end sequences*, synthetic scenario: the
/// track, the purchase and the dispatch yield exactly `BuildTrackPath`,
/// `BuyTrain` and `AssignSchedule {train: 1, stops: [A, B], dwell 5}`; the
/// session applies them, and replay of its log reproduces its digest.
#[test]
fn the_design_sequence_yields_exactly_three_orders() {
    let boot = attached();
    let mut session = boot.clone();
    let mut core = new_core();
    let mut applied = 0;
    draw_between_stations(&mut core, &session);
    apply_new(&core, &mut session, &mut applied);

    core.select_tool(Tool::Train);
    let cars = vec!["Box".to_string(), "Tank".to_string()];
    assert_eq!(core.buy("Mogul", &cars, &session), Some(Ok(())));
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(core.train().picked(), Some(1));
    assert_eq!(session.player_train_id(), 1);

    // S10 offers every station on a chain, then only the first stop's
    // chain: A and B on the new chain, not 5 and 6 on the saved one.
    let offered = |core: &ClientCore, session: &Session| -> Vec<usize> {
        core.offered_stops(session)
            .iter()
            .map(|place| place.station)
            .collect()
    };
    assert_eq!(offered(&core, &session), [5, 6, 0, 1]);
    core.add_stop(0);
    assert_eq!(offered(&core, &session), [0, 1]);
    core.add_stop(1);
    core.set_dwell(5);
    assert_eq!(core.dispatch(&session), Some(Ok(())));
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(core.train().picked(), None, "back to TrainPick");

    assert_eq!(core.orders().len(), 3);
    assert!(matches!(core.orders()[0], OrderDraft::BuildTrackPath(_)));
    assert_eq!(
        core.orders()[1],
        OrderDraft::BuyTrain {
            locomotive: "Mogul".to_string(),
            cars,
        }
    );
    assert_eq!(
        core.orders()[2],
        OrderDraft::AssignSchedule {
            train: 1,
            stops: vec![0, 1],
            dwell_ticks: 5,
        }
    );
    assert_eq!(core.last_refusal(), None);
    // The session's log holds the same three orders.
    let logged: Vec<SessionOrder> = session
        .orders()
        .iter()
        .map(|timed| timed.order.clone())
        .collect();
    assert!(matches!(logged[0], SessionOrder::BuildTrackPath(_)));
    assert_eq!(
        logged[1..],
        [
            SessionOrder::BuyTrain {
                locomotive: "Mogul".to_string(),
                cars: vec!["Box".to_string(), "Tank".to_string()],
            },
            SessionOrder::AssignSchedule {
                train: 1,
                stops: vec![0, 1],
                dwell_ticks: 5,
            },
        ]
    );

    // The bought train runs the schedule (the session's horizon is 50
    // ticks, shorter than the trip).
    session.step_ticks(20);
    let train = session
        .player_train()
        .clone()
        .expect("the bought train runs");
    assert_eq!(train.consist.locomotive, "Mogul");
    assert!(train.movement.distance > 0.0);
    let replayed =
        Session::replay(boot, session.orders(), session.tick()).expect("the log replays");
    assert_eq!(replayed.state_digest(), session.state_digest());
}

/// Each dispatch refusal through the core: no order, the schedule kept, and
/// the refusal the session gives for the same order.
#[test]
fn dispatch_refusals_are_the_sessions() {
    let mut session = attached();
    let mut core = new_core();
    let mut applied = 0;
    draw_between_stations(&mut core, &session);
    apply_new(&core, &mut session, &mut applied);
    core.select_tool(Tool::Train);
    // Nothing to dispatch before a train is picked.
    assert_eq!(core.dispatch(&session), None);

    let cases: Vec<(usize, Vec<usize>, DispatchRefusal)> = vec![
        (0, vec![0], DispatchRefusal::TooFewStops { count: 1 }),
        (
            0,
            vec![0, 9],
            DispatchRefusal::StopNotOnChain { station: 9 },
        ),
        (
            0,
            vec![0, 5],
            DispatchRefusal::StopsOnDifferentChains { station: 5 },
        ),
        (0, vec![0, 0], DispatchRefusal::RepeatedStop { index: 1 }),
        (1, vec![0, 1], DispatchRefusal::UnknownTrain { train: 1 }),
    ];
    for (train, stops, expected) in cases {
        core.pick_train(train);
        for stop in &stops {
            core.add_stop(*stop);
        }
        let orders = core.orders().len();
        let refusal = Refusal::Dispatch(expected.clone());
        assert_eq!(core.dispatch(&session), Some(Err(refusal.clone())));
        assert_eq!(core.last_refusal(), Some(&refusal));
        assert_eq!(core.orders().len(), orders, "{expected:?}: no order");
        assert_eq!(core.train().stops(), stops, "{expected:?}: schedule kept");
        assert_eq!(core.train().picked(), Some(train));
        let mut probe = session.clone();
        assert_eq!(
            probe.apply(SessionOrder::AssignSchedule {
                train,
                stops: stops.clone(),
                dwell_ticks: core.train().dwell_ticks(),
            }),
            Err(refusal),
            "the session refuses the same order alike"
        );
    }
}

#[test]
fn a_bad_purchase_is_refused_and_a_good_one_picks_the_next_id() {
    let session = attached();
    let mut core = ClientCore::new(ViewState::new([1500.0, 1500.0], 1));
    // Only in the Train tool.
    assert_eq!(core.buy("Mogul", &[], &session), None);
    core.select_tool(Tool::Train);
    for (locomotive, cars, expected) in [
        ("", vec!["Box".to_string()], BuyRefusal::BadLocomotiveName),
        (
            "Mogul",
            vec!["Box".to_string(), "Bad\nCar".to_string()],
            BuyRefusal::BadCarName { index: 1 },
        ),
    ] {
        assert_eq!(
            core.buy(locomotive, &cars, &session),
            Some(Err(Refusal::Buy(expected)))
        );
        assert!(core.orders().is_empty());
        assert_eq!(core.train().picked(), None);
    }
    let mut session = session;
    assert_eq!(core.buy("Mogul", &[], &session), Some(Ok(())));
    assert_eq!(core.train().picked(), Some(1));
    assert_eq!(core.last_refusal(), None);
    // Past the first purchase: each takes the next id.
    let mut applied = 0;
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(core.buy("Atlantic", &[], &session), Some(Ok(())));
    assert_eq!(core.train().picked(), Some(2));
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(session.player_train_id(), 2);
}

/// After an undo in the Track tool, the next click inside the double-click
/// window starts a draft: the recogniser does not pair it with the click
/// before the undo.
#[test]
fn the_first_click_after_undo_starts_a_draft() {
    let mut session = attached();
    let mut core = new_core();
    let mut applied = 0;
    {
        // The path, ended by a single click on B's point (no second click).
        let world = session.track_world();
        click(&mut core, &world, A1, 0);
        click(&mut core, &world, V, 1_000);
        let outcome = click(&mut core, &world, B0, 2_000);
        assert!(matches!(outcome, Some(Outcome::Order(_))), "{outcome:?}");
    }
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(core.undo(&session), Ok(()));
    apply_new(&core, &mut session, &mut applied);
    // 200 ms after that click, on the same point.
    click(&mut core, &session.track_world(), B0, 2_200);
    let draft = core.track().draft().expect("the click starts a draft");
    assert_eq!(draft.points, [B0]);
    assert_eq!(
        draft.start,
        End::Join(Join::Station {
            station: 1,
            point: 0
        })
    );
}

/// An undo that removes the first stop's chain leaves no next stop to
/// offer; removing that stop offers every station on a chain again.
#[test]
fn no_stop_is_offered_after_the_first_stops_chain_is_undone() {
    let mut session = attached();
    let mut core = new_core();
    let mut applied = 0;
    draw_between_stations(&mut core, &session);
    apply_new(&core, &mut session, &mut applied);
    core.select_tool(Tool::Train);
    core.pick_train(0);
    core.add_stop(0);
    assert_eq!(core.undo(&session), Ok(()));
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(core.train().stops(), [0]);
    assert!(core.offered_stops(&session).is_empty());
    core.remove_last_stop();
    let offered: Vec<usize> = core
        .offered_stops(&session)
        .iter()
        .map(|place| place.station)
        .collect();
    assert_eq!(offered, [5, 6]);
}

/// Build then undo: `RemoveLastBuild` is appended, the session's text is the
/// pre-build text but for the order lines, and the core snaps as on the
/// pre-build network: a click on A₁ joins station A again, not the path's
/// end. Undo under the scheduled train, and with nothing built, is refused
/// with no order.
#[test]
fn undo_follows_the_session() {
    let boot = attached();
    let mut session = boot.clone();
    let mut core = new_core();
    let mut applied = 0;
    assert_eq!(
        core.undo(&session),
        Err(Refusal::Undo(UndoRefusal::NothingToRemove))
    );
    assert!(core.orders().is_empty());

    draw_between_stations(&mut core, &session);
    apply_new(&core, &mut session, &mut applied);
    // On the built network, a click on A₁ meets the path's end.
    let near_a1 = [A1[0] + 5.0, A1[1] - 3.0];
    let start = |core: &mut ClientCore, session: &Session, t: u64| -> End {
        core.select_tool(Tool::Select);
        core.select_tool(Tool::Track);
        click(core, &session.track_world(), near_a1, t);
        core.track().draft().expect("a draft").start
    };
    assert_eq!(
        start(&mut core, &session, 5_000),
        End::Join(Join::CommittedEnd { path: 0, end: 0 })
    );

    assert_eq!(core.undo(&session), Ok(()));
    assert_eq!(core.orders().last(), Some(&OrderDraft::RemoveLastBuild));
    assert!(core.track().draft().is_none(), "undo drops the draft");
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(
        without_orders(&session.state_line()),
        without_orders(&boot.state_line())
    );
    assert_eq!(
        start(&mut core, &session, 10_000),
        End::Join(Join::Station {
            station: 0,
            point: 1
        })
    );

    // Under a scheduled train the undo is refused.
    core.select_tool(Tool::Select);
    draw_between_stations(&mut core, &session);
    apply_new(&core, &mut session, &mut applied);
    core.select_tool(Tool::Train);
    core.pick_train(0);
    core.add_stop(0);
    core.add_stop(1);
    assert_eq!(core.dispatch(&session), Some(Ok(())));
    apply_new(&core, &mut session, &mut applied);
    let orders = core.orders().len();
    let refusal = Refusal::Undo(UndoRefusal::TrainOnTrack { train: 0 });
    assert_eq!(core.undo(&session), Err(refusal.clone()));
    assert_eq!(core.last_refusal(), Some(&refusal));
    assert_eq!(core.orders().len(), orders);
}

/// #180: a dwell other than the default is kept through a refused dispatch
/// and carried by the accepted one into the session's log.
#[test]
fn a_set_dwell_reaches_the_log() {
    let mut session = attached();
    let mut core = new_core();
    let mut applied = 0;
    draw_between_stations(&mut core, &session);
    apply_new(&core, &mut session, &mut applied);
    core.select_tool(Tool::Train);
    core.pick_train(0);
    core.set_dwell(17);
    core.add_stop(0);
    assert!(matches!(core.dispatch(&session), Some(Err(_))), "one stop");
    assert_eq!(core.train().dwell_ticks(), 17, "kept through the refusal");
    core.add_stop(1);
    assert_eq!(core.dispatch(&session), Some(Ok(())));
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(
        session.orders().last().map(|timed| timed.order.clone()),
        Some(SessionOrder::AssignSchedule {
            train: 0,
            stops: vec![0, 1],
            dwell_ticks: 17,
        })
    );
}

/// #180: a refused undo changes nothing in the core. Two builds, the
/// second undone (so the core's network has been rebuilt by an accepted
/// undo), then the train dispatched on the first. From the Track tool, with
/// a live draft started on the first path's end, the undo is refused
/// because the train runs on that path: the draft is kept, the next click
/// still pairs with the last one, and a fresh click meets the same end as
/// before the refusal.
#[test]
fn a_refused_undo_keeps_the_track_state() {
    let mut session = attached();
    let mut core = new_core();
    let mut applied = 0;
    draw_between_stations(&mut core, &session);
    apply_new(&core, &mut session, &mut applied);
    // A second path from B's end, committed by a double click, then undone.
    let spur_end = [B0[0], B0[1] + 400.0];
    {
        let world = session.track_world();
        click(&mut core, &world, B0, 3_000);
        assert_eq!(
            core.track().draft().expect("a draft").start,
            End::Join(Join::CommittedEnd { path: 0, end: 1 })
        );
        click(&mut core, &world, spur_end, 4_000);
        let outcome = click(&mut core, &world, spur_end, 4_200);
        assert!(matches!(outcome, Some(Outcome::Order(_))), "{outcome:?}");
    }
    apply_new(&core, &mut session, &mut applied);
    assert_eq!(core.undo(&session), Ok(()));
    apply_new(&core, &mut session, &mut applied);
    // #185: the undone spur is gone from the core's network, not only the
    // session's. A fresh click on its former end is a free end; a core that
    // kept the spur (because the rebuilt network still holds A-B) would meet
    // `CommittedEnd { path: 1, end: 1 }` there. A-B's own end, probed below,
    // stays live either way, so only this click tells the two apart.
    core.select_tool(Tool::Select);
    core.select_tool(Tool::Track);
    click(&mut core, &session.track_world(), spur_end, 5_000);
    assert_eq!(
        core.track().draft().expect("a draft").start,
        End::Free,
        "the undone spur's end is free again"
    );
    core.select_tool(Tool::Select);

    core.select_tool(Tool::Train);
    core.pick_train(0);
    core.add_stop(0);
    core.add_stop(1);
    assert_eq!(core.dispatch(&session), Some(Ok(())));
    apply_new(&core, &mut session, &mut applied);

    let near_a1 = [A1[0] + 5.0, A1[1] - 3.0];
    let fresh_start = |core: &mut ClientCore, session: &Session, t: u64| -> End {
        core.select_tool(Tool::Select);
        core.select_tool(Tool::Track);
        click(core, &session.track_world(), near_a1, t);
        core.track().draft().expect("a draft").start
    };
    let surviving = End::Join(Join::CommittedEnd { path: 0, end: 0 });
    assert_eq!(fresh_start(&mut core, &session, 10_000), surviving);
    let before = core.track().draft().expect("a draft").clone();
    let orders = core.orders().len();
    assert_eq!(
        core.undo(&session),
        Err(Refusal::Undo(UndoRefusal::TrainOnTrack { train: 0 }))
    );
    assert_eq!(core.orders().len(), orders);
    assert_eq!(core.track().draft(), Some(&before), "the draft is kept");
    // The next click, inside the double-click window of the last, pairs
    // with it: on a one-point draft the pair does nothing. A recogniser
    // reset would make it a single click, refused as too short.
    assert_eq!(
        click(&mut core, &session.track_world(), near_a1, 10_200),
        None
    );
    assert_eq!(core.track().draft(), Some(&before));
    // The core's network is unchanged: a fresh click meets the same end.
    assert_eq!(fresh_start(&mut core, &session, 20_000), surviving);
}
