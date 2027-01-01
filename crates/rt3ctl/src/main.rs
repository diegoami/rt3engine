//! The `rt3ctl` binary: argument parsing and dispatch over the library's commands.

use rt3ctl::{
    boot_cmd, company_cmd, freight_cmd, heading_cmd, install_root, inventory, map_cmd, mirror,
    models_cmd, observe_cmd, orders_cmd, pk4_cmd, render_cmd, save_cmd, save_diff, session_cmd,
    sim_cmd, typed_cmd,
};

use rt3_kit::profile::Profile;
use rt3ctl::profile::Choice;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "rt3ctl — RT3Engine command line

Usage:
  rt3ctl experiment run|batch|bench --scenario <map> [--seed <n>] [--controller scripted|objective|freight|investor] [--record] [--output <dir>]
  rt3ctl experiment pack <recording's folder | kept game's .json> <file.rt3game>
  rt3ctl inventory [--path <install-root>] [--json | --excluded]
  rt3ctl pk4 list [--path <install-root>] [--archive <file>]... [--json]
  rt3ctl models corpus [--path <install-root>] [--json]
  rt3ctl typed list [--path <install-root>] [--json]
  rt3ctl map list [--path <install-root>] [--json]
  rt3ctl map terrain <name> [--path <install-root>] [--png <output.png>]
  rt3ctl map markers <map-file> [--json]
  rt3ctl map buildings <map-or-save-file> [--json]
  rt3ctl map heading-fit <observations.json> [--saves <dir>] [--json]
  rt3ctl map heading-draft <map-or-save-file> --series <id> --type <building-type> [--first-press <n>]
  rt3ctl sim inspect <map> [--path <install-root>] [--json]
  rt3ctl sim run <map> [--seed <n>] [--months <n>] [--ticks-per-month <n>] [--dump <file>] [--path <install-root>]
  rt3ctl sim freight <map> [--months <n>] [--seed <n>] [--path <install-root>] [--json]
  rt3ctl sim compare <map> --save <file> [--path <install-root>] [--json]
  rt3ctl sim init --checkpoint <file> --log <file> [--station <slot>:<label>]... [--stations-from <save>]
  rt3ctl sim build-track --checkpoint <file> --log <file> --from <slot> --to <slot> --length <units>
  rt3ctl sim buy-train --checkpoint <file> --log <file> --locomotive <name> [--car <name>]...
  rt3ctl sim assign-schedule --checkpoint <file> --log <file> [--dwell <ticks>]
  rt3ctl sim replay --checkpoint <file> --log <file> [--json]
  rt3ctl sim recover --checkpoint <file> --log <file>
  rt3ctl sim boot --save <file> --months <n> [--seed <n>] [--station <slot>:<label>]... [--path <install-root>] [--calendar] [--saved-consist] [--saved-route] [--saved-position] [--json]
  rt3ctl sim session init --checkpoint <file> --log <file> --save <file> --months <n> [--seed <n>] [--station <slot>:<label>]... [--saved-consist] [--saved-route] [--saved-position] [--path <install-root>]
  rt3ctl sim session init --checkpoint <file> --log <file> --save <file> --import-state --months <n> [--seed <n>] [--path <install-root>]
  rt3ctl sim session init --checkpoint <file> --log <file> --map <name> --months <n> [--seed <n>] [--costs [--computer-players <n>] [--level easy|normal|hard|expert]] [--sandbox [--any-locomotive] [--breakdowns] [--no-growth]] [--start-year <year>] [--path <install-root>]
  rt3ctl sim session step --checkpoint <file> --log <file> --ticks <n> [--path <install-root>]
  rt3ctl sim session set-horizon --checkpoint <file> --log <file> --months <n|none> [--path <install-root>]
  rt3ctl sim session order --checkpoint <file> --log <file> --order <json> [--path <install-root>]
  rt3ctl sim session route --checkpoint <file> --log <file> --from <n> --to <n> [--path <install-root>]
  rt3ctl sim session resume --checkpoint <file> --log <file> [--path <install-root>] [--json]
  rt3ctl sim session recover --checkpoint <file> --log <file> [--path <install-root>]
  rt3ctl sim company --track-save <file> [--path <install-root>] [--trips <n>] [--dwell <ticks>] [--competitor-start <tick>] [--competitor-interval <ticks>] [--json]
  rt3ctl render [--scenario <file>] [--3d [--yaw <0-31>] [--pitch <0-4>]] [--png <output.png>]
  rt3ctl observe <map> --track-save <file> [--path <install-root>] [--port <n>] [--months <n>] [--seed <n>] [--dwell <ticks>]
  rt3ctl save inspect --path <save-file> [--calendar] [--consist] [--station-names] [--routes] [--json]
  rt3ctl save diff --path-a <first-save> --path-b <second-save> [--json]
  rt3ctl --help

Profile:
  --profile <id>   which game a command plays, with any command that reads an
                   installation: vanilla-105 (without the option),
                   community-106 or community-106-full. The installation has to
                   be that one, and nothing else ever chooses it.
  Example: rt3ctl sim inspect \"British Isles\" --profile community-106

Environment:
  RT3_HOME            default installation root (see docs/environment.md)
  RT3_HOME_106        the same for --profile community-106
  RT3_HOME_106_FULL   the same for --profile community-106-full
";

enum Command {
    /// `--json` prints the artifact (the installation, nothing beside it);
    /// `--excluded` adds the list of what was set aside.
    Inventory {
        path: Option<PathBuf>,
        json: bool,
        excluded: bool,
    },
    Pk4List(pk4_cmd::Pk4List),
    ModelsCorpus(models_cmd::ModelsCorpus),
    TypedList(typed_cmd::TypedList),
    MapList(map_cmd::MapList),
    MapTerrain(map_cmd::MapTerrain),
    MapMarkers(map_cmd::MapMarkers),
    MapBuildings(map_cmd::MapMarkers),
    HeadingFit(heading_cmd::HeadingFit),
    HeadingDraft(heading_cmd::HeadingDraft),
    SimInspect(sim_cmd::SimInspect),
    SimRun(sim_cmd::SimRun),
    SimCompare(sim_cmd::SimCompare),
    SimFreight(freight_cmd::SimFreight),
    SimInit(orders_cmd::Init),
    SimOrder(orders_cmd::OrderCommand),
    SimReplay(orders_cmd::Replay),
    SimRecover(orders_cmd::Replay),
    SimBoot(boot_cmd::Boot),
    SimCompany(company_cmd::CompanyRun),
    SimSession(session_cmd::SessionCommand),
    Observe(observe_cmd::Observe),
    Mirror(mirror::Command),
    Render(render_cmd::Render),
    SaveInspect(save_cmd::SaveInspect),
    SaveDiff(save_diff::SaveDiff),
    Help,
}

fn parse_args(args: &[String]) -> Result<Command, String> {
    let mut it = args.iter();
    let name = match it.next() {
        Some(n) => n.as_str(),
        None => return Ok(Command::Help),
    };
    match name {
        "inventory" => {
            let mut path = None;
            let mut json = false;
            let mut excluded = false;
            let mut rest = it;
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--json" => json = true,
                    "--excluded" => excluded = true,
                    "--path" => {
                        let value = rest
                            .next()
                            .ok_or_else(|| "--path needs a value".to_string())?;
                        path = Some(PathBuf::from(value));
                    }
                    other => return Err(format!("unknown argument for inventory: {other}")),
                }
            }
            if json && excluded {
                return Err("inventory: give --json or --excluded, not both: the JSON is the evidence and names no file".to_string());
            }
            Ok(Command::Inventory {
                path,
                json,
                excluded,
            })
        }
        "pk4" => match it.next().map(String::as_str) {
            Some("list") => Ok(Command::Pk4List(pk4_cmd::parse(it))),
            Some("--help") | Some("help") | None => Err("pk4 needs a subcommand: list".to_string()),
            Some(other) => Err(format!("unknown pk4 subcommand: {other}")),
        },
        "models" => match it.next().map(String::as_str) {
            Some("corpus") => Ok(Command::ModelsCorpus(models_cmd::parse(it))),
            Some("--help") | Some("help") | None => {
                Err("models needs a subcommand: corpus".to_string())
            }
            Some(other) => Err(format!("unknown models subcommand: {other}")),
        },
        "map" => match it.next().map(String::as_str) {
            Some("list") => Ok(Command::MapList(map_cmd::parse(it))),
            Some("terrain") => {
                let mut path = None;
                let mut name: Option<String> = None;
                let mut all = false;
                let mut json = false;
                let mut png = None;
                while let Some(arg) = it.next() {
                    match arg.as_str() {
                        "--path" => {
                            if let Some(value) = it.next() {
                                path = Some(PathBuf::from(value));
                            } else {
                                return Err("map terrain: --path needs a value".to_string());
                            }
                        }
                        "--all" => all = true,
                        "--json" => json = true,
                        "--png" => {
                            if let Some(value) = it.next() {
                                if value.starts_with("--") {
                                    return Err(
                                        "map terrain: --png needs a value before another option"
                                            .to_string(),
                                    );
                                }
                                png = Some(PathBuf::from(value));
                            } else {
                                return Err("map terrain: --png needs a value".to_string());
                            }
                        }
                        other if other.starts_with("--") => {
                            return Err(format!("map terrain: unknown option {other}"));
                        }
                        other => {
                            if name.is_some() {
                                return Err(format!(
                                    "map terrain: unexpected extra argument {other}"
                                ));
                            }
                            name = Some(other.to_string());
                        }
                    }
                }
                if name.is_some() && all {
                    return Err("map terrain: --all takes no map name".to_string());
                }
                if all && png.is_some() {
                    return Err("map terrain: --png needs one map name, not --all".to_string());
                }
                if all || name.is_some() {
                    Ok(Command::MapTerrain(map_cmd::MapTerrain {
                        path,
                        name,
                        all,
                        json,
                        png,
                    }))
                } else {
                    Err("map terrain needs a map name or --all".to_string())
                }
            }
            Some("markers") => {
                let path = it
                    .next()
                    .filter(|value| !value.starts_with("--") && !value.is_empty())
                    .ok_or("map markers needs a map file")?;
                let mut json = false;
                for arg in it {
                    match arg.as_str() {
                        "--json" => json = true,
                        other => return Err(format!("map markers: unexpected argument {other}")),
                    }
                }
                Ok(Command::MapMarkers(map_cmd::MapMarkers {
                    path: PathBuf::from(path),
                    json,
                }))
            }
            Some("buildings") => {
                let path = it
                    .next()
                    .filter(|value| !value.starts_with("--") && !value.is_empty())
                    .ok_or("map buildings needs a map or save file")?;
                let mut json = false;
                for arg in it {
                    match arg.as_str() {
                        "--json" => json = true,
                        other => {
                            return Err(format!("map buildings: unexpected argument {other}"))
                        }
                    }
                }
                Ok(Command::MapBuildings(map_cmd::MapMarkers {
                    path: PathBuf::from(path),
                    json,
                }))
            }
            Some("heading-fit") => Ok(Command::HeadingFit(heading_cmd::parse_fit(it)?)),
            Some("heading-draft") => Ok(Command::HeadingDraft(heading_cmd::parse_draft(it)?)),
            Some("--help") | Some("help") | None => {
                Err("map needs a subcommand: list, terrain <name>, markers <map-file>, buildings <file>, heading-fit <file>, heading-draft <file>".to_string())
            }
            Some(other) => Err(format!("unknown map subcommand: {other}")),
        },
        "observe" => Ok(Command::Observe(observe_cmd::parse(it)?)),
        "mirror" => Ok(Command::Mirror(mirror::parse(it)?)),
        "render" => Ok(Command::Render(render_cmd::parse(it)?)),
        "sim" => match it.next().map(String::as_str) {
            Some("inspect") => Ok(Command::SimInspect(sim_cmd::parse(it)?)),
            Some("run") => Ok(Command::SimRun(sim_cmd::parse_run(it)?)),
            Some("compare") => Ok(Command::SimCompare(sim_cmd::parse_compare(it)?)),
            Some("freight") => Ok(Command::SimFreight(freight_cmd::parse(it)?)),
            Some("init") => Ok(Command::SimInit(orders_cmd::parse_init(it)?)),
            Some("build-track") => Ok(Command::SimOrder(orders_cmd::parse_build_track(it)?)),
            Some("buy-train") => Ok(Command::SimOrder(orders_cmd::parse_buy_train(it)?)),
            Some("assign-schedule") => {
                Ok(Command::SimOrder(orders_cmd::parse_assign_schedule(it)?))
            }
            Some("replay") => Ok(Command::SimReplay(orders_cmd::parse_replay(it)?)),
            Some("recover") => Ok(Command::SimRecover(orders_cmd::parse_recover(it)?)),
            Some("boot") => Ok(Command::SimBoot(boot_cmd::parse(it)?)),
            Some("company") => Ok(Command::SimCompany(company_cmd::parse(it)?)),
            Some("session") => Ok(Command::SimSession(session_cmd::parse(it)?)),
            Some("--help") | Some("help") | None => Err(
                "sim needs a subcommand: inspect, run, compare, freight, init, build-track, buy-train, \
                 assign-schedule, replay, recover, boot, company, session"
                    .to_string(),
            ),
            Some(other) => Err(format!("unknown sim subcommand: {other}")),
        },
        "save" => {
            match it.next().map(String::as_str) {
                Some("inspect") => {
                    let mut path = None;
                    let mut json = false;
                    let mut calendar = false;
                    let mut consist = false;
                    let mut station_names = false;
                    let mut routes = false;
                    while let Some(arg) = it.next() {
                        match arg.as_str() {
                            "--path" => {
                                let value = it.next().filter(|v| !v.starts_with("--")).ok_or_else(
                                    || "save inspect: --path needs a value".to_string(),
                                )?;
                                path = Some(PathBuf::from(value));
                            }
                            "--json" => json = true,
                            "--calendar" => calendar = true,
                            "--consist" => consist = true,
                            "--station-names" => station_names = true,
                            "--routes" => routes = true,
                            other => return Err(format!("save inspect: unknown option {other}")),
                        }
                    }
                    let path =
                        path.ok_or_else(|| "save inspect needs --path <save-file>".to_string())?;
                    Ok(Command::SaveInspect(save_cmd::SaveInspect {
                        path,
                        json,
                        calendar,
                        consist,
                        station_names,
                        routes,
                    }))
                }
                Some("diff") => {
                    let mut left = None;
                    let mut right = None;
                    let mut json = false;
                    while let Some(arg) = it.next() {
                        match arg.as_str() {
                            "--path-a" => {
                                let value = it.next().filter(|v| !v.starts_with("--")).ok_or_else(
                                    || "save diff: --path-a needs a value".to_string(),
                                )?;
                                left = Some(PathBuf::from(value));
                            }
                            "--path-b" => {
                                let value = it.next().filter(|v| !v.starts_with("--")).ok_or_else(
                                    || "save diff: --path-b needs a value".to_string(),
                                )?;
                                right = Some(PathBuf::from(value));
                            }
                            "--json" => json = true,
                            other => return Err(format!("save diff: unknown option {other}")),
                        }
                    }
                    let left =
                        left.ok_or_else(|| "save diff needs --path-a <save-file>".to_string())?;
                    let right =
                        right.ok_or_else(|| "save diff needs --path-b <save-file>".to_string())?;
                    Ok(Command::SaveDiff(save_diff::SaveDiff { left, right, json }))
                }
                Some("--help") | Some("help") | None => {
                    Err("save needs a subcommand: inspect, diff".to_string())
                }
                Some(other) => Err(format!("unknown save subcommand: {other}")),
            }
        }
        "typed" => match it.next().map(String::as_str) {
            Some("list") => Ok(Command::TypedList(typed_cmd::parse(it))),
            Some("--help") | Some("help") | None => {
                Err("typed needs a subcommand: list".to_string())
            }
            Some(other) => Err(format!("unknown typed subcommand: {other}")),
        },
        "--help" | "help" => Ok(Command::Help),
        other => Err(format!("unknown command: {other}")),
    }
}

/// `sim session`. A new game that names no profile is not begun on a folder
/// known to be another's; a kept one is opened as it always was, with a note.
fn run_session(command: session_cmd::SessionCommand, choice: Choice) -> ExitCode {
    let begins = matches!(
        command.action,
        session_cmd::Action::Init { .. }
            | session_cmd::Action::InitMap { .. }
            | session_cmd::Action::InitMapOn { .. }
            | session_cmd::Action::InitMapChosen { .. }
            | session_cmd::Action::ImportSave { .. }
    );
    if choice.profile.is_none() {
        if let Err(other) = choice.refuse_another(command.path.as_deref()) {
            if begins {
                eprintln!("rt3ctl: ProfileMismatch: {}", other.message);
                return ExitCode::from(1);
            }
            eprintln!("rt3ctl: note: no profile is named. {}", other.message);
        }
    }
    match session_cmd::run_as(command, choice) {
        Ok(()) => ExitCode::SUCCESS,
        Err(refusal) => {
            eprintln!("rt3ctl: {refusal}");
            ExitCode::from(1)
        }
    }
}

impl Command {
    /// The folder of a command that only lists an installation's files.
    fn listed(&mut self) -> Option<&mut Option<PathBuf>> {
        match self {
            Command::Inventory { path, .. } => Some(path),
            Command::Pk4List(list) => Some(&mut list.path),
            Command::ModelsCorpus(corpus) => Some(&mut corpus.path),
            Command::TypedList(list) => Some(&mut list.path),
            Command::MapList(list) => Some(&mut list.path),
            Command::MapTerrain(terrain) => Some(&mut terrain.path),
            _ => None,
        }
    }

    /// Why a profile means nothing to the command, or cannot be honoured by it.
    /// It is refused then, not passed over.
    fn no_profile(&self, profile: Profile) -> Option<&'static str> {
        match self {
            Command::SaveInspect(_)
            | Command::SaveDiff(_)
            | Command::MapMarkers(_)
            | Command::MapBuildings(_)
            | Command::HeadingFit(_)
            | Command::HeadingDraft(_) => {
                Some("the command reads the files it is given and no installation")
            }
            Command::Render(_) => Some("the command draws a scenario file or the built-in one"),
            Command::SimInit(_)
            | Command::SimOrder(_)
            | Command::SimReplay(_)
            | Command::SimRecover(_) => {
                Some("the declared order pair plays no installation; sim session does")
            }
            Command::Pk4List(list) if !list.archives.is_empty() => {
                Some("--archive names the files to read, and no installation is")
            }
            Command::ModelsCorpus(_) if profile == Profile::Community106Full => Some(
                "the corpus is of three archives of the original, and this profile has models in \
                 others",
            ),
            _ => None,
        }
    }
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let profile = Choice::take(&mut args);
    if args.first().is_some_and(|s| s == "experiment") {
        return match profile.and_then(|choice| rt3ctl::experiment::run(&args[1..], choice)) {
            Ok(report) => {
                println!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{}", serde_json::json!({"schema":1,"error":error}));
                ExitCode::FAILURE
            }
        };
    }
    let parsed = profile.and_then(|choice| Ok((choice, parse_args(&args)?)));
    let (choice, mut command) = match parsed {
        Ok(parsed) => parsed,
        Err(message) => {
            eprintln!("rt3ctl: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Some(why) = (choice.profile).and_then(|profile| command.no_profile(profile)) {
        eprintln!("rt3ctl: --profile does not apply here: {why}");
        return ExitCode::from(2);
    }
    if let Some(path) = command.listed() {
        match choice.listed(path.take()) {
            Ok(root) => *path = root,
            Err(none) => {
                eprintln!("rt3ctl: {}", none.message);
                return ExitCode::from(none.exit_code());
            }
        }
    }
    match command {
        Command::Help => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Command::Inventory {
            path,
            json,
            excluded,
        } => {
            let Some(root) = install_root(path) else {
                eprintln!("rt3ctl: no installation root: pass --path or set RT3_HOME\n\n{USAGE}");
                return ExitCode::from(2);
            };
            match inventory::inventory(&root) {
                Ok(scan) => {
                    if json {
                        println!("{}", scan.report.to_json());
                    } else {
                        scan.report.print(&mut std::io::stdout(), &scan.left_out);
                        if excluded {
                            scan.print_left_out(&mut std::io::stdout());
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(message) => {
                    eprintln!("rt3ctl: inventory of {}: {message}", root.display());
                    ExitCode::from(1)
                }
            }
        }
        Command::Pk4List(list) => pk4_cmd::run(list),
        Command::ModelsCorpus(corpus) => models_cmd::run(corpus),
        Command::TypedList(list) => typed_cmd::run(list),
        Command::MapList(list) => map_cmd::run(list),
        Command::MapTerrain(t) => map_cmd::run_terrain(t),
        Command::MapMarkers(m) => map_cmd::run_markers(m),
        Command::MapBuildings(m) => map_cmd::run_buildings(m),
        Command::HeadingFit(f) => heading_cmd::run_fit(f),
        Command::HeadingDraft(d) => heading_cmd::run_draft(d),
        Command::SimInspect(i) => sim_cmd::run(i, &choice),
        Command::SimRun(r) => sim_cmd::run_simulation(r, &choice),
        Command::SimCompare(c) => sim_cmd::run_compare(c, &choice),
        Command::SimFreight(f) => freight_cmd::run(f, &choice),
        Command::SimInit(i) => orders_cmd::run_init(i),
        Command::SimOrder(o) => orders_cmd::run_order(o),
        Command::SimReplay(r) => orders_cmd::run_replay(r),
        Command::SimRecover(r) => orders_cmd::run_recover(r),
        Command::SimBoot(b) => boot_cmd::run(b, &choice),
        Command::SimCompany(c) => company_cmd::run(c, &choice),
        Command::SimSession(s) => run_session(s, choice),
        Command::Observe(o) => observe_cmd::run(o, &choice),
        Command::Mirror(m) => match mirror::run(&m, &choice) {
            Ok((text, right)) => {
                print!("{text}");
                ExitCode::from(u8::from(!right))
            }
            Err(why) => {
                eprintln!("rt3ctl: {why}");
                ExitCode::from(2)
            }
        },
        Command::Render(r) => render_cmd::run(r),
        Command::SaveInspect(s) => save_cmd::run(s),
        Command::SaveDiff(s) => save_diff::run(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_diff_parses_two_paths() {
        let args = [
            "save".to_string(),
            "diff".to_string(),
            "--path-a".to_string(),
            "first.gms".to_string(),
            "--path-b".to_string(),
            "second.gms".to_string(),
            "--json".to_string(),
        ];
        let Ok(Command::SaveDiff(diff)) = parse_args(&args) else {
            panic!("save diff arguments must parse");
        };
        assert_eq!(diff.left, PathBuf::from("first.gms"));
        assert_eq!(diff.right, PathBuf::from("second.gms"));
        assert!(diff.json);
    }

    #[test]
    fn png_option_does_not_consume_another_option_as_filename() {
        let args = [
            "map".to_string(),
            "terrain".to_string(),
            "California Island".to_string(),
            "--png".to_string(),
            "--all".to_string(),
        ];
        assert!(parse_args(&args).is_err());
        let explicit = [
            "map".to_string(),
            "terrain".to_string(),
            "California Island".to_string(),
            "--png".to_string(),
            "./--all".to_string(),
        ];
        let Ok(Command::MapTerrain(t)) = parse_args(&explicit) else {
            panic!("explicit option-looking filename must be accepted");
        };
        assert_eq!(t.png, Some(PathBuf::from("./--all")));
    }
}
