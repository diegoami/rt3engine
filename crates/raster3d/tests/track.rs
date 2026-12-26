//! Visual task V5: at the close zooms track reads as a railway. A bed runs
//! on without a gap, two rails run apart on spaced sleepers, a draft has
//! another shape than built track, and an end that meets something another
//! mark than one that does not. No private fixture; it cannot skip.

use client_core::scene::{
    self, fixed_point, BridgeKind, PlayerPathInput, RailPoint, Raised, SavedPieceInput, SceneInput,
    TerrainInput, TrainInput, OTHERS_TRACK,
};
use client_core::view::ViewState;
use raster3d::{ground_at, render, Camera3, Frame, PITCH_DEGREES, TRACK_LIFT, YAW_STEPS};

type Pixel = [u8; 3];

const SIDE: u32 = 400;
/// The wheels of the original's vehicles stand this far from their middle.
const RAIL: f64 = 3.0;

/// A plane rising to the north-east: one shade over the whole map.
fn slope(r: usize, c: usize) -> f64 {
    20.0 + 3.0 * c as f64 + 2.0 * r as f64
}

/// Gentle hills with a crease on every cell edge and diagonal.
fn hills(r: usize, c: usize) -> f64 {
    40.0 + [0.0, 9.0, 3.0, 12.0, 6.0][(r * 2 + c * 3) % 5]
}

fn terrain(height: fn(usize, usize) -> f64) -> SceneInput {
    let (rows, cols) = (14, 14);
    SceneInput {
        terrain: Some(TerrainInput {
            rows,
            cols,
            heights: (0..rows * cols)
                .map(|index| height(index / cols, index % cols))
                .collect(),
            water: None,
        }),
        ..SceneInput::default()
    }
}

/// A curve of straight legs, each turned from the one before.
fn curve() -> Vec<[f64; 2]> {
    let mut points = vec![[480.0, 560.0]];
    for (dx, dz) in [
        (60.0, 0.0),
        (52.0, 30.0),
        (30.0, 52.0),
        (0.0, 60.0),
        (-22.0, 56.0),
    ] {
        let [x, z] = points[points.len() - 1];
        points.push([x + dx, z + dz]);
    }
    points
}

fn path(points: Vec<[f64; 2]>) -> PlayerPathInput {
    PlayerPathInput {
        double: Vec::new(),
        path: 0,
        points,
        grades: Vec::new(),
        raised: Vec::new(),
    }
}

fn camera(centre: [f64; 2], px_per_cell: u32, yaw: u8, pitch: u8) -> Camera3 {
    let view = ViewState::at(centre, px_per_cell).expect("a zoom");
    Camera3::new(&view, yaw, pitch, SIDE, SIDE).expect("camera")
}

/// The points along `line`, `step` apart, each `side` to the left of it.
fn along(line: &[[f64; 2]], side: f64, step: f64) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    for pair in line.windows(2) {
        let (dx, dz) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        let length = (dx * dx + dz * dz).sqrt();
        let (dx, dz) = (dx / length, dz / length);
        // Clear of the bend, where one leg's side is over the other's.
        let mut at = 4.0;
        while at < length - 4.0 {
            points.push([
                pair[0][0] + dx * at - dz * side,
                pair[0][1] + dz * at + dx * side,
            ]);
            at += step;
        }
    }
    points
}

/// A drawn scene and what is needed to look at it by world point.
struct View {
    frame: Frame,
    camera: Camera3,
    scene: client_core::scene::Scene,
}

impl View {
    fn new(input: &SceneInput, camera: Camera3) -> View {
        let scene = scene::build(input);
        View {
            frame: render(&scene, &camera),
            camera,
            scene,
        }
    }

    /// The pixel over a point `lift` units above the ground, or `None` off
    /// the frame.
    fn at(&self, point: [f64; 2], lift: f64) -> Option<(u32, u32)> {
        let terrain = self.scene.terrain.as_ref().expect("terrain");
        let height = ground_at(terrain, point[0], point[1]).expect("on the map") + lift;
        let [x, z] = fixed_point(point);
        let (sx, sy) = self.camera.pixel([x, (height * 16.0).round() as i64, z]);
        let inside = |value: f64| (2.0..f64::from(SIDE) - 2.0).contains(&value);
        (inside(sx) && inside(sy)).then(|| (sx.floor() as u32, sy.floor() as u32))
    }

    fn colour(&self, point: [f64; 2], lift: f64) -> Option<Pixel> {
        self.at(point, lift).map(|(x, y)| self.frame.pixel(x, y))
    }
}

/// How often the colour changes along the samples.
fn changes(colours: &[Pixel]) -> usize {
    colours.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

/// The colour most of the samples have, and how many of them.
fn most(colours: &[Pixel]) -> (Pixel, usize) {
    colours
        .iter()
        .map(|colour| (*colour, colours.iter().filter(|c| *c == colour).count()))
        .max_by_key(|(_, count)| *count)
        .expect("samples")
}

#[test]
fn a_close_curve_has_two_rails_on_spaced_sleepers() {
    let line = curve();
    let input = SceneInput {
        player_track: vec![path(line.clone())],
        ..terrain(slope)
    };
    for (px_per_cell, yaw, pitch) in [(128, 4, 1), (128, 0, 3), (256, 11, 2), (256, 29, 1)] {
        let what = format!("{px_per_cell} px per cell, yaw {yaw}, pitch {pitch}");
        let view = View::new(&input, camera([580.0, 640.0], px_per_cell, yaw, pitch));
        let row = |side: f64, lift: f64| -> Vec<Pixel> {
            along(&line, side, 1.0)
                .into_iter()
                .filter_map(|point| view.colour(point, lift))
                .collect()
        };
        let (left, right) = (row(RAIL, TRACK_LIFT as f64), row(-RAIL, TRACK_LIFT as f64));
        let (rail, on_left) = most(&left);
        let (other, on_right) = most(&right);
        assert_eq!(rail, other, "{what}: the two rails are alike");
        assert!(
            on_left * 10 >= left.len() * 9 && on_right * 10 >= right.len() * 9,
            "{what}: a rail runs on: {on_left} of {}, {on_right} of {}",
            left.len(),
            right.len()
        );
        // Taken level with the rails' tops, so the near rail is not in the
        // way: what is seen there is the bed or a sleeper.
        let middle = row(0.0, TRACK_LIFT as f64);
        assert!(
            middle.iter().all(|colour| *colour != rail),
            "{what}: the rails are two, with something else between them"
        );
        let edge = row(5.2, TRACK_LIFT as f64);
        assert!(
            edge.iter().all(|colour| *colour != rail),
            "{what}: the bed is wider than the rails"
        );
        // Sleepers: the colour between the rails alternates.
        let count = changes(&middle);
        assert!(
            count >= middle.len() / 8,
            "{what}: spaced sleepers: {count} changes over {} units",
            middle.len()
        );
    }
}

/// Along its middle a draft shows the bare ground again and again, and
/// built track never, at the middle zoom and at the close ones.
#[test]
fn a_draft_has_another_shape_than_built_track() {
    let line = curve();
    let bare = terrain(slope);
    let built = SceneInput {
        player_track: vec![path(line.clone())],
        ..bare.clone()
    };
    let draft = SceneInput {
        draft_track: vec![path(line.clone())],
        ..bare.clone()
    };
    for (px_per_cell, yaw, pitch) in [(32, 4, 1), (64, 0, 3), (128, 4, 1), (256, 11, 2)] {
        let what = format!("{px_per_cell} px per cell, yaw {yaw}, pitch {pitch}");
        let look = camera([580.0, 640.0], px_per_cell, yaw, pitch);
        let ground = View::new(&bare, look);
        let gaps = |input: &SceneInput| {
            let view = View::new(input, look);
            let open: Vec<bool> = along(&line, 0.0, 1.0)
                .into_iter()
                .filter_map(|point| view.at(point, 1.0))
                .map(|(x, y)| view.frame.pixel(x, y) == ground.frame.pixel(x, y))
                .collect();
            open.windows(2).filter(|pair| !pair[0] && pair[1]).count()
        };
        assert_eq!(gaps(&built), 0, "{what}: the built bed runs on");
        let dashes = gaps(&draft);
        assert!(dashes >= 3, "{what}: a dashed draft: {dashes} gaps");
    }
}

/// Over creased ground, at every yaw and pitch, no pixel over the bed shows
/// the ground: not at a bend, not at a crease, not where two paths cross.
#[test]
fn the_bed_has_no_gap_on_hills_and_bends_at_any_turn() {
    let line = curve();
    let across = vec![[470.0, 700.0], [560.0, 640.0], [700.0, 610.0]];
    let bare = terrain(hills);
    let input = SceneInput {
        player_track: vec![path(line.clone()), path(across.clone())],
        ..bare.clone()
    };
    let mut seen = 0;
    for yaw in 0..YAW_STEPS {
        for pitch in 0..PITCH_DEGREES.len() as u8 {
            for px_per_cell in [64, 256] {
                if px_per_cell == 256 && yaw % 4 != 1 {
                    continue;
                }
                let look = camera([570.0, 640.0], px_per_cell, yaw, pitch);
                let (ground, view) = (View::new(&bare, look), View::new(&input, look));
                let terrain = view.scene.terrain.as_ref().expect("terrain");
                for (line, side) in [(&line, 0.0), (&line, 3.0), (&line, -3.0), (&across, 0.0)] {
                    for point in along(line, side, 2.5) {
                        let Some((x, y)) = view.at(point, 0.0) else {
                            continue;
                        };
                        // The ground the pixel's own middle looks at, which
                        // a hill or the pixel's size may put elsewhere. The
                        // bed's edge, 6 units out, is seen up to 2 units
                        // off at the lowest pitch, for its height.
                        let hit = look
                            .pick(terrain, f64::from(x) + 0.5, f64::from(y) + 0.5)
                            .expect("on the map");
                        if from_line(line, [hit.x, hit.z]) > 3.8 {
                            continue;
                        }
                        seen += 1;
                        assert_ne!(
                            view.frame.pixel(x, y),
                            ground.frame.pixel(x, y),
                            "{px_per_cell} px per cell, yaw {yaw}, pitch {pitch}: \
                             the ground shows at {hit:?}, {} from the line, pixel {x}, {y}",
                            from_line(line, [hit.x, hit.z])
                        );
                    }
                }
            }
        }
    }
    assert!(seen > 10_000, "only {seen} pixels over the bed");
}

/// Whichever way the camera turns, a rail has no break: the pixel over a
/// place on it, or one beside that, is steel; or, where the two rails are
/// under two pixels apart, the line between them that stands for both. (Steel is the one thing on
/// the ground with more blue than red.)
#[test]
fn a_rail_is_whole_at_every_turn() {
    let line = curve();
    let input = SceneInput {
        player_track: vec![path(line.clone())],
        ..terrain(hills)
    };
    let (mut whole, mut broken) = (0, Vec::new());
    for yaw in 0..YAW_STEPS {
        for pitch in 0..PITCH_DEGREES.len() as u8 {
            for px_per_cell in [64, 128, 256] {
                let look = camera([570.0, 640.0], px_per_cell, yaw, pitch);
                let view = View::new(&input, look);
                for (point, middle) in along(&line, RAIL, 3.0)
                    .into_iter()
                    .zip(along(&line, 0.0, 3.0))
                {
                    // A buffer stop hides what is behind it.
                    let clear = [line[0], line[line.len() - 1]]
                        .iter()
                        .all(|end| from_line(&[*end, *end], point) > 24.0);
                    let lift = TRACK_LIFT as f64;
                    let (Some(rail), Some(middle)) = (view.at(point, lift), view.at(middle, lift))
                    else {
                        continue;
                    };
                    if !clear {
                        continue;
                    }
                    let steel = [rail, middle].into_iter().any(|(x, y)| {
                        [(x, y), (x, y - 1), (x, y + 1), (x - 1, y), (x + 1, y)]
                            .into_iter()
                            .map(|(x, y)| view.frame.pixel(x, y))
                            .any(|[red, _, blue]| blue > red)
                    });
                    if steel {
                        whole += 1;
                    } else {
                        broken.push((px_per_cell, yaw, pitch, point));
                    }
                }
            }
        }
    }
    assert!(whole > 5_000, "only {whole} places on a rail");
    assert!(
        broken.is_empty(),
        "{} breaks: {:?}",
        broken.len(),
        &broken[..broken.len().min(8)]
    );
}

/// How far a point is from a line of legs.
fn from_line(line: &[[f64; 2]], point: [f64; 2]) -> f64 {
    line.windows(2)
        .map(|pair| {
            let (dx, dz) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
            let (px, pz) = (point[0] - pair[0][0], point[1] - pair[0][1]);
            let squared = (dx * dx + dz * dz).max(f64::MIN_POSITIVE);
            let part = ((px * dx + pz * dz) / squared).clamp(0.0, 1.0);
            ((px - dx * part).powi(2) + (pz - dz * part).powi(2)).sqrt()
        })
        .fold(f64::MAX, f64::min)
}

/// Far out the track is a line that no turn of the camera breaks.
#[test]
fn a_far_line_is_whole_at_every_turn() {
    let line = vec![
        [200.0, 200.0],
        [500.0, 350.0],
        [700.0, 700.0],
        [1000.0, 760.0],
    ];
    let bare = terrain(hills);
    let input = SceneInput {
        player_track: vec![path(line.clone())],
        ..bare.clone()
    };
    for yaw in 0..YAW_STEPS {
        for pitch in 0..PITCH_DEGREES.len() as u8 {
            for px_per_cell in [1, 2, 8] {
                let look = camera([600.0, 500.0], px_per_cell, yaw, pitch);
                let (ground, view) = (View::new(&bare, look), View::new(&input, look));
                for point in along(&line, 0.0, 10.0) {
                    let (x, y) = view.at(point, 2.0).expect("in the frame");
                    let near = (y - 1..=y + 1)
                        .flat_map(|y| (x - 1..=x + 1).map(move |x| (x, y)))
                        .any(|(x, y)| view.frame.pixel(x, y) != ground.frame.pixel(x, y));
                    assert!(
                        near,
                        "{px_per_cell} px per cell, yaw {yaw}, pitch {pitch}: \
                         no line at {point:?}"
                    );
                }
            }
        }
    }
}

/// An end that meets another path carries another mark than one that meets
/// nothing, and a crossing carries none.
#[test]
fn an_end_that_meets_track_is_marked_and_a_crossing_is_not() {
    let first = vec![[480.0, 560.0], [580.0, 560.0]];
    let joined = vec![[580.0, 560.0], [660.0, 600.0]];
    let apart = vec![[584.0, 560.0], [660.0, 600.0]];
    let look = camera([580.0, 570.0], 128, 0, 3);
    let marks = |paths: Vec<Vec<[f64; 2]>>| {
        let view = View::new(
            &SceneInput {
                player_track: paths.into_iter().map(path).collect(),
                ..terrain(slope)
            },
            look,
        );
        // The tip of the plate, past the edge of the bed.
        view.colour([580.0, 552.0], 0.9).expect("in the frame")
    };
    let ground = marks(vec![]);
    assert_ne!(marks(vec![first.clone(), joined]), ground, "a join");
    assert_eq!(marks(vec![first.clone(), apart]), ground, "no false join");
    let over = vec![[580.0, 500.0], [580.0, 620.0]];
    let through = vec![[480.0, 560.0], [660.0, 560.0]];
    let crossing = View::new(
        &SceneInput {
            player_track: vec![path(through), path(over)],
            ..terrain(slope)
        },
        look,
    );
    let bare = View::new(&terrain(slope), look);
    for corner in [[588.0, 568.0], [572.0, 552.0]] {
        assert_eq!(
            crossing.colour(corner, 0.9),
            bare.colour(corner, 0.9),
            "no mark at a crossing"
        );
    }
}

/// A saved piece's rails run from its first end edge (corners 0 and 1) to
/// the other, and on into the next piece.
#[test]
fn saved_pieces_carry_rails_across_their_shared_edges() {
    let piece = |slot: usize, x: f64| SavedPieceInput {
        slot,
        corners: [[x, 543.0], [x, 577.0], [x + 34.0, 577.0], [x + 34.0, 543.0]],
    };
    let input = SceneInput {
        saved_track: (0..4).map(|n| piece(n, 500.0 + 34.0 * n as f64)).collect(),
        ..terrain(slope)
    };
    let view = View::new(&input, camera([568.0, 580.0], 256, 0, 3));
    let line = [[505.0, 560.0], [630.0, 560.0]];
    let row = |side: f64, lift: f64| -> Vec<Pixel> {
        along(&line, side, 1.0)
            .into_iter()
            .filter_map(|point| view.colour(point, lift))
            .collect()
    };
    let (left, right) = (row(RAIL, 2.0), row(-RAIL, 2.0));
    let (rail, count) = most(&left);
    assert_eq!(most(&right).0, rail);
    assert_eq!(count, left.len(), "no break at a shared edge");
    let middle = row(0.0, 2.0);
    assert!(middle.iter().all(|colour| *colour != rail));
    assert!(changes(&middle) >= middle.len() / 8, "sleepers");
}

/// The wheels' height is the rail's top: a vehicle hides the track under
/// it, and the rail in front of it is still drawn.
#[test]
fn a_train_stands_on_the_rails() {
    let line = vec![[480.0, 560.0], [680.0, 560.0]];
    let track = SceneInput {
        player_track: vec![path(line.clone())],
        ..terrain(slope)
    };
    let train = SceneInput {
        trains: vec![TrainInput {
            id: 0,
            centre_line: line,
            fraction: 0.5,
            head_distance: None,
            vehicles: 1,
            lengths: Vec::new(),
            fallback: None,
        }],
        ..track.clone()
    };
    let look = camera([580.0, 570.0], 128, 0, 3);
    let (without, with) = (View::new(&track, look), View::new(&train, look));
    let (ahead, under) = ([600.0, 557.0], [568.0, 557.0]);
    let lift = TRACK_LIFT as f64;
    assert_eq!(with.colour(ahead, lift), without.colour(ahead, lift));
    assert_ne!(with.colour(under, lift), without.colour(under, lift));
}

/// What moves is drawn over a picture of what stands still, and that is the
/// picture of both (#383); a train that stands aside is seen through.
#[test]
fn trains_drawn_over_the_rest_are_the_whole_scene_and_one_aside_is_seen_through() {
    use client_core::scene::{build, build_trains};
    let line = vec![[480.0, 560.0], [680.0, 560.0]];
    let still = SceneInput {
        player_track: vec![path(line.clone())],
        ..terrain(hills)
    };
    let train = |aside: Vec<usize>| SceneInput {
        trains: vec![TrainInput {
            id: 4,
            centre_line: line.clone(),
            fraction: 0.5,
            head_distance: None,
            vehicles: 3,
            lengths: Vec::new(),
            fallback: None,
        }],
        aside,
        ..still.clone()
    };
    let look = camera([580.0, 570.0], 64, 0, 1);
    let ground = build(&still);
    let behind = raster3d::backdrop(&ground, &look);
    assert_eq!(behind.frame.rgba, render(&ground, &look).rgba);
    let drawn = |input: &SceneInput| {
        let trains = build_trains(input);
        raster3d::render_over(&behind, ground.terrain.as_ref(), &trains, &look).rgba
    };
    let (solid, aside) = (train(Vec::new()), train(vec![4]));
    for input in [&solid, &aside] {
        assert_eq!(drawn(input), render(&build(input), &look).rgba);
    }
    // Of the pixels the train covers, every other one shows what is behind.
    let covers = |frame: &[u8]| {
        let pixels = frame.chunks(4).zip(behind.frame.rgba.chunks(4));
        pixels.filter(|(a, b)| a != b).count()
    };
    let (whole, half) = (covers(&drawn(&solid)), covers(&drawn(&aside)));
    assert!(whole > 100, "{whole}");
    assert!((half * 2).abs_diff(whole) * 10 < whole, "{half} of {whole}");
}

/// What a railway that stood on the map has and the player cannot build yet (#420): each
/// kind is drawn, a tunnel has portals and leaves the ground over it, and another
/// company's bridge is drawn otherwise than the player's.
#[test]
fn each_standing_structure_has_a_shape_of_its_own() {
    let line: Vec<[f64; 2]> = (0..=8)
        .map(|index| [480.0 + 30.0 * f64::from(index), 640.0])
        .collect();
    let shot = |kind: Option<BridgeKind>, path_id: usize, scale: u32| {
        let mut input = terrain(slope);
        let built = scene::build(&terrain(slope));
        let height = |at: [f64; 2]| {
            let ground = ground_at(built.terrain.as_ref().unwrap(), at[0], at[1]);
            ground.expect("on the map")
                + if kind == Some(BridgeKind::Tunnel) {
                    0.0
                } else {
                    40.0
                }
        };
        let points = line.iter().enumerate().map(|(index, at)| RailPoint {
            along: 30.0 * index as f64,
            at: *at,
            height: height(*at),
        });
        let raised = Raised {
            bridge: kind,
            points: points.collect(),
        };
        input.player_track = vec![PlayerPathInput {
            double: Vec::new(),
            path: path_id,
            raised: match kind {
                Some(_) => vec![raised],
                None => Vec::new(),
            },
            ..path(line.clone())
        }];
        render(&scene::build(&input), &camera([600.0, 640.0], scale, 0, 1))
    };
    let differ = |a: &Frame, b: &Frame| {
        let all = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
        all.filter(|(x, y)| a.pixel(*x, *y) != b.pixel(*x, *y))
            .count()
    };
    for scale in [32, 128] {
        let bare = render(
            &scene::build(&terrain(slope)),
            &camera([600.0, 640.0], scale, 0, 1),
        );
        let kinds = [
            BridgeKind::Wood,
            BridgeKind::Steel,
            BridgeKind::Stone,
            BridgeKind::Overpass,
            BridgeKind::Tunnel,
        ];
        for kind in kinds {
            let drawn = shot(Some(kind), 0, scale);
            assert!(differ(&drawn, &bare) > 20, "{kind:?} at {scale}");
        }
        let tunnel = shot(Some(BridgeKind::Tunnel), 0, scale);
        let track = shot(None, 0, scale);
        assert!(
            differ(&tunnel, &bare) < differ(&track, &bare) * 2,
            "no track over it"
        );
        let steel = Some(BridgeKind::Steel);
        let others = shot(steel, OTHERS_TRACK, scale);
        assert!(differ(&others, &shot(steel, 0, scale)) > 20, "at {scale}");
    }
}

/// Double track shows four rails from close by and two lines from afar, on a bed without a
/// gap (#427).
#[test]
fn double_track_looks_double() {
    let line = curve();
    let long: f64 = line
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum();
    let double = PlayerPathInput {
        double: vec![[0.0, long]],
        ..path(line.clone())
    };
    let one = |track: PlayerPathInput| SceneInput {
        player_track: vec![track],
        ..terrain(slope)
    };
    let lane = client_core::scene::LANE;
    for (px_per_cell, yaw, pitch) in [(128, 4, 1), (256, 11, 2), (256, 29, 1)] {
        let what = format!("{px_per_cell} px per cell, yaw {yaw}, pitch {pitch}");
        let view = View::new(
            &one(double.clone()),
            camera([580.0, 640.0], px_per_cell, yaw, pitch),
        );
        let row = |side: f64| -> Vec<Pixel> {
            along(&line, side, 1.0)
                .into_iter()
                .filter_map(|point| view.colour(point, TRACK_LIFT as f64))
                .collect()
        };
        let rails = [-lane - RAIL, -lane + RAIL, lane - RAIL, lane + RAIL].map(row);
        let steel = most(&rails[0]).0;
        for rail in &rails {
            let count = rail.iter().filter(|colour| **colour == steel).count();
            assert!(count * 10 >= rail.len() * 9, "{what}: {count}");
        }
        for between in [-lane, 0.0, lane] {
            assert!(row(between).iter().all(|colour| *colour != steel), "{what}");
        }
    }
    // Far away it is broader than one track, in as many pixels as tell the two.
    let look = camera([580.0, 640.0], 8, 0, 3);
    let bare = View::new(&terrain(slope), look);
    let drawn = |track: PlayerPathInput| {
        let view = View::new(&one(track), look);
        let pixels = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
        pixels
            .filter(|(x, y)| view.frame.pixel(*x, *y) != bare.frame.pixel(*x, *y))
            .count()
    };
    let (single, double) = (drawn(path(line)), drawn(double));
    assert!(double * 10 >= single * 14, "{single} and {double} pixels");
}
