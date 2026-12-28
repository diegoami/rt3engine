//! Milestone 9 claims C5 and C6, slice A (#197): `rt3play`'s library drives
//! a session with `Poll` sequences. The input produces the session's orders,
//! the order log replays to the session's digest, and a refused draft
//! changes nothing. No display, no private fixture; it cannot skip.

use client_core::session_scene::SavedTrack;
use client_core::view::{ViewState, ZoomLevel};
use client_core::{ClientCore, Tool, WorldPoint};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{Session, SessionOrder, SessionRules, StationAttachment, TimedOrder};
use engine::track::{
    BuildTrackPath, Footprint, Join, Provenance, SnapTarget, TargetKind, TrackSite,
};
use engine::world::World;
use rt3_kit::rail::{TrackGraph, TrackPiece};
use rt3_kit::terrain::HeightGrid;
use rt3play::{screen_to_world, world_to_screen, HostKey, PointerState, Poll, SessionHost};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;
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
    session_graded(site, spacing, 0.0)
}

/// The same grid rising `rise` height units per cell eastward.
fn session_graded(site: TrackSite, spacing: f32, rise: f32) -> Session {
    let size = 40;
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: size,
            cols: size,
            heights: (0..size * size)
                .map(|cell| 10.0 + rise * (cell % size) as f32)
                .collect(),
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

fn view() -> ViewState {
    ViewState::new([1500.0, 1500.0], 1)
}

fn host() -> SessionHost {
    SessionHost::new(
        attached(),
        SavedTrack::new(Vec::new()),
        view(),
        WIDTH,
        HEIGHT,
    )
}

/// The pixel the host would report for `at`, whole as a window reports it.
fn pixel(at: WorldPoint) -> (f32, f32) {
    let (x, y) = world_to_screen(&view(), WIDTH, HEIGHT, at);
    assert!(
        (0.0..WIDTH as f32).contains(&x) && (0.0..HEIGHT as f32).contains(&y),
        "{at:?} is in the frame"
    );
    (x.round(), y.round())
}

/// The world point under that pixel: what a click there means.
fn under(pixel: (f32, f32)) -> WorldPoint {
    screen_to_world(
        &view(),
        WIDTH,
        HEIGHT,
        f64::from(pixel.0),
        f64::from(pixel.1),
    )
}

fn pointer(position: Option<(f32, f32)>, primary: bool) -> PointerState {
    PointerState {
        position,
        primary,
        ..PointerState::default()
    }
}

/// One click as two polls: the press, then the release 40 ms later.
fn click(host: &mut SessionHost, at: (f32, f32), t_ms: u64) {
    host.poll(&Poll {
        pointer: pointer(Some(at), true),
        keys: Vec::new(),
        t_ms,
    });
    host.poll(&Poll {
        pointer: pointer(Some(at), false),
        keys: Vec::new(),
        t_ms: t_ms + 40,
    });
}

fn key(host: &mut SessionHost, key: HostKey, t_ms: u64) {
    host.poll(&Poll {
        pointer: PointerState::default(),
        keys: vec![key],
        t_ms,
    });
}

/// The design's path `A₁ → V → B₀`, by clicks, with the session stepped
/// between them so the order has a tick.
fn draw_between_stations(host: &mut SessionHost) -> BuildTrackPath {
    key(host, HostKey::Tool(Tool::Track), 0);
    host.advance(3);
    click(host, pixel([A1[0] + 5.0, A1[1] - 3.0]), 100);
    host.advance(2);
    click(host, pixel(V), 1_100);
    host.advance(4);
    click(host, pixel([B0[0] - 4.0, B0[1] + 6.0]), 2_100);
    BuildTrackPath {
        points: engine::curve::round(
            &[A1, under(pixel(V)), B0],
            None,
            None,
            &host.session().track_world(),
        ),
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
    }
}

fn logged(host: &SessionHost) -> Vec<(u64, SessionOrder)> {
    host.orders()
        .iter()
        .map(|timed| (timed.at_tick, timed.order.clone()))
        .collect()
}

#[test]
fn enter_commits_before_a_tool_switch_in_the_same_poll() {
    let mut host = host();
    key(&mut host, HostKey::Tool(Tool::Track), 0);
    click(&mut host, pixel(A1), 100);
    click(&mut host, pixel(V), 1100);
    host.poll(&Poll {
        pointer: PointerState::default(),
        keys: vec![HostKey::Enter, HostKey::Tool(Tool::Train)],
        t_ms: 2100,
    });
    assert!(matches!(
        logged(&host).as_slice(),
        [(_, SessionOrder::BuildTrackPath(_))]
    ));
    assert_eq!(host.core().tool(), Tool::Train);
}

#[test]
fn enter_commits_before_undo_in_the_same_poll() {
    let mut host = host();
    key(&mut host, HostKey::Tool(Tool::Track), 0);
    click(&mut host, pixel(A1), 100);
    click(&mut host, pixel(V), 1100);
    host.poll(&Poll {
        pointer: PointerState::default(),
        keys: vec![HostKey::Enter, HostKey::Undo],
        t_ms: 2100,
    });
    assert!(matches!(
        logged(&host).as_slice(),
        [
            (_, SessionOrder::BuildTrackPath(_)),
            (_, SessionOrder::RemoveLastBuild)
        ]
    ));
    assert!(host.session().network().paths().is_empty());
}

/// The design's synthetic sequence by input alone: the clicks yield the
/// track, then the Train tool buys and dispatches. The session's log is
/// exactly those three orders at their ticks, and replaying it over the boot
/// session reproduces the digest (C5).
#[test]
fn polls_over_a_session_yield_the_exact_orders_and_a_replayable_digest() {
    let boot = attached();
    let mut host = host();
    let path = draw_between_stations(&mut host);
    assert_eq!(host.message(), None);
    assert_eq!(host.session().tick(), 9);

    key(&mut host, HostKey::Tool(Tool::Train), 3_000);
    host.advance(1);
    let cars = vec!["Box".to_string(), "Tank".to_string()];
    assert_eq!(host.buy("Mogul", &cars), Some(Ok(())));
    host.add_stop(0);
    host.add_stop(1);
    host.set_dwell(5);
    assert_eq!(host.dispatch(), Some(Ok(())));
    host.advance(20);

    assert_eq!(
        logged(&host),
        vec![
            (9, SessionOrder::BuildTrackPath(path)),
            (
                10,
                SessionOrder::BuyTrain {
                    locomotive: "Mogul".to_string(),
                    cars,
                }
            ),
            (
                10,
                SessionOrder::AssignSchedule {
                    train: 1,
                    stops: vec![0, 1],
                    dwell_ticks: 5,
                }
            ),
        ]
    );
    assert_eq!(host.message(), None);

    let live = host.session();
    let replayed = Session::replay(boot.clone(), live.orders(), live.tick()).expect("replays");
    assert_eq!(replayed.state_digest(), live.state_digest());

    // The log is what the digest covers: a log that drops or moves an order
    // does not reproduce it.
    let orders: Vec<TimedOrder> = live.orders().to_vec();
    let without_build = Session::replay(boot.clone(), &orders[1..], live.tick());
    assert!(without_build.is_err() || without_build.unwrap().state_digest() != live.state_digest());
    let mut later = orders.clone();
    later[1].at_tick += 1;
    later[2].at_tick += 1;
    let moved = Session::replay(boot, &later, live.tick()).expect("replays");
    assert_ne!(moved.state_digest(), live.state_digest());
}

/// A path the core refuses leaves no order, no change to the session, and a
/// message that names the refusal.
#[test]
fn a_refused_path_changes_nothing_and_says_why() {
    let mut host = host();
    let before = host.session().state_digest();
    key(&mut host, HostKey::Tool(Tool::Track), 0);
    // Straight from A's east point to B's west point crosses the house.
    click(&mut host, pixel(A1), 100);
    click(&mut host, pixel(B0), 1_100);
    assert!(host.orders().is_empty());

    assert_eq!(host.session().state_digest(), before);
    let message = host.message().expect("a message");
    assert!(message.contains("CrossesFootprint"), "{message}");
}

/// `Ctrl+Z` is the core's undo over the session: it removes the last path
/// as an order, and refuses, with a message and no order, when none is left.
#[test]
fn undo_removes_the_last_path_and_refuses_when_none_is_left() {
    let mut host = host();
    draw_between_stations(&mut host);
    assert_eq!(host.session().network().commits(), 1);
    key(&mut host, HostKey::Undo, 5_000);
    assert!(host.session().network().paths().is_empty());
    assert_eq!(
        host.orders().last().map(|timed| timed.order.clone()),
        Some(SessionOrder::RemoveLastBuild)
    );
    assert_eq!(host.orders().len(), 2);
    assert_eq!(host.message(), None);

    key(&mut host, HostKey::Undo, 6_000);
    assert_eq!(host.orders().len(), 2, "nothing to remove: no order");
    let message = host.message().expect("a message");
    assert!(message.contains("NothingToRemove"), "{message}");
}

/// The Select tool lays no track; a tool key selects the tool; the wheel and
/// the arrows move the view as before.
#[test]
fn the_tool_decides_and_the_view_still_moves() {
    let mut host = host();
    key(&mut host, HostKey::Tool(Tool::Select), 0);
    assert_eq!(host.core().tool(), Tool::Select);
    click(&mut host, pixel(A1), 100);
    click(&mut host, pixel(V), 1_100);
    click(&mut host, pixel(B0), 2_100);
    assert!(host.orders().is_empty());

    let zoom = host.view().zoom_level();
    assert_eq!(zoom, ZoomLevel::Game);
    host.poll(&Poll {
        pointer: PointerState {
            position: Some((400.0, 300.0)),
            wheel: 1.0,
            ..PointerState::default()
        },
        keys: Vec::new(),
        t_ms: 3_000,
    });
    assert_eq!(host.view().zoom_level(), ZoomLevel::Close);
    let centre = host.view().centre();
    key(&mut host, HostKey::Right, 4_000);
    assert_ne!(host.view().centre(), centre);
}

/// What the window shows follows the session: a built path is drawn, and
/// the same input draws the same frame.
#[test]
fn the_frame_shows_the_built_path_and_is_repeatable() {
    let mut first = host();
    let empty = raster2d::frame_hash_hex(&first.frame().expect("drawable"));
    draw_between_stations(&mut first);
    let drawn = raster2d::frame_hash_hex(&first.frame().expect("drawable"));
    assert_ne!(empty, drawn, "the path changes the frame");
    assert!(first
        .scene()
        .items
        .iter()
        .any(|item| matches!(item, client_core::scene::Item::PlayerTrack { .. })));

    let mut second = host();
    draw_between_stations(&mut second);
    assert_eq!(
        raster2d::frame_hash_hex(&second.frame().expect("drawable")),
        drawn
    );
}

/// A host given a core that does not know the session's path breaks the
/// host contract: the core drafts the same path again and the session, which
/// judges every order, refuses it. Nothing changes there, and the message
/// area says the session refused it.
#[test]
fn a_draft_the_session_refuses_changes_nothing_and_the_message_says_so() {
    let mut session = attached();
    let mut earlier = host();
    let path = draw_between_stations(&mut earlier);
    session
        .apply(SessionOrder::BuildTrackPath(path))
        .expect("the first build");
    // The same session left alone for the ticks the host steps it.
    let mut untouched = session.clone();

    let mut host = SessionHost::with_core(
        session,
        SavedTrack::new(Vec::new()),
        ClientCore::new(view()),
        WIDTH,
        HEIGHT,
    );
    draw_between_stations(&mut host);
    assert_eq!(host.orders().len(), 1, "the second build was refused");
    untouched.step_ticks(host.session().tick() - untouched.tick());
    assert_eq!(host.session().state_digest(), untouched.state_digest());
    let message = host.message().expect("a message");
    assert!(
        message.starts_with("The session refused the order"),
        "{message}"
    );
}

/// A host over a resumed session (one with a path already built) adopts its
/// history: the same clicks now branch off the track that is there, the undo
/// key removes that and then the session's own last path, and the same
/// drawing is then the same order again.
#[test]
fn a_host_over_a_resumed_session_is_in_step_with_its_history() {
    let mut session = attached();
    let mut earlier = host();
    let path = draw_between_stations(&mut earlier);
    session
        .apply(SessionOrder::BuildTrackPath(path))
        .expect("the first build");

    let mut host = SessionHost::new(session, SavedTrack::new(Vec::new()), view(), WIDTH, HEIGHT);
    draw_between_stations(&mut host);
    // One path from the end to the line, and one from there to the other end.
    assert_eq!(host.orders().len(), 3, "{:?}", host.message());
    let SessionOrder::BuildTrackPath(second) = &host.orders()[1].order else {
        panic!("a path");
    };
    assert_eq!(second.joins[1], Some(Join::Branch { path: 0 }));
    assert_eq!(host.core().track().network(), host.session().network());

    for undo in 0..3 {
        key(&mut host, HostKey::Undo, 10_000 + 100 * undo);
    }
    assert!(host.session().network().paths().is_empty());
    let drawn = draw_between_stations(&mut host);
    assert_eq!(host.orders().len(), 7);
    assert_eq!(
        host.orders().last().map(|timed| timed.order.clone()),
        Some(SessionOrder::BuildTrackPath(drawn))
    );
    assert_eq!(host.message(), None);
}

mod keeping {
    //! The host keeps each order through an `OrderSink` (#197): the sink is
    //! asked to make the tick durable before an order, then to commit it
    //! after the session accepted it on a copy; a sink that fails leaves the
    //! session as it was.

    use super::*;
    use rt3play::{ActionError, OrderSink};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Clone, PartialEq)]
    enum Call {
        Before(u64),
        Committed(u64, SessionOrder),
        Save(u64),
    }

    struct Recorder {
        calls: Rc<RefCell<Vec<Call>>>,
        /// Fail the next call of this kind: `before`, `committed` or `save`.
        failing: Rc<RefCell<Option<&'static str>>>,
    }

    impl Recorder {
        fn take_failure(&self, name: &'static str) -> Result<(), String> {
            if *self.failing.borrow() == Some(name) {
                *self.failing.borrow_mut() = None;
                return Err(format!("the {name} failed"));
            }
            Ok(())
        }
    }

    impl OrderSink for Recorder {
        fn before(&mut self, session: &Session) -> Result<(), String> {
            self.take_failure("before")?;
            self.calls.borrow_mut().push(Call::Before(session.tick()));
            Ok(())
        }
        fn committed(&mut self, session: &Session, order: &SessionOrder) -> Result<(), String> {
            self.take_failure("committed")?;
            // The session the sink sees has the order applied.
            assert_eq!(session.orders().last().map(|t| &t.order), Some(order));
            self.calls
                .borrow_mut()
                .push(Call::Committed(session.tick(), order.clone()));
            Ok(())
        }
        fn save(&mut self, session: &Session) -> Result<(), String> {
            self.take_failure("save")?;
            self.calls.borrow_mut().push(Call::Save(session.tick()));
            Ok(())
        }
    }

    type Calls = Rc<RefCell<Vec<Call>>>;
    type Failing = Rc<RefCell<Option<&'static str>>>;

    fn kept() -> (SessionHost, Calls, Failing) {
        let calls: Calls = Rc::default();
        let failing: Failing = Rc::default();
        let host = super::host().with_sink(Box::new(Recorder {
            calls: calls.clone(),
            failing: failing.clone(),
        }));
        (host, calls, failing)
    }

    #[test]
    fn each_order_is_kept_after_its_tick_and_before_it_is_the_session() {
        let (mut host, calls, _) = kept();
        let path = draw_between_stations(&mut host);
        key(&mut host, HostKey::Tool(Tool::Train), 3_000);
        host.advance(1);
        assert_eq!(host.buy("Mogul", &[]), Some(Ok(())));
        host.advance(2);
        host.save().expect("saved");
        assert_eq!(
            *calls.borrow(),
            vec![
                Call::Before(9),
                Call::Committed(9, SessionOrder::BuildTrackPath(path)),
                Call::Before(10),
                Call::Committed(
                    10,
                    SessionOrder::BuyTrain {
                        locomotive: "Mogul".to_string(),
                        cars: Vec::new(),
                    }
                ),
                Call::Save(12),
            ]
        );
    }

    #[test]
    fn an_order_the_session_refuses_is_not_kept() {
        let (mut host, calls, _) = kept();
        key(&mut host, HostKey::Tool(Tool::Track), 0);
        click(&mut host, pixel(A1), 100);
        click(&mut host, pixel(B0), 1_100);
        // The core refused the straight path: no order reached the sink.
        assert!(calls.borrow().is_empty());
    }

    #[test]
    fn an_order_that_cannot_be_kept_changes_nothing_and_can_be_drawn_again() {
        let (mut host, calls, failing) = kept();
        *failing.borrow_mut() = Some("committed");
        let path = draw_between_stations(&mut host);
        assert!(host.orders().is_empty(), "the session never held the order");
        assert!(host.session().network().paths().is_empty());
        let message = host.message().expect("a message");
        assert!(
            message.starts_with("Not saved: the committed failed"),
            "{message}"
        );
        assert!(calls
            .borrow()
            .iter()
            .all(|call| !matches!(call, Call::Committed(..))));
        // Same ticks passed; nothing else differs from a fresh session's.
        let mut fresh = attached();
        fresh.step_ticks(host.session().tick());
        assert_eq!(host.session().state_digest(), fresh.state_digest());

        // The sink recovers: the core is back in step, so the same drawing
        // is an order, and it is kept.
        let again = draw_between_stations(&mut host);
        assert_eq!(again.joins, path.joins);
        assert_eq!(host.orders().len(), 1);
        assert_eq!(host.message(), None);
        assert!(calls
            .borrow()
            .iter()
            .any(|call| matches!(call, Call::Committed(..))));
    }

    #[test]
    fn a_tick_that_cannot_be_made_durable_stops_the_order() {
        let (mut host, _, failing) = kept();
        *failing.borrow_mut() = Some("before");
        draw_between_stations(&mut host);
        assert!(host.orders().is_empty());
        let message = host.message().expect("a message");
        assert!(
            message.starts_with("Not saved: the before failed"),
            "{message}"
        );
    }

    #[test]
    fn a_failed_save_is_reported_and_retried() {
        let (mut host, calls, failing) = kept();
        host.advance(4);
        *failing.borrow_mut() = Some("save");
        assert_eq!(host.save(), Err("the save failed".to_string()));
        assert!(host.message().expect("message").starts_with("Not saved"));
        host.save().expect("the retry");
        assert_eq!(host.message(), None);
        assert_eq!(*calls.borrow(), vec![Call::Save(4)]);
    }

    #[test]
    fn a_failed_purchase_reports_failure_and_preserves_the_selection() {
        let (mut host, _, failing) = kept();
        host.select_tool(Tool::Train);
        host.pick_train(0);
        host.add_stop(5);
        *failing.borrow_mut() = Some("committed");

        let result = host.buy("Mogul", &[]);
        assert_eq!(
            result,
            Some(Err(ActionError::NotSaved(
                "the committed failed".to_owned()
            )))
        );
        assert!(host.orders().is_empty());
        assert_eq!(host.session().player_train_id(), 0);
        assert_eq!(host.core().train().picked(), Some(0));
        assert_eq!(host.core().train().stops(), &[5]);
        assert_eq!(
            host.message().as_deref(),
            Some("Not saved: the committed failed")
        );

        assert_eq!(host.buy("Mogul", &[]), Some(Ok(())));
        assert_eq!(host.orders().len(), 1);
        assert_eq!(host.core().train().picked(), Some(1));
    }

    #[test]
    fn a_failed_dispatch_reports_failure_and_keeps_the_schedule_for_retry() {
        let (mut host, _, failing) = kept();
        draw_between_stations(&mut host);
        host.select_tool(Tool::Train);
        host.pick_train(0);
        host.add_stop(0);
        host.add_stop(1);
        host.set_dwell(5);
        *failing.borrow_mut() = Some("before");

        let result = host.dispatch();
        assert_eq!(
            result,
            Some(Err(ActionError::NotSaved("the before failed".to_owned())))
        );
        assert_eq!(host.orders().len(), 1);
        assert_eq!(host.core().train().picked(), Some(0));
        assert_eq!(host.core().train().stops(), &[0, 1]);
        assert_eq!(host.core().train().dwell_ticks(), 5);
        assert_eq!(host.dispatch(), Some(Ok(())));
        assert_eq!(host.orders().len(), 2);
    }

    #[test]
    fn a_failed_undo_reports_failure_and_preserves_the_track_draft() {
        let (mut host, _, failing) = kept();
        draw_between_stations(&mut host);
        click(&mut host, pixel([1800.0, 1500.0]), 3100);
        let draft = host.core().track().draft().cloned().expect("a draft");
        *failing.borrow_mut() = Some("committed");

        let result = host.undo();
        assert_eq!(
            result,
            Err(ActionError::NotSaved("the committed failed".to_owned()))
        );
        assert_eq!(host.orders().len(), 1);
        assert_eq!(host.session().network().paths().len(), 1);
        assert_eq!(host.core().track().draft(), Some(&draft));
        assert_eq!(host.undo(), Ok(()));
        assert!(host.session().network().paths().is_empty());
    }
}

/// The Track tool's draft is drawn: after the first click and a move of the
/// pointer, a rubber band to the pointer is a path in the scene and changes
/// the frame; cancelling it
/// takes it away; the band is not a committed path.
#[test]
fn the_draft_is_drawn_as_a_rubber_band() {
    let paths = |host: &SessionHost| {
        host.scene()
            .items
            .iter()
            .filter(|item| matches!(item, client_core::scene::Item::PlayerTrack { .. }))
            .count()
    };
    let mut host = host();
    key(&mut host, HostKey::Tool(Tool::Track), 0);
    let plain = raster2d::frame_hash_hex(&host.frame().expect("drawable"));
    assert_eq!(paths(&host), 0, "no draft, no band");
    click(&mut host, pixel(A1), 100);

    // The pointer moves off to the first bend.
    host.poll(&Poll {
        pointer: pointer(Some(pixel(V)), false),
        keys: Vec::new(),
        t_ms: 500,
    });
    assert_eq!(paths(&host), 1);
    assert!(host.orders().is_empty(), "a draft is not an order");
    let banded = raster2d::frame_hash_hex(&host.frame().expect("drawable"));
    assert_ne!(plain, banded);

    key(&mut host, HostKey::Escape, 600);
    assert_eq!(paths(&host), 0);
    assert_eq!(
        raster2d::frame_hash_hex(&host.frame().expect("drawable")),
        plain
    );
}

/// The title line: the clock, the tool, the orders and the message.
#[test]
fn the_status_line_names_the_clock_the_tool_the_orders_and_the_message() {
    let mut host = host();
    draw_between_stations(&mut host);
    // The click that ended the path leaves a new draft at its end. The
    // pointer is still there, so there is no stretch to measure yet.
    assert_eq!(host.status(), "tick 9 month 0 | Track tool | 1 order(s)");
    key(&mut host, HostKey::Undo, 5_000);
    key(&mut host, HostKey::Undo, 6_000);
    let status = host.status();
    assert!(
        status.starts_with("tick 9 month 0 | Track tool | 2 order(s) | Refused: Undo("),
        "{status}"
    );
}

/// The grade bands of the draft (#227): the scene colours the rubber band by
/// its steepest segment's declared band and the title says the percentage,
/// so a refused slope is seen before the click. A cell is 92 units, so
/// `rise` per cell is a slope of `rise / 92`, and 16.976 % of that is shown.
#[test]
fn the_draft_shows_its_grade_band_and_percentage() {
    use client_core::scene::Item;
    use engine::track::GradeBand;
    for (rise, band, percent) in [
        (0.0_f32, GradeBand::Green, "0.0%"),
        (21.678, GradeBand::Yellow, "4.0%"),
        (43.355, GradeBand::Red, "8.0%"),
    ] {
        let mut host = SessionHost::new(
            session_graded(TrackSite::default(), 30.0, rise),
            SavedTrack::new(Vec::new()),
            view(),
            WIDTH,
            HEIGHT,
        );
        key(&mut host, HostKey::Tool(Tool::Track), 0);
        click(&mut host, pixel([1000.0, 1500.0]), 100);
        host.poll(&Poll {
            pointer: pointer(Some(pixel([1500.0, 1500.0])), false),
            keys: Vec::new(),
            t_ms: 500,
        });
        let drawn: Vec<GradeBand> = host
            .scene()
            .items
            .iter()
            .filter_map(|item| match item {
                Item::PlayerTrack { grades, .. } => Some(grades.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        assert_eq!(drawn, vec![band], "rise {rise}");
        let status = host.status();
        assert!(
            status.contains(&format!("draft grade {percent} ({band:?})")),
            "{status}"
        );
    }
}

#[test]
fn a_saved_station_is_drawn_once_and_blocks_crossing() {
    use client_core::scene::{BuildingKind, Item};
    use engine::site::{footprint, Extents, StationMark};
    use rt3_kit::buildings::BuildingMarker;
    let mark = StationMark {
        slot: 77,
        building_type: "VictorianStationMed".to_string(),
        centre: V,
        heading: 0.0,
        half_extent: Extents::declared().half_extent("VictorianStationMed"),
    };
    let name = b"VictorianStationMed\0";
    let marker = BuildingMarker {
        slot: mark.slot,
        fields: [name, b"", name],
        position: [1100.0, 0.0, 1150.0],
        rotation: [0.0; 3],
        flags: 0,
        nested: [name, name],
        nested_flag: 0,
        words: [0, 0],
    };
    let session = attached();
    let mut site = session.track_site().clone();
    site.footprints
        .extend(footprint(&marker, &Extents::declared()));
    let saved = SavedTrack::new(Vec::new()).with_stations(vec![mark]);
    let mut with = SessionHost::new(
        session.with_track_site(site).unwrap(),
        saved,
        view(),
        WIDTH,
        HEIGHT,
    );
    let mut without = host();
    let stations: Vec<_> = with
        .scene()
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Footprint {
                slot,
                kind: BuildingKind::Station,
                centre,
                ..
            } => Some((*slot, *centre)),
            _ => None,
        })
        .collect();
    assert_eq!(stations.len(), 1);
    assert_eq!(stations[0].0, 77);
    assert_eq!(
        with.scene()
            .items
            .iter()
            .filter(|item| matches!(item, Item::Footprint { slot: 77, .. }))
            .count(),
        1
    );
    assert_ne!(
        raster2d::frame_hash_hex(&with.frame().expect("drawable")),
        raster2d::frame_hash_hex(&without.frame().expect("drawable")),
        "the station changes the frame"
    );
    draw_between_stations(&mut without);
    assert_eq!(logged(&without).len(), 1);
    let path = draw_between_stations(&mut with);
    assert!(logged(&with).is_empty(), "{:?}", path.points);
}
