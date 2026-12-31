//! `rt3ctl render` — draw a scenario offscreen with an integer CPU
//! rasteriser and print the frame hash (milestone 9 claim C4, slice 3;
//! the 3D view in milestone 10 claim C1).
//!
//! The frame is the same on every platform, so the printed hash is the one
//! the owner's native Windows host must reproduce
//! ([`docs/evidence/m9-windows-run.md`](../../../docs/evidence/m9-windows-run.md)).
//! `--3d` draws through the orthographic camera of `raster3d` instead, at
//! its isometric preset unless `--yaw` and `--pitch` name steps.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

/// Arguments of `rt3ctl render`.
pub struct Render {
    /// A scenario file; the committed C4 synthetic scenario when absent.
    pub scenario: Option<PathBuf>,
    /// Where to write the frame as a PNG (a viewing aid, not hashed).
    pub png: Option<PathBuf>,
    /// Draw in 3D through the orthographic camera.
    pub three_d: bool,
    /// The camera's yaw step (of 32) in 3D; the isometric preset by default.
    pub yaw: Option<u8>,
    /// The camera's pitch preset index (of 5) in 3D.
    pub pitch: Option<u8>,
}

/// Parses the arguments after `render`.
pub fn parse<'a, I>(mut args: I) -> Result<Render, String>
where
    I: Iterator<Item = &'a String>,
{
    let mut render = Render {
        scenario: None,
        png: None,
        three_d: false,
        yaw: None,
        pitch: None,
    };
    while let Some(arg) = args.next() {
        let arg = arg.as_str();
        if arg == "--3d" {
            if render.three_d {
                return Err("render: --3d given twice".to_string());
            }
            render.three_d = true;
        } else if arg == "--yaw" || arg == "--pitch" {
            let step = next_value(arg, &mut args)?
                .parse::<u8>()
                .map_err(|_| format!("render: {arg} needs a step number"))?;
            let top = if arg == "--yaw" {
                raster3d::YAW_STEPS - 1
            } else {
                u8::try_from(raster3d::PITCH_DEGREES.len()).unwrap_or(u8::MAX) - 1
            };
            if step > top {
                return Err(format!("render: {arg} is a step of 0 to {top}"));
            }
            let slot = if arg == "--yaw" {
                &mut render.yaw
            } else {
                &mut render.pitch
            };
            if slot.replace(step).is_some() {
                return Err(format!("render: {arg} given twice"));
            }
        } else if arg == "--scenario" || arg == "--png" {
            let slot = if arg == "--scenario" {
                &mut render.scenario
            } else {
                &mut render.png
            };
            if slot
                .replace(PathBuf::from(next_value(arg, &mut args)?))
                .is_some()
            {
                return Err(format!("render: {arg} given twice"));
            }
        } else {
            return Err(format!("render: unknown argument {arg}"));
        }
    }
    if (render.yaw.is_some() || render.pitch.is_some()) && !render.three_d {
        return Err("render: --yaw and --pitch need --3d".to_string());
    }
    Ok(render)
}

fn next_value<'a, I>(arg: &str, args: &mut I) -> Result<String, String>
where
    I: Iterator<Item = &'a String>,
{
    args.next()
        .filter(|value| !value.starts_with("--") && !value.is_empty())
        .map(|value| value.to_string())
        .ok_or_else(|| format!("render: {arg} needs a value"))
}

/// Draws and reports to `out`: the scenario's name, the frame size, the
/// hash on a line of its own, `frame-hash <hex>`, and in 3D the camera's
/// steps on a `view` line before it. The 2D report is as milestone 9
/// recorded it.
pub fn render_to(render: &Render, out: &mut impl Write) -> Result<(), String> {
    if let Some(path) = &render.png {
        crate::durable::refuse_file_in_an_installation(None, path)
            .map_err(|error| format!("render: {error}"))?;
    }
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
    let (frame, hash, view) = if render.three_d {
        let (yaw, pitch) = (
            render.yaw.unwrap_or(raster3d::DEFAULT_YAW),
            render.pitch.unwrap_or(raster3d::DEFAULT_PITCH),
        );
        let frame = raster3d::render_scenario_text(&text, Some(yaw), Some(pitch))
            .map_err(|error| format!("render: {error}"))?;
        let hash = raster3d::frame_hash_hex(&frame);
        (frame, hash, format!("view 3d yaw {yaw} pitch {pitch}\n"))
    } else {
        let frame =
            raster2d::render_scenario_text(&text).map_err(|error| format!("render: {error}"))?;
        let hash = raster2d::frame_hash_hex(&frame);
        (frame, hash, String::new())
    };
    if let Some(path) = &render.png {
        std::fs::write(path, raster2d::png(&frame))
            .map_err(|error| format!("render: write {}: {error}", path.display()))?;
    }
    let report = format!(
        "scenario {name}\nframe {}x{}\n{view}frame-hash {hash}\n",
        frame.width, frame.height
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn the_3d_flags_are_optional_and_checked() {
        let plain = parse(args(&[]).iter()).expect("parses");
        assert!(plain.scenario.is_none() && !plain.three_d && plain.yaw.is_none());
        let three_d = parse(args(&["--3d", "--yaw", "7", "--pitch", "4"]).iter()).expect("parses");
        assert!(three_d.three_d);
        assert_eq!((three_d.yaw, three_d.pitch), (Some(7), Some(4)));
        assert!(render_to(&three_d, &mut Vec::new()).is_ok());
        assert!(parse(args(&["--3d", "--3d"]).iter()).is_err());
        assert!(parse(args(&["--yaw", "32", "--3d"]).iter()).is_err());
        assert!(parse(args(&["--3d", "--pitch", "5"]).iter()).is_err());
        assert!(parse(args(&["--3d", "--yaw", "x"]).iter()).is_err());
        assert!(parse(args(&["--3d", "--yaw", "1", "--yaw", "2"]).iter()).is_err());
        assert!(
            parse(args(&["--yaw", "1"]).iter()).is_err(),
            "a step without --3d"
        );
    }
}
