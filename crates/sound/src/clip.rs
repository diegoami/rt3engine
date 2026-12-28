//! Sounds as they are kept: samples, how many a second, and for one ear or for two.

/// A sound that was read, one or two channels of samples, one after the other in turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    samples: Vec<i16>,
    channels: usize,
    rate: u32,
}

/// Why a file is no sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread(pub &'static str);

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Unread {}

/// No sound of ours is slower or faster.
const RATES: std::ops::RangeInclusive<u32> = 1_000..=200_000;

impl Clip {
    /// One of these samples; `None` where the numbers cannot be.
    pub fn new(mut samples: Vec<i16>, channels: usize, rate: u32) -> Option<Clip> {
        if !(1..=2).contains(&channels) || !RATES.contains(&rate) {
            return None;
        }
        samples.truncate(samples.len() / channels * channels);
        samples.shrink_to_fit();
        (!samples.is_empty()).then_some(Clip {
            samples,
            channels,
            rate,
        })
    }

    /// How many moments it has.
    pub fn len(&self) -> usize {
        self.samples.len() / self.channels
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn seconds(&self) -> f64 {
        self.len() as f64 / f64::from(self.rate)
    }

    /// What the left and the right ear have at a moment, silence beyond the end.
    pub(crate) fn at(&self, moment: usize) -> [f32; 2] {
        let sample = |channel: usize| {
            let at = moment
                .checked_mul(self.channels)
                .and_then(|at| at.checked_add(channel));
            let sample = at.and_then(|at| self.samples.get(at)).copied();
            f32::from(sample.unwrap_or(0)) / 32_768.0
        };
        let left = sample(0);
        [left, if self.channels == 2 { sample(1) } else { left }]
    }

    /// Reads a WAV file of plain samples of 8 or 16 bits.
    pub fn wav(bytes: &[u8]) -> Result<Clip, Unread> {
        let word = |at: usize| Some(u16::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
        let long = |at: usize| Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
        if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
            return Err(Unread("no WAV file"));
        }
        let mut form = None;
        let mut at = 12;
        while let (Some(name), Some(size)) = (bytes.get(at..at + 4), long(at + 4)) {
            let (from, size) = (at + 8, size as usize);
            let all = || (word(from), word(from + 2), long(from + 4), word(from + 14));
            if name == b"fmt " {
                form = Some(all());
            }
            if name == b"data" {
                let Some((Some(1), Some(channels), Some(rate), Some(bits))) = form else {
                    return Err(Unread("no plain samples"));
                };
                // One that is cut off has what is there.
                let end = from.saturating_add(size).min(bytes.len());
                let data = &bytes[from..end];
                let samples = match bits {
                    8 => data
                        .iter()
                        .map(|one| (i16::from(*one) - 128) << 8)
                        .collect(),
                    16 => {
                        let two = data.as_chunks().0.iter();
                        two.map(|one| i16::from_le_bytes(*one)).collect()
                    }
                    _ => return Err(Unread("samples of another size")),
                };
                let made = Clip::new(samples, usize::from(channels), rate);
                return made.ok_or(Unread("an empty or a strange WAV file"));
            }
            // Each part begins at an even place.
            at = from.saturating_add(size).saturating_add(size % 2);
        }
        Err(Unread("a WAV file without samples"))
    }

    /// Reads an MP3 file. What cannot be read in it is left out.
    pub fn mp3(bytes: &[u8]) -> Result<Clip, Unread> {
        let mut decoder = nanomp3::Decoder::new();
        let mut frame = vec![0.0f32; nanomp3::MAX_SAMPLES_PER_FRAME];
        let (mut at, mut samples) = (0, Vec::new());
        let mut form: Option<(usize, u32)> = None;
        while let Some(rest) = bytes.get(at..).filter(|rest| !rest.is_empty()) {
            let (used, read) = decoder.decode(rest, &mut frame);
            at += used;
            match read {
                Ok(info) => {
                    let channels = usize::from(info.channels.num());
                    let is = (channels, info.sample_rate);
                    // A frame of another form is no part of the piece.
                    if *form.get_or_insert(is) == is {
                        let made = info.samples_produced * channels;
                        let made = frame.iter().take(made);
                        samples.extend(made.map(|one| (one.clamp(-1.0, 1.0) * 32_767.0) as i16));
                    }
                }
                Err(_) if used == 0 => break,
                Err(_) => {}
            }
        }
        let (channels, rate) = form.ok_or(Unread("no MP3 file"))?;
        Clip::new(samples, channels, rate).ok_or(Unread("an empty MP3 file"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV file with an odd part before its samples.
    fn wav(bits: u16, channels: u16, data: &[u8]) -> Vec<u8> {
        let mut file = b"RIFF\0\0\0\0WAVEfact\x03\0\0\0abc\0fmt \x10\0\0\0".to_vec();
        file.extend([1u16, channels].iter().flat_map(|one| one.to_le_bytes()));
        file.extend(22_050u32.to_le_bytes());
        file.extend((22_050 * u32::from(channels * bits / 8)).to_le_bytes());
        file.extend(
            [channels * bits / 8, bits]
                .iter()
                .flat_map(|one| one.to_le_bytes()),
        );
        file.extend(b"data");
        file.extend((data.len() as u32).to_le_bytes());
        file.extend(data);
        file
    }

    #[test]
    fn plain_samples_are_read_in_both_sizes() {
        let two = Clip::wav(&wav(16, 2, &[0, 64, 0, 192, 1, 0])).unwrap();
        assert_eq!((two.len(), two.channels(), two.rate()), (1, 2, 22_050));
        assert_eq!(two.at(0), [0.5, -0.5]);
        assert_eq!(two.at(1), [0.0, 0.0], "beyond its end");
        let one = Clip::wav(&wav(8, 1, &[128, 192, 0])).unwrap();
        assert_eq!([0, 1, 2].map(|at| one.at(at)[0]), [0.0, 0.5, -1.0]);
        assert_eq!(one.at(1)[1], 0.5, "one channel is for both ears");
    }

    #[test]
    fn what_is_no_sound_gives_a_reason() {
        for bytes in [
            &b""[..],
            b"RIFF",
            b"RIFF\0\0\0\0WAVE",
            b"RIFF\0\0\0\0WAVEdata\xff\xff\xff\xff",
        ] {
            assert!(Clip::wav(bytes).is_err(), "{bytes:?}");
        }
        assert!(Clip::wav(&wav(24, 1, &[0; 6])).is_err());
        assert!(Clip::wav(&wav(16, 1, &[])).is_err());
        assert!(Clip::mp3(b"").is_err());
        assert!(Clip::mp3(&[0x55; 5_000]).is_err());
        assert!(Clip::mp3(&[0xff; 5_000]).is_err());
    }
}
