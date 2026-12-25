//! `rt3ctl observe` — the local browser observer over a live headless session
//! (milestone 7, claims C1–C4).
//!
//! The server binds loopback only and serves a static client, the terrain PNG
//! and a JSON snapshot of `engine::session`. Run controls advance or reset the
//! session; state reads never mutate it. The rules, endpoints and acceptance
//! run are recorded in `docs/evidence/observer-v1.md`.

use std::fs;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use engine::company::CompanyRules;
use engine::schedule::{Schedule, Station, Stop};
use engine::session::{Session, SessionRules, TripReceipt};
use rt3_kit::rail::{self, TrackGraph};
use rt3_kit::render;
use serde_json::{json, Value};

use crate::profile::Choice;

/// The static client, served at `/`.
const CLIENT_HTML: &str = include_str!("observer.html");

/// The longest dwell the page may dispatch, in ticks (a month is 30).
const MAX_DWELL_TICKS: u64 = 600;

/// How many earlier runs' first trips the page keeps for comparison.
const HISTORY_LIMIT: usize = 8;

/// What a session is built from: kept so a dispatch can start a fresh run
/// with another dwell, on the same world, route, train and seed (#111).
struct Boot {
    world: engine::world::World,
    path: engine::movement::Path,
    from: Station,
    to: Station,
    consist: engine::schedule::Consist,
    rules: SessionRules,
}

impl Boot {
    /// A session at tick 0 whose train dwells `dwell` ticks at the first stop.
    fn session(&self, dwell: u64) -> Result<Session, String> {
        let length = self.path.length();
        let schedule = Schedule::new(
            vec![
                Stop {
                    station: self.from.clone(),
                    distance: 0.0,
                    dwell_ticks: dwell,
                },
                Stop {
                    station: self.to.clone(),
                    distance: length,
                    dwell_ticks: 0,
                },
            ],
            length,
        )
        .ok_or_else(|| "the declared schedule was rejected".to_string())?;
        Session::new(
            self.world.clone(),
            self.path.clone(),
            schedule,
            self.consist.clone(),
            self.rules,
        )
        .ok_or_else(|| "the live session was rejected".to_string())
    }
}

/// The first trip of one run, kept to compare dwell choices on one seed.
struct RunLine {
    dwell: u64,
    receipt: TripReceipt,
}

/// Everything the server changes: the session and how it is driven.
struct Live {
    session: Session,
    running: bool,
    speed: u32,
    boot: Boot,
    /// The first trip of each earlier run, one per dwell, oldest first.
    history: Vec<RunLine>,
    /// True once this run's first trip is in `history`.
    noted: bool,
    /// The profile the run names and the content it plays, for the page; none
    /// where it names none. No path is in it.
    profile: Option<Value>,
}

impl Live {
    /// Called after the session advanced: a run at its horizon is not
    /// running, however it got there (#108), and its first trip is kept.
    fn settle(&mut self) {
        if self.session.finished() {
            self.running = false;
        }
        if !self.noted {
            if let Some(first) = self.session.trip_receipts().first().filter(|r| r.trip == 1) {
                let line = RunLine {
                    dwell: first.dwell_ticks,
                    receipt: first.clone(),
                };
                self.history.retain(|old| old.dwell != line.dwell);
                self.history.push(line);
                if self.history.len() > HISTORY_LIMIT {
                    self.history.remove(0);
                }
                self.noted = true;
            }
        }
    }
}

/// Arguments of `rt3ctl observe`.
pub struct Observe {
    pub name: String,
    pub track_save: PathBuf,
    pub path: Option<PathBuf>,
    pub port: u16,
    pub months: u32,
    pub seed: u64,
    pub dwell: u64,
}

/// Parses the arguments after `observe`.
pub fn parse<'a, I>(args: I) -> Result<Observe, String>
where
    I: Iterator<Item = &'a String>,
{
    let command = "observe";
    let mut name = None;
    let mut track_save = None;
    let mut path = None;
    let mut port = 7777u16;
    let mut months = 24u32;
    let mut seed = 0u64;
    let mut dwell = engine::schedule::DEFAULT_DWELL_TICKS;
    let mut rest = args;
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--track-save" => {
                track_save = Some(PathBuf::from(take(&mut rest, command, "--track-save")?))
            }
            "--path" => path = Some(PathBuf::from(take(&mut rest, command, "--path")?)),
            "--port" => {
                port = take(&mut rest, command, "--port")?
                    .parse()
                    .map_err(|_| format!("{command}: bad --port"))?
            }
            "--months" => {
                months = take(&mut rest, command, "--months")?
                    .parse()
                    .map_err(|_| format!("{command}: bad --months"))?
            }
            "--seed" => {
                seed = take(&mut rest, command, "--seed")?
                    .parse()
                    .map_err(|_| format!("{command}: bad --seed"))?
            }
            "--dwell" => {
                dwell = take(&mut rest, command, "--dwell")?
                    .parse()
                    .map_err(|_| format!("{command}: bad --dwell"))?
            }
            other if other.starts_with("--") => {
                return Err(format!("{command}: unknown option {other}"));
            }
            other => {
                if name.is_some() {
                    return Err(format!("{command}: unexpected extra argument {other}"));
                }
                name = Some(other.to_string());
            }
        }
    }
    Ok(Observe {
        name: name.ok_or_else(|| format!("{command} needs a map name"))?,
        track_save: track_save.ok_or_else(|| format!("{command}: --track-save is required"))?,
        path,
        port,
        months,
        seed,
        dwell,
    })
}

fn take<'a, I>(rest: &mut I, command: &str, option: &str) -> Result<&'a str, String>
where
    I: Iterator<Item = &'a String>,
{
    rest.next()
        .map(String::as_str)
        .filter(|value| !value.starts_with("--"))
        .ok_or_else(|| format!("{command}: {option} needs a value"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Runs `rt3ctl observe`.
pub fn run(observe: Observe, choice: &Choice) -> ExitCode {
    match serve(observe, choice) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rt3ctl: {message}");
            ExitCode::from(1)
        }
    }
}

fn serve(observe: Observe, choice: &Choice) -> Result<(), String> {
    let source = choice
        .open(observe.path.clone())
        .map_err(|none| none.message)?;
    let map_path = crate::sim_cmd::resolve_map(source.root(), &observe.name)?;
    let world = source.world(&map_path).map_err(|error| {
        format!(
            "{}: {}",
            crate::sim_cmd::file_label(&map_path),
            error.detail()
        )
    })?;
    let bytes = fs::read(&observe.track_save)
        .map_err(|error| format!("{}: {error}", observe.track_save.display()))?;
    let saved = rt3_kit::save::from_bytes(&bytes)
        .ok_or_else(|| "the track save is not a supported version-9701 save".to_string())?;
    let expected = format!("{}.gmp", world.map_name);
    if !saved.source_map.eq_ignore_ascii_case(&expected) {
        return Err(format!(
            "the track save is for {}, not {}",
            saved.source_map, expected
        ));
    }
    source.refuse_strange(&saved, &bytes, "the track save")?;
    let track = rail::track(&bytes).ok_or_else(|| "no track collection in the save".to_string())?;
    let graph = TrackGraph::from_collection(&track)
        .ok_or_else(|| "the track collection has no declared graph".to_string())?;
    let path = engine::movement::Path::from_graph(&graph)
        .ok_or_else(|| engine::movement::Path::refusal(&graph))?;
    let stations =
        rail::stations(&bytes).ok_or_else(|| "no station collection in the save".to_string())?;
    let from = Station::from_record(&stations, 0, "Bath")
        .ok_or_else(|| "missing origin station record".to_string())?;
    let to = Station::from_record(&stations, 1, "Gloucester")
        .ok_or_else(|| "missing destination station record".to_string())?;
    let consist = crate::company_cmd::catalogue_consist(&source)?;
    let rules = SessionRules {
        ticks_per_month: 30,
        months: observe.months,
        seed: observe.seed,
        company: CompanyRules::default(),
        policy: Default::default(),
    };
    let boot = Boot {
        world,
        path,
        from,
        to,
        consist,
        rules,
    };
    let session = boot.session(observe.dwell)?;
    let png = render::encode_png(&session.world().terrain);

    let listener = TcpListener::bind(("127.0.0.1", observe.port))
        .map_err(|error| format!("cannot bind 127.0.0.1:{}: {error}", observe.port))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("cannot configure the listener: {error}"))?;
    let address = listener
        .local_addr()
        .map_err(|error| format!("cannot read the bound address: {error}"))?;
    println!("listening on http://{address}");
    let _ = std::io::stdout().flush();

    let mut live = Live {
        session,
        running: false,
        speed: 10,
        boot,
        history: Vec::new(),
        noted: false,
        profile: source.report(),
    };
    let mut accumulator = 0.0f64;
    let mut last = Instant::now();
    loop {
        if live.running {
            let now = Instant::now();
            accumulator += now.duration_since(last).as_secs_f64() * f64::from(live.speed);
            last = now;
            let steps = accumulator.floor() as u64;
            accumulator -= steps as f64;
            if steps > 0 {
                live.session.step_ticks(steps.min(1_000));
            }
            live.settle();
        } else {
            last = Instant::now();
            accumulator = 0.0;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                handle_connection(stream, &mut live, &png);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => return Err(format!("listener stopped: {error}")),
        }
    }
}

fn handle_connection(mut stream: TcpStream, live: &mut Live, png: &[u8]) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(count) => {
                buffer.extend_from_slice(&chunk[..count]);
                if buffer.len() > 64 * 1024 {
                    respond(
                        &mut stream,
                        "413 Payload Too Large",
                        "text/plain",
                        b"too large",
                    );
                    drain(&mut stream);
                    return;
                }
                if let Some(index) = find(&buffer, b"\r\n\r\n") {
                    break index;
                }
            }
            Err(_) => return,
        }
    };

    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let mut lines = head.split("\r\n");
    let Some(request_line) = lines.next() else {
        return;
    };
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    let content_length = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if content_length > 64 * 1024 {
        respond(
            &mut stream,
            "413 Payload Too Large",
            "text/plain",
            b"too large",
        );
        drain(&mut stream);
        return;
    }
    let body_start = header_end + 4;
    while buffer.len() < body_start + content_length {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => buffer.extend_from_slice(&chunk[..count]),
            Err(_) => break,
        }
    }
    let body = buffer
        .get(body_start..body_start + content_length)
        .unwrap_or(&[]);

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            respond(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                CLIENT_HTML.as_bytes(),
            );
        }
        ("GET", "/api/map.png") => {
            respond(&mut stream, "200 OK", "image/png", png);
        }
        ("GET", "/api/state") => {
            respond_json(&mut stream, "200 OK", &state_json(live));
        }
        ("POST", "/api/control") => match control(body, live) {
            Ok(()) => respond_json(
                &mut stream,
                "200 OK",
                &json!({"ok": true, "tick": live.session.tick(), "state_sha256": hex(&live.session.state_digest())}),
            ),
            Err(message) => respond_json(
                &mut stream,
                "400 Bad Request",
                &json!({"ok": false, "error": message}),
            ),
        },
        ("GET", _) | ("POST", _) => {
            respond(&mut stream, "404 Not Found", "text/plain", b"not found");
        }
        _ => {
            respond(
                &mut stream,
                "405 Method Not Allowed",
                "text/plain",
                b"method not allowed",
            );
        }
    }
}

/// The JSON snapshot `GET /api/state` serves.
fn state_json(live: &Live) -> Value {
    let session = &live.session;
    let stops = session
        .schedule()
        .map_or(&[][..], |schedule| &schedule.stops);
    let rules = session.rules().company;
    let label = |stop: Option<&Stop>| stop.map(|stop| stop.station.label.clone());
    let mut state = json!({
        "tick": session.tick(),
        "month": session.month(),
        "months": session.horizon_months(),
        "horizon_ticks": session.horizon_ticks(),
        "running": live.running && !session.finished(),
        "finished": session.finished(),
        "speed": live.speed,
        "companies": {
            "player": company_json(session.player()),
            "competitor": company_json(session.competitor()),
        },
        "trains": {
            "player": train_json(session.player_train()),
            "competitor": train_json(session.competitor_train()),
        },
        // The player's route and what a trip is paid and charged (#111).
        // The labels are declared, not read from the save's station records.
        "route": {
            "from": label(stops.first()),
            "to": label(stops.last()),
            "length": session.path().map(|path| path.length()),
            "dwell_ticks": stops.first().map_or(0, |stop| stop.dwell_ticks),
            "max_dwell_ticks": MAX_DWELL_TICKS,
            "cars": session.player_consist().map(|consist| consist.car_count()),
            "locomotive": session.player_consist().map(|consist| consist.locomotive.clone()),
        },
        "rules": {
            "fare_per_car_trip": rules.fare_per_car_trip,
            "cost_per_tick": rules.cost_per_tick,
            "cost_per_unit": rules.cost_per_unit,
        },
        "receipts": session.trip_receipts().iter().rev().take(8).rev().map(receipt_json).collect::<Vec<_>>(),
        "first_trips": live.history.iter().map(|line| receipt_json(&line.receipt)).collect::<Vec<_>>(),
        "cargo": session.cargo().iter().map(|cargo| json!({
            "name": cargo.name,
            "stock": cargo.stock,
            "price": cargo.price,
        })).collect::<Vec<_>>(),
        "state_sha256": hex(&session.state_digest()),
    });
    if let Some(profile) = &live.profile {
        state["profile"] = profile.clone();
    }
    state
}

fn receipt_json(receipt: &TripReceipt) -> Value {
    json!({
        "trip": receipt.trip,
        "arrived_tick": receipt.arrived_tick,
        "elapsed_ticks": receipt.elapsed_ticks,
        "from": receipt.from,
        "to": receipt.to,
        "dwell_ticks": receipt.dwell_ticks,
        "cars": receipt.cars,
        "distance": receipt.distance,
        "fare": receipt.fare,
        "tick_cost": receipt.tick_cost,
        "distance_cost": receipt.distance_cost,
        "net": receipt.net(),
        "cash_before": receipt.cash_before,
        "cash_after": receipt.cash_after,
    })
}

fn control(body: &[u8], live: &mut Live) -> Result<(), String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("bad JSON: {error}"))?;
    let action = value
        .get("action")
        .and_then(Value::as_str)
        .ok_or_else(|| "control has no action".to_string())?;
    // A page of an earlier run behind the same port says whose it is. A client
    // that says nothing is served.
    if let Some(page) = value.get("profile") {
        if *page != live.profile.clone().unwrap_or(Value::Null) {
            return Err("the observer now plays another profile; load the page again".to_string());
        }
    }
    match action {
        "step" => {
            let ticks = value
                .get("ticks")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .clamp(1, 1_000);
            live.session.step_ticks(ticks);
            live.settle();
        }
        "reset" => {
            live.session.reset();
            live.noted = false;
        }
        "dispatch" => {
            // A new run from tick 0, same world, route, train and seed, with
            // the chosen dwell at the first stop; it starts running.
            let dwell = value
                .get("dwell")
                .and_then(Value::as_u64)
                .ok_or_else(|| "dispatch needs a dwell in ticks".to_string())?;
            if dwell > MAX_DWELL_TICKS {
                return Err(format!("dwell is at most {MAX_DWELL_TICKS} ticks"));
            }
            live.session = live.boot.session(dwell)?;
            live.noted = false;
            live.running = true;
            live.settle();
        }
        "start" => {
            live.running = true;
            live.settle();
        }
        "pause" => live.running = false,
        "speed" => {
            let value = value
                .get("value")
                .and_then(Value::as_u64)
                .ok_or_else(|| "speed has no value".to_string())?;
            live.speed = u32::try_from(value.clamp(1, 120)).unwrap_or(10);
        }
        other => return Err(format!("unknown control {other}")),
    }
    Ok(())
}

fn company_json(company: &engine::company::Company) -> Value {
    json!({
        "cash": company.cash,
        "revenue": company.revenue,
        "costs": company.costs,
        "trips": company.trips,
        "first_profitable_trip": company.first_profitable_trip,
        "positive": company.cash > 0.0,
    })
}

fn train_json(train: &Option<engine::schedule::Train>) -> Value {
    match train {
        Some(train) => {
            let (piece, position) = train.movement.position();
            json!({
                "active": true,
                "tick": train.movement.tick,
                "distance": train.movement.distance,
                "speed": train.movement.speed,
                "piece": piece,
                "x": position[0],
                "y": position[1],
                "z": position[2],
                "stopped": train.movement.stopped,
            })
        }
        None => Value::Null,
    }
}

fn respond_json(stream: &mut TcpStream, status: &str, value: &Value) {
    let body = serde_json::to_vec(value).unwrap_or_default();
    respond(stream, status, "application/json", &body);
}

fn drain(stream: &mut TcpStream) {
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut sink = [0u8; 4096];
    loop {
        match stream.read(&mut sink) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
    }
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
