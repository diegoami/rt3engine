//! Install-backed HTTP checks for the M7 observer: server/client, snapshot,
//! read-only reads, controls and deterministic replay.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

fn env_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_rt3ctl")
}

fn spawn(home: &std::path::Path, track_save: &std::path::Path) -> (Child, u16) {
    spawn_months(home, track_save, 24)
}

fn spawn_months(home: &std::path::Path, track_save: &std::path::Path, months: u32) -> (Child, u16) {
    spawn_with(home, track_save, months, &[])
}

fn spawn_with(
    home: &std::path::Path,
    track_save: &std::path::Path,
    months: u32,
    more: &[&str],
) -> (Child, u16) {
    let mut child = Command::new(exe())
        .args(["observe", "British Isles", "--months"])
        .arg(months.to_string())
        .args(["--track-save"])
        .arg(track_save)
        .args(["--path"])
        .arg(home)
        .args(["--port", "0"])
        .args(more)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rt3ctl observe");
    let stdout = child.stdout.take().expect("stdout");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let _ = sender.send(line);
    });
    let line = receiver
        .recv_timeout(Duration::from_secs(60))
        .expect("server startup");
    assert!(
        line.trim().starts_with("listening on http://127.0.0.1:"),
        "the observer must report its loopback address: {line:?}"
    );
    let port = line
        .trim()
        .rsplit(':')
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| {
            let _ = child.kill();
            panic!("no listening address: {line:?}");
        });
    (child, port)
}

fn request(port: u16, method: &str, path: &str, body: &str) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("write request");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).expect("read response");
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("headers");
    let head = String::from_utf8_lossy(&response[..split]);
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .expect("status");
    (status, response[split + 4..].to_vec())
}

fn state(port: u16) -> Value {
    let (status, body) = request(port, "GET", "/api/state", "");
    assert_eq!(status, 200);
    serde_json::from_slice(&body).expect("state JSON")
}

fn control(port: u16, body: &str) -> Value {
    let (status, response) = request(port, "POST", "/api/control", body);
    assert_eq!(
        status,
        200,
        "control failed: {}",
        String::from_utf8_lossy(&response)
    );
    serde_json::from_slice(&response).expect("control JSON")
}

#[test]
fn observer_serves_the_client_state_and_replays_controls() {
    let (Some(home), Some(track_save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping observer check");
        return;
    };
    let (mut child, port) = spawn(&home, &track_save);

    let (status, root) = request(port, "GET", "/", "");
    assert_eq!(status, 200);
    let root = String::from_utf8(root).expect("HTML");
    assert!(root.contains("RT3 Observer"));
    for id in [
        "map",
        "trains",
        "economy",
        "cargoMore",
        "dispatchForm",
        "dwell",
        "receiptBox",
        "routeBar",
        "cash",
        "status",
        "start",
        "pause",
        "step",
        "reset",
        "speed",
    ] {
        assert!(
            root.contains(&format!("id=\"{id}\"")),
            "missing client control {id}"
        );
    }

    let (status, png) = request(port, "GET", "/api/map.png", "");
    assert_eq!(status, 200);
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "not a PNG");

    let initial = state(port);
    assert_eq!(initial["tick"], 0);
    assert_eq!(initial["month"], 0);
    assert_eq!(initial["horizon_ticks"], 720);
    assert_eq!(initial["months"], 24);
    assert!(!initial["cargo"].as_array().expect("cargo").is_empty());
    let initial_hash = initial["state_sha256"].as_str().expect("hash").to_string();

    let stepped = control(port, r#"{"action":"step","ticks":5}"#);
    assert_eq!(stepped["tick"], 5);
    let after_step = state(port);
    assert_eq!(after_step["tick"], 5);

    let read_again = state(port);
    assert_eq!(read_again["tick"], 5, "state reads must not mutate");
    assert_eq!(read_again["state_sha256"], after_step["state_sha256"]);

    control(port, r#"{"action":"reset"}"#);
    assert_eq!(state(port)["state_sha256"], initial_hash);

    control(port, r#"{"action":"step","ticks":5}"#);
    control(port, r#"{"action":"step","ticks":5}"#);
    let split_hash = state(port)["state_sha256"]
        .as_str()
        .expect("hash")
        .to_string();
    control(port, r#"{"action":"reset"}"#);
    control(port, r#"{"action":"step","ticks":10}"#);
    assert_eq!(state(port)["state_sha256"], split_hash, "control replay");

    control(port, r#"{"action":"start"}"#);
    assert_eq!(state(port)["running"], true);
    control(port, r#"{"action":"pause"}"#);
    assert_eq!(state(port)["running"], false);
    let before_speed = state(port);
    control(port, r#"{"action":"speed","value":20}"#);
    let after_speed = state(port);
    assert_eq!(after_speed["speed"], 20);
    assert_eq!(
        after_speed["state_sha256"], before_speed["state_sha256"],
        "speed must change pacing only"
    );
    assert_eq!(after_speed["tick"], before_speed["tick"]);

    control(port, r#"{"action":"reset"}"#);
    control(port, r#"{"action":"step","ticks":720}"#);
    let accepted = state(port);
    assert_eq!(accepted["tick"], 720);
    assert_eq!(accepted["month"], 24);
    assert_eq!(
        accepted["state_sha256"],
        "51c0089a5207cced537b1b745aa460f96ad1b26a7868ee071c737de6f4790b21"
    );
    assert_eq!(
        accepted["companies"]["player"]["cash"],
        2_397.783_629_596_517_6
    );
    assert_eq!(accepted["companies"]["player"]["trips"], 3);
    assert_eq!(
        accepted["companies"]["competitor"]["cash"],
        799.261_209_865_505_7
    );
    assert_eq!(accepted["companies"]["competitor"]["trips"], 1);

    control(port, r#"{"action":"reset"}"#);
    control(port, r#"{"action":"step","ticks":720}"#);
    assert_eq!(state(port)["state_sha256"], accepted["state_sha256"]);

    let (status, _) = request(port, "GET", "/missing", "");
    assert_eq!(status, 404);
    let (status, _) = request(port, "POST", "/api/control", "not json");
    assert_eq!(status, 400);

    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn observer_rejects_an_oversized_header() {
    let (Some(home), Some(track_save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping observer header check");
        return;
    };
    let (mut child, port) = spawn(&home, &track_save);
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    write!(
        stream,
        "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Pad: {}\r\nConnection: close\r\n\r\n",
        "a".repeat(70_000)
    )
    .expect("write request");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).expect("read response");
    let head = String::from_utf8_lossy(&response);
    assert!(
        head.starts_with("HTTP/1.1 413"),
        "oversized header accepted: {}",
        head.chars().take(80).collect::<String>()
    );
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn observer_rejects_an_oversized_body() {
    let (Some(home), Some(track_save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping observer body check");
        return;
    };
    let (mut child, port) = spawn(&home, &track_save);
    let body = "a".repeat(70_000);
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    write!(
        stream,
        "POST /api/control HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("write request");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).expect("read response");
    let head = String::from_utf8_lossy(&response);
    assert!(
        head.starts_with("HTTP/1.1 413"),
        "oversized body accepted: {}",
        head.chars().take(80).collect::<String>()
    );
    let (status, _) = request(port, "GET", "/api/state", "");
    assert_eq!(status, 200, "a normal request must still work");
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn observer_rejects_a_track_save_for_another_map() {
    let (Some(home), Some(track_save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping observer mismatch check");
        return;
    };
    let output = Command::new(exe())
        .args(["observe", "California Island", "--track-save"])
        .arg(&track_save)
        .args(["--path"])
        .arg(&home)
        .args(["--port", "0"])
        .output()
        .expect("run rt3ctl observe");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("track save is for"),
        "unexpected error: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// #108: a session at its horizon reports that it finished and is not
/// running, whether it got there by autoplay or by Step, and Start there
/// leaves that status alone; Reset starts it over.
#[test]
fn observer_reports_completion_and_stops_running_at_the_horizon() {
    let (Some(home), Some(track_save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping observer horizon check");
        return;
    };
    let (mut child, port) = spawn_months(&home, &track_save, 1);
    let initial = state(port);
    assert_eq!(initial["horizon_ticks"], 30);
    assert_eq!(initial["finished"], false);

    // Step to the horizon.
    control(port, r#"{"action":"step","ticks":30}"#);
    let done = state(port);
    assert_eq!(
        (done["tick"].as_u64(), done["finished"].as_bool()),
        (Some(30), Some(true))
    );
    assert_eq!(done["running"], false);

    // Start at the horizon leaves it finished and not running.
    control(port, r#"{"action":"start"}"#);
    let again = state(port);
    assert_eq!(again["running"], false, "start at the horizon");
    assert_eq!(again["finished"], true);
    assert_eq!(again["tick"], 30);
    assert_eq!(again["state_sha256"], done["state_sha256"]);

    // Reset starts over, paused.
    control(port, r#"{"action":"reset"}"#);
    let fresh = state(port);
    assert_eq!(
        (fresh["tick"].as_u64(), fresh["finished"].as_bool()),
        (Some(0), Some(false))
    );
    assert_eq!(fresh["running"], false);

    // Autoplay to the horizon: it stops by itself and stays stopped.
    control(port, r#"{"action":"speed","value":60}"#);
    control(port, r#"{"action":"step","ticks":25}"#);
    control(port, r#"{"action":"start"}"#);
    assert_eq!(state(port)["running"], true, "autoplay before the horizon");
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let finished = loop {
        let now = state(port);
        if now["finished"] == true || std::time::Instant::now() > deadline {
            break now;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(finished["finished"], true, "autoplay reached the horizon");
    assert_eq!(finished["running"], false, "autoplay at the horizon");
    std::thread::sleep(Duration::from_millis(300));
    let later = state(port);
    assert_eq!(later["running"], false);
    assert_eq!(later["state_sha256"], finished["state_sha256"]);

    // A Step that reaches the horizon while running also stops it.
    control(port, r#"{"action":"reset"}"#);
    control(port, r#"{"action":"speed","value":1}"#);
    control(port, r#"{"action":"start"}"#);
    control(port, r#"{"action":"step","ticks":30}"#);
    let stopped = state(port);
    assert_eq!(
        (stopped["finished"].as_bool(), stopped["running"].as_bool()),
        (Some(true), Some(false))
    );

    let (status, page) = request(port, "GET", "/", "");
    assert_eq!(status, 200);
    let page = String::from_utf8(page).expect("HTML");
    assert!(page.contains("id=\"status\"") && page.contains("Run complete"));

    let _ = child.kill();
    let _ = child.wait();
}

/// Steps in chunks until `trips` trips have arrived, or the run finishes.
fn step_until_trips(port: u16, trips: u64) -> Value {
    loop {
        let now = state(port);
        if now["companies"]["player"]["trips"].as_u64() >= Some(trips) || now["finished"] == true {
            return now;
        }
        control(port, r#"{"action":"step","ticks":10}"#);
    }
}

#[test]
fn observer_dispatches_with_a_dwell_and_explains_the_first_trip() {
    let (Some(home), Some(track_save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping observer dispatch check");
        return;
    };
    let (mut child, port) = spawn_months(&home, &track_save, 24);

    // The route, the declared labels and the rules are in the state.
    let boot = state(port);
    let route = &boot["route"];
    assert!(route["from"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(route["to"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(route["length"].as_f64().is_some_and(|l| l > 0.0));
    assert_eq!(route["max_dwell_ticks"], 600);
    assert_eq!(boot["rules"]["fare_per_car_trip"], 250.0);
    assert_eq!(boot["receipts"].as_array().map(Vec::len), Some(0));
    assert_eq!(boot["first_trips"].as_array().map(Vec::len), Some(0));

    // Dispatch with a long wait: a new run from tick 0, running.
    let sent = control(port, r#"{"action":"dispatch","dwell":60}"#);
    assert_eq!(sent["ok"], true);
    let fresh = state(port);
    assert_eq!(fresh["route"]["dwell_ticks"], 60);
    assert_eq!(fresh["running"], true);
    control(port, r#"{"action":"pause"}"#);
    let slow = step_until_trips(port, 1);
    assert_eq!(slow["companies"]["player"]["trips"], 1, "a trip arrives");
    let receipt = slow["receipts"][0].clone();
    let rules = &slow["rules"];

    // The receipt names the endpoints and the wait, and its parts are the
    // fare and the two operating costs the rules declare.
    assert_eq!(receipt["trip"], 1);
    assert_eq!(receipt["from"], route["from"]);
    assert_eq!(receipt["to"], route["to"]);
    assert_eq!(receipt["dwell_ticks"], 60);
    let elapsed = receipt["elapsed_ticks"].as_u64().expect("elapsed");
    assert!(
        elapsed > 60,
        "the elapsed ticks include the wait: {elapsed}"
    );
    let cars = receipt["cars"].as_f64().expect("cars");
    let fare = receipt["fare"].as_f64().expect("fare");
    let tick_cost = receipt["tick_cost"].as_f64().expect("tick cost");
    let distance_cost = receipt["distance_cost"].as_f64().expect("distance cost");
    assert_eq!(fare, rules["fare_per_car_trip"].as_f64().unwrap() * cars);
    assert_eq!(
        tick_cost,
        rules["cost_per_tick"].as_f64().unwrap() * elapsed as f64
    );
    let net = receipt["net"].as_f64().expect("net");
    assert!((net - (fare - tick_cost - distance_cost)).abs() < 1e-9);
    // It agrees with the books the Cash panel shows.
    let player = &slow["companies"]["player"];
    assert_eq!(receipt["cash_before"], 0.0);
    assert_eq!(receipt["cash_after"], player["cash"]);
    assert!((player["cash"].as_f64().unwrap() - net).abs() < 1e-9);
    let first = slow["first_trips"].as_array().expect("first trips");
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["dwell_ticks"], 60);

    // The same dispatch twice is the same run (same seed).
    control(port, r#"{"action":"dispatch","dwell":60}"#);
    control(port, r#"{"action":"pause"}"#);
    let again = step_until_trips(port, 1);
    assert_eq!(again["receipts"][0], receipt);
    assert_eq!(again["tick"], slow["tick"]);
    assert_eq!(again["state_sha256"], slow["state_sha256"]);
    assert_eq!(again["first_trips"].as_array().map(Vec::len), Some(1));

    // A shorter wait shortens the trip by exactly the difference, and its
    // costs fall with it; the comparison keeps both runs.
    control(port, r#"{"action":"dispatch","dwell":10}"#);
    control(port, r#"{"action":"pause"}"#);
    let quick = step_until_trips(port, 1);
    let quick_receipt = &quick["receipts"][0];
    assert_eq!(quick_receipt["dwell_ticks"], 10);
    assert_eq!(
        quick_receipt["elapsed_ticks"].as_u64().unwrap() + 50,
        elapsed,
        "50 ticks less waiting"
    );
    assert!(quick_receipt["tick_cost"].as_f64().unwrap() < tick_cost);
    assert!(quick_receipt["net"].as_f64().unwrap() > net);
    let waits: Vec<u64> = quick["first_trips"]
        .as_array()
        .unwrap()
        .iter()
        .map(|run| run["dwell_ticks"].as_u64().unwrap())
        .collect();
    assert_eq!(waits, [60, 10]);

    // Reset keeps the dispatched wait; a bad dwell is refused and changes
    // nothing.
    control(port, r#"{"action":"reset"}"#);
    assert_eq!(state(port)["route"]["dwell_ticks"], 10);
    let before = state(port)["state_sha256"].clone();
    for body in [
        r#"{"action":"dispatch","dwell":601}"#,
        r#"{"action":"dispatch","dwell":-1}"#,
        r#"{"action":"dispatch"}"#,
    ] {
        let (status, response) = request(port, "POST", "/api/control", body);
        assert_eq!(
            status,
            400,
            "{body}: {}",
            String::from_utf8_lossy(&response)
        );
    }
    assert_eq!(state(port)["state_sha256"], before);

    let _ = child.kill();
    let _ = child.wait();
}

/// The observer under each profile and under none: what it says of itself, and
/// what it answers to a page of another run behind the same port.
#[test]
fn observer_says_its_profile_and_refuses_another_page() {
    let Some(track_save) = env_path("RT3_TRACK_SAVE") else {
        eprintln!("RT3_TRACK_SAVE unset; skipping the observer's profile check");
        return;
    };
    let mut said = Vec::new();
    for (profile, variable) in [
        (None, "RT3_HOME"),
        (Some("vanilla-105"), "RT3_HOME"),
        (Some("community-106"), "RT3_HOME_106"),
        (Some("community-106-full"), "RT3_HOME_106_FULL"),
    ] {
        let Some(home) = env_path(variable) else {
            eprintln!("{variable} unset; skipping the observer on it");
            continue;
        };
        let more = profile.map_or(vec![], |id| vec!["--profile", id]);
        let (mut child, port) = spawn_with(&home, &track_save, 24, &more);
        let (status, body) = request(port, "GET", "/api/state", "");
        assert_eq!(status, 200);
        let text = String::from_utf8(body).expect("text");
        assert!(!text.contains(home.to_str().expect("UTF-8")), "no path");
        let first: Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(first["profile"]["id"].as_str(), profile);
        assert_eq!(first.get("profile").is_some(), profile.is_some());
        // A refresh or a new connection gets the same.
        assert_eq!(state(port)["profile"], first["profile"]);

        let own = first["profile"].clone();
        let step = |page: &Value| {
            let body = serde_json::json!({"action": "step", "ticks": 1, "profile": page});
            request(port, "POST", "/api/control", &body.to_string())
        };
        assert_eq!(step(&own).0, 200);
        for other in said.iter().filter(|other| **other != own) {
            let (status, answer) = step(other);
            assert_eq!(status, 400);
            let answer = String::from_utf8_lossy(&answer).into_owned();
            assert!(answer.contains("another profile"), "{answer}");
        }
        assert_eq!(state(port)["tick"], 1, "a refused order did nothing");
        // A client that says nothing of a profile is served as before.
        control(port, r#"{"action":"step","ticks":1}"#);
        assert_eq!(state(port)["tick"], 2);
        said.push(own);
        let _ = child.kill();
        let _ = child.wait();
    }
}
