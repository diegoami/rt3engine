//! Who gave each order of a game, and what a player and the bot said to each other on the way
//! (#776): a file beside the game with a line for each, which is only ever added to. The lists
//! keep games played alone, together and by the bot apart by it, the log and a film say whose
//! each order was, and `examples/record.rs` reads it for whoever improves the bot.

use std::io::Write;
use std::path::{Path, PathBuf};

use engine::session::Session;
use serde_json::{json, Value};

use crate::diary::Diary;
use crate::player::together::{Answer, Proposal};

/// The version of the bot that plays beside a player, for what is written about it.
pub fn bot_version() -> u32 {
    crate::player::BOT_VERSION
}

/// Who gave an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    You,
    /// The bot proposed it, and the player took it.
    Taken,
    /// The bot, without asking.
    Bot,
}

impl Whose {
    fn word(self) -> &'static str {
        match self {
            Whose::You => "you",
            Whose::Taken => "taken",
            Whose::Bot => "bot",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Whose::You => "By you.",
            Whose::Taken => "Proposed by the bot, taken by you.",
            Whose::Bot => "By the bot itself.",
        }
    }
}

/// How a game was played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Played {
    /// By a person alone.
    #[default]
    Alone,
    /// By a person with the bot beside them.
    Together,
    /// By the bot, wholly or for a part of it.
    Bot,
}

/// Who gave the orders of a game, from which on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hands {
    spans: Vec<(usize, Whose)>,
}

impl Hands {
    /// Whose an order was, by its place; `None` where all were of one.
    pub fn of(&self, order: usize) -> Option<Whose> {
        let at = |order: usize| {
            let after = self.spans.partition_point(|(from, _)| *from <= order);
            let last = after.checked_sub(1).map(|index| self.spans[index].1);
            last.unwrap_or(Whose::You)
        };
        let mixed = self.spans.iter().any(|(_, whose)| *whose != at(0));
        mixed.then(|| at(order))
    }

    fn from(&mut self, order: usize, whose: Whose) {
        // What was written of orders that the game no longer has gives way.
        self.spans.retain(|(from, _)| *from < order);
        if self.spans.last().map(|one| one.1) != Some(whose) {
            self.spans.push((order, whose));
        }
    }
}

/// Where the record of a kept game is.
pub fn path_beside(checkpoint: &Path) -> PathBuf {
    match checkpoint.file_name() {
        Some(name) if name == "session.json" => checkpoint.with_file_name("played-together.jsonl"),
        _ => checkpoint.with_extension("record"),
    }
}

/// The lines beside a kept game. One that was cut off in the writing is passed by.
pub fn lines(checkpoint: &Path) -> Vec<Value> {
    let text = std::fs::read_to_string(path_beside(checkpoint)).unwrap_or_default();
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Adds lines to it.
pub fn append(checkpoint: &Path, lines: &[String]) -> std::io::Result<()> {
    if lines.is_empty() {
        return Ok(());
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path_beside(checkpoint))?;
    file.write_all((lines.join("\n") + "\n").as_bytes())
}

/// Has a game that is made from another as it is go on with the other's record.
pub fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let from = path_beside(from);
    match from.is_file() {
        true => std::fs::copy(from, path_beside(to)).map(|_| ()),
        false => Ok(()),
    }
}

fn head(what: &str, session: &Session) -> Value {
    json!({
        "what": what,
        "tick": session.tick(),
        "date": session.date().map(|date| date.to_string()),
        "orders": session.orders().len(),
    })
}

/// The bot is beside the player from here, or not any more.
pub fn beside(session: &Session, is: bool) -> String {
    head(if is { "together" } else { "alone" }, session).to_string()
}

/// The player did not wait for what the bot thought, and played a month without it.
pub fn without(session: &Session, seconds: u64) -> String {
    let mut line = head("without", session);
    line["seconds"] = json!(seconds);
    line.to_string()
}

/// Who gave the last orders of a game, and what the bot says that it did by itself.
pub fn gave(session: &Session, whose: &[Whose], did: &[String]) -> String {
    let mut runs: Vec<(Whose, usize)> = Vec::new();
    for one in whose {
        match runs.last_mut().filter(|(last, _)| last == one) {
            Some((_, many)) => *many += 1,
            None => runs.push((*one, 1)),
        }
    }
    let mut line = head("gave", session);
    line["first"] = json!(session.orders().len() - whose.len());
    line["by"] = runs
        .iter()
        .map(|(one, many)| json!([one.word(), many]))
        .collect();
    line["did"] = json!(did);
    line.to_string()
}

/// What was offered and what the player said to it. `asks` is how much they want to be asked, and
/// `all` that they left the rest of the month to the bot with it.
pub fn answered(
    session: &Session,
    proposal: &Proposal,
    asks: &str,
    answer: &Answer,
    all: bool,
) -> String {
    let choices = proposal.choices.iter().map(|one| {
        json!({
            "kind": format!("{:?}", one.kind),
            "name": one.name,
            "words": one.words,
            "price": one.price,
            "a_year": one.a_year,
            "medal": one.medal,
            "orders": one.orders.len(),
        })
    });
    let mut line = head("asked", session);
    line["area"] = json!(format!("{:?}", proposal.area));
    line["title"] = json!(proposal.title);
    line["asks"] = json!(asks);
    line["choices"] = choices.collect();
    line["more"] = json!(proposal.more);
    line["answer"] = match answer {
        Answer::Take(nth) if all => json!({"all": nth}),
        Answer::Take(nth) => json!({"take": nth}),
        Answer::Changed(nth, nudges) => {
            let nudges: Vec<String> = nudges.iter().map(|one| format!("{one:?}")).collect();
            json!({"changed": nth, "nudges": nudges})
        }
        Answer::No => json!("no"),
    };
    line.to_string()
}

/// Who gave the orders of a kept game, by its record and by the bot's diary.
pub fn hands(checkpoint: &Path) -> Hands {
    let mut hands = Hands::default();
    // Where the whole game goes to the bot or comes back, by the orders there were.
    let mut whole: Vec<(usize, Whose)> = Vec::new();
    if Diary::is_beside(checkpoint) {
        let diary = Diary::of(checkpoint);
        if diary.is_of_the_bots_own() {
            whole.push((0, Whose::Bot));
        }
        whole.extend(diary.entries().iter().filter_map(|one| {
            let whose = match one.hands_to_the_bot()? {
                true => Whose::Bot,
                false => Whose::You,
            };
            Some((one.after, whose))
        }));
    }
    let mut whole = whole.into_iter().peekable();
    for line in lines(checkpoint).iter().filter(|one| one["what"] == "gave") {
        let Some(mut at) = line["first"].as_u64().map(|first| first as usize) else {
            continue;
        };
        while let Some((from, whose)) = whole.next_if(|(from, _)| *from <= at) {
            hands.from(from, whose);
        }
        for run in line["by"].as_array().into_iter().flatten() {
            let whose = match run[0].as_str() {
                Some("taken") => Whose::Taken,
                Some("bot") => Whose::Bot,
                _ => Whose::You,
            };
            hands.from(at, whose);
            at += run[1].as_u64().unwrap_or(0) as usize;
        }
        // What is not told is the player's.
        hands.from(at, Whose::You);
    }
    for (from, whose) in whole {
        hands.from(from, whose);
    }
    hands
}

/// How a kept game was played, as far as it is written down.
pub fn played(checkpoint: &Path) -> Played {
    // One that has a diary at all was the bot's at some time.
    if Diary::is_beside(checkpoint) {
        return Played::Bot;
    }
    let had = |one: &Value| one["what"] == "gave" || one["what"] == "asked";
    match lines(checkpoint).iter().any(had) {
        true => Played::Together,
        false => Played::Alone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whose_each_order_was_is_read_again() {
        let mut hands = Hands::default();
        assert_eq!(hands.of(3), None, "one person alone");
        hands.from(4, Whose::Taken);
        hands.from(6, Whose::Bot);
        hands.from(7, Whose::You);
        let of = |hands: &Hands| (0..9).map(|one| hands.of(one).unwrap()).collect::<Vec<_>>();
        let (you, taken, bot) = (Whose::You, Whose::Taken, Whose::Bot);
        let all = [you, you, you, you, taken, taken, bot, you, you];
        assert_eq!(of(&hands), all);
        // The game was opened again as it was before: what was written after that gives way.
        hands.from(5, Whose::Bot);
        assert_eq!(of(&hands)[4..], [taken, bot, bot, bot, bot]);
    }

    #[test]
    fn a_line_that_was_cut_off_is_passed_by() {
        let dir = std::env::temp_dir().join(format!("rt3ctl-whose-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let game = dir.join("france-001.json");
        assert_eq!(played(&game), Played::Alone);
        let line = json!({"what": "together", "orders": 0}).to_string();
        append(&game, &[line]).expect("written");
        assert_eq!(played(&game), Played::Alone, "the bot has done nothing yet");
        let line = json!({"what": "gave", "first": 2, "by": [["taken", 1], ["bot", 2]]});
        append(&game, &[line.to_string(), "{\"what\": \"ga".to_string()]).expect("written");
        assert_eq!(played(&game), Played::Together);
        let hands = hands(&game);
        let of: Vec<_> = (0..6).filter_map(|one| hands.of(one)).collect();
        let (you, bot) = (Whose::You, Whose::Bot);
        assert_eq!(of, [you, you, Whose::Taken, bot, bot, you]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
