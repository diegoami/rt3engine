//! The visual plan's V4 on a real map: a *Go West!* start shows Boston and
//! Buffalo as settlements, the map's one building by its own type's model,
//! and a built station by the station's, at the heading it was built with.
//! The run needs the installation (`RT3_HOME`) and skips without it. With
//! `RT3_FRAME_DUMP` naming a directory it writes the frames it looks at and
//! prints how long each took (private: never committed).

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use client_core::input::InputEvent;
use client_core::scene::{local_x_axis, Beside, BuildingKind, Item, Model};
use client_core::view::ViewState;
use engine::session::SessionOrder;
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::{store, Projection, SessionHost};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 446;

fn home() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("RT3_HOME")?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn host(temp: &Temp, home: &Path) -> SessionHost {
    let (checkpoint, log) = (temp.0.join("session.json"), temp.0.join("orders.jsonl"));
    let _ = std::fs::remove_dir_all(&temp.0);
    std::fs::create_dir_all(&temp.0).expect("temp dir");
    let init = SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.to_path_buf()),
        json: false,
        action: Action::InitMap {
            map: "Go West!".to_string(),
            months: 324,
            seed: 7,
            costs: false,
            computer_players: 0,
        },
    };
    assert_eq!(
        format!("{:?}", run(init)),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );
    store::open(
        checkpoint,
        log,
        Some(home.to_path_buf()),
        |_| ViewState::new([0.0, 0.0], 1),
        WIDTH,
        HEIGHT,
    )
    .expect("open the pair")
    .with_projection(Projection::ThreeD)
}

type Placed = (Beside, Rc<Model>, Vec<[i64; 3]>);

fn models(host: &SessionHost) -> Vec<Placed> {
    host.scene()
        .items
        .into_iter()
        .filter_map(|item| match item {
            Item::Model {
                beside,
                model,
                positions,
            } => Some((beside, model, positions)),
            _ => None,
        })
        .collect()
}

/// Draws the frame, and with `RT3_FRAME_DUMP` writes it and its time.
fn look(host: &SessionHost, name: &str) -> raster2d::Frame {
    let start = Instant::now();
    let frame = host.frame().expect("drawable");
    let took = start.elapsed();
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        std::fs::write(dir.join(format!("{name}.png")), raster2d::png(&frame)).expect("png");
        eprintln!("{name}: {} ms", took.as_micros() as f64 / 1000.0);
    }
    frame
}

fn zoom(host: &mut SessionHost, steps: i32) {
    let anchor_world = host.view().centre();
    host.input(InputEvent::Zoom {
        steps,
        anchor_world,
    });
}

#[test]
fn boston_and_buffalo_are_settlements_and_the_port_is_a_port() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the Go West! towns");
        return;
    };
    let temp = Temp(std::env::temp_dir().join(format!("rt3play-towns-{}", std::process::id())));
    let mut host = host(&temp, &home);
    let digest = host.session().state_digest();
    let site = host.session().track_site().clone();

    // What the map holds: one building, a type the installation knows.
    let assets = rt3play::assets::Assets::load(
        &home,
        &[site.footprints[0].building_type.clone(), "Nowhere".into()],
    )
    .expect("the installation");
    assert_eq!(site.footprints.len(), 1);
    assert_eq!(site.footprints[0].building_type, "Port");
    assert!(assets.buildings.knows("Port") && !assets.buildings.knows("Nowhere"));
    let port = assets
        .buildings
        .of(BuildingKind::Building, "Port")
        .expect("its model");
    let station = assets
        .buildings
        .of(BuildingKind::Station, "Nowhere")
        .expect("the default station");

    for (index, name) in ["boston", "buffalo"].into_iter().enumerate() {
        assert!(host.focus_town(index), "{name}");
        let town = host
            .session()
            .places()
            .iter()
            .position(|place| place.name.eq_ignore_ascii_case(name))
            .expect("a place");
        let drawn = models(&host);
        let houses = drawn
            .iter()
            .filter(|(beside, ..)| *beside == Beside::Town { town })
            .count();
        assert!(houses >= 6, "{name} has {houses} houses");
        assert!(
            drawn.iter().all(|(_, model, _)| model != station),
            "nothing is drawn as a station before one is built"
        );
        let ports: Vec<&Placed> = drawn
            .iter()
            .filter(|(beside, ..)| matches!(beside, Beside::Footprint { .. }))
            .collect();
        if name == "boston" {
            assert_eq!(ports.len(), 1);
            assert_eq!(ports[0].1, *port);
            // Its piles stand in the water and its deck is over it.
            let heights = ports[0].2.iter().map(|[_, height, _]| height / 16);
            let (low, high) = (heights.clone().min(), heights.max());
            assert!(low < Some(-50) && high > Some(50), "{low:?} to {high:?}");
        } else {
            assert!(ports.is_empty());
        }
        look(&host, &format!("{name}-game"));
        for (steps, zoomed) in [
            (1, "close"),
            (1, "detail"),
            (-3, "region"),
            (-1, "overview"),
        ] {
            zoom(&mut host, steps);
            look(&host, &format!("{name}-{zoomed}"));
        }
    }
    assert_eq!(host.session().state_digest(), digest);
    assert_eq!(host.session().track_site(), &site);

    // A station by each town, where the rules allow one: its own model, on
    // its footprint, turned as it was built.
    for (index, name) in ["boston", "buffalo"].into_iter().enumerate() {
        assert!(host.focus_town(index));
        let town = host.objective_towns()[index].at;
        let before = models(&host).len();
        let heading = std::f64::consts::FRAC_PI_4 * (index as f64 + 1.0);
        let built = (-3..=3)
            .flat_map(|x| (-3..=3).map(move |z| [f64::from(x) * 60.0, f64::from(z) * 60.0]))
            .map(|[x, z]| [town[0] + x, town[1] + z])
            .find(|at| {
                let order = SessionOrder::BuildStation { at: *at, heading };
                let mut trial = host.session().clone();
                trial.apply(order).is_ok()
            })
            .expect("a site");
        host.select_tool(client_core::Tool::Station);
        // A step is 45 degrees, and the tool keeps the last heading.
        host.turn_station(1);
        host.input(InputEvent::PointerDown {
            id: 0,
            world: built,
            button: client_core::input::Button::Primary,
            t_ms: 1_000 * (index as u64 + 1),
        });
        host.input(InputEvent::PointerUp {
            id: 0,
            world: built,
            t_ms: 1_000 * (index as u64 + 1) + 40,
        });
        assert_eq!(host.orders().len(), index + 1, "{:?}", host.message());
        let footprint = host
            .session()
            .track_site()
            .footprints
            .last()
            .expect("the station");
        let slot = footprint.slot;
        let drawn = models(&host);
        let (_, model, positions) = drawn
            .iter()
            .find(|(beside, ..)| *beside == Beside::Footprint { slot })
            .expect("the station's model");
        assert_eq!(model, station);
        assert!(drawn.len() <= before + 1, "houses only give way");
        // The model's own axes, read back from where its corners went.
        let [a, b, ..] = footprint.polygon.as_slice() else {
            panic!("a rectangle");
        };
        let long = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let axis = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
        let wanted = local_x_axis(heading);
        assert!((axis[0] - wanted[0]).abs() + (axis[1] - wanted[1]).abs() < 1e-6);
        for (vertex, model) in positions.iter().zip(&station.positions) {
            let offset = [
                vertex[0] as f64 / 16.0 - built[0],
                vertex[2] as f64 / 16.0 - built[1],
            ];
            let along = offset[0] * axis[0] + offset[1] * axis[1];
            assert!((along - model[0] as f64 / 16.0).abs() < 0.5);
        }
        host.input(InputEvent::Cancel);
        host.select_tool(client_core::Tool::Select);
        look(&host, &format!("{name}-station-game"));
        zoom(&mut host, 2);
        look(&host, &format!("{name}-station-detail"));
    }
}
