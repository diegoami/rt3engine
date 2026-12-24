//! Says which profile a run would play and from what, or why it is refused
//! (`docs/evidence/profile-resolver-v1.md`). Reads files and writes nothing.
//!
//!     cargo run --release -p rt3-kit --example resolve_profile -- [--profile <id>] [--path <folder>] [--json]
//!     cargo run --release -p rt3-kit --example resolve_profile -- --inspect <folder>
//!
//! The first resolves as a run does: with no `--profile`, vanilla-105. The
//! second judges nothing and lists what a folder holds. `--json` prints one
//! object in place of the prose, for a program that calls this (the research
//! launcher, `tools/oracle/profiles.py`); a refusal is then an object on
//! standard output too, `{"refused": "…"}`, and the exit status is 1.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rt3_kit::profile::{Executable, Inspection, Installation, Request, Resolver};

fn list(held: &Inspection) {
    println!("fingerprint {}", held.content().fingerprint());
    println!("RT3.exe {:?}", held.executable());
    for part in held.content().parts() {
        let of = held.recorded_for(part.part()).iter().map(|p| p.id());
        let of = of.collect::<Vec<_>>().join(", ");
        let of = if of.is_empty() {
            "nothing recorded"
        } else {
            &of
        };
        let (folder, files) = (part.part().folder(), part.files());
        println!("{folder}: {files} files {} ({of})", part.sha256());
    }
}

/// One JSON object of names and string values, each value escaped. No path
/// goes in: where the root came from is named, never where it lies.
fn json(fields: &[(&str, &str)]) -> String {
    let escape = |value: &str| {
        let mut out = String::new();
        for character in value.chars() {
            match character {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out
    };
    let fields: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("\"{}\":\"{}\"", escape(name), escape(value)))
        .collect();
    format!("{{{}}}", fields.join(","))
}

fn describe(found: &Installation) -> String {
    let (state, rules, digest): (&str, String, String) = match found.executable() {
        Executable::Absent => ("absent", String::new(), String::new()),
        Executable::Recorded(rules, digest) => {
            ("recorded", rules.id().to_string(), digest.to_string())
        }
        Executable::Unrecorded(digest) => ("unrecorded", String::new(), digest.to_string()),
    };
    let identity = found.identity();
    let altered: Vec<&str> = found.altered().iter().map(|part| part.folder()).collect();
    json(&[
        ("profile", identity.profile().id()),
        ("rules", identity.rules().id()),
        ("fingerprint", &identity.fingerprint().to_string()),
        (
            "content",
            if altered.is_empty() {
                "recorded"
            } else {
                "altered"
            },
        ),
        ("altered", &altered.join(", ")),
        ("root_from", &found.source().to_string()),
        ("executable", state),
        ("executable_rules", &rules),
        ("executable_sha256", &digest),
    ])
}

fn run() -> Result<(), String> {
    let mut request = Request::default();
    let mut json_output = false;
    let mut args = std::env::args().skip(1);
    while let Some(option) = args.next() {
        if option == "--json" {
            json_output = true;
            continue;
        }
        let value = args.next().ok_or(format!("{option} needs a value"))?;
        match option.as_str() {
            "--profile" => request.profile = Some(value.parse().map_err(|e| format!("{e}"))?),
            "--path" => request.path = Some(PathBuf::from(value)),
            "--inspect" => {
                let held = Resolver::default().inspect(Path::new(&value));
                list(&held.map_err(|problem| format!("{problem:?}"))?);
                return Ok(());
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    let found = Resolver::default().resolve(&request, |name| std::env::var_os(name));
    match found {
        Ok(found) if json_output => println!("{}", describe(&found)),
        Ok(found) => {
            println!("{}", found.identity());
            println!("root from {}", found.source());
            println!("RT3.exe {:?}", found.executable());
            for part in found.altered() {
                println!("altered: {}", part.folder());
            }
        }
        Err(refusal) if json_output => {
            println!("{}", json(&[("refused", &refusal.to_string())]));
            return Err(String::new());
        }
        Err(refusal) => return Err(refusal.to_string()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            if !message.is_empty() {
                eprintln!("{message}");
            }
            ExitCode::from(1)
        }
    }
}
