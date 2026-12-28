//! Plays a sound file, to hear whether the loudspeaker works.
//!
//! ```sh
//! cargo run --release -p sound --features device --example hear -- <file.mp3 | file.wav> [seconds]
//! ```

use std::sync::Arc;
use std::time::{Duration, Instant};

use sound::device::Loudspeaker;
use sound::{mix, Clip, Play};

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let file = args.next().ok_or("hear <file.mp3 | file.wav> [seconds]")?;
    let seconds = args.next().map_or(Ok(10.0), |text| text.parse::<f32>());
    let seconds = seconds.map_err(|why| why.to_string())?;
    let bytes = std::fs::read(&file).map_err(|why| format!("{file}: {why}"))?;
    let clip = Clip::wav(&bytes).or_else(|_| Clip::mp3(&bytes));
    let clip = Arc::new(clip.map_err(|why| format!("{file}: {why}"))?);
    let (mut desk, mixer) = mix::pair();
    let speaker = Loudspeaker::open(mixer);
    let voice = desk.begin(&clip, Play::default()).ok_or("no room")?;
    let (begun, mut said) = (Instant::now(), None);
    while begun.elapsed().as_secs_f32() < seconds {
        std::thread::sleep(Duration::from_millis(50));
        desk.tidy();
        let status = Some(speaker.status());
        if said != status {
            println!("{:.1} s: {status:?}", begun.elapsed().as_secs_f32());
            said = status;
        }
        if !desk.sounds(voice) {
            break;
        }
    }
    Ok(())
}
