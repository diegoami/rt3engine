//! The visual plan's V4 over an authored fixture, with no installation:
//! known building types, an unknown one and a station stand apart in the 3D
//! view, an unknown type is never drawn as the station, and a town without
//! dwellings is marked by the authored houses, which give way to what is
//! built and leave the session as it was.

mod common;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use client_core::scene::{
    self, Beside, BuildingKind, Extent, FootprintInput, Item, Model, ModelInput, Orientation,
    SceneInput, TerrainInput, TerrainLayer, Texture,
};
use client_core::view::ViewState;
use engine::session::Place;
use raster3d::Camera3;
use rt3play::world::{buildings, BuildingModels, Sight, TownHouses};

const SIDE: usize = 24;
const PX_PER_CELL: u32 = 32;

fn camera(at: [f64; 2], px_per_cell: u32) -> Camera3 {
    let view = ViewState::at(at, px_per_cell).expect("a zoom");
    Camera3::of(&view, 640, 400).expect("a camera")
}

/// A box of one colour with a peak over it: `half` its half width, its
/// height `tall`.
fn peaked(colour: [u8; 3], half: i64, tall: i64) -> Rc<Model> {
    let texture =
        Texture::new(vec![(1, vec![colour[0], colour[1], colour[2], 255])]).expect("a texture");
    let (h, t) = (half * 16, tall * 16);
    let positions = vec![[-h, -h, 0], [h, -h, 0], [h, h, 0], [-h, h, 0], [0, 0, t]];
    let faces = vec![[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
    let uv = vec![[[0, 0]; 3]; faces.len()];
    Rc::new(Model::new(positions, faces, uv, texture).expect("a model"))
}

const MILL: [u8; 3] = [200, 40, 200];
const CHAPEL: [u8; 3] = [40, 200, 200];
const STATION: [u8; 3] = [230, 200, 20];

fn models() -> BuildingModels {
    BuildingModels::new(
        [
            ("Mill".to_string(), peaked(MILL, 40, 40)),
            ("Chapel".to_string(), peaked(CHAPEL, 20, 90)),
        ],
        Some(peaked(STATION, 30, 60)),
    )
}

fn footprint(slot: usize, kind: BuildingKind, centre: [f64; 2]) -> FootprintInput {
    FootprintInput {
        slot,
        kind,
        centre,
        heading: 0.5,
        half_extent: [40.0, 40.0],
        orientation: Orientation::Declared,
        extent: Extent::Declared,
    }
}

fn terrain() -> TerrainInput {
    TerrainInput {
        rows: SIDE,
        cols: SIDE,
        heights: vec![10.0; SIDE * SIDE],
        water: None,
    }
}

fn layer(input: &TerrainInput) -> TerrainLayer {
    scene::build(&SceneInput {
        terrain: Some(input.clone()),
        ..SceneInput::default()
    })
    .terrain
    .expect("a terrain")
}

/// The pixels a slot changes: the frame with it against the frame without.
fn silhouette(slot: usize) -> HashSet<(u32, u32, [u8; 3])> {
    let (footprints, types) = mixed();
    let draw = |footprints: Vec<FootprintInput>| {
        let terrain = terrain();
        let sight = Sight::new(camera([1100.0, 1100.0], PX_PER_CELL), PX_PER_CELL);
        let models = buildings(
            &footprints,
            &types,
            &models(),
            Some(&layer(&terrain)),
            Some(&sight),
        );
        let scene = scene::build(&SceneInput {
            terrain: Some(terrain),
            footprints,
            models,
            ..SceneInput::default()
        });
        raster3d::render(&scene, &camera([1100.0, 1100.0], PX_PER_CELL))
    };
    let whole = draw(footprints.clone());
    let without = draw(
        footprints
            .into_iter()
            .filter(|footprint| footprint.slot != slot)
            .collect(),
    );
    let mut pixels = HashSet::new();
    for y in 0..whole.height {
        for x in 0..whole.width {
            if whole.pixel(x, y) != without.pixel(x, y) {
                pixels.insert((x, y, whole.pixel(x, y)));
            }
        }
    }
    pixels
}

/// Two known types, one no record answers to, and a station of a type
/// with no record, far enough apart to be seen whole.
fn mixed() -> (Vec<FootprintInput>, HashMap<usize, &'static str>) {
    (
        vec![
            footprint(1, BuildingKind::Building, [900.0, 1100.0]),
            footprint(2, BuildingKind::Building, [1100.0, 1100.0]),
            footprint(3, BuildingKind::Building, [1300.0, 1100.0]),
            footprint(4, BuildingKind::Station, [1100.0, 1350.0]),
        ],
        HashMap::from([
            (1, "Mill"),
            (2, "chapel"),
            (3, "Unheard Of Works"),
            (4, "OddStationSml"),
        ]),
    )
}

/// Whether a pixel is a shade of `colour`: its channels in the same order
/// of size and in proportion.
fn shade_of(pixel: [u8; 3], colour: [u8; 3]) -> bool {
    let brightest = |of: [u8; 3]| i32::from(of.into_iter().max().unwrap_or(1).max(1));
    (0..3).all(|channel| {
        let (a, b) = (
            i32::from(pixel[channel]) * 100 / brightest(pixel),
            i32::from(colour[channel]) * 100 / brightest(colour),
        );
        (a - b).abs() <= 3
    })
}

#[test]
fn an_unknown_type_is_never_the_station_and_every_kind_has_its_own_silhouette() {
    let (footprints, types) = mixed();
    let models = models();
    let station = models
        .of(BuildingKind::Station, "OddStationSml")
        .expect("the default station");
    let placed = buildings(&footprints, &types, &models, Some(&layer(&terrain())), None);
    let model_of = |slot: usize| {
        placed
            .iter()
            .find(|model| model.beside == Beside::Footprint { slot })
            .map(|model| &model.model)
    };
    assert!(
        model_of(3).is_none(),
        "an unknown type keeps its declared box; drawn as the station: {}",
        model_of(3).is_some_and(|model| Rc::ptr_eq(model, station))
    );
    assert!(model_of(4).is_some_and(|model| Rc::ptr_eq(model, station)));
    assert_eq!(placed.len(), 3);

    let seen = [1, 2, 3, 4].map(silhouette);
    for (pixels, colour) in seen
        .iter()
        .zip([Some(MILL), Some(CHAPEL), None, Some(STATION)])
    {
        assert!(pixels.len() > 100, "{} pixels", pixels.len());
        for (name, other) in [("mill", MILL), ("chapel", CHAPEL), ("station", STATION)] {
            let share = pixels
                .iter()
                .filter(|(_, _, pixel)| shade_of(*pixel, other))
                .count();
            if colour == Some(other) {
                assert!(share * 10 > pixels.len() * 9, "its own {name}: {share}");
            } else {
                assert_eq!(share, 0, "no pixel of the {name}");
            }
        }
    }
    // Apart by shape too, not by colour alone: how wide and how high.
    let spans = seen.each_ref().map(|pixels| {
        let span = |of: &dyn Fn(&Pixel) -> u32| {
            let (low, high) = (pixels.iter().map(of).min(), pixels.iter().map(of).max());
            high.unwrap_or(0) - low.unwrap_or(0)
        };
        (span(&|pixel| pixel.0), span(&|pixel| pixel.1))
    });
    for (index, one) in spans.iter().enumerate() {
        for other in &spans[index + 1..] {
            let apart = one.0.abs_diff(other.0) + one.1.abs_diff(other.1);
            assert!(apart >= 4, "{one:?} and {other:?} look alike");
        }
    }
}

#[test]
fn a_building_too_small_to_tell_or_out_of_the_frame_keeps_its_box() {
    let (footprints, types) = mixed();
    let count = |at: [f64; 2], px_per_cell: u32| {
        buildings(
            &footprints,
            &types,
            &models(),
            Some(&layer(&terrain())),
            Some(&Sight::new(camera(at, px_per_cell), px_per_cell)),
        )
        .len()
    };
    assert_eq!(count([1100.0, 1100.0], PX_PER_CELL), 3);
    // The station stays, whatever the zoom and wherever it is.
    assert_eq!(count([1100.0, 1100.0], 1), 1);
    assert_eq!(count([9000.0, 9000.0], PX_PER_CELL), 1);
}

fn place(at: [f64; 2]) -> Place {
    Place {
        name: "Fixture".to_string(),
        at,
    }
}

fn marker(
    footprints: &[FootprintInput],
    types: &HashMap<usize, &str>,
    track: &[Vec<[f64; 2]>],
    terrain: &TerrainInput,
) -> Vec<ModelInput> {
    let at = [1100.0, 1100.0];
    TownHouses::new().stand(
        &[place(at)],
        footprints,
        types,
        track,
        &layer(terrain),
        &Sight::new(camera(at, PX_PER_CELL), PX_PER_CELL),
    )
}

#[test]
fn a_town_without_dwellings_is_marked_and_the_marker_gives_way() {
    let none = HashMap::new();
    let whole = marker(&[], &none, &[], &terrain());
    assert_eq!(whole.len(), 18);
    assert!(whole
        .iter()
        .all(|house| house.beside == Beside::Town { town: 0 }));

    // The houses stand out from the bare ground.
    let draw = |models: Vec<ModelInput>| {
        raster3d::render(
            &scene::build(&SceneInput {
                terrain: Some(terrain()),
                models,
                ..SceneInput::default()
            }),
            &camera([1100.0, 1100.0], PX_PER_CELL),
        )
    };
    let (town, bare) = (draw(whole.clone()), draw(Vec::new()));
    let changed = town
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(bare.rgba.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    assert!(changed > 2_000, "the town covers {changed} pixels");

    // A dwelling of the map's own is the town; a works is not, nor is a
    // type whose name only sounds like one.
    let own = [footprint(9, BuildingKind::Building, [1200.0, 1100.0])];
    for (name, marked) in [
        ("TudorHouse03", false),
        ("Mill", true),
        ("SchoolHouse", true),
        ("Warehouse", true),
    ] {
        let types = HashMap::from([(9, name)]);
        assert_eq!(
            !marker(&own, &types, &[], &terrain()).is_empty(),
            marked,
            "{name}"
        );
    }

    // What is built takes the places it needs, and no other house moves.
    let station = [footprint(9, BuildingKind::Station, [1140.0, 1140.0])];
    let types = HashMap::from([(9, "ClpbrdStationSml")]);
    let line = vec![[700.0, 1000.0], [1500.0, 1200.0]];
    for left in [
        marker(&station, &types, &[], &terrain()),
        marker(&[], &none, std::slice::from_ref(&line), &terrain()),
    ] {
        assert!((6..18).contains(&left.len()), "{} are left", left.len());
        assert!(left.iter().all(|house| whole.contains(house)));
    }

    // No house stands in the water.
    let mut coast = terrain();
    for (index, height) in coast.heights.iter_mut().enumerate() {
        if index % SIDE >= 13 {
            *height = 0.0;
        }
    }
    let dry = marker(&[], &none, &[], &coast);
    assert!((4..18).contains(&dry.len()), "{} on land", dry.len());
    assert!(dry.iter().all(|house| house.at[0] < 12.0 * 92.0));
}

/// Through the host: the marker shows in the 3D view with no installation,
/// and drawing it changes nothing a session keeps.
#[test]
fn the_host_marks_its_towns_and_leaves_the_session_alone() {
    let mut host = rt3play::SessionHost::new(
        common::session(),
        client_core::session_scene::SavedTrack::new(Vec::new()),
        ViewState::new([0.0, 0.0], 1),
        640,
        400,
    )
    .with_projection(rt3play::Projection::ThreeD);
    let digest = host.session().state_digest();
    let site = host.session().track_site().clone();
    let towns = |host: &rt3play::SessionHost| {
        host.scene()
            .items
            .iter()
            .filter(|item| {
                matches!(
                    item,
                    Item::Model {
                        beside: Beside::Town { .. },
                        ..
                    }
                )
            })
            .count()
    };
    let at = host.session().places()[0].at;
    host.look_at(at);
    host.input(client_core::input::InputEvent::Zoom {
        steps: 2,
        anchor_world: at,
    });
    assert!(towns(&host) > 0, "the town is marked");
    host.frame().expect("drawable");
    assert_eq!(host.session().state_digest(), digest);
    assert_eq!(host.session().track_site(), &site);
    assert!(host.orders().is_empty());
    host.toggle_view();
    assert_eq!(towns(&host), 0, "the 2D view has its own marks");
}

/// A pixel of a frame: where it is and its colour.
type Pixel = (u32, u32, [u8; 3]);
