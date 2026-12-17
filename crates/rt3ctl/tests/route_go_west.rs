//! Milestone 10 claim C6 (#283) on the installation's *Go West!*: the
//! declared route search finds a connected path from a station serving
//! Boston to one serving Buffalo over the map's own terrain, and the session
//! pair takes it, steep ground and all. The run needs the installation
//! (`RT3_HOME`) and skips without it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::route::find_route;
use engine::session::{Session, BUILT_STATION_BASE};
use engine::track::WorldPoint;
use engine::track::{grade_band, station_points, RED_GRADE};
use rt3ctl::session_cmd::SessionStore;
use serde_json::Value;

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

impl Temp {
    fn new() -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3ctl-gowest-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir");
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn session_command(home: &Path, temp: &Temp, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["sim", "session"])
        .args(args)
        .arg("--checkpoint")
        .arg(temp.0.join("session.json"))
        .arg("--log")
        .arg(temp.0.join("orders.jsonl"))
        .arg("--path")
        .arg(home)
        .output()
        .expect("run rt3ctl")
}

fn summary(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    serde_json::from_str(text.lines().last().unwrap()).expect("a JSON summary")
}

/// The order's log form, as `serde_json` writes it: the argument must be
/// the canonical text.
fn build_order(at: WorldPoint) -> String {
    serde_json::to_string(&serde_json::json!({
        "build-station": {"at": [at[0], at[1]], "heading": 0.0}
    }))
    .unwrap()
}

fn open(home: &Path, temp: &Temp) -> Session {
    SessionStore::open(
        temp.0.join("session.json"),
        temp.0.join("orders.jsonl"),
        Some(home.to_path_buf()),
    )
    .map_err(|refusal| refusal.to_string())
    .expect("the pair opens")
    .session
}

/// The first legal point on a square spiral about `centre`, 23 units apart.
fn legal_point(session: &Session, centre: WorldPoint) -> WorldPoint {
    let mut candidates: Vec<WorldPoint> = Vec::new();
    for dx in -20_i32..=20 {
        for dz in -20_i32..=20 {
            candidates.push([
                centre[0] + 23.0 * f64::from(dx),
                centre[1] + 23.0 * f64::from(dz),
            ]);
        }
    }
    candidates.sort_by(|a, b| {
        engine::track::distance(*a, centre)
            .total_cmp(&engine::track::distance(*b, centre))
            .then(a[0].total_cmp(&b[0]))
            .then(a[1].total_cmp(&b[1]))
    });
    candidates
        .into_iter()
        .find(|at| session.check_station(*at, 0.0).is_ok())
        .expect("a legal point within 460 units of the city's marker")
}

#[test]
fn a_declared_route_connects_boston_to_buffalo_and_the_pair_takes_it() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the Go West! route search");
        return;
    };
    let temp = Temp::new();
    summary(session_command(
        &home,
        &temp,
        &["init", "--map", "Go West!", "--months", "324"],
    ));
    let city = |name: &str| {
        open(&home, &temp)
            .places()
            .iter()
            .find(|place| place.name == name)
            .expect("a city")
            .at
    };
    for name in ["Boston", "Buffalo"] {
        let at = legal_point(&open(&home, &temp), city(name));
        summary(session_command(
            &home,
            &temp,
            &["order", "--order", &build_order(at)],
        ));
    }
    let session = open(&home, &temp);
    let stations = session.built_stations();
    let [_, from] = station_points(stations[0].at, stations[0].heading);
    let [to, _] = station_points(stations[1].at, stations[1].heading);

    let started = std::time::Instant::now();
    let route =
        find_route(&session.track_world(), from, to).expect("a route from Boston to Buffalo");
    eprintln!(
        "route: {} vertices, {:.0} units, steepest {:.1}%, found in {:?}",
        route.points.len(),
        route.length,
        100.0 * route.steepest_grade,
        started.elapsed()
    );
    assert_eq!(route.points[0], from);
    assert_eq!(*route.points.last().unwrap(), to);
    // Boston is some 31,000 units from Buffalo: the route is not a short cut.
    let straight = engine::track::distance(from, to);
    // Segments the original's own 5 % limit would have refused: the route
    // has several, and no route below 20 % exists on the declared sampler
    // (the search weighs grade, and still crosses 21 % to 74 % in eight
    // places), so *Go West!* could not be completed with the refusal.
    let grades: Vec<f64> = route
        .points
        .windows(2)
        .map(|pair| engine::track::steepest_grade(pair[0], pair[1], &session.track_world()))
        .collect();
    assert!(grades.iter().filter(|g| **g > RED_GRADE).count() >= 8);
    assert!(grades.iter().cloned().fold(0.0, f64::max) > 0.2);
    assert!(route.length >= straight && route.length < 2.0 * straight);
    // The grade is measured and banded, never refused: the original's own
    // track exceeds 5 % too.
    assert_eq!(
        grade_band(route.steepest_grade),
        engine::track::GradeBand::Red
    );

    let order = serde_json::to_string(&serde_json::json!({
        "build-track-path": {
            "joins": [
                {"station": {"point": 1, "station": BUILT_STATION_BASE}},
                {"station": {"point": 0, "station": BUILT_STATION_BASE + 1}},
            ],
            "points": route.points.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>(),
        }
    }))
    .unwrap();
    summary(session_command(&home, &temp, &["order", "--order", &order]));
    let laid = open(&home, &temp);
    assert_eq!(laid.network().paths().len(), 1);
    // Both stations are on one chain: connected.
    let mut offered: Vec<usize> = laid
        .station_places()
        .iter()
        .map(|place| place.station)
        .collect();
    offered.sort_unstable();
    assert_eq!(offered, [BUILT_STATION_BASE, BUILT_STATION_BASE + 1]);
    let places = laid.station_places();
    assert_eq!(places[0].chain, places[1].chain);
}
