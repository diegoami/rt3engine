//! What a player and the bot said to each other in games that were played together (#776), for
//! whoever improves the bot: how often each kind of question was answered how, and each choice
//! that was taken in place of the bot's own.
//!
//!   record GAME.json ...    a kept game, or a folder's `session.json`, each with its record

use std::collections::BTreeMap;
use std::path::Path;

use rt3ctl::whose;
use serde_json::Value;

/// What was answered, in a word.
fn answer(line: &Value) -> &'static str {
    let answer = &line["answer"];
    match answer {
        Value::String(_) => "none of these",
        _ if answer.get("all").is_some() => "all of the month",
        _ if answer.get("changed").is_some() => "changed",
        _ => match taken(line).map(|one| one["kind"].as_str()) {
            Some(Some("Own")) => "the bot's own",
            Some(Some("Wait")) => "waited",
            _ => "another",
        },
    }
}

/// The choice that was taken, changed or not.
fn taken(line: &Value) -> Option<&Value> {
    let nth = line["answer"]
        .as_object()?
        .values()
        .find_map(Value::as_u64)?;
    line["choices"].get(nth as usize)
}

fn told(one: &Value) -> String {
    let sum = |name: &str| one[name].as_f64().map(|sum| format!("${:.0}K", sum / 1e3));
    let [price, a_year] = ["price", "a_year"].map(|name| sum(name).unwrap_or("-".to_string()));
    format!(
        "{} ({price}, {a_year} a year)",
        one["name"].as_str().unwrap_or("?")
    )
}

fn main() {
    let mut count: BTreeMap<(String, &str), usize> = BTreeMap::new();
    for game in std::env::args().skip(1) {
        println!("{game}: {:?}", whose::played(Path::new(&game)));
        for line in whose::lines(Path::new(&game)) {
            if line["what"] != "asked" {
                continue;
            }
            let title = line["title"].as_str().unwrap_or("?").to_string();
            let said = answer(&line);
            let own = &line["choices"][0];
            if let (false, Some(taken)) = (said == "the bot's own", taken(&line)) {
                let changes = line["answer"]["nudges"].to_string();
                let changes = if said == "changed" {
                    changes
                } else {
                    String::new()
                };
                let date = line["date"].as_str().unwrap_or("?");
                println!("  {date}, {title}: {said}: {} {changes}", told(taken));
                println!("      the bot's own: {}", told(own));
            }
            *count.entry((title, said)).or_default() += 1;
        }
    }
    for ((title, said), many) in count {
        println!("{many:5}  {title}: {said}");
    }
}
