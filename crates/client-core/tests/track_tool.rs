//! Milestone 9 claim C2: input sequences through the client core give the
//! exact order list, and drafts are refused with named reasons (design
//! section 4, *End-to-end sequences* and the validation table). Every
//! refusal here is driven by input events and checks the draft and the
//! order list afterwards.

use client_core::input::{Button, InputEvent, Key, Mods};
use client_core::track::{
    BuildTrackPath, Contact, End, Footprint, Join, Outcome, Provenance, Refusal, SnapTarget,
    TargetKind, TrackTool, TrackWorld,
};
use client_core::view::ViewState;
use client_core::{ClientCore, OrderDraft, Tool, WorldPoint};

/// The synthetic scenario: stations A (0) and B (1) unattached, a house
/// between them, a saved chain 0 of pieces 10–13 (100 units apart), water
/// west of x = 200, a steep slope north of z = 2500, and a 10-unit bump at
/// x 1490–1520 near z = 400.
struct World {
    size: f64,
}

const A0: WorldPoint = [552.0, 1000.0];
const A1: WorldPoint = [648.0, 1000.0];
const B0: WorldPoint = [1552.0, 1000.0];
const B1: WorldPoint = [1648.0, 1000.0];
const V: WorldPoint = [1100.0, 1150.0];

/// The core's last refusal, which in these tests is the track tool's.
fn track_refusal(core: &ClientCore) -> Option<&Refusal> {
    match core.last_refusal() {
        None => None,
        Some(engine::session::Refusal::Track(refusal)) => Some(refusal),
        Some(other) => panic!("not a track refusal: {other:?}"),
    }
}

fn rectangle(centre: WorldPoint, half_x: f64, half_z: f64) -> Vec<WorldPoint> {
    vec![
        [centre[0] - half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] + half_z],
        [centre[0] - half_x, centre[1] + half_z],
    ]
}

fn station_point(at: WorldPoint, station: usize, point: u8) -> SnapTarget {
    SnapTarget {
        at,
        kind: TargetKind::StationPoint { station, point },
    }
}

fn piece(at: WorldPoint, piece: usize, chain: usize, end: bool) -> SnapTarget {
    SnapTarget {
        at,
        kind: if end {
            TargetKind::ChainEnd { piece, chain }
        } else {
            TargetKind::InteriorPiece { piece, chain }
        },
    }
}

impl TrackWorld for World {
    fn targets(&self) -> Vec<SnapTarget> {
        vec![
            station_point(A0, 0, 0),
            station_point(A1, 0, 1),
            station_point(B0, 1, 0),
            station_point(B1, 1, 1),
            piece([1000.0, 2000.0], 10, 0, true),
            piece([1100.0, 2000.0], 11, 0, false),
            piece([1200.0, 2000.0], 12, 0, false),
            piece([1300.0, 2000.0], 13, 0, true),
        ]
    }

    fn inside_map(&self, at: WorldPoint) -> bool {
        (0.0..=self.size).contains(&at[0]) && (0.0..=self.size).contains(&at[1])
    }

    fn is_water(&self, at: WorldPoint) -> bool {
        at[0] < 200.0
    }

    fn height(&self, at: WorldPoint) -> f64 {
        if at[1] > 2500.0 {
            (at[1] - 2500.0) * 0.5
        } else if (1490.0..1520.0).contains(&at[0]) && (300.0..500.0).contains(&at[1]) {
            10.0
        } else {
            0.0
        }
    }

    fn footprints(&self) -> Vec<Footprint> {
        let footprint = |slot, building_type: &str, provenance, polygon| Footprint {
            slot,
            building_type: building_type.to_string(),
            provenance,
            polygon,
        };
        vec![
            footprint(
                1,
                "VictorianStationSml",
                Provenance::Declared,
                rectangle([600.0, 1000.0], 40.0, 20.0),
            ),
            footprint(
                2,
                "VictorianStationSml",
                Provenance::Declared,
                rectangle([1600.0, 1000.0], 40.0, 20.0),
            ),
            footprint(
                9,
                "House",
                Provenance::Corroborated,
                rectangle([1100.0, 1000.0], 50.0, 50.0),
            ),
        ]
    }
}

const WORLD: World = World { size: 3000.0 };

fn core() -> ClientCore {
    let mut core = ClientCore::new(ViewState::new([1500.0, 1500.0], 1));
    core.select_tool(Tool::Track);
    core
}

/// A press and release at `at`, 40 ms apart, starting at `t`.
fn click_in(
    core: &mut ClientCore,
    world: &dyn TrackWorld,
    at: WorldPoint,
    t: u64,
) -> Option<Outcome> {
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

fn click(core: &mut ClientCore, at: WorldPoint, t: u64) -> Option<Outcome> {
    click_in(core, &WORLD, at, t)
}

fn key_in(core: &mut ClientCore, world: &dyn TrackWorld, key: Key) -> Option<Outcome> {
    core.input(
        InputEvent::Key {
            key,
            mods: Mods::default(),
        },
        world,
    )
}

fn key(core: &mut ClientCore, key: Key) -> Option<Outcome> {
    key_in(core, &WORLD, key)
}

/// Clicks each point one second apart (no double clicks).
fn clicks(
    core: &mut ClientCore,
    world: &dyn TrackWorld,
    points: &[WorldPoint],
    t0: u64,
) -> Vec<Option<Outcome>> {
    points
        .iter()
        .enumerate()
        .map(|(i, at)| click_in(core, world, *at, t0 + 1_000 * i as u64))
        .collect()
}

fn path(points: &[WorldPoint], joins: [Option<Join>; 2]) -> OrderDraft {
    OrderDraft::BuildTrackPath(BuildTrackPath {
        points: points.to_vec(),
        joins,
    })
}

fn draft_points(core: &ClientCore) -> Option<Vec<WorldPoint>> {
    core.track().draft().map(|draft| draft.points.clone())
}

/// Asserts a refusal that left the draft and the order list as they were.
fn assert_refused(
    core: &ClientCore,
    outcome: Option<Outcome>,
    expected: &Refusal,
    draft: Option<Vec<WorldPoint>>,
    orders: usize,
) {
    assert_eq!(outcome.as_ref(), Some(&Outcome::Refused(expected.clone())));
    assert_eq!(track_refusal(core), Some(expected));
    assert_eq!(draft_points(core), draft);
    assert_eq!(core.orders().len(), orders);
}

/// Asserts that a refusal was recorded and changed nothing; returns it so
/// that a payload with a computed value can be matched.
fn refused(
    core: &ClientCore,
    outcome: Option<Outcome>,
    draft: Option<Vec<WorldPoint>>,
    orders: usize,
) -> Refusal {
    let Some(Outcome::Refused(refusal)) = outcome else {
        panic!("expected a refusal, got {outcome:?}");
    };
    assert_eq!(track_refusal(core), Some(&refusal));
    assert_eq!(draft_points(core), draft);
    assert_eq!(core.orders().len(), orders);
    refusal
}

const STATION_A1: Join = Join::Station {
    station: 0,
    point: 1,
};
const STATION_B0: Join = Join::Station {
    station: 1,
    point: 0,
};

#[test]
fn the_synthetic_sequence_builds_one_path_between_the_stations() {
    let mut core = core();
    // Clicks a few units off the targets snap onto them.
    assert_eq!(click(&mut core, [A1[0] + 5.0, A1[1] - 3.0], 0), None);
    assert_eq!(click(&mut core, V, 1_000), None);
    let committed = click(&mut core, [B0[0] - 4.0, B0[1] + 6.0], 2_000);
    // The second click of the double click on B₀ is absorbed.
    assert_eq!(click(&mut core, [B0[0] - 4.0, B0[1] + 6.0], 2_200), None);

    // The bend at V is rounded, and the line still passes close to it.
    let line = engine::curve::round(&[A1, V, B0], None, None, &WORLD);
    assert!(
        line.len() > 5
            && line
                .windows(3)
                .all(|p| { engine::track::turn_degrees(p[0], p[1], p[2]) < 11.0 })
    );
    let near = |at: &WorldPoint| (at[0] - V[0]).hypot(at[1] - V[1]) < 20.0;
    assert!(line.iter().any(near));
    let expected = path(&line, [Some(STATION_A1), Some(STATION_B0)]);
    let OrderDraft::BuildTrackPath(built) = &expected else {
        panic!("a track path");
    };
    assert_eq!(committed, Some(Outcome::Order(built.clone())));
    assert_eq!(core.orders(), [expected]);
    assert_eq!(track_refusal(&core), None);

    // The end, a station point, is still the chain's end: the next start.
    let draft = core.track().draft().expect("drafting from the end");
    assert_eq!(draft.points, [B0]);
    assert_eq!(
        draft.start,
        End::Join(Join::CommittedEnd { path: 0, end: 1 })
    );
    // After Esc, a fresh click on B₀ starts from the same chain end.
    key(&mut core, Key::Escape);
    click(&mut core, B0, 5_000);
    let draft = core.track().draft().expect("a fresh start at B₀");
    assert_eq!(
        draft.start,
        End::Join(Join::CommittedEnd { path: 0, end: 1 })
    );
}

#[test]
fn a_free_end_becomes_the_next_start() {
    let v2 = [1400.0, 1250.0];
    let mut core = core();
    clicks(&mut core, &WORLD, &[A1, V, v2], 0);
    assert!(matches!(
        key(&mut core, Key::Enter),
        Some(Outcome::Order(_))
    ));
    let draft = core.track().draft().expect("drafting from the end");
    assert_eq!(draft.points, [v2]);
    assert_eq!(
        draft.start,
        End::Join(Join::CommittedEnd { path: 0, end: 1 })
    );
}

#[test]
fn a_path_with_no_snapped_end_is_refused_and_appends_nothing() {
    let mut core = core();
    clicks(&mut core, &WORLD, &[[1000.0, 600.0], [1300.0, 620.0]], 0);
    assert_eq!(click(&mut core, [1600.0, 640.0], 2_000), None);
    let outcome = click(&mut core, [1600.0, 640.0], 2_200);
    assert_refused(
        &core,
        outcome,
        &Refusal::Unconnected,
        Some(vec![[1000.0, 600.0], [1300.0, 620.0], [1600.0, 640.0]]),
        0,
    );
}

#[test]
fn a_double_click_away_from_targets_commits_and_enter_then_commits_nothing() {
    let mut core = core();
    let v2 = [1400.0, 1250.0];
    clicks(&mut core, &WORLD, &[A1, V], 0);
    assert_eq!(click(&mut core, v2, 2_000), None);
    let outcome = click(&mut core, v2, 2_200);
    assert!(matches!(outcome, Some(Outcome::Order(_))), "{outcome:?}");
    assert_eq!(key(&mut core, Key::Enter), None);
    assert_eq!(
        core.orders(),
        [path(&[A1, V, v2], [Some(STATION_A1), None])]
    );
}

#[test]
fn enter_and_the_commit_button_commit_the_draft() {
    let v2 = [1400.0, 1250.0];
    let mut core = core();
    clicks(&mut core, &WORLD, &[A1, V, v2], 0);
    assert!(matches!(
        key(&mut core, Key::Enter),
        Some(Outcome::Order(_))
    ));

    let mut button = self::core();
    clicks(&mut button, &WORLD, &[A1, V, v2], 0);
    assert!(matches!(button.commit(&WORLD), Some(Outcome::Order(_))));
    assert_eq!(button.orders(), core.orders());
}

#[test]
fn escape_and_leaving_the_tool_drop_the_draft() {
    let mut core = core();
    clicks(&mut core, &WORLD, &[A1, V], 0);
    assert_eq!(key(&mut core, Key::Escape), None);
    assert!(core.track().draft().is_none());

    let mut core = self::core();
    clicks(&mut core, &WORLD, &[A1, V], 0);
    core.select_tool(Tool::Select);
    assert!(core.track().draft().is_none());
    // In Select, clicks produce no orders.
    click(&mut core, A1, 5_000);
    assert!(core.orders().is_empty());
}

#[test]
fn a_click_right_after_cancelling_starts_afresh() {
    for cancel in [
        InputEvent::Key {
            key: Key::Escape,
            mods: Mods::default(),
        },
        InputEvent::Cancel,
    ] {
        let mut core = core();
        click(&mut core, A1, 0);
        core.input(cancel, &WORLD);
        // Within 400 ms of the first click: still a new start, not Click{2}.
        click(&mut core, A1, 100);
        assert_eq!(draft_points(&core), Some(vec![A1]), "{cancel:?}");
    }
    // A right click cancels and forgets the last click too.
    let mut core = core();
    click(&mut core, A1, 0);
    core.input(
        InputEvent::PointerDown {
            id: 1,
            world: A1,
            button: Button::Secondary,
            t_ms: 60,
        },
        &WORLD,
    );
    core.input(
        InputEvent::PointerUp {
            id: 1,
            world: A1,
            t_ms: 80,
        },
        &WORLD,
    );
    assert!(core.track().draft().is_none());
    click(&mut core, A1, 120);
    assert_eq!(draft_points(&core), Some(vec![A1]));
    // A press interrupted by Esc does not click on release.
    let mut core = self::core();
    core.input(
        InputEvent::PointerDown {
            id: 1,
            world: A1,
            button: Button::Primary,
            t_ms: 0,
        },
        &WORLD,
    );
    key(&mut core, Key::Escape);
    core.input(
        InputEvent::PointerUp {
            id: 1,
            world: A1,
            t_ms: 30,
        },
        &WORLD,
    );
    assert!(core.track().draft().is_none());
}

#[test]
fn invalid_starts_are_refused_and_leave_the_tool_idle() {
    let mut core = core();
    let outcome = click(&mut core, [-10.0, 600.0], 0);
    assert_refused(&core, outcome, &Refusal::OutsideMap { point: 0 }, None, 0);
    let outcome = click(&mut core, [150.0, 600.0], 1_000);
    assert_refused(&core, outcome, &Refusal::InWater { point: 0 }, None, 0);
    // A valid click afterwards starts normally.
    click(&mut core, A1, 2_000);
    assert_eq!(draft_points(&core), Some(vec![A1]));
}

#[test]
fn each_rule_refuses_a_click_or_commit_by_name() {
    // An end in water (an intermediate vertex there is allowed).
    let mut core = core();
    clicks(&mut core, &WORLD, &[[300.0, 600.0]], 0);
    assert_eq!(click(&mut core, [150.0, 620.0], 1_000), None);
    let outcome = click(&mut core, [150.0, 620.0], 1_200);
    assert_refused(
        &core,
        outcome,
        &Refusal::InWater { point: 1 },
        Some(vec![[300.0, 600.0], [150.0, 620.0]]),
        0,
    );

    // Through the house, with its slot, type and provenance.
    let mut core = self::core();
    let outcome = clicks(&mut core, &WORLD, &[A1, B0], 0).pop().unwrap();
    assert_refused(
        &core,
        outcome,
        &Refusal::CrossesFootprint {
            slot: 9,
            building_type: "House".to_string(),
            provenance: Provenance::Corroborated,
            segment: 0,
        },
        Some(vec![A1]),
        0,
    );

    // A steep interval between flat ends (the bump at x 1490–1520) is no
    // longer refused (milestone 10, claim C6): the draft takes it, and its
    // grade is measured, and banded yellow: it is shown as 5.7 %.
    let mut core = self::core();
    let outcomes = clicks(&mut core, &WORLD, &[[1400.0, 400.0], [1700.0, 400.0]], 0);
    assert!(outcomes.iter().all(Option::is_none), "{outcomes:?}");
    assert_eq!(track_refusal(&core), None);
    assert_eq!(
        draft_points(&core),
        Some(vec![[1400.0, 400.0], [1700.0, 400.0]])
    );
    let grade = engine::track::steepest_grade([1400.0, 400.0], [1700.0, 400.0], &WORLD);
    assert!((grade - 1.0 / 3.0).abs() < 1e-9, "{grade}");
    assert_eq!(
        engine::track::grade_band(grade),
        engine::track::GradeBand::Yellow
    );

    // A sharp bend is refused at its click; the draft keeps its bends.
    let mut core = self::core();
    let outcome = clicks(&mut core, &WORLD, &[A1, V, [900.0, 1300.0]], 0)
        .pop()
        .unwrap();
    let refusal = refused(&core, outcome, Some(vec![A1, V]), 0);
    // Turn at V between A₁→V (452, 150) and V→(900, 1300) (−200, 150).
    let expected = 97_800f64.atan2(-67_900.0).to_degrees();
    assert!(
        matches!(refusal, Refusal::TooSharp { vertex: 1, degrees } if (degrees - expected).abs() < 1e-9),
        "{refusal:?}"
    );

    // Too short, at the commit.
    let mut core = self::core();
    clicks(&mut core, &WORLD, &[[1000.0, 600.0], [1001.0, 600.0]], 0);
    let outcome = key(&mut core, Key::Enter);
    assert_refused(
        &core,
        outcome,
        &Refusal::TooShort { length: 1.0 },
        Some(vec![[1000.0, 600.0], [1001.0, 600.0]]),
        0,
    );

    // Too long, at the click that makes it so.
    let wide = World { size: 200_000.0 };
    let mut core = self::core();
    let outcome = clicks(&mut core, &wide, &[[1000.0, 600.0], [102_000.0, 600.0]], 0)
        .pop()
        .unwrap();
    assert_refused(
        &core,
        outcome,
        &Refusal::TooLong { length: 101_000.0 },
        Some(vec![[1000.0, 600.0]]),
        0,
    );

    // A circle that comes back to its start overlaps itself at that click.
    let mut core = self::core();
    let mut circle: Vec<WorldPoint> = (0..9)
        .map(|i| {
            let a = (40.0 * i as f64).to_radians();
            [1500.0 + 300.0 * a.cos(), 1700.0 + 300.0 * a.sin()]
        })
        .collect();
    circle.push(circle[0]);
    let outcome = clicks(&mut core, &WORLD, &circle, 0).pop().unwrap();
    assert_refused(
        &core,
        outcome,
        &Refusal::SelfOverlap { segments: [0, 8] },
        Some(circle[..9].to_vec()),
        0,
    );
}

#[test]
fn the_snap_radius_is_in_pixels() {
    // At Z1 a pixel is 11.5 world units: 16 px is 184 units, so a click 100
    // units from A₁ snaps.
    let mut core = core();
    core.input(
        InputEvent::Zoom {
            steps: -1,
            anchor_world: A1,
        },
        &WORLD,
    );
    click(&mut core, [A1[0], A1[1] + 100.0], 0);
    assert_eq!(draft_points(&core), Some(vec![A1]));
    // At Z3 a pixel is 1.4375 units: 16 px is 23 units, so 30 units is free.
    let mut core = self::core();
    core.input(
        InputEvent::Zoom {
            steps: 1,
            anchor_world: A1,
        },
        &WORLD,
    );
    click(&mut core, [A1[0], A1[1] + 30.0], 0);
    assert_eq!(draft_points(&core), Some(vec![[A1[0], A1[1] + 30.0]]));
    assert_eq!(core.track().draft().unwrap().start, End::Free);
}

#[test]
fn legal_targets_win_over_nearer_interior_pieces() {
    // At Z1 both chain end 10 (80 away) and interior piece 11 (20 away)
    // are in range; the end wins.
    let mut core = core();
    core.input(
        InputEvent::Zoom {
            steps: -1,
            anchor_world: [1000.0, 2000.0],
        },
        &WORLD,
    );
    click(&mut core, [1080.0, 2000.0], 0);
    assert_eq!(
        core.track().draft().unwrap().start,
        End::Join(Join::ChainEnd {
            piece: 10,
            chain: 0
        })
    );
}

#[test]
fn junctions_are_refused_and_unconnected_comes_first() {
    let interior = Refusal::JunctionUnsupported {
        contact: Contact::Piece {
            piece: 11,
            chain: 0,
        },
    };
    // A start on an interior piece can never be valid.
    let mut core = core();
    let outcome = click(&mut core, [1100.0, 2000.0], 0);
    assert_refused(&core, outcome, &interior, None, 0);
    // A joined start ending on an interior piece.
    let mut core = self::core();
    let outcome = clicks(&mut core, &WORLD, &[A1, [1100.0, 2000.0]], 0)
        .pop()
        .unwrap();
    assert_refused(&core, outcome, &interior, Some(vec![A1]), 0);
    // A free start ending on an interior piece: Unconnected, by the table.
    let mut core = self::core();
    let outcome = clicks(&mut core, &WORLD, &[[1100.0, 1700.0], [1100.0, 2000.0]], 0)
        .pop()
        .unwrap();
    assert_refused(
        &core,
        outcome,
        &Refusal::Unconnected,
        Some(vec![[1100.0, 1700.0]]),
        0,
    );
}

#[test]
fn a_double_click_on_a_target_yields_one_outcome_even_when_refused() {
    let mut core = core();
    clicks(&mut core, &WORLD, &[A1, [1000.0, 1800.0]], 0);
    // The first click on interior piece 11 is refused; the second click of
    // the pair is absorbed, so the draft is not committed as it stands.
    let refused = Refusal::JunctionUnsupported {
        contact: Contact::Piece {
            piece: 11,
            chain: 0,
        },
    };
    assert_eq!(
        click(&mut core, [1100.0, 2000.0], 2_000),
        Some(Outcome::Refused(refused.clone()))
    );
    assert_eq!(click(&mut core, [1100.0, 2000.0], 2_200), None);
    assert_eq!(track_refusal(&core), Some(&refused));
    assert_eq!(draft_points(&core), Some(vec![A1, [1000.0, 1800.0]]));
    assert!(core.orders().is_empty());
}

#[test]
fn extending_a_chain_end_makes_it_an_interior_contact() {
    let mut core = core();
    let outcome = clicks(&mut core, &WORLD, &[[1000.0, 1650.0], [1000.0, 2000.0]], 0)
        .pop()
        .unwrap();
    assert!(matches!(outcome, Some(Outcome::Order(_))), "{outcome:?}");
    assert_eq!(
        core.orders(),
        [path(
            &[[1000.0, 1650.0], [1000.0, 2000.0]],
            [
                None,
                Some(Join::ChainEnd {
                    piece: 10,
                    chain: 0
                })
            ]
        )]
    );
    // The end becomes the next start, on an interior contact now: a commit
    // from it to a target is a junction.
    let piece_10 = Contact::Piece {
        piece: 10,
        chain: 0,
    };
    let draft = core.track().draft().expect("drafting from the end");
    assert_eq!(draft.start, End::Interior(piece_10));
    let outcome = click(&mut core, A1, 3_000);
    assert_refused(
        &core,
        outcome,
        &Refusal::JunctionUnsupported { contact: piece_10 },
        Some(vec![[1000.0, 2000.0]]),
        1,
    );
    key(&mut core, Key::Escape);
    let outcome = click(&mut core, [1000.0, 2000.0], 5_000);
    assert_refused(
        &core,
        outcome,
        &Refusal::JunctionUnsupported {
            contact: Contact::Piece {
                piece: 10,
                chain: 0,
            },
        },
        None,
        1,
    );
}

#[test]
fn a_branch_leaves_from_a_continued_path_end() {
    let mut core = core();
    clicks(&mut core, &WORLD, &[A1, V], 0);
    assert!(matches!(
        key(&mut core, Key::Enter),
        Some(Outcome::Order(_))
    ));
    click(&mut core, [1400.0, 1300.0], 3_000);
    assert!(matches!(
        key(&mut core, Key::Enter),
        Some(Outcome::Order(_))
    ));
    // The second path runs on from the first without a corner.
    let OrderDraft::BuildTrackPath(second) = &core.orders()[1] else {
        panic!("a path");
    };
    assert_eq!(
        second.joins,
        [Some(Join::CommittedEnd { path: 0, end: 1 }), None]
    );
    assert_eq!(second.points.first(), Some(&V));
    assert_eq!(second.points.last(), Some(&[1400.0, 1300.0]));
    assert!(engine::track::turn_degrees(A1, V, second.points[1]) < 11.0);
    key(&mut core, Key::Escape);
    // V is now inside the network: a new path aimed at it branches there,
    // along the line.
    let outcome = clicks(&mut core, &WORLD, &[B0, V], 10_000).pop().unwrap();
    let Some(Outcome::Order(third)) = outcome else {
        panic!("a branch: {outcome:?}");
    };
    assert_eq!(third.joins[1], Some(Join::Branch { path: 0 }));
    assert_eq!(third.points.last(), Some(&V));
    // The next draft goes on from there, as another branch.
    assert_eq!(
        core.track().draft().unwrap().start,
        End::Join(Join::Branch { path: 0 })
    );
}

#[test]
fn a_station_point_reached_through_the_station_is_refused() {
    let mut core = core();
    // V → B₁ passes through station B's footprint to its far point.
    let outcome = clicks(&mut core, &WORLD, &[A1, V, B1], 0).pop().unwrap();
    assert_refused(
        &core,
        outcome,
        &Refusal::CrossesFootprint {
            slot: 2,
            building_type: "VictorianStationSml".to_string(),
            provenance: Provenance::Declared,
            segment: 1,
        },
        Some(vec![A1, V]),
        0,
    );
}

#[test]
fn the_rubber_band_previews_the_first_refusal() {
    let mut core = core();
    click(&mut core, A1, 0);
    let px = core.view().world_per_px();
    assert_eq!(
        core.track().preview([150.0, 1000.0], &WORLD, px),
        Some(Refusal::InWater { point: 1 })
    );
    assert!(matches!(
        core.track().preview(B0, &WORLD, px),
        Some(Refusal::CrossesFootprint { slot: 9, .. })
    ));
    assert_eq!(core.track().preview(V, &WORLD, px), None);
}

#[test]
fn a_point_inside_a_committed_path_takes_a_branch() {
    let v2 = [1400.0, 1250.0];
    for target in [V, [1250.0, 1200.0]] {
        let mut core = core();
        clicks(&mut core, &WORLD, &[A1, V, v2], 0);
        assert!(matches!(
            key(&mut core, Key::Enter),
            Some(Outcome::Order(_))
        ));
        key(&mut core, Key::Escape);
        click(&mut core, B0, 5_000);
        let px = core.view().world_per_px();
        assert_eq!(core.track().preview(target, &WORLD, px), None);
        let outcome = click(&mut core, target, 6_000);
        let Some(Outcome::Order(branch)) = outcome else {
            panic!("a branch: {outcome:?}");
        };
        assert_eq!(branch.joins[1], Some(Join::Branch { path: 0 }));
        let at = *branch.points.last().unwrap();
        assert!(core.track().network().paths()[0].contains(&at));
    }
}

#[test]
fn the_second_click_of_a_refused_bend_is_absorbed() {
    let mut core = core();
    clicks(&mut core, &WORLD, &[A1, V], 0);
    let sharp = [900.0, 1300.0];
    let first = click(&mut core, sharp, 2_000);
    let refusal = refused(&core, first, Some(vec![A1, V]), 0);
    assert!(matches!(refusal, Refusal::TooSharp { .. }));
    assert_eq!(click(&mut core, sharp, 2_200), None);
    assert_eq!(track_refusal(&core), Some(&refusal));
    assert!(core.orders().is_empty());
}

#[test]
fn enter_between_a_refused_snap_and_its_second_click_keeps_the_absorption() {
    let mut core = core();
    clicks(&mut core, &WORLD, &[[260.0, 600.0], [350.0, 600.0]], 0);
    let first = click(&mut core, A1, 2_000);
    assert!(matches!(
        first,
        Some(Outcome::Refused(Refusal::CrossesFootprint { slot: 1, .. }))
    ));
    assert_eq!(
        key(&mut core, Key::Enter),
        Some(Outcome::Refused(Refusal::Unconnected))
    );
    assert_eq!(click(&mut core, A1, 2_200), None);
    assert_eq!(track_refusal(&core), Some(&Refusal::Unconnected));
}

#[test]
fn a_repeated_click_on_the_last_vertex_adds_nothing() {
    let v2 = [1400.0, 1250.0];
    let mut core = core();
    clicks(&mut core, &WORLD, &[A1, V, V, v2], 0);
    assert_eq!(draft_points(&core), Some(vec![A1, V, v2]));
}

#[test]
fn changing_tool_forgets_the_pending_click() {
    // A click in Select followed at once by one in Track is a first click.
    let mut core = core();
    core.select_tool(Tool::Select);
    click(&mut core, A1, 0);
    core.select_tool(Tool::Track);
    click(&mut core, A1, 200);
    assert_eq!(draft_points(&core), Some(vec![A1]));
    // A press begun in Select does not click in Track.
    let mut core = self::core();
    core.select_tool(Tool::Select);
    core.input(
        InputEvent::PointerDown {
            id: 1,
            world: A1,
            button: Button::Primary,
            t_ms: 0,
        },
        &WORLD,
    );
    core.select_tool(Tool::Track);
    core.input(
        InputEvent::PointerUp {
            id: 1,
            world: A1,
            t_ms: 40,
        },
        &WORLD,
    );
    assert!(core.track().draft().is_none());
}

#[test]
fn a_pan_or_zoom_between_two_clicks_is_no_double_click() {
    let views = [
        InputEvent::Pan {
            dx_world: 100.0,
            dz_world: 0.0,
        },
        InputEvent::Zoom {
            steps: 1,
            anchor_world: [1500.0, 1500.0],
        },
    ];
    for view in views {
        let mut core = core();
        clicks(&mut core, &WORLD, &[A1, V], 0);
        core.input(view, &WORLD);
        // 200 ms after the last release, at the same world point.
        assert_eq!(click(&mut core, V, 1_200), None, "{view:?}");
        assert!(core.orders().is_empty(), "{view:?}");
        assert_eq!(draft_points(&core), Some(vec![A1, V]), "{view:?}");
    }
    // A press that spans a pan is a drag, not a click.
    let mut core = core();
    core.input(
        InputEvent::PointerDown {
            id: 1,
            world: A1,
            button: Button::Primary,
            t_ms: 0,
        },
        &WORLD,
    );
    core.input(views[0], &WORLD);
    core.input(
        InputEvent::PointerUp {
            id: 1,
            world: A1,
            t_ms: 40,
        },
        &WORLD,
    );
    assert!(core.track().draft().is_none());
}

/// `WORLD` with a 30-unit rise between x 230 and 260, on the way into the
/// water west of x 200.
struct WetSlope;

impl TrackWorld for WetSlope {
    fn targets(&self) -> Vec<SnapTarget> {
        WORLD.targets()
    }
    fn inside_map(&self, at: WorldPoint) -> bool {
        WORLD.inside_map(at)
    }
    fn is_water(&self, at: WorldPoint) -> bool {
        WORLD.is_water(at)
    }
    fn height(&self, at: WorldPoint) -> f64 {
        if at[0] < 245.0 {
            30.0
        } else {
            0.0
        }
    }
    fn footprints(&self) -> Vec<Footprint> {
        WORLD.footprints()
    }
}

#[test]
fn a_wet_end_is_named_by_the_preview_and_refused_at_the_commit() {
    let world = WetSlope;
    let mut core = core();
    let px = core.view().world_per_px();
    clicks(&mut core, &world, &[[300.0, 600.0]], 0);
    let wet = [150.0, 600.0];
    // The end in water is the rule a commit judges (the prefix rules while
    // laying leave it, as they leave the length): the preview names it, the
    // click adds the vertex (no grade rule stands before it any more:
    // milestone 10, claim C6), and the commit is refused for it.
    let expected = Refusal::InWater { point: 1 };
    assert_eq!(
        core.track().preview(wet, &world, px),
        Some(expected.clone())
    );
    assert_eq!(click_in(&mut core, &world, wet, 1_000), None);
    assert_eq!(draft_points(&core), Some(vec![[300.0, 600.0], wet]));
    let committed = core.commit(&world);
    assert_eq!(committed, Some(Outcome::Refused(expected.clone())));
    assert_eq!(track_refusal(&core), Some(&expected));
    assert!(core.orders().is_empty());
}

/// `WORLD` with water across the way north of station A, z 1400 to 1700, in `year`: a lake,
/// or a river.
struct Across {
    year: u32,
    lake: bool,
}

impl TrackWorld for Across {
    fn targets(&self) -> Vec<SnapTarget> {
        WORLD.targets()
    }
    fn inside_map(&self, at: WorldPoint) -> bool {
        WORLD.inside_map(at)
    }
    fn is_water(&self, at: WorldPoint) -> bool {
        (1400.0..1700.0).contains(&at[1])
    }
    fn height(&self, _: WorldPoint) -> f64 {
        0.0
    }
    fn footprints(&self) -> Vec<Footprint> {
        WORLD.footprints()
    }
    fn bridge_year(&self) -> Option<u32> {
        Some(self.year)
    }
    fn is_open_water(&self, _: WorldPoint) -> bool {
        self.lake
    }
}

/// As played in the original (`docs/evidence/water-track-played-v1.md`).
#[test]
fn a_drag_ends_at_the_shore_that_it_cannot_leave() {
    let far = [700.0, 1900.0];
    let mid = [700.0, 1550.0];
    // In which year, over a lake or not, let go where, and whether it gets there.
    for (year, lake, to, whole) in [
        (1850, false, far, true),
        (1850, false, mid, false),
        (1850, true, far, false),
        (1850, true, mid, false),
        (1895, true, far, true),
        (1895, true, mid, false),
    ] {
        let case = format!("{year}, a lake {lake}, to {to:?}");
        let world = Across { year, lake };
        let mut core = core();
        let px = core.view().world_per_px();
        assert!(core.lay_from(A1, &world), "{case}");
        let (at, _) = core.track().reach(to, &world, px);
        assert_eq!(core.track().preview(to, &world, px), None, "{case}");
        let shown = core.track().laid(at, End::Free, &world);
        let Some(Outcome::Order(path)) = core.lay_to(to, &world) else {
            panic!("{case}: {:?}", core.last_refusal());
        };
        assert_eq!(path.points, shown, "{case}");
        let end = *path.points.last().unwrap();
        if whole {
            assert_eq!(end, to, "{case}");
        } else {
            assert!((1390.0..1400.0).contains(&end[1]), "{case}: {end:?}");
        }
    }
    // One that begins in the water lays nothing.
    let mut core = core();
    let world = Across {
        year: 1896,
        lake: true,
    };
    assert!(!core.lay_from(mid, &world));
}

/// Two saved chains on flat open ground: chain 0 with ends 0 and 1, chain 1
/// with ends 2 and 3.
struct TwoChains;

impl TrackWorld for TwoChains {
    fn targets(&self) -> Vec<SnapTarget> {
        vec![
            piece([1000.0, 1000.0], 0, 0, true),
            piece([1000.0, 1200.0], 1, 0, true),
            piece([2000.0, 1000.0], 2, 1, true),
            piece([2000.0, 1200.0], 3, 1, true),
        ]
    }
    fn inside_map(&self, at: WorldPoint) -> bool {
        (0.0..=3000.0).contains(&at[0]) && (0.0..=3000.0).contains(&at[1])
    }
    fn is_water(&self, _: WorldPoint) -> bool {
        false
    }
    fn height(&self, _: WorldPoint) -> f64 {
        0.0
    }
    fn footprints(&self) -> Vec<Footprint> {
        Vec::new()
    }
}

#[test]
fn two_chains_joined_by_clicks_can_be_closed_into_a_loop() {
    let world = TwoChains;
    let mut core = core();
    // Extend each chain north with a free end.
    for (x, t) in [(1000.0, 0), (2000.0, 10_000)] {
        clicks(&mut core, &world, &[[x, 1200.0], [x, 1500.0]], t);
        assert!(matches!(
            key_in(&mut core, &world, Key::Enter),
            Some(Outcome::Order(_))
        ));
        key_in(&mut core, &world, Key::Escape);
    }
    // Join the two free ends: the chains become one.
    let joined = clicks(
        &mut core,
        &world,
        &[[1000.0, 1500.0], [2000.0, 1500.0]],
        20_000,
    )
    .pop()
    .unwrap();
    assert!(matches!(joined, Some(Outcome::Order(_))), "{joined:?}");
    // Its end joined path 1's end: the next draft branches off there.
    assert_eq!(
        core.track().draft().unwrap().start,
        End::Join(Join::Branch { path: 1 })
    );
    key_in(&mut core, &world, Key::Escape);
    // Joining the remaining ends closes a loop.
    let outcome = clicks(
        &mut core,
        &world,
        &[[1000.0, 1000.0], [1500.0, 1000.0], [2000.0, 1000.0]],
        30_000,
    )
    .pop()
    .unwrap();
    assert!(matches!(outcome, Some(Outcome::Order(_))), "{outcome:?}");
}

#[test]
fn validate_refuses_a_station_joined_to_itself_and_short_input() {
    let tool = TrackTool::default();
    let points = [[1000.0, 600.0], [1100.0, 600.0]];
    let chain_end = |piece| End::Join(Join::ChainEnd { piece, chain: 0 });
    assert_eq!(
        tool.validate(&points, [chain_end(10), chain_end(13)], &WORLD),
        Ok(())
    );
    assert_eq!(
        tool.validate(
            &points,
            [
                End::Join(Join::Station {
                    station: 0,
                    point: 0
                }),
                End::Join(STATION_A1)
            ],
            &WORLD
        ),
        Err(Refusal::LoopUnsupported)
    );
    assert_eq!(
        tool.validate(&[], [End::Free, End::Free], &WORLD),
        Err(Refusal::TooShort { length: 0.0 })
    );
}

#[test]
fn the_core_depends_on_no_graphics_or_window_crate() {
    // C2's check is `cargo tree -p client-core` (recorded in
    // docs/evidence/client-core-v1.md); this pins the manifest it reads.
    // Both are workspace crates; rt3-kit (the formats) is direct since C4
    // slice 2, for the saved pieces' corners (#189).
    let manifest = include_str!("../Cargo.toml");
    let dependencies: Vec<&str> = manifest
        .split("[dependencies]")
        .nth(1)
        .unwrap()
        .split("\n[")
        .next()
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split('=').next().unwrap().trim())
        .collect();
    assert_eq!(dependencies, ["engine", "rt3-kit"]);
}
