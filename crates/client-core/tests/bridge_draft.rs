//! The draft of a path over water (#377): what the track tool says of it while
//! it is laid, and the scene's lines and spans for it. The map is land at
//! height 20 with eight cells of open water.

use client_core::input::Gesture;
use client_core::scene::{self, spans, BridgeKind, Item, SceneInput, SpanPart};
use client_core::session_scene::{draft_input, scene_input, SavedTrack};
use client_core::track::{Outcome, TrackTool};
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{Session, SessionOrder, SessionRules};
use engine::track::{OpenWater, Refusal};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

fn session(year: u32) -> Session {
    let (rows, cols) = (40, 60);
    let heights = (0..rows * cols)
        .map(|index| match (21..28).contains(&(index % cols)) {
            true => 0.0,
            false => 20.0,
        })
        .collect();
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows,
            cols,
            heights,
            nan_cells: 0,
            zero_cells: 7 * rows,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 24,
        seed: 1,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    Session::from_map(world, year, rules)
        .unwrap()
        .with_bridges(OpenWater::everywhere())
        .unwrap()
}

fn click(world: [f64; 2]) -> Gesture {
    Gesture::Click { world, count: 1 }
}

#[test]
fn the_preview_says_when_a_crossing_waits_for_its_year() {
    for (year, waits) in [(1894, true), (1895, false)] {
        let session = session(year);
        let world = session.track_world();
        let mut tool = TrackTool::default();
        assert_eq!(tool.gesture(click([1200.0, 1500.0]), &world, 1.0), None);
        // Over the water the far bank is still to come; before its year that
        // would not help.
        let preview = |x: f64| tool.preview([x, 1500.0], &world, 1.0);
        let over = matches!(preview(2300.0), Some(Refusal::InWater { point: 1 }));
        assert_eq!(over, !waits);
        let wide = |refusal| matches!(refusal, Some(Refusal::OpenWater { .. }));
        assert_eq!(wide(preview(2550.0)), waits);
        assert_eq!(wide(preview(3400.0)), waits);
        assert_eq!(preview(3400.0).is_none(), !waits);
        tool.gesture(click([3400.0, 1500.0]), &world, 1.0);
        let laid = tool.gesture(Gesture::Commit, &world, 1.0);
        assert_eq!(matches!(laid, Some(Outcome::Order(_))), !waits, "{laid:?}");
    }
}

#[test]
fn a_draft_has_the_shape_the_built_bridge_will_have() {
    let mut session = session(1900);
    let points = vec![[1000.0, 1500.0], [3600.0, 1500.0]];
    let draft = draft_input(0, points.clone(), &session.track_world());
    let kinds: Vec<Option<BridgeKind>> = draft.raised.iter().map(|one| one.bridge).collect();
    assert_eq!(kinds, [None, Some(BridgeKind::Suspension), None]);
    session
        .apply(SessionOrder::BuildTrackPath(
            engine::track::BuildTrackPath {
                points,
                joins: [None, None],
            },
        ))
        .unwrap();
    let built = scene_input(&session, &SavedTrack::default());
    assert_eq!(built.player_track[0].raised, draft.raised);
    let scene = scene::build(&SceneInput {
        draft_track: vec![draft],
        ..SceneInput::default()
    });
    let Item::PlayerTrack { raised, draft, .. } = &scene.items[0] else {
        panic!("a path");
    };
    assert!(draft);
    // The deck: 120 units up, over both banks.
    let [x0, height, _] = raised[1].points[0];
    assert_eq!(height, 120 * 16);
    assert!(x0 <= 1840 * 16 && raised[1].points[1][0] >= 2576 * 16);
    assert_eq!((raised[1].from.0, raised[1].to.0), (0, 0));
}

#[test]
fn a_bridge_is_divided_as_the_original_divides_it() {
    // The two suspension bridges of the shipped maps have 34 and 54 pieces.
    for (pieces, sections, end) in [(20, 0, 10), (34, 1, 14), (54, 3, 14)] {
        let length = f64::from(pieces) * 33.3;
        let all = spans(BridgeKind::Suspension, length);
        assert_eq!(all.len(), sections + 2);
        let first = SpanPart::End {
            pieces: 10,
            last: false,
        };
        let last = SpanPart::End {
            pieces: end,
            last: true,
        };
        assert_eq!((all[0].part, all[all.len() - 1].part), (first, last));
        assert_eq!(all[0].from, 0.0);
        assert_eq!(all[all.len() - 1].to, length);
        assert!(all.windows(2).all(|pair| pair[0].to == pair[1].from));
    }
    let wood = spans(BridgeKind::Wood, 4.0 * 33.3);
    assert_eq!(wood.len(), 2);
}

/// Track laid in a way of its own (#427): the tool's order says so, the draft has the shape
/// of what is built, and the tool's network and the session's are one.
#[test]
fn a_double_draft_is_what_the_session_lays() {
    use engine::laying::{BridgeChoice, Laying, Tunnels};
    let mut session = session(1900);
    let laying = Laying {
        double: true,
        bridge: BridgeChoice::Steel,
        tunnels: Tunnels::Average,
        valleys: Tunnels::Average,
        overpasses: true,
        electric: false,
        rivers: false,
    };
    let mut tool = TrackTool::default();
    let points = [[1000.0, 1500.0], [1800.0, 1500.0]];
    let laid = {
        let world = session.track_world_for(laying);
        tool.gesture(click(points[0]), &world, 1.0);
        tool.gesture(click(points[1]), &world, 1.0);
        tool.gesture(Gesture::Commit, &world, 1.0)
    };
    let Some(Outcome::Laid(path, used)) = laid else {
        panic!("{laid:?}");
    };
    // On dry, level ground nothing but the second track is made use of.
    let double = Laying {
        double: true,
        ..Laying::default()
    };
    assert_eq!(used, double);
    let draft = draft_input(0, path.points.clone(), &session.track_world_for(laying));
    let long = 800.0;
    assert_eq!(draft.double, [[0.0, long]]);
    let order = SessionOrder::LayTrack { path, laying: used };
    session.apply(order).unwrap();
    assert_eq!(tool.network(), session.network());
    let built = scene_input(&session, &SavedTrack::default());
    assert_eq!(built.player_track[0].double, draft.double);
    let scene = scene::build(&built);
    let Item::PlayerTrack { double, .. } = &scene.items[0] else {
        panic!("a path");
    };
    assert_eq!(double, &[((0, 0), (0, 800 * 16))]);
}

/// A train on two tracks is drawn on the right one, and gets there and back within a piece.
#[test]
fn a_train_keeps_to_its_own_of_two_tracks() {
    use client_core::scene::LANE;
    use client_core::session_scene::{train_input, DrawnTrain};
    use engine::movement::Path;
    use engine::schedule::{Consist, Schedule, Station, Stop, Train};
    use engine::session::BUILT_PIECE_BASE;
    let base = BUILT_PIECE_BASE;
    let path = |way: [f64; 2]| {
        let points = way.map(|x| [x, 500.0, 0.0]).to_vec();
        Path::from_points(vec![base, base + 1], points).expect("a way")
    };
    let head = |way: [f64; 2], distance: f64| {
        let path = path(way);
        let stop = |slot: usize, distance: f64| Stop {
            station: Station {
                slot,
                label: String::new(),
            },
            distance,
            dwell_ticks: 0,
        };
        let long = path.length();
        let schedule = Schedule::new(vec![stop(0, 0.0), stop(1, long)], long).expect("two stops");
        let consist = Consist {
            locomotive: "Quick".to_string(),
            cars: Vec::new(),
        };
        let train = Train::new(consist, schedule, path).expect("a trip");
        let drawn = DrawnTrain {
            seeders: 0,
            id: 1,
            train: &train,
            distance,
            aside: false,
            double: vec![[200.0, 600.0]],
        };
        let input = train_input(&drawn, &SavedTrack::default()).expect("it is placed");
        let scene = scene::build(&SceneInput {
            trains: vec![input],
            ..SceneInput::default()
        });
        let Item::Train { head, .. } = &scene.items[0] else {
            panic!("a train");
        };
        head.map(|part| part as f64 / 16.0)
    };
    // Eastward the right side is south; westward it is north.
    let [x, z] = head([1_000.0, 2_000.0], 400.0);
    assert!((x - 1_400.0).abs() < 1.0 && (z - 500.0 - LANE).abs() < 0.1);
    let [x, z] = head([2_000.0, 1_000.0], 400.0);
    assert!((x - 1_600.0).abs() < 1.0 && (z - 500.0 + LANE).abs() < 0.1);
    // Before it, on the line; and half way over in the middle of the first piece.
    assert_eq!(head([1_000.0, 2_000.0], 150.0), [1_150.0, 500.0]);
    let [_, z] = head([1_000.0, 2_000.0], 200.0 + 33.3 / 2.0);
    assert!((z - 500.0 - LANE / 2.0).abs() < 0.1, "{z}");
}
