//! Milestone 10 claim C3, on a real session pair: the original's models are
//! read from the installation, and the 3D view draws a dispatched train and
//! a saved station with them, in place of the declared boxes. The same
//! session is opened once more without the models, and the two frames are
//! compared at the same points. The run needs the installation
//! (`RT3_HOME`) and the fixture save (`RT3_TRACK_SAVE`) and skips without
//! them, as `rt3ctl`'s session tests do.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use client_core::input::InputEvent;
use client_core::scene::{BuildingKind, Item};
use client_core::view::ViewState;
use client_core::WorldPoint;
use rt3ctl::boot_cmd::BootInputs;
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::{store, Projection, SessionHost};

fn env_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3play-models-{}-{}-{tag}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir");
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn init(temp: &Temp, save: &Path, home: &Path) -> (PathBuf, PathBuf) {
    let (checkpoint, log) = (temp.0.join("session.json"), temp.0.join("orders.jsonl"));
    let init = SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.to_path_buf()),
        json: false,
        action: Action::Init {
            save: save.to_path_buf(),
            inputs: BootInputs {
                months: 4,
                seed: 7,
                stations: Vec::new(),
                saved_consist: false,
                saved_position: false,
                saved_route: false,
            },
        },
    };
    assert_eq!(
        format!("{:?}", run(init)),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );
    (checkpoint, log)
}

/// The view's centre on `at`, zoomed in `steps` from the opening view.
fn aim(host: &mut SessionHost, at: WorldPoint, steps: i32) {
    host.input(InputEvent::Zoom {
        steps,
        anchor_world: at,
    });
    let centre = host.view().centre();
    host.input(InputEvent::Pan {
        dx_world: centre[0] - at[0],
        dz_world: centre[1] - at[1],
    });
    let centre = host.view().centre();
    assert!(
        (centre[0] - at[0]).abs() < 1e-6 && (centre[1] - at[1]).abs() < 1e-6,
        "the view is on {at:?}, not {centre:?}"
    );
}

/// The train's head on the ground, from the scene.
fn head(host: &SessionHost) -> Option<WorldPoint> {
    host.scene().items.iter().find_map(|item| match item {
        Item::Train { id, head, .. } if *id == host.session().player_train_id() => {
            Some([head[0] as f64 / 16.0, head[1] as f64 / 16.0])
        }
        _ => None,
    })
}

/// A saved station's centre on the ground, from the scene.
fn station(host: &SessionHost) -> Option<WorldPoint> {
    host.scene().items.iter().find_map(|item| match item {
        Item::Footprint {
            kind: BuildingKind::Station,
            centre,
            ..
        } => Some([centre[0] as f64 / 16.0, centre[1] as f64 / 16.0]),
        _ => None,
    })
}

fn count(frame: &raster2d::Frame, colour: [u8; 3]) -> usize {
    frame
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[..3] == colour)
        .count()
}

/// A colour brought to a level of 32.
fn shaded(base: [u8; 3], level: i128) -> [u8; 3] {
    base.map(|channel| ((i128::from(channel) * level) / 32) as u8)
}

/// How many pixels two frames disagree on.
fn differing(one: &raster2d::Frame, other: &raster2d::Frame) -> usize {
    assert_eq!(one.rgba.len(), other.rgba.len());
    one.rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(other.rgba.as_chunks::<4>().0)
        .filter(|(a, b)| a[..3] != b[..3])
        .count()
}

/// A host over a fresh pair, with or without the installation's models,
/// that has bought and dispatched a train and let it run.
fn played(temp: &Temp, save: &Path, home: Option<PathBuf>, models: bool) -> SessionHost {
    let (checkpoint, log) = init(temp, save, home.as_ref().expect("the installation"));
    let open = |checkpoint: &Path, log: &Path| {
        let view = ViewState::new([4000.0, 4000.0], 1);
        let host = if models {
            store::open(
                checkpoint.to_path_buf(),
                log.to_path_buf(),
                home.clone(),
                |_| view,
                640,
                480,
            )
        } else {
            store::open_declared(
                checkpoint.to_path_buf(),
                log.to_path_buf(),
                home.clone(),
                |_| view,
                640,
                480,
            )
        }
        .expect("open the pair");
        host.with_projection(Projection::ThreeD)
    };
    let mut host = open(&checkpoint, &log);
    assert_eq!(host.models_loaded(), models);
    host.select_tool(client_core::Tool::Train);
    host.advance(12);
    // A type of the catalogue, by the names a player may give it.
    let cars = vec!["Boxcar".to_string()];
    assert_eq!(host.buy("Planet Loco", &cars), Some(Ok(())));
    let offered: Vec<usize> = host
        .offered_stops()
        .iter()
        .map(|place| place.station)
        .collect();
    assert!(
        offered.len() >= 2,
        "the save's stations are offered: {offered:?}"
    );
    host.add_stop(offered[0]);
    host.add_stop(offered[1]);
    host.set_dwell(5);
    assert_eq!(host.dispatch(), Some(Ok(())));
    host.advance(30);
    host.save().expect("saved");
    // The pair reopened: the session as the store rebuilds it.
    drop(host);
    open(&checkpoint, &log)
}

#[test]
fn the_train_and_a_station_are_drawn_with_the_originals_models() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the model session run");
        return;
    };
    let mut with = played(&Temp::new("models"), &save, Some(home.clone()), true);
    let mut without = played(&Temp::new("boxes"), &save, Some(home.clone()), false);
    assert_eq!(
        with.session().state_digest(),
        without.session().state_digest()
    );
    let Some(train) = head(&with) else {
        panic!(
            "the dispatched train is on the move at tick {}",
            with.session().tick()
        );
    };
    assert_eq!(head(&without), Some(train));

    // The train, at the Detail zoom.
    aim(&mut with, train, 3);
    aim(&mut without, train, 3);
    assert_eq!(with.view(), without.view());
    let (modelled, declared) = (
        with.frame().expect("drawable"),
        without.frame().expect("drawable"),
    );
    let changed = differing(&modelled, &declared);
    assert!(changed > 200, "{changed} pixels of the train differ");
    let boxes = [
        shaded(raster2d::palette::LOCOMOTIVE, 26),
        shaded(raster2d::palette::LOCOMOTIVE, 24),
        shaded(raster2d::palette::LOCOMOTIVE, 14),
        shaded(raster2d::palette::CAR, 26),
        shaded(raster2d::palette::CAR, 24),
        shaded(raster2d::palette::CAR, 14),
    ];
    let drawn: usize = boxes.iter().map(|colour| count(&declared, *colour)).sum();
    assert!(drawn > 100, "the declared boxes cover {drawn} pixels");
    let left: usize = boxes.iter().map(|colour| count(&modelled, *colour)).sum();
    assert!(
        left * 10 < drawn,
        "with the models {left} of those {drawn} pixels remain"
    );

    // A station, where the view is.
    let Some(station) = station(&with) else {
        panic!("the save's stations are in the scene");
    };
    aim(&mut with, station, -1);
    aim(&mut without, station, -1);
    assert_eq!(with.view(), without.view());
    for item in with.scene().items {
        if let Item::Footprint {
            kind: BuildingKind::Station,
            centre,
            corners,
            ..
        } = item
        {
            eprintln!(
                "station footprint at {:?}: corners {corners:?}",
                [centre[0] as f64 / 16.0, centre[1] as f64 / 16.0]
            );
        }
    }
    let (modelled, declared) = (
        with.frame().expect("drawable"),
        without.frame().expect("drawable"),
    );
    // A viewing aid when a directory is named; never committed.
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        std::fs::write(dir.join("station-modelled.png"), raster2d::png(&modelled)).expect("png");
        std::fs::write(dir.join("station-declared.png"), raster2d::png(&declared)).expect("png");
        for (name, yaw, pitch) in [("steep", -4, 3), ("east", 4, 1)] {
            with.input(InputEvent::Turn { yaw, pitch });
            std::fs::write(
                dir.join(format!("station-modelled-{name}.png")),
                raster2d::png(&with.frame().expect("drawable")),
            )
            .expect("png");
            with.input(InputEvent::Turn {
                yaw: -yaw,
                pitch: -pitch,
            });
        }
        // The view's centre is a point at height zero, so an object on high
        // ground sits above the middle: aim past it along the view, by the
        // ground's height times the cotangent of the pitch (30 degrees at
        // the preset), which brings it to the middle.
        let raised = |host: &SessionHost, at: WorldPoint| {
            let ground = host
                .terrain()
                .and_then(|terrain| raster3d::ground_at(terrain, at[0], at[1]))
                .unwrap_or(0.0);
            let beyond = ground * 3.0f64.sqrt();
            let diagonal = beyond * std::f64::consts::FRAC_1_SQRT_2;
            [at[0] + diagonal, at[1] + diagonal]
        };
        let train_frame = {
            let at = raised(&with, train);
            aim(&mut with, at, 4);
            with.frame().expect("drawable")
        };
        std::fs::write(dir.join("train-modelled.png"), raster2d::png(&train_frame)).expect("png");
        aim(&mut with, station, 0);
        // Each type alone, thirty-two times larger on flat ground with its
        // front along world +x, at the closest zoom (a viewing aid): the
        // engine with its tender behind it, and the car.
        let assets = rt3play::assets::Assets::load(&home, &[]).expect("the installation");
        for (name, tag) in [("Planet Loco", "engine"), ("Boxcar", "car")] {
            let vehicle = assets.vehicle(name).expect("a type of the catalogue");
            let mut placed = vec![(&vehicle.model, 0.0)];
            if let Some((tender, behind)) = &vehicle.tender {
                placed.push((&tender.model, *behind));
            }
            let mut models = Vec::new();
            let (x, z) = (2000.0, 2000.0);
            for (model, behind) in placed {
                let scaled = client_core::scene::Model {
                    positions: model
                        .positions
                        .iter()
                        .map(|[a, b, c]| [a * 32, b * 32, c * 32])
                        .collect(),
                    faces: model.faces.clone(),
                    uv: model.uv.clone(),
                    texture: model.texture.clone(),
                };
                models.push(client_core::scene::ModelInput {
                    beside: client_core::scene::Beside::Train { id: usize::MAX },
                    model: std::rc::Rc::new(scaled),
                    at: [x - behind * 32.0, z],
                    base: 10.0,
                    along: [1.0, 0.0],
                });
            }
            let sheet = client_core::scene::build(&client_core::scene::SceneInput {
                terrain: Some(client_core::scene::TerrainInput {
                    rows: 128,
                    cols: 128,
                    heights: vec![10.0; 128 * 128],
                    water: None,
                }),
                models,
                ..client_core::scene::SceneInput::default()
            });
            let centre_x = x - 32.0
                * vehicle
                    .tender
                    .as_ref()
                    .map_or(0.0, |(_, behind)| behind / 2.0);
            let camera = raster3d::Camera3::new(
                &ViewState::at([centre_x, z + 250.0], 64).expect("a zoom"),
                raster3d::DEFAULT_YAW,
                raster3d::DEFAULT_PITCH,
                1200,
                700,
            )
            .expect("camera");
            std::fs::write(
                dir.join(format!("sheet-{tag}.png")),
                raster2d::png(&raster3d::render(&sheet, &camera)),
            )
            .expect("png");
        }
    }
    assert!(
        differing(&modelled, &declared) > 500,
        "the station is drawn differently"
    );
    // A station box's roof is the one colour no other declared geometry
    // has: there without the models, gone with them.
    let roofs = [shaded(raster2d::palette::STATION_MARKER, 26)];
    let drawn: usize = roofs.iter().map(|colour| count(&declared, *colour)).sum();
    assert!(
        drawn > 100,
        "the declared station's roof covers {drawn} pixels"
    );
    assert_eq!(
        roofs
            .iter()
            .map(|colour| count(&modelled, *colour))
            .sum::<usize>(),
        0,
        "no declared station roof is drawn with the models there"
    );
}
