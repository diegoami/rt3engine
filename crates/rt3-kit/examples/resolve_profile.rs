//! Says which profile a run would play and from what, or why it is refused
//! (`docs/evidence/profile-resolver-v1.md`). Reads files and writes nothing.
//!
//!     cargo run --release -p rt3-kit --example resolve_profile -- [--profile <id>] [--path <folder>]
//!     cargo run --release -p rt3-kit --example resolve_profile -- --inspect <folder>
//!
//! The first resolves as a run does: with no `--profile`, vanilla-105. The
//! second judges nothing and lists what a folder holds.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rt3_kit::profile::{Inspection, Request, Resolver};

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

fn run() -> Result<(), String> {
    let mut request = Request::default();
    let mut args = std::env::args().skip(1);
    while let Some(option) = args.next() {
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
    let found = found.map_err(|refusal| refusal.to_string())?;
    println!("{}", found.identity());
    println!("root from {}", found.source());
    println!("RT3.exe {:?}", found.executable());
    for part in found.altered() {
        println!("altered: {}", part.folder());
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}
