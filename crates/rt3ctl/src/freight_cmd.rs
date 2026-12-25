//! `rt3ctl sim freight` — run the original's freight model on a map without a
//! railway (`docs/evidence/freight-model-v1.md`).
//!
//! The command draws the towns of a new game, runs the three years that come
//! before its opening and then the months asked for. It reports each cargo at
//! the opening, at each year's end and at the end.

use std::fmt::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use engine::freight::{Flow, Freight, Loaded, MONTHS_A_YEAR};
use rt3_kit::save::sha256;
use rt3_kit::typed::plain_name;
use serde_json::{json, Value};

use crate::profile::Choice;
use crate::sim_cmd::{file_label, resolve_map};

/// Arguments of `rt3ctl sim freight`.
pub struct SimFreight {
    pub name: String,
    pub path: Option<PathBuf>,
    pub months: u32,
    pub seed: u64,
    pub json: bool,
}

/// Parses the arguments after `sim freight`.
pub fn parse<'a, I>(mut args: I) -> Result<SimFreight, String>
where
    I: Iterator<Item = &'a String>,
{
    let mut name = None;
    let mut freight = SimFreight {
        name: String::new(),
        path: None,
        months: 0,
        seed: 0,
        json: false,
    };
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| format!("sim freight: {arg} needs a value"))
        };
        match arg.as_str() {
            "--json" => freight.json = true,
            "--path" => freight.path = Some(PathBuf::from(value()?)),
            "--months" => {
                let months = value()?;
                freight.months = months
                    .parse()
                    .map_err(|_| format!("sim freight: bad --months {months:?}"))?;
            }
            "--seed" => {
                let seed = value()?;
                freight.seed = seed
                    .parse()
                    .map_err(|_| format!("sim freight: bad --seed {seed:?}"))?;
            }
            other if other.starts_with("--") => {
                return Err(format!("sim freight: unknown option {other}"));
            }
            other if name.is_some() => {
                return Err(format!("sim freight: unexpected extra argument {other}"));
            }
            other => name = Some(other.to_string()),
        }
    }
    freight.name = name.ok_or_else(|| "sim freight needs a map name".to_string())?;
    Ok(freight)
}

/// One cargo at one moment. What was made, used and wasted counts from the
/// moment before.
struct Row {
    cargo: String,
    flow: Flow,
    stock: f64,
    demand: f64,
    /// Dollars in the cheapest, the middle and the dearest cell of land.
    price: [i32; 3],
    cheapest: String,
    dearest: String,
}

struct Moment {
    year: i32,
    month: u32,
    rows: Vec<Row>,
}

fn moment(loaded: &Loaded, freight: &Freight, before: &mut [Flow]) -> Moment {
    let ground = &freight.map().ground;
    let place = |cell: usize| {
        let site = loaded.nearest(cell);
        site.map_or_else(String::new, |site| site.name.clone())
    };
    let mut rows = Vec::new();
    for (index, cargo) in freight.map().cargo.iter().enumerate() {
        if cargo.express || !freight.is_traded(index) {
            continue;
        }
        let mut cells: Vec<(i32, usize)> = (0..ground.cells())
            .filter(|&cell| !ground.is_water(cell))
            .map(|cell| (freight.price(cell, index), cell))
            .collect();
        cells.sort_unstable();
        let (Some(low), Some(high)) = (cells.first(), cells.last()) else {
            continue;
        };
        let now = freight.flow(index);
        let then = std::mem::replace(&mut before[index], now);
        rows.push(Row {
            cargo: cargo.name.clone(),
            flow: Flow {
                made: now.made - then.made,
                used: now.used - then.used,
                wasted: now.wasted - then.wasted,
            },
            stock: (0..ground.cells()).map(|c| freight.stock(c, index)).sum(),
            demand: (0..ground.cells()).map(|c| freight.demand(c, index)).sum(),
            price: [low.0, cells[cells.len() / 2].0, high.0],
            cheapest: place(low.1),
            dearest: place(high.1),
        });
    }
    Moment {
        year: freight.year(),
        month: freight.month(),
        rows,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn to_json(moment: &Moment) -> Value {
    let round = |value: f64| (value * 100.0).round() / 100.0;
    let rows: Vec<Value> = moment
        .rows
        .iter()
        .map(|row| {
            json!({
                "cargo": row.cargo,
                "made": round(row.flow.made),
                "used": round(row.flow.used),
                "wasted": round(row.flow.wasted),
                "stock": round(row.stock),
                "demand": round(row.demand),
                "price": {"low": row.price[0], "median": row.price[1], "high": row.price[2]},
                "cheapest": row.cheapest,
                "dearest": row.dearest,
            })
        })
        .collect();
    json!({"year": moment.year, "month": moment.month, "cargo": rows})
}

fn to_text(moment: &Moment) -> String {
    let mut out = format!("\n{}, month {}\n", moment.year, moment.month);
    let _ = writeln!(
        out,
        "{:<12}{:>7}{:>7}{:>7}{:>7}{:>7}  {:<16}cheapest and dearest by",
        "cargo", "made", "used", "wasted", "stock", "demand", "price, $K"
    );
    for row in &moment.rows {
        let [low, median, high] = row.price.map(|p| (f64::from(p) / 1000.0).round());
        let _ = writeln!(
            out,
            "{:<12}{:>7.1}{:>7.1}{:>7.1}{:>7.1}{:>7.1}  {:<16}{} / {}",
            plain_name(&row.cargo),
            row.flow.made,
            row.flow.used,
            row.flow.wasted,
            row.stock,
            row.demand,
            format!("{low} {median} {high}"),
            row.cheapest,
            row.dearest
        );
    }
    out
}

/// Runs `rt3ctl sim freight`.
pub fn run(args: SimFreight, choice: &Choice) -> ExitCode {
    let source = match choice.open(args.path.clone()) {
        Ok(source) => source,
        Err(none) => {
            eprintln!("rt3ctl: {}", none.message);
            return ExitCode::from(none.exit_code());
        }
    };
    let map = match resolve_map(source.root(), &args.name) {
        Ok(path) => path,
        Err(message) => {
            eprintln!("rt3ctl: {message}");
            return ExitCode::from(2);
        }
    };
    let loaded = match source.freight(&map) {
        Ok(loaded) => loaded,
        Err(error) => {
            eprintln!("rt3ctl: {}: {}", file_label(&map), error.detail());
            return ExitCode::from(1);
        }
    };
    let mut freight = match loaded.open(args.seed) {
        Ok(freight) => freight,
        Err(error) => {
            eprintln!("rt3ctl: {}: {error}", file_label(&map));
            return ExitCode::from(1);
        }
    };
    let mut before = vec![Flow::default(); freight.map().cargo.len()];
    let mut moments = vec![moment(&loaded, &freight, &mut before)];
    for month in 1..=args.months {
        freight.advance_month();
        if month % MONTHS_A_YEAR == 0 || month == args.months {
            moments.push(moment(&loaded, &freight, &mut before));
        }
    }
    let digest = hex(&sha256(freight.state().as_bytes()));
    let buildings = freight.map().buildings.len();
    if args.json {
        let mut report = json!({
            "map": args.name,
            "seed": args.seed,
            "months": args.months,
            "buildings": buildings,
            "upgrades": freight.upgrades(),
            "missing": loaded.missing,
            "moments": moments.iter().map(to_json).collect::<Vec<_>>(),
            "state_sha256": digest,
        });
        if let Some(profile) = source.report() {
            report["profile"] = profile;
        }
        println!("{report:#}");
        return ExitCode::SUCCESS;
    }
    println!(
        "{}: {} towns, {buildings} buildings, {} upgraded",
        args.name,
        loaded.towns.len(),
        freight.upgrades()
    );
    for moment in &moments {
        print!("{}", to_text(moment));
    }
    for missing in &loaded.missing {
        println!("missing: {missing}");
    }
    println!("\nstate {digest}");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Result<SimFreight, String> {
        let words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        parse(words.iter())
    }

    #[test]
    fn reads_its_arguments() {
        let freight = args("Germantown --months 12 --seed 7 --json").unwrap();
        assert_eq!(freight.name, "Germantown");
        assert_eq!((freight.months, freight.seed), (12, 7));
        assert!(freight.json && freight.path.is_none());
        for wrong in [
            "",
            "A B",
            "A --months",
            "A --months x",
            "A --seed --json",
            "A --x",
        ] {
            assert!(args(wrong).is_err(), "{wrong:?}");
        }
    }
}
