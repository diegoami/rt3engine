//! Only a replay-verified winner is eligible for a guide. No local paths.
use super::*;
use std::fmt::Write;

fn plain(v: &str) -> String {
    v.chars()
        .flat_map(|c| match c {
            '\n' | '\r' => vec![' '],
            '<' | '>' | '[' | ']' | '*' | '_' | '#' | '\\' | '|' | '`' | '!' => vec!['\\', c],
            _ => vec![c],
        })
        .collect()
}
fn text(v: &Value) -> String {
    plain(v.as_str().unwrap_or(""))
}
fn instruction(event: &Value) -> Option<String> {
    event["seq"].as_u64()?;
    let (kind, detail) = event["action"].as_object()?.iter().next()?;
    Some(match kind.as_str() {
        "buy-train" => format!(
            "Buy {} with {} cars",
            text(&detail["locomotive"]),
            detail["cars"].as_array()?.len()
        ),
        "issue-bond" => "Issue a bond".into(),
        "repay-bond" => format!("Repay bond {}", detail["bond"]),
        "buy-shares" | "sell-shares" => format!(
            "{} {} shares",
            if kind == "buy-shares" { "Buy" } else { "Sell" },
            detail["shares"]
        ),
        "buy-shares-of" | "sell-shares-of" => format!(
            "{} {} shares of company {}",
            if kind == "buy-shares-of" {
                "Buy"
            } else {
                "Sell"
            },
            detail["shares"],
            detail["company"]
        ),
        "build-industry" => format!("Build {} at {}", text(&detail["kind"]), detail["at"]),
        "buy-industry" => format!("Buy industry {}", detail["works"]),
        "sell-industry" => format!("Sell industry {}", detail["works"]),
        "upgrade-industry" => format!("Upgrade industry {}", detail["works"]),
        "buy-access" => format!("Buy access to territory {}", detail["territory"]),
        "retire-train" => format!("Retire train {}", detail["train"]),
        "replace-locomotive" => format!(
            "Give train {} a new locomotive, {}",
            detail["train"],
            text(&detail["locomotive"])
        ),
        "add-cars" => {
            let with = match (detail["caboose"] == true, detail["dining"] == true) {
                (true, true) => "a caboose and a dining car",
                (true, false) => "a caboose",
                (false, true) => "a dining car",
                (false, false) => "neither caboose nor dining car",
            };
            let stop = match detail["station"].as_u64() {
                Some(station) => format!("from station {station}"),
                None => "from every stop".into(),
            };
            format!("Send train {} {stop} with {with}", detail["train"])
        }
        "electrify" => "Hang a wire over track that stands".into(),
        "take-down-building" => format!("Take down building {} to make room", detail["building"]),
        _ => return None,
    })
}

pub(super) fn markdown(
    v: &Value,
    events: &[Value],
    steps: &[(String, bool)],
) -> Result<String, String> {
    if v["verified"] != true || !guide_candidate(v) {
        return Err(
            "a verified victory with matching objectives and no omitted event effects is required"
                .into(),
        );
    }
    let c = &v["configuration"];
    let f = &v["finish"];
    let mut s=format!("# {} — {}\n\nVerified in rt3engine on {} using {} with seed {}. Costs enabled, engine default difficulty. Requested computer players {}.\n\nBuild `{}`\n\n",
      text(&c["map"]),text(&f["result"]),text(&c["profile"]),text(&c["controller"]),c["seed"],c["computer_players"],text(&c["binary_sha256"]));
    if let Some(commit) = c["git_commit"].as_str() {
        writeln!(s, "Source revision `{}`.\n", plain(commit)).unwrap();
    }
    if let Some(boot) = v["boot"].as_object() {
        let versions: Vec<_> = boot
            .iter()
            .filter(|(key, value)| {
                value.is_u64() && !matches!(key.as_str(), "seed" | "months" | "computer_players")
            })
            .map(|(key, value)| format!("`{}={value}`", plain(key)))
            .collect();
        if !versions.is_empty() {
            writeln!(s, "Boot versions {}.\n", versions.join(", ")).unwrap();
        }
    }
    let opening = &v["opening"];
    if let (Some(date), Some(cash)) = (opening["date"].as_str(), opening["cash"].as_f64()) {
        writeln!(
            s,
            "The game opened in {} with ${cash:.0} in company cash and {} active rivals.\n",
            plain(date),
            opening["active_rivals"]
        )
        .unwrap();
    }
    if c["ordinary"] == true {
        writeln!(
            s,
            "Rank first in personal net worth after {} months.\n",
            c["months"]
        )
        .unwrap();
    } else {
        for (step, _) in steps {
            writeln!(s, "- {}", plain(step)).unwrap()
        }
    }
    let mut date = String::new();
    let mut chapter = "";
    for e in events {
        let instruction = instruction(e);
        if instruction.is_none() && e["note"].is_null() && e["reason"].is_null() {
            continue;
        }
        let at = e["tick"].as_u64().unwrap_or_default();
        let phase = if at < 360 {
            "Opening year"
        } else if at * 4 < f["tick"].as_u64().unwrap_or_default() * 3 {
            "Expansion"
        } else {
            "Final moves"
        };
        if phase != chapter {
            chapter = phase;
            writeln!(s, "\n## {phase}").unwrap()
        }
        if date != text(&e["date"]) {
            date = text(&e["date"]);
            writeln!(s, "\n### {date}\n").unwrap()
        }
        let seq = &e["after_seq"];
        if let Some(action) = instruction {
            writeln!(
                s,
                "- {action}. Company cash ${:.0} before and ${:.0} after (order {}).",
                e["cash_before"].as_f64().unwrap_or_default(),
                e["cash_after"].as_f64().unwrap_or_default(),
                e["seq"]
            )
            .unwrap()
        } else if let Some(note) = e["note"].as_str() {
            writeln!(
                s,
                "- {}. Cash ${:.0} (after order {seq}).",
                plain(note),
                e["cash"].as_f64().unwrap_or_default()
            )
            .unwrap();
        } else {
            let route = &e["route"];
            let action = if route.is_array() {
                format!("{} to {}", text(&route[0]), text(&route[1]))
            } else {
                "Borrow for expansion".into()
            };
            write!(s,"- {action}. {}. Estimated cost ${:.0} against ${:.0} available (through order {seq}).",text(&e["reason"]),e["estimated_cost"].as_f64().unwrap_or_default(),e["budget"].as_f64().unwrap_or_default()).unwrap();
            let alternative = &e["forecast_alternative"];
            if let Some(rate) = alternative["return_rate"].as_f64() {
                let route = &alternative["route"];
                writeln!(
                    s,
                    " The next eligible plan was {} to {}, with an estimated {:.1}% annual return.",
                    text(&route[0]),
                    text(&route[1]),
                    100.0 * rate,
                )
                .unwrap();
            } else {
                s.push('\n');
            }
        }
    }
    s.push_str("\n## Annual accounts (dollars)\n\nYear | Cash | Revenue | Costs | Debt | Personal net worth\n---|---:|---:|---:|---:|---:\n");
    for y in v["years"].as_array().into_iter().flatten() {
        writeln!(
            s,
            "{} | {:.0} | {:.0} | {:.0} | {:.0} | {}",
            y["year"],
            y["cash"].as_f64().unwrap(),
            y["revenue"].as_f64().unwrap(),
            y["costs"].as_f64().unwrap(),
            y["debt"].as_f64().unwrap(),
            y["net_worth"]
        )
        .unwrap();
    }
    let result = if c["ordinary"] == true {
        let mut table = String::from("Player | Net worth (dollars)\n---|---:\n");
        for row in f["standings"].as_array().into_iter().flatten() {
            let name = if row["human"] == true {
                "You".into()
            } else {
                format!("Rival {}", row["id"])
            };
            writeln!(table, "{name} | {}", row["net_worth"]).unwrap();
        }
        format!("{table}\nFirst place by personal net worth")
    } else {
        text(&f["scenario"])
    };
    writeln!(
        s,
        "\n## Finish\n\n{result}. Replay matched {} orders through {}. State `{}`.",
        f["orders"],
        text(&f["date"]),
        text(&f["state_sha256"])
    )
    .unwrap();
    if let Some(effects) = f["unsupported_event_effects"].as_object() {
        for (effect, count) in effects {
            writeln!(s, "\nEngine omitted {} ({count}).", plain(effect)).unwrap();
        }
    }
    writeln!(s, "\nThis documents one engine run. Compatibility with the commercial executable remains unverified.").unwrap();
    Ok(s)
}
