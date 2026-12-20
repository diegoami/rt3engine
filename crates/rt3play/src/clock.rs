//! The live clock of a session in a window: real time into session ticks,
//! and the pause the player controls. It has no clock of its own: the
//! window tells it the time in milliseconds.

/// A clock whose tick lasts `tick_ms` milliseconds, running or paused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionClock {
    tick_ms: u64,
    last_tick_ms: u64,
    paused: bool,
}

impl SessionClock {
    /// A clock over a session that is stepped by a tick every `tick_ms`
    /// milliseconds. The first tick is due one whole tick after the first
    /// [`SessionClock::due`].
    pub fn new(tick_ms: u64, paused: bool) -> SessionClock {
        SessionClock {
            tick_ms,
            last_tick_ms: 0,
            paused,
        }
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
            self.paused = paused;
            self.last_tick_ms = now_ms;
        }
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
        let due = now_ms.saturating_sub(self.last_tick_ms) / self.tick_ms;
        self.last_tick_ms += due * self.tick_ms;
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
}
