//! Declared movement checks for milestone 6 claim C2: a synthetic graph walk,
//! the join-crossing path, bounded motion, stop at the path end, byte-identical
//! replay and a golden state hash on the populated fixture.

use std::fs;
use std::path::PathBuf;

use engine::movement::{Movement, Path, ACCELERATION, MAX_SPEED, TICK_SECONDS};
use rt3_kit::rail::{track, TrackGraph, TrackPiece};
use rt3_kit::save::sha256;

fn piece(x: f32, y: f32) -> TrackPiece {
    TrackPiece {
        origin: [x, y, 0.0],
    }
}

fn grid(pieces: Vec<TrackPiece>) -> TrackGraph {
    TrackGraph::from_pieces(pieces)
}

fn hex(bytes: &[u8]) -> String {
    sha256(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn field(line: &str, name: &str) -> f64 {
    line.split(&format!("\"{name}\":"))
        .nth(1)
        .and_then(|rest| rest.split([',', '}']).next())
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| panic!("missing {name} in {line}"))
}

/// Concatenated state lines with one trailing newline per line.
fn digest(lines: &[String]) -> String {
    let mut bytes = Vec::new();
    for line in lines {
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
    }
    hex(&bytes)
}

fn run(path: Path, max_ticks: u64) -> (Movement, Vec<String>) {
    let mut movement = Movement::new(path);
    let mut lines = vec![movement.state_line()];
    while !movement.stopped && movement.tick < max_ticks {
        movement.step();
        lines.push(movement.state_line());
    }
    (movement, lines)
}

/// The fixture is resolved like the rail test: `RT3_TRACK_SAVE` may be
/// repository-relative.
fn track_fixture() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var("RT3_TRACK_SAVE").ok()?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    if candidate.exists() {
        Some(candidate)
    } else {
        Some(path)
    }
}

#[test]
fn synthetic_path_accelerates_to_cruise_and_stops_at_the_end() {
    // Four pieces 30 units apart: a 90-unit straight path.
    let graph = grid(vec![
        piece(0.0, 0.0),
        piece(30.0, 0.0),
        piece(60.0, 0.0),
        piece(90.0, 0.0),
    ]);
    let path = Path::from_graph(&graph).expect("path");
    assert_eq!(path.pieces, vec![0, 1, 2, 3]);
    assert!((path.length() - 90.0).abs() < 1e-9);

    let (movement, lines) = run(path, 500);
    assert!(movement.stopped, "consist did not reach the path end");
    assert!((movement.distance - 90.0).abs() < 1e-9);
    assert_eq!(movement.speed, 0.0);

    // Accelerates by exactly one tick's worth until cruise, and never exceeds it.
    for line in &lines {
        assert!(line.starts_with('{') && line.ends_with('}'));
    }
    let speeds = [(1, 2.0), (2, 4.0), (3, 6.0), (4, 8.0), (5, 10.0), (6, 12.0)];
    for (tick, speed) in speeds {
        let prefix = format!("\"tick\":{tick},");
        let line = lines
            .iter()
            .find(|line| line.contains(&prefix))
            .expect("state line");
        assert!(
            line.contains(&format!("\"speed\":{speed:.6}")),
            "tick {tick}: {line}"
        );
    }
    assert!((ACCELERATION * TICK_SECONDS - 2.0).abs() < 1e-9);
    assert!(lines
        .iter()
        .all(|line| field(line, "speed") <= MAX_SPEED + 1e-9));
}

#[test]
fn synthetic_path_follows_a_join_and_visits_every_piece() {
    // Two short runs and a long middle run in record order A, C, B, so the
    // declared joins connect A's end to B's start and B's end to C's start.
    let graph = grid(vec![
        piece(0.0, 0.0),
        piece(33.0, 0.0),
        piece(132.0, 66.0),
        piece(165.0, 66.0),
        piece(33.0, 33.0),
        piece(66.0, 33.0),
        piece(99.0, 33.0),
        piece(132.0, 33.0),
    ]);
    assert_eq!(graph.runs, vec![0..2, 2..4, 4..8]);
    assert_eq!(graph.joins, vec![(1, 4), (7, 2)]);

    let path = Path::from_graph(&graph).expect("path");
    assert_eq!(path.pieces, vec![0, 1, 4, 5, 6, 7, 2, 3]);

    let (movement, lines) = run(path, 500);
    assert!(movement.stopped);
    assert_eq!(movement.distance, movement.path.length());
    assert_eq!(movement.position().0, 3, "ends on the last piece");
    assert!(lines
        .iter()
        .all(|line| { (0.0..=movement.path.length()).contains(&field(line, "distance")) }));
}

#[test]
fn replay_is_byte_identical_without_randomness() {
    let path = || {
        Path::from_graph(&grid(vec![
            piece(0.0, 0.0),
            piece(30.0, 0.0),
            piece(60.0, 0.0),
        ]))
        .expect("path")
    };
    let (_, first) = run(path(), 500);
    let (_, second) = run(path(), 500);
    assert_eq!(first, second);
    assert_eq!(digest(&first), digest(&second));
}

#[test]
fn rejects_a_graph_that_is_not_one_ordered_path() {
    // A join that lands on the middle of a run gives a piece three neighbours.
    let branched = TrackGraph {
        pieces: vec![
            piece(0.0, 0.0),
            piece(30.0, 0.0),
            piece(60.0, 0.0),
            piece(90.0, 0.0),
        ],
        runs: std::iter::once(0..4).collect(),
        joins: vec![(1, 3)],
        piece_length: 30.0,
    };
    assert!(Path::from_graph(&branched).is_none());

    // A disconnected pair of two-piece runs has four degree-1 endpoints.
    let split = grid(vec![
        piece(0.0, 0.0),
        piece(30.0, 0.0),
        piece(1000.0, 0.0),
        piece(1030.0, 0.0),
    ]);
    assert!(Path::from_graph(&split).is_none());

    assert!(Path::from_graph(&grid(Vec::new())).is_none());
}

#[test]
fn builds_and_runs_the_populated_fixture_path() {
    let Some(path) = track_fixture() else {
        eprintln!("RT3_TRACK_SAVE unset; skipping populated movement check");
        return;
    };
    let bytes = fs::read(&path).expect("track fixture");
    let collection = track(&bytes).expect("track collection");
    let graph = TrackGraph::from_collection(&collection).expect("track graph");
    let path = Path::from_graph(&graph).expect("ordered path");
    assert_eq!(path.pieces.len(), 61);
    assert_eq!(path.pieces.first(), Some(&0));
    assert_eq!(path.pieces.last(), Some(&9));
    assert!(path.length() > 1_500.0 && path.length() < 2_500.0);

    let (movement, lines) = run(path, 5_000);
    assert!(
        movement.stopped,
        "consist did not reach the fixture path end"
    );
    assert_eq!(movement.distance, movement.path.length());
    assert!((movement.distance - movement.path.length()).abs() < 1e-9);

    let (_, replay) = run(Path::from_graph(&graph).expect("ordered path"), 5_000);
    assert_eq!(lines, replay);
    assert_eq!(
        digest(&lines),
        "9bbdfd39b16df265f5650b32178d72b45fc2239d085bad20bfac6bee13176cf6",
        "fixture movement state hash changed"
    );
}

#[test]
fn crops_and_rebases_a_path_in_either_direction() {
    let path = Path {
        pieces: vec![7, 3, 11, 5],
        points: [0.0, 2.0, 5.0, 9.0].map(|x| [x, 0.0, 0.0]).to_vec(),
        cumulative: vec![0.0, 2.0, 5.0, 9.0],
    };
    let forward = path.between_points(1, 3).expect("forward segment");
    assert_eq!(forward.pieces, [3, 11, 5]);
    assert_eq!(forward.cumulative, [0.0, 3.0, 7.0]);
    let reverse = path.between_points(3, 1).expect("reverse segment");
    assert_eq!(reverse.pieces, [5, 11, 3]);
    assert_eq!(
        reverse.points,
        [[9.0, 0.0, 0.0], [5.0, 0.0, 0.0], [2.0, 0.0, 0.0]]
    );
    assert_eq!(reverse.cumulative, [0.0, 4.0, 7.0]);
    assert!(path.between_points(2, 2).is_none());
    assert!(path.between_points(1, 4).is_none());
}

#[test]
fn joins_return_legs_without_duplicating_the_shared_endpoint() {
    let path = Path {
        pieces: vec![7, 3, 11, 5],
        points: [0.0, 2.0, 5.0, 9.0].map(|x| [x, 0.0, 0.0]).to_vec(),
        cumulative: vec![0.0, 2.0, 5.0, 9.0],
    };
    let (route, stops) = path.through_points(&[1, 3, 0]).expect("joined legs");
    assert_eq!(route.pieces, [3, 11, 5, 11, 3, 7]);
    assert_eq!(route.cumulative, [0.0, 3.0, 7.0, 11.0, 14.0, 16.0]);
    assert_eq!(stops, [0, 2, 5]);
    assert!(path.through_points(&[1, 1]).is_none());
    assert!(path.through_points(&[3, 4]).is_none());
}

#[test]
fn the_pose_names_the_leg_and_the_fraction_along_it() {
    // #149: legs of 10, 0 and 30 units. The pose is the first leg whose end
    // is at or beyond the distance; a zero-length leg is never chosen
    // ahead of the one it ends, and `position()` interpolates the pose.
    let path = Path::from_points(
        vec![0, 1, 2, 3],
        vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 30.0, 0.0],
        ],
    )
    .expect("path");
    let mut movement = Movement::new(path);
    for (distance, segment, fraction, at_end, point) in [
        (0.0, 0, 0.0, false, [0.0, 0.0, 0.0]),
        (5.0, 0, 0.5, false, [5.0, 0.0, 0.0]),
        (10.0, 0, 1.0, false, [10.0, 0.0, 0.0]),
        (25.0, 2, 0.5, false, [10.0, 15.0, 0.0]),
        (40.0, 2, 1.0, true, [10.0, 30.0, 0.0]),
        (99.0, 2, 1.0, true, [10.0, 30.0, 0.0]),
    ] {
        movement.distance = distance;
        let pose = movement.pose();
        assert_eq!(
            (pose.segment, pose.fraction, pose.at_end),
            (segment, fraction, at_end),
            "{distance}"
        );
        let (piece, position) = movement.position();
        assert_eq!(position, point, "{distance}");
        assert_eq!(piece, if at_end { 3 } else { segment }, "{distance}");
    }
}

#[test]
fn a_negative_distance_extrapolates_before_the_first_point() {
    // `position()` is unchanged from before the pose: a distance set below
    // zero extrapolates along the first leg, while the pose clamps to its
    // start (round 1 of PR 190).
    let path = Path::from_points(vec![0, 1], vec![[10.0, 100.0, -5.0], [40.0, 100.0, 25.0]])
        .expect("path");
    let mut movement = Movement::new(path);
    // Half a leg before the start (the leg is 30√2 long, legacy third
    // values included).
    movement.distance = -movement.path.length() / 2.0;
    assert_eq!(movement.position(), (0, [-5.0, 100.0, -20.0]));
    let pose = movement.pose();
    assert_eq!((pose.segment, pose.fraction, pose.at_end), (0, 0.0, false));
}

#[test]
fn the_pose_fraction_stays_in_range_on_an_infinite_leg() {
    // Round 3 of PR 190: infinity over infinity gave a NaN fraction.
    let path =
        Path::from_points(vec![0, 1], vec![[0.0; 3], [f64::INFINITY, 0.0, 0.0]]).expect("path");
    let mut movement = Movement::new(path);
    movement.distance = f64::NEG_INFINITY;
    let pose = movement.pose();
    assert_eq!((pose.segment, pose.fraction, pose.at_end), (0, 0.0, false));
}

#[test]
fn a_one_point_path_is_at_its_end() {
    let movement = Movement::new(Path::from_points(vec![7], vec![[1.0, 2.0, 3.0]]).expect("path"));
    let pose = movement.pose();
    assert_eq!((pose.segment, pose.fraction, pose.at_end), (0, 0.0, true));
    assert_eq!(movement.position(), (7, [1.0, 2.0, 3.0]));
}

/// A graph of `count` pieces on a line, joined as given (no runs between
/// them, so every edge is a declared join).
fn joined(count: usize, joins: &[(usize, usize)]) -> TrackGraph {
    TrackGraph {
        pieces: (0..count)
            .map(|index| TrackPiece {
                origin: [index as f32 * 100.0, 0.0, 0.0],
            })
            .collect(),
        runs: (0..count).map(|index| index..index + 1).collect(),
        joins: joins.to_vec(),
        piece_length: 10.0,
    }
}

#[test]
fn a_refused_graph_says_which_shape_it_has() {
    // One plain line is a path and has nothing to explain.
    let line = joined(4, &[(0, 1), (1, 2), (2, 3)]);
    assert!(Path::from_graph(&line).is_some());

    // A branch: three ends, one junction, one part.
    let branch = joined(5, &[(0, 1), (1, 2), (2, 3), (2, 4)]);
    assert!(Path::from_graph(&branch).is_none());
    let message = Path::refusal(&branch);
    assert!(message.contains("3 line ends"), "{message}");
    assert!(message.contains("1 junction"), "{message}");
    assert!(message.contains("1 separate part"), "{message}");

    // Two separate lines: four ends, no junction, two parts.
    let two = joined(4, &[(0, 1), (2, 3)]);
    assert!(Path::from_graph(&two).is_none());
    let message = Path::refusal(&two);
    assert!(message.contains("4 line ends"), "{message}");
    assert!(message.contains("0 junctions"), "{message}");
    assert!(message.contains("2 separate parts"), "{message}");

    // A loop: no ends.
    let ring = joined(3, &[(0, 1), (1, 2), (2, 0)]);
    assert!(Path::from_graph(&ring).is_none());
    assert!(Path::refusal(&ring).contains("0 line ends"));

    // Too few pieces.
    let single = joined(1, &[]);
    assert!(Path::refusal(&single).contains("1 track pieces"));
    assert!(Path::refusal(&line).starts_with("the declared graph is not one ordered path"));
}

/// A piece whose third origin component is a corner of the piece, which
/// flips with the direction it was laid in: `x`, `y` are the anchor.
fn laid(x: f32, y: f32, corner: f32) -> TrackPiece {
    TrackPiece {
        origin: [x, y, corner],
    }
}

#[test]
fn a_line_built_from_its_far_end_is_one_path() {
    // One straight line along y, listed as the original lists it: the
    // first run is laid forwards, the second (found by its first record)
    // is laid backwards from the far end, so the runs meet end to end.
    // The corner component differs by the laying direction, so a distance
    // that includes it would call the meeting ends too far apart.
    let mut pieces: Vec<TrackPiece> = (0..4).map(|i| laid(0.0, i as f32 * 33.0, -15.0)).collect();
    pieces.extend((0..4).map(|i| laid(0.0, 231.0 - i as f32 * 33.0, 13.0)));
    let graph = TrackGraph::from_pieces(pieces);
    assert_eq!(graph.runs, [0..4, 4..8]);
    assert_eq!(graph.joins, [(3, 7)], "the ends meet end to end");
    let path = Path::from_graph(&graph).expect("one ordered path");
    assert_eq!(path.points.len(), 8);

    // Laid the other way round, the runs meet start to start and join the
    // same way: the second run's first piece is next to the first run's.
    let mut pieces2: Vec<TrackPiece> = (0..4).map(|i| laid(0.0, i as f32 * 33.0, -15.0)).collect();
    pieces2.extend((0..4).map(|i| laid(0.0, -32.5 - i as f32 * 33.0, 13.0)));
    let graph = TrackGraph::from_pieces(pieces2);
    assert_eq!(graph.joins, [(0, 4)], "the starts meet start to start");
    assert!(Path::from_graph(&graph).is_some());
}

/// After a build a way is measured again, and a train that stands at its end can be
/// past it by the last bit of a sum: it stays there, at rest (#394).
#[test]
fn a_train_a_last_bit_past_the_end_of_its_way_stands_there() {
    let end = 140.305_438_230_476_37;
    let path = Path::from_points(vec![0, 1], vec![[0.0; 3], [end, 0.0, 0.0]]).expect("a way");
    let mut movement = Movement::new(path);
    movement.distance = f64::from_bits(movement.path.length().to_bits() + 1);
    movement.speed = 2.0;
    let past = movement.distance;
    assert_eq!(movement.next_until(f64::INFINITY), (past, 0.0));
    movement.step();
    assert!(movement.stopped);
    assert_eq!(movement.distance, past);
}
