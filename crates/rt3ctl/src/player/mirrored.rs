//! The bot plays a game of this engine as it would play another (#737): each turn it is made anew
//! from what it wrote down, thinks on a copy of the game as it stands on the last day of a
//! month, and its orders are carried over into the game itself, which then runs on for a month.
//! Whether it wins so what it wins without is how the mirror is tried.

use engine::session::{Outcome, Session, SessionOrder};

use super::shunned::{self, Shunned, Shuns};
use super::{Player, Sight, Style, Year};
use crate::goal::goal_to_play;
use serde_json::Value;

/// How long what was refused is left alone, in months.
const A_YEAR: u32 = 12;

/// Lets a game run for so many ticks. A question of the scenario gets its first answer.
pub(crate) fn run_on(game: &mut Session, ticks: u64) {
    let end = game.tick() + ticks;
    loop {
        while let Some(asked) = game.asked() {
            let event = asked.event.id;
            let first = SessionOrder::AnswerChoice { event, answer: 1 };
            if game.apply(first).is_err() {
                return;
            }
        }
        let left = end.saturating_sub(game.tick());
        if left == 0 || game.finished() {
            return;
        }
        game.step_ticks(left);
    }
}

/// The ticks until the month turns, as the session counts them.
pub(super) fn to_the_month(session: &Session) -> u64 {
    let mut probe = session.clone();
    let month = probe.month();
    let mut ticks = 0;
    while probe.month() == month && !probe.finished() {
        run_on(&mut probe, 1);
        ticks += 1;
    }
    ticks
}

impl Player {
    /// What it looks at on the first day of a game.
    pub(super) fn first_turn(&mut self, shuns: Shuns) {
        self.shuns = shuns;
        self.answer();
        self.look_round();
        self.look_at_the_sea();
    }

    /// The month's work, once it knows how things stand.
    fn work(&mut self) {
        if self.session.outcome() == Outcome::Pending {
            self.manage(false);
        }
    }

    /// What it learns from a save of a later day, from what it wrote down. From the second half of
    /// a month the copy goes on to the first day of the next, where the bot does its month's
    /// work: a year's accounts are read before they are closed. An earlier day is taken for
    /// that first day. `None` where the memory is of another game.
    pub(super) fn next_turn(&mut self, game: Session, kept: &Value, shuns: Shuns) -> Option<()> {
        let mut again = Player::again(game, self.style.clone(), kept, false)?;
        again.of_a_save = true;
        self.become_it(again);
        self.shuns = shuns;
        let year = i32::try_from(kept["year"].as_i64()?).ok()?;
        let left = to_the_month(&self.session);
        if left <= u64::from(self.session.rules().ticks_per_month) / 2 {
            self.wait(left.saturating_sub(1));
            self.read_accounts();
            self.learn();
            self.wait(1);
        }
        self.read_accounts();
        self.read_receipts();
        if self.year() == super::SUSPENSION_YEAR as i32 && year < self.year() {
            self.look_at_the_sea();
        }
        self.look_again(year);
        Some(())
    }

    /// As [`Player::run`], by the mirror.
    pub(super) fn run_mirrored(&mut self) -> (Vec<Year>, Vec<(String, bool)>) {
        let mut game = self.session.clone();
        let month = u64::from(game.rules().ticks_per_month);
        let mut years = Vec::new();
        let mut steps = Vec::new();
        let mut at = self.sums();
        let mut kept = None;
        let mut refused: Vec<(Shunned, u32)> = Vec::new();
        let mut count = [0usize; 2];
        let mut months = 0;
        let plays =
            |game: &Session| game.outcome() == Outcome::Pending && game.company_lost().is_none();
        while !game.finished() && plays(&game) {
            let known = game.orders().len();
            let shuns = refused.iter().filter(|(_, until)| *until > months);
            let shuns = Shuns(shuns.map(|(one, _)| one.clone()).collect());
            let year = self.year();
            match &kept {
                None => self.first_turn(shuns),
                Some(kept) => {
                    let again = self.next_turn(game.clone(), kept, shuns);
                    again.expect("its own memory");
                }
            }
            months = self.month();
            if self.year() != year {
                let now = self.sums();
                years.push(self.close(year, at, now));
                at = now;
            }
            self.work();
            // The game goes on to the day of the orders, which is the first of a month: what comes in
            // as the month turns is reckoned with. A question that is open is answered first.
            let left = u64::from(kept.is_some());
            run_on(&mut game, left);
            // What it tried and took back stays with the copy.
            let orders = &self.session.orders()[known..];
            let stays = shunned::undone(orders);
            for (one, stays) in orders.iter().zip(stays) {
                if !stays || matches!(one.order, SessionOrder::AnswerChoice { .. }) {
                    continue;
                }
                count[0] += 1;
                if game.apply(one.order.clone()).is_err() {
                    count[1] += 1;
                    let after = shunned::after(&one.order, &game);
                    refused.extend(after.map(|one| (one, months + A_YEAR)));
                }
            }
            kept =
                Some(serde_json::from_str(&self.keep().to_string()).expect("it was just written"));
            // To the month's last day, for the next save.
            run_on(&mut game, month - 1);
            if let Some(goal) = goal_to_play(&game) {
                steps = goal.steps;
            }
        }
        self.session = game;
        self.note(format!(
            "gave {} orders by the mirror, {} were refused",
            count[0], count[1]
        ));
        (years, steps)
    }
}

/// One turn of the mirror from a save.
pub(crate) struct Turn {
    /// The copy, as the bot left it.
    pub session: Session,
    pub decisions: Vec<Value>,
    /// What it wrote down for the next.
    pub kept: Value,
}

/// Lets the bot do a month's work in a session of a save, with what it wrote down the turn
/// before, if there was one. `None` where that is of another game.
pub(crate) fn turn(session: Session, kept: Option<&Value>, shunned: Vec<Shunned>) -> Option<Turn> {
    let start = session.date().map_or(0, |date| date.year as i32);
    let mut bot = Player::new(session, Style::default(), start);
    bot.trace = true;
    bot.visible_only = true;
    bot.visible_objectives = true;
    bot.leaves_nothing = true;
    bot.branches_off = true;
    bot.of_a_save = true;
    bot.sight = Some(Sight::new(bot.towns.len()));
    match kept {
        None => bot.first_turn(Shuns(shunned)),
        Some(kept) => bot.next_turn(bot.session.clone(), kept, Shuns(shunned))?,
    }
    bot.work();
    let kept = bot.keep();
    Some(Turn {
        session: bot.session,
        decisions: bot.decisions,
        kept,
    })
}
