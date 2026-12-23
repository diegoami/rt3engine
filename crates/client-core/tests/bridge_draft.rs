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
