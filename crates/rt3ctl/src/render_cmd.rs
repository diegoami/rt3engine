//! `rt3ctl render` — draw a scenario offscreen with the integer CPU
//! rasteriser and print the frame hash (milestone 9 claim C4, slice 3).
//!
//! The frame is the same on every platform, so the printed hash is the one
//! the owner's native Windows host must reproduce
//! ([`docs/evidence/m9-windows-run.md`](../../../docs/evidence/m9-windows-run.md)).

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

/// Arguments of `rt3ctl render`.
pub struct Render {
    /// A scenario file; the committed C4 synthetic scenario when absent.
    pub scenario: Option<PathBuf>,
    /// Where to write the frame as a PNG (a viewing aid, not hashed).
    pub png: Option<PathBuf>,
}

/// Parses the arguments after `render`.
pub fn parse<'a, I>(mut args: I) -> Result<Render, String>
where
    I: Iterator<Item = &'a String>,
{
    let mut render = Render {
        scenario: None,
        png: None,
    };
    while let Some(arg) = args.next() {
        let slot = match arg.as_str() {
            "--scenario" => &mut render.scenario,
            "--png" => &mut render.png,
            other => return Err(format!("render: unknown argument {other}")),
        };
        let value = args
            .next()
            .filter(|value| !value.starts_with("--") && !value.is_empty())
            .ok_or_else(|| format!("render: {arg} needs a value"))?;
        if slot.replace(PathBuf::from(value)).is_some() {
            return Err(format!("render: {arg} given twice"));
        }
    }
    Ok(render)
}

/// Draws and reports to `out`: the scenario's name, the frame size and the
/// hash on a line of its own, `frame-hash <hex>`.
pub fn render_to(render: &Render, out: &mut impl Write) -> Result<(), String> {
    let (name, text) = match &render.scenario {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|error| format!("render: read {}: {error}", path.display()))?;
            (path.display().to_string(), text)
        }
        None => (
            "committed C4 synthetic scenario".to_string(),
            raster2d::C4_SCENARIO.to_string(),
        ),
    };
    let frame =
        raster2d::render_scenario_text(&text).map_err(|error| format!("render: {error}"))?;
    if let Some(path) = &render.png {
        std::fs::write(path, raster2d::png(&frame))
            .map_err(|error| format!("render: write {}: {error}", path.display()))?;
    }
    let report = format!(
        "scenario {name}\nframe {}x{}\nframe-hash {}\n",
        frame.width,
        frame.height,
        raster2d::frame_hash_hex(&frame)
    );
    out.write_all(report.as_bytes())
        .map_err(|error| format!("render: write report: {error}"))
}

/// Runs `render`.
pub fn run(render: Render) -> ExitCode {
    match render_to(&render, &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rt3ctl: {message}");
            ExitCode::from(1)
        }
    }
}
