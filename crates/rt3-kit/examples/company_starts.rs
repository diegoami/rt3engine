//! Lists the companies and the chairmen each map given has as a game begins
//! (`docs/evidence/rivals-v1.md`).
//!
//! ```sh
//! cargo run --release -p rt3-kit --example company_starts -- "$RT3_HOME"/maps/*.gmp
//! ```

use rt3_kit::companies::{self, Finance, Line};
use rt3_kit::players::{self, Chairman};

fn main() {
    for path in std::env::args().skip(1) {
        let name = std::path::Path::new(&path)
            .file_stem()
            .map_or(path.clone(), |name| name.to_string_lossy().into_owned());
        let Ok(bytes) = std::fs::read(&path) else {
            eprintln!("{name}: does not read");
            continue;
        };
        println!("{name}");
        let companies = companies::read(&bytes).map_or(Vec::new(), |all| all.records);
        for record in &companies {
            let Some(one) = Finance::read(record) else {
                continue;
            };
            println!(
                "  company {} {:?} active {} chairman {} founded {} shares {} at {} cash {:.0} \
                 debt {:.0} track {:.0} stations {:.0} trains {:.0} revenue {:?}",
                one.id,
                companies::name(record).unwrap_or(""),
                one.active,
                one.chairman,
                one.founded_year,
                one.shares,
                one.share_price,
                one.cash(),
                one.debt(),
                one.line(Line::Track, 0).unwrap_or(0.0),
                one.line(Line::Stations, 0).unwrap_or(0.0),
                one.line(Line::Trains, 0).unwrap_or(0.0),
                (0..3)
                    .map(|ago| one.revenue(ago).unwrap_or(0.0) as i64)
                    .collect::<Vec<_>>(),
            );
        }
        let players = players::read(&bytes).map_or(Vec::new(), |all| all.records);
        for one in players.iter().filter_map(Chairman::read) {
            let held: Vec<(usize, i32)> = one.holdings.iter().copied().enumerate().collect();
            let held: Vec<_> = held.into_iter().filter(|one| one.1 != 0).collect();
            println!(
                "  player {} in use {} human {} cash {:.0} chairs {} holds {held:?}",
                one.id, one.in_use, one.human, one.cash, one.company
            );
        }
    }
}
