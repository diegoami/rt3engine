//! What the map says and asks, in the words the window shows
//! (`docs/evidence/scenario-effects-v1.md`, #397). The texts are the map's own; what
//! stands in brackets in them is written out as the original writes it
//! (`0x00430560`).

use std::rc::Rc;

use engine::effects::LeftOut;
use engine::money::{Loss, MoneyNews};
use engine::session::{CityNews, CompanyNews, RivalView, Said, Session, Voice, Vote};
use rt3_kit::events::kind::{Action, Belongings, Measure, Owner};
use rt3_kit::events::scenario::{Display, ScenarioEvent};
use rt3_kit::events::text::{self, Form, Part};

use crate::skin::Skin;

/// Declared: a session's company has no name of its own, but for one that was taken over
/// with its railway, and its player has none yet.
const COMPANY: &str = "Your Railroad";
const PLAYER: &str = "The Chairman";
const UNKNOWN: &str = "(not known)";

/// The name of the player's company: the one they gave it, or that of the railway they took
/// over. Another has none.
pub(crate) fn own_name(session: &Session) -> Option<&str> {
    let taken = || session.railways().and_then(|all| all.own.as_ref());
    session
        .company_name()
        .or_else(|| taken().map(|own| own.name.as_str()))
}

/// What kind of thing was said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Dialog,
    Choice,
    Newspaper,
    /// Something said in a corner, which stops nothing.
    Message,
}

/// About so many letters of an answer are told to one who watches.
const ANSWER: usize = 60;

/// An answer of a choice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub words: String,
    /// What of it this version leaves out.
    pub note: Option<String>,
}

/// One thing the player was told or asked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Card {
    pub kind: Kind,
    /// `March 1893`.
    pub date: String,
    /// A newspaper's headline.
    pub title: Option<String>,
    pub words: String,
    /// What it did in the original and does not here.
    pub note: Option<String>,
    pub answers: Vec<Answer>,
    /// The answer given, by its place among them.
    pub answered: Option<usize>,
}

impl Card {
    /// Its first words, for a list.
    pub fn line(&self) -> String {
        let words = self.title.as_deref().unwrap_or(&self.words);
        let first = words.lines().find(|line| !line.trim().is_empty());
        first.unwrap_or_default().trim().to_string()
    }
}

/// Everything said so far, as the window takes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct News {
    /// The game has the map's news at all.
    pub kept: bool,
    pub cards: Rc<Vec<Card>>,
    /// How many of them there were when the game was opened, which were read
    /// then. The one that waits for an answer is not among them.
    pub read: usize,
    /// The last card waits for an answer.
    pub asks: bool,
    /// The map's own lines about how the game stands.
    pub status: Vec<String>,
    /// The page of how long things last, read with them.
    pub lasting: Vec<String>,
}

fn latin1(bytes: &[u8]) -> String {
    let shown = bytes
        .iter()
        .filter(|byte| **byte == b'\n' || **byte >= 32 && **byte != 127);
    shown.map(|byte| char::from(*byte)).collect()
}

pub use rt3ctl::goal::grouped;

fn dollars(value: i64) -> String {
    let sum = grouped(value.saturating_abs());
    if value < 0 {
        format!("-${sum}")
    } else {
        format!("${sum}")
    }
}

/// Whether a kind is counted in dollars (the byte at `+0x4b` of its row is 2).
fn is_money(measure: Measure) -> bool {
    matches!(
        measure,
        Measure::PlayerCash
            | Measure::GameRevenue(_)
            | Measure::CompanyCash
            | Measure::CompanyDebt
            | Measure::CompanyTotalAssets
            | Measure::CompanyBookValue
            | Measure::CompanyRevenue(_)
            | Measure::CompanyProfit(_)
            | Measure::CompanyIndustryProfit(_)
            | Measure::PlayerStockValue
            | Measure::PlayerNetWorth
            | Measure::TerritoryRevenue(..)
    )
}

/// A value in the form its text asks for. The words of yes and no are the
/// installation's own, by their numbers.
fn value(measure: Measure, form: Form, value: Option<i64>, skin: Option<&Skin>) -> String {
    let Some(value) = value else {
        return UNKNOWN.to_string();
    };
    let either = |id: i64, words: [&str; 2]| {
        let which = usize::from(value == 0);
        let own = skin.and_then(|skin| skin.string(id + which as i64));
        own.unwrap_or_else(|| words[which].to_string())
    };
    match form {
        Form::Own if measure.is_flag() => either(1742, ["TRUE", "FALSE"]),
        Form::Own if is_money(measure) => dollars(value),
        Form::Own => match measure {
            // A year has no comma.
            Measure::CurrentYear | Measure::StartYear | Measure::CurrentYearMonth => {
                value.to_string()
            }
            _ => grouped(value),
        },
        Form::Money => dollars(value),
        Form::YesNo => either(2838, ["Yes", "No"]),
        Form::TrueFalse => either(2840, ["True", "False"]),
        Form::Connected => either(2842, ["Connected", "Unconnected"]),
        Form::Complete => either(2844, ["Complete", "Incomplete"]),
    }
}

/// A text with its values, which it takes from `values` in their order.
fn written(
    text: &[u8],
    said: &Said,
    values: &mut impl Iterator<Item = Option<i64>>,
    session: &Session,
    skin: Option<&Skin>,
) -> String {
    let mut out = String::new();
    for part in text::parts(text) {
        let (measure, form) = match part {
            Part::Words(words) => {
                out.push_str(&latin1(words));
                continue;
            }
            Part::Value { measure, form } => (measure, form),
        };
        let now = values.next().flatten();
        let name = match measure {
            Measure::Name(Owner::Company) => own_name(session).unwrap_or(COMPANY).to_string(),
            Measure::Name(Owner::Player) => PLAYER.to_string(),
            Measure::Name(Owner::Territory) => {
                let map = session.territories();
                let territory = said.subject.territory;
                let one = map.zip(territory).and_then(|(map, id)| map.get(id));
                one.map_or_else(|| UNKNOWN.to_string(), |one| one.name.clone())
            }
            _ => value(measure, form, now, skin),
        };
        out.push_str(&name);
    }
    out.trim().to_string()
}

/// How the player reads what an effect changes, or `None` for one nobody sees.
fn effect(one: &LeftOut) -> &'static str {
    match one.action {
        Action::PlayerCash => "the chairman's own money",
        Action::CompanyTrackPiecesBuildable => "a limit on how much track may be laid",
        Action::Destroy(what) => match what {
            Belongings::All => "the destruction of what stands there",
            Belongings::Track => "damage to track",
            Belongings::Trains => "the loss of trains",
            Belongings::Stations => "damage to stations",
            Belongings::Buildings => "damage to buildings",
        },
        Action::Confiscate(_) => "taking a company's property",
        Action::RetireTrains => "the loss of trains",
        Action::DeactivateCompany | Action::DeactivatePlayer | Action::HumanControl => {
            "what becomes of other companies"
        }
        Action::StartStorm => "the sight of it",
        Action::CargoPrice(_) | Action::CargoProduction(_) => "passengers, mail and troops",
        Action::AddBuilding(_) => "a new building",
        Action::Modifier(what) => match what {
            "stock-price" | "merger-premium" => "the prices of shares",
            "credit-rating" | "prime-rate" => "loans and their interest",
            "company-overhead" => "a company's overhead",
            "tunnel-cost" => "the price of tunnels",
            "load-unload-time" => "the time trains take to load",
            "bulldoze-cost" => "the price of bulldozing",
            "hotel-revenue" | "tavern-revenue" | "restaurant-revenue" => "hotels and taverns",
            what if what.ends_with("fuel-cost") => "the cost of fuel",
            what if what.ends_with("reliability") => "breakdowns",
            what if what.ends_with("-power") => "the power of locomotives",
            what if what.ends_with("acceleration") => "how fast trains gather speed",
            what if what.ends_with("-use") => "oil, sand and water",
            _ => "something else",
        },
        _ => "something else",
    }
}

/// The note under a text whose effects are not all here, or `None`.
fn note(left_out: &[LeftOut]) -> Option<String> {
    let mut words: Vec<&str> = Vec::new();
    for one in left_out.iter().map(effect) {
        if !words.contains(&one) {
            words.push(one);
        }
    }
    let (last, more) = words.split_last()?;
    let list = if more.is_empty() {
        last.to_string()
    } else {
        format!("{} and {last}", more.join(", "))
    };
    Some(format!("Not in this version: {list}."))
}

/// The choice of the event `said` is about, answers and all.
fn answers(event: &ScenarioEvent, session: &Session) -> Vec<Answer> {
    let count = engine::rules::answers(event);
    let answers = event.answers.iter().take(count).enumerate();
    answers
        .map(|(index, words)| Answer {
            words: latin1(words).trim().to_string(),
            note: note(&session.left_out_of(event, index + 1)),
        })
        .collect()
}

/// Who runs a company, as the window names them.
pub type Who<'a> = &'a dyn Fn(&RivalView) -> Option<String>;

/// The words of an answer to the map's open question, in few: its first sentence, cut at a word.
pub(crate) fn answer(session: &Session, answer: usize) -> Option<String> {
    let event = session.asked()?.event;
    let all = answers(event, session);
    let words = &all.get(answer.checked_sub(1)?)?.words;
    let words = words
        .split(['\r', '\n'])
        .find(|line| !line.trim().is_empty())?;
    let first = words.split_once(". ").map_or(words, |(first, _)| first);
    let first = first.trim().trim_end_matches('.');
    let mut short = String::new();
    for word in first.split_whitespace() {
        if short.chars().count() + word.chars().count() >= ANSWER {
            return Some(format!("{}...", short.trim_end_matches(',')));
        }
        short = format!("{short}{}{word}", if short.is_empty() { "" } else { " " });
    }
    Some(short).filter(|short| !short.is_empty())
}

/// What was said, for the window.
pub fn card(said: &Said, session: &Session, skin: Option<&Skin>, who: Who) -> Card {
    let date = said.date.to_string();
    let event = match said.voice {
        Voice::Event(id) => session.event(id),
        Voice::Economy { from, to } => return economy(date, from, to, skin),
        Voice::Money(news) => return of_money(date, news, session),
        Voice::Company(news) => return of_company(date, news, session, (who, skin)),
        Voice::Closed(works) => return closed(date, works, session),
        Voice::City(news) => return of_city(date, news, session, skin),
    };
    let Some(event) = event else {
        return Card::default();
    };
    let mut values = said.values.iter().copied();
    let text = written(&event.text, said, &mut values, session, skin);
    let more = written(&event.headline, said, &mut values, session, skin);
    let kind = match event.display {
        Display::Newspaper => Kind::Newspaper,
        Display::Choice if engine::rules::answers(event) > 0 => Kind::Choice,
        Display::Message => Kind::Message,
        _ => Kind::Dialog,
    };
    // A newspaper's first text is its headline.
    let (title, words) = match kind {
        Kind::Newspaper => (Some(text), more),
        _ => (None, text),
    };
    Card {
        kind,
        date,
        title,
        words,
        note: note(&said.left_out),
        answers: if kind == Kind::Choice {
            answers(event, session)
        } else {
            Vec::new()
        },
        answered: said.answer.map(|answer| answer - 1),
    }
}

/// The original's own newspaper for a change of the economy: ten pairs of strings
/// by the state it came to, falling and rising (`0x00620c70`).
fn economy(date: String, from: usize, to: usize, skin: Option<&Skin>) -> Card {
    const STATES: [&str; 5] = ["a depression", "a recession", "normal", "good", "a boom"];
    let id = 2646 + 2 * (if to >= from { to + 3 } else { to }) as i64;
    let own = |id| skin.and_then(|skin| skin.string(id));
    let turn = if to > from { "improves" } else { "worsens" };
    let title = own(id).unwrap_or_else(|| format!("The economy {turn}"));
    let words = own(id + 1).unwrap_or_else(|| format!("It is now {}.", STATES[to.min(4)]));
    let moved = if to > from { "more" } else { "less" };
    Card {
        kind: Kind::Newspaper,
        date,
        title: Some(title),
        words: format!("{words}\nFreight is made and paid {moved}, and track costs {moved}."),
        ..Card::default()
    }
}

/// An industry that a station of the company's reaches is gone (declared wording; no such
/// news was found in the original). It is said in the corner and stops nothing.
fn closed(date: String, works: usize, session: &Session) -> Card {
    let Some((one, at)) = session.closed_industry(works) else {
        return Card::default();
    };
    let away = |town: &&engine::session::Place| engine::track::distance(town.at, at);
    let towns = session.places().iter();
    let near = towns.min_by(|a, b| away(a).total_cmp(&away(b)));
    let near = near.map_or_else(String::new, |town| format!(" near {}", town.name));
    Card {
        kind: Kind::Message,
        date,
        words: format!("The {}{near} has closed.", one.label.to_lowercase()),
        ..Card::default()
    }
}

/// What a city offers to who connects it, and who got it: in the words of the installation,
/// or in ours where it has none.
fn of_city(date: String, news: CityNews, session: &Session, skin: Option<&Skin>) -> Card {
    let named = |city: usize| session.places()[city].name.clone();
    let sum = |sum: i64| crate::host::money(sum as f64);
    let own = |id: i64, plain: &str, parts: &[String]| {
        let words = skin.and_then(|skin| skin.string(id));
        let words = words.unwrap_or_else(|| plain.to_string());
        let parts = parts.iter().enumerate();
        parts.fold(words, |words, (at, part)| {
            words.replace(&format!("%{}", at + 1), part)
        })
    };
    let mine = own_name(session).unwrap_or("Your company").to_string();
    let (kind, words) = match news {
        CityNews::Offers { city, sum: offered } => (
            Kind::Message,
            own(
                264,
                "%1 promises %2 to whoever joins it by rail first.",
                &[named(city), sum(offered)],
            ),
        ),
        CityNews::Paid {
            city,
            sum: paid,
            company,
        } => {
            let rivals = session.rivals();
            let theirs = rivals.iter().find(|one| Some(one.id) == company);
            let who = theirs.map_or(mine, |one| one.name.to_string());
            (
                Kind::Message,
                own(
                    340,
                    "%1 joined %3 first and was paid %2 for it.",
                    &[who, sum(paid), named(city)],
                ),
            )
        }
        CityNews::NotYet { city, sum: offered } => (
            Kind::Message,
            own(
                2921,
                "%1 stands in %2 now. The %3 come once track leads from there to a station in \
                 a second city.",
                &[mine, named(city), sum(offered)],
            ),
        ),
    };
    Card {
        kind,
        date,
        words,
        ..Card::default()
    }
}

/// What the original tells of a character, by the name: its strings have the lives in the
/// order of the names.
fn life(skin: &Skin, name: &str) -> Option<String> {
    const LIVES: i64 = 2494;
    let mut all = 1..rt3_kit::rivals::CHARACTERS as i64;
    let named = |id: &i64| skin.string(rt3_kit::rivals::CHARACTER_NAMES + id);
    let id = all.find(|id| named(id).is_some_and(|one| one.trim() == name))?;
    let words = skin.string(LIVES + id)?;
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    (!words.is_empty()).then_some(words)
}

/// What may be done with another company's line.
pub(crate) fn joining(session: &Session) -> &'static str {
    match session.shares_track() {
        true => {
            "You can join your track to its line and run to its stations. It then gets a part of \
             what those trips bring."
        }
        false => "You can lay track across its line, but not join it.",
    }
}

/// What the board, the bank or the broker did (declared wording; the original has a
/// dialog for each of these).
fn of_money(date: String, news: MoneyNews, session: &Session) -> Card {
    let goes_on = session.goes_on_without_a_company();
    let lost = if goes_on {
        ""
    } else {
        ", and the scenario is lost"
    };
    let another = session.bars().is_some_and(|bars| !bars.another);
    let then = match (goes_on, another) {
        (false, _) => {
            "In this version you cannot found another, so a scenario that was not decided before \
             is lost. You can watch how the others go on, open an earlier save, or begin again."
        }
        (true, true) => {
            "The scenario goes on. With $80,000 to spend you can found another; what your \
             shareholders thought of you decides how much others put into it."
        }
        (true, false) => {
            "The scenario goes on, and this map lets nobody found a second company. With a tenth \
             of the shares of another you can ask to be its chairman."
        }
    };
    let sum = |sum: i64| crate::host::money(sum as f64);
    let name_of = |company: u32| {
        let rivals = session.rivals();
        let one = rivals.iter().find(|one| one.id == company);
        one.map_or_else(|| "another company".to_string(), |one| one.name.to_string())
    };
    let (kind, words) = match news {
        MoneyNews::DividendCut { cents } => (
            Kind::Dialog,
            format!(
                "Your board finds the company too weak for its dividend, and lowers it to {} a \
                 share, a year.",
                crate::host::cents(cents)
            ),
        ),
        MoneyNews::DividendSuspended => (
            Kind::Dialog,
            "Your board finds the company too weak to pay a dividend, and stops it. You can set \
             one again when things go better."
                .to_string(),
        ),
        MoneyNews::Split { into } => (
            Kind::Dialog,
            format!(
                "The shares of your company were dear, and are split: everybody has {into} for \
                 each one now, and each is worth less by as much. Nobody gains or loses by it."
            ),
        ),
        MoneyNews::BondsDue {
            count: 1,
            sum: owed,
        } => (
            Kind::Dialog,
            format!("A bond was due, and your company repaid {}.", sum(owed)),
        ),
        MoneyNews::BondsDue { count, sum: owed } => (
            Kind::Dialog,
            format!(
                "{count} bonds were due, and your company repaid {}.",
                sum(owed)
            ),
        ),
        MoneyNews::Bonus { sum: paid } => (
            Kind::Message,
            format!(
                "A good year: the company pays you {} besides your salary.",
                sum(paid)
            ),
        ),
        MoneyNews::MarginCall { short } if session.stakes().iter().any(|one| one.1 < 0) => (
            Kind::Dialog,
            format!(
                "Your broker calls. What you have no longer covers what you borrowed and the \
                 shares you sold short: {} is missing. Buy those back, sell others, or find the \
                 money, by the end of next month. After that the broker does it for you.",
                sum(short)
            ),
        ),
        MoneyNews::MarginCall { short } => (
            Kind::Dialog,
            format!(
                "Your broker calls. Your shares are worth too little for what you borrowed: {} is \
                 missing. Sell shares, or find the money, by the end of next month. After that \
                 the broker sells them for you.",
                sum(short)
            ),
        ),
        MoneyNews::SoldByBroker { shares } => (
            Kind::Dialog,
            format!(
                "Your broker sold {} thousand of your shares to get the borrowed money back.",
                shares / 1_000
            ),
        ),
        MoneyNews::SoldOthersByBroker { company, shares } => (
            Kind::Dialog,
            format!(
                "Your broker sold {} thousand of your shares of {} to get the borrowed money back.",
                shares / 1_000,
                name_of(company)
            ),
        ),
        MoneyNews::BoughtBackByBroker { company, shares } => (
            Kind::Dialog,
            format!(
                "Your broker bought back {} thousand shares of {} that you had sold short, because \
                 you no longer had enough to cover them.",
                shares / 1_000,
                name_of(company)
            ),
        ),
        MoneyNews::Squeezed { company, shares } => (
            Kind::Dialog,
            format!(
                "Too few shares of {} are left with the public, and those you sold short were \
                 called back. You had to buy {} thousand at today's price.",
                name_of(company),
                shares / 1_000
            ),
        ),
        MoneyNews::ShareholdersWarn => (
            Kind::Dialog,
            format!(
                "Your shareholders are angry: two bad years, one after the other. They give you \
                 one year to do better, or they dismiss you{lost}.\n\nThey look at the profit \
                 and at the price of a share. Give up trains and track that lose money, and pay \
                 a dividend if you can. Nobody can dismiss you while you have half of all shares \
                 yourself."
            ),
        ),
        MoneyNews::CreditorsWarn => (
            Kind::Dialog,
            format!(
                "Those you owe money lose patience: for two years your company had less than \
                 nothing, in cash and in all, and lost more. After one more year like that they \
                 wind it up{lost}.\n\nEarn, sell what costs more than it brings, or go bankrupt \
                 while a judge allows it: that takes away half of the debt."
            ),
        ),
        MoneyNews::CompanyLost(loss) => {
            let lost = crate::host::countries::lost_without_a_company(session);
            let lost = lost.filter(|_| goes_on);
            let lost = lost.map_or(String::new(), |lost| {
                format!(" But without a medal this map is lost {lost}.")
            });
            let (title, words) = match loss {
                Loss::WoundUp => (
                    "Your company is wound up",
                    "Those it owed money sold its trains. Its track and stations stand idle, and \
                     its shares are worth nothing.",
                ),
                Loss::Dismissed => (
                    "Your shareholders dismiss you",
                    "After another bad year they voted you out. The company runs on without you, \
                     and you keep your shares of it.",
                ),
            };
            return Card {
                kind: Kind::Newspaper,
                date,
                title: Some(title.to_string()),
                words: format!(
                    "{words}\n\nWithout a company you cannot build or run trains. {then}{lost}"
                ),
                ..Card::default()
            };
        }
    };
    Card {
        kind,
        date,
        words,
        ..Card::default()
    }
}

/// What happened to another company (declared wording; the original has a line of news for
/// a bankruptcy and a dialog for an end).
fn of_company(
    date: String,
    news: CompanyNews,
    session: &Session,
    (runs, skin): (Who, Option<&Skin>),
) -> Card {
    let rivals = session.rivals();
    let of = |company: u32| rivals.iter().find(|one| one.id == company);
    let named = |company: u32| of(company).map_or("A company", |one| one.name);
    let town = |place: usize| {
        let place = session.places().get(place);
        place.map_or("a town", |place| place.name.as_str())
    };
    let (title, words) = match news {
        CompanyNews::Bankrupt { company } => (
            format!("{} is bankrupt", named(company)),
            "It keeps its railway and runs on. Half of what it owed on bonds is gone, and so is \
             its cash."
                .to_string(),
        ),
        CompanyNews::Ended { company, failed } => {
            let why = match failed {
                true => "It lost money for years, and its creditors wind it up. ",
                false => "",
            };
            let track = of(company).is_some_and(|one| one.miles > 0);
            let left = match track {
                true => {
                    if session.deals_in_others() {
                        "Its trains are gone. What is left of its track and stations stands idle \
                         on the map, and your company can buy it: the button with the people \
                         lists every company."
                    } else {
                        "Its trains are gone. What is left of its track and stations stands idle \
                         on the map: you can lay track across it, and in this version nobody can \
                         buy it."
                    }
                }
                false => "Nothing of its railway is left.",
            };
            (
                format!("{} is no more", named(company)),
                format!("{why}{left}"),
            )
        }
        CompanyNews::Founded { company, towns } => {
            let [from, to] = towns.map(town);
            let who = of(company).and_then(runs);
            let line = match of(company).is_some_and(|one| one.stations.is_empty()) {
                true => format!("The {} has no line yet.", named(company)),
                false => format!(
                    "The {} opens its first line, from {from} to {to}. Its trains take goods, \
                     passengers and mail from the towns it serves, as yours do. {}",
                    named(company),
                    joining(session)
                ),
            };
            let life = who.as_deref().and_then(|name| life(skin?, name));
            let line = match life {
                Some(life) => format!("{line}\n\n{life}"),
                None => line,
            };
            (
                format!(
                    "{} founds a company",
                    who.as_deref().unwrap_or("A chairman")
                ),
                line,
            )
        }
        CompanyNews::Voted { vote, .. } => {
            let vote = session.votes().get(vote);
            vote.map_or_else(Default::default, of_a_vote)
        }
        CompanyNews::Salvaged { company, price } => (
            format!("You buy the railway of {}", named(company)),
            format!(
                "For {} its track and stations are yours. It has no trains any more: buy some, \
                 and send them where they are needed.",
                crate::host::money(price as f64)
            ),
        ),
        // Said in the corner: it stops nothing, and the list keeps it.
        CompanyNews::Opened { company, towns } => {
            let [from, to] = towns.map(town);
            return Card {
                kind: Kind::Message,
                date,
                words: format!("{} opens a line from {from} to {to}.", named(company)),
                ..Card::default()
            };
        }
    };
    Card {
        kind: Kind::Newspaper,
        date,
        title: Some(title),
        words,
        ..Card::default()
    }
}

/// How the shareholders of a company voted on the player's offer, and what follows.
fn of_a_vote(vote: &Vote) -> (String, String) {
    let shares = |count: i64| grouped(count);
    let mut lines = vec![match vote.chair {
        true => format!(
            "You asked for its chair. It has {} shares. {} were for you, and it takes more than \
             half.",
            shares(vote.shares),
            shares(vote.votes)
        ),
        false => format!(
            "You offered ${} for each of its {} shares. {} were for it, and it takes more than \
             half.",
            vote.price,
            shares(vote.shares),
            shares(vote.votes)
        ),
    }];
    let [public, yes] = vote.public;
    if public > 0 {
        lines.push(format!(
            "Of the public's {}: {}.",
            shares(public),
            shares(yes)
        ));
    }
    for (name, held, agrees) in &vote.players {
        let how = match (vote.chair, *agrees) {
            (true, true) => "for you",
            (true, false) => "against you",
            (false, true) => "for it",
            (false, false) => "against it",
        };
        lines.push(format!("{name}, {} shares: {how}.", shares(*held)));
    }
    let follows = match vote.carried {
        true if vote.chair => {
            "You run it now, with its track, stations, trains, cash and debts. Its trains keep \
             their stops: look through them. The company you ran goes on without a chairman, and \
             your cash and all your shares are still yours. Undo does not reach it."
        }
        false if vote.chair => {
            "You stay where you are, and can ask again in a year. More shares help, and so do \
             good years of your own company and bad ones of theirs."
        }
        true => {
            "Its track, stations, trains, cash and debts are yours now. Its trains keep their \
             stops: look through them, and join its lines to yours. Undo does not reach it."
        }
        false => {
            "Nothing was paid. Your bankers let you ask again in a year. A higher price brings \
             more of the public, and so do good years of your own company."
        }
    };
    lines.push(String::new());
    lines.push(follows.to_string());
    let title = match vote.carried {
        true if vote.chair => format!("You are chairman of {}", vote.name),
        false if vote.chair => format!("{} keeps its chairman", vote.name),
        true => format!("{} is yours", vote.name),
        false => format!("{} is not for sale", vote.name),
    };
    (title, lines.join("\n"))
}

/// The map's status lines as they are now, a paragraph for each.
pub fn status(session: &Session, skin: Option<&Skin>) -> Vec<String> {
    let lines = session.status_page().into_iter().filter_map(|said| {
        let Voice::Event(id) = said.voice else {
            return None;
        };
        let event = session.event(id)?;
        let mut values = said.values.iter().copied();
        Some(written(&event.text, &said, &mut values, session, skin))
    });
    let mut lines: Vec<String> = lines.filter(|line| !line.is_empty()).collect();
    lines.extend(offers(session));
    lines
}

/// What the cities offer now to who connects them.
fn offers(session: &Session) -> Option<String> {
    let offers = session.city_offers();
    let offers: Vec<String> = offers
        .map(|(city, sum)| {
            let name = &session.places()[city].name;
            format!("{name} {}", crate::host::money(sum as f64))
        })
        .collect();
    (!offers.is_empty()).then(|| {
        format!(
            "Offered to the first railway that joins the city to another: {}.",
            offers.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_written_in_the_form_its_text_asks_for() {
        let cash = Measure::CompanyCash;
        assert_eq!(value(cash, Form::Own, Some(1_234_567), None), "$1,234,567");
        assert_eq!(value(cash, Form::Own, Some(-5_000), None), "-$5,000");
        assert_eq!(value(cash, Form::Own, None, None), UNKNOWN);
        let year = Measure::CurrentYear;
        assert_eq!(value(year, Form::Own, Some(1893), None), "1893");
        let goal = Measure::Variable(Owner::Company, 1);
        assert_eq!(value(goal, Form::Own, Some(1_200), None), "1,200");
        assert_eq!(value(goal, Form::Connected, Some(0), None), "Unconnected");
        assert_eq!(value(goal, Form::Complete, Some(3), None), "Complete");
        let access = Measure::CompanyHasAccess;
        assert_eq!(value(access, Form::Own, Some(1), None), "TRUE");
    }

    #[test]
    fn a_note_names_each_thing_left_out_once() {
        let one = |action| LeftOut { action, name: None };
        assert_eq!(note(&[]), None);
        let left = [
            one(Action::Modifier("fuel-cost")),
            one(Action::Modifier("steam-fuel-cost")),
            one(Action::Destroy(Belongings::Track)),
        ];
        assert_eq!(
            note(&left).as_deref(),
            Some("Not in this version: the cost of fuel and damage to track.")
        );
    }

    #[test]
    fn bytes_that_are_no_letters_are_left_out() {
        assert_eq!(latin1(b"a\r\n\x01b\xe9"), "a\nb\u{e9}");
    }

    #[test]
    fn the_economys_paper_says_which_way_it_went() {
        let rise = economy("March 1893".to_string(), 1, 2, None);
        assert_eq!(rise.line(), "The economy improves");
        let fall = economy("March 1893".to_string(), 1, 0, None);
        assert!(fall.words.starts_with("It is now a depression."));
    }
}
