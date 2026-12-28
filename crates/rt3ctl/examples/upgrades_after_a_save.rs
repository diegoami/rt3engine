//! How many industries have upgraded themselves by each January of the ten years after a save
//! of the original, for some seeds (#699). Each question of the map gets its first answer.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example upgrades_after_a_save -- <save.gms> <first seed> <last>
//! ```

use engine::session::SessionOrder;
use rt3ctl::session_cmd::new_imported_save_session;

const TICKS_A_YEAR: u64 = 360;
const YEARS: u64 = 10;

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [save, first, last] = arguments.as_slice() else {
        return Err("name a save, the first seed and the last".to_string());
    };
    let home = std::env::var_os("RT3_HOME").ok_or("RT3_HOME is unset")?;
    let seed = |words: &String| words.parse::<u64>().map_err(|error| error.to_string());
    for seed in seed(first)?..=seed(last)? {
        let mut game = new_imported_save_session(home.as_ref(), save.as_ref(), 600, seed)?;
        let mut upgraded = Vec::new();
        for tick in 1..=YEARS * TICKS_A_YEAR {
            while let Some(event) = game.asked().map(|one| one.event.id) {
                let order = SessionOrder::AnswerChoice { event, answer: 1 };
                game.apply(order)
                    .map_err(|refusal| format!("{refusal:?}"))?;
            }
            game.step_ticks(1);
            if tick % TICKS_A_YEAR == 0 {
                let all = game.industries().into_iter();
                upgraded.push(all.filter(|one| one.upgraded).count());
            }
        }
        println!("seed {seed}: {upgraded:?}");
    }
    Ok(())
}
