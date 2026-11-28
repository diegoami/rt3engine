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
use engine::session::{Session, SessionRules};
use rt3_kit::rail::{self, TrackGraph};
use rt3_kit::render;
use serde_json::{json, Value};

const CLIENT_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>RT3 Observer</title>
<style>
body { margin: 0; font: 14px/1.4 system-ui, sans-serif; background: #10151b; color: #dbe4ee; }
header { padding: 10px 16px; background: #18222c; display: flex; gap: 16px; align-items: baseline; }
header h1 { font-size: 18px; margin: 0; }
main { display: grid; grid-template-columns: minmax(320px, 2fr) 1fr; gap: 12px; padding: 12px; }
section { background: #18222c; border-radius: 6px; padding: 10px; }
h2 { font-size: 14px; margin: 0 0 8px; color: #8fb8de; text-transform: uppercase; letter-spacing: .06em; }
#map { width: 100%; image-rendering: pixelated; border-radius: 4px; }
#trains, #economy, #cash { display: grid; gap: 4px; }
.row { display: flex; justify-content: space-between; gap: 12px; }
.controls { display: flex; gap: 8px; align-items: center; padding: 0 12px 12px; flex-wrap: wrap; }
button, select, input { background: #233240; color: #dbe4ee; border: 1px solid #36506a; border-radius: 4px; padding: 5px 10px; }
button:hover { background: #2d4154; }
.muted { color: #8aa0b5; }
#log { white-space: pre-wrap; color: #9fd3a8; }
</style></head><body>
<header><h1>RT3 Observer</h1><span id="clock" class="muted"></span><span id="hash" class="muted"></span></header>
<main>
<section><h2>Map</h2><img id="map" src="/api/map.png" alt="Terrain map"></section>
<section><h2>Trains</h2><div id="trains"></div></section>
<section><h2>Economy</h2><div id="economy"></div></section>
<section><h2>Cash</h2><div id="cash"></div></section>
</main>
<div class="controls">
<button id="start">Start</button><button id="pause">Pause</button>
<button id="step">Step</button><button id="reset">Reset</button>
<label>Speed <input id="speed" type="range" min="1" max="60" value="10"></label>
<span id="speedValue" class="muted">10/s</span>
</div>
<script>
const $ = (id) => document.getElementById(id);
function fmt(value) { return Number(value).toFixed(2); }
function render(state) {
  $('clock').textContent = `tick ${state.tick} / ${state.horizon_ticks} · month ${state.month} / ${state.months}`;
  $('hash').textContent = state.state_sha256.slice(0, 16);
  $('speedValue').textContent = `${state.speed}/s`;
  $('speed').value = state.speed;
  const trains = state.trains;
  $('trains').innerHTML = ['player', 'competitor'].map((name) => {
    const train = trains[name];
    return train
      ? `<div class="row"><b>${name}</b><span>tick ${train.tick} · ${train.distance.toFixed(1)} u · ${train.speed.toFixed(1)} u/s</span></div>`
      : `<div class="row"><b>${name}</b><span class="muted">idle</span></div>`;
  }).join('');
  $('cash').innerHTML = ['player', 'competitor'].map((name) => {
    const company = state.companies[name];
    return `<div class="row"><b>${name}</b><span>${fmt(company.cash)} cash · ${company.trips} trips</span></div>`;
  }).join('');
  $('economy').innerHTML = state.cargo.slice(0, 12).map((cargo) =>
    `<div class="row"><span>${cargo.name}</span><span class="muted">${cargo.stock.toFixed(0)} · ${fmt(cargo.price)}</span></div>`
  ).join('') + `<div class="muted">${state.cargo.length} cargo types</div>`;
}
async function refresh() {
  const response = await fetch('/api/state');
  render(await response.json());
}
async function control(action, extra = {}) {
  await fetch('/api/control', {method: 'POST', headers: {'content-type': 'application/json'},
    body: JSON.stringify({action, ...extra})});
  await refresh();
}
$('start').onclick = () => control('start');
$('pause').onclick = () => control('pause');
$('step').onclick = () => control('step', {ticks: 1});
$('reset').onclick = () => control('reset');
$('speed').oninput = (event) => control('speed', {value: Number(event.target.value)});
setInterval(refresh, 500);
refresh();
</script></body></html>
"#;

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
pub fn run(observe: Observe) -> ExitCode {
    match serve(observe) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rt3ctl: {message}");
            ExitCode::from(1)
        }
    }
}

fn serve(observe: Observe) -> Result<(), String> {
    let Some(root) = crate::install_root(observe.path.clone()) else {
        return Err("no installation root: pass --path or set RT3_HOME".into());
    };
    let map_path = crate::sim_cmd::resolve_map(&root, &observe.name)?;
    let world = engine::world::load(&map_path, &root).map_err(|error| {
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
    let track = rail::track(&bytes).ok_or_else(|| "no track collection in the save".to_string())?;
    let graph = TrackGraph::from_collection(&track)
        .ok_or_else(|| "the track collection has no declared graph".to_string())?;
    let path = engine::movement::Path::from_graph(&graph)
        .ok_or_else(|| "the declared graph is not one ordered path".to_string())?;
    let stations =
        rail::stations(&bytes).ok_or_else(|| "no station collection in the save".to_string())?;
    let from = Station::from_record(&stations, 0, "Bath")
        .ok_or_else(|| "missing origin station record".to_string())?;
    let to = Station::from_record(&stations, 1, "Gloucester")
        .ok_or_else(|| "missing destination station record".to_string())?;
    let schedule = Schedule::new(
        vec![
            Stop {
                station: from,
                distance: 0.0,
                dwell_ticks: observe.dwell,
            },
            Stop {
                station: to,
                distance: path.length(),
                dwell_ticks: 0,
            },
        ],
        path.length(),
    )
    .ok_or_else(|| "the declared schedule was rejected".to_string())?;
    let consist = crate::company_cmd::catalogue_consist(&root)?;
    let rules = SessionRules {
        ticks_per_month: 30,
        months: observe.months,
        seed: observe.seed,
        company: CompanyRules::default(),
        policy: Default::default(),
    };
    let mut session = Session::new(world, path, schedule, consist, rules)
        .ok_or_else(|| "the live session was rejected".to_string())?;
    let png = render::encode_png(&session.world.terrain);

    let listener = TcpListener::bind(("127.0.0.1", observe.port))
        .map_err(|error| format!("cannot bind 127.0.0.1:{}: {error}", observe.port))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("cannot configure the listener: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("cannot read the bound address: {error}"))?
        .port();
    println!("listening on http://127.0.0.1:{port}");
    let _ = std::io::stdout().flush();

    let mut running = false;
    let mut speed = 10u32;
    let mut accumulator = 0.0f64;
    let mut last = Instant::now();
    loop {
        if running {
            let now = Instant::now();
            accumulator += now.duration_since(last).as_secs_f64() * f64::from(speed);
            last = now;
            let steps = accumulator.floor() as u64;
            accumulator -= steps as f64;
            if steps > 0 {
                session.step_ticks(steps.min(1_000));
            }
        } else {
            last = Instant::now();
            accumulator = 0.0;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                handle_connection(stream, &mut session, &mut running, &mut speed, &png);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => return Err(format!("listener stopped: {error}")),
        }
    }
}

fn handle_connection(
    mut stream: TcpStream,
    session: &mut Session,
    running: &mut bool,
    speed: &mut u32,
    png: &[u8],
) {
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
            let state = json!({
                "tick": session.tick,
                "month": session.month(),
                "months": session.rules.months,
                "horizon_ticks": session.horizon_ticks,
                "running": *running,
                "speed": *speed,
                "companies": {
                    "player": company_json(&session.player),
                    "competitor": company_json(&session.competitor),
                },
                "trains": {
                    "player": train_json(&session.player_train),
                    "competitor": train_json(&session.competitor_train),
                },
                "cargo": session.cargo().iter().map(|cargo| json!({
                    "name": cargo.name,
                    "stock": cargo.stock,
                    "price": cargo.price,
                })).collect::<Vec<_>>(),
                "state_sha256": hex(&session.state_digest()),
            });
            respond_json(&mut stream, "200 OK", &state);
        }
        ("POST", "/api/control") => match control(body, session, running, speed) {
            Ok(()) => respond_json(
                &mut stream,
                "200 OK",
                &json!({"ok": true, "tick": session.tick, "state_sha256": hex(&session.state_digest())}),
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

fn control(
    body: &[u8],
    session: &mut Session,
    running: &mut bool,
    speed: &mut u32,
) -> Result<(), String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("bad JSON: {error}"))?;
    let action = value
        .get("action")
        .and_then(Value::as_str)
        .ok_or_else(|| "control has no action".to_string())?;
    match action {
        "step" => {
            let ticks = value
                .get("ticks")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .clamp(1, 1_000);
            session.step_ticks(ticks);
        }
        "reset" => session.reset(),
        "start" => *running = true,
        "pause" => *running = false,
        "speed" => {
            let value = value
                .get("value")
                .and_then(Value::as_u64)
                .ok_or_else(|| "speed has no value".to_string())?;
            *speed = u32::try_from(value.clamp(1, 120)).unwrap_or(10);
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
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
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
