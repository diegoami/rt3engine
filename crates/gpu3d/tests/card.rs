//! What the card draws, on a program that acts as one (Mesa's, where it is
//! installed). Where there is none these tests say so and check nothing.

use std::rc::Rc;

use client_core::scene::{
    self, Model, ModelInput, SceneInput, TerrainLayer, Texture, CELL_UNITS, FIXED_PER_UNIT,
    TEXTURE_FIXED_PER_UNIT,
};
use client_core::view::ViewState;
use gpu3d::{
    daylight, Camera3, Card, Country, Daylight, Frame, Lamp, Line, Part, Planted, Puff, Smoke,
    Still, Thing, Which, Worn,
};
use raster3d::{Layer, Rgb, Solid, Strip};

const SIDE: usize = 33;
const MIDDLE: f64 = 16.0 * CELL_UNITS as f64;
const WIDE: u32 = 320;
const HIGH: u32 = 240;

/// The card, or a line that says that there is none.
fn card() -> Option<Card> {
    match Card::find(Which::Any) {
        Ok(card) => Some(card),
        Err(reason) => {
            println!("skipped: {reason}");
            None
        }
    }
}

/// The same as a real card draws, with four samples a pixel, and with one.
fn cards() -> Vec<Card> {
    if card().is_none() {
        return Vec::new();
    }
    // Each asked for by its number: a real card takes four by itself (#768).
    let with = |samples| Card::find_with(Which::Any, Some(samples)).expect("the same card again");
    vec![with(1), with(4)]
}

fn level(height: i64) -> TerrainLayer {
    TerrainLayer {
        rows: SIDE,
        cols: SIDE,
        heights: vec![height * FIXED_PER_UNIT; SIDE * SIDE],
        water: vec![false; SIDE * SIDE],
        by_cell: true,
    }
}

fn camera(terrain: &TerrainLayer, zoom: u32, yaw: u8, pitch: u8) -> Camera3 {
    let view = ViewState::at([MIDDLE, MIDDLE], zoom).unwrap();
    let camera = Camera3::new(&view, yaw, pitch, WIDE, HIGH).unwrap();
    camera.with_lens(1.0, Some(terrain))
}

fn stand(card: &mut Card, things: &[Thing], solids: &[Solid], lines: &[Line]) {
    let still = Still {
        things,
        solids,
        kinds: &[],
        trees: &[],
        smoke: &[],
        lamps: &[],
        lines,
    };
    card.stand(&still).unwrap();
}

fn at(frame: &Frame, x: f64, y: f64) -> Rgb {
    let (x, y) = (x as usize, y as usize);
    let from = (y * frame.width as usize + x) * 4;
    [0, 1, 2].map(|channel| frame.rgba[from + channel])
}

fn near(a: Rgb, b: Rgb, by: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= by)
}

/// A face of one colour lying level at a height, `half` units to each side.
fn plate([x, z]: [f64; 2], height: f64, half: f64, colour: Rgb) -> [Solid; 2] {
    let corner = |east: f64, north: f64| {
        [x + east * half, height, z + north * half]
            .map(|value| (value * FIXED_PER_UNIT as f64) as i64)
    };
    let (a, b) = (corner(-1.0, -1.0), corner(1.0, -1.0));
    let (c, d) = (corner(1.0, 1.0), corner(-1.0, 1.0));
    [[a, b, c], [a, c, d]].map(|corners| Solid {
        corners,
        colour,
        sieve: false,
    })
}

/// Level ground of one colour, with a sheet of particles that is white all over.
fn meadow(land: Rgb) -> Country {
    let white = Texture::new(vec![(8, vec![255; 8 * 8 * 4])]).unwrap();
    let [red, green, blue] = land;
    Country {
        picture: Some((1, vec![red, green, blue, 255])),
        smoke: Some(Rc::new(white)),
        ..Country::default()
    }
}

fn about(card: &mut Card, smoke: &[Smoke]) {
    let still = Still {
        things: &[],
        solids: &[],
        kinds: &[],
        trees: &[],
        smoke,
        lamps: &[],
        lines: &[],
    };
    card.stand(&still).unwrap();
}

/// Earth is worn where it is said, as the ground lies, and is whole again when it is not;
/// a map of colours has none.
#[test]
fn earth_is_worn_about_a_building_and_nowhere_else() {
    for mut card in cards() {
        let terrain = level(0);
        let camera = camera(&terrain, 128, 0, 7);
        let meadow = Country {
            picture: Some((256, [80, 120, 60, 255].repeat(256 * 256))),
            ..Country::default()
        };
        card.country(&terrain, &meadow).unwrap();
        stand(&mut card, &[], &[], &[]);
        let before = card.draw(&camera, 0.0).unwrap();
        // North-east of the middle, that a picture the wrong way up is found.
        let worn = Worn {
            at: [MIDDLE + 60.0, MIDDLE + 40.0],
            along: [0.0, 1.0],
            half: [50.0, 50.0],
        };
        card.wear(&[worn]).unwrap();
        let after = card.draw(&camera, 0.0).unwrap();
        let spot = |frame: &Frame, x: f64, z: f64| {
            let fixed = [MIDDLE + x, 0.0, MIDDLE + z].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
            let (x, y) = camera.pixel(fixed);
            at(frame, x, y)
        };
        let ([_, g, _], [red, green, _]) = (spot(&before, 60.0, 40.0), spot(&after, 60.0, 40.0));
        assert!(red > green && green + 20 < g, "{g} became {red} {green}");
        assert_eq!(spot(&before, -60.0, -40.0), spot(&after, -60.0, -40.0));
        assert_eq!(spot(&before, 60.0, -40.0), spot(&after, 60.0, -40.0));
        card.colour(&[[200, 200, 200]; SIDE * SIDE]).unwrap();
        let [red, green, _] = spot(&card.draw(&camera, 0.0).unwrap(), 60.0, 40.0);
        assert!(
            red.abs_diff(green) < 3,
            "a map of colours is worn: {red} {green}"
        );
        card.colour(&[]).unwrap();
        card.wear(&[]).unwrap();
        assert!(card.draw(&camera, 0.0).unwrap() == before);
    }
}

/// Ground that is made higher is as if it had been so from the first, with its light.
#[test]
fn ground_is_raised_a_corner_at_a_time() {
    let Some(mut card) = card() else { return };
    let mut terrain = level(0);
    let camera = camera(&terrain, 64, 0, 2);
    let meadow = meadow([20, 40, 20]);
    card.country(&terrain, &meadow).unwrap();
    stand(&mut card, &[], &[], &[]);
    let flat = card.draw(&camera, 0.0).unwrap();
    let corner = terrain.rows / 2 * terrain.cols + terrain.cols / 2;
    terrain.heights[corner] += 40 * FIXED_PER_UNIT;
    card.raise(&terrain, &[corner]).unwrap();
    let raised = card.draw(&camera, 0.0).unwrap();
    card.country(&terrain, &meadow).unwrap();
    stand(&mut card, &[], &[], &[]);
    let anew = card.draw(&camera, 0.0).unwrap();
    assert!(flat.rgba != raised.rgba, "a hill is seen");
    assert!(raised.rgba == anew.rgba, "the same hill");
}

/// A spark is there for a tenth of its time here, at its place and nowhere else.
#[test]
fn a_spark_flashes_now_and_then() {
    let Some(mut card) = card() else { return };
    let terrain = level(0);
    let camera = camera(&terrain, 64, 0, 2);
    card.country(&terrain, &meadow([20, 40, 20])).unwrap();
    let spark = Smoke {
        at: [MIDDLE, 20.0, MIDDLE],
        sizes: [8.0, 4.0],
        colours: [[255, 0, 0], [255, 0, 0]],
        picture: Puff::Spark(1.0),
        life: 10.0,
        own: 0.3,
        ..Smoke::default()
    };
    about(&mut card, &[spark]);
    let fixed = [MIDDLE, 20.0, MIDDLE].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
    let (x, y) = camera.pixel(fixed);
    let mut lit = |seconds: f64| {
        card.blow(seconds);
        let frame = card.draw(&camera, 0.0).unwrap();
        let [r, g, _] = at(&frame, x, y);
        let [above, green, _] = at(&frame, x, y - 60.0);
        assert!(above <= green, "it does not rise");
        r > g.saturating_add(100)
    };
    let times = (0..100).filter(|nth| lit(f64::from(*nth) * 0.5)).count();
    assert!((5..=16).contains(&times), "{times} of 100");
}

/// Smoke stands over its place, no higher than it goes, moves by its own clock alone, and is
/// hidden by what is before it.
#[test]
fn smoke_rises_over_its_place_by_its_own_clock() {
    for mut card in cards() {
        let terrain = level(0);
        let camera = camera(&terrain, 64, 0, 2);
        card.country(&terrain, &meadow([20, 40, 20])).unwrap();
        let smoke = Smoke {
            at: [MIDDLE, 20.0, MIDDLE],
            speed: [0.0, 15.0, 0.0],
            sizes: [6.0, 12.0],
            colours: [[255, 0, 0], [255, 0, 0]],
            dense: 0.8,
            life: 4.0,
            puffs: 20,
            own: 0.3,
            ..Smoke::default()
        };
        about(&mut card, &[smoke]);
        let place = |height: f64| {
            let fixed = [MIDDLE, height, MIDDLE].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
            camera.pixel(fixed)
        };
        let (foot, top) = (place(20.0), place(20.0 + 60.0 + 12.0));
        let reds = |frame: &Frame| -> Vec<(f64, f64)> {
            let all = (0..HIGH).flat_map(|y| (0..WIDE).map(move |x| (f64::from(x), f64::from(y))));
            let red = |[r, g, _]: Rgb| r > g.saturating_add(40);
            all.filter(|(x, y)| red(at(frame, *x, *y))).collect()
        };
        let first = card.draw(&camera, 0.0).unwrap();
        let all = reds(&first);
        assert!(all.len() > 50, "{} pixels of smoke", all.len());
        let room = (foot.1 - top.1) / 3.0;
        for (x, y) in all {
            assert!(
                (top.1 - 2.0..foot.1 + room).contains(&y),
                "{y} of {top:?} to {foot:?}"
            );
            assert!((x - foot.0).abs() < room, "{x} beside {foot:?}");
        }
        assert!(
            card.draw(&camera, 0.0).unwrap() == first,
            "it moved by itself"
        );
        card.blow(1.0);
        assert!(card.draw(&camera, 0.0).unwrap() != first, "it stands still");
        // What goes on leaves its smoke behind, here to the west.
        card.blow(0.0);
        about(&mut card, &[]);
        let trail = Smoke {
            drift: [-80.0, 0.0],
            ..smoke
        };
        card.trail(&[trail], &[]).unwrap();
        let behind = reds(&card.draw(&camera, 0.0).unwrap());
        assert!(behind.iter().any(|(x, _)| *x < foot.0 - room), "no trail");
        assert!(behind.iter().all(|(x, _)| *x < foot.0 + room));
        card.trail(&[], &[]).unwrap();
        assert!(reds(&card.draw(&camera, 0.0).unwrap()).is_empty());
        let wall = plate([MIDDLE, MIDDLE - 60.0], 0.0, 1.0, [0, 0, 255]);
        let up = |corner: [i64; 3], to: [f64; 2]| {
            let [x, y] = to.map(|v| (v * FIXED_PER_UNIT as f64) as i64);
            [x, y, corner[2]]
        };
        let (left, right) = (MIDDLE - 80.0, MIDDLE + 80.0);
        let corners = [[left, 0.0], [right, 0.0], [right, 150.0], [left, 150.0]];
        let four = corners.map(|to| up(wall[0].corners[0], to));
        let solids = [[0, 1, 2], [0, 2, 3]].map(|three| Solid {
            corners: three.map(|nth| four[nth]),
            colour: [0, 0, 255],
            sieve: false,
        });
        let still = Still {
            things: &[],
            solids: &solids,
            kinds: &[],
            trees: &[],
            smoke: &[smoke],
            lamps: &[],
            lines: &[],
        };
        card.stand(&still).unwrap();
        let hidden = reds(&card.draw(&camera, 0.0).unwrap()).len();
        assert_eq!(hidden, 0, "smoke through a wall");
    }
}

/// The one thing all else rests on: what the card draws is where
/// [`Camera3::pixel`] says, from every side.
#[test]
fn a_thing_is_drawn_where_the_camera_says_it_is() {
    for card in cards() {
        a_thing_is_drawn_where_the_camera_says_on(card);
    }
}

fn a_thing_is_drawn_where_the_camera_says_on(mut card: Card) {
    let terrain = level(40);
    card.country(&terrain, &Country::default()).unwrap();
    let red = [255, 0, 0];
    let place = [MIDDLE + 60.0, MIDDLE - 40.0];
    stand(&mut card, &[], &plate(place, 60.0, 20.0, red), &[]);
    for (zoom, yaw, pitch) in [(32, 0, 2), (32, 9, 4), (64, 20, 1), (32, 28, 0)] {
        let camera = camera(&terrain, zoom, yaw, pitch);
        let frame = card.draw(&camera, 0.0).unwrap();
        assert_eq!((frame.width, frame.height), (WIDE, HIGH));
        let mut sum = [0.0; 3];
        for y in 0..HIGH {
            for x in 0..WIDE {
                let [r, g, b] = at(&frame, f64::from(x), f64::from(y));
                if r > 200 && g < 90 && b < 90 {
                    sum = [
                        sum[0] + 1.0,
                        sum[1] + f64::from(x) + 0.5,
                        sum[2] + f64::from(y) + 0.5,
                    ];
                }
            }
        }
        let fixed = [place[0], 60.0, place[1]].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
        let (x, y) = camera.pixel(fixed);
        assert!(sum[0] > 10.0, "{} pixels at zoom {zoom}", sum[0]);
        let off = (sum[1] / sum[0] - x).hypot(sum[2] / sum[0] - y);
        assert!(off < 1.5, "{off} pixels from ({x}, {y})");
    }
}

#[test]
fn the_nearer_thing_hides_the_farther_and_a_face_has_one_side() {
    let Some(mut card) = card() else { return };
    let terrain = level(0);
    card.country(&terrain, &Country::default()).unwrap();
    let [low, high] = [([0, 0, 255], 10.0), ([255, 255, 0], 30.0)]
        .map(|(colour, height)| plate([MIDDLE; 2], height, 40.0, colour));
    let camera = camera(&terrain, 64, 0, 4);
    let middle = |card: &mut Card, solids: &[Solid]| {
        stand(card, &[], solids, &[]);
        let frame = card.draw(&camera, 0.0).unwrap();
        at(&frame, f64::from(WIDE) / 2.0, f64::from(HIGH) / 2.0)
    };
    // In either order.
    for all in [[low, high].concat(), [high, low].concat()] {
        assert!(near(middle(&mut card, &all), [255, 255, 0], 3));
    }
    // One that is turned away is not there.
    let away = high.map(|mut face| {
        face.corners.swap(0, 1);
        face
    });
    let seen = middle(&mut card, &[low, away].concat());
    assert!(near(seen, [0, 0, 255], 3), "{seen:?}");
}

/// A cube's side facing the south, textured and lit.
fn board(texture: Texture) -> Model {
    let side = 30 * FIXED_PER_UNIT;
    let whole = TEXTURE_FIXED_PER_UNIT;
    Model::new(
        vec![
            [-side, 0, 0],
            [side, 0, 0],
            [side, 0, side],
            [-side, 0, side],
        ],
        vec![[0, 1, 2], [0, 2, 3]],
        vec![
            [[0, whole], [whole, whole], [whole, 0]],
            [[0, whole], [whole, 0], [0, 0]],
        ],
        texture,
    )
    .unwrap()
}

/// Left half green, right half clear.
fn half_clear() -> Texture {
    let pixels = (0..64 * 64).flat_map(|at| match at % 64 < 32 {
        true => [0, 255, 0, 255],
        false => [255, 0, 255, 0],
    });
    Texture::new(vec![(64, pixels.collect())]).unwrap()
}

#[test]
fn a_model_moves_and_is_seen_through_where_its_texture_is_clear() {
    for card in cards() {
        a_model_moves_and_is_seen_through_where_clear_on(card);
    }
}

fn a_model_moves_and_is_seen_through_where_clear_on(mut card: Card) {
    let terrain = level(0);
    card.country(&terrain, &Country::default()).unwrap();
    stand(&mut card, &[], &[], &[]);
    let model = Rc::new(board(half_clear()));
    let moved = |by: f64| {
        [Thing {
            model: Rc::clone(&model),
            at: [MIDDLE + by, 0.0, MIDDLE],
            along: [0.0, 1.0],
            sieve: false,
            tint: None,
        }]
    };
    let camera = camera(&terrain, 64, 0, 1);
    let green = |frame: &Frame, x: f64| {
        let fixed = [MIDDLE + x, 15.0, MIDDLE].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
        let (x, y) = camera.pixel(fixed);
        let [r, g, b] = at(frame, x, y);
        g > 100 && r < 90 && b < 90
    };
    for by in [0.0, 80.0] {
        let frame = {
            card.set_moving(&moved(by), &[]).unwrap();
            card.draw(&camera, 0.0).unwrap()
        };
        assert!(green(&frame, by - 15.0), "the left half at {by}");
        assert!(!green(&frame, by + 15.0), "the clear half at {by}");
    }
    let frame = card.draw(&camera, 0.0).unwrap();
    assert!(!green(&frame, -15.0), "it is gone when it is not given");
}

#[test]
fn a_part_is_turned_about_its_hub_and_goes() {
    let Some(mut card) = card() else { return };
    let terrain = level(0);
    card.country(&terrain, &Country::default()).unwrap();
    stand(&mut card, &[], &[], &[]);
    let model = Rc::new(board(half_clear()));
    let camera = camera(&terrain, 64, 0, 1);
    let mut seen = |parts: &[([f32; 3], [f32; 3])]| {
        let part = |(turn, shift): &([f32; 3], [f32; 3])| Part {
            thing: Thing {
                model: Rc::clone(&model),
                at: [MIDDLE, 0.0, MIDDLE],
                along: [0.0, 1.0],
                sieve: false,
                tint: None,
            },
            hub: [0.0, 0.0, 20.0],
            turn: *turn,
            shift: *shift,
        };
        card.work(&parts.iter().map(part).collect::<Vec<_>>())
            .unwrap();
        let frame = card.draw(&camera, 0.0).unwrap();
        [-15.0, 15.0, 65.0].map(|x: f64| {
            let fixed = [MIDDLE + x, 20.0, MIDDLE].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
            let (x, y) = camera.pixel(fixed);
            let [r, g, b] = at(&frame, x, y);
            g > 100 && r < 90 && b < 90
        })
    };
    let none = [0.0; 3];
    let over = [0.0, std::f32::consts::PI, 0.0];
    let aside = [80.0, 0.0, 0.0];
    assert_eq!(seen(&[(none, none)]), [true, false, false]);
    assert_eq!(seen(&[(over, none)]), [false, true, false]);
    assert_eq!(seen(&[(none, aside)]), [false, false, true]);
    assert_eq!(seen(&[(none, none), (none, aside)]), [true, false, true]);
    assert_eq!(seen(&[]), [false; 3]);
}

#[test]
fn the_picture_lies_on_the_ground_north_up_and_water_is_where_the_table_says() {
    let Some(mut card) = card() else { return };
    let mut terrain = level(0);
    // Wet: the four cells south west of the middle.
    for (row, col) in [(14, 14), (14, 15), (15, 14), (15, 15)] {
        terrain.water[row * SIDE + col] = true;
    }
    // The north half red, the south half white.
    let picture = (0..64 * 64).flat_map(|at| match at < 32 * 64 {
        true => [255, 0, 0, 255],
        false => [255; 4],
    });
    let country = Country {
        picture: Some((64, picture.collect())),
        ..Country::default()
    };
    card.country(&terrain, &country).unwrap();
    stand(&mut card, &[], &[], &[]);
    let camera = camera(&terrain, 32, 0, 4);
    let frame = card.draw(&camera, 0.0).unwrap();
    let seen = |x: f64, z: f64| {
        let fixed = [x, 0.0, z].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
        let (x, y) = camera.pixel(fixed);
        at(&frame, x, y)
    };
    let north = seen(MIDDLE, MIDDLE + 200.0);
    let south = seen(MIDDLE + 120.0, MIDDLE - 120.0);
    let cell = CELL_UNITS as f64;
    let wet = seen(15.0 * cell, 15.0 * cell);
    assert!(north[0] > 100 && north[1] < 60, "{north:?}");
    assert!(near(south, [south[0]; 3], 2) && south[0] > 150, "{south:?}");
    // The water is blue, and its white bed is seen through it.
    assert!(
        wet[2] > wet[0] + 40 && wet[0] + 40 < south[0],
        "{wet:?} for {south:?}"
    );
    assert!(wet[0] > 60, "nothing of its bed: {wet:?}");
}

#[test]
fn trees_stand_at_their_feet_and_a_line_is_mixed_into_the_ground() {
    for card in cards() {
        trees_stand_at_their_feet_and_a_line_is_mixed_on(card);
    }
}

fn trees_stand_at_their_feet_and_a_line_is_mixed_on(mut card: Card) {
    let terrain = level(0);
    card.country(&terrain, &Country::default()).unwrap();
    let green = Texture::new(vec![(1, vec![0, 255, 0, 255])]).unwrap();
    let kinds = [None, Some(Rc::new(board(green)))];
    let places = [[MIDDLE - 100.0, MIDDLE], [MIDDLE + 100.0, MIDDLE + 20.0]];
    let tree = |[x, z]: [f64; 2], model| Planted {
        foot: [x, 0.0, z].map(|v| (v * FIXED_PER_UNIT as f64) as i64),
        model,
    };
    // One of a kind without a model, and one of no kind at all.
    let trees = [
        tree(places[0], 1),
        tree(places[1], 1),
        tree([MIDDLE; 2], 0),
        tree([MIDDLE; 2], 9),
    ];
    let line = Line {
        ends: [-60.0, 60.0].map(|x| ([MIDDLE + x, MIDDLE - 80.0], 0.0)),
        colour: [255, 255, 255],
        share: 256,
    };
    let still = Still {
        things: &[],
        solids: &[],
        kinds: &kinds,
        trees: &trees,
        smoke: &[],
        lamps: &[],
        lines: &[line],
    };
    card.stand(&still).unwrap();
    let camera = camera(&terrain, 64, 0, 1);
    let frame = card.draw(&camera, 0.0).unwrap();
    let pixel = |[x, z]: [f64; 2], y: f64| {
        camera.pixel([x, y, z].map(|v| (v * FIXED_PER_UNIT as f64) as i64))
    };
    let green = |[r, g, b]: Rgb| g > 150 && r < 60 && b < 60;
    for place in places {
        let (x, y) = pixel(place, 15.0);
        assert!(green(at(&frame, x, y)), "{place:?}");
    }
    let (x, y) = pixel([MIDDLE; 2], 15.0);
    assert!(!green(at(&frame, x, y)));
    let (x, y) = pixel([MIDDLE, MIDDLE - 80.0], 0.0);
    // With four samples a line may lie over two rows, half in each.
    let white = (-2..=2).any(|by| at(&frame, x, y + f64::from(by))[2] > 130);
    assert!(white, "no line at ({x}, {y})");
}

/// A program for a card is none where a real one is wanted, and a picture that
/// is too large is refused in words.
#[test]
fn what_cannot_be_is_said() {
    let Some(mut card) = card() else { return };
    assert!(!card.name().is_empty());
    let view = ViewState::at([0.0, 0.0], 32).unwrap();
    let flat = Camera3::of(&view, 100, 100).unwrap();
    assert!(card.draw(&flat, 0.0).is_err(), "no lens");
    let lens = flat.with_lens(1.0, None);
    let frame = card.draw(&lens, 0.0).unwrap();
    assert_eq!(frame.rgba.len(), 40_000);
    assert!(frame.rgba.chunks(4).all(|pixel| pixel[3] == 255));
}

/// A card that is lost says so, each time it is asked, and nothing panics.
#[test]
fn a_card_that_is_lost_gives_a_reason_and_no_picture() {
    let Some(mut card) = card() else { return };
    let terrain = level(0);
    card.country(&terrain, &Country::default()).unwrap();
    let camera = camera(&terrain, 32, 0, 2);
    card.draw(&camera, 0.0).unwrap();
    card.lose();
    for _ in 0..2 {
        let reason = card.draw(&camera, 0.0).unwrap_err();
        assert!(!reason.is_empty());
    }
    assert!(card.country(&terrain, &Country::default()).is_err());
}

/// With four samples the edge of a thing is mixed, and the inside is not.
#[test]
fn four_samples_make_the_edges_smooth() {
    let terrain = level(0);
    let mixed: Vec<usize> = cards()
        .iter_mut()
        .map(|card| {
            card.country(&terrain, &Country::default()).unwrap();
            let plate = plate([MIDDLE; 2], 10.0, 60.0, [255, 0, 0]);
            stand(card, &[], &plate, &[]);
            let camera = camera(&terrain, 32, 5, 4);
            let frame = card.draw(&camera, 0.0).unwrap();
            let red = |pixel: &&[u8]| (130..230).contains(&pixel[0]);
            frame.rgba.chunks(4).filter(red).count()
        })
        .collect();
    if let [one, four] = mixed[..] {
        assert!(one == 0 && four > 20, "{one} and {four} pixels are mixed");
    }
}

#[test]
fn colours_take_the_place_of_the_picture_and_are_taken_off_again() {
    let Some(mut card) = card() else { return };
    let mut terrain = level(0);
    terrain.water[10 * SIDE + 16] = true;
    card.country(&terrain, &Country::default()).unwrap();
    stand(&mut card, &[], &[], &[]);
    // The north red and the south blue; the west of either darker.
    let tints: Vec<Rgb> = (0..SIDE * SIDE)
        .map(|at| {
            let bright = if at % SIDE < 16 { 120 } else { 240 };
            match at / SIDE < 16 {
                true => [0, 0, bright],
                false => [bright, 0, 0],
            }
        })
        .collect();
    let camera = camera(&terrain, 32, 0, 4);
    let mut seen = |tints: &[Rgb], [x, z]: [f64; 2]| {
        card.colour(tints).unwrap();
        let frame = card.draw(&camera, 0.0).unwrap();
        let fixed = [x, 0.0, z].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
        let (x, y) = camera.pixel(fixed);
        at(&frame, x, y)
    };
    let places = [
        [-200.0, 200.0],
        [200.0, 200.0],
        [-200.0, -200.0],
        [200.0, -200.0],
    ];
    let [nw, ne, sw, se] = places.map(|[x, z]| seen(&tints, [MIDDLE + x, MIDDLE + z]));
    assert!(ne[0] > 200 && ne[2] < 30, "{ne:?}");
    assert!((90..150).contains(&nw[0]) && nw[2] < 30, "{nw:?}");
    assert!(se[2] > 200 && se[0] < 30, "{se:?}");
    assert!((90..150).contains(&sw[2]) && sw[0] < 30, "{sw:?}");
    let green = |[r, g, b]: Rgb| g > r && g > b;
    assert!(green(seen(&[], [MIDDLE + 200.0, MIDDLE + 200.0])));
    assert!(green(seen(&tints[1..], [MIDDLE + 200.0, MIDDLE + 200.0])));
}

/// The grain is as fine on a steep slope as on level ground, and not drawn out.
#[test]
fn the_grain_is_not_drawn_out_on_a_slope() {
    let Some(mut card) = card() else { return };
    // Stripes of four texels across the map's north, of 256 to a tile.
    let stripes = (0..256 * 256).flat_map(|at| match at / 256 / 4 % 2 {
        0 => [255, 255, 255, 255],
        _ => [0, 0, 0, 255],
    });
    let stripes = Texture::new(vec![(256, stripes.collect())]).unwrap();
    let mut steep = level(0);
    // North of the middle it rises four units in each.
    for row in 17..SIDE {
        for col in 0..SIDE {
            steep.heights[row * SIDE + col] = (row as i64 - 16) * 4 * CELL_UNITS * FIXED_PER_UNIT;
        }
    }
    let country = Country {
        picture: Some((1, vec![128, 128, 128, 0])),
        grain: Some(Rc::new(stripes)),
        ..Country::default()
    };
    card.country(&steep, &country).unwrap();
    stand(&mut card, &[], &[], &[]);
    let view = ViewState::at([MIDDLE, MIDDLE + 150.0], 256).unwrap();
    let camera = Camera3::new(&view, 0, 0, WIDE, HIGH).unwrap();
    let camera = camera.with_lens(2.0, Some(&steep));
    let frame = card.draw(&camera, 0.0).unwrap();
    // How far it is on the slope from one stripe to the next.
    let column: Vec<(f64, bool)> = (0..HIGH)
        .filter_map(|y| {
            let hit = camera.pick(&steep, 160.5, f64::from(y) + 0.5)?;
            let bright = at(&frame, 160.0, f64::from(y))[0] > 128;
            (hit.y > 40.0).then_some((hit.y.hypot(hit.z - MIDDLE), bright))
        })
        .collect();
    let changes: Vec<f64> = (column.windows(2))
        .filter(|pair| pair[0].1 != pair[1].1)
        .map(|pair| pair[0].0)
        .collect();
    assert!(
        changes.len() > 4,
        "{} changes in {} rows",
        changes.len(),
        column.len()
    );
    let along = (changes[0] - changes[changes.len() - 1]).abs() / (changes.len() - 1) as f64;
    // Four texels of 184 units in 256 are 2.9 units on level ground.
    assert!(
        (2.0..4.5).contains(&along),
        "a stripe is {along} units on the slope"
    );
}

/// The sun stands in the south west: a thing darkens the ground to the north east of it,
/// as far off as it is high, what moves too, and only where its texture is not clear.
#[test]
fn a_thing_throws_its_shadow_away_from_the_sun() {
    let Some(mut card) = card() else { return };
    let terrain = level(0);
    let country = Country {
        picture: Some((1, vec![160, 160, 160, 255])),
        ..Country::default()
    };
    card.country(&terrain, &country).unwrap();
    stand(&mut card, &[], &[], &[]);
    let camera = camera(&terrain, 64, 0, 4);
    let seen = |frame: &Frame, [east, north]: [f64; 2]| {
        let place = [MIDDLE + east, 0.0, MIDDLE + north];
        let (x, y) = camera.pixel(place.map(|v| (v * FIXED_PER_UNIT as f64) as i64));
        i32::from(at(frame, x, y)[1])
    };
    let bare = card.draw(&camera, 0.0).unwrap();
    // A plate 60 units up: its shadow lies 60 * 0.52 / 0.68 units to either side.
    let plate = plate([MIDDLE; 2], 60.0, 20.0, [255, 0, 0]);
    let off = 60.0 * 0.52 / 0.68;
    stand(&mut card, &[], &plate, &[]);
    let frame = card.draw(&camera, 0.0).unwrap();
    let place = [off + 12.0, off + 12.0];
    let (lit, dark) = (seen(&bare, place), seen(&frame, place));
    assert!((55..75).contains(&(dark * 100 / lit)), "{dark} of {lit}");
    for other in [[-off, -off], [off + 45.0, off], [100.0, -100.0]] {
        let (was, is) = (seen(&bare, other), seen(&frame, other));
        assert!((was - is).abs() < 4, "{is} of {was} at {other:?}");
    }
    // A board that is clear on its right half, moving: it stands 30 units high.
    stand(&mut card, &[], &[], &[]);
    let trains = [Thing {
        model: Rc::new(board(half_clear())),
        at: [MIDDLE, 0.0, MIDDLE],
        along: [0.0, 1.0],
        sieve: false,
        tint: None,
    }];
    let frame = {
        card.set_moving(&trains, &[]).unwrap();
        card.draw(&camera, 0.0).unwrap()
    };
    // Behind the board, half as high as it is, on its left half and on its right.
    let [solid, clear] = [-15.0, 15.0].map(|east| {
        let place = [east + 17.0, 17.0];
        seen(&frame, place) * 100 / seen(&bare, place)
    });
    assert!(clear > 97, "{clear} of 100 behind the clear half");
    assert!(solid < 80, "{solid} of 100 behind the solid half");
}

/// The waves go by the clock, lie on the water at the shore, and give way to a map's colours.
#[test]
fn waves_break_on_the_shore_and_go_by_the_clock() {
    let Some(mut card) = card() else { return };
    let mut terrain = level(0);
    // The waves lie some two cells out from the land.
    for wet in &mut terrain.water[..18 * SIDE] {
        *wet = true;
    }
    // Of the 64 pictures of a wave the first quarter is white and the rest clear. There are
    // two rows of waves, half their time apart.
    let surf = (0..256 * 256).flat_map(|at| match at / 256 < 64 {
        true => [255; 4],
        false => [255, 255, 255, 0],
    });
    let country = Country {
        surf: Some(Rc::new(Texture::new(vec![(256, surf.collect())]).unwrap())),
        ..Country::default()
    };
    card.country(&terrain, &country).unwrap();
    stand(&mut card, &[], &[], &[]);
    let camera = camera(&terrain, 32, 0, 4);
    let white = |frame: &Frame, north: f64| {
        let place = [MIDDLE, 1.5, MIDDLE + north];
        let (x, y) = camera.pixel(place.map(|v| (v * FIXED_PER_UNIT as f64) as i64));
        at(frame, x, y).iter().all(|part| *part > 200)
    };
    let seen: Vec<bool> = (0..18)
        .map(|half| {
            let seconds = f64::from(half) / 2.0;
            let frame = card.draw(&camera, seconds).unwrap();
            assert!(!white(&frame, 120.0), "on land at {seconds}");
            white(&frame, -150.0)
        })
        .collect();
    let many = seen.iter().filter(|is| **is).count();
    assert!((7..=11).contains(&many), "{seen:?}");
    let when = seen.iter().position(|is| *is).unwrap() as f64 / 2.0 + 0.1;
    let tints = vec![[10, 200, 10]; SIDE * SIDE];
    card.colour(&tints).unwrap();
    let frame = card.draw(&camera, when).unwrap();
    assert!(!white(&frame, -150.0), "a map of colours has no waves");
}

/// The card turns a model into its place by itself: its corners come to where the scene has
/// them, whichever way it faces, and it is lit as it stands.
#[test]
fn a_model_that_is_turned_is_where_the_scene_has_it() {
    let Some(mut card) = card() else { return };
    let terrain = level(0);
    card.country(&terrain, &Country::default()).unwrap();
    stand(&mut card, &[], &[], &[]);
    // A roof of four colours, 40 units by 20, off its own origin.
    let side = FIXED_PER_UNIT;
    let corner = |x: i64, y: i64| [x * side, y * side, 30 * side];
    let colours = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];
    let at_corner = [(12, 6), (48, 6), (48, 22), (12, 22)];
    let patches = at_corner
        .into_iter()
        .zip(colours)
        .map(|((x, y), [r, g, b])| {
            let texture = Texture::new(vec![(1, vec![r, g, b, 255])]).unwrap();
            let four = [(-4, -4), (4, -4), (4, 4), (-4, 4)].map(|(a, b)| corner(x + a, y + b));
            let faces = vec![[0, 1, 2], [0, 2, 3]];
            Rc::new(Model::new(four.to_vec(), faces, vec![[[0, 0]; 3]; 2], texture).unwrap())
        });
    let patches: Vec<Rc<Model>> = patches.collect();
    let camera = camera(&terrain, 64, 5, 4);
    for along in [
        [0.0, 1.0],
        [1.0, 0.0],
        [0.0, -3.0],
        [-1.0, 1.0],
        [0.2, -0.9],
    ] {
        let inputs: Vec<ModelInput> = (patches.iter())
            .map(|model| ModelInput {
                beside: scene::Beside::Train { id: 1 },
                model: Rc::clone(model),
                at: [MIDDLE, MIDDLE],
                base: 5.0,
                along,
            })
            .collect();
        let things: Vec<Thing> = inputs.iter().map(|one| Thing::of(one, false)).collect();
        card.set_moving(&things, &[]).unwrap();
        let frame = card.draw(&camera, 0.0).unwrap();
        let placed = scene::build_trains(&SceneInput {
            models: inputs,
            ..SceneInput::default()
        });
        for item in &placed.items {
            let scene::Item::Model {
                model, positions, ..
            } = item
            else {
                panic!("only models were given");
            };
            let middle = [0, 1, 2].map(|axis| (positions[0][axis] + positions[2][axis]) / 2);
            let (x, y) = camera.pixel(middle);
            let seen = at(&frame, x, y);
            let full = &model.texture.levels[0].rgba;
            for channel in 0..3 {
                let bright = seen[channel] > 150;
                assert_eq!(bright, full[channel] == 255, "{seen:?} facing {along:?}");
            }
        }
    }
}

/// What moves takes the place of what moved before, and one that is taken aside is seen
/// through.
#[test]
fn things_that_move_are_given_anew_and_may_be_seen_through() {
    let Some(mut card) = card() else { return };
    let terrain = level(0);
    card.country(&terrain, &Country::default()).unwrap();
    stand(&mut card, &[], &[], &[]);
    let green = Texture::new(vec![(1, vec![0, 255, 0, 255])]).unwrap();
    let model = Rc::new(board(green));
    let camera = camera(&terrain, 64, 0, 1);
    let mut count = |many: usize, sieve: bool| {
        let things: Vec<Thing> = (0..many)
            .map(|nth| Thing {
                model: Rc::clone(&model),
                at: [MIDDLE - 160.0 + 80.0 * nth as f64, 0.0, MIDDLE],
                along: [0.0, 1.0],
                sieve,
                tint: None,
            })
            .collect();
        card.set_moving(&things, &[]).unwrap();
        let frame = card.draw(&camera, 0.0).unwrap();
        let green = |pixel: &&[u8]| pixel[1] > 150 && pixel[0] < 60 && pixel[2] < 60;
        frame.rgba.chunks(4).filter(green).count()
    };
    let one = count(1, false);
    assert!(one > 200);
    // More than there was room for, and then fewer again.
    for many in [4, 2, 3, 0] {
        let seen = count(many, false);
        assert!(
            seen.abs_diff(one * many) * 20 <= one * many,
            "{seen} for {many}"
        );
    }
    let through = count(1, true);
    assert!(
        (one * 2 / 5..one * 3 / 5).contains(&through),
        "{through} of {one}"
    );
}

/// Each layer of the track has its own part of the sheet, over and over along the track, and
/// lies over the one before it whatever their order is.
#[test]
fn track_has_its_layers_from_the_sheet() {
    const TEXELS: usize = 64;
    // Rails are red on the left half of their strip and clear on the right, sleepers green,
    // gravel blue; what no layer has is white.
    let sheet = (0..TEXELS * TEXELS).flat_map(|at| match (at % TEXELS, at / TEXELS) {
        (0..4, 0..16) => [255, 0, 0, 255],
        (4..8, 0..16) => [0; 4],
        (0..8, 16..32) => [0, 255, 0, 255],
        (32.., 32..) => [0, 0, 255, 255],
        _ => [255; 4],
    });
    let sheet = Texture::new(vec![(TEXELS as u32, sheet.collect())]).unwrap();
    let strip = |layer, height: f64, half: f64, on: [f32; 2]| {
        let corner = |east: f64, north: f64| {
            let place = [MIDDLE + east * half, height, MIDDLE + north * 100.0];
            let across = on[0] + (on[1] - on[0]) * (east as f32 + 1.0) / 2.0;
            // Ten pieces from end to end.
            let along = north as f32 * 5.0;
            (
                place.map(|v| (v * FIXED_PER_UNIT as f64) as i64),
                [across, along],
            )
        };
        let four = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let four = four.map(|(east, north)| corner(east, north));
        [[0, 1, 2], [0, 2, 3]].map(|three| Strip {
            corners: three.map(|nth| four[nth].0),
            layer,
            on: three.map(|nth| four[nth].1),
            tint: None,
        })
    };
    let rails = strip(Layer::Rails, 2.0, 10.0, [0.0, 0.125]);
    let sleepers = strip(Layer::Sleepers, 1.6, 20.0, [0.01, 0.11]);
    let gravel = strip(Layer::Gravel, 1.2, 40.0, [0.55, 0.95]);
    for mut card in cards() {
        let terrain = level(0);
        let country = Country {
            track: Some(Rc::new(sheet.clone())),
            ..meadow([20, 40, 20])
        };
        card.country(&terrain, &country).unwrap();
        stand(&mut card, &[], &[], &[]);
        card.rail(&[rails, gravel, sleepers].concat()).unwrap();
        let camera = camera(&terrain, 128, 0, 7);
        let frame = card.draw(&camera, 0.0).unwrap();
        for north in -30..30 {
            let spot = |east: f64| {
                let place = [MIDDLE + east, 2.0, MIDDLE + f64::from(north)];
                let (x, y) = camera.pixel(place.map(|v| (v * FIXED_PER_UNIT as f64) as i64));
                let [r, g, b] = at(&frame, x, y);
                (r > 150, g > 150, b > 150)
            };
            assert_eq!(spot(-5.0), (true, false, false), "a rail at {north}");
            assert_eq!(
                spot(6.0),
                (false, true, false),
                "clear beside it at {north}"
            );
            assert_eq!(spot(15.0), (false, true, false), "a sleeper at {north}");
            assert_eq!(spot(30.0), (false, false, true), "gravel at {north}");
        }
        card.rail(&[]).unwrap();
        let bare = card.draw(&camera, 0.0).unwrap();
        let (x, y) = camera.pixel([MIDDLE, 0.0, MIDDLE].map(|v| (v * 16.0) as i64));
        assert!(at(&bare, x, y)[2] < 100, "it is gone");
    }
}

/// Lamps and windows are lit in the dark alone: a glow where the lamp is, a cone below it,
/// and the panes of a texture that are not quite whole.
#[test]
fn lamps_and_windows_are_lit_at_night() {
    let panes = Texture::new(vec![(1, vec![40, 40, 60, 170])]).unwrap();
    let steps = |place: [i64; 3]| place.map(|part| part * FIXED_PER_UNIT);
    let corners = [[-20, 0, 0], [20, 0, 0], [20, 0, 40], [-20, 0, 40]].map(steps);
    let faces = vec![[0, 1, 2], [0, 2, 3]];
    let wall = Model::new(corners.to_vec(), faces, vec![[[0, 0]; 3]; 2], panes).unwrap();
    let thing = Thing {
        model: Rc::new(wall),
        at: [MIDDLE - 60.0, 0.0, MIDDLE],
        along: [0.0, 1.0],
        sieve: false,
        tint: None,
    };
    let lamp = Lamp {
        at: [MIDDLE + 40.0, 60.0, MIDDLE],
        colour: [1.0, 0.9, 0.5],
        strength: 1.0,
        cone: Some(([0.0, -50.0, 0.0], 40.0)),
    };
    for mut card in cards() {
        let terrain = level(0);
        card.country(&terrain, &meadow([40, 60, 40])).unwrap();
        let still = Still {
            things: std::slice::from_ref(&thing),
            solids: &[],
            kinds: &[],
            trees: &[],
            smoke: &[],
            lamps: &[lamp],
            lines: &[],
        };
        card.stand(&still).unwrap();
        let camera = camera(&terrain, 64, 0, 1);
        let spot = |frame: &Frame, x: f64, height: f64| {
            let place = [MIDDLE + x, height, MIDDLE];
            let (x, y) = camera.pixel(place.map(|v| (v * FIXED_PER_UNIT as f64) as i64));
            let [r, g, b] = at(frame, x, y);
            u32::from(r) + u32::from(g) + u32::from(b)
        };
        card.lit(Daylight::after(6.5));
        let noon = card.draw(&camera, 0.0).unwrap();
        card.lit(Daylight::after(18.5));
        let night = card.draw(&camera, 0.0).unwrap();
        let [glow, cone, beside] = [(40.0, 60.0), (40.0, 35.0), (100.0, 35.0)]
            .map(|(x, height)| (spot(&noon, x, height), spot(&night, x, height)));
        assert!(glow.1 > glow.0 + 100, "the lamp: {glow:?}");
        assert!(
            cone.1 > 2 * beside.1,
            "its cone: {cone:?} beside {beside:?}"
        );
        assert!(beside.1 < beside.0, "and dark beside it: {beside:?}");
        let pane = (spot(&noon, -60.0, 20.0), spot(&night, -60.0, 20.0));
        assert!(pane.1 > pane.0 + 100, "a window: {pane:?}");
    }
}

/// Streaks of rain that move, lightning in a storm now and then, and neither from far out,
/// in clear weather or over a map of colours.
#[test]
fn it_rains_near_by_and_lightning_strikes() {
    let storm = Daylight::after(6.5).with(0.0, daylight::STORM);
    let dry = Daylight { rain: 0.0, ..storm };
    for mut card in cards() {
        let terrain = level(0);
        card.country(&terrain, &meadow([40, 60, 40])).unwrap();
        // The dots that the rain or a flash lies over.
        let mut wet = |zoom: u32, seconds: f64, least: u8| {
            let camera = camera(&terrain, zoom, 0, 1);
            let [bare, seen] = [dry, storm].map(|light| {
                card.lit(light);
                card.draw(&camera, seconds).unwrap().rgba
            });
            let pairs = bare.chunks(4).zip(seen.chunks(4));
            pairs
                .filter(|(a, b)| b[0] > a[0].saturating_add(1) && b[0] >= least)
                .count()
        };
        let rain = wet(64, 16.0, 60);
        assert!(rain > 20, "{rain} dots of rain");
        let white = [16.0, 14.1].map(|seconds| wet(64, seconds, 240));
        assert!(white[0] == 0 && white[1] > 20, "lightning: {white:?}");
        assert_eq!(wet(1, 14.1, 0), 0, "from far out");
        card.lit(storm);
        let camera = camera(&terrain, 64, 0, 1);
        let [one, next] = [16.0, 16.1].map(|at| card.draw(&camera, at).unwrap());
        assert!(one != next, "it falls");
    }
}

#[test]
fn a_plain_world_is_grey_and_a_thing_in_it_has_its_tint_or_is_dark() {
    let Some(mut card) = card() else { return };
    let terrain = level(0);
    card.country(&terrain, &meadow([20, 160, 40])).unwrap();
    stand(&mut card, &[], &[], &[]);
    let white = Texture::new(vec![(64, vec![255; 64 * 64 * 4])]).unwrap();
    let model = Rc::new(board(white));
    let camera = camera(&terrain, 64, 0, 1);
    let mut colours = |tint: Option<Rgb>, plain: bool| {
        let thing = Thing {
            model: Rc::clone(&model),
            at: [MIDDLE, 0.0, MIDDLE],
            along: [0.0, 1.0],
            sieve: false,
            tint,
        };
        card.set_moving(&[thing], &[]).unwrap();
        card.plainly(plain);
        let frame = card.draw(&camera, 0.0).unwrap();
        let on = [MIDDLE, 15.0, MIDDLE].map(|v| (v * FIXED_PER_UNIT as f64) as i64);
        let (x, y) = camera.pixel(on);
        [
            at(&frame, x, y),
            at(&frame, 4.0, f64::from(frame.height) - 4.0),
        ]
    };
    let [red, land] = colours(Some([254, 0, 0]), true);
    assert!(near(red, [255, 0, 0], 4), "{red:?}");
    assert!(near(land, [125, 126, 120], 2), "{land:?}");
    let [dark, _] = colours(None, true);
    assert!(near(dark, [128, 128, 128], 4), "{dark:?}");
    // As it was, without the tint.
    let [thing, land] = colours(Some([254, 0, 0]), false);
    assert!(thing[1] > 100, "{thing:?}");
    assert!(land[1] > land[0] + 50, "{land:?}");
}
