//! Writes down what a bot beside a person knows, and reads it again, so that a game can be closed
//! in the middle of a month with a proposal open. The bot's own memory is that of `kept.rs`; the
//! proposal itself is not written: it is thought again from what is, and comes to the same.

use std::collections::BTreeMap;

use engine::session::Session;
use serde_json::{json, Value};

use super::kept::{at, exact, number, place, whole};
use super::month::{Month, Step};
use super::shunned::{Shunned, Shuns};
use super::stops::Stop;
use super::together::{Area, Asks, Together, Waited, Who};
use super::{Player, Style};
use crate::goal::goal_to_play;

/// Of what is written. Another one is not read.
const VERSION: u32 = 1;

fn months(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok()
}

fn step_kept(step: Step) -> Value {
    json!(step.word())
}

fn step_again(value: &Value) -> Option<Step> {
    Step::of_word(value[0].as_str()?, whole(&value[1])?)
}

fn who_word(who: Who) -> &'static str {
    match who {
        Who::Bot => "bot",
        Who::Ask => "ask",
        Who::Me => "me",
    }
}

fn no_kept(one: &Shunned) -> Value {
    match one {
        Shunned::Place(one) => json!({"place": at(*one)}),
        Shunned::Industry(one) => json!({"industry": at(*one)}),
        Shunned::Line(ends) => json!({"line": ends}),
        Shunned::Kind(kind) => json!({"kind": kind}),
    }
}

fn no_again(value: &Value) -> Option<Shunned> {
    let name = |one: &Value| Some(one.as_str()?.to_string());
    Some(if let Some(there) = place(&value["place"]) {
        Shunned::Place(there)
    } else if let Some(there) = place(&value["industry"]) {
        Shunned::Industry(there)
    } else if let Some(kind) = name(&value["kind"]) {
        Shunned::Kind(kind)
    } else {
        Shunned::Line([name(&value["line"][0])?, name(&value["line"][1])?])
    })
}

impl Together {
    /// What it knows, to be kept with the game as it is now: all orders of the last turn have to be
    /// in it. What the player was changing on a choice is the window's to keep.
    pub fn keep(&self) -> Value {
        let (bot, month) = (&self.bot, &self.month);
        let who: BTreeMap<String, &str> = (self.who.iter())
            .map(|(area, who)| (area.word().to_string(), who_word(*who)))
            .collect();
        let no = self
            .no
            .iter()
            .map(|(one, until)| json!([no_kept(one), until]));
        let no_steps = self.no_steps.iter();
        let no_steps = no_steps.map(|(step, until)| json!([step_kept(*step), until]));
        let waited = self.waited.iter().map(|(what, one)| {
            json!([
                what,
                one.times,
                one.until,
                exact(one.price),
                exact(one.a_year)
            ])
        });
        let stops: Vec<Value> = bot.stops.1.iter().map(Stop::keep).collect();
        json!({
            "together": VERSION,
            "memory": bot.keep(),
            "orders": bot.session.orders().len(),
            "theirs": bot.beside.trains,
            "tried_lines": bot.tried_lines,
            "kept_back": bot.kept_back,
            "stops": [bot.stops.0, stops],
            "step": self.step.map(step_kept),
            "month": {
                "done": month.goal.wants.iter().map(|want| want.done).collect::<Vec<_>>(),
                "goal": !month.goal.wants.is_empty() || !month.goal.objective.is_empty(),
                "left": exact(month.left),
                "offered": exact(month.offered),
                "kept": exact(month.kept),
                "saving": exact(month.saving),
                "grew": month.grew,
                "idle": month.idle,
            },
            "who": who,
            "asks": Asks::ALL.iter().find(|one| one.0 == self.asks).map(|one| one.1),
            "no": no.collect::<Vec<_>>(),
            "no_steps": no_steps.collect::<Vec<_>>(),
            "waited": waited.collect::<Vec<_>>(),
            // The open question is asked again, by the same number.
            "asked": self.asked - self.open_questions(),
            "turns_at": self.turns_at,
            "year": self.year,
            "handed": self.handed,
            "begun": self.begun,
            "saves": self.saves,
            "learned": self.learned,
        })
    }

    /// The bot again beside a game that goes on from there. `None` where what is written is of
    /// another version or another game: then [`Together::begin`] begins anew.
    pub fn again(game: &Session, kept: &Value) -> Option<Together> {
        if kept["together"] != VERSION || super::why_not(game).is_some() {
            return None;
        }
        let session = game.clone();
        let mut bot = Player::again(session, Style::default(), &kept["memory"], true)?;
        bot.become_the_one_in_use();
        let list = |value: &Value| value.as_array().cloned();
        let theirs = list(&kept["theirs"])?;
        bot.beside.trains = theirs.iter().map(whole).collect::<Option<_>>()?;
        let tried = list(&kept["tried_lines"])?;
        let pair = |one: &Value| Some([whole(&one[0])?, whole(&one[1])?]);
        bot.tried_lines = tried.iter().map(pair).collect::<Option<_>>()?;
        bot.kept_back = whole(&kept["kept_back"])?;
        bot.look_at_engines();
        let of = &kept["month"];
        let mut month = Month {
            left: number(&of["left"])?,
            offered: number(&of["offered"])?,
            kept: number(&of["kept"])?,
            saving: number(&of["saving"])?,
            grew: of["grew"].as_bool()?,
            idle: of["idle"].as_bool()?,
            ..Month::default()
        };
        if of["goal"].as_bool()? {
            month.goal = goal_to_play(&bot.session).unwrap_or_default();
            // As it stood when the month began.
            let done = list(&of["done"])?;
            for (want, done) in month.goal.wants.iter_mut().zip(&done) {
                want.done = done.as_bool()?;
            }
        }
        let who = kept["who"].as_object()?.iter().map(|(area, who)| {
            let who = match who.as_str()? {
                "bot" => Who::Bot,
                "ask" => Who::Ask,
                "me" => Who::Me,
                _ => return None,
            };
            Some((Area::of_word(area)?, who))
        });
        let no = list(&kept["no"])?;
        let no = no
            .iter()
            .map(|one| Some((no_again(&one[0])?, months(&one[1])?)));
        let no: Vec<(Shunned, u32)> = no.collect::<Option<_>>()?;
        bot.beside.refused = Shuns(no.iter().map(|(one, _)| one.clone()).collect());
        let steps = list(&kept["no_steps"])?;
        let steps = steps
            .iter()
            .map(|one| Some((step_again(&one[0])?, months(&one[1])?)));
        let stops = list(&kept["stops"][1])?;
        let stops = stops.iter().map(Stop::again).collect::<Option<_>>()?;
        bot.stops = (months(&kept["stops"][0]), stops);
        let waited = list(&kept["waited"])?;
        let waited = waited.iter().map(|one| {
            let known = Waited {
                times: months(&one[1])?,
                until: months(&one[2])?,
                price: number(&one[3])?,
                a_year: number(&one[4])?,
            };
            Some((one[0].as_str()?.to_string(), known))
        });
        let step = &kept["step"];
        let mut again = Together {
            month,
            step: match step.is_null() {
                true => None,
                false => Some(step_again(step)?),
            },
            who: who.collect::<Option<_>>()?,
            asks: Asks::ALL.iter().find(|one| kept["asks"] == one.1)?.0,
            no,
            no_steps: steps.collect::<Option<_>>()?,
            waited: waited.collect::<Option<_>>()?,
            asked: months(&kept["asked"])?,
            given: bot.session.orders().len(),
            turns_at: kept["turns_at"].as_u64()?,
            year: i32::try_from(kept["year"].as_i64()?).ok()?,
            handed: kept["handed"].as_bool()?,
            begun: kept["begun"].as_bool()?,
            saves: months(&kept["saves"]),
            learned: kept["learned"].as_bool()?,
            ..Together::of(bot)
        };
        again.tell_whose();
        Some(again)
    }
}
