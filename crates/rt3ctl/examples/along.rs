//! Plays a game together with the bot (#776) from outside, through what the window has:
//!
//!   along MAP SEED first    takes every first choice: it has to be the bot's own game
//!   along MAP SEED kept     the same, and at every question the game is closed and opened again:
//!                           it has to come back to the same question
//!   along MAP SEED dice     the same, and every question is asked again as if all dice that have
//!                           not fallen yet fell otherwise: it has to be the same word for word,
//!                           and so has what a change would make of it
//!   along MAP SEED fifth    takes the first choice, and in every fifth question another one, if
//!                           there is another than to wait
//!   along MAP SEED person   takes, changes, refuses and waits as the numbers fall, and gives
//!                           orders of its own in between
//!
//! ALONG_ASKS=large|everything|medal says how much is asked, the large things where it is not set.
//!
//! Every order has to be taken by the game, and the bot's own copy has to be that game. Says the
//! digest at the end, how often each area was asked about, how many choices there were, and how
//! long a proposal took (`docs/evidence/together-v1.md`).

use std::collections::BTreeMap;
use std::time::Instant;

use engine::session::{Outcome, Session, SessionOrder};
use rt3ctl::player::together::{Answer, Asks, Kind, Nudge, Proposal, Refused, Together, Turn};
use serde_json::json;

/// Numbers that fall the same every time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most.max(1) as u64) as usize
    }
}

#[derive(Default)]
struct Told {
    waits: Vec<f64>,
    wholes: Vec<f64>,
    /// From an answer to its orders.
    takes: Vec<f64>,
    asked: BTreeMap<String, Vec<usize>>,
    kinds: BTreeMap<String, usize>,
    answers: BTreeMap<&'static str, usize>,
    nudges: BTreeMap<String, [usize; 2]>,
    nudge_waits: Vec<f64>,
    months: usize,
    months_asked: usize,
}

fn give(game: &mut Session, turn: &Turn) {
    for order in &turn.orders {
        let done = game.apply(order.clone());
        assert!(done.is_ok(), "{:?} on {:?}: {order:?}", done, game.date());
    }
}

/// One answer of a person who does as the numbers fall.
fn answer(bot: &Together, asked: &Proposal, dice: &mut Dice, told: &mut Told) -> Answer {
    let count = asked.choices.len();
    let mut say = |what, answer| {
        *told.answers.entry(what).or_default() += 1;
        answer
    };
    if asked
        .choices
        .iter()
        .all(|one| matches!(one.kind, Kind::Answer(_)))
    {
        return say("answer", Answer::Take(dice.below(count)));
    }
    match dice.below(20) {
        0..8 => say("first", Answer::Take(0)),
        8..11 => say("another", Answer::Take(dice.below(count))),
        11..13 => say("wait", Answer::Take(1)),
        13..15 => say("no", Answer::No),
        _ => {
            let choice = dice.below(count);
            let all = &asked.choices[choice].nudges;
            if all.is_empty() {
                return say("first", Answer::Take(0));
            }
            let mut nudges: Vec<Nudge> = vec![all[dice.below(all.len())].clone()];
            let second = all[dice.below(all.len())].clone();
            if std::mem::discriminant(&second) != std::mem::discriminant(&nudges[0]) {
                nudges.push(second);
            }
            let word = format!("{:?}", nudges[0]);
            let word = word.split('(').next().unwrap_or_default().to_string();
            let since = Instant::now();
            let can = bot.nudge(&asked.id, choice, &nudges);
            told.nudge_waits.push(since.elapsed().as_secs_f64());
            told.nudges.entry(word).or_default()[usize::from(can.is_ok())] += 1;
            match can {
                Ok(shown) => {
                    assert!(!shown.orders.is_empty(), "{shown:?}");
                    say("changed", Answer::Changed(choice, nudges))
                }
                Err(Refused::CannotBe(why)) => {
                    assert!(!why.is_empty());
                    say("could not be changed", Answer::Take(0))
                }
                Err(why) => panic!("{why:?}"),
            }
        }
    }
}

/// What a person would read.
fn tell(asked: &Proposal, game: &Session, wait: f64) {
    let date = game.date().map_or(String::new(), |date| date.to_string());
    eprintln!("{date} [{:?}] {} ({wait:.1} s)", asked.area, asked.title);
    for one in &asked.choices {
        let sum =
            |sum: Option<f64>| sum.map_or("-".to_string(), |sum| format!("${:.0}K", sum / 1e3));
        eprintln!(
            "  {:?}: {} | {} | {} a year | back in {:.1?} | {} orders, {} nudges | {} | {} | {}",
            one.kind,
            format_args!("[{}] {}", one.name, one.words),
            sum(Some(one.price)),
            sum(one.a_year),
            one.years_back,
            one.orders.len(),
            one.nudges.len(),
            one.train.as_ref().map_or(String::new(), |train| format!(
                "{} x {} with {} cars: {}",
                train.trains,
                train.locomotive,
                train.cars,
                train.carries.join(", ")
            )),
            one.medal.as_deref().unwrap_or("-"),
            one.why
        );
    }
}

/// Something that the person does without the bot.
fn act(game: &mut Session, dice: &mut Dice) -> bool {
    let trains = game.trains();
    let order = match dice.below(4) {
        // A train like one that is there, to run where that one does.
        0 | 1 => {
            let Some(like) = trains.get(dice.below(trains.len())) else {
                return false;
            };
            let Some((_, schedule)) = like.route else {
                return false;
            };
            let stops: Vec<usize> = schedule.stops.iter().map(|one| one.station.slot).collect();
            let buy = SessionOrder::BuyTrain {
                locomotive: like.consist.locomotive.clone(),
                cars: like.consist.cars.clone(),
            };
            drop(trains);
            if game.apply(buy).is_err() {
                return false;
            }
            let train = game.trains().last().expect("it was bought").id;
            SessionOrder::AssignSchedule {
                train,
                stops,
                dwell_ticks: 5,
            }
        }
        2 => {
            let Some(one) = trains.get(dice.below(trains.len())) else {
                return false;
            };
            SessionOrder::RetireTrain { train: one.id }
        }
        _ => {
            let works = game.industries().into_iter();
            let mut works = works.filter(|one| one.owned.is_none() && one.price.is_some());
            let Some(one) = works.nth(dice.below(20)) else {
                return false;
            };
            SessionOrder::BuyIndustry { works: one.works }
        }
    };
    game.apply(order).is_ok()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [map, seed, how] = args.as_slice() else {
        eprintln!("along MAP SEED first|kept|dice|fifth|person");
        std::process::exit(2);
    };
    let root = std::env::var_os("RT3_HOME").expect("begin with . .cache/env.sh");
    let (seed, person) = (seed.parse().expect("a seed"), how == "person");
    let game = rt3ctl::session_cmd::new_map_session(root.as_ref(), map, 1_200, seed, true);
    let mut game = game.expect("a game");
    let mut dice = Dice(seed * 7_919 + 1);
    let mut told = Told::default();
    let mut bot = Together::begin(&game).expect("the bot can play it");
    bot.asks(match std::env::var("ALONG_ASKS").as_deref() {
        Ok("everything") => Asks::Everything,
        Ok("medal") => Asks::TheMedal,
        _ => Asks::LargeThings,
    });
    let month = u64::from(game.rules().ticks_per_month);
    let tells = std::env::var_os("ALONG_TELL").is_some();
    let mut own = 0;
    let begun = Instant::now();
    loop {
        let since = Instant::now();
        let mut turn = bot.go_on(&game);
        if tells {
            turn.did
                .iter()
                .for_each(|one| eprintln!("by itself: {one}"));
            turn.says.iter().for_each(|one| eprintln!("it says: {one}"));
        }
        let mut wait = since.elapsed().as_secs_f64();
        give(&mut game, &turn);
        let mut asked_now = false;
        while let Some(asked) = turn.proposal.take() {
            asked_now = true;
            // The first choice stands; the others come one by one.
            told.waits.push(wait);
            let since = Instant::now();
            let asked = bot.whole(asked);
            told.wholes.push(wait + since.elapsed().as_secs_f64());
            if tells {
                tell(&asked, &game, wait);
            }
            if how == "kept" {
                let kept = serde_json::from_str(&bot.keep().to_string()).expect("just written");
                bot = Together::again(&game, &kept).expect("its own memory");
                let again = bot.go_on(&game);
                assert!(again.orders.is_empty(), "{:?}", again.orders);
                let again = again.proposal.map(|one| bot.whole(one));
                if again.as_ref() != Some(&asked) {
                    panic!(
                        "asked again on {:?}: {again:#?}\nand not {asked:#?}",
                        game.date()
                    );
                }
            }
            let area = format!("{:?}", asked.area);
            told.asked
                .entry(area)
                .or_default()
                .push(asked.choices.len());
            for one in &asked.choices {
                let kind = format!("{:?}", one.kind);
                *told.kinds.entry(kind).or_default() += 1;
            }
            if how == "dice" {
                let kept = bot.keep();
                // One change for each question, in turn.
                let all = &asked.choices[0].nudges;
                let one = all.get(told.waits.len() % all.len().max(1)).cloned();
                let changed = |bot: &Together| {
                    let one = one.as_slice();
                    (!one.is_empty()).then(|| bot.nudge(&asked.id, 0, one))
                };
                let here = changed(&bot);
                let (again, there) = engine::with_other_dice(seed ^ 0x5eed_4a11, || {
                    let mut again = Together::again(&game, &kept).expect("its own memory");
                    let turn = again.go_on(&game);
                    (turn.proposal.map(|one| again.whole(one)), changed(&again))
                });
                if again.as_ref() != Some(&asked) || here != there {
                    panic!(
                        "with other dice on {:?}: {again:#?}\nand not {asked:#?}\n{here:?}\n{there:?}",
                        game.date()
                    );
                }
            }
            if person && dice.below(10) == 0 && game.asked().is_none() && act(&mut game, &mut dice)
            {
                own += 1;
                // It was asked before that: now it may be another question.
                let since = Instant::now();
                let gone = bot.answer(&game, &asked.id, Answer::Take(0));
                assert_eq!(gone, Err(Refused::Gone));
                turn = bot.go_on(&game);
                wait = since.elapsed().as_secs_f64();
                give(&mut game, &turn);
                continue;
            }
            let answer = match person {
                true => answer(&bot, &asked, &mut dice, &mut told),
                false if how == "fifth" && told.waits.len().is_multiple_of(5) => {
                    // The bot's own stands first, and to wait second.
                    match asked.choices.len() {
                        0..=2 => Answer::Take(0),
                        more => Answer::Take(2 + dice.below(more - 2)),
                    }
                }
                false => Answer::Take(0),
            };
            let since = Instant::now();
            turn = match bot.answer(&game, &asked.id, answer.clone()) {
                Ok(turn) => turn,
                Err(why) => panic!("{why:?} to {answer:?} of {asked:#?}"),
            };
            told.takes.push(since.elapsed().as_secs_f64());
            give(&mut game, &turn);
            if turn.goes_on {
                if how == "kept" {
                    let kept = serde_json::from_str(&bot.keep().to_string()).expect("just written");
                    bot = Together::again(&game, &kept).expect("its own memory");
                }
                turn = bot.go_on(&game);
                give(&mut game, &turn);
            }
            wait = since.elapsed().as_secs_f64();
        }
        assert_eq!(bot.digest(), game.state_digest(), "on {:?}", game.date());
        // To the first of the next month, or to where the map asks something.
        let at = game.tick();
        if at.is_multiple_of(month) {
            told.months += 1;
            told.months_asked += usize::from(asked_now);
            let decided = game.outcome() != Outcome::Pending || game.company_lost().is_some();
            if game.finished() || decided {
                break;
            }
        }
        let mut next = (at / month + 1) * month;
        if person && dice.below(8) == 0 && next - at > 12 {
            // In the middle of a month.
            game.step_ticks(11);
            if game.asked().is_none() && act(&mut game, &mut dice) {
                own += 1;
                continue;
            }
            next = (game.tick() / month + 1) * month;
        }
        if game.asked().is_none() {
            game.step_ticks(next - game.tick());
        }
    }
    let digest = game
        .state_digest()
        .map(|byte| format!("{byte:02x}"))
        .concat();
    told.waits.sort_by(f64::total_cmp);
    told.wholes.sort_by(f64::total_cmp);
    told.takes.sort_by(f64::total_cmp);
    told.nudge_waits.sort_by(f64::total_cmp);
    let part_of = |all: &[f64], part: f64| {
        let nth = (all.len() as f64 * part) as usize;
        all.get(nth.min(all.len().saturating_sub(1))).copied()
    };
    let at = |part: f64| part_of(&told.waits, part);
    let nudge = |part: f64| part_of(&told.nudge_waits, part);
    let asked: BTreeMap<_, _> = (told.asked.iter())
        .map(|(area, all)| {
            let mean = all.iter().sum::<usize>() as f64 / all.len() as f64;
            (area, json!([all.len(), mean]))
        })
        .collect();
    println!(
        "{}",
        json!({
            "map": map, "seed": seed, "how": how, "state": digest,
            "outcome": game.outcome().describe(), "worth": game.net_worth(), "months": told.months,
            "months_asked": told.months_asked, "asked": asked, "kinds": told.kinds,
            "answers": told.answers, "nudges": told.nudges, "own": own,
            "wait_median": at(0.5), "wait_nine_of_ten": at(0.9), "wait_longest": at(1.0),
            "take_median": part_of(&told.takes, 0.5), "take_longest": part_of(&told.takes, 1.0),
            "whole_median": part_of(&told.wholes, 0.5), "whole_longest": part_of(&told.wholes, 1.0),
            "nudge_median": nudge(0.5), "nudge_nine_of_ten": nudge(0.9), "nudge_longest": nudge(1.0),
            "waits": told.waits.len(), "seconds": begun.elapsed().as_secs_f64(),
        })
    );
}
