//! The rules that new games have since 2026-12-28 are kept in a game's record and read back from
//! it: shared track, chairmen drawn, the bonus of cities and the weather. Needs `RT3_HOME`.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

const RULES: [(&str, u32); 4] = [
    ("shared_track", 1),
    ("rivals", 12),
    ("city_bonus", 1),
    ("weather", 1),
];

struct Kept {
    dir: PathBuf,
    home: PathBuf,
}

impl Kept {
    fn new(home: &Path, tag: &str) -> Kept {
        let dir = std::env::temp_dir().join(format!("rt3ctl-kept-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory");
        Kept {
            dir,
            home: home.to_path_buf(),
        }
    }

    fn run(&self, action: &str, args: &[&str]) -> Result<Value, String> {
        let output = Command::new(env!("CARGO_BIN_EXE_rt3ctl"))
            .args(["sim", "session", action])
            .arg("--checkpoint")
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
fn a_kept_game_goes_on_by_each_of_its_rules() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the rules of kept games");
        return;
    };
    let map = ["--map", "Mississippi Valley", "--costs", "--months", "60"];
    let kept = Kept::new(&home, "all");
    kept.run("init", &map).expect("a game");
    let first = kept.record();
    for (rule, version) in RULES {
        assert_eq!(first["boot"][rule], json!(version), "{rule}");
    }
    // Every action opens the game again from its record alone.
    let mut last = first["state_sha256"].clone();
    for _ in 0..4 {
        let now = kept.run("step", &["--ticks", "360"]).expect("on");
        assert_ne!(now["state_sha256"], last);
        last = now["state_sha256"].clone();
        assert_eq!(
            kept.run("resume", &["--json"]).expect("again")["state_sha256"],
            last
        );
    }
    // Each rule is read: without it, or by the number before, the game is another one, and one
    // that this program does not know is refused.
    let whole = kept.record();
    for (rule, version) in RULES {
        let mut other = whole.clone();
        let boot = other["boot"].as_object_mut().expect("its fields");
        match rule {
            "rivals" => boot.insert(rule.to_string(), json!(version - 1)),
            _ => boot.remove(rule),
        };
        kept.write(&other);
        let refused = kept.run("resume", &["--json"]).expect_err("another game");
        assert!(refused.contains("CheckpointCorrupt"), "{rule}: {refused}");
        assert!(refused.contains("state_sha256"), "{rule}: {refused}");
        // The rivals' next number is known already, though no new game has it.
        let known = match rule {
            "rivals" => engine::rivals::LATEST_VERSION,
            _ => version,
        };
        other["boot"][rule] = json!(known + 1);
        kept.write(&other);
        let refused = kept
            .run("resume", &["--json"])
            .expect_err("a rule of tomorrow");
        assert!(!refused.contains("state_sha256"), "{rule}: {refused}");
    }
    kept.write(&whole);
    assert_eq!(
        kept.run("resume", &["--json"]).expect("again")["state_sha256"],
        last
    );
}

/// New games go by sines and angles of ours (`angles` 1, #757). A game that was begun before has
/// no word of it, goes on by the platform's, and gets none as it is kept again.
#[test]
fn a_game_says_whose_angles_it_goes_by() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping whose angles a game goes by");
        return;
    };
    for map in ["Go West!", "Pacific Coastal"] {
        let kept = Kept::new(&home, &map[..2]);
        kept.run("init", &["--map", map, "--months", "12"])
            .expect("a game");
        let mut old = kept.record();
        assert_eq!(old["boot"]["angles"], json!(1), "{map}");
        kept.run("step", &["--ticks", "30"]).expect("on");
        assert_eq!(kept.record()["boot"]["angles"], json!(1), "{map}");
        old["boot"]["angles"] = json!(2);
        kept.write(&old);
        let refused = kept.run("resume", &["--json"]).expect_err("of tomorrow");
        assert!(refused.contains("angles of version 2"), "{refused}");
    }
    let kept = Kept::new(&home, "before");
    kept.run("init", &["--map", "Go West!", "--months", "12"])
        .expect("a game");
    let mut old = kept.record();
    old["boot"]
        .as_object_mut()
        .expect("fields")
        .remove("angles");
    kept.write(&old);
    kept.run("step", &["--ticks", "30"]).expect("on");
    assert!(kept.record()["boot"].get("angles").is_none());
    kept.run("resume", &["--json"]).expect("again");
}

/// Without costs there is nothing to offer and nobody to compete with; storms and a line that
/// joins another there are.
#[test]
fn a_sandbox_has_those_that_ask_for_no_money() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the rules of a sandbox");
        return;
    };
    let kept = Kept::new(&home, "sandbox");
    let map = ["--map", "Ireland", "--months", "12"];
    kept.run("init", &map).expect("a game");
    let boot = kept.record()["boot"].clone();
    assert_eq!(
        (&boot["shared_track"], &boot["weather"]),
        (&json!(1), &json!(1))
    );
    assert!(boot.get("city_bonus").is_none() && boot.get("rivals").is_none());
    kept.run("step", &["--ticks", "30"]).expect("on");
    kept.run("resume", &["--json"]).expect("again");
}
