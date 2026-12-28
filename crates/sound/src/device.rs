//! The loudspeaker, where the program was built with one: always on Windows, and on Linux
//! with the feature `device`. A thread of its own opens it, sees whether it is lost or another
//! one has become the usual one, and then opens that. The game goes on through all of it.

use std::sync::{Arc, Mutex};

use crate::mix::Mixer;

/// What there is to be heard with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Opening,
    /// It plays, on the one of this name.
    Plays(String),
    /// All is silent, and why.
    Silent(String),
}

/// Whether this program can have a loudspeaker at all.
pub const BUILT: bool = cfg!(any(windows, feature = "device"));

/// How to have one, where it was built without.
pub const HOW: &str = "This program was built without sound. On Linux build it with \
     `--features device`, which needs the package libasound2-dev";

/// Keeps a loudspeaker open for a mixer, until it is dropped.
pub struct Loudspeaker {
    status: Arc<Mutex<Status>>,
    /// The thread ends when this is gone.
    #[cfg(any(windows, feature = "device"))]
    _here: std::sync::mpsc::Sender<()>,
}

impl Loudspeaker {
    pub fn status(&self) -> Status {
        let status = self.status.lock();
        status.unwrap_or_else(|broken| broken.into_inner()).clone()
    }

    #[cfg(not(any(windows, feature = "device")))]
    pub fn open(_: Mixer) -> Loudspeaker {
        Loudspeaker {
            status: Arc::new(Mutex::new(Status::Silent(HOW.to_string()))),
        }
    }

    #[cfg(any(windows, feature = "device"))]
    pub fn open(mixer: Mixer) -> Loudspeaker {
        let status = Arc::new(Mutex::new(Status::Opening));
        let (here, gone) = std::sync::mpsc::channel();
        let told = Arc::clone(&status);
        let made = std::thread::Builder::new()
            .name("loudspeaker".to_string())
            .spawn(move || opened::keep(mixer, &gone, &told));
        if let Err(why) = made {
            opened::tell(&status, Status::Silent(why.to_string()));
        }
        Loudspeaker {
            status,
            _here: here,
        }
    }
}

#[cfg(any(windows, feature = "device"))]
mod opened {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};

    use super::Status;
    use crate::mix::Mixer;

    /// So often it is seen whether the loudspeaker is still the one to use.
    const LOOK: Duration = Duration::from_secs(2);

    pub fn tell(status: &Mutex<Status>, is: Status) {
        *status.lock().unwrap_or_else(|broken| broken.into_inner()) = is;
    }

    fn usual() -> Option<(cpal::Device, String)> {
        let device = cpal::default_host().default_output_device()?;
        let name = device.to_string();
        Some((device, name))
    }

    pub fn keep(mixer: Mixer, gone: &Receiver<()>, status: &Mutex<Status>) {
        // Whichever stream plays has it; never two at a time.
        let mixer = Arc::new(Mutex::new(mixer));
        let mut plays: Option<(cpal::Stream, String, Arc<AtomicBool>)> = None;
        loop {
            let now = usual();
            let name = now.as_ref().map(|(_, name)| name);
            let good = plays.as_ref().is_some_and(|(_, known, lost)| {
                Some(known) == name && !lost.load(Ordering::Relaxed)
            });
            if !good {
                // The old one is closed before the new one opens.
                drop(plays.take());
                let made = match now {
                    None => Err("There is no loudspeaker".to_string()),
                    Some((device, name)) => {
                        let lost = Arc::new(AtomicBool::new(false));
                        let made = stream(&device, &mixer, &lost);
                        made.map(|stream| (stream, name, lost))
                    }
                };
                match made {
                    Ok(one) => {
                        tell(status, Status::Plays(one.1.clone()));
                        plays = Some(one);
                    }
                    Err(why) => tell(status, Status::Silent(why)),
                }
            }
            if gone.recv_timeout(LOOK) != Err(RecvTimeoutError::Timeout) {
                return;
            }
        }
    }

    fn stream(
        device: &cpal::Device,
        mixer: &Arc<Mutex<Mixer>>,
        lost: &Arc<AtomicBool>,
    ) -> Result<cpal::Stream, String> {
        let form = device
            .default_output_config()
            .map_err(|why| format!("The loudspeaker cannot be used: {why}"))?;
        let stream = match form.sample_format() {
            SampleFormat::F32 => of::<f32>(device, form.config(), mixer, lost),
            SampleFormat::I16 => of::<i16>(device, form.config(), mixer, lost),
            SampleFormat::I32 => of::<i32>(device, form.config(), mixer, lost),
            SampleFormat::U16 => of::<u16>(device, form.config(), mixer, lost),
            other => return Err(format!("The loudspeaker wants {other}, which is not known")),
        }?;
        stream
            .play()
            .map_err(|why| format!("The loudspeaker does not begin: {why}"))?;
        Ok(stream)
    }

    fn of<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        form: cpal::StreamConfig,
        mixer: &Arc<Mutex<Mixer>>,
        lost: &Arc<AtomicBool>,
    ) -> Result<cpal::Stream, String> {
        /// So many samples are mixed at a time.
        const PART: usize = 1_024;
        let (rate, channels) = (form.sample_rate, usize::from(form.channels));
        let (mixer, lost) = (Arc::clone(mixer), Arc::clone(lost));
        let mut part = [0.0f32; PART];
        // Whole moments alone.
        let whole = (PART / channels.max(1)).max(1) * channels.max(1);
        let fill = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
            // Only this stream has it; if not, this part is silent.
            let mut mixer = mixer.try_lock().ok();
            for some in out.chunks_mut(whole.min(PART)) {
                let part = &mut part[..some.len()];
                match &mut mixer {
                    Some(mixer) => mixer.fill(part, rate, channels),
                    None => part.fill(0.0),
                }
                for (to, from) in some.iter_mut().zip(part) {
                    *to = T::from_sample(*from);
                }
            }
        };
        // One that was late once, or gets no better turn from the system, plays on.
        let failed = move |why: cpal::Error| {
            use cpal::ErrorKind::{RealtimeDenied, Xrun};
            if !matches!(why.kind(), RealtimeDenied | Xrun) {
                lost.store(true, Ordering::Relaxed);
            }
        };
        device
            .build_output_stream(form, fill, failed, None)
            .map_err(|why| format!("The loudspeaker does not open: {why}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a device or without, opening one never fails, and says how it stands.
    #[test]
    fn a_machine_without_a_loudspeaker_says_so() {
        let (_desk, mixer) = crate::mix::pair();
        let speaker = Loudspeaker::open(mixer);
        if !BUILT {
            assert_eq!(speaker.status(), Status::Silent(HOW.to_string()));
        }
    }
}
