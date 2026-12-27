//! Milestone 9 claim C4, slice 2 (#189): the scene from a session places a
//! saved train by the #149 pose contract (`docs/m9-client-ui.md` section 2,
//! item 7, and the "Saved train on its track" row of section 9), never by
//! reading the movement point as `[x, y, z]`.

use client_core::scene::{self, fixed_point, Fallback, Item, SceneInput};
use client_core::session_scene::{
    placed_train, scene_input, world_leg, SavedPieceGeometry, SavedTrack, COMPETITOR_TRAIN_ID,
};
use client_core::WorldPoint;
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::{Movement, Path};
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{SaveConsistMode, Session, SessionRules, BUILT_PIECE_BASE};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

/// A 30-unit square piece centred at `centre`, corners in order around it.
fn square(slot: usize, centre: WorldPoint) -> SavedPieceGeometry {
    let [x, z] = centre;
    SavedPieceGeometry {
        slot,
        anchor: centre,
        corners: [
            [x - 15.0, z - 15.0],
            [x + 15.0, z - 15.0],
            [x + 15.0, z + 15.0],
            [x - 15.0, z + 15.0],
        ],
    }
}

/// The design's pair: pieces centred at (10, 100) and (40, 100), sharing
/// the edge x = 25.
fn pair() -> SavedTrack {
    SavedTrack::new(vec![square(4, [10.0, 100.0]), square(7, [40.0, 100.0])])
}

/// The movement path of the pair as the save gives it: each point the
/// legacy origin tuple (anchor x, anchor z, first corner's x), so the third
/// values are −5 and 25.
fn legacy_path() -> Path {
    Path::from_points(vec![0, 1], vec![[10.0, 100.0, -5.0], [40.0, 100.0, 25.0]]).expect("path")
}

/// The production placement of a one-vehicle train.
fn train_input(saved: &SavedTrack, movement: &Movement) -> scene::TrainInput {
    placed_train(0, movement, 1, saved).expect("placement")
}

/// The head of the first train a scene input builds.
fn head(input: SceneInput) -> (scene::FixedPoint, Option<Fallback>) {
    let scene = scene::build(&input);
    let train = scene.items.iter().find_map(|item| match item {
        Item::Train { head, fallback, .. } => Some((*head, *fallback)),
        _ => None,
    });
    train.expect("a train")
}

/// The head of the train with id `id` (round 1 of PR 190: the painter
/// orders trains by position, so the first need not be the player's).
fn head_of(input: SceneInput, id: usize) -> (scene::FixedPoint, Option<Fallback>) {
    let scene = scene::build(&input);
    let train = scene.items.iter().find_map(|item| match item {
        Item::Train {
            id: train,
            head,
            fallback,
            ..
        } if *train == id => Some((*head, *fallback)),
        _ => None,
    });
    train.expect("the train")
}

#[test]
fn the_design_pair_draws_the_train_at_the_shared_edge() {
    let mut movement = Movement::new(legacy_path());
    movement.distance = movement.path.length() / 2.0;
    let pose = movement.pose();
    assert_eq!((pose.segment, pose.fraction, pose.at_end), (0, 0.5, false));
    let (head, fallback) = head(SceneInput {
        trains: vec![train_input(&pair(), &movement)],
        ..SceneInput::default()
    });
    assert_eq!(head, fixed_point([25.0, 100.0]));
    assert_eq!(fallback, None);
    // The movement point read as [x, y, z] would put the train at
    // (25, 10), about 90 units off its track.
    let (_, point) = movement.position();
    assert_eq!([point[0], point[2]], [25.0, 10.0]);
    assert_ne!(head, fixed_point([point[0], point[2]]));
}

#[test]
fn at_the_end_the_head_is_the_last_centre() {
    let mut movement = Movement::new(legacy_path());
    movement.distance = movement.path.length();
    let pose = movement.pose();
    assert_eq!((pose.segment, pose.fraction, pose.at_end), (0, 1.0, true));
    let (head, _) = head(SceneInput {
        trains: vec![train_input(&pair(), &movement)],
        ..SceneInput::default()
    });
    assert_eq!(head, fixed_point([40.0, 100.0]));
}

#[test]
fn at_the_end_of_a_bent_route_the_head_is_the_last_anchor_exactly() {
    // Round 2 of PR 190: summed legs over the line's length put the head
    // one fixed-point step short of the last anchor.
    let piece = |slot: usize, centre: WorldPoint, anchor: WorldPoint| SavedPieceGeometry {
        anchor,
        ..square(slot, centre)
    };
    let saved = SavedTrack::new(vec![
        piece(1, [0.0, 100.0], [-8.96875, 104.0625]),
        piece(2, [30.0, 100.0], [33.84375, 108.40625]),
        piece(3, [60.0, 100.0], [52.71875, 104.375]),
    ]);
    let path = Path::from_points(
        vec![0, 1, 2],
        vec![
            [-8.96875, 104.0625, -15.0],
            [33.84375, 108.40625, 15.0],
            [52.71875, 104.375, 45.0],
        ],
    )
    .expect("path");
    let mut movement = Movement::new(path);
    movement.distance = movement.path.length();
    assert!(movement.pose().at_end);
    let (head, fallback) = head(SceneInput {
        trains: vec![train_input(&saved, &movement)],
        ..SceneInput::default()
    });
    assert_eq!(fallback, None);
    assert_eq!(head, fixed_point([52.71875, 104.375]));
}

#[test]
fn at_the_end_a_rounding_boundary_still_gives_the_last_anchor() {
    // Round 3 of PR 190: three parallelograms between four vertical edges
    // 30 units high, each anchor its quad's centroid. At the end, the
    // distance equals the line's length but subtracting the walked length
    // left it short of the last segment's, one fixed-point step from the
    // last anchor.
    let edges: [WorldPoint; 4] = [
        [-14.96875, 82.125],
        [15.03125, 95.375],
        [45.03125, 110.3125],
        [75.03125, 82.8125],
    ];
    let pieces: Vec<SavedPieceGeometry> = (0..3)
        .map(|k| {
            let ([x0, z0], [x1, z1]) = (edges[k], edges[k + 1]);
            SavedPieceGeometry {
                slot: k + 1,
                anchor: [(x0 + x1) / 2.0, (z0 + z1) / 2.0],
                corners: [
                    [x0, z0 - 15.0],
                    [x1, z1 - 15.0],
                    [x1, z1 + 15.0],
                    [x0, z0 + 15.0],
                ],
            }
        })
        .collect();
    let anchors: Vec<WorldPoint> = pieces.iter().map(|piece| piece.anchor).collect();
    let saved = SavedTrack::new(pieces);
    let path = Path::from_points(
        vec![0, 1, 2],
        anchors.iter().map(|[x, z]| [*x, *z, 0.0]).collect(),
    )
    .expect("path");
    let mut movement = Movement::new(path);
    movement.distance = movement.path.length();
    assert!(movement.pose().at_end);
    let (head, fallback) = head(SceneInput {
        trains: vec![train_input(&saved, &movement)],
        ..SceneInput::default()
    });
    assert_eq!(fallback, None);
    assert_eq!(anchors[2], [60.03125, 96.5625]);
    assert_eq!(head, fixed_point(anchors[2]));
}

/// Pieces between consecutive vertical edges 30 units high, each anchor
/// its quad's centroid, and the movement path through the anchors.
fn parallelograms(edges: &[WorldPoint]) -> (SavedTrack, Vec<WorldPoint>, Path) {
    let pieces: Vec<SavedPieceGeometry> = edges
        .windows(2)
        .enumerate()
        .map(|(k, pair)| {
            let ([x0, z0], [x1, z1]) = (pair[0], pair[1]);
            SavedPieceGeometry {
                slot: k + 1,
                anchor: [(x0 + x1) / 2.0, (z0 + z1) / 2.0],
                corners: [
                    [x0, z0 - 15.0],
                    [x1, z1 - 15.0],
                    [x1, z1 + 15.0],
                    [x0, z0 + 15.0],
                ],
            }
        })
        .collect();
    let anchors: Vec<WorldPoint> = pieces.iter().map(|piece| piece.anchor).collect();
    let path = Path::from_points(
        (0..anchors.len()).collect(),
        anchors.iter().map(|[x, z]| [*x, *z, 0.0]).collect(),
    )
    .expect("path");
    (SavedTrack::new(pieces), anchors, path)
}

#[test]
fn at_an_interior_anchor_the_head_is_that_anchor_exactly() {
    // Round 4 of PR 190: legs summed per leg and a fraction multiplied
    // back by the whole line's length put a head at the end of leg 1 one
    // fixed-point step short of the anchor. The head's distance is now
    // measured on the line's own cumulative sums and passed to the scene.
    let (saved, anchors, path) = parallelograms(&[
        [0.03125, 97.0],
        [30.03125, 88.78125],
        [60.03125, 114.78125],
        [90.03125, 100.53125],
        [120.03125, 105.6875],
    ]);
    let mut movement = Movement::new(path);
    movement.distance = movement.path.cumulative[2];
    let pose = movement.pose();
    assert_eq!((pose.segment, pose.fraction, pose.at_end), (1, 1.0, false));
    let (head, fallback) = head(SceneInput {
        trains: vec![train_input(&saved, &movement)],
        ..SceneInput::default()
    });
    assert_eq!(fallback, None);
    assert_eq!(head, fixed_point(anchors[2]));
}

#[test]
fn a_leg_falls_back_by_name() {
    let leg = |saved: &SavedTrack| world_leg(&legacy_path(), 0, saved).expect("leg");
    // The pair: through the shared edge's midpoint.
    assert_eq!(
        leg(&pair()),
        client_core::session_scene::WorldLeg {
            line: vec![[10.0, 100.0], [25.0, 100.0], [40.0, 100.0]],
            fallback: None,
        }
    );
    // A gap between the pieces: no shared edge, the straight segment.
    let apart = SavedTrack::new(vec![square(4, [10.0, 100.0]), square(7, [45.0, 100.0])]);
    let fallen = leg(&apart);
    assert_eq!(fallen.line, vec![[10.0, 100.0], [45.0, 100.0]]);
    assert_eq!(fallen.fallback, Some(Fallback::NoSharedEdge));
    // A crossed quad.
    let mut piece = square(7, [40.0, 100.0]);
    piece.corners.swap(2, 3);
    let crossed = SavedTrack::new(vec![square(4, [10.0, 100.0]), piece]);
    assert_eq!(leg(&crossed).fallback, Some(Fallback::NotConvex));
    // An anchor outside its quad.
    let mut outside = square(7, [40.0, 100.0]);
    outside.anchor = [40.0, 130.0];
    let outside = SavedTrack::new(vec![square(4, [10.0, 100.0]), outside]);
    assert_eq!(leg(&outside).fallback, Some(Fallback::AnchorOutside));
    // A leg to a built vertex is the player's straight segment, no badge.
    let built = Path::from_points(
        vec![0, BUILT_PIECE_BASE],
        vec![[10.0, 100.0, -5.0], [10.0, 160.0, 0.0]],
    )
    .expect("path");
    let leg = world_leg(&built, 0, &pair()).expect("leg");
    assert_eq!(leg.line, vec![[10.0, 100.0], [10.0, 160.0]]);
    assert_eq!(leg.fallback, None);
}

#[test]
fn a_gap_below_the_fixed_point_step_is_still_a_gap() {
    // Round 1 of PR 190: a tolerance of 0.01 units joined squares centred
    // at 9.996 and 40.004, whose edges are 0.008 apart.
    let near = SavedTrack::new(vec![square(4, [9.996, 100.0]), square(7, [40.004, 100.0])]);
    let leg = world_leg(&legacy_path(), 0, &near).expect("leg");
    assert_eq!(leg.fallback, Some(Fallback::NoSharedEdge));
}

#[test]
fn a_fallback_reaches_the_scene() {
    let apart = SavedTrack::new(vec![square(4, [10.0, 100.0]), square(7, [45.0, 100.0])]);
    let mut movement = Movement::new(legacy_path());
    movement.distance = movement.path.length() / 2.0;
    let (head, fallback) = head(SceneInput {
        trains: vec![train_input(&apart, &movement)],
        ..SceneInput::default()
    });
    assert_eq!(head, fixed_point([27.5, 100.0]));
    assert_eq!(fallback, Some(Fallback::NoSharedEdge));
}

fn rules() -> SessionRules {
    SessionRules {
        ticks_per_month: 50,
        months: 24,
        seed: 7,
        company: CompanyRules::default(),
        policy: CompetitorPolicy {
            start_tick: 10,
            interval_ticks: 10,
        },
    }
}

/// A session on the design pair: its saved route is the legacy path.
fn pair_session() -> Session {
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 3,
            cols: 3,
            heights: vec![10.0, 10.0, 10.0, 10.0, 0.0, 10.0, 10.0, 10.0, 10.0],
            nan_cells: 0,
            zero_cells: 1,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let path = legacy_path();
    let stop = |slot: usize, distance: f64| Stop {
        station: Station {
            slot,
            label: format!("S{slot}"),
        },
        distance,
        dwell_ticks: 0,
    };
    let schedule =
        Schedule::new(vec![stop(0, 0.0), stop(1, path.length())], path.length()).expect("schedule");
    Session::new(
        world,
        path,
        schedule,
        Consist {
            locomotive: "Loco".to_string(),
            cars: vec!["Car".to_string()],
        },
        rules(),
    )
    .expect("session")
}

#[test]
fn a_session_scene_carries_the_fallback_of_a_gapped_pair() {
    // Round 1 of PR 190: the scene from a session, not a hand-built input,
    // carries the reason. The second piece is moved 2 units east, so the
    // quads share no edge.
    let session = pair_session();
    let gapped = SavedTrack::new(vec![square(4, [10.0, 100.0]), square(7, [42.0, 100.0])]);
    let input = scene_input(&session, &gapped);
    assert_eq!(input.trains[0].fallback, Some(Fallback::NoSharedEdge));
    let (_, fallback) = head_of(input, session.player_train_id());
    assert_eq!(fallback, Some(Fallback::NoSharedEdge));
}

#[test]
fn a_session_scene_places_its_train_by_pose_at_every_tick() {
    let mut session = pair_session();
    let saved = pair();
    let mut seen = 0;
    for _ in 0..8 {
        let Some(train) = session.player_train() else {
            break;
        };
        let pose = train.movement.pose();
        let input = scene_input(&session, &saved);
        assert_eq!(
            input.terrain.as_ref().map(|t| (t.rows, t.cols)),
            Some((3, 3))
        );
        assert_eq!(input.saved_track.len(), 2);
        assert_eq!(input.saved_track[1].slot, 7);
        assert_eq!(input.trains.len(), 1);
        assert_eq!(input.trains[0].vehicles, 2);
        // On the pair's centre line, the leg's 30 world units: x = 10 + 30f,
        // z = 100 whatever the legacy third value.
        let (head, _) = head(input);
        assert_eq!(head, fixed_point([10.0 + 30.0 * pose.fraction, 100.0]));
        seen += 1;
        session.step();
    }
    assert!(seen > 2, "the train ran for several ticks");
}

/// On the private fixture, the saved player train is drawn inside the union
/// of the quads of its leg's two pieces at several ticks (design section 9,
/// "Saved train on its track").
#[test]
fn the_saved_train_is_drawn_on_its_pieces() {
    let (Some(home), Some(track)) = (
        std::env::var_os("RT3_HOME"),
        std::env::var_os("RT3_TRACK_SAVE"),
    ) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the saved-train check");
        return;
    };
    let bytes = std::fs::read(track).expect("save");
    let save = rt3_kit::save::from_bytes(&bytes).expect("save container");
    let cargo = engine::world::load_cargo(std::path::Path::new(&home)).expect("cargo");
    let (mut session, _) = Session::from_save_with_saved_route(
        &save,
        cargo,
        Consist {
            locomotive: "PlanetL".to_string(),
            cars: vec!["Flatbed".to_string(), "Boxcar".to_string()],
        },
        SaveConsistMode::Resolved { has_tender: true },
        rules(),
    )
    .expect("saved-route session");
    let saved = SavedTrack::from_collection(&save.track).expect("saved track");
    // Every leg of the saved route shares an edge exactly, so the scene
    // never falls back on it (and exact equality is the rule).
    let route = &session
        .player_train()
        .as_ref()
        .expect("a player train")
        .movement
        .path;
    for segment in 0..route.pieces.len() - 1 {
        let leg = world_leg(route, segment, &saved).expect("the leg's pieces");
        assert_eq!(leg.fallback, None, "leg {segment}");
        assert_eq!(leg.line.len(), 3, "leg {segment} bends at its shared edge");
    }
    assert!(route.pieces.len() > 2, "a route of several legs");
    let player = session.player_train_id();
    let inside = |point: WorldPoint, corners: &[WorldPoint; 4]| {
        // Within a sixteenth of a unit (the scene's fixed-point step).
        let sides: Vec<f64> = (0..4)
            .map(|k| {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                let edge = [b[0] - a[0], b[1] - a[1]];
                let length = (edge[0] * edge[0] + edge[1] * edge[1]).sqrt();
                (edge[0] * (point[1] - a[1]) - edge[1] * (point[0] - a[0])) / length
            })
            .collect();
        sides.iter().all(|side| *side >= -0.0625) || sides.iter().all(|side| *side <= 0.0625)
    };
    // Each running train, the player's and the competitor's, is drawn under
    // its own id with its head on its own leg's pieces (round 2 of PR 190:
    // the competitor's train could vanish from the scene unnoticed).
    let check = |movement: &Movement, id: usize, input: SceneInput, tick: u64| {
        let pose = movement.pose();
        let pieces = [
            movement.path.pieces[pose.segment],
            movement.path.pieces[(pose.segment + 1).min(movement.path.pieces.len() - 1)],
        ];
        let (head, fallback) = head_of(input, id);
        assert_eq!(fallback, None, "the saved chain's legs share their edges");
        let at = [head[0] as f64 / 16.0, head[1] as f64 / 16.0];
        assert!(
            pieces
                .iter()
                .any(|piece| inside(at, &saved.piece(*piece).expect("piece").corners)),
            "tick {tick}, train {id}: head {at:?} off pieces {pieces:?}"
        );
    };
    let (mut checked, mut competitor_checked) = (0, 0);
    for _ in 0..12 {
        let Some(train) = session.player_train() else {
            break;
        };
        check(
            &train.movement,
            player,
            scene_input(&session, &saved),
            session.tick(),
        );
        if let Some(competitor) = session.competitor_train() {
            check(
                &competitor.movement,
                COMPETITOR_TRAIN_ID,
                scene_input(&session, &saved),
                session.tick(),
            );
            competitor_checked += 1;
        }
        checked += 1;
        session.step_ticks(5);
    }
    assert!(competitor_checked > 0, "the competitor's train was drawn");
    assert!(checked >= 6, "the train ran for several checks: {checked}");
}

#[test]
fn the_centre_line_bends_through_the_shared_edge() {
    // The second piece is a parallelogram sharing the edge x = 25, its
    // centre at (40, 110): the leg runs (10, 100) → (25, 100) → (40, 110),
    // not straight between the centres.
    let bent = SavedTrack::new(vec![
        square(4, [10.0, 100.0]),
        SavedPieceGeometry {
            slot: 7,
            anchor: [40.0, 110.0],
            corners: [[25.0, 85.0], [55.0, 105.0], [55.0, 135.0], [25.0, 115.0]],
        },
    ]);
    let mut movement = Movement::new(legacy_path());
    movement.distance = movement.path.length() / 2.0;
    let (head, fallback) = head(SceneInput {
        trains: vec![train_input(&bent, &movement)],
        ..SceneInput::default()
    });
    assert_eq!(fallback, None);
    let second = (15.0f64 * 15.0 + 10.0 * 10.0).sqrt();
    let beyond = (15.0 + second) / 2.0 - 15.0;
    assert_eq!(
        head,
        fixed_point([
            25.0 + beyond * 15.0 / second,
            100.0 + beyond * 10.0 / second
        ])
    );
}

#[test]
fn the_fraction_applies_to_the_head_leg_only() {
    // Three pieces 30 world units apart whose legacy third values (0, 100,
    // 100) make the first leg about 104 legacy units and the second 30: a
    // head half way along the second leg is at world (55, 100), not at the
    // legacy distance's share of the whole line.
    let saved = SavedTrack::new(vec![
        square(1, [10.0, 100.0]),
        square(2, [40.0, 100.0]),
        square(3, [70.0, 100.0]),
    ]);
    let path = Path::from_points(
        vec![0, 1, 2],
        vec![
            [10.0, 100.0, 0.0],
            [40.0, 100.0, 100.0],
            [70.0, 100.0, 100.0],
        ],
    )
    .expect("path");
    let mut movement = Movement::new(path);
    movement.distance = movement.path.cumulative[1] + 15.0;
    let pose = movement.pose();
    assert_eq!((pose.segment, pose.fraction), (1, 0.5));
    let (head, _) = head(SceneInput {
        trains: vec![train_input(&saved, &movement)],
        ..SceneInput::default()
    });
    assert_eq!(head, fixed_point([55.0, 100.0]));
}

/// Another company's railway (#420): what lies on the ground is among the saved pieces,
/// each sharing an edge with the next to the bit, and what does not is a path numbered
/// apart from the player's.
#[test]
fn anothers_railway_is_told_from_the_players() {
    use engine::bridge::BridgeKind;
    use engine::freight::{Cargo, Freight, FreightMap, Ground, Land};
    use engine::standing::{Carrier, Layout, Line, Piece, Railway, Railways};
    let world = World {
        map_name: "standing".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 20,
            cols: 20,
            heights: vec![10.0; 400],
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let line = |z: f64| {
        let tunnel = Piece::of(Carrier::Built(BridgeKind::Tunnel), Layout::Double, false);
        let pieces = vec![
            Piece::plain(),
            Piece::plain(),
            tunnel,
            tunnel,
            Piece::plain(),
        ];
        let points = (0..=5).map(|index| [300.0 + 40.0 * f64::from(index), z]);
        Line::new(points.collect(), vec![14.5; 6], pieces, [None, None]).expect("a line")
    };
    let railway = |company, z| Railway {
        company,
        name: format!("Company {company}"),
        lines: vec![line(z)],
        ..Railway::default()
    };
    let rules = SessionRules {
        ticks_per_month: 28,
        months: 12,
        seed: 0,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let land = Land {
        cols: 20,
        rows: 20,
        heights: vec![10.0; 400],
        classes: vec![0; 400],
    };
    let mail = Cargo {
        name: "Mail".to_string(),
        price: 80_000.0,
        factor: 0.1,
        from_year: 1800,
        offered: true,
        express: true,
    };
    let map = FreightMap {
        ground: Ground::new(&land).expect("ground"),
        cargo: vec![mail],
        kinds: Vec::new(),
        buildings: Vec::new(),
        start_year: 1900,
        economy: 2,
        opening: Vec::new(),
    };
    let cells = map.ground.cells();
    let opening = engine::carriage::Opening {
        bodies: None,
        freight: Freight::new(map, 1, 1).expect("freight"),
        owners: vec![1; cells],
        regions: Default::default(),
        speeds: Default::default(),
        looks: Default::default(),
        names: Default::default(),
    };
    let session = Session::from_map(world, 1900, rules)
        .and_then(|session| session.with_freight(opening))
        .and_then(|session| session.with_trains())
        .and_then(|session| {
            session.with_railways(Railways {
                own: Some(railway(1, 400.0)),
                others: vec![railway(2, 700.0)],
                ..Railways::default()
            })
        })
        .expect("two railways");
    let input = scene_input(&session, &SavedTrack::new(Vec::new()));
    assert_eq!(input.saved_track.len(), 3);
    let [first, second] = [&input.saved_track[0], &input.saved_track[1]];
    assert_eq!(
        [first.corners[3], first.corners[2]],
        [second.corners[0], second.corners[1]]
    );
    let (others, own): (Vec<_>, Vec<_>) =
        (input.player_track.iter()).partition(|path| path.path >= scene::OTHERS_TRACK);
    assert_eq!((others.len(), own.len()), (1, 1));
    assert_eq!(others[0].points[0], [380.0, 700.0]);
    assert_eq!(others[0].raised[0].bridge, Some(BridgeKind::Tunnel));
    assert_eq!(own[0].points, line(400.0).points());
    assert_eq!(own[0].raised[0].bridge, Some(BridgeKind::Tunnel));
}
