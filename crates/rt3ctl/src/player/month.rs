//! A month's work of the bot, a step at a time. Alone it takes one after the other. Beside a person
//! each step that would order something is a question first (`together.rs`).

use super::works::A_MONTH;
use super::{Area, Player};
use crate::goal::{goal_to_play, Goal, Want, What};

/// The most times it grows in a month.
const GROWS: usize = 4;

/// What it knows while it works on a month.
#[derive(Debug, Clone, Default)]
pub(super) struct Month {
    pub ordinary: bool,
    pub goal: Goal,
    /// The years that are left for it.
    pub left: f64,
    /// What is kept for what the map offers, and for the goal.
    pub offered: f64,
    pub kept: f64,
    /// All that is kept.
    pub saving: f64,
    pub grew: bool,
    /// Nothing is there to lay or to buy a train for.
    pub idle: bool,
}

/// One thing after another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Step {
    /// The first look of all, and the look as a month turns: only beside a person, for alone the
    /// bot does them between two months.
    Start,
    Turn,
    /// Of a railway that was handed over: how it stands, trains that stand, and lines without one.
    Handed,
    Stand,
    Water,
    Finish,
    /// What is on sale, and then what the trains need on their way.
    Engines,
    Serve,
    /// How things stand, and what the goal is.
    Look,
    Rights,
    Track,
    Offers,
    /// What one condition of the goal asks for, by its place.
    Goal(usize),
    Feed,
    Move,
    Renew,
    Idle,
    Companies,
    Borrow,
    Grow(usize),
    Second,
    Wire,
    Industry(usize),
    Votes,
    Money,
    Sell,
    Close,
}

impl Player {
    /// One month's decisions.
    pub(super) fn work_a_month(&mut self, ordinary: bool) {
        let mut month = Month {
            ordinary,
            ..Month::default()
        };
        let mut next = Some(Step::Engines);
        while let Some(step) = next {
            next = self.take_step(step, &mut month);
        }
    }

    /// Does one step, and says which comes next.
    pub(super) fn take_step(&mut self, step: Step, month: &mut Month) -> Option<Step> {
        let (goal, left) = (&month.goal, month.left);
        let mut more = false;
        match step {
            Step::Start | Step::Turn => {}
            Step::Handed => self.look_at_what_is_handed(),
            Step::Stand => self.send_who_stands(),
            Step::Water => self.serve_what_is_handed(),
            Step::Finish => self.finish_the_lines(),
            Step::Engines => self.look_at_engines(),
            Step::Serve => self.serve_the_trains(),
            Step::Look => self.look_at_the_month(month),
            Step::Rights => self.buy_rights(goal, left),
            Step::Track => {
                self.kept_back = 0;
                self.note_what_it_may_lay();
            }
            Step::Offers => month.offered = self.work_on_offers(),
            Step::Goal(index) => month.kept += self.work_for_the_goal(goal, index, left),
            Step::Feed => self.feed_the_works(goal),
            Step::Move => {
                if self.month().is_multiple_of(3) {
                    self.move_poor_trains(left);
                }
            }
            Step::Renew => {
                if self.month() % 12 == 6 && self.session.has_pull() {
                    self.renew(left);
                }
            }
            Step::Idle => self.give_up_what_is_idle(goal, left),
            Step::Companies => {
                let saving = month.offered + month.kept;
                month.saving = saving + self.buy_companies(goal, left);
            }
            Step::Borrow => self.borrow(left, &goal.objective),
            Step::Grow(_) => {
                more = self.grow(goal, left, month.saving);
                month.grew |= more;
            }
            Step::Second => self.lay_second_tracks(left, month.saving),
            Step::Wire => {
                self.hang_the_wire(left, month.saving);
                month.idle = !month.grew && self.month() > 12;
            }
            Step::Industry(_) => more = self.buy_industry(goal, left, month.saving, month.idle),
            Step::Votes => self.buy_votes(goal),
            Step::Money => self.look_after_the_money(goal, left, month.saving, month.idle),
            Step::Sell => self.sell_bad_industry(goal),
            Step::Close => self.let_lay.0 = self.session.track_left(),
        }
        step.next(month, more)
    }

    /// What goes on without a step that somebody else decided: `grew` where money went into
    /// something all the same.
    pub(super) fn pass_over(&mut self, step: Step, month: &mut Month, grew: bool) -> Option<Step> {
        match step {
            Step::Goal(index) => {
                let want = month.goal.wants.get(index);
                if let Some(What::Loads { now, .. }) = want.map(|want| &want.what) {
                    if !self.earns_first(month.left) {
                        self.note_what_came(index, *now);
                    }
                }
            }
            Step::Companies => month.saving = month.offered + month.kept,
            Step::Grow(_) => month.grew |= grew,
            Step::Wire => month.idle = !month.grew && self.month() > 12,
            _ => {}
        }
        step.next(month, grew)
    }

    fn look_at_the_month(&mut self, month: &mut Month) {
        self.note_who_waits();
        self.look_at_stations();
        // The news said that a country is open now, or closed.
        if self.access() != self.held {
            self.apart.clear();
            self.look_round();
        }
        // Without a goal it plays to earn.
        (month.goal, month.left) = if month.ordinary {
            let goal = Goal {
                objective: "Highest personal net worth".into(),
                wants: vec![Want {
                    what: What::NetWorth(i64::MAX),
                    done: false,
                }],
                ..Goal::default()
            };
            let months = self.session.rules().months;
            let left = months.saturating_sub(self.session.month());
            (goal, f64::from(left) / 12.0)
        } else {
            let goal = goal_to_play(&self.session).unwrap_or_default();
            let left = self.years_left(&goal);
            (goal, left)
        };
        self.look_at_the_map();
    }
}

impl Step {
    /// Its name and its number, for what is written down.
    pub fn word(self) -> (String, usize) {
        let (name, nth) = match self {
            Step::Goal(nth) => ("Goal", nth),
            Step::Grow(nth) => ("Grow", nth),
            Step::Industry(nth) => ("Industry", nth),
            _ => {
                let at = Step::ONCE.iter().position(|one| *one == self);
                return (format!("step {}", at.expect("one that is once")), 0);
            }
        };
        (name.to_string(), nth)
    }

    pub fn of_word(name: &str, nth: usize) -> Option<Step> {
        Some(match name {
            "Goal" => Step::Goal(nth),
            "Grow" => Step::Grow(nth),
            "Industry" => Step::Industry(nth),
            _ => *Step::ONCE.get(name.strip_prefix("step ")?.parse::<usize>().ok()?)?,
        })
    }

    /// Those that come once in a month. A new one goes to the end.
    const ONCE: [Step; 24] = [
        Step::Start,
        Step::Turn,
        Step::Handed,
        Step::Stand,
        Step::Finish,
        Step::Engines,
        Step::Serve,
        Step::Look,
        Step::Rights,
        Step::Track,
        Step::Offers,
        Step::Feed,
        Step::Move,
        Step::Renew,
        Step::Idle,
        Step::Companies,
        Step::Borrow,
        Step::Second,
        Step::Wire,
        Step::Votes,
        Step::Money,
        Step::Sell,
        Step::Close,
        Step::Water,
    ];

    /// What it is about, for who decides it; `None` for what orders nothing that stays, and where
    /// trains for the goal are let go since that is reached.
    pub fn area(self, month: &Month) -> Option<Area> {
        Some(match self {
            Step::Stand | Step::Finish | Step::Feed | Step::Move | Step::Renew => Area::Trains,
            Step::Water | Step::Serve | Step::Idle => Area::Service,
            Step::Rights | Step::Offers => Area::Goal,
            Step::Goal(index) if !month.goal.wants.get(index)?.done => Area::Goal,
            Step::Companies | Step::Votes => Area::Companies,
            Step::Borrow | Step::Money => Area::Money,
            Step::Grow(_) | Step::Second | Step::Wire => Area::Lines,
            Step::Industry(_) | Step::Sell => Area::Industry,
            _ => return None,
        })
    }

    /// Whether it is one of those in which the month's money is spent, which follow each other.
    pub fn takes_money(self) -> bool {
        matches!(
            self,
            Step::Borrow | Step::Grow(_) | Step::Second | Step::Wire | Step::Industry(_)
        )
    }

    /// Whether other things can be done in its place.
    pub fn has_choices(self) -> bool {
        matches!(self, Step::Grow(_) | Step::Industry(_))
    }

    pub fn title(self) -> &'static str {
        match self {
            Step::Stand => "Trains that stand",
            Step::Finish => "A line without a train",
            Step::Feed => "Trains for your factories",
            Step::Move => "Trains that earn little",
            Step::Renew => "Old locomotives",
            Step::Water | Step::Serve => "Towers and sheds",
            Step::Idle => "Idle track and stations",
            Step::Rights => "Rights to build",
            Step::Offers => "What is offered for a line",
            Step::Goal(_) => "For the medal",
            Step::Companies => "Another company",
            Step::Votes => "Shares of another company",
            Step::Borrow => "A loan",
            Step::Money => "The company's money",
            Step::Grow(_) => "Where to put money",
            Step::Second => "A second track",
            Step::Wire => "A wire over the track",
            Step::Industry(_) => "An industry to buy",
            Step::Sell => "An industry to sell",
            _ => "",
        }
    }

    /// What it does, where the bot found no words of its own.
    pub fn does(self, orders: usize) -> String {
        let orders = match orders {
            1 => "one order".to_string(),
            more => format!("{more} orders"),
        };
        format!("{}: {orders}", self.title())
    }

    pub fn why(self) -> &'static str {
        match self {
            Step::Stand => "A train without stops earns nothing.",
            Step::Finish => "The track is paid for, and a train there should pay its own way.",
            Step::Feed => "A factory that lacks what it works with makes nothing.",
            Step::Move => "They brought far less than the others in a year: more waits elsewhere.",
            Step::Renew => "The new ones cost less to run, or bring more by being quicker.",
            Step::Water | Step::Serve => {
                "Trains without water, sand or oil get slow and break down."
            }
            Step::Idle => "No train uses it, and its upkeep is paid all the same.",
            Step::Rights => "Nothing can be built there without them.",
            Step::Offers => "What is given for it is worth at least the line.",
            Step::Goal(_) => "The medal asks for it.",
            Step::Companies => "It earns enough for its price, or has to go for the medal.",
            Step::Votes => "With more of its shares an offer for it is carried.",
            Step::Borrow => "What it pays for should bring more than twice the interest.",
            Step::Money => "What is left over works for you: shares, debts and dividends.",
            Step::Grow(_) => "It brings most for its price.",
            Step::Second => "Trains wait for each other there.",
            Step::Wire => "Electric locomotives would save more than it costs.",
            Step::Industry(_) => "It earns most for its price.",
            Step::Sell => "It lost money two years running.",
            _ => "",
        }
    }

    /// The step after it; `more` where the same kind of step may follow once more.
    fn next(self, month: &Month, more: bool) -> Option<Step> {
        let wants = month.goal.wants.len();
        Some(match self {
            Step::Start | Step::Turn => Step::Engines,
            Step::Handed => Step::Stand,
            Step::Stand => Step::Water,
            Step::Water => Step::Finish,
            Step::Finish => Step::Engines,
            Step::Engines => Step::Serve,
            Step::Serve => Step::Look,
            Step::Look => Step::Rights,
            Step::Rights => Step::Track,
            Step::Track => Step::Offers,
            Step::Offers if wants > 0 => Step::Goal(0),
            Step::Goal(index) if index + 1 < wants => Step::Goal(index + 1),
            Step::Offers | Step::Goal(_) => Step::Feed,
            Step::Feed => Step::Move,
            Step::Move => Step::Renew,
            Step::Renew => Step::Idle,
            Step::Idle => Step::Companies,
            Step::Companies => Step::Borrow,
            Step::Borrow => Step::Grow(0),
            Step::Grow(nth) if more && nth + 1 < GROWS => Step::Grow(nth + 1),
            Step::Grow(_) => Step::Second,
            Step::Second => Step::Wire,
            Step::Wire => Step::Industry(0),
            Step::Industry(nth) if more && nth + 1 < A_MONTH => Step::Industry(nth + 1),
            Step::Industry(_) => Step::Votes,
            Step::Votes => Step::Money,
            Step::Money => Step::Sell,
            Step::Sell => Step::Close,
            Step::Close => return None,
        })
    }
}
