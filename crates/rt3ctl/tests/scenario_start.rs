//! Milestone 10 claim C4 (#281), on the installation's maps: the year words
//! and the content of *Go West!* the scenario start reads, and
//! `rt3ctl sim session init --map` with its pair. The runs need the
//! installation (`RT3_HOME`) and skip without it; the refusals that happen
//! before a boot run everywhere.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::session::{Session, SessionOrder};
use rt3_kit::map::GmpMap;
use rt3_kit::{cities, companies, players};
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

fn map_bytes(home: &Path, name: &str) -> Vec<u8> {
    fs::read(home.join("maps").join(format!("{name}.gmp"))).expect("a shipped map")
}

fn label(record: &cities::CityRecord) -> String {
    let bytes = record.label_bytes().expect("a label field");
    let used = bytes.split(|byte| *byte == 0).next().unwrap();
    String::from_utf8_lossy(used).into_owned()
}

#[test]
fn year_words_of_every_shipped_map_are_ordered_and_name_the_start() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the year word check");
        return;
    };
    let (mut maps, mut equal) = (0, 0);
    for entry in fs::read_dir(home.join("maps")).expect("maps directory") {
        let path = entry.expect("entry").path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gmp"))
        {
            continue;
        }
        let bytes = fs::read(&path).expect("map");
        let Ok(map) = GmpMap::from_bytes(&path, &bytes) else {
            continue; // the three 9609 and 9610 maps, which are not read
        };
        let [low, high, middle] = map.year_words();
        assert!(
            low <= middle && middle <= high,
            "{}: {low} {high} {middle}",
            path.display()
        );
        assert_eq!(map.start_year(), middle);
        maps += 1;
        equal += usize::from(low == high && high == middle);
    }
    assert_eq!((maps, equal), (40, 28));

    // The two maps the start year was checked against: a fresh native game
    // of *British Isles* showed January 1829.
    for (name, year) in [("Go West!", 1840), ("British Isles", 1829)] {
        let bytes = map_bytes(&home, name);
        let map = GmpMap::from_bytes(Path::new(name), &bytes).unwrap();
        assert_eq!(map.year_words(), [year; 3], "{name}");
        // The tagged calendar says 1830 for both: it is not the start.
        assert_eq!(rt3_kit::calendar::read(&bytes).unwrap().start.year, 1830);
    }
}

#[test]
fn go_west_has_boston_and_buffalo_no_company_and_four_players() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the Go West! content check");
        return;
    };
    let bytes = map_bytes(&home, "Go West!");
    let collection = cities::read(&bytes).expect("city collection");
    let markers = cities::read_markers(&bytes, &collection).expect("city markers");
    assert_eq!(collection.records.len(), 59);
    let find = |name: &str| {
        let found: Vec<_> = collection
            .records
            .iter()
            .zip(&markers)
            .filter(|(record, _)| label(record) == name)
            .collect();
        assert_eq!(found.len(), 1, "{name}");
        let (record, marker) = found[0];
        (
            record.slot,
            [marker.position[0] / 92.0, marker.position[2] / 92.0],
        )
    };
    let (boston, at) = find("Boston");
    assert_eq!(boston, 25);
    assert!(
        (at[0] - 340.4).abs() < 0.1 && (at[1] - 99.0).abs() < 0.1,
        "{at:?}"
    );
    let (buffalo, at) = find("Buffalo");
    assert_eq!(buffalo, 60);
    assert!(
        (at[0] - 6.3).abs() < 0.1 && (at[1] - 148.9).abs() < 0.1,
        "{at:?}"
    );

    // Gap: the city collection also holds 24 region markers (slots 1 to 24,
    // at column 4 of the map, rows 1, 3, ... 47), which are not cities. The
    // session's world counts them in its city records.
    let regions: Vec<_> = collection
        .records
        .iter()
        .zip(&markers)
        .filter(|(_, marker)| marker.position[0] / 92.0 == 4.0)
        .map(|(record, _)| record.slot)
        .collect();
    assert_eq!(regions, (1..=24).collect::<Vec<_>>());

    assert_eq!(companies::read(&bytes).expect("companies").records.len(), 0);
    assert_eq!(players::read(&bytes).expect("players").records.len(), 4);
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        let path = std::env::temp_dir().join(format!(
            "rt3ctl-mapstart-{}-{}-{tag}",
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

fn rt3ctl(home: &Path, temp: &Temp, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
        .args(["sim", "session"])
        .args(args)
        .args(["--checkpoint"])
        .arg(temp.0.join("session.json"))
        .args(["--log"])
        .arg(temp.0.join("orders.jsonl"))
        .args(["--path"])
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

#[test]
fn init_map_makes_a_pair_that_steps_takes_an_order_at_tick_zero_and_resumes() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the init --map run");
        return;
    };
    let temp = Temp::new("pair");
    let start = summary(rt3ctl(
        &home,
        &temp,
        &["init", "--map", "Go West!", "--months", "12", "--seed", "5"],
    ));
    assert_eq!(start["tick"], 0);
    assert_eq!(start["orders"], 0);
    assert_eq!(start["horizon_months"], 12);

    // The checkpoint names the map and its digest, and no save.
    let checkpoint: Value =
        serde_json::from_slice(&fs::read(temp.0.join("session.json")).unwrap()).unwrap();
    assert_eq!(checkpoint["boot"]["map"], "Go West!");
    assert_eq!(
        checkpoint["boot"]["map_sha256"],
        rt3_kit::save::sha256(&map_bytes(&home, "Go West!"))
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    assert!(checkpoint["boot"].get("save").is_none());

    // The first order lands at tick 0.
    let ordered = summary(rt3ctl(&home, &temp, &["set-horizon", "--months", "24"]));
    assert_eq!(ordered["tick"], 0);
    assert_eq!(ordered["orders"], 1);
    let log = fs::read_to_string(temp.0.join("orders.jsonl")).unwrap();
    let line: Value = serde_json::from_str(log.lines().nth(1).unwrap()).unwrap();
    assert_eq!(
        (line["seq"].as_u64(), line["at_tick"].as_u64()),
        (Some(1), Some(0))
    );

    let stepped = summary(rt3ctl(&home, &temp, &["step", "--ticks", "95"]));
    assert_eq!(stepped["tick"], 95);
    assert_eq!(stepped["month"], 3);
    let resumed = summary(rt3ctl(&home, &temp, &["resume", "--json"]));
    assert_eq!(resumed["state_sha256"], stepped["state_sha256"]);

    // The client opens it: the session as the pair produces it.
    let opened = SessionStore::open(
        temp.0.join("session.json"),
        temp.0.join("orders.jsonl"),
        Some(home.clone()),
    )
    .map_err(|refusal| refusal.to_string())
    .expect("the pair opens");
    let session: &Session = &opened.session;
    assert_eq!(session.scenario_start().map(|start| start.year), Some(1840));
    assert_eq!(session.player().cash, 250_000.0);
    assert_eq!(session.world().map_name, "Go West!");
    assert_eq!(session.world().city_records, 59);
    assert!(session.path().is_none() && session.player_train().is_none());
    assert!(session.chains().is_empty() && session.network().paths().is_empty());
    assert!(opened.track.records.is_empty());
    assert!(
        !session.track_site().footprints.is_empty(),
        "the map's buildings are obstacles"
    );
    assert_eq!(session.orders().len(), 1);
    assert!(matches!(
        session.orders()[0].order,
        SessionOrder::SetHorizon { months: Some(24) }
    ));
    assert_eq!(session.tick(), 95);
}

#[test]
fn init_map_refuses_what_it_cannot_start() {
    let temp = Temp::new("refusals");
    // Without an installation, an empty directory stands in for one: the
    // refusals come before any map is read, but the last one needs it to
    // lack the map. The pair must not lie inside it.
    let stand_in = Temp::new("refusals-home");
    let home = home().unwrap_or_else(|| stand_in.0.clone());
    let refused = |args: &[&str], needle: &str| {
        let output = rt3ctl(&home, &temp, args);
        assert!(!output.status.success(), "{args:?}");
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(error.contains(needle), "{args:?}: {error}");
        assert!(!temp.0.join("session.json").exists(), "nothing is written");
    };
    refused(&["init", "--map", "Go West!"], "needs --months");
    refused(
        &[
            "init", "--map", "Go West!", "--save", "s.gms", "--months", "1",
        ],
        "takes no --save",
    );
    refused(
        &["init", "--map", "../Go West!", "--months", "1"],
        "not a map name",
    );
    refused(&["init", "--map", "Go West!", "--months", "0"], "above 0");
    // A map the installation does not have.
    refused(
        &["init", "--map", "No Such Map", "--months", "1"],
        "no readable map",
    );
}
