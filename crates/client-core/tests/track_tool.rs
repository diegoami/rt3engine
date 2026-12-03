//! Milestone 9 claim C2: input sequences through the client core give the
//! exact order list, and drafts are refused with named reasons (design
//! section 4, *End-to-end sequences* and the validation table).

use client_core::input::{Button, InputEvent, Key, Mods};
use client_core::track::{
    BuildTrackPath, End, Footprint, Join, Outcome, Provenance, Refusal, SnapTarget, TargetKind,
    TrackTool, TrackWorld,
};
use client_core::view::ViewState;
use client_core::{ClientCore, OrderDraft, Tool, WorldPoint};

/// The synthetic scenario: stations A (0) and B (1) unattached, a house
/// between them, a saved chain 0 of pieces 10–13, water west of x = 200 and
/// a steep slope north of z = 2500.
struct World {
    size: f64,
}

const A0: WorldPoint = [552.0, 1000.0];
const A1: WorldPoint = [648.0, 1000.0];
const B0: WorldPoint = [1552.0, 1000.0];
const B1: WorldPoint = [1648.0, 1000.0];
const V: WorldPoint = [1100.0, 1150.0];

fn rectangle(centre: WorldPoint, half_x: f64, half_z: f64) -> Vec<WorldPoint> {
    vec![
        [centre[0] - half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] + half_z],
        [centre[0] - half_x, centre[1] + half_z],
    ]
}

impl TrackWorld for World {
    fn targets(&self) -> Vec<SnapTarget> {
        let station = |at, station, point| SnapTarget {
            at,
            kind: TargetKind::StationPoint { station, point },
        };
        let piece = |x: f64, piece, end: bool| SnapTarget {
            at: [x, 2000.0],
            kind: if end {
                TargetKind::ChainEnd { piece, chain: 0 }
            } else {
                TargetKind::InteriorPiece { piece, chain: 0 }
            },
        };
        vec![
            station(A0, 0, 0),
            station(A1, 0, 1),
            station(B0, 1, 0),
            station(B1, 1, 1),
            piece(1000.0, 10, true),
            piece(1030.0, 11, false),
            piece(1060.0, 12, false),
            piece(1090.0, 13, true),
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
        } else {
            0.0
        }
    }

    fn footprints(&self) -> Vec<Footprint> {
        let footprint = |slot, building_type: &str, polygon| Footprint {
            slot,
            building_type: building_type.to_string(),
            provenance: Provenance::Declared,
            polygon,
        };
        vec![
            footprint(
                1,
                "VictorianStationSml",
                rectangle([600.0, 1000.0], 40.0, 20.0),
            ),
            footprint(
                2,
                "VictorianStationSml",
                rectangle([1600.0, 1000.0], 40.0, 20.0),
            ),
            footprint(9, "House", rectangle([1100.0, 1000.0], 50.0, 50.0)),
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
fn click(core: &mut ClientCore, at: WorldPoint, t: u64) -> Option<Outcome> {
    let down = InputEvent::PointerDown {
        id: 1,
        world: at,
        button: Button::Primary,
        t_ms: t,
    };
    assert_eq!(core.input(down, &WORLD), None);
    core.input(
        InputEvent::PointerUp {
            id: 1,
            world: at,
            t_ms: t + 40,
        },
        &WORLD,
    )
}

fn key(core: &mut ClientCore, key: Key) -> Option<Outcome> {
    core.input(
        InputEvent::Key {
            key,
            mods: Mods::default(),
        },
        &WORLD,
    )
}

fn path(points: &[WorldPoint], joins: [Option<Join>; 2]) -> OrderDraft {
    OrderDraft::BuildTrackPath(BuildTrackPath {
        points: points.to_vec(),
        joins,
    })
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

    let expected = path(&[A1, V, B0], [Some(STATION_A1), Some(STATION_B0)]);
    let OrderDraft::BuildTrackPath(built) = &expected;
    assert_eq!(committed, Some(Outcome::Order(built.clone())));
    assert_eq!(core.orders(), [expected]);
    assert_eq!(core.last_refusal(), None);

    // The end becomes the next start.
    let draft = core.track().draft().expect("drafting from the end");
    assert_eq!(draft.points, [B0]);
    assert_eq!(
        draft.start,
        End::Join(Join::CommittedEnd { path: 0, end: 1 })
    );
}

#[test]
fn a_path_with_no_snapped_end_is_refused_and_appends_nothing() {
    let mut core = core();
    click(&mut core, [1000.0, 600.0], 0);
    click(&mut core, [1300.0, 620.0], 1_000);
    assert_eq!(click(&mut core, [1600.0, 640.0], 2_000), None);
    assert_eq!(
        click(&mut core, [1600.0, 640.0], 2_200),
        Some(Outcome::Refused(Refusal::Unconnected))
    );
    assert!(core.orders().is_empty());
    assert_eq!(core.last_refusal(), Some(&Refusal::Unconnected));
    // The draft stays editable.
    assert_eq!(core.track().draft().unwrap().points.len(), 3);
}

#[test]
fn a_double_click_away_from_targets_commits_and_enter_then_commits_nothing() {
    let mut core = core();
    let v2 = [1400.0, 1250.0];
    click(&mut core, A1, 0);
    click(&mut core, V, 1_000);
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
    let mut core = core();
    let v2 = [1400.0, 1250.0];
    click(&mut core, A1, 0);
    click(&mut core, V, 1_000);
    click(&mut core, v2, 2_000);
    assert!(matches!(
        key(&mut core, Key::Enter),
        Some(Outcome::Order(_))
    ));

    let mut button = core_with_draft(&[A1, V, v2]);
    assert!(matches!(button.commit(&WORLD), Some(Outcome::Order(_))));
    assert_eq!(button.orders(), core.orders());
}

fn core_with_draft(points: &[WorldPoint]) -> ClientCore {
    let mut core = core();
    for (index, point) in points.iter().enumerate() {
        click(&mut core, *point, 1_000 * index as u64);
    }
    core
}

#[test]
fn escape_and_leaving_the_tool_drop_the_draft() {
    let mut core = core_with_draft(&[A1, V]);
    assert_eq!(key(&mut core, Key::Escape), None);
    assert!(core.track().draft().is_none());

    let mut core = core_with_draft(&[A1, V]);
    core.select_tool(Tool::Select);
    assert!(core.track().draft().is_none());
    // In Select, clicks produce no orders.
    click(&mut core, A1, 5_000);
    assert!(core.orders().is_empty());
}

#[test]
fn leaving_through_the_station_just_reached_is_refused() {
    let mut core = core();
    click(&mut core, A1, 0);
    click(&mut core, V, 1_000);
    click(&mut core, B0, 2_000);
    // From B₀ eastwards the segment passes through station B.
    click(&mut core, [1800.0, 1010.0], 4_000);
    let refused = click(&mut core, [1800.0, 1010.0], 4_200);
    assert!(
        matches!(
            refused,
            Some(Outcome::Refused(Refusal::CrossesFootprint { slot: 2, .. }))
        ),
        "{refused:?}"
    );
    assert_eq!(core.orders().len(), 1);
}

#[test]
fn an_end_on_an_interior_piece_is_a_junction() {
    let mut core = core();
    // Snaps to interior piece 11, the nearest target.
    click(&mut core, [1032.0, 2003.0], 0);
    click(&mut core, [1030.0, 1700.0], 1_000);
    assert_eq!(
        click(&mut core, [1030.0, 1700.0], 1_200),
        Some(Outcome::Refused(Refusal::JunctionUnsupported { piece: 11 }))
    );
}

#[test]
fn the_rubber_band_previews_the_first_refusal() {
    let core = core_with_draft(&[A1]);
    let px = core.view().world_per_px();
    assert_eq!(
        core.track().preview([150.0, 1000.0], &WORLD, px),
        Some(Refusal::InWater { point: 1 })
    );
    assert!(matches!(
        core.track().preview(B0, &WORLD, px),
        Some(Refusal::CrossesFootprint { slot: 9, .. })
    ));
    assert_eq!(core.track().preview([1100.0, 1150.0], &WORLD, px), None);
}

fn refusal(points: &[WorldPoint], ends: [End; 2]) -> Option<Refusal> {
    TrackTool::default().validate(points, ends, &WORLD).err()
}

const JOINED: End = End::Join(STATION_A1);

#[test]
fn each_validation_rule_refuses_with_its_name() {
    let cases: Vec<(Vec<WorldPoint>, [End; 2], &str)> = vec![
        (
            vec![[-10.0, 500.0], [300.0, 500.0]],
            [JOINED, End::Free],
            "OutsideMap",
        ),
        (
            vec![[150.0, 500.0], [300.0, 500.0]],
            [JOINED, End::Free],
            "InWater",
        ),
        (
            vec![A1, B0],
            [JOINED, End::Join(STATION_B0)],
            "CrossesFootprint",
        ),
        (
            vec![[1000.0, 2600.0], [1000.0, 2700.0]],
            [JOINED, End::Free],
            "TooSteep",
        ),
        (
            vec![[1000.0, 600.0], [1100.0, 600.0], [1000.0, 650.0]],
            [JOINED, End::Free],
            "TooSharp",
        ),
        (
            vec![[1000.0, 600.0], [1001.0, 600.0]],
            [JOINED, End::Free],
            "TooShort",
        ),
        (spiral(), [JOINED, End::Free], "SelfOverlap"),
        (
            vec![[1000.0, 600.0], [1100.0, 600.0]],
            [End::Free, End::Free],
            "Unconnected",
        ),
        (
            vec![[1000.0, 600.0], [1100.0, 600.0]],
            [
                JOINED,
                End::Interior {
                    piece: 12,
                    chain: 0,
                },
            ],
            "JunctionUnsupported",
        ),
        (
            vec![[1000.0, 600.0], [1100.0, 600.0]],
            [
                End::Join(Join::ChainEnd {
                    piece: 10,
                    chain: 0,
                }),
                End::Join(Join::ChainEnd {
                    piece: 13,
                    chain: 0,
                }),
            ],
            "LoopUnsupported",
        ),
        (
            vec![[1000.0, 600.0], [1100.0, 600.0]],
            [
                End::Join(Join::Station {
                    station: 0,
                    point: 0,
                }),
                End::Join(STATION_A1),
            ],
            "LoopUnsupported",
        ),
    ];
    for (points, ends, name) in cases {
        let got = refusal(&points, ends);
        assert_eq!(got.as_ref().map(Refusal::name), Some(name), "{got:?}");
    }
    let long = TrackTool::default().validate(
        &[[1000.0, 600.0], [102_000.0, 600.0]],
        [JOINED, End::Free],
        &World { size: 200_000.0 },
    );
    assert!(matches!(long, Err(Refusal::TooLong { .. })), "{long:?}");
    assert_eq!(refusal(&[A1, V, B0], [JOINED, End::Join(STATION_B0)]), None);
}

/// Eleven points 40° apart around a circle: every turn is 40°, and the last
/// segment runs over the first.
fn spiral() -> Vec<WorldPoint> {
    (0..11)
        .map(|i| {
            let a = (40.0 * i as f64).to_radians();
            [1500.0 + 300.0 * a.cos(), 1700.0 + 300.0 * a.sin()]
        })
        .collect()
}

#[test]
fn rules_apply_in_the_table_order() {
    // In water and through the house: water comes first.
    assert_eq!(
        refusal(&[[150.0, 1000.0], B0], [End::Free, End::Join(STATION_B0)]),
        Some(Refusal::InWater { point: 0 })
    );
    // Too sharp and unconnected: geometry comes first.
    assert!(matches!(
        refusal(
            &[[1000.0, 600.0], [1100.0, 600.0], [1000.0, 650.0]],
            [End::Free, End::Free]
        ),
        Some(Refusal::TooSharp { vertex: 1, .. })
    ));
}

#[test]
fn committed_paths_join_chains_and_refuse_loops() {
    let mut core = core();
    click(&mut core, A1, 0);
    click(&mut core, V, 1_000);
    click(&mut core, B0, 2_000);
    assert_eq!(core.orders().len(), 1);
    // A is attached now: its other point is no longer a target, and a path
    // from the new chain's end back to A closes a loop.
    let tool = core.track();
    assert_eq!(
        tool.validate(
            &[[1000.0, 600.0], [1100.0, 600.0]],
            [
                End::Join(Join::CommittedEnd { path: 0, end: 1 }),
                End::Join(Join::Station {
                    station: 0,
                    point: 0
                }),
            ],
            &WORLD,
        ),
        Err(Refusal::LoopUnsupported)
    );
    key(&mut core, Key::Escape);
    // Clicking A₀ no longer snaps: the start is free.
    click(&mut core, A0, 10_000);
    assert_eq!(core.track().draft().unwrap().start, End::Free);
}

#[test]
fn the_core_depends_on_no_graphics_or_window_crate() {
    // C2's check is `cargo tree -p client-core` (recorded in
    // docs/evidence/client-core-v1.md); this pins the manifest it reads.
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
    assert_eq!(dependencies, ["engine"]);
}

#[test]
fn a_double_click_on_a_target_yields_one_outcome_even_when_refused() {
    let mut core = core();
    click(&mut core, [1030.0, 1600.0], 0);
    click(&mut core, [1030.0, 1800.0], 1_000);
    // A double click on interior piece 11: the first click snaps and is
    // refused; the second click of the pair is absorbed, so the draft is not
    // committed as it stands (which would be refused as Unconnected).
    assert_eq!(
        click(&mut core, [1030.0, 2000.0], 2_000),
        Some(Outcome::Refused(Refusal::JunctionUnsupported { piece: 11 }))
    );
    assert_eq!(click(&mut core, [1030.0, 2000.0], 2_200), None);
    assert_eq!(
        core.last_refusal(),
        Some(&Refusal::JunctionUnsupported { piece: 11 })
    );
    assert_eq!(core.track().draft().unwrap().points.len(), 2);
}
