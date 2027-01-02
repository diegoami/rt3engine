//! A sandbox as the original has it (`docs/evidence/start-of-a-game-v1.md`): nothing costs
//! anything, no event of the map is looked at, and three things are chosen.

use super::{Session, SessionOrder};
use std::fmt::Write as _;

/// The version of these rules in a session's boot digest.
pub const SANDBOX_VERSION: u32 = 1;
/// The year the original proposes for a sandbox, on every map (`0x00503732`).
pub const SANDBOX_YEAR: u32 = 1930;
/// The least and the most year a sandbox begins in (`0x00503bbb`, `0x00503ae4`).
pub const SANDBOX_YEARS: [u32; 2] = [1805, 2100];
/// How far one step of the original's arrows goes. They stop at the ends.
pub const YEAR_STEP: u32 = 5;

/// What is chosen of a sandbox: nothing, as it is proposed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Sandbox {
    /// Every locomotive is on sale, whatever the year (`0x0041d5a8`).
    pub any_locomotive: bool,
    /// Trains break down and crash. Else they do not (`0x004ad7eb`).
    pub breakdowns: bool,
    /// No building and no town comes or goes by itself (`0x0040a7e3`).
    pub no_growth: bool,
}

impl Sandbox {
    /// As text, for digests and the log of orders.
    pub(super) fn canonical(self) -> String {
        let all = [self.any_locomotive, self.breakdowns, self.no_growth];
        let [any, breaks, still] = all.map(u8::from);
        format!("{any} {breaks} {still}")
    }
}

/// Why a `SetSandbox` was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxRefusal {
    /// The game is no sandbox, or one from before they had these choices.
    NoSandbox,
}

impl SandboxRefusal {
    pub fn name(self) -> &'static str {
        match self {
            SandboxRefusal::NoSandbox => "NoSandbox",
        }
    }
}

/// How a sandbox began, and how it stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Chosen {
    begun: Sandbox,
    now: Sandbox,
}

impl Session {
    /// Makes the session a sandbox, a boot input: on a map start without costs, before any
    /// order and before the map's rules, or `None`.
    pub fn with_sandbox(mut self, begun: Sandbox) -> Option<Session> {
        self.start?;
        let fresh = self.orders.is_empty() && self.tick == 0;
        if !fresh || self.prices.is_some() || self.scenario.is_some() || self.objective.is_some() {
            return None;
        }
        self.sandbox = Some(Chosen { begun, now: begun });
        self.boot_digest.take();
        Some(self)
    }

    /// What is chosen of the sandbox now. `None` in a game with costs, in *Go West!*, and in
    /// every game without costs from before there was this choice.
    pub fn sandbox(&self) -> Option<Sandbox> {
        self.sandbox.map(|chosen| chosen.now)
    }

    /// Checks a `SetSandbox` as [`Session::apply`] would.
    pub fn check_sandbox(&self) -> Result<(), SandboxRefusal> {
        self.sandbox.map(|_| ()).ok_or(SandboxRefusal::NoSandbox)
    }

    pub(super) fn set_sandbox(&mut self, now: Sandbox) -> Result<(), SandboxRefusal> {
        self.check_sandbox()?;
        if let Some(chosen) = &mut self.sandbox {
            chosen.now = now;
        }
        Ok(())
    }

    /// Whether trains break down here at all.
    pub(super) fn trains_break_down(&self) -> bool {
        self.sandbox().is_none_or(|chosen| chosen.breakdowns)
    }

    /// Whether the map's events are looked at (`0x00432f72`).
    pub(super) fn looks_at_events(&self) -> bool {
        self.sandbox.is_none()
    }

    pub(super) fn write_sandbox(&self, boot: bool, out: &mut String) {
        let Some(Chosen { begun, now }) = &self.sandbox else {
            return;
        };
        match boot {
            true => writeln!(out, "sandbox {SANDBOX_VERSION} {}", begun.canonical()).unwrap(),
            false => writeln!(out, "sandbox {}", now.canonical()).unwrap(),
        }
    }
}

impl SessionOrder {
    pub(super) fn sandbox_text(chosen: &Sandbox) -> String {
        format!("set-sandbox {}", chosen.canonical())
    }
}
