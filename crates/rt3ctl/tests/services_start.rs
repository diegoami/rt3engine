//! Service towers and maintenance sheds in games as they begin
//! (`docs/evidence/service-buildings-v1.md`): one kept from before, a map whose railway has
//! some, and the original's own saves. Needs `RT3_HOME`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use engine::services::Serves;
use engine::session::SessionOrder;
use engine::standing::Service;
use rt3ctl::session_cmd::{new_imported_save_session, new_map_session, SessionStore};
use serde_json::Value;

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the games with towers and sheds");
    }
    home
}

/// A game of before goes on as it was: its stations fill the train, and no tower is built.
/// The same orders in a new game leave the train dry, until there is a tower.
#[test]
fn a_kept_game_is_served_at_stations_and_a_new_one_at_towers() {
    let Some(home) = home() else { return };
    let dir = std::env::temp_dir().join(format!("rt3-services-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let [checkpoint, log] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    let kept = include_bytes!("../../../tools/fixtures/session-services-0/checkpoint.json");
    let orders = include_bytes!("../../../tools/fixtures/session-services-0/orders.jsonl");
    fs::write(&checkpoint, kept).unwrap();
    fs::write(&log, orders).unwrap();
    let saved: Value = serde_json::from_slice(kept).unwrap();
    assert!(saved["boot"].get("services").is_none());
    let old = SessionStore::open(checkpoint.clone(), log.clone(), Some(home.clone()));
    let mut old = old
        .expect("the kept pair opens at its saved digest")
        .session;
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(old.tick(), 900);
    assert!(!old.has_services());

    let mut new = new_map_session(&home, "Germantown", 1_200, 106, true).expect("a new game");
    assert!(new.has_services());
    for order in old.orders().to_vec() {
        new.apply(order.order).expect("the same");
    }
    let least = |session: &mut engine::session::Session| {
        (0..900).fold(1.0_f64, |least, _| {
            session.step();
            let trains = session.trains();
            least.min(trains[0].haul.expect("a haul").water)
        })
    };
    assert!(least(&mut old) > 0.3);
    assert_eq!(least(&mut new), 0.0, "it found none");
    let train = new.trains()[0].id;
    assert_eq!(new.served_on_way(train), Some(Default::default()));

    let line = new.network().paths().last().expect("a line").clone();
    let (spot, flipped) = new
        .service_spot(Serves::Tower, line[line.len() / 2])
        .expect("track");
    new.apply(SessionOrder::BuildService {
        serves: Serves::Tower,
        path: spot.path,
        at: spot.at,
        flipped,
    })
    .expect("a tower");
    assert!(new.served_on_way(train).expect("a way").water);
    least(&mut new);
    assert!(least(&mut new) > 0.2, "it stops there");
}

/// The order goes through the checkpoint and its log and comes back.
#[test]
fn the_order_is_kept_and_resumed() {
    let Some(home) = home() else { return };
    let dir = std::env::temp_dir().join(format!("rt3-services-cli-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let run = |action: &str, more: &[&str]| -> Value {
        let done = Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
            .args(["sim", "session", action, "--checkpoint"])
            .arg(dir.join("session.json"))
            .arg("--log")
            .arg(dir.join("orders.jsonl"))
            .arg("--path")
            .arg(&home)
            .args(more)
            .output()
            .unwrap();
        assert!(done.status.success(), "{action}: {done:?}");
        let said = String::from_utf8(done.stdout).unwrap();
        serde_json::from_str(said.trim().lines().last().unwrap()).unwrap()
    };
    let new = [
        "--map",
        "Germantown",
        "--months",
        "12",
        "--seed",
        // Here no house stands where the kept game has its line.
        "106",
        "--costs",
    ];
    run("init", &new);
    let old = include_str!("../../../tools/fixtures/session-services-0/orders.jsonl");
    for line in old.lines().skip(1) {
        let one: Value = serde_json::from_str(line).unwrap();
        run("order", &["--order", &one["order"].to_string()]);
    }
    let open = || {
        let [checkpoint, log] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
        SessionStore::open(checkpoint, log, Some(home.clone()))
            .expect("opens")
            .session
    };
    let session = open();
    let line = session.network().paths().last().expect("a line").clone();
    let near = line[line.len() / 2];
    let (spot, flipped) = session.service_spot(Serves::Shed, near).expect("track");
    let order = serde_json::json!({"build-service": {
        "at": spot.at, "flipped": flipped, "path": spot.path, "serves": "shed",
    }});
    run("order", &["--order", &order.to_string()]);
    let built = open();
    let own = &built.own_standing().expect("it stands").buildings;
    assert_eq!(own.last().map(|one| one.service), Some(Service::Shed));
    let stepped = run("step", &["--ticks", "60"]);
    let resumed = run("resume", &["--json"]);
    assert_eq!(resumed["state_sha256"], stepped["state_sha256"]);
    let boot: Value = serde_json::from_slice(&fs::read(dir.join("session.json")).unwrap()).unwrap();
    assert_eq!(boot["boot"]["services"], 1);
    let _ = fs::remove_dir_all(&dir);
}

/// What stood on the map as the game began serves the railway's trains there.
#[test]
fn a_railway_that_stands_has_its_towers_and_sheds() {
    let Some(home) = home() else { return };
    let session = new_map_session(&home, "Japan Trembles", 1_200, 7, true).expect("a start");
    let own = &session.own_standing().expect("a railway").buildings;
    let count = |service| own.iter().filter(|one| one.service == service).count();
    println!(
        "{} towers, {} sheds",
        count(Service::Tower),
        count(Service::Shed)
    );
    let served: Vec<_> = session
        .trains()
        .iter()
        .filter_map(|train| session.served_on_way(train.id))
        .collect();
    println!("{served:?}");
    assert!(count(Service::Tower) > 0 && !served.is_empty());
    assert!(served.iter().any(|supply| supply.water));
}

/// The saves of a game of *Germantown* (`docs/evidence/rivals-observed-v1.md`): each of the
/// others' lines has its shed and its towers, on its track, and each train the water, the
/// sand and the oil that the save gives.
#[test]
fn an_original_save_has_its_towers_and_what_each_train_has_left() {
    let Some(home) = home() else { return };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let runs = std::env::var_os("RT3_RIVALS_RUNS").map_or_else(
        || root.join(".cache/research/original-rivals-2026-12-25/saves"),
        |runs| root.join(runs),
    );
    let save = runs.join("germantown/g1/month-60.gms");
    if !save.is_file() {
        eprintln!("g1 is not there; skipping its towers and sheds");
        return;
    }
    let session = new_imported_save_session(&home, &save, 24, 0).expect("a session");
    assert!(session.has_services());
    let bytes = fs::read(&save).expect("read");
    let said = rt3_kit::standing::read(&bytes).expect("the railways");
    let others = session.others();
    assert_eq!(others.len(), 4);
    let mut towers = Vec::new();
    for one in others {
        let count = |service| {
            let kind = one.buildings.iter().filter(|one| one.service == service);
            assert!(kind.clone().all(|one| one.on.is_some()), "on its track");
            kind.count()
        };
        towers.push(count(Service::Tower));
        assert_eq!(count(Service::Shed), 1);
    }
    towers.sort_unstable();
    assert_eq!(towers, [1, 1, 1, 2]);
    let mut levels: Vec<[u64; 3]> = said
        .trains
        .iter()
        .map(|one| [one.water, one.sand, one.oil].map(f64::to_bits))
        .collect();
    let mut ours: Vec<[u64; 3]> = session
        .rivals()
        .iter()
        .flat_map(|one| &one.trains)
        .filter_map(|train| train.haul)
        .map(|haul| [haul.water, haul.sand, haul.oil].map(f64::to_bits))
        .collect();
    levels.sort_unstable();
    ours.sort_unstable();
    assert_eq!(ours, levels);
    assert_eq!(ours.len(), 8);
}
