//! Reproducible, opt-in experiments on the local player seat (#554).
mod batch;
mod guide;
mod replay;
use crate::{
    player::{self, Play, Style},
    profile::{Choice, Source},
    session_cmd,
};
mod beside;
pub(crate) use beside::track_laid;

use engine::{
    rules::Verdict,
    session::{CityNews, Medal, Outcome, Session, SessionOrder, StationSize, Voice},
};
use rt3_kit::events::{kind::Action, scenario::Target};
use serde_json::{json, Value};
use session_cmd::{digest_hex, hex};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Strategy {
    #[default]
    Scripted,
    Objective,
    ObjectiveSeeing,
    ObjectiveOf(u32),
    Freight,
    Investor,
}

/// The number of a version of the bot that is played by its name, `objective-10`.
fn other_version(name: &str) -> Option<u32> {
    let version = name.strip_prefix("objective-")?.parse().ok()?;
    player::BOT_OTHERS.contains(&version).then_some(version)
}

impl Strategy {
    fn name(self) -> String {
        match self {
            Self::Scripted => "scripted".into(),
            Self::Objective => "objective".into(),
            Self::ObjectiveSeeing => "objective-1".into(),
            Self::ObjectiveOf(version) => format!("objective-{version}"),
            Self::Freight => "freight".into(),
            Self::Investor => "investor".into(),
        }
    }
}

fn git_commit() -> Option<&'static str> {
    option_env!("RT3_EXPERIMENT_COMMIT")
        .filter(|value| value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[derive(Default)]
struct Config {
    maps: Vec<String>,
    seeds: Vec<u64>,
    path: Option<PathBuf>,
    output: Option<PathBuf>,
    months: u32,
    ordinary: bool,
    computers: u8,
    strategy: Strategy,
    preferred_answer: Option<String>,
    style: Style,
    workers: usize,
    repeats: usize,
    record: bool,
    keep: Option<usize>,
    /// The bot is made anew each month from what it wrote down.
    anew: bool,
    /// It plays by the mirror, a month at a time from the last day of the month before.
    mirrored: bool,
}
fn positive<T: std::str::FromStr + Default + PartialEq>(s: &str) -> Result<T, String> {
    s.parse()
        .ok()
        .filter(|n| *n != T::default())
        .ok_or_else(|| format!("expected positive integer, got {s}"))
}
impl Config {
    fn parse(mode: &str, args: &[String]) -> Result<Self, String> {
        let mut cfg = Self {
            months: 1200,
            workers: 1,
            repeats: 3,
            ..Default::default()
        };
        let mut seen = BTreeSet::new();
        let mut iter = args.iter();
        while let Some(k) = iter.next() {
            if !seen.insert(k.as_str()) && k != "--scenario" {
                return Err(format!("duplicate option {k}"));
            }
            let mut value = || iter.next().ok_or_else(|| format!("{k} requires a value"));
            match k.as_str() {
                "--all" if mode == "batch" => cfg.maps.extend(
                    include_str!("experiment/scenarios.txt")
                        .lines()
                        .map(String::from),
                ),
                "--scenario" => cfg.maps.push(session_cmd::map_name(value()?)?),
                "--seed" => {
                    for seed in value()?.split(',') {
                        cfg.seeds.push(seed.parse().map_err(err)?)
                    }
                }
                "--path" => cfg.path = Some(value()?.into()),
                "--output" => cfg.output = Some(value()?.into()),
                "--controller" => cfg.strategy = match value()?.as_str() {
                    one if other_version(one).is_some() => {
                        Strategy::ObjectiveOf(other_version(one).unwrap_or_default())
                    }
                    "investor" => Strategy::Investor,
                    "scripted" => Strategy::Scripted,
                    "objective" => Strategy::Objective,
                    "objective-1" => Strategy::ObjectiveSeeing,
                    "freight" => Strategy::Freight,
                    _ => return Err(
                        "choose scripted, objective, objective-1, objective-8, objective-10, objective-11, objective-12, objective-13, objective-15, freight or investor"
                            .into(),
                    ),
                },
                "--computer-players" => cfg.computers = value()?.parse().map_err(err)?,
                "--prefer-answer" => {
                    let answer = value()?.trim().to_lowercase();
                    if answer.is_empty() {
                        return Err("give part of a displayed answer to prefer".into());
                    }
                    cfg.preferred_answer = Some(answer);
                }
                "--ordinary-years" => {
                    cfg.months = positive::<u32>(value()?)?
                        .checked_mul(12)
                        .ok_or("year overflow")?;
                    cfg.ordinary = true;
                }
                "--months" => cfg.months = positive(value()?)?,
                "--cars" => cfg.style.cars = Some(positive::<u8>(value()?)? as usize),
                "--trains" => cfg.style.trains = Some(positive::<u16>(value()?)? as usize),
                "--locomotive" => cfg.style.locomotive = Some(value()?.clone()),
                "--workers" if mode == "batch" => cfg.workers = positive(value()?)?,
                "--keep" if mode == "batch" => cfg.keep = Some(positive(value()?)?),
                "--repeat" if mode == "bench" => cfg.repeats = positive(value()?)?,
                "--record" => cfg.record = true,
                "--anew" => cfg.anew = true,
                "--mirrored" => cfg.mirrored = true,
                _ => return Err(format!("unknown experiment option {k}")),
            }
        }
        if cfg.months > 1200 || cfg.ordinary && seen.contains("--months") {
            return Err("use one horizon of at most 100 years".into());
        }
        if cfg.workers > 64 || cfg.repeats > 1000 {
            return Err("maximum 64 workers or 1000 repeats".into());
        }
        if cfg.style.cars.is_some_and(|n| n > 8) {
            return Err("a train takes at most eight cars".into());
        }
        if cfg.strategy == Strategy::Investor && cfg.style != Style::default() {
            return Err("train settings require a railway controller".into());
        }
        if cfg.preferred_answer.is_some()
            && !matches!(
                cfg.strategy,
                Strategy::Objective | Strategy::ObjectiveSeeing | Strategy::Freight
            )
        {
            return Err("answer preferences require the objective or freight controller".into());
        }
        if cfg.seeds.is_empty() {
            cfg.seeds.push(7)
        }
        if cfg.maps.is_empty() || (mode != "batch" && (cfg.maps.len() != 1 || cfg.seeds.len() != 1))
        {
            return Err("give --scenario NAME and one seed per run (batch allows multiple)".into());
        }
        if cfg.maps.iter().collect::<BTreeSet<_>>().len() != cfg.maps.len()
            || cfg.seeds.iter().collect::<BTreeSet<_>>().len() != cfg.seeds.len()
        {
            return Err("duplicate scenario or seed".into());
        }
        if cfg.keep.is_some() && cfg.record {
            return Err("choose --keep N or --record".into());
        }
        if (mode == "batch" || cfg.record) && cfg.output.is_none() {
            return Err("choose a private --output directory".into());
        }
        Ok(cfg)
    }
}

struct Job<'a> {
    cfg: &'a Config,
    choice: &'a Choice,
    source: &'a Source,
    build: String,
}
impl Job<'_> {
    fn identity(&self, map: &str, seed: u64) -> Result<Value, String> {
        let cfg = self.cfg;
        let bytes = session_cmd::read_map(self.source.root(), map).map_err(err)?;
        let profile = self.source.identity().ok_or("missing profile")?;
        let mut identity = json!({"schema":1,"binary_sha256":self.build,"git_commit":git_commit(),"profile":profile.profile().id(),
            "content":crate::profile::content_text(profile),"map":map,"map_sha256":digest_hex(&bytes),
            "seed":seed,"months":cfg.months,"ordinary":cfg.ordinary,"computer_players":cfg.computers,
            "controller":cfg.strategy.name(),"preferred_answer":cfg.preferred_answer,
            "cars":cfg.style.cars,"trains":cfg.style.trains,"locomotive":cfg.style.locomotive});
        // Which version of the bot it is, where there are several.
        match cfg.strategy {
            Strategy::Objective => identity["bot"] = json!(player::BOT_VERSION),
            Strategy::ObjectiveSeeing => identity["bot"] = json!(1),
            Strategy::ObjectiveOf(version) => identity["bot"] = json!(version),
            _ => {}
        }
        if cfg.anew {
            identity["anew"] = json!(true);
        }
        if cfg.mirrored {
            identity["mirrored"] = json!(true);
        }
        Ok(identity)
    }
    fn play(&self, map: &str, seed: u64, trace: bool) -> Result<(Play, Value), String> {
        let cfg = self.cfg;
        let start = Instant::now();
        let (session, boot) =
            session_cmd::experiment_session(self.source, map, cfg.months, seed, cfg.computers)?;
        let opening = json!({
            "date": session.date().map(|d| d.to_string()),
            "cash": session.player().cash,
            "personal_net_worth": session.net_worth(),
            "active_rivals": session.rivals().iter().filter(|rival| rival.ended.is_none()).count(),
            "stations": session.built_stations().len(),
            "trains": session.trains().len(),
        });
        let loading = start.elapsed();
        if cfg.strategy != Strategy::Investor
            && (!session.has_freight() || !session.has_several_trains())
        {
            return Err(format!(
                "unsupported: {} requires freight and several trains",
                cfg.strategy.name()
            ));
        }
        let mut investor = player::Investor;
        let opts = player::Options {
            ordinary: cfg.ordinary,
            research_choices: false,
            trace,
            controller: if cfg.strategy == Strategy::Investor {
                Some(&mut investor)
            } else {
                None
            },
            shunned: Vec::new(),
            anew: cfg.anew,
            mirrored: cfg.mirrored,
            told: None,
            handed: false,
        };
        let clock = Instant::now();
        let play = player::controlled_with_objectives(
            session,
            map,
            seed,
            &cfg.style,
            opts,
            match cfg.strategy {
                Strategy::Objective => player::Planning::Objective,
                Strategy::ObjectiveSeeing => player::Planning::ObjectiveSeeing,
                Strategy::ObjectiveOf(version) => player::Planning::ObjectiveOf(version),
                Strategy::Freight => player::Planning::Freight,
                Strategy::Scripted | Strategy::Investor => player::Planning::Scripted,
            },
            cfg.preferred_answer.as_deref(),
        )?;
        let elapsed = clock.elapsed();
        let mut result = json!({"schema":1,"boot":boot,"opening":opening,"finish":finish(&play.session,cfg.ordinary)?,"verified":false,
          "timing_s":{"loading":loading.as_secs_f64(),"simulation":play.simulation.as_secs_f64(),
          "strategy":elapsed.saturating_sub(play.simulation).as_secs_f64(),"persistence":0.0,"verification":0.0}});
        result["works"] = play.stops.clone();
        result["years"]=Value::Array(play.years.iter().map(|y|json!({"year":y.year,"cash":y.cash,"revenue":y.revenue,"costs":y.costs,"debt":y.debt,"net_worth":y.net_worth,"trains":y.trains,"industry":y.industry})).collect());
        Ok((play, result))
    }
}
fn rank(
    mut rows: Vec<(i32, bool, Option<i64>)>,
    lost: bool,
) -> Result<(&'static str, Value), String> {
    rows.sort_by_key(|r| (std::cmp::Reverse(r.2), r.0));
    if rows.iter().any(|r| r.2.is_none()) && !lost {
        return Err("incomplete personal valuations".into());
    }
    let score = if lost {
        "eliminated"
    } else if rows.len() < 2 {
        "uncontested"
    } else if !rows.iter().any(|r| r.1 && r.2 == rows[0].2) {
        "defeat"
    } else if rows[0].2 == rows[1].2 {
        "tie"
    } else {
        "win"
    };
    Ok((
        score,
        Value::Array(
            rows.into_iter()
                .map(|(id, human, worth)| json!({"id":id,"human":human,"net_worth":worth}))
                .collect(),
        ),
    ))
}
fn tested_award_player(s: &Session) -> Option<Value> {
    let Outcome::Medal { medal, date } = s.outcome() else {
        return None;
    };
    let (event, player, target) = s.news().iter().filter(|news| news.date == date).find_map(|news| {
        let Voice::Event(event) = news.voice else {
            return None;
        };
        let answer = news.answer.unwrap_or(1).checked_sub(1)?;
        let effects = s.event(event)?.effects.get(answer)?;
        effects
            .effects
            .iter()
            .any(|effect| matches!(effect.action, Action::Win(award) if Medal::from(award) == medal))
            .then_some((event, news.subject.player, effects.target))
    })?;
    // These effects target the reported player. Other target rules need separate evidence.
    let player = player.filter(|_| target == Target::Tested)?;
    Some(json!({"event":event,"id":player.id,"human":player.human}))
}

fn finish(s: &Session, ordinary: bool) -> Result<Value, String> {
    let outcome = s.outcome();
    let (result, standings) = if ordinary {
        rank(s.personal_standings(), s.company_lost().is_some())?
    } else {
        (
            match outcome {
                Outcome::Medal { medal, .. } => medal.name(),
                Outcome::Lost { .. } => "loss",
                // A play ends as its company is lost, though the scenario would go on.
                Outcome::Pending if s.company_lost().is_some() => "loss",
                Outcome::Pending => "pending",
            },
            Value::Null,
        )
    };
    let outcome_date = match outcome {
        Outcome::Medal { date, .. } | Outcome::Lost { date } => Some(date.to_string()),
        Outcome::Pending => s.company_lost_on().map(|date| date.to_string()),
    };
    let mut objectives = serde_json::Map::new();
    if let Some(scenario) = s.scenario_rules() {
        for verdict in scenario.rules.verdicts() {
            let Verdict::Won(medal) = verdict else {
                continue;
            };
            let judged = s.can_judge(verdict);
            let goal = judged
                .then(|| crate::goal::goal_for(s, Some(medal)))
                .flatten();
            let checks: Vec<_> = goal
                .iter()
                .flat_map(|g| &g.steps)
                .map(|(text, met)| json!({"text": text, "met": met}))
                .collect();
            objectives.insert(
                engine::rules::medal_name(medal).to_string(),
                json!({
                    "judged": judged,
                    "first_year": goal.as_ref().and_then(|g| g.first_year),
                    "last_year": goal.as_ref().and_then(|g| g.last_year),
                    "checks_at_finish": checks,
                }),
            );
        }
    }
    let assets = s.assets();
    let player = s.player();
    Ok(json!({
        "result": result,
        "scenario": match (outcome, s.company_lost_on()) {
            (Outcome::Pending, Some(date)) => format!("lost its company in {date}"),
            _ => outcome.describe(),
        },
        "outcome_date": outcome_date,
        "tested_award_player": (!ordinary).then(|| tested_award_player(s)).flatten(),
        "standings": standings,
        "date": s.date().map(|d|d.to_string()),
        "tick": s.tick(),
        "simulated_years": s.tick() as f64 / f64::from(s.rules().ticks_per_month) / 12.0,
        "orders": s.orders().len(),
        "state_sha256": hex(&s.state_digest()),
        "cash": player.cash,
        "book_value": assets.book_value(),
        "debt": assets.bonds,
        "personal_net_worth": s.net_worth(),
        "lifetime_revenue": player.revenue,
        "lifetime_costs": player.costs,
        "company_lost_on": s.company_lost_on().map(|d| d.to_string()),
        "objectives": objectives,
        "city_bonuses": city_bonuses(s),
        "first_train": first_train(s),
        "stations": stations(s),
        "track": track_laid(s),
        "unsupported_event_effects": s.left_out(),
    }))
}
/// The month in which the player bought a first train, the first month of the game being 0.
/// None where they bought none.
fn first_train(s: &Session) -> Option<u64> {
    let mut orders = s.orders().iter();
    let bought = orders.find(|one| matches!(one.order, SessionOrder::BuyTrain { .. }));
    bought.map(|one| one.at_tick / u64::from(s.rules().ticks_per_month))
}
/// The stations the player built: how many stand, how many of them without a line to another
/// station and what those cost, and how often a line was laid and taken back while a station that
/// was built for it stayed.
fn stations(s: &Session) -> Value {
    let places = s.station_places();
    let chain = |id: usize| {
        places
            .iter()
            .find(|one| one.station == id)
            .map(|one| one.chain)
    };
    let alone = |id: usize| {
        let own = chain(id);
        own.is_none()
            || !places
                .iter()
                .any(|one| one.station != id && Some(one.chain) == own)
    };
    let built = s.built_stations();
    let without: Vec<_> = built.iter().filter(|one| alone(one.id)).collect();
    let price = |size: usize| {
        let size = StationSize::ALL.get(size);
        size.and_then(|size| s.station_price(*size)).unwrap_or(0.0)
    };
    json!({
        "built": built.len(),
        "without_a_line": without.len(),
        "cost_without_a_line": without.iter().map(|one| price(one.size)).fold(0.0, |all, one| all + one),
        "left_behind": left_behind(s.orders().iter().map(|one| (one.at_tick, &one.order))),
    })
}

/// How many stations were left when the line that was laid for them on the same day was taken
/// back.
pub(crate) fn left_behind<'a>(orders: impl Iterator<Item = (u64, &'a SessionOrder)>) -> usize {
    let (mut left, mut stands, mut day) = (0, Vec::new(), None);
    let mut open = 0;
    for (tick, order) in orders {
        let station = matches!(order, SessionOrder::BuildTracksideStation { .. });
        let track = matches!(
            order,
            SessionOrder::BuildTrackPath(_) | SessionOrder::LayTrack { .. }
        );
        let back = matches!(order, SessionOrder::RemoveLastBuild);
        let settled = day != Some(tick) || !back;
        if settled && open > 0 || day != Some(tick) || !(station || track || back) {
            left += std::mem::take(&mut open);
            stands.clear();
        }
        day = Some(tick);
        if station || track {
            stands.push(station);
        } else if back && stands.pop() == Some(false) {
            open = stands.iter().rev().take_while(|one| **one).count();
        } else if back {
            open = open.saturating_sub(1);
        }
    }
    left + open
}
/// What cities paid the player for connecting them (`docs/evidence/city-bonus-v1.md`), and how
/// many they offered anybody.
fn city_bonuses(s: &Session) -> Value {
    let news = s.news().iter().filter_map(|said| match said.voice {
        Voice::City(news) => Some(news),
        _ => None,
    });
    let [mut offered, mut paid, mut dollars] = [0, 0, 0];
    for one in news {
        match one {
            CityNews::Offers { .. } => offered += 1,
            CityNews::Paid {
                sum, company: None, ..
            } => {
                paid += 1;
                dollars += sum;
            }
            _ => {}
        }
    }
    json!({ "offered": offered, "paid": paid, "dollars": dollars })
}
fn guide_candidate(v: &Value) -> bool {
    let finish = &v["finish"];
    let Some(result @ ("gold" | "silver" | "bronze" | "win")) = finish["result"].as_str() else {
        return false;
    };
    if finish["unsupported_event_effects"]
        .as_object()
        .is_some_and(|effects| !effects.is_empty())
    {
        return false;
    }
    if finish["tested_award_player"]["human"] == false {
        return false;
    }
    let checks = &finish["objectives"][result]["checks_at_finish"];
    checks
        .as_array()
        .into_iter()
        .flatten()
        .all(|check| check["met"] != false)
}

pub fn run(args: &[String], mut choice: Choice) -> Result<Value, String> {
    if matches!(args.first().map(String::as_str), Some("--help" | "help")) {
        return Ok(
            json!({"commands":["run","bench","batch","pack"],"pack":"FOLDER|GAME.json FILE.rt3game","common":["--scenario NAME","--path ROOT","--profile ID","--seed N","--months N | --ordinary-years N","--computer-players N","--controller scripted|objective|objective-1|objective-8|objective-10|objective-11|objective-12|objective-13|freight|investor","--prefer-answer TEXT","--record --output DIR"],"train_settings":["--trains N","--cars N","--locomotive NAME"],"bench":["--repeat N"],"batch":["--all | --scenario NAME ...","--seed 7,8,9","--workers N","--output DIR","--keep N | --record"],"manual":"docs/experiments.md"}),
        );
    }
    let (mode, args) = args
        .split_first()
        .ok_or("expected experiment run, batch, bench or pack")?;
    if mode == "pack" {
        return crate::share::pack(args);
    }
    if !matches!(mode.as_str(), "run" | "batch" | "bench") {
        return Err("expected experiment run, batch, bench or pack".into());
    }
    let cfg = Config::parse(mode, args)?;
    choice.profile.get_or_insert_default();
    let source = choice.open(cfg.path.clone()).map_err(|why| why.message)?;
    if let Some(base) = &cfg.output {
        // Validate the closest existing parent before creating even a staging directory.
        if base
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        {
            return Err("use an output directory without ..".into());
        }
        let parent = base
            .ancestors()
            .find(|p| p.exists())
            .unwrap_or(Path::new("."));
        crate::durable::refuse_inside_installation(
            Some(source.root().to_owned()),
            &[&parent.join("result.json")],
        )?;
    }
    let build = digest_hex(&fs::read(std::env::current_exe().map_err(err)?).map_err(err)?);
    let job = Job {
        cfg: &cfg,
        source: &source,
        choice: &choice,
        build,
    };
    batch::execute(&job, mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A station is left behind where the line goes that was laid for it on the same day, and it
    /// does not.
    #[test]
    fn a_station_left_behind_is_counted() {
        let station = || SessionOrder::BuildTracksideStation {
            at: [0.0, 0.0],
            heading: 0.0,
            size: StationSize::default(),
        };
        let track = || {
            SessionOrder::BuildTrackPath(engine::track::BuildTrackPath {
                points: Vec::new(),
                joins: [None, None],
            })
        };
        let back = || SessionOrder::RemoveLastBuild;
        let count = |orders: &[(u64, SessionOrder)]| {
            left_behind(orders.iter().map(|(tick, order)| (*tick, order)))
        };
        let day = |orders: Vec<SessionOrder>| -> Vec<(u64, SessionOrder)> {
            orders.into_iter().map(|order| (3, order)).collect()
        };
        assert_eq!(count(&day(vec![station(), track()])), 0);
        assert_eq!(count(&day(vec![station(), back(), station(), track()])), 0);
        assert_eq!(count(&day(vec![station(), track(), back()])), 1);
        assert_eq!(count(&day(vec![station(), station(), track(), back()])), 2);
        assert_eq!(count(&day(vec![station(), track(), back(), back()])), 0);
        assert_eq!(count(&day(vec![track(), back()])), 0);
        let twice = vec![station(), track(), back(), station(), track(), back()];
        assert_eq!(count(&day(twice)), 2);
        let mut later = day(vec![station(), track()]);
        later.push((9, back()));
        assert_eq!(count(&later), 0, "the line of another day");
    }

    #[test]
    fn baseline_plan_counts_every_start() {
        let args = [
            "--all",
            "--seed",
            "7,8,9,10,11,12,13,14,15,16",
            "--output",
            "runs",
            "--keep",
            "3",
        ]
        .map(String::from);
        let c = Config::parse("batch", &args).unwrap();
        assert_eq!(c.maps.len() * c.seeds.len(), 390);
        assert_eq!(c.keep, Some(3));
    }

    #[test]
    fn factory_feeding_is_opt_in() {
        let plain = ["--scenario", "Crossing the Alps"].map(str::to_string);
        assert!(Config::parse("run", &plain).unwrap().strategy == Strategy::Scripted);
        let freight = [
            "--scenario",
            "Crossing the Alps",
            "--controller",
            "freight",
            "--trains",
            "40",
        ]
        .map(str::to_string);
        let config = Config::parse("run", &freight).unwrap();
        assert!(config.strategy == Strategy::Freight);
        assert_eq!(config.style.trains, Some(40));
    }

    #[test]
    fn answer_preferences_require_an_opt_in_controller() {
        let mut args = [
            "--scenario",
            "Chicago to New York",
            "--prefer-answer",
            " Troops ",
        ]
        .map(str::to_string)
        .to_vec();
        assert!(Config::parse("run", &args).is_err());
        args.extend(["--controller".into(), "objective".into()]);
        let config = Config::parse("run", &args).unwrap();
        assert_eq!(config.preferred_answer.as_deref(), Some("troops"));
    }

    #[test]
    fn standings_distinguish_ties_dismissals_and_missing_values() {
        let score = |r, lost| rank(vec![(0, true, Some(12)), (1, false, r)], lost).map(|p| p.0);
        assert_eq!(score(Some(11), false).unwrap(), "win");
        assert_eq!(score(Some(12), false).unwrap(), "tie");
        assert_eq!(score(Some(13), false).unwrap(), "defeat");
        assert_eq!(score(Some(11), true).unwrap(), "eliminated");
        assert!(score(None, false).is_err());
    }
    #[test]
    fn only_a_verified_winner_produces_a_public_guide() {
        let mut run = json!({"configuration":{"map":"A < B","profile":"vanilla-105","seed":7,"controller":"scripted","path":"/private/game"},"finish":{"result":"gold","scenario":"gold in May 1855","orders":4,"tick":123},"verified":false});
        let events = vec![
            json!({"date":"January 1855","tick":0,"reason":"Highest return","route":["Pit","Market"],"estimated_cost":200,"budget":500,"after_seq":3}),
            json!({"seq":4,"date":"May 1855","tick":122,"action":{"buy-train":{"locomotive":"Quick","cars":["Boxcar"]}},"cash_before":100,"cash_after":50}),
            json!({"seq":5,"date":"May 1855","tick":122,"action":{"replace-locomotive":{"train":3,"locomotive":"Mogul"}},"cash_before":100,"cash_after":50}),
            json!({"seq":6,"date":"May 1855","tick":122,"action":{"add-cars":{"train":3,"station":null,"caboose":true,"dining":true}},"cash_before":100,"cash_after":50}),
            json!({"seq":7,"date":"May 1855","tick":122,"action":{"electrify":{"stretches":[]}},"cash_before":100,"cash_after":50}),
            json!({"seq":8,"date":"May 1855","tick":122,"action":{"take-down-building":{"building":346}},"cash_before":100,"cash_after":50}),
            json!({"refused":"cash","action":{"issue-bond":{}}}),
        ];
        let render = |v: &Value| guide::markdown(v, &events, &[]);
        assert!(render(&run).is_err());
        run["verified"] = json!(true);
        let s = render(&run).unwrap();
        for word in [
            "Pit to Market",
            "$200",
            "order 3",
            "Quick",
            "gold in May 1855",
            "Give train 3 a new locomotive, Mogul",
            "Send train 3 from every stop with a caboose and a dining car",
            "Hang a wire over track that stands",
            "Take down building 346",
        ] {
            assert!(s.contains(word), "{s}")
        }
        assert!(!s.contains("/private") && !s.contains("Issue a bond"));
        run["finish"]["objectives"] =
            json!({"gold":{"checks_at_finish":[{"text":"Pit to Market","met":false}]}});
        assert!(render(&run).is_err());
        run["finish"]["objectives"]["gold"]["checks_at_finish"][0]["met"] = json!(true);
        assert!(render(&run).is_ok());
        run["finish"]["tested_award_player"] = json!({"event":1,"id":2,"human":false});
        assert!(render(&run).is_err());
        run["finish"]["tested_award_player"] = json!({"event":1,"id":1,"human":true});
        assert!(render(&run).is_ok());
        run["finish"]["unsupported_event_effects"] = json!({"earthquake":1});
        assert!(render(&run).is_err());
        run["finish"]["unsupported_event_effects"] = json!({});
        assert!(render(&run).is_ok());
        run["finish"]["result"] = json!("loss");
        assert!(render(&run).is_err());
    }

    /// A play ends with its company, though the scenario would go on since `money` 6: it counts
    /// as lost, with the day, and never as undecided.
    #[test]
    fn a_play_that_lost_its_company_counts_as_lost() {
        let named = |name: &str| std::env::var_os(name).map(std::path::PathBuf::from);
        let save = named("RT3_RIVALS_RUNS").map(|runs| runs.join("first-line/p4-1880.gms"));
        let (Some(home), Some(save)) = (named("RT3_HOME"), save.filter(|one| one.is_file())) else {
            eprintln!("RT3_HOME or first-line/p4-1880.gms is not there; skipping");
            return;
        };
        let begun = crate::session_cmd::new_imported_save_session(&home, &save, 240, 7);
        let mut session = begun.expect("a session");
        let undecided = finish(&session, false).expect("a report");
        assert_eq!(undecided["result"], "pending");
        while session.company_lost().is_none() {
            session.step();
            assert!(session.month() < 24, "never");
        }
        assert_eq!(session.outcome(), Outcome::Pending);
        let lost = finish(&session, false).expect("a report");
        assert_eq!(lost["result"], "loss");
        assert_eq!(lost["scenario"], "lost its company in December 1880");
        assert_eq!(lost["company_lost_on"], "December 1880");
        assert_eq!(lost["outcome_date"], "December 1880");
    }
}
