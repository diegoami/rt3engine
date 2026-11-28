//! A live headless session for the observer (milestone 7, claims C1–C4).
//!
//! One session joins the declared world and economy with the released rail
//! scenario: two companies (player and competitor v0), one train each, the
//! fixed-tick movement/schedule model and the monthly economy. It advances one
//! tick at a time; the observer server drives it and exposes a snapshot. The
//! rules and divergences are recorded in `docs/evidence/observer-v1.md`.

use crate::company::{Company, CompanyRules, CompetitorPolicy};
use crate::economy::{CargoState, Economy, ModelRules};
use crate::movement::Path;
use crate::schedule::{Consist, Schedule, Train};
use crate::world::World;

/// Declared live-session version.
pub const SESSION_VERSION: u32 = 1;

/// Session-level declared rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionRules {
    /// Ticks per simulated economy month.
    pub ticks_per_month: u32,
    /// Simulated months in the bounded run.
    pub months: u32,
    /// Economy seed.
    pub seed: u64,
    /// Company revenue/cost rules.
    pub company: CompanyRules,
    /// Competitor v0 policy.
    pub policy: CompetitorPolicy,
}

impl Default for SessionRules {
    fn default() -> SessionRules {
        SessionRules {
            ticks_per_month: 30,
            months: 24,
            seed: 0,
            company: CompanyRules::default(),
            policy: CompetitorPolicy::default(),
        }
    }
}

/// One live headless run over a loaded world and a declared rail line.
#[derive(Debug, Clone)]
pub struct Session {
    pub world: World,
    pub path: Path,
    pub schedule: Schedule,
    pub consist: Consist,
    pub rules: SessionRules,
    pub economy: Economy,
    pub player: Company,
    pub competitor: Company,
    /// The player's current trip, if one is under way.
    pub player_train: Option<Train>,
    /// The competitor's current trip, if one is under way.
    pub competitor_train: Option<Train>,
    pub player_next_start: u64,
    pub competitor_next_start: u64,
    pub tick: u64,
    pub horizon_ticks: u64,
}

impl Session {
    /// Builds the session and starts the player's first trip at tick 0.
    pub fn new(
        world: World,
        path: Path,
        schedule: Schedule,
        consist: Consist,
        rules: SessionRules,
    ) -> Option<Session> {
        if rules.ticks_per_month == 0
            || rules.months == 0
            || rules.policy.interval_ticks == 0
            || !rules.company.valid()
        {
            return None;
        }
        let economy_rules = ModelRules {
            ticks_per_month: rules.ticks_per_month,
            ..ModelRules::default()
        };
        let horizon_ticks = u64::from(rules.months) * u64::from(rules.ticks_per_month);
        let economy = Economy::new(&world, economy_rules, rules.seed);
        let player = Company::new("player", rules.company.initial_cash);
        let competitor = Company::new("competitor", rules.company.initial_cash);
        let player_train = Train::new(consist.clone(), schedule.clone(), path.clone())?;
        Some(Session {
            world,
            path,
            schedule,
            consist,
            rules,
            economy,
            player,
            competitor,
            player_train: Some(player_train),
            competitor_train: None,
            player_next_start: 0,
            competitor_next_start: rules.policy.start_tick,
            tick: 0,
            horizon_ticks,
        })
    }

    /// Resets to tick 0 with the same world, scenario, seed and rules.
    pub fn reset(&mut self) {
        let economy_rules = ModelRules {
            ticks_per_month: self.rules.ticks_per_month,
            ..ModelRules::default()
        };
        self.economy = Economy::new(&self.world, economy_rules, self.rules.seed);
        self.player = Company::new("player", self.rules.company.initial_cash);
        self.competitor = Company::new("competitor", self.rules.company.initial_cash);
        self.player_train = Train::new(
            self.consist.clone(),
            self.schedule.clone(),
            self.path.clone(),
        );
        self.competitor_train = None;
        self.player_next_start = 0;
        self.competitor_next_start = self.rules.policy.start_tick;
        self.tick = 0;
    }

    /// Advances the run by one fixed tick, if the horizon allows.
    pub fn step(&mut self) {
        if self.tick >= self.horizon_ticks {
            return;
        }
        self.tick += 1;
        self.step_company(true);
        self.step_company(false);
        if self
            .tick
            .is_multiple_of(u64::from(self.rules.ticks_per_month))
            && self.economy.month() < self.rules.months
        {
            self.economy.step_month();
        }
    }

    /// Advances `ticks` ticks, stopping at the horizon.
    pub fn step_ticks(&mut self, ticks: u64) {
        for _ in 0..ticks {
            if self.tick >= self.horizon_ticks {
                break;
            }
            self.step();
        }
    }

    /// True once the horizon has been reached.
    pub fn finished(&self) -> bool {
        self.tick >= self.horizon_ticks
    }

    /// Completed economy months.
    pub fn month(&self) -> u32 {
        self.economy.month()
    }

    /// The live cargo states.
    pub fn cargo(&self) -> &[CargoState] {
        self.economy.cargo()
    }

    fn step_company(&mut self, player: bool) {
        let (train, next_start) = if player {
            (self.player_train.take(), self.player_next_start)
        } else {
            (self.competitor_train.take(), self.competitor_next_start)
        };
        let mut train = match train {
            Some(train) => train,
            None => {
                if self.tick < next_start {
                    return;
                }
                let Some(created) = Train::new(
                    self.consist.clone(),
                    self.schedule.clone(),
                    self.path.clone(),
                ) else {
                    return;
                };
                created
            }
        };

        train.step();
        if train.finished() {
            let ticks = train.movement.tick;
            let distance = train.movement.path.length();
            let revenue = self.rules.company.fare_per_car_trip * self.consist.car_count() as f64;
            let costs = self.rules.company.cost_per_tick * ticks as f64
                + self.rules.company.cost_per_unit * distance;
            let company = if player {
                &mut self.player
            } else {
                &mut self.competitor
            };
            if !company.credit(revenue, costs) {
                return;
            }
            let next = if player {
                self.tick.saturating_add(1)
            } else {
                next_start
                    .saturating_add(self.rules.policy.interval_ticks)
                    .max(self.tick.saturating_add(1))
            };
            if player {
                self.player_train = None;
                self.player_next_start = next;
            } else {
                self.competitor_train = None;
                self.competitor_next_start = next;
            }
            return;
        }

        if player {
            self.player_train = Some(train);
        } else {
            self.competitor_train = Some(train);
        }
    }

    /// The canonical text hashed for the session snapshot.
    pub fn state_line(&self) -> String {
        let mut out = format!("version {SESSION_VERSION}\n");
        out.push_str(&format!(
            "rules {} {} {} {:.6} {:.6} {:.6} {:.6} {} {}\n",
            self.rules.ticks_per_month,
            self.rules.months,
            self.rules.seed,
            self.rules.company.fare_per_car_trip,
            self.rules.company.cost_per_tick,
            self.rules.company.cost_per_unit,
            self.rules.company.initial_cash,
            self.rules.policy.start_tick,
            self.rules.policy.interval_ticks
        ));
        out.push_str(&format!(
            "tick {} {} {}\n",
            self.tick,
            self.economy.month(),
            self.horizon_ticks
        ));
        for (label, company, train) in [
            ("player", &self.player, &self.player_train),
            ("competitor", &self.competitor, &self.competitor_train),
        ] {
            out.push_str(&format!(
                "company {} {:.6} {:.6} {:.6} {} {}\n",
                label,
                company.cash,
                company.revenue,
                company.costs,
                company.trips,
                match company.first_profitable_trip {
                    Some(trip) => trip.to_string(),
                    None => "none".to_string(),
                }
            ));
            match train {
                Some(train) => {
                    let (piece, position) = train.movement.position();
                    out.push_str(&format!(
                        "train {} {} {:.6} {:.6} {} {} {:.6} {:.6} {:.6}\n",
                        label,
                        train.movement.tick,
                        train.movement.distance,
                        train.movement.speed,
                        train.movement.stopped,
                        piece,
                        position[0],
                        position[1],
                        position[2]
                    ));
                }
                None => out.push_str(&format!("train {label} idle\n")),
            }
        }
        out.push_str(&format!("cargo {}\n", self.economy.cargo().len()));
        for cargo in self.economy.cargo() {
            out.push_str(&format!(
                "cargo {} {:.6} {:.6}\n",
                escape(&cargo.name),
                cargo.stock,
                cargo.price
            ));
        }
        out
    }

    /// SHA-256 of [`Session::state_line`].
    pub fn state_digest(&self) -> [u8; 32] {
        rt3_kit::save::sha256(self.state_line().as_bytes())
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\|"),
            ' ' => out.push_str("\\s"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}
