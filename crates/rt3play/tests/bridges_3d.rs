//! Bridges in the 3D view without an installation (#377): the declared deck and
//! its rails stand over the water, nothing of the track lies on it, and a train
//! runs on the deck. With one, each span is a model of the original's.

use client_core::scene::{Beside, BridgeKind, Item, FIXED_PER_UNIT};
use client_core::session_scene::SavedTrack;
use client_core::view::ViewState;
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{Session, SessionOrder, SessionRules, BUILT_STATION_BASE};
use engine::track::OpenWater;
use engine::world::World;
use raster2d::{palette, Frame};
use rt3_kit::terrain::HeightGrid;
use rt3play::assets::Assets;
use rt3play::{Projection, SessionHost};
use std::path::PathBuf;
use std::rc::Rc;

const SIDE: u32 = 400;

/// Two stations and a line between them over `cells` cells of water from x = 21
/// cells on, with a train under way on it.
fn railway(cells: usize, bridges: bool) -> Session {
    let (rows, cols) = (40, 70);
    let heights = (0..rows * cols)
        .map(|index| match (21..20 + cells).contains(&(index % cols)) {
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
            zero_cells: (cells - 1) * rows,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 400,
        seed: 1,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let mut session = Session::from_map(world, 1900, rules).unwrap();
    if bridges {
        session = session.with_bridges(OpenWater::everywhere()).unwrap();
    }
    for x in [900.0, 4500.0] {
        let at = [x, 1800.0];
        session
            .apply(SessionOrder::BuildTracksideStation {
                at,
                heading: 0.0,
                size: Default::default(),
            })
            .unwrap();
    }
    let track = engine::track::station_track([900.0, 1800.0], 0.0)[2];
    let far = engine::track::station_track([4500.0, 1800.0], 0.0)[0];
    let end = |path, end| Some(engine::track::Join::CommittedEnd { path, end });
    session
        .apply(SessionOrder::BuildTrackPath(
            engine::track::BuildTrackPath {
                points: vec![track, far],
                joins: [end(0, 1), end(1, 0)],
            },
        ))
        .unwrap();
    session
        .apply(SessionOrder::BuyTrain {
            locomotive: "PlanetL".to_string(),
            cars: vec!["Boxcar".to_string(); 2],
        })
        .unwrap();
    session
        .apply(SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![BUILT_STATION_BASE, BUILT_STATION_BASE + 1],
            dwell_ticks: 1,
        })
        .unwrap();
    session
}

/// Where the line lies, and the middle of the water.
const LINE: f64 = 1800.0 + engine::track::STATION_TRACK_OFFSET;

fn middle(cells: usize) -> f64 {
    (20.0 + cells as f64 / 2.0) * 92.0
}

fn host(session: Session, cells: usize, px: u32) -> SessionHost {
    let mut view = ViewState::at([middle(cells), LINE], px).expect("a zoom");
    // From the side of the line.
    view.turn(0 - i32::from(view.yaw()), 0);
    SessionHost::new(session, SavedTrack::default(), view, SIDE, SIDE)
        .with_projection(Projection::ThreeD)
}

fn colour(frame: &Frame, (x, y): (f64, f64)) -> [u8; 3] {
    let at = (y as usize * SIDE as usize + x as usize) * 4;
    [frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]]
}

/// The pixel over a point of the line at a height.
fn pixel(host: &SessionHost, x: f64, height: f64) -> (f64, f64) {
    let steps = |value: f64| (value * FIXED_PER_UNIT as f64).round() as i64;
    let camera = host.camera().expect("a camera");
    camera.pixel([steps(x), steps(height), steps(LINE)])
}

#[test]
fn track_over_water_is_drawn_on_a_deck_and_not_on_the_water() {
    for (cells, level) in [(5, 40.0), (12, 120.0)] {
        let railway = railway(cells, true);
        for px in [8, 32, 64] {
            let host = host(railway.clone(), cells, px);
            let frame = host.frame().expect("a frame");
            let mut least = usize::MAX;
            for part in [-0.3, -0.12, 0.17, 0.31] {
                let x = middle(cells) + part * cells as f64 * 92.0;
                let near = |height: f64| {
                    let (px_x, px_y) = pixel(&host, x, height);
                    (-1..=1)
                        .filter(|dy| {
                            colour(&frame, (px_x, px_y + f64::from(*dy))) != palette::WATER
                        })
                        .count()
                };
                least = least.min(near(level + 1.0));
                // At a zoom that tells them apart, the water is clear.
                if px == 64 {
                    assert_eq!(near(0.0), 0, "{cells} cells at {px}, {part}");
                }
            }
            assert!(least > 0, "{cells} cells at {px}: no deck");
        }
    }
    // A game without bridges keeps its track on the water.
    let host = host(railway(5, false), 5, 64);
    let frame = host.frame().expect("a frame");
    let on_water = pixel(&host, middle(5) + 60.0, 2.0);
    assert_ne!(colour(&frame, on_water), palette::WATER);
}

#[test]
fn a_train_runs_on_the_deck() {
    let cells = 5;
    let mut session = railway(cells, true);
    let head = |session: &Session| {
        let train = session.player_train().as_ref().expect("under way");
        train.movement.position().1[0]
    };
    while head(&session) < middle(cells) {
        session.step();
    }
    let host = host(session, cells, 128);
    let scene = host.scene();
    let raised = scene
        .items
        .iter()
        .find_map(|item| match item {
            Item::Train { raised, .. } => Some(raised.clone()),
            _ => None,
        })
        .expect("a train");
    assert_eq!(raised.len(), 3);
    assert!(raised.iter().flatten().all(|on| *on == Some([40 * 16; 2])));
    // Its body, above the deck.
    let frame = host.frame().expect("a frame");
    let x = head(host.session()) - 12.0;
    let [r, g, b] = colour(&frame, pixel(&host, x, 40.0 + 12.0));
    assert!(b > r && b > g && [r, g, b] != palette::WATER, "{r} {g} {b}");
}

#[test]
fn the_originals_models_stand_for_every_span() {
    let Some(root) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the bridges' models");
        return;
    };
    let assets = Rc::new(Assets::load(&root, &[]).expect("the models"));
    for (cells, kind) in [(5, BridgeKind::Wood), (12, BridgeKind::Suspension)] {
        let host = host(railway(cells, true), cells, 32).with_assets(Rc::clone(&assets));
        let scene = host.scene();
        let deck = scene
            .items
            .iter()
            .find_map(|item| match item {
                Item::PlayerTrack { raised, .. } => {
                    raised.iter().find(|one| one.bridge == Some(kind))
                }
                _ => None,
            })
            .expect("a deck");
        let units = |steps: i64| steps as f64 / FIXED_PER_UNIT as f64;
        let (from, to) = (deck.points[0], deck.points[deck.points.len() - 1]);
        let spans = client_core::scene::spans(kind, units(to[0] - from[0]));
        let mut found = Vec::new();
        for item in &scene.items {
            let Item::Model {
                beside: Beside::Bridge { span, .. },
                positions,
                ..
            } = item
            else {
                continue;
            };
            found.push(*span);
            // About the deck, and not past its ends by more than their piers.
            for [x, _, z] in positions {
                assert!((units(*z) - LINE).abs() < 40.0);
                assert!(units(*x) > units(from[0]) - 12.0 && units(*x) < units(to[0]) + 12.0);
            }
        }
        found.sort_unstable();
        found.dedup();
        assert_eq!(found, (0..spans.len()).collect::<Vec<_>>());
    }
}
