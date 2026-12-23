//! Prints how a new game of each map given starts: the player's cash, the company that
//! waits, and the deals that are barred (`docs/evidence/money-and-shares-v1.md`).
//!
//! ```sh
//! cargo run --release -p rt3-kit --example money_starts -- "$RT3_HOME"/maps/*.gmp
//! ```

use rt3_kit::companies::Founding;

fn main() {
    for path in std::env::args().skip(1) {
        let name = std::path::Path::new(&path)
            .file_stem()
            .map_or(path.clone(), |name| name.to_string_lossy().into_owned());
        let start = std::fs::read(&path)
            .ok()
            .and_then(|b| rt3_kit::money::read(&b));
        let Some(start) = start else {
            eprintln!("{name}: does not read");
            continue;
        };
        let company = match &start.company {
            Some((one, held)) => format!(
                "runs a company of {} shares at ${} with ${:.0}, {held} of them the player's",
                one.shares,
                one.share_price,
                one.cash()
            ),
            None => {
                let new = Founding::of(start.cash);
                format!(
                    "founds one of {} shares at ${} with ${}, {} of them for ${}",
                    new.shares, new.first_price, new.cash, new.founders, new.paid
                )
            }
        };
        let bars = start.bars;
        let barred = [
            ("trading", bars.trading),
            ("margin", bars.margin),
            ("stock", bars.stock),
            ("bonds", bars.bonds),
            ("bankruptcy", bars.bankruptcy),
            ("dividend", bars.dividend),
        ];
        let barred: Vec<&str> = barred.iter().filter(|b| b.1).map(|b| b.0).collect();
        println!(
            "{name}: ${}, {company}; barred: {}",
            start.cash,
            barred.join(" ")
        );
    }
}
