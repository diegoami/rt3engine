//! What a map says of its player's money (`docs/evidence/money-and-shares-v1.md`,
//! #403): what the player starts with, the company that waits for them if there is
//! one, and which deals the map bars.

use crate::companies::{self, Finance};
use crate::events::kind::{Action, Measure};
use crate::events::scenario::{read_scenario, Mode, Operand, Trigger};
use crate::map::{scenario_payload, SCENARIO_FRAME_AT};
use crate::players::{self, Chairman};

/// The sixteen places for players in the map's header: nine bytes each, with the cash
/// at the fifth (`0x00437220`, which reads them at `+0x69d8` of the scenario).
const PLAYERS_AT: usize = 0x322;
const PLAYER_BYTES: usize = 9;
const PLAYER_CASH_AT: usize = 4;

/// What the scenario can forbid, by the word of its record (`0x004c2ca0`,
/// `0x00476ff0`); the original's own help names them.
const TRADING_AT: usize = 0x4a7f;
const MARGIN_AT: usize = 0x4a83;
const STOCK_AT: usize = 0x4a87;
const BONDS_AT: usize = 0x4a8b;
const BANKRUPTCY_AT: usize = 0x4a8f;
const DIVIDEND_AT: usize = 0x4a93;
/// The same of the bulldozer, which its button asks (`0x0050e5c0`).
const BULLDOZER_AT: usize = 0x4adf;
/// That no company buys another, and that no chairman is dismissed and no company wound up
/// for doing badly (`0x00428ad0`).
const MERGING_AT: usize = 0x4adb;
const DISMISSAL_AT: usize = 0x4ac7;
const TAKEOVER_AT: usize = 0x4acf;
/// No company is founded, and nobody founds a second one.
const FOUNDING_AT: usize = 0x4ad3;
const ONE_COMPANY_AT: usize = 0x4ad7;

/// The deals a map bars, and the bulldozer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bars {
    /// Players may buy and sell no stock.
    pub trading: bool,
    /// They may not buy on margin.
    pub margin: bool,
    /// Companies may issue no stock and buy none back.
    pub stock: bool,
    /// Companies may issue and repay no bonds.
    pub bonds: bool,
    pub bankruptcy: bool,
    /// Companies may not change their dividend.
    pub dividend: bool,
    /// Nothing may be taken down.
    pub bulldozer: bool,
    /// No company may merge with another.
    pub merging: bool,
    /// The player's company is not wound up by its creditors, nor the player dismissed.
    pub dismissal: bool,
    /// Nobody becomes chairman of a company that another runs. No part of an opening's text:
    /// it bears on an order alone that no game had before.
    pub takeover: bool,
    /// A player who has lost their company founds no other. The same is true of it.
    pub another: bool,
}

/// How the player of a new game starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Start {
    /// The player's own cash.
    pub cash: i64,
    /// The company the map has them run, with the shares they hold of it. `None` where
    /// they found one.
    pub company: Option<(Finance, i64)>,
    pub bars: Bars,
}

/// Reads how a new game of a map starts. `None` for another version or a record that
/// does not read.
pub fn read(bytes: &[u8]) -> Option<Start> {
    crate::formats::meaning(bytes)?;
    scenario_payload(bytes)?;
    let object = &bytes[SCENARIO_FRAME_AT..];
    let word = |bytes: &[u8], at: usize| {
        let word = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(i32::from_le_bytes(word))
    };
    let barred = |at: usize| Some(word(object, at)? != 0);
    Some(Start {
        // The first place is the player's.
        cash: i64::from(word(bytes, PLAYERS_AT + PLAYER_CASH_AT)?),
        company: company(bytes),
        bars: Bars {
            trading: barred(TRADING_AT)?,
            margin: barred(MARGIN_AT)?,
            stock: barred(STOCK_AT)?,
            bonds: barred(BONDS_AT)?,
            bankruptcy: barred(BANKRUPTCY_AT)?,
            dividend: barred(DIVIDEND_AT)?,
            bulldozer: barred(BULLDOZER_AT)?,
            merging: barred(MERGING_AT)?,
            dismissal: barred(DISMISSAL_AT)?,
            takeover: barred(TAKEOVER_AT)?,
            another: barred(FOUNDING_AT)? || barred(ONE_COMPANY_AT)?,
        },
    })
}

/// A saved chairman's cash and company before any new-game events or funding.
pub fn read_saved(bytes: &[u8], save: &crate::save::SaveGame) -> Option<Start> {
    let bars = read(bytes)?.bars;
    let player = Chairman::read(save.players.records.first()?)?;
    if !player.cash.is_finite() || player.cash.abs() >= i64::MAX as f64 {
        return None;
    }
    let company = if player.company == 0 {
        None
    } else {
        let id = usize::try_from(player.company).ok()?;
        let held = i64::from(*player.holdings.get(id)?);
        let finance = save.companies.records.iter().filter_map(Finance::read);
        let books = finance
            .into_iter()
            .find(|one| one.id as usize == id && one.active)?;
        Some((books, held))
    };
    Some(Start {
        cash: player.cash as i64,
        company,
        bars,
    })
}

/// The company of the map's first player, unless the scenario winds it up as it starts.
fn company(bytes: &[u8]) -> Option<(Finance, i64)> {
    let player = players::read(bytes)?
        .records
        .first()
        .map(Chairman::read)??;
    let id = usize::try_from(player.company).ok().filter(|id| *id > 0)?;
    let companies = companies::read(bytes)?.records;
    let mut companies = companies.iter().filter_map(Finance::read);
    let finance = companies.find(|one| one.id as usize == id && one.active)?;
    let wound_up = read_scenario(bytes)?.events.iter().any(|event| {
        let named = |value: i32| value == id as i32;
        event.trigger == Trigger::ScenarioStart
            && event.mode != Mode::Multiplayer
            && event.effects[0]
                .effects
                .iter()
                .any(|effect| effect.action == Action::DeactivateCompany)
            && event.conditions.iter().all(|one| {
                one.measure != Measure::CompanyId
                    || matches!(one.operand, Operand::Value(value) if named(value))
            })
    });
    (!wound_up).then(|| (finance, i64::from(player.holdings[id])))
}

/// The bytes a player's place takes, for a test that makes a map.
pub const fn player_place(index: usize) -> usize {
    PLAYERS_AT + index * PLAYER_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The starts that are on record: the control save's player had $100,000 before
    /// founding a company, and the guide gives *Go West!* $250,000.
    #[test]
    fn the_installations_maps_say_what_a_player_starts_with() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the players' money");
            return;
        };
        let start = |name: &str| {
            let path = std::path::Path::new(&home).join("maps").join(name);
            read(&std::fs::read(path).unwrap()).expect("a start")
        };
        // Who may merge, and where nobody loses their company (#433).
        let bars = |name: &str| {
            let bars = start(name).bars;
            (bars.merging, bars.dismissal)
        };
        assert_eq!(bars("Britain.gmp"), (false, false));
        assert_eq!(bars("Third Republic.gmp"), (true, false));
        assert_eq!(bars("Chicago to New York.gmp"), (true, true));
        assert_eq!(bars("Louisiana.gmp"), (false, true));
        for (map, cash) in [
            ("British Isles.gmp", 100_000),
            ("Go West!.gmp", 250_000),
            ("Texas Tea.gmp", 100_000),
            ("Tex-Mex.gmp", 400_000),
        ] {
            let start = start(map);
            assert_eq!((start.cash, start.company), (cash, None), "{map}");
        }
        let canada = start("Eastern Canada.gmp");
        let (company, held) = canada.company.expect("its own company");
        assert_eq!((canada.cash, held), (150_000, 2_000));
        assert_eq!((company.shares, company.cash() as i64), (20_000, 904_791));
        // The guide of *Texas Tea* deals in shares and bonds, *Louisiana* bars both.
        assert_eq!(start("Texas Tea.gmp").bars, Bars::default());
        let bars = start("Louisiana.gmp").bars;
        assert!(bars.trading && bars.margin && bars.stock && bars.bonds);
        assert!(bars.bankruptcy && !bars.dividend);
        assert_eq!(player_place(1) - player_place(0), 9);
    }
}
