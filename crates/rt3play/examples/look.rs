//! Draws one map of the installation, or a saved game of the original, from several places without a window, to
//! be held beside pictures of the original
//! (`docs/evidence/picture-differences-v1.md`).
//!
//! ```sh
//! cargo run --release -p rt3play --example look -- [--card] <map | save.gms | recorded> <width>x<height> <folder> <view>...
//! ```
//!
//! With `--card` the graphics card draws, or a program that acts as one.
//!
//! With `--card` the zoom may be followed by `*<n>`, for so many steps of the
//! wheel nearer from there, or farther.
//!
//! What is recorded is a folder with `session.json` and `orders.jsonl`; it is only read.
//!
//! A view is `<name>=<town>[+<x>:<z>],<pixels a cell>,<yaw step>,<pitch
//! step>`, the offset in world units. For a town may stand `@<industry>`, for the first of
//! its kind, or `@<industry>!` for the first that is upgraded, or `#<number>` for a train. Each is
//! written to `<folder>/<name>.png` and its time is printed. For a name that
//! begins with `fly` the view moves on for forty pictures, of which the times and
//! a digest are printed and none is written; for one that begins with `lay` a line is
//! being drawn over ground that stands still. For one that begins with `drag` a line is laid
//! from the lower middle up to the left, electric with an `e` after that and double with a
//! `d`: `<name>.png` has it drawn, and `<name>-laid.png` laid. One that begins with `run` is written
//! after the game has gone on for twelve ticks, or `run<n>` for so many, a tenth of a second each, and `m<two digits>` after so many
//! months, for their light. One that begins with `grade`, `traffic`, `holdings` or `profit` has
//! that overview open. The pictures show
//! the original's art: they are private and are never committed.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use client_core::view::ViewState;
use engine::session::Overlook;
use rt3ctl::boot_cmd::BootInputs;
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::skin::Skin;
use rt3play::{store, PointerState, Poll, Projection, SessionHost};

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let on_card = args.first().is_some_and(|arg| arg == "--card");
    args.drain(..usize::from(on_card));
    let [map, size, folder, views @ ..] = args.as_slice() else {
        return Err("look <map | save.gms> <width>x<height> <folder> <view>...".into());
    };
    let home = PathBuf::from(std::env::var_os("RT3_HOME").ok_or("RT3_HOME is not set")?);
    let (width, height) = size.split_once('x').ok_or("a size is <width>x<height>")?;
    let number = |text: &str| text.parse::<u32>().map_err(|e| format!("{text}: {e}"));
    let (width, height) = (number(width)?, number(height)?);
    let folder = PathBuf::from(folder);
    let kept = folder.join("session");
    let _ = std::fs::remove_dir_all(&kept);
    std::fs::create_dir_all(&kept).map_err(|e| e.to_string())?;
    let (checkpoint, log) = (kept.join("session.json"), kept.join("orders.jsonl"));
    let recorded = PathBuf::from(map);
    let is_recorded = recorded.join("session.json").exists();
    if is_recorded {
        for name in ["session.json", "orders.jsonl"] {
            std::fs::copy(recorded.join(name), kept.join(name)).map_err(|e| e.to_string())?;
        }
    }
    let made = (!is_recorded).then(|| {
        run(SessionCommand {
            checkpoint: checkpoint.clone(),
            log: log.clone(),
            path: Some(home.clone()),
            json: false,
            action: if map.ends_with(".gms") {
                Action::ImportSave {
                    save: PathBuf::from(map),
                    inputs: BootInputs {
                        months: 30,
                        seed: 7,
                        stations: Vec::new(),
                        saved_consist: false,
                        saved_route: false,
                        saved_position: false,
                        angles: Default::default(),
                    },
                }
            } else {
                Action::InitMap {
                    map: map.clone(),
                    months: 30,
                    seed: 7,
                    costs: true,
                    computer_players: 0,
                }
            },
        })
    });
    if made.is_some_and(|made| made != std::process::ExitCode::SUCCESS) {
        return Err(format!("no session of {map}"));
    }
    for view in views {
        let (name, rest) = view.split_once('=').ok_or("a view is <name>=...")?;
        let parts: Vec<&str> = rest.split(',').collect();
        let [town, zoom, yaw, pitch] = parts[..] else {
            return Err(format!("{view}: town, pixels a cell, yaw step, pitch step"));
        };
        let host = store::open(
            checkpoint.clone(),
            log.clone(),
            Some(home.clone()),
            |_| ViewState::new([0.0, 0.0], 1),
            width,
            height,
        )
        .map_err(|e| format!("{e:?}"))?;
        let (town, off) = town.split_once('+').unwrap_or((town, "0:0"));
        let (east, north) = off.split_once(':').ok_or("an offset is <x>:<z>")?;
        let units = |text: &str| text.parse::<f64>().map_err(|e| format!("{text}: {e}"));
        let train = town.strip_prefix('#').and_then(|id| id.parse().ok());
        let near = match town.strip_prefix('@') {
            None if train.is_some() => {
                let trains = host.running();
                let found = trains.iter().find(|one| Some(one.id) == train);
                found.map(|one| [one.at[0], one.at[2]])
            }
            Some(kind) => {
                let upgraded = kind.ends_with('!');
                let kind = kind.trim_end_matches('!');
                let all = host.session().industries();
                let mut all = all.iter().filter(|one| one.upgraded == upgraded);
                let found = all.find(|one| one.kind.eq_ignore_ascii_case(kind));
                found.map(|one| one.at)
            }
            None => {
                let mut all = host.session().places().iter();
                let found = all.find(|place| place.name.eq_ignore_ascii_case(town));
                found.map(|place| place.at)
            }
        };
        let near = near.ok_or_else(|| format!("no {town}"))?;
        let centre = [near[0] + units(east)?, near[1] + units(north)?];
        let (zoom, wheel) = zoom.split_once('*').unwrap_or((zoom, "0"));
        let mut at = ViewState::at(centre, number(zoom)?).ok_or("no such zoom")?;
        at.turn(
            number(yaw)? as i32 - i32::from(at.yaw()),
            number(pitch)? as i32 - i32::from(at.pitch()),
        );
        drop(host);
        let mut host = store::open(
            checkpoint.clone(),
            log.clone(),
            Some(home.clone()),
            move |_| at,
            width,
            height,
        )
        .map_err(|e| format!("{e:?}"))?
        .with_projection(Projection::ThreeD)
        .with_skin(Rc::new(Skin::of(Some(&home), false)));
        if on_card {
            host.draw_on(gpu3d::Card::find(gpu3d::Which::Any)?);
        }
        let steps = wheel.parse().map_err(|e| format!("{wheel}: {e}"))?;
        if steps != 0 {
            host.input(client_core::input::InputEvent::Zoom {
                steps,
                anchor_world: centre,
            });
        }
        if let Some(how) = name.strip_prefix("drag") {
            for (part, frame) in ["", "-laid"].iter().zip(drag(host, how)?) {
                let file = folder.join(format!("{name}{part}.png"));
                std::fs::write(&file, raster2d::png(&frame)).map_err(|e| e.to_string())?;
            }
            continue;
        }
        if name.starts_with("fly") || name.starts_with("lay") {
            fly(host, name, centre, number(zoom)?)?;
            continue;
        }
        let overviews = [
            ("grade", Overlook::Grade),
            ("traffic", Overlook::Traffic),
            ("holdings", Overlook::Holdings(None)),
            ("profit", Overlook::Profit),
        ];
        let open = overviews.iter().find(|(kind, _)| name.starts_with(kind));
        host.read_overlook(open.map(|(_, what)| *what));
        // For the light of a month: `m14...` is after fourteen of them.
        // `…w8` has storms, and so on down to `…w0`.
        let weather = name
            .split_once('w')
            .and_then(|(_, grade)| grade.parse().ok());
        host.set_light(None, 0, weather);
        let months = name
            .strip_prefix('m')
            .and_then(|rest| rest.get(..2)?.parse::<u64>().ok());
        if let Some(months) = months {
            host.advance(months * u64::from(host.session().rules().ticks_per_month));
        }
        // For a train under way the game goes on for a little.
        let ran = name.strip_prefix("run").map_or(0, |ticks| {
            let ticks = ticks.trim_end_matches(|one: char| !one.is_ascii_digit());
            ticks.parse().unwrap_or(12)
        });
        for nth in 1..=ran {
            host.advance(1);
            host.poll(&Poll {
                t_ms: 2_600 + nth * 100,
                ..Poll::default()
            });
            host.frame().map_err(|e| format!("{e:?}"))?;
        }
        // Some way on in the sea's clock, when a wave stands.
        host.poll(&Poll {
            t_ms: 2_600 + ran * 100,
            ..Poll::default()
        });
        let start = Instant::now();
        let frame = host.frame().map_err(|e| format!("{e:?}"))?;
        let took = start.elapsed().as_secs_f64() * 1000.0;
        let file = folder.join(format!("{name}.png"));
        std::fs::write(&file, raster2d::png(&frame)).map_err(|e| e.to_string())?;
        if let Some(why) = host.card_failure() {
            return Err(why);
        }
        println!("{name}: {took:.1} ms, at {:.0}:{:.0}", centre[0], centre[1]);
    }
    Ok(())
}

/// Moves the view on by a tenth of a second's flight, forty times, and prints
/// how long the pictures took and one digest of them all.
fn fly(mut host: SessionHost, name: &str, from: [f64; 2], zoom: u32) -> Result<(), String> {
    let step = 60.0 * 92.0 / f64::from(zoom);
    let lay = name.starts_with("lay");
    // The first picture has everything to lay out.
    host.frame().map_err(|e| format!("{e:?}"))?;
    if lay {
        host.look_at(from);
        host.select_tool(client_core::Tool::Track);
        click(&mut host, [0.4, 0.5]);
    }
    let (mut times, mut pictures) = (Vec::new(), Vec::new());
    let mut parts = [const { Vec::new() }; 7];
    for nth in 1..=40 {
        if name.ends_with("run") {
            host.advance(1);
        }
        if name.ends_with("still") || name.ends_with("run") {
            // A game that stands, and the sea moves.
            point(&mut host, [0.5, 0.5], false, 1000 + 100 * nth);
        } else if lay {
            point(
                &mut host,
                [0.42 + 0.003 * f64::from(nth), 0.5],
                false,
                1000 + nth,
            );
        } else {
            host.look_at([from[0] - step * f64::from(nth), from[1] + step / 2.0]);
        }
        let start = Instant::now();
        let frame = host.frame().map_err(|e| format!("{e:?}"))?;
        let took = start.elapsed();
        times.push(took.as_secs_f64() * 1000.0);
        let (laid, card) = host.card_parts();
        let known = laid + card.told + card.waited + card.copied;
        let of_card = [card.shadows, card.trees].map(Option::unwrap_or_default);
        let each = [
            laid,
            card.told,
            card.waited,
            card.copied,
            took - known,
            of_card[0],
            of_card[1],
        ];
        for (all, one) in parts.iter_mut().zip(each) {
            all.push(one.as_secs_f64() * 1000.0);
        }
        pictures.extend(rt3_kit::save::sha256(&frame.rgba));
    }
    times.sort_by(f64::total_cmp);
    let slowest = parts[0].iter().copied().fold(0.0, f64::max);
    let [laid, told, waited, copied, names, shadows, trees] = parts.map(|mut all| {
        all.sort_by(f64::total_cmp);
        all[20]
    });
    println!(
        "{name}: lay out {laid:.1} (once {slowest:.1}), tell {told:.1}, \
         wait {waited:.1} (shadows {shadows:.1}, trees {trees:.1}), copy {copied:.1}, names {names:.1}"
    );
    let digest = rt3_kit::save::sha256(&pictures);
    println!(
        "{name}: middle {:.1} ms, slowest tenth {:.1} ms, pictures {:02x}{:02x}{:02x}{:02x}",
        times[20], times[36], digest[0], digest[1], digest[2], digest[3]
    );
    Ok(())
}

/// A line of track while it is drawn, and when it is laid.
fn drag(mut host: SessionHost, how: &str) -> Result<[raster2d::Frame; 2], String> {
    let begin = [0.43, 0.62];
    host.set_light(Some(12), 0, None);
    host.frame().map_err(|e| format!("{e:?}"))?;
    host.select_tool(client_core::Tool::Track);
    if how.contains('e') {
        host.turn_electric();
    }
    host.lay_double(how.contains('d'));
    point(&mut host, begin, false, 1000);
    for nth in 0..=10 {
        let share = f64::from(nth) / 10.0;
        let at = [begin[0] - 0.17 * share, begin[1] - 0.38 * share];
        point(&mut host, at, true, 1100 + 50 * nth);
    }
    let drawn = host.frame().map_err(|e| format!("{e:?}"))?;
    point(&mut host, [0.26, 0.24], false, 9000);
    let laid = host.frame().map_err(|e| format!("{e:?}"))?;
    Ok([drawn, laid])
}

/// The pointer at a share of the picture's width and height.
fn point(host: &mut SessionHost, share: [f64; 2], primary: bool, t_ms: u32) {
    let camera = host.camera().expect("a camera");
    let sides = [camera.width(), camera.height()].map(f64::from);
    host.poll(&Poll {
        pointer: PointerState {
            position: Some(((share[0] * sides[0]) as f32, (share[1] * sides[1]) as f32)),
            primary,
            ..PointerState::default()
        },
        keys: Vec::new(),
        t_ms: u64::from(t_ms),
    });
}

fn click(host: &mut SessionHost, share: [f64; 2]) {
    point(host, share, true, 100);
    point(host, share, false, 140);
}
