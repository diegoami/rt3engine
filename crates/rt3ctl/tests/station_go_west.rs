//! Milestone 10 claim C5 (#282) on the installation's *Go West!*: a station
//! serving Boston and one serving Buffalo are built through the session
//! pair's log (`rt3ctl sim session order`), each on the first legal point
//! found around the city's marker, and the pair resumes to the same digest.
//! The run needs the installation (`RT3_HOME`) and skips without it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::session::{Session, BUILT_STATION_BASE};
use engine::track::WorldPoint;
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
fn a_station_serving_boston_and_one_serving_buffalo_are_built_and_resume() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the Go West! station run");
        return;
    };
    let temp = Temp::new();
    summary(session_command(
        &home,
        &temp,
        &["init", "--map", "Go West!", "--months", "324"],
    ));
    let session = open(&home, &temp);
    // The places are the map's 35 cities, without the 24 region markers.
    assert_eq!(session.places().len(), 35);
    let city = |name: &str| {
        session
            .places()
            .iter()
            .find(|place| place.name == name)
            .unwrap_or_else(|| panic!("{name} is a place"))
            .at
    };
    let (boston, buffalo) = (city("Boston"), city("Buffalo"));
    assert!((boston[0] / 92.0 - 340.4).abs() < 0.1 && (boston[1] / 92.0 - 99.0).abs() < 0.1);
    assert!((buffalo[0] / 92.0 - 6.3).abs() < 0.1 && (buffalo[1] / 92.0 - 148.9).abs() < 0.1);

    let mut points = Vec::new();
    for centre in [boston, buffalo] {
        let at = legal_point(&open(&home, &temp), centre);
        points.push(at);
        let order = build_order(at);
        let done = summary(session_command(&home, &temp, &["order", "--order", &order]));
        assert_eq!(done["tick"], 0);
    }

    let built = open(&home, &temp);
    let stations = built.built_stations();
    assert_eq!(stations.len(), 2);
    assert_eq!(stations[0].id, BUILT_STATION_BASE);
    assert_eq!(stations[0].label, "Boston Station");
    assert_eq!(stations[0].serves, ["Boston"]);
    assert_eq!(stations[1].label, "Buffalo Station");
    assert_eq!(stations[1].serves, ["Buffalo"]);
    assert_eq!([stations[0].at, stations[1].at], [points[0], points[1]]);
    assert_eq!(built.player().cash, 250_000.0, "free");
    // The footprints and connection points are in the site the client draws.
    let types: Vec<&str> = built
        .track_site()
        .footprints
        .iter()
        .filter(|footprint| footprint.slot >= BUILT_STATION_BASE)
        .map(|footprint| footprint.building_type.as_str())
        .collect();
    assert_eq!(types, ["ClpbrdStationSml", "ClpbrdStationSml"]);
    assert_eq!(built.track_site().stations.len(), 4);

    // The same spot twice is a refusal, and the pair is unchanged by it.
    let refused = session_command(&home, &temp, &["order", "--order", &build_order(points[0])]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("StationRefused"));

    // The pair resumes to the digest the session holds.
    let resumed = summary(session_command(&home, &temp, &["resume", "--json"]));
    let digest: String = built
        .state_digest()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(resumed["state_sha256"], digest);
    assert_eq!(resumed["orders"], 2);
}
