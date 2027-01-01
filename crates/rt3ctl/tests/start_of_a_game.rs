//! The year a game begins in, and a sandbox with its three choices (#764,
//! `docs/evidence/start-of-a-game-v1.md`). Needs `RT3_HOME`.

use std::path::{Path, PathBuf};
use std::process::Command;

use engine::session::{Outcome, Sandbox, Session, SessionOrder};
use rt3ctl::session_cmd::{map_start_years, new_map_session_chosen, Choices, StartYears};
use serde_json::{json, Value};

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the starts of games");
    }
    home
}

fn begin(home: &Path, map: &str, costs: bool, choices: Choices) -> Result<Session, String> {
    new_map_session_chosen(home, map, 1_200, 7, costs, choices)
}

fn in_year(year: u32) -> Choices {
    Choices {
        start_year: Some(year),
        ..Choices::default()
    }
}

fn free(chosen: Sandbox) -> Choices {
    Choices {
        sandbox: Some(chosen),
        ..Choices::default()
    }
}

#[test]
fn a_map_says_what_years_it_leaves_open() {
    let Some(home) = home() else { return };
    let years = map_start_years(&home, "Coast to Coast").expect("its years");
    let [least, most, proposed] = [1880, 1910, 1895];
    let wanted = StartYears {
        least,
        most,
        proposed,
    };
    assert_eq!(years, wanted);
    // As the original's arrows went.
    assert_eq!(
        [1895, 1900, 1905].map(|at| years.step(at, true)),
        [1900, 1905, 1910]
    );
    assert_eq!(
        (years.step(1910, true), years.step(1880, false)),
        (1910, 1880)
    );
    let free = StartYears::SANDBOX;
    assert_eq!((free.least, free.most, free.proposed), (1805, 2100, 1930));
    let fixed = map_start_years(&home, "Germantown").expect("its years");
    assert_eq!(
        (fixed.least, fixed.most, fixed.proposed),
        (1850, 1850, 1850)
    );
}

#[test]
fn a_scenario_begins_in_the_year_that_is_chosen() {
    let Some(home) = home() else { return };
    let map = "Coast to Coast";
    let usual = begin(&home, map, true, Choices::default()).expect("a game");
    // The year that is proposed anyway makes the same game, named or not.
    let named = begin(&home, map, true, in_year(1895)).expect("a game");
    assert_eq!(named.state_line(), usual.state_line());
    let mut late = begin(&home, map, true, in_year(1910)).expect("a game");
    assert_eq!(late.date().expect("a date").to_string(), "January 1910");
    assert!(late.state_digest() != usual.state_digest());
    for year in [1879, 1911] {
        let refused = begin(&home, map, true, in_year(year)).expect_err("out of its bounds");
        assert!(refused.contains("from 1880 to 1910"), "{refused}");
    }
    assert!(begin(&home, "Go West!", true, in_year(1841)).is_err());
    // It is lost after 21 years of its own, and not by the calendar.
    let asked = late.asked().map(|asked| asked.event.id);
    if let Some(event) = asked {
        late.apply(SessionOrder::AnswerChoice { event, answer: 1 })
            .expect("answered");
    }
    while late.outcome() == Outcome::Pending && late.month() < 280 {
        late.step_ticks(30);
        if let Some(event) = late.asked().map(|asked| asked.event.id) {
            late.apply(SessionOrder::AnswerChoice { event, answer: 1 })
                .expect("answered");
        }
    }
    assert_eq!(late.outcome().describe(), "lost in January 1931");
}

/// Every map that leaves a choice begins in its first and in its last year.
#[test]
fn every_open_year_begins() {
    let Some(home) = home() else { return };
    let mut open = 0;
    for file in std::fs::read_dir(home.join("maps")).expect("the maps") {
        let name = file.expect("a map").path();
        if name
            .extension()
            .is_none_or(|kind| !kind.eq_ignore_ascii_case("gmp"))
        {
            continue;
        }
        let map = name
            .file_stem()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        let years = map_start_years(&home, &map).expect("its years");
        if years.least == years.most {
            continue;
        }
        open += 1;
        for year in [years.least, years.most] {
            let mut game = begin(&home, &map, true, in_year(year)).expect(&map);
            assert_eq!(game.date().expect("a date").year, year, "{map}");
            game.step_ticks(60);
        }
    }
    assert_eq!(open, 13);
}

#[test]
fn a_sandbox_has_no_goal_and_three_choices() {
    let Some(home) = home() else { return };
    let map = "Coast to Coast";
    let mut plain = begin(&home, map, false, free(Sandbox::default())).expect("a sandbox");
    assert_eq!(plain.date().expect("a date").to_string(), "January 1930");
    assert_eq!(plain.sandbox(), Some(Sandbox::default()));
    assert!(plain.scenario_rules().is_none() && plain.objective().is_none());
    assert!(rt3ctl::goal::goal(&plain).is_none());
    // *Coast to Coast* asks for a route as its company begins; a sandbox does not.
    assert!(plain.asked().is_none());
    let sold = plain.on_sale().expect("a market").len();
    let whole = Sandbox {
        any_locomotive: true,
        no_growth: true,
        breakdowns: false,
    };
    let mut other = begin(&home, map, false, free(whole)).expect("a sandbox");
    let all = other.on_sale().expect("a market");
    assert!(all.len() > 2 * sold, "{} and {sold}", all.len());
    // The third choice does not change the start: in the original either.
    assert_eq!(plain.drawn_buildings().len(), other.drawn_buildings().len());
    let begun = [plain.buildings_moved(), other.buildings_moved()];
    for game in [&mut plain, &mut other] {
        game.step_ticks(30 * 12 * 3);
        assert_eq!(game.outcome(), Outcome::Pending);
        assert!(game.news().is_empty(), "no news of the map");
    }
    assert!(plain.buildings_moved() > begun[0]);
    assert_eq!(other.buildings_moved(), begun[1]);
    // Changed in the running game, it holds from then on.
    other
        .apply(SessionOrder::SetSandbox(Sandbox::default()))
        .expect("changed");
    assert_eq!(
        other.on_sale().expect("a market").len(),
        plain.on_sale().expect("one").len()
    );
    other.step_ticks(30 * 12 * 2);
    assert!(other.buildings_moved() > begun[1]);
    // Its ends, and what is no sandbox.
    for year in [1805, 2100] {
        let choices = Choices {
            start_year: Some(year),
            ..free(Sandbox::default())
        };
        let mut game = begin(&home, "Germantown", false, choices).expect("a sandbox");
        game.step_ticks(30 * 13);
        assert_eq!(game.date().expect("a date").year, year + 1);
        assert!(!game.on_sale().expect("a market").is_empty());
    }
    for year in [1804, 2101] {
        let choices = Choices {
            start_year: Some(year),
            ..free(Sandbox::default())
        };
        let refused = begin(&home, map, false, choices).expect_err("out of its bounds");
        assert!(refused.contains("from 1805 to 2100"), "{refused}");
    }
    assert!(begin(&home, map, true, free(Sandbox::default())).is_err());
    assert!(begin(&home, "Go West!", false, free(Sandbox::default())).is_err());
    let old = begin(&home, map, false, Choices::default()).expect("a game without costs");
    assert!(old.sandbox().is_none() && old.scenario_rules().is_some());
}

/// Two sandboxes that the original began in 1930, by the numbers it drew their towns from: as
/// many buildings as in its own saves.
#[test]
fn a_sandbox_opens_with_the_buildings_of_the_original() {
    let Some(home) = home() else { return };
    for (number, buildings) in [(1620, 2755), (314, 2495)] {
        let choices = Choices {
            opening: Some(number),
            ..free(Sandbox::default())
        };
        let game = begin(&home, "Coast to Coast", false, choices).expect("a sandbox");
        let freight = game.freight().expect("freight");
        assert_eq!(freight.standing().count(), buildings, "{number}");
    }
}

struct Kept {
    dir: PathBuf,
    home: PathBuf,
}

impl Kept {
    fn run(&self, action: &str, args: &[&str]) -> Result<Value, String> {
        let output = Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
            .args(["sim", "session", action, "--checkpoint"])
            .arg(self.dir.join("session.json"))
            .arg("--log")
            .arg(self.dir.join("orders.jsonl"))
            .arg("--path")
            .arg(&self.home)
            .args(args)
            .output()
            .expect("it runs");
        match output.status.success() {
            true => Ok(serde_json::from_slice(&output.stdout).expect("an answer")),
            false => Err(String::from_utf8_lossy(&output.stderr).into_owned()),
        }
    }

    fn record(&self) -> Value {
        let bytes = std::fs::read(self.dir.join("session.json")).expect("the record");
        serde_json::from_slice(&bytes).expect("it reads")
    }

    fn write(&self, record: &Value) {
        let text = serde_json::to_string_pretty(record).unwrap() + "\n";
        std::fs::write(self.dir.join("session.json"), text).expect("written");
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_kept_game_has_its_year_and_its_choices() {
    let Some(home) = home() else { return };
    let kept = |tag: &str| {
        let dir = std::env::temp_dir().join(format!("rt3ctl-start-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory");
        let home = home.clone();
        Kept { dir, home }
    };
    let scenario = ["--map", "Russia", "--costs", "--months", "60"];
    let game = kept("scenario");
    game.run("init", &[&scenario[..], &["--start-year", "1858"]].concat())
        .expect("a game");
    assert!(
        game.record()["boot"].get("start_year").is_none(),
        "as proposed"
    );
    let game = kept("other");
    game.run("init", &[&scenario[..], &["--start-year", "1863"]].concat())
        .expect("a game");
    assert_eq!(game.record()["boot"]["start_year"], json!(1863));
    let on = game.run("step", &["--ticks", "300"]).expect("on");
    assert_eq!(
        game.run("resume", &["--json"]).expect("again")["state_sha256"],
        on["state_sha256"]
    );
    let mut other = game.record();
    other["boot"]["start_year"] = json!(1862);
    game.write(&other);
    let refused = game.run("resume", &["--json"]).expect_err("another game");
    assert!(refused.contains("CheckpointCorrupt"), "{refused}");
    let refused = kept("late").run("init", &[&scenario[..], &["--start-year", "1864"]].concat());
    assert!(refused.expect_err("too late").contains("from 1853 to 1863"));

    let map = ["--map", "Germantown", "--months", "60", "--sandbox"];
    let game = kept("sandbox");
    game.run("init", &[&map[..], &["--breakdowns"]].concat())
        .expect("a sandbox");
    let boot = game.record()["boot"].clone();
    let chosen = |any, breaks, still| json!({"any_locomotive": any, "breakdowns": breaks, "no_growth": still});
    let mut begun = chosen(false, true, false);
    begun["version"] = json!(1);
    assert_eq!(
        (&boot["sandbox"], &boot["start_year"]),
        (&begun, &json!(1930))
    );
    game.run("step", &["--ticks", "300"]).expect("on");
    let order = json!({"set-sandbox": chosen(true, false, true)}).to_string();
    game.run("order", &["--order", &order]).expect("changed");
    let on = game.run("step", &["--ticks", "300"]).expect("on");
    assert_eq!(on["sandbox"], chosen(true, false, true));
    assert_eq!(on["date"], "September 1931");
    assert!(on.get("outcome").is_none(), "there is none");
    let again = game.run("resume", &["--json"]).expect("again");
    assert_eq!(again["state_sha256"], on["state_sha256"]);
    assert_eq!(game.record()["boot"]["sandbox"], begun, "as it began");
    // A version of tomorrow is refused by name.
    let mut other = game.record();
    other["boot"]["sandbox"]["version"] = json!(2);
    game.write(&other);
    let refused = game.run("resume", &["--json"]).expect_err("of tomorrow");
    assert!(refused.contains("CheckpointVersion"), "{refused}");
    // The order is for a sandbox alone.
    let game = kept("costs");
    game.run(
        "init",
        &["--map", "British Isles", "--costs", "--months", "60"],
    )
    .expect("a game");
    let refused = game
        .run("order", &["--order", &order])
        .expect_err("no sandbox");
    assert!(refused.contains("SandboxRefused"), "{refused}");
}
