//! Exercise the real CLI and profile-bound replay with a synthetic installation.
#[path = "../../rt3-kit/tests/made_up/mod.rs"]
mod made_up;
use rt3_kit::profile::Profile;
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Lab(PathBuf);
impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Lab {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "experiments-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        made_up::install(&dir.join("game"), Profile::Vanilla105);
        made_up::write(
            &dir.join("game"),
            "Data/BuildingTypes/Small Station.bca",
            &made_up::works("Small Station", "Flour", "Grain"),
        );
        Self(dir)
    }
    fn invoke(&self, mode: &str, args: &[&str]) -> Result<Value, String> {
        let out = Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
            .arg("experiment")
            .arg(mode)
            .args(["--scenario", made_up::MAP, "--path"])
            .arg(self.0.join("game"))
            .args(args)
            .output()
            .unwrap();
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into());
        }
        Ok(serde_json::from_slice(&out.stdout).unwrap())
    }
}
#[test]
fn recorded_and_parallel_starts() {
    let lab = Lab::new();
    let dir = lab.0.join("runs");
    let args = [
        "--controller",
        "investor",
        "--seed",
        "7,8",
        "--months",
        "2",
        "--record",
        "--output",
        dir.to_str().unwrap(),
    ];
    let a = lab
        .invoke("batch", &[&args[..], &["--workers", "2"]].concat())
        .unwrap();
    assert_eq!(a["counts"]["pending"], 2, "{a}");
    let first = &a["runs"][0];
    assert!(first["opening"]["cash"].is_number());
    assert!(first["finish"]["outcome_date"].is_null());
    assert_eq!(first["finish"]["simulated_years"], 2.0 / 12.0);
    assert!(first["finish"]["book_value"].is_number());
    assert_eq!(first["boot"]["seed"], 7);
    let b = lab.invoke("batch", &args).unwrap();
    let serial = lab
        .invoke("run", &["--controller", "investor", "--months", "2"])
        .unwrap();
    assert_eq!(serial["finish"], a["runs"][0]["finish"]);
    for i in 0..2 {
        assert_eq!(b["runs"][i]["resumed"], true);
        assert_eq!(a["runs"][i]["verified"], true);
        assert_eq!(b["runs"][i]["finish"], a["runs"][i]["finish"]);
    }
    let folder = dir.join(a["runs"][0]["folder"].as_str().unwrap());
    let checkpoint: Value =
        serde_json::from_slice(&fs::read(folder.join("session.json")).unwrap()).unwrap();
    assert_eq!(first["boot"], checkpoint["boot"]);
    assert!(!folder.join("walkthrough.md").exists());
    fs::write(folder.join("orders.jsonl"), b"tamper").unwrap();
    let c = lab.invoke("batch", &args).unwrap();
    assert_eq!(c["counts"]["error"], 1);
    assert_eq!(c["counts"]["pending"], 1);
}
#[test]
fn refuses_unsupported_inputs_and_benchmarks_fixed_starts() {
    let lab = Lab::new();
    assert!(lab.invoke("run", &["--track", "1"]).is_err());
    assert!(lab
        .invoke("run", &["--months", "1"])
        .unwrap_err()
        .contains("unsupported"));
    assert!(lab
        .invoke(
            "run",
            &["--controller", "investor", "--ordinary-years", "1"]
        )
        .is_err());
    let report = lab
        .invoke(
            "bench",
            &["--controller", "investor", "--months", "2", "--repeat", "3"],
        )
        .unwrap();
    assert_eq!(report["samples_s"].as_array().unwrap().len(), 3);
    assert_eq!(report["finish"]["tick"], 60);
}

#[path = "../../engine/tests/beside/mod.rs"]
mod beside;
#[path = "../../engine/tests/old_line/mod.rs"]
mod old_line;
#[path = "../../engine/tests/ore/mod.rs"]
mod ore;

#[test]
fn human_orders_replay_with_a_real_rival_and_a_synthetic_medal() {
    use engine::session::{Outcome, Session};
    use rt3_kit::events::{
        kind::{Action, Measure, Medal},
        scenario::{Comparison, Operation, Trigger},
    };
    use rt3ctl::player::{controlled, Options, Style};
    let mut gold = beside::effect(Action::Win(Medal::Gold), 0);
    gold.operation = Operation::Flag;
    let condition = beside::asks(Measure::YearsElapsed, Comparison::AtLeast, 1);
    let award = beside::event(1, Trigger::MonthEnd, vec![condition], vec![gold]);
    let boot = beside::begun(
        Some(beside::chaired(900_000.0)),
        beside::old_railway(),
        vec![award],
    );
    assert_eq!(boot.personal_standings().len(), 2);
    let play = |trace| {
        controlled(
            boot.clone(),
            "Fixture",
            0,
            &Style::default(),
            Options {
                trace,
                research_choices: false,
                ..Options::default()
            },
        )
        .unwrap()
    };
    let a = play(true);
    assert!(matches!(a.outcome, Outcome::Medal { .. }));
    assert!(!a.orders().is_empty());
    assert_eq!(
        a.decisions.iter().filter(|v| v["seq"].is_number()).count(),
        a.orders().len()
    );
    assert_eq!(a.session.state_digest(), play(false).session.state_digest());
    let b = Session::replay(boot, a.orders(), a.session.tick()).unwrap();
    assert_eq!(b.state_digest(), a.session.state_digest());
    assert_eq!(b.personal_standings(), a.session.personal_standings());
}

#[test]
fn protects_installation_even_for_nested_search_outputs() {
    let lab = Lab::new();
    let dir = lab.0.join("game").join("ignored").join("output");
    let r = lab.invoke(
        "run",
        &[
            "--controller",
            "investor",
            "--months",
            "1",
            "--output",
            dir.to_str().unwrap(),
        ],
    );
    assert!(r.unwrap_err().contains("read-only"));
    assert!(!dir.exists());
}

#[test]
fn controllers_cannot_change_the_horizon_or_bypass_refusals() {
    use engine::session::SessionOrder;
    use rt3_kit::events::{
        kind::{Action, Medal},
        scenario::{Display, Operation, Trigger},
    };
    use rt3ctl::player::{controlled, Controller, Observation, Options, Style};
    struct Probes;
    impl Controller for Probes {
        fn orders(&mut self, _: &Observation) -> Vec<SessionOrder> {
            vec![
                SessionOrder::SetHorizon { months: None },
                SessionOrder::BuyAccess { territory: 9999 },
                SessionOrder::BuyTrain {
                    locomotive: "Missing".into(),
                    cars: vec![],
                },
            ]
        }
    }
    let mut award = beside::effect(Action::Win(Medal::Gold), 0);
    award.operation = Operation::Flag;
    let mut choice = beside::event(
        1,
        Trigger::MonthEnd,
        vec![],
        vec![beside::effect(Action::CompanyCash, -500), award],
    );
    choice.display = Display::Choice;
    choice.text = b"Choose".to_vec();
    choice.conditions = vec![beside::asks(
        rt3_kit::events::kind::Measure::Always,
        rt3_kit::events::scenario::Comparison::Equal,
        0,
    )];
    choice.answers[0] = b"First".to_vec();
    choice.answers[1] = b"Second".to_vec();
    let boot = beside::begun(
        Some(beside::chaired(900_000.0)),
        beside::old_railway(),
        vec![choice],
    );
    let horizon = boot.horizon_months();
    let a = controlled(
        boot,
        "Fixture",
        0,
        &Style::default(),
        Options {
            controller: Some(&mut Probes),
            ordinary: false,
            research_choices: false,
            trace: true,
            handed: false,
            told: None,
            shunned: Vec::new(),
            anew: false,
            mirrored: false,
        },
    )
    .unwrap();
    assert_eq!(a.session.horizon_months(), horizon);
    assert!(matches!(
        a.orders()[0].order,
        SessionOrder::AnswerChoice { answer: 1, .. }
    ));
    assert!(a
        .decisions
        .iter()
        .any(|e| e["refused"].is_string() && e["cash_before"] == e["cash_after"]));
}

#[test]
fn ordinary_game_keeps_running_after_a_medal() {
    use rt3_kit::events::{
        kind::{Action, Measure, Medal},
        scenario::{Comparison, Operation, Trigger},
    };
    use rt3ctl::player::{controlled, Investor, Options, Style};
    let mut gold = beside::effect(Action::Win(Medal::Gold), 0);
    gold.operation = Operation::Flag;
    let condition = beside::asks(Measure::YearsElapsed, Comparison::AtLeast, 1);
    let award = beside::event(1, Trigger::MonthEnd, vec![condition], vec![gold]);
    let boot = beside::begun(
        Some(beside::chaired(900_000.0)),
        beside::old_railway(),
        vec![award],
    );
    let months = boot.rules().months;
    let a = controlled(
        boot,
        "Fixture",
        0,
        &Style::default(),
        Options {
            controller: Some(&mut Investor),
            ordinary: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(a.session.month() > 12);
    assert!(a.session.company_lost().is_some() || a.session.month() == months);
    let standings = a.session.personal_standings();
    assert_eq!(
        standings.iter().find(|r| r.1).unwrap().2,
        a.session.net_worth()
    );
}
