//! The live clock of a session in a window: real time into session ticks,
//! and the pause the player controls. It has no clock of its own: the
//! window tells it the time in milliseconds.

/// How fast the clock runs: the original's five speeds by name. The factors
/// are declared.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Speed {
    VerySlow,
    Slow,
    #[default]
    Normal,
    Fast,
    VeryFast,
}

impl Speed {
    /// How long a tick lasts at this speed, of `normal` milliseconds.
    fn tick(self, normal: u64) -> u64 {
        match self {
            Speed::VerySlow => normal * 4,
            Speed::Slow => normal * 2,
            Speed::Normal => normal,
            Speed::Fast => (normal / 4).max(1),
            Speed::VeryFast => (normal / 16).max(1),
        }
    }

    /// What the window says when the clock starts to run at this speed.
    pub fn words(self) -> &'static str {
        match self {
            Speed::VerySlow => "Running very slowly",
            Speed::Slow => "Running slowly",
            Speed::Normal => "Running",
            Speed::Fast => "Running fast",
            Speed::VeryFast => "Running very fast",
        }
    }
}

/// A clock whose tick lasts `tick_ms` milliseconds, running or paused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionClock {
    tick_ms: u64,
    last_tick_ms: u64,
    paused: bool,
    speed: Speed,
    /// How far between two ticks the clock was when it was last set, from 0 to
    /// 1000: what is drawn in between goes on from there, though the tick then
    /// begins again.
    from: u32,
}

/// The whole way from one tick to the next in [`SessionClock`]'s counting.
const WHOLE: u32 = 1_000;

impl SessionClock {
    /// A clock over a session that is stepped by a tick every `tick_ms`
    /// milliseconds. The first tick is due one whole tick after the first
    /// [`SessionClock::due`].
    pub fn new(tick_ms: u64, paused: bool) -> SessionClock {
        SessionClock {
            tick_ms,
            last_tick_ms: 0,
            paused,
            speed: Speed::Normal,
            // Nothing has moved yet.
            from: WHOLE,
        }
    }

    /// How far the clock is on its way from the last tick to the next, from 0 to
    /// 1, as of `now_ms`. It never goes back but at a tick, and stands still
    /// while the clock is paused.
    pub fn between(&self, now_ms: u64) -> f64 {
        let from = f64::from(self.from) / f64::from(WHOLE);
        if self.paused {
            return from;
        }
        let tick = self.speed.tick(self.tick_ms) as f64;
        let part = (now_ms.saturating_sub(self.last_tick_ms) as f64 / tick).min(1.0);
        from + (1.0 - from) * part
    }

    /// Keeps the way made since the last tick when the count begins again.
    fn hold(&mut self, now_ms: u64) {
        self.from = (self.between(now_ms) * f64::from(WHOLE)).ceil() as u32;
        self.last_tick_ms = now_ms;
    }

    /// Whether the clock is paused.
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Pauses or resumes the clock as of `now_ms`. A change counts time
    /// from `now_ms`: the first tick after a resume is due one whole tick
    /// after it, and the part of a tick already waited is dropped.
    pub fn set_paused(&mut self, paused: bool, now_ms: u64) {
        if self.paused != paused {
            self.hold(now_ms);
            self.paused = paused;
        }
    }

    pub fn speed(&self) -> Speed {
        self.speed
    }

    /// Runs the clock at `speed` as of `now_ms`. A change counts time from
    /// `now_ms`, as [`SessionClock::set_paused`] does.
    pub fn run(&mut self, speed: Speed, now_ms: u64) {
        if self.speed != speed {
            self.hold(now_ms);
            self.speed = speed;
        }
        self.set_paused(false, now_ms);
    }

    /// Pauses a running clock and resumes a paused one, as of `now_ms`.
    pub fn toggle(&mut self, now_ms: u64) {
        self.set_paused(!self.paused, now_ms);
    }

    /// The ticks due at `now_ms`: none while the clock is paused, and the
    /// rest of a tick is carried.
    pub fn due(&mut self, now_ms: u64) -> u64 {
        if self.paused {
            self.last_tick_ms = now_ms;
            return 0;
        }
        let tick = self.speed.tick(self.tick_ms);
        let due = now_ms.saturating_sub(self.last_tick_ms) / tick;
        self.last_tick_ms += due * tick;
        if due > 0 {
            self.from = 0;
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resuming_the_clock_starts_a_full_tick_after_the_resume() {
        let mut clock = SessionClock::new(500, true);
        assert_eq!(clock.due(12_000), 0);
        clock.toggle(14_000);
        assert!(!clock.paused());
        assert_eq!(clock.due(14_000), 0);
        assert_eq!(clock.due(14_499), 0);
        assert_eq!(clock.due(14_600), 1);
        assert_eq!(clock.due(15_500), 2);
        clock.toggle(16_000);
        assert!(clock.paused());
        assert_eq!(clock.due(16_000), 0);
        assert_eq!(clock.due(40_000), 0);
    }

    #[test]
    fn a_speed_changes_how_often_a_tick_is_due_and_not_the_ticks_before() {
        let mut clock = SessionClock::new(480, true);
        clock.run(Speed::VeryFast, 1_000);
        assert!(!clock.paused());
        assert_eq!(clock.due(1_300), 10);
        clock.run(Speed::Slow, 1_320);
        assert_eq!(clock.due(2_279), 0);
        assert_eq!(clock.due(2_280), 1);
        // A pause keeps the speed.
        clock.toggle(2_300);
        clock.toggle(5_000);
        assert_eq!(clock.speed(), Speed::Slow);
        assert_eq!(clock.due(5_960), 1);
    }

    #[test]
    fn setting_the_clock_to_the_state_it_is_in_changes_nothing() {
        let mut clock = SessionClock::new(500, false);
        assert_eq!(clock.due(1_000), 2);
        // Still running: the half tick waited is kept.
        clock.set_paused(false, 1_200);
        assert_eq!(clock.due(1_500), 1);
        clock.set_paused(true, 1_500);
        assert_eq!(clock.due(9_000), 0);
        clock.set_paused(false, 9_000);
        assert_eq!(clock.due(9_499), 0);
        assert_eq!(clock.due(9_500), 1);
    }
    #[test]
    fn the_way_between_two_ticks_stands_still_while_paused_and_never_goes_back() {
        let mut clock = SessionClock::new(500, true);
        assert_eq!(clock.between(400), 1.0, "nothing has moved yet");
        clock.toggle(1_000);
        assert_eq!(clock.due(1_500), 1);
        assert_eq!(clock.between(1_500), 0.0);
        assert_eq!(clock.between(1_700), 0.4);
        // Paused two fifths of the way, and for long.
        clock.toggle(1_700);
        assert_eq!(clock.due(9_000), 0);
        assert_eq!(clock.between(9_000), 0.4);
        // The tick begins again, and the rest of the way takes all of it.
        clock.toggle(9_000);
        assert_eq!(clock.between(9_000), 0.4);
        assert!((clock.between(9_250) - 0.7).abs() < 1e-9);
        clock.run(Speed::Fast, 9_250);
        assert!((clock.between(9_250) - 0.7).abs() < 1e-3);
        assert_eq!(clock.due(9_375), 1);
        assert_eq!(clock.between(9_375), 0.0);
        // A frame that comes late shows the end of the way at most.
        assert_eq!(clock.between(60_000), 1.0);
    }
}
