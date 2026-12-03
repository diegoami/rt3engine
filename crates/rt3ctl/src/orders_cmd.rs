//! `rt3ctl sim` order commands and replay (milestone 6, claim C4).
//!
//! - `sim init` creates a checkpoint over declared station references, either
//!   from `--station <slot>:<label>` arguments or from a save's station-DB
//!   records (`--stations-from`).
//! - `sim build-track`, `sim buy-train` and `sim assign-schedule` apply one
//!   declared order each, append it to the order log and advance the
//!   checkpoint.
//! - `sim replay` re-applies the log from a checkpoint and checks every
//!   recorded state hash, so a resumed run and a full run end byte-identically.
//!
//! The checkpoint and log are JSON; the hashed state text is produced by
//! `engine::orders`. The declared rules and divergences are in
//! `docs/evidence/orders-v1.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use engine::orders::{DeclaredTrack, Order, OrderState, ORDER_STATE_VERSION};
use engine::schedule::{Consist, Schedule, Station, Stop};
use rt3_kit::save::sha256;
use serde_json::{json, Map, Value};

/// Arguments of `rt3ctl sim init`.
pub struct Init {
    pub checkpoint: PathBuf,
    pub log: PathBuf,
    pub stations: Vec<(usize, String)>,
    pub stations_from: Option<PathBuf>,
}

/// Arguments of the three order commands.
pub struct OrderCommand {
    pub checkpoint: PathBuf,
    pub log: PathBuf,
    pub order: Order,
}

/// Arguments of `rt3ctl sim replay`.
pub struct Replay {
    pub checkpoint: PathBuf,
    pub log: PathBuf,
    pub json: bool,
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

fn path_value<'a, I>(rest: &mut I, command: &str, option: &str) -> Result<PathBuf, String>
where
    I: Iterator<Item = &'a String>,
{
    Ok(PathBuf::from(take(rest, command, option)?))
}

fn number<'a, T: std::str::FromStr, I>(
    rest: &mut I,
    command: &str,
    option: &str,
) -> Result<T, String>
where
    I: Iterator<Item = &'a String>,
{
    let value = take(rest, command, option)?;
    value
        .parse()
        .map_err(|_| format!("{command}: bad {option} {value:?}"))
}

/// Parses the arguments after `sim init`.
pub fn parse_init<'a, I>(args: I) -> Result<Init, String>
where
    I: Iterator<Item = &'a String>,
{
    let command = "sim init";
    let mut checkpoint = None;
    let mut log = None;
    let mut stations = Vec::new();
    let mut stations_from = None;
    let mut rest = args;
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--checkpoint" => checkpoint = Some(path_value(&mut rest, command, "--checkpoint")?),
            "--log" => log = Some(path_value(&mut rest, command, "--log")?),
            "--station" => {
                let value = take(&mut rest, command, "--station")?;
                let (slot, label) = value
                    .split_once(':')
                    .ok_or_else(|| format!("{command}: --station wants <slot>:<label>"))?;
                let slot = slot
                    .parse()
                    .map_err(|_| format!("{command}: bad station slot {slot:?}"))?;
                if label.is_empty() {
                    return Err(format!("{command}: station label is empty"));
                }
                stations.push((slot, label.to_string()));
            }
            "--stations-from" => {
                stations_from = Some(path_value(&mut rest, command, "--stations-from")?)
            }
            other if other.starts_with("--") => {
                return Err(format!("{command}: unknown option {other}"));
            }
            other => return Err(format!("{command}: unexpected argument {other}")),
        }
    }
    Ok(Init {
        checkpoint: checkpoint.ok_or_else(|| format!("{command}: --checkpoint is required"))?,
        log: log.ok_or_else(|| format!("{command}: --log is required"))?,
        stations,
        stations_from,
    })
}

/// Parses the arguments after `sim build-track`.
pub fn parse_build_track<'a, I>(args: I) -> Result<OrderCommand, String>
where
    I: Iterator<Item = &'a String>,
{
    let command = "sim build-track";
    let mut checkpoint = None;
    let mut log = None;
    let mut from_slot = None;
    let mut to_slot = None;
    let mut length = None;
    let mut rest = args;
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--checkpoint" => checkpoint = Some(path_value(&mut rest, command, "--checkpoint")?),
            "--log" => log = Some(path_value(&mut rest, command, "--log")?),
            "--from" => from_slot = Some(number(&mut rest, command, "--from")?),
            "--to" => to_slot = Some(number(&mut rest, command, "--to")?),
            "--length" => length = Some(number(&mut rest, command, "--length")?),
            other if other.starts_with("--") => {
                return Err(format!("{command}: unknown option {other}"));
            }
            other => return Err(format!("{command}: unexpected argument {other}")),
        }
    }
    Ok(OrderCommand {
        checkpoint: checkpoint.ok_or_else(|| format!("{command}: --checkpoint is required"))?,
        log: log.ok_or_else(|| format!("{command}: --log is required"))?,
        order: Order::BuildTrack {
            from_slot: from_slot.ok_or_else(|| format!("{command}: --from is required"))?,
            to_slot: to_slot.ok_or_else(|| format!("{command}: --to is required"))?,
            length: length.ok_or_else(|| format!("{command}: --length is required"))?,
        },
    })
}

/// Parses the arguments after `sim buy-train`.
pub fn parse_buy_train<'a, I>(args: I) -> Result<OrderCommand, String>
where
    I: Iterator<Item = &'a String>,
{
    let command = "sim buy-train";
    let mut checkpoint = None;
    let mut log = None;
    let mut locomotive = None;
    let mut cars = Vec::new();
    let mut rest = args;
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--checkpoint" => checkpoint = Some(path_value(&mut rest, command, "--checkpoint")?),
            "--log" => log = Some(path_value(&mut rest, command, "--log")?),
            "--locomotive" => {
                locomotive = Some(take(&mut rest, command, "--locomotive")?.to_string())
            }
            "--car" => cars.push(take(&mut rest, command, "--car")?.to_string()),
            other if other.starts_with("--") => {
                return Err(format!("{command}: unknown option {other}"));
            }
            other => return Err(format!("{command}: unexpected argument {other}")),
        }
    }
    Ok(OrderCommand {
        checkpoint: checkpoint.ok_or_else(|| format!("{command}: --checkpoint is required"))?,
        log: log.ok_or_else(|| format!("{command}: --log is required"))?,
        order: Order::BuyTrain {
            locomotive: locomotive.ok_or_else(|| format!("{command}: --locomotive is required"))?,
            cars,
        },
    })
}

/// Parses the arguments after `sim assign-schedule`.
pub fn parse_assign_schedule<'a, I>(args: I) -> Result<OrderCommand, String>
where
    I: Iterator<Item = &'a String>,
{
    let command = "sim assign-schedule";
    let mut checkpoint = None;
    let mut log = None;
    let mut dwell_ticks = engine::schedule::DEFAULT_DWELL_TICKS;
    let mut rest = args;
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--checkpoint" => checkpoint = Some(path_value(&mut rest, command, "--checkpoint")?),
            "--log" => log = Some(path_value(&mut rest, command, "--log")?),
            "--dwell" => dwell_ticks = number(&mut rest, command, "--dwell")?,
            other if other.starts_with("--") => {
                return Err(format!("{command}: unknown option {other}"));
            }
            other => return Err(format!("{command}: unexpected argument {other}")),
        }
    }
    Ok(OrderCommand {
        checkpoint: checkpoint.ok_or_else(|| format!("{command}: --checkpoint is required"))?,
        log: log.ok_or_else(|| format!("{command}: --log is required"))?,
        order: Order::AssignSchedule { dwell_ticks },
    })
}

/// Parses the arguments after `sim replay`.
pub fn parse_replay<'a, I>(args: I) -> Result<Replay, String>
where
    I: Iterator<Item = &'a String>,
{
    parse_checkpoint_and_log("sim replay", args, true)
}

/// Parses `rt3ctl sim recover`: the same files as replay, without `--json`.
pub fn parse_recover<'a, I>(args: I) -> Result<Replay, String>
where
    I: Iterator<Item = &'a String>,
{
    parse_checkpoint_and_log("sim recover", args, false)
}

fn parse_checkpoint_and_log<'a, I>(
    command: &str,
    args: I,
    allow_json: bool,
) -> Result<Replay, String>
where
    I: Iterator<Item = &'a String>,
{
    let mut checkpoint = None;
    let mut log = None;
    let mut json = false;
    let mut rest = args;
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--checkpoint" => checkpoint = Some(path_value(&mut rest, command, "--checkpoint")?),
            "--log" => log = Some(path_value(&mut rest, command, "--log")?),
            "--json" if allow_json => json = true,
            other if other.starts_with("--") => {
                return Err(format!("{command}: unknown option {other}"));
            }
            other => return Err(format!("{command}: unexpected argument {other}")),
        }
    }
    Ok(Replay {
        checkpoint: checkpoint.ok_or_else(|| format!("{command}: --checkpoint is required"))?,
        log: log.ok_or_else(|| format!("{command}: --log is required"))?,
        json,
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn digest_hex(bytes: &[u8]) -> String {
    hex(&sha256(bytes))
}

/// Runs `rt3ctl sim init`.
pub fn run_init(init: Init) -> ExitCode {
    match init_checkpoint(init) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rt3ctl: {message}");
            ExitCode::from(1)
        }
    }
}

fn init_checkpoint(init: Init) -> Result<(), String> {
    let mut stations: Vec<Station> = Vec::new();
    if let Some(path) = &init.stations_from {
        let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let collection = rt3_kit::rail::stations(&bytes)
            .ok_or_else(|| format!("{}: no station collection", path.display()))?;
        for slot in 0..collection.records.len() {
            stations.push(Station {
                slot,
                label: format!("station-{slot}"),
            });
        }
    }

    let mut explicit = Vec::new();
    for (slot, label) in &init.stations {
        if explicit.contains(slot) {
            return Err(format!("init: duplicate station slot {slot}"));
        }
        explicit.push(*slot);
        if let Some(station) = stations.iter_mut().find(|station| station.slot == *slot) {
            station.label = label.clone();
        } else if init.stations_from.is_some() {
            return Err(format!("init: slot {slot} is not a station record"));
        } else {
            stations.push(Station {
                slot: *slot,
                label: label.clone(),
            });
        }
    }
    if stations.is_empty() {
        return Err("init: no station references; pass --station or --stations-from".into());
    }
    if stations
        .iter()
        .any(|station| station.label.is_empty() || station.label.chars().any(char::is_control))
    {
        return Err("init: a station label is empty or has a control character".into());
    }
    stations.sort_by_key(|station| station.slot);

    let state = OrderState::new(stations);
    state.validate().map_err(|error| format!("init: {error}"))?;
    if same_file_path(&init.checkpoint, &init.log) {
        return Err("init: the checkpoint and the log must be different files".into());
    }
    let _locks = lock_pair(&init.checkpoint, &init.log)?;
    for path in [&init.checkpoint, &init.log] {
        if fs::symlink_metadata(path).is_ok() {
            return Err(format!(
                "init: {} exists; refusing to replace an order history",
                path.display()
            ));
        }
    }
    // The checkpoint first: a seq-0 checkpoint with no log is already a
    // usable pair, because a missing log counts as empty at seq 0.
    let recover = recover_command(&init.checkpoint, &init.log);
    publish_new(
        &init.checkpoint,
        checkpoint_bytes(0, &[], &state).as_bytes(),
    )
    .map_err(|failure| match failure {
        WriteFailure::NotReplaced(error) => {
            format!(
                "{}: {error}; nothing was created",
                init.checkpoint.display()
            )
        }
        WriteFailure::NotDurable(error) => format!(
            "{}: the checkpoint was created but its directory could not be synced \
             ({error}); run `{recover}` to make it durable",
            init.checkpoint.display()
        ),
    })?;
    publish_new(&init.log, b"").map_err(|failure| match failure {
        WriteFailure::NotReplaced(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            format!(
                "{}: a log appeared there while the pair was being created; it was not \
                 overwritten. The checkpoint was created at seq 0 and does not belong to \
                 that log: remove {} or choose another log path",
                init.log.display(),
                shell_quote(&init.checkpoint)
            )
        }
        WriteFailure::NotReplaced(error) => format!(
            "{}: {error}; the checkpoint was created and the log was not. The pair is \
             usable as it is: a missing log counts as empty at seq 0",
            init.log.display()
        ),
        WriteFailure::NotDurable(error) => format!(
            "{}: the log was created but its directory could not be synced ({error}); \
             run `{recover}` to make it durable",
            init.log.display()
        ),
    })?;
    println!(
        "{}",
        json!({
            "seq": 0,
            "stations": state.stations.len(),
            "state_sha256": hex(&state.state_digest()),
        })
    );
    Ok(())
}

/// Runs one of the three order commands.
pub fn run_order(command: OrderCommand) -> ExitCode {
    match apply_order(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rt3ctl: {message}");
            ExitCode::from(1)
        }
    }
}

fn apply_order(command: OrderCommand) -> Result<(), String> {
    let _locks = lock_pair(&command.checkpoint, &command.log)?;
    let (mut state, seq, log_sha, _) = load_checkpoint(&command.checkpoint)?;
    let log = read_log(&command.log, seq)?;
    let recover = recover_command(&command.checkpoint, &command.log);
    if digest_hex(&log) != log_sha {
        // A log that extends the checkpoint with verified lines holds orders
        // committed by an earlier command whose checkpoint write failed (#112).
        return Err(match verify_log(state.clone(), seq, &log_sha, &log) {
            Ok((_, end, ahead)) if ahead > 0 => format!(
                "this command appended nothing: the order log already holds {ahead} \
                 committed order(s) after the checkpoint (log seq {} to {end}), from an \
                 earlier command whose checkpoint was not updated. Run `{recover}`, then \
                 check the state with `rt3ctl sim replay` before resubmitting any order \
                 whose result you did not see",
                seq + 1
            ),
            Ok(_) => "the order log does not match the checkpoint".into(),
            Err(reason) => format!("the order log does not match the checkpoint: {reason}"),
        });
    }
    state.apply(&command.order)?;
    let digest = hex(&state.state_digest());
    let line = json!({
        "seq": seq + 1,
        "order": order_json(&command.order),
        "state_sha256": digest,
    });
    let mut new_log = log;
    new_log.extend_from_slice(serde_json::to_string(&line).unwrap().as_bytes());
    new_log.push(b'\n');
    // The log is the commit point. It is replaced atomically, and its
    // directory is synced before the checkpoint is written, so a durable
    // checkpoint never runs ahead of its log.
    replace_file(&command.log, &new_log).map_err(|failure| match failure {
        WriteFailure::NotReplaced(error) => format!(
            "{}: {error}; the order was not committed and both files are unchanged",
            command.log.display()
        ),
        WriteFailure::NotDurable(error) => format!(
            "{}: order seq {} was written to the log, but the log's directory could not \
             be synced ({error}), so it may not survive a power loss, and the checkpoint \
             was not advanced. Do not repeat the order: run `{recover}`, which makes the \
             log durable before advancing the checkpoint",
            command.log.display(),
            seq + 1
        ),
    })?;
    write_checkpoint(&command.checkpoint, seq + 1, &new_log, &state).map_err(|failure| {
        match failure {
            WriteFailure::NotReplaced(error) => format!(
                "{}: {error}; order seq {} is committed to the log but the checkpoint was \
                 not updated. Do not repeat the order: run `{recover}`",
                command.checkpoint.display(),
                seq + 1
            ),
            WriteFailure::NotDurable(error) => format!(
                "{}: order seq {} is committed and the checkpoint was updated, but the \
                 checkpoint's directory could not be synced ({error}). Do not repeat the \
                 order: run `{recover}` to make the checkpoint durable",
                command.checkpoint.display(),
                seq + 1
            ),
        }
    })?;
    println!(
        "{}",
        json!({
            "seq": seq + 1,
            "order": command.order.name(),
            "state_sha256": digest,
        })
    );
    Ok(())
}

/// Runs `rt3ctl sim replay`.
pub fn run_replay(replay: Replay) -> ExitCode {
    match replay_orders(&replay) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rt3ctl: {message}");
            ExitCode::from(1)
        }
    }
}

fn replay_orders(replay: &Replay) -> Result<(), String> {
    let (state, seq, log_sha, _) = load_checkpoint(&replay.checkpoint)?;
    let bytes = read_log(&replay.log, seq)?;
    let (state, seq, _) = verify_log(state, seq, &log_sha, &bytes)?;

    let state_sha = hex(&state.state_digest());
    if replay.json {
        println!(
            "{}",
            json!({
                "seq": seq,
                "state_sha256": state_sha,
                "state": state_json(&state),
            })
        );
    } else {
        print!("{}", state.state_line());
        println!("state_sha256 {state_sha}");
    }
    Ok(())
}

/// Reads the order log; a missing log counts as empty at seq 0.
fn read_log(path: &Path, seq: u64) -> Result<Vec<u8>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && seq == 0 => Ok(Vec::new()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// Verifies the log against a checkpoint, byte for byte, and re-applies the
/// lines after it.
///
/// Every line must end with `\n`. The raw bytes of the first `seq` lines
/// must hash to `log_sha`. Each later line must hold no carriage return and
/// be a JSON object with exactly the fields the order commands write
/// (`seq`, `order`, `state_sha256`); it must follow in sequence, its order
/// must parse, and it must replay to its recorded `state_sha256`. Returns
/// the state and seq at the log's end and how many lines were re-applied.
fn verify_log(
    mut state: OrderState,
    mut seq: u64,
    log_sha: &str,
    log: &[u8],
) -> Result<(OrderState, u64, usize), String> {
    if !log.is_empty() && !log.ends_with(b"\n") {
        return Err("the order log does not end with a complete line".into());
    }
    let lines: Vec<&[u8]> = log.split_inclusive(|&byte| byte == b'\n').collect();
    if lines.len() < seq as usize {
        return Err(format!(
            "the order log has {} lines but the checkpoint is at seq {seq}",
            lines.len()
        ));
    }
    if digest_hex(&lines[..seq as usize].concat()) != log_sha {
        return Err("the order log prefix does not match the checkpoint".into());
    }

    let start = seq;
    for raw in &lines[seq as usize..] {
        let line = std::str::from_utf8(&raw[..raw.len() - 1])
            .map_err(|_| format!("order line {} is not UTF-8", seq + 1))?;
        if line.contains('\r') {
            return Err(format!("order line {} has a carriage return", seq + 1));
        }
        let value: Value = serde_json::from_str(line)
            .map_err(|error| format!("bad order line ({error}): {line}"))?;
        let fields = value
            .as_object()
            .ok_or_else(|| format!("order line {} is not an object", seq + 1))?;
        if let Some(extra) = fields
            .keys()
            .find(|key| !["seq", "order", "state_sha256"].contains(&key.as_str()))
        {
            return Err(format!(
                "order line {} has an unexpected field {extra:?}",
                seq + 1
            ));
        }
        let line_seq = value
            .get("seq")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("order line has no seq: {line}"))?;
        if line_seq != seq + 1 {
            return Err(format!(
                "order line seq {line_seq} does not follow checkpoint seq {seq}"
            ));
        }
        let order = order_from_json(
            value
                .get("order")
                .ok_or_else(|| format!("order line has no order: {line}"))?,
        )?;
        state.apply(&order)?;
        let digest = hex(&state.state_digest());
        let recorded = value
            .get("state_sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("order line has no state_sha256: {line}"))?;
        if recorded != digest {
            return Err(format!(
                "replayed state at seq {} does not match the log: {digest} != {recorded}",
                seq + 1
            ));
        }
        seq += 1;
    }
    Ok((state, seq, (seq - start) as usize))
}

/// Runs `rt3ctl sim recover`.
pub fn run_recover(recover: Replay) -> ExitCode {
    match recover_checkpoint(&recover) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rt3ctl: {message}");
            ExitCode::from(1)
        }
    }
}

/// Rolls the checkpoint forward over orders the log committed after it, so
/// the two agree again. It makes the log durable before advancing the
/// checkpoint, and makes the checkpoint durable even when there is nothing
/// to roll forward, so a retry completes an earlier interrupted recovery.
fn recover_checkpoint(recover: &Replay) -> Result<(), String> {
    let _locks = lock_pair(&recover.checkpoint, &recover.log)?;
    let (state, seq, log_sha, _) = load_checkpoint(&recover.checkpoint)?;
    let log = read_log(&recover.log, seq)?;
    let (state, end, recovered) = verify_log(state, seq, &log_sha, &log)?;
    if fs::symlink_metadata(&recover.log).is_ok() {
        sync_existing(&recover.log).map_err(|error| {
            format!(
                "{}: could not make the log durable ({error}); the checkpoint is unchanged",
                recover.log.display()
            )
        })?;
    }
    if recovered > 0 {
        write_checkpoint(&recover.checkpoint, end, &log, &state).map_err(
            |failure| match failure {
                WriteFailure::NotReplaced(error) => format!(
                    "{}: {error}; the checkpoint is unchanged",
                    recover.checkpoint.display()
                ),
                WriteFailure::NotDurable(error) => format!(
                    "{}: the checkpoint was advanced but its directory could not be synced \
                     ({error}); run this command again",
                    recover.checkpoint.display()
                ),
            },
        )?;
    } else {
        sync_existing(&recover.checkpoint).map_err(|error| {
            format!(
                "{}: could not make the checkpoint durable ({error})",
                recover.checkpoint.display()
            )
        })?;
    }
    println!(
        "{}",
        json!({
            "seq": end,
            "recovered": recovered,
            "state_sha256": hex(&state.state_digest()),
        })
    );
    Ok(())
}

/// How a file replacement failed.
#[derive(Debug)]
enum WriteFailure {
    /// The file was not replaced; it keeps its previous contents.
    NotReplaced(std::io::Error),
    /// The new contents are in place, but syncing the directory failed, so
    /// the replacement may not survive a power loss.
    NotDurable(std::io::Error),
}

/// Replaces `path` with `bytes`: they go to a new, exclusively created
/// temporary file in the same directory, private (`0600` on Unix) while it
/// is written. It then takes the replaced file's permissions, or the default
/// a new file would get, is flushed, and is renamed over `path`. The
/// directory is then synced (on Unix). A failure before the rename leaves
/// `path` as it was ([`WriteFailure::NotReplaced`]); a failed sync after it
/// is [`WriteFailure::NotDurable`].
fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), WriteFailure> {
    let directory = parent_directory(path);
    let temporary = write_temporary(directory, path, bytes).map_err(WriteFailure::NotReplaced)?;
    if let Err(error) = fs::rename(&temporary, path) {
        fs::remove_file(&temporary).ok();
        return Err(WriteFailure::NotReplaced(error));
    }
    sync_directory(directory).map_err(WriteFailure::NotDurable)
}

/// Creates `path` with `bytes` only if nothing exists there: the temporary
/// file is hard-linked to `path`, which fails rather than replacing a file
/// that appeared in the meantime.
/// Only that collision reports `ErrorKind::AlreadyExists`.
fn publish_new(path: &Path, bytes: &[u8]) -> Result<(), WriteFailure> {
    let directory = parent_directory(path);
    let temporary = write_temporary(directory, path, bytes).map_err(WriteFailure::NotReplaced)?;
    let linked = fs::hard_link(&temporary, path);
    fs::remove_file(&temporary).ok();
    linked.map_err(WriteFailure::NotReplaced)?;
    sync_directory(directory).map_err(WriteFailure::NotDurable)
}

/// Writes `bytes` to a new temporary file in `directory` and returns its
/// path. The file is private while written, then takes `target`'s
/// permissions if it exists, otherwise those it was created with.
fn write_temporary(directory: &Path, target: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    let (temporary, mut file) = create_temporary(directory)?;
    let written = (|| {
        let permissions = match fs::metadata(target) {
            Ok(existing) => existing.permissions(),
            Err(_) => default_permissions(directory)?,
        };
        file.write_all(bytes)?;
        file.set_permissions(permissions)?;
        file.sync_all()
    })();
    drop(file);
    match written {
        Ok(()) => Ok(temporary),
        Err(error) => {
            fs::remove_file(&temporary).ok();
            Err(error)
        }
    }
}

/// Creates a new temporary file with a short name in `directory`, private
/// to its owner from the start on Unix (mode `0600`).
fn create_temporary(directory: &Path) -> std::io::Result<(PathBuf, fs::File)> {
    for attempt in 0..64u32 {
        let path = directory.join(format!(".rt3ctl-{}-{attempt}.tmp", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    // Not `AlreadyExists`: that kind means the destination is occupied.
    Err(std::io::Error::other("no free temporary file name"))
}

/// The permissions an ordinary new file in `directory` gets (the umask
/// applied on Unix), read from a short-lived probe file.
fn default_permissions(directory: &Path) -> std::io::Result<fs::Permissions> {
    for attempt in 0..64u32 {
        let path = directory.join(format!(".rt3ctl-{}-{attempt}.mode", std::process::id()));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => {
                let permissions = file.metadata().map(|m| m.permissions());
                drop(file);
                fs::remove_file(&path).ok();
                return permissions;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    // Not `AlreadyExists`: that kind means the destination is occupied.
    Err(std::io::Error::other("no free probe file name"))
}

fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// Syncs a directory so renames in it are durable (Unix; a no-op elsewhere,
/// where the standard library offers no directory flush).
fn sync_directory(directory: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    fs::File::open(directory)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = directory;
    Ok(())
}

/// Makes an existing file and its directory entry durable. Windows flushes
/// only through a handle with write access.
fn sync_existing(path: &Path) -> std::io::Result<()> {
    let file = if cfg!(windows) {
        fs::OpenOptions::new().write(true).open(path)?
    } else {
        fs::File::open(path)?
    };
    file.sync_all()?;
    sync_directory(parent_directory(path))
}

/// The lock file for one file of a pair: `.rt3ctl-<16 hex digits>.lock`
/// beside it, named from a hash of its lower-cased file name, so the length
/// is fixed and two spellings of one name on a case-insensitive file system
/// share a lock.
fn lock_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let hash = digest_hex(name.as_bytes());
    parent_directory(path).join(format!(".rt3ctl-{}.lock", &hash[..16]))
}

/// Takes exclusive locks for both files of a pair for the rest of the
/// command, so two commands that share either file never write at once.
/// The locks are released when the returned files close, including when
/// the process ends.
fn lock_pair(checkpoint: &Path, log: &Path) -> Result<Vec<fs::File>, String> {
    let mut paths = vec![lock_path(checkpoint), lock_path(log)];
    paths.sort();
    paths.dedup();
    paths
        .iter()
        .map(|path| lock_file(path, checkpoint))
        .collect()
}

fn lock_file(path: &Path, checkpoint: &Path) -> Result<fs::File, String> {
    let file = match fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
    {
        Ok(file) => file,
        Err(create) => fs::File::open(path).map_err(|_| {
            format!(
                "{}: cannot create the lock file ({create}); the first command on a pair \
                 needs write access to the directories of the checkpoint and the log",
                path.display()
            )
        })?,
    };
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => Err(format!(
            "another rt3ctl command is updating {} or its log; try again when it has \
             finished",
            checkpoint.display()
        )),
        Err(fs::TryLockError::Error(error)) => {
            Err(format!("{}: cannot lock: {error}", path.display()))
        }
    }
}

/// Whether two paths may name the same file: equal lock keys (same
/// directory spelling and case-folded name), or equal canonical directories
/// with case-folded names.
fn same_file_path(a: &Path, b: &Path) -> bool {
    let canonical = |path: &Path| {
        fs::canonicalize(parent_directory(path))
            .ok()
            .map(|directory| {
                directory.join(
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase(),
                )
            })
    };
    lock_path(a) == lock_path(b)
        || matches!((canonical(a), canonical(b)), (Some(x), Some(y)) if x == y)
}

/// The recovery command for a pair, with each path quoted for a POSIX shell
/// when it needs quoting.
fn recover_command(checkpoint: &Path, log: &Path) -> String {
    format!(
        "rt3ctl sim recover --checkpoint {} --log {}",
        shell_quote(checkpoint),
        shell_quote(log)
    )
}

/// Quotes a path for the platform's shell when it needs quoting: single
/// quotes for a POSIX shell, double quotes on Windows.
fn shell_quote(path: &Path) -> String {
    let text = path.display().to_string();
    let plain = !text.is_empty()
        && text.chars().all(|c| {
            c.is_ascii_alphanumeric() || "/._-+=:,@".contains(c) || (cfg!(windows) && c == '\\')
        });
    if plain {
        text
    } else if cfg!(windows) {
        format!("\"{text}\"")
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

fn checkpoint_bytes(seq: u64, log: &[u8], state: &OrderState) -> String {
    let value = json!({
        "version": ORDER_STATE_VERSION,
        "seq": seq,
        "log_sha256": digest_hex(log),
        "state_sha256": hex(&state.state_digest()),
        "state": state_json(state),
    });
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap())
}

fn write_checkpoint(
    path: &Path,
    seq: u64,
    log: &[u8],
    state: &OrderState,
) -> Result<(), WriteFailure> {
    replace_file(path, checkpoint_bytes(seq, log, state).as_bytes())
}

fn load_checkpoint(path: &Path) -> Result<(OrderState, u64, String, String), String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|error| format!("bad checkpoint ({error})"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "checkpoint is not an object".to_string())?;
    let version = object
        .get("version")
        .and_then(Value::as_u64)
        .ok_or_else(|| "checkpoint has no version".to_string())?;
    if version != u64::from(ORDER_STATE_VERSION) {
        return Err(format!("unsupported checkpoint version {version}"));
    }
    let seq = object
        .get("seq")
        .and_then(Value::as_u64)
        .ok_or_else(|| "checkpoint has no seq".to_string())?;
    let log_sha = object
        .get("log_sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| "checkpoint has no log_sha256".to_string())?
        .to_string();
    let state_sha = object
        .get("state_sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| "checkpoint has no state_sha256".to_string())?
        .to_string();
    let state = state_from_json(
        object
            .get("state")
            .ok_or_else(|| "checkpoint has no state".to_string())?,
    )?;
    if hex(&state.state_digest()) != state_sha {
        return Err("checkpoint state does not match its state_sha256".into());
    }
    Ok((state, seq, log_sha, state_sha))
}

fn state_json(state: &OrderState) -> Value {
    json!({
        "stations": state
            .stations
            .iter()
            .map(|station| json!([station.slot, station.label]))
            .collect::<Vec<_>>(),
        "track": state.track.as_ref().map(|track| {
            json!({"from": track.from_slot, "to": track.to_slot, "length": track.length})
        }),
        "consist": state.consist.as_ref().map(|consist| {
            json!({"locomotive": consist.locomotive, "cars": consist.cars})
        }),
        "schedule": state.schedule.as_ref().map(|schedule| {
            json!({
                "stops": schedule
                    .stops
                    .iter()
                    .map(|stop| {
                        json!([
                            stop.station.slot,
                            stop.station.label,
                            stop.distance,
                            stop.dwell_ticks
                        ])
                    })
                    .collect::<Vec<_>>(),
            })
        }),
    })
}

fn state_from_json(value: &Value) -> Result<OrderState, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "checkpoint state is not an object".to_string())?;
    let stations_value = object
        .get("stations")
        .and_then(Value::as_array)
        .ok_or_else(|| "checkpoint state has no stations".to_string())?;
    let mut stations = Vec::new();
    for entry in stations_value {
        let pair = entry
            .as_array()
            .ok_or_else(|| "a station entry is not an array".to_string())?;
        if pair.len() != 2 {
            return Err("a station entry does not have slot and label".into());
        }
        let slot = pair[0]
            .as_u64()
            .ok_or_else(|| "a station slot is not an integer".to_string())?;
        let label = pair[1]
            .as_str()
            .ok_or_else(|| "a station label is not a string".to_string())?;
        stations.push(Station {
            slot: usize::try_from(slot).map_err(|_| "station slot is too large")?,
            label: label.to_string(),
        });
    }
    let mut state = OrderState::new(stations);

    if let Some(track) = object.get("track").filter(|value| !value.is_null()) {
        let track = track
            .as_object()
            .ok_or_else(|| "checkpoint track is not an object".to_string())?;
        let from = usize_field(track, "from")?;
        let to = usize_field(track, "to")?;
        let length = number_field(track, "length")?;
        state.track = Some(
            DeclaredTrack::new(from, to, length)
                .ok_or_else(|| "checkpoint track is invalid".to_string())?,
        );
    }

    if let Some(consist) = object.get("consist").filter(|value| !value.is_null()) {
        let consist = consist
            .as_object()
            .ok_or_else(|| "checkpoint consist is not an object".to_string())?;
        let locomotive = consist
            .get("locomotive")
            .and_then(Value::as_str)
            .ok_or_else(|| "checkpoint consist has no locomotive".to_string())?
            .to_string();
        let cars = consist
            .get("cars")
            .and_then(Value::as_array)
            .ok_or_else(|| "checkpoint consist has no cars".to_string())?
            .iter()
            .map(|car| {
                car.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "a consist car is not a string".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        state.consist = Some(Consist { locomotive, cars });
    }

    if let Some(schedule) = object.get("schedule").filter(|value| !value.is_null()) {
        let schedule = schedule
            .as_object()
            .ok_or_else(|| "checkpoint schedule is not an object".to_string())?;
        let track = state
            .track
            .as_ref()
            .ok_or_else(|| "checkpoint schedule has no track".to_string())?;
        let stops = schedule
            .get("stops")
            .and_then(Value::as_array)
            .ok_or_else(|| "checkpoint schedule has no stops".to_string())?;
        let mut parsed = Vec::new();
        for entry in stops {
            let fields = entry
                .as_array()
                .ok_or_else(|| "a schedule stop is not an array".to_string())?;
            if fields.len() != 4 {
                return Err("a schedule stop does not have slot, label, distance and dwell".into());
            }
            let slot = fields[0]
                .as_u64()
                .ok_or_else(|| "a schedule slot is not an integer".to_string())?;
            let label = fields[1]
                .as_str()
                .ok_or_else(|| "a schedule label is not a string".to_string())?;
            let distance = fields[2]
                .as_f64()
                .ok_or_else(|| "a schedule distance is not a number".to_string())?;
            let dwell_ticks = fields[3]
                .as_u64()
                .ok_or_else(|| "a schedule dwell is not an integer".to_string())?;
            parsed.push(Stop {
                station: Station {
                    slot: usize::try_from(slot).map_err(|_| "schedule slot is too large")?,
                    label: label.to_string(),
                },
                distance,
                dwell_ticks,
            });
        }
        state.schedule = Some(
            Schedule::new(parsed, track.path.length())
                .ok_or_else(|| "checkpoint schedule is invalid".to_string())?,
        );
    }
    state.validate()?;
    Ok(state)
}

fn order_json(order: &Order) -> Value {
    match order {
        Order::BuildTrack {
            from_slot,
            to_slot,
            length,
        } => json!({
            "build-track": {"from": from_slot, "to": to_slot, "length": length}
        }),
        Order::BuyTrain { locomotive, cars } => json!({
            "buy-train": {"locomotive": locomotive, "cars": cars}
        }),
        Order::AssignSchedule { dwell_ticks } => json!({
            "assign-schedule": {"dwell_ticks": dwell_ticks}
        }),
    }
}

fn order_from_json(value: &Value) -> Result<Order, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "order is not an object".to_string())?;
    if let Some(payload) = object.get("build-track") {
        let payload = payload
            .as_object()
            .ok_or_else(|| "build-track order is not an object".to_string())?;
        return Ok(Order::BuildTrack {
            from_slot: usize_field(payload, "from")?,
            to_slot: usize_field(payload, "to")?,
            length: number_field(payload, "length")?,
        });
    }
    if let Some(payload) = object.get("buy-train") {
        let payload = payload
            .as_object()
            .ok_or_else(|| "buy-train order is not an object".to_string())?;
        let locomotive = payload
            .get("locomotive")
            .and_then(Value::as_str)
            .ok_or_else(|| "buy-train order has no locomotive".to_string())?
            .to_string();
        let cars = payload
            .get("cars")
            .and_then(Value::as_array)
            .ok_or_else(|| "buy-train order has no cars".to_string())?
            .iter()
            .map(|car| {
                car.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "a buy-train car is not a string".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Order::BuyTrain { locomotive, cars });
    }
    if let Some(payload) = object.get("assign-schedule") {
        let payload = payload
            .as_object()
            .ok_or_else(|| "assign-schedule order is not an object".to_string())?;
        return Ok(Order::AssignSchedule {
            dwell_ticks: payload
                .get("dwell_ticks")
                .and_then(Value::as_u64)
                .ok_or_else(|| "assign-schedule order has no dwell_ticks".to_string())?,
        });
    }
    Err("unknown order".into())
}

fn usize_field(object: &Map<String, Value>, name: &str) -> Result<usize, String> {
    let value = object
        .get(name)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("missing integer field {name}"))?;
    usize::try_from(value).map_err(|_| format!("field {name} is too large"))
}

fn number_field(object: &Map<String, Value>, name: &str) -> Result<f64, String> {
    object
        .get(name)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("missing numeric field {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #112: running out of temporary names is not reported as the
    /// destination being occupied, which is what `AlreadyExists` means to
    /// init.
    #[test]
    fn exhausted_temporary_names_are_not_a_collision() {
        let directory =
            std::env::temp_dir().join(format!("rt3ctl-exhausted-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        for attempt in 0..64u32 {
            let name = format!(".rt3ctl-{}-{attempt}.tmp", std::process::id());
            fs::write(directory.join(name), b"").unwrap();
        }
        let target = directory.join("orders.jsonl");
        let result = publish_new(&target, b"");
        let vacant = !target.exists();
        fs::remove_dir_all(&directory).ok();
        match result {
            Err(WriteFailure::NotReplaced(error)) => {
                assert_ne!(error.kind(), std::io::ErrorKind::AlreadyExists, "{error}");
            }
            _ => panic!("publishing without a temporary name must fail"),
        }
        assert!(vacant);
    }

    /// #112: a replacement is private to its owner before any byte is
    /// written to it.
    #[cfg(unix)]
    #[test]
    fn temporary_files_are_private_from_creation() {
        use std::os::unix::fs::PermissionsExt;
        let directory = std::env::temp_dir().join(format!("rt3ctl-private-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let (path, file) = create_temporary(&directory).unwrap();
        let mode = file.metadata().unwrap().permissions().mode() & 0o777;
        drop(file);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&directory).ok();
        assert_eq!(mode, 0o600);
    }
}
