//! What sounds at a time. The game has a [`Desk`]; the loudspeaker has the [`Mixer`] behind it,
//! which fills its buffer.
//!
//! The mixer never waits, asks for no memory and frees none: it has room for so many voices
//! from the first, looks into the desk's box only if that is open, and lays sounds that are
//! over back into it. The desk throws them away.

use std::sync::{Arc, Mutex};

use crate::Clip;

/// So many sounds at a time; a further one is not heard.
pub const VOICES: usize = 64;
/// So many orders wait for the mixer at the most.
const ORDERS: usize = 256;
/// Loudness changes over this many seconds, so that nothing clicks.
const GLIDE: f32 = 0.02;

/// A sound that was begun, by which it is told what to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Voice(u64);

/// How a sound is to be heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Play {
    /// How loud it is for the left and the right ear, 1 as it was recorded.
    pub loud: [f32; 2],
    /// How much faster it goes than it was recorded, and so how much higher it is.
    pub speed: f32,
    /// It begins again at its end.
    pub again: bool,
    /// It fades and waits where it is, until this is false again.
    pub waits: bool,
    /// It begins after so many seconds.
    pub after: f32,
}

impl Default for Play {
    fn default() -> Play {
        Play {
            loud: [1.0; 2],
            speed: 1.0,
            again: false,
            waits: false,
            after: 0.0,
        }
    }
}

impl Play {
    /// The same with numbers that a loudspeaker can have.
    fn sound(self) -> Play {
        let within = |value: f32, low: f32, high: f32| match value.is_finite() {
            true => value.clamp(low, high),
            false => low,
        };
        Play {
            loud: self.loud.map(|loud| within(loud, 0.0, 4.0)),
            speed: within(self.speed, 0.05, 16.0),
            again: self.again,
            waits: self.waits,
            after: within(self.after, 0.0, 60.0),
        }
    }
}

enum Order {
    Begin(Voice, Arc<Clip>, Play),
    Change(Voice, Play),
    /// Over so many seconds.
    End(Voice, f32),
    /// All of them are held, or go on.
    Hold(bool),
}

/// What desk and mixer have in common.
struct Tray {
    orders: Vec<Order>,
    /// Sounds that are over.
    over: Vec<(Voice, Arc<Clip>)>,
}

/// The game's side.
pub struct Desk {
    common: Arc<Mutex<Tray>>,
    next: u64,
    /// Those that were begun and are not known to be over.
    sounding: Vec<Voice>,
}

struct Sounding {
    voice: Voice,
    clip: Arc<Clip>,
    play: Play,
    /// Which moment of the sound is next, and how loud it is now.
    at: f64,
    /// How many seconds it is until it begins.
    until: f64,
    loud: [f32; 2],
    /// By how much that changes in a second.
    glide: f32,
    /// It fades and is over then.
    ends: bool,
}

/// The loudspeaker's side.
pub struct Mixer {
    common: Arc<Mutex<Tray>>,
    voices: Vec<Sounding>,
    held: bool,
}

/// A desk and the mixer behind it.
pub fn pair() -> (Desk, Mixer) {
    let common = Arc::new(Mutex::new(Tray {
        orders: Vec::with_capacity(ORDERS),
        over: Vec::with_capacity(VOICES + ORDERS),
    }));
    let desk = Desk {
        common: Arc::clone(&common),
        next: 0,
        sounding: Vec::new(),
    };
    let mixer = Mixer {
        common,
        voices: Vec::with_capacity(VOICES),
        held: false,
    };
    (desk, mixer)
}

impl Desk {
    /// Gives an order, if there is room for one.
    fn order(&mut self, order: Order) -> bool {
        // The mixer cannot panic with the box open; if it could, the box is still whole.
        let mut common = self
            .common
            .lock()
            .unwrap_or_else(|broken| broken.into_inner());
        let room = common.orders.len() < ORDERS;
        if room {
            common.orders.push(order);
        }
        room
    }

    /// Begins a sound. `None` where too much waits already, as without a loudspeaker.
    pub fn begin(&mut self, clip: &Arc<Clip>, play: Play) -> Option<Voice> {
        self.next += 1;
        let voice = Voice(self.next);
        let begun = self.order(Order::Begin(voice, Arc::clone(clip), play.sound()));
        begun.then(|| {
            self.sounding.push(voice);
            voice
        })
    }

    pub fn change(&mut self, voice: Voice, play: Play) {
        self.order(Order::Change(voice, play.sound()));
    }

    /// Lets a sound fade away, quickly.
    pub fn end(&mut self, voice: Voice) {
        self.fade(voice, GLIDE);
    }

    /// Lets a sound fade away over so many seconds.
    pub fn fade(&mut self, voice: Voice, seconds: f32) {
        self.order(Order::End(voice, seconds.max(GLIDE)));
    }

    /// Holds all that sounds where it is, or lets it go on.
    pub fn hold(&mut self, held: bool) {
        self.order(Order::Hold(held));
    }

    /// Clears away what is over. To be called now and then.
    pub fn tidy(&mut self) {
        let mut over = Vec::with_capacity(VOICES + ORDERS);
        {
            let mut common = self
                .common
                .lock()
                .unwrap_or_else(|broken| broken.into_inner());
            std::mem::swap(&mut common.over, &mut over);
        }
        self.sounding
            .retain(|voice| !over.iter().any(|(gone, _)| gone == voice));
    }

    /// Whether a sound is not over, as far as was heard by the last [`Desk::tidy`].
    pub fn sounds(&self, voice: Voice) -> bool {
        self.sounding.contains(&voice)
    }
}

impl Mixer {
    /// Takes the orders that wait, if the box is open just now.
    fn take(&mut self) {
        let Ok(mut common) = self.common.try_lock() else {
            return;
        };
        let common = &mut *common;
        // Those that are over leave; there is always room, or they stay for the next time.
        let mut at = 0;
        while at < self.voices.len() {
            let room = common.over.len() < common.over.capacity();
            if room && self.voices[at].is_over() {
                let gone = self.voices.swap_remove(at);
                common.over.push((gone.voice, gone.clip));
            } else {
                at += 1;
            }
        }
        // With no room for what an order gives back all wait.
        if common.over.len() + common.orders.len() > common.over.capacity() {
            return;
        }
        for order in common.orders.drain(..) {
            match order {
                Order::Begin(voice, clip, play) if self.voices.len() < VOICES => {
                    self.voices.push(Sounding {
                        voice,
                        clip,
                        play,
                        at: 0.0,
                        until: f64::from(play.after),
                        loud: if play.waits { [0.0; 2] } else { play.loud },
                        glide: 1.0 / GLIDE,
                        ends: false,
                    });
                }
                Order::Begin(voice, clip, _) => common.over.push((voice, clip)),
                Order::Change(voice, play) => {
                    let one = self.voices.iter_mut().find(|one| one.voice == voice);
                    if let Some(one) = one.filter(|one| !one.ends) {
                        one.play = play;
                    }
                }
                Order::End(voice, seconds) => {
                    let one = self.voices.iter_mut().find(|one| one.voice == voice);
                    if let Some(one) = one {
                        one.ends = true;
                        one.glide = one.loud[0].max(one.loud[1]).max(0.001) / seconds;
                        one.play.loud = [0.0; 2];
                    }
                }
                Order::Hold(held) => self.held = held,
            }
        }
    }

    /// Fills a buffer of so many samples a second, with so many of them to a moment: the
    /// first two are left and right, others silent; with one it has both.
    pub fn fill(&mut self, out: &mut [f32], rate: u32, channels: usize) {
        self.take();
        out.fill(0.0);
        if self.held || channels == 0 || rate == 0 {
            return;
        }
        for voice in &mut self.voices {
            voice.add_to(out, rate, channels);
        }
        for sample in out {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
}

impl Sounding {
    fn is_over(&self) -> bool {
        let silent = self.ends && self.loud == [0.0; 2];
        silent || !self.play.again && self.at >= self.clip.len() as f64
    }

    fn add_to(&mut self, out: &mut [f32], rate: u32, channels: usize) {
        let glide = self.glide / rate as f32;
        let length = self.clip.len() as f64;
        let step = f64::from(self.clip.rate()) * f64::from(self.play.speed) / f64::from(rate);
        let waits = self.play.waits && !self.ends;
        for moment in out.chunks_exact_mut(channels) {
            if self.is_over() || waits && self.loud == [0.0; 2] {
                return;
            }
            if self.until > 0.0 {
                self.until -= 1.0 / f64::from(rate);
                continue;
            }
            let (whole, part) = (self.at as usize, self.at.fract() as f32);
            let now = self.clip.at(whole);
            let mut next = self.clip.at(whole + 1);
            if self.play.again && whole + 1 >= self.clip.len() {
                next = self.clip.at(0);
            }
            let mut heard = [0.0; 2];
            for ear in 0..2 {
                let wanted = if waits { 0.0 } else { self.play.loud[ear] };
                let far = wanted - self.loud[ear];
                self.loud[ear] += far.clamp(-glide, glide);
                heard[ear] = (now[ear] + (next[ear] - now[ear]) * part) * self.loud[ear];
            }
            match moment {
                [both] => *both += (heard[0] + heard[1]) / 2.0,
                [left, right, ..] => {
                    *left += heard[0];
                    *right += heard[1];
                }
                [] => {}
            }
            self.at += step;
            if self.play.again && self.at >= length {
                self.at %= length;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;

    fn clip(samples: &[i16]) -> Arc<Clip> {
        Arc::new(Clip::new(samples.to_vec(), 1, RATE).unwrap())
    }

    fn heard(mixer: &mut Mixer, moments: usize) -> Vec<f32> {
        let mut out = vec![9.0; moments * 2];
        mixer.fill(&mut out, RATE, 2);
        out.chunks(2).map(|two| two[0]).collect()
    }

    #[test]
    fn sounds_are_added_and_end_by_themselves() {
        let (mut desk, mut mixer) = pair();
        let one = clip(&[8_192; 4]);
        let first = desk.begin(&one, Play::default()).unwrap();
        let quiet = Play {
            loud: [0.5, 0.0],
            ..Play::default()
        };
        desk.begin(&clip(&[8_192; 2]), quiet).unwrap();
        assert_eq!(heard(&mut mixer, 6), [0.375, 0.375, 0.25, 0.25, 0.0, 0.0]);
        desk.tidy();
        assert!(desk.sounds(first), "the mixer says so at its next turn");
        heard(&mut mixer, 1);
        desk.tidy();
        assert!(!desk.sounds(first));
        assert_eq!(Arc::strong_count(&one), 1, "it was given back");
    }

    #[test]
    fn a_sound_goes_round_faster_and_fades_when_it_is_ended() {
        let (mut desk, mut mixer) = pair();
        let ramp: Vec<i16> = (0..8).map(|at| at * 1_024).collect();
        let round = Play {
            again: true,
            speed: 2.0,
            ..Play::default()
        };
        let voice = desk.begin(&clip(&ramp), round).unwrap();
        let every_second = [0, 2, 4, 6, 0, 2].map(|at| f32::from(at * 1_024i16) / 32_768.0);
        assert_eq!(heard(&mut mixer, 6), every_second);
        desk.end(voice);
        heard(&mut mixer, 30);
        assert_eq!(heard(&mut mixer, 2), [0.0; 2]);
        desk.tidy();
        assert!(!desk.sounds(voice));
    }

    #[test]
    fn one_sound_waits_while_others_go_on() {
        let (mut desk, mut mixer) = pair();
        let ramp: Vec<i16> = (0..200).map(|at| at * 100).collect();
        let voice = desk.begin(&clip(&ramp), Play::default()).unwrap();
        heard(&mut mixer, 10);
        let waits = Play {
            waits: true,
            ..Play::default()
        };
        desk.change(voice, waits);
        // It fades over the next twentieth of a second, and stands from there on.
        heard(&mut mixer, 40);
        assert_eq!(heard(&mut mixer, 500), vec![0.0; 500]);
        desk.change(voice, Play::default());
        let on = heard(&mut mixer, 60);
        let there = on[40] * 32_768.0 / 100.0;
        assert!((60.0..75.0).contains(&there), "{there}");
    }

    #[test]
    fn a_sound_can_begin_later() {
        let (mut desk, mut mixer) = pair();
        let later = Play {
            after: 0.0025,
            ..Play::default()
        };
        desk.begin(&clip(&[8_192; 2]), later);
        assert_eq!(heard(&mut mixer, 6), [0.0, 0.0, 0.0, 0.25, 0.25, 0.0]);
    }

    #[test]
    fn a_long_fade_takes_its_time() {
        let (mut desk, mut mixer) = pair();
        let quiet = Play {
            loud: [0.5; 2],
            ..Play::default()
        };
        let voice = desk.begin(&clip(&[16_384; 9_000]), quiet).unwrap();
        assert_eq!(heard(&mut mixer, 1), [0.25]);
        desk.fade(voice, 2.0);
        let fades = heard(&mut mixer, 2_100);
        assert!((fades[1_000] - 0.125).abs() < 0.001, "half way");
        assert!(fades[1_900] > 0.0 && fades[2_050] == 0.0);
    }

    #[test]
    fn what_is_held_goes_on_where_it_was() {
        let (mut desk, mut mixer) = pair();
        desk.begin(&clip(&[1_024, 2_048, 3_072, 4_096]), Play::default());
        assert_eq!(heard(&mut mixer, 1), [1_024.0 / 32_768.0]);
        desk.hold(true);
        assert_eq!(heard(&mut mixer, 3), [0.0; 3]);
        desk.hold(false);
        assert_eq!(heard(&mut mixer, 1), [2_048.0 / 32_768.0]);
    }

    /// Loud together is as loud as can be and no louder; and a loudspeaker has one, two or
    /// more channels, and another rate.
    #[test]
    fn any_buffer_is_filled() {
        for channels in [0, 1, 2, 6] {
            for rate in [0, 500, 1_000, 48_000] {
                let (mut desk, mut mixer) = pair();
                for _ in 0..5 {
                    desk.begin(&clip(&[30_000; 100]), Play::default());
                }
                let mut out = vec![9.0; 61];
                mixer.fill(&mut out, rate, channels);
                assert!(out.iter().all(|one| (0.0..=1.0).contains(one)));
                let sounds = channels > 0 && rate > 0;
                assert_eq!(out[0], if sounds { 1.0 } else { 0.0 });
                if channels == 6 {
                    assert_eq!(out[2..6], [0.0; 4]);
                }
            }
        }
    }

    /// Without a loudspeaker orders are not taken, and nothing grows.
    #[test]
    fn too_much_at_a_time_is_left_out() {
        let (mut desk, mut mixer) = pair();
        let one = clip(&[1; 1_000]);
        let begun = (0..1_000).filter_map(|_| desk.begin(&one, Play::default()));
        assert_eq!(begun.count(), ORDERS);
        heard(&mut mixer, 1);
        assert_eq!(mixer.voices.len(), VOICES);
        desk.tidy();
        assert_eq!(desk.sounding.len(), VOICES);
        let room = (
            mixer.voices.capacity(),
            mixer.common.lock().unwrap().orders.capacity(),
        );
        assert_eq!(room, (VOICES, ORDERS), "no more memory was asked for");
    }

    /// The box is open just now on the other side: what sounds goes on.
    #[test]
    fn the_mixer_does_not_wait_for_the_desk() {
        let (mut desk, mut mixer) = pair();
        desk.begin(&clip(&[8_192; 9]), Play::default());
        assert_eq!(heard(&mut mixer, 1), [0.25]);
        let common = Arc::clone(&desk.common);
        let _open = common.lock().unwrap();
        assert_eq!(heard(&mut mixer, 2), [0.25; 2]);
    }

    #[test]
    fn numbers_that_are_none_do_no_harm() {
        let (mut desk, mut mixer) = pair();
        let odd = Play {
            loud: [f32::NAN, f32::INFINITY],
            speed: f32::NAN,
            again: true,
            waits: false,
            after: f32::NAN,
        };
        desk.begin(&clip(&[1, 2]), odd);
        assert!(heard(&mut mixer, 50).iter().all(|one| one.is_finite()));
    }
}
