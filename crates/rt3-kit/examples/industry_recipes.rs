//! Lists what every building type makes and consumes, from the installation's
//! `.bca` files.
//!
//! ```sh
//! RT3_HOME=... cargo run -p rt3-kit --example industry_recipes [name part]
//! ```

use std::path::Path;
use std::process::ExitCode;

use rt3_kit::recipes::{Industry, Quantity};
use rt3_kit::typed::{scan_family, CargoType};

fn list(quantities: &[Quantity]) -> String {
    let parts: Vec<String> = quantities
        .iter()
        .map(|q| format!("{} {}", q.loads, q.cargo))
        .collect();
    parts.join(" + ")
}

fn main() -> ExitCode {
    let Ok(home) = std::env::var("RT3_HOME") else {
        eprintln!("set RT3_HOME to the installation");
        return ExitCode::FAILURE;
    };
    let wanted = std::env::args().nth(1).unwrap_or_default().to_lowercase();
    let data = Path::new(&home).join("Data");
    let cargo = scan_family(&data.join("CargoTypes"), "cty", CargoType::parse);
    let types = scan_family(&data.join("BuildingTypes"), "bca", Industry::parse);
    let failures: Vec<_> = cargo.failures.iter().chain(&types.failures).collect();
    for failure in &failures {
        eprintln!("{failure}");
    }
    let cutoff = |name: &str| {
        cargo
            .records
            .iter()
            .find(|(_, c)| c.name.eq_ignore_ascii_case(name))
            .map(|(_, c)| c.icon)
    };
    for (_, t) in &types.records {
        if t.rules.is_empty() || !t.name.to_lowercase().contains(&wanted) {
            continue;
        }
        print!("{} (from {}, ${}", t.label, t.first_year, t.build_cost());
        if let Some(cost) = t.upgrade_cost() {
            print!(", upgrade ${cost}");
        }
        println!(")");
        for r in &t.rules {
            let years = format!("{}-{}", r.first_year_with(cutoff), r.years.1);
            match &r.output {
                Some(q) if r.inputs.is_empty() => {
                    println!("  makes {} {} a year, {years}", q.loads, q.cargo);
                }
                Some(q) => println!(
                    "  {} -> {} {}, at most {} a year, {years}",
                    list(&r.inputs),
                    q.loads,
                    q.cargo,
                    t.yearly_output(r)
                ),
                None => println!("  wants {} a year, {years}", list(&r.inputs)),
            }
        }
    }
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
