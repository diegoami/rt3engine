//! Player collections (`0x32d0` / `0x5209`) from shipped maps and saves.
//!
//! Original loader: `RT3.exe 0x004777e0` (`gpdPlayerDB`). Fixed records are
//! 3,243 bytes; the 31-byte raw name field begins at record offset 8.
//! [`Chairman`] reads the personal money fields
//! (`docs/evidence/company-finance-v1.md`); biographies and the remaining
//! fields are not interpreted.

use crate::fixed::{FixedBlobCollection, FixedBlobRecord, HeaderWord, Spec};

pub type PlayerRecord = FixedBlobRecord;
pub type PlayerCollection = FixedBlobCollection;
pub const PLAYER_BLOB_BYTES: usize = 3_243;
pub const PLAYER_NAME_OFFSET: usize = 8;
pub const PLAYER_NAME_BYTES: usize = 31;
const PERSON_AT: usize = 0x1e1;

pub fn name_bytes(record: &PlayerRecord) -> Option<&[u8]> {
    record
        .data
        .get(PLAYER_NAME_OFFSET..PLAYER_NAME_OFFSET + PLAYER_NAME_BYTES)
}

pub fn name(record: &PlayerRecord) -> Option<&str> {
    let used = name_bytes(record)?.split(|byte| *byte == 0).next()?;
    if used.is_empty() || !used.iter().all(|byte| (32..127).contains(byte)) {
        return None;
    }
    std::str::from_utf8(used).ok()
}

pub fn read(bytes: &[u8]) -> Option<PlayerCollection> {
    crate::fixed::read(
        bytes,
        Spec {
            outer: 0x32d0,
            inner: 0x5209,
            record_bytes: PLAYER_BLOB_BYTES,
            header_record_bytes: PLAYER_BLOB_BYTES as u32,
            alternate_record_bytes: None,
            nominal_slots: 4,
            header_word: HeaderWord::Fixed(0),
            max_capacity: 64,
            end_tags: 2,
            trailer: false,
            end: [0x520a, 0x520b],
        },
    )
}

/// Whether a person plays them, and not the computer (`+0x1e1`).
pub fn is_a_person(record: &PlayerRecord) -> bool {
    let mark = record.data.get(PERSON_AT..PERSON_AT + 4);
    mark.is_some_and(|mark| mark.iter().any(|byte| *byte != 0))
}

/// Which of the original's characters a player is: the byte that chooses their traits
/// (`0x004073a0`, `0x00401c50`).
const CHARACTER_AT: usize = 0x291;

pub fn character(record: &PlayerRecord) -> Option<u8> {
    record.data.get(CHARACTER_AT).copied()
}

/// Whether the broker has called for money and waits for it: by when (`0x004771e0`).
pub fn has_a_margin_call(record: &PlayerRecord) -> bool {
    let until = record.data.get(CALLED_UNTIL..CALLED_UNTIL + 4);
    until.is_some_and(|until| until.iter().any(|byte| *byte != 0))
}

const CALLED_UNTIL: usize = 0x296;

/// Companies a chairman can hold shares of, indexed by company id.
pub const HOLDING_SLOTS: usize = 32;
/// Yearly rows of the personal history.
const HISTORY_YEARS: usize = 10;

/// Cash and stock value at one yearly snapshot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorthSnapshot {
    pub cash: f64,
    pub stock: f64,
}

/// The personal money of one player record.
#[derive(Debug, Clone, PartialEq)]
pub struct Chairman {
    pub id: u32,
    /// False for the spare slots of a scenario.
    pub in_use: bool,
    /// Cash on hand; negative after buying on margin.
    pub cash: f64,
    /// Shares held per company id; negative when sold short.
    pub holdings: [i32; HOLDING_SLOTS],
    /// The company this player chairs, 0 for none.
    pub company: i32,
    pub human: bool,
    /// Newest first (`0x00476810`).
    pub history: Vec<WorthSnapshot>,
    /// The four player variables of the event editor.
    pub variables: [i32; 4],
}

impl Chairman {
    pub fn read(record: &PlayerRecord) -> Option<Self> {
        let data = record.data.as_slice();
        if data.len() != PLAYER_BLOB_BYTES {
            return None;
        }
        let int = |at: usize| Some(i32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
        let double = |at: usize| Some(f64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?));
        let mut holdings = [0; HOLDING_SLOTS];
        for (company, shares) in holdings.iter_mut().enumerate() {
            *shares = int(0x15d + company * 4)?;
        }
        let mut variables = [0; 4];
        for (index, value) in variables.iter_mut().enumerate() {
            *value = int(0x367 + index * 4)?;
        }
        Some(Self {
            id: int(0)? as u32,
            in_use: int(4)? != 0,
            cash: double(0x154)?,
            holdings,
            company: int(0x1dd)?,
            human: int(0x1e1)? != 0,
            history: (0..HISTORY_YEARS)
                .map(|year| {
                    Some(WorthSnapshot {
                        cash: double(0x1e9 + year * 16)?,
                        stock: double(0x1f1 + year * 16)?,
                    })
                })
                .collect::<Option<_>>()?,
            variables,
        })
    }

    /// The value of the holdings at `price` per share of a company id
    /// (`0x00476320`). `None` when a held company has no price.
    pub fn stock_value(&self, price: impl Fn(usize) -> Option<f64>) -> Option<f64> {
        self.positions(price).map(|values| values.iter().sum())
    }

    /// Personal net worth, stock plus cash (`0x004767a0`, selector 3).
    pub fn net_worth(&self, price: impl Fn(usize) -> Option<f64>) -> Option<f64> {
        Some(self.stock_value(price)? + self.cash)
    }

    /// Cash plus what the holdings secure on margin: half of a long
    /// position, less one and a half times a short one (`0x004763b0`).
    /// A margin call follows when it falls below zero (`0x004771e0`).
    pub fn purchasing_power(&self, price: impl Fn(usize) -> Option<f64>) -> Option<f64> {
        let secured: f64 = self
            .positions(price)?
            .iter()
            .map(|value| value / 2.0 + value.min(0.0))
            .sum();
        Some(secured + self.cash)
    }

    fn positions(&self, price: impl Fn(usize) -> Option<f64>) -> Option<Vec<f64>> {
        self.holdings
            .iter()
            .enumerate()
            .filter(|(_, &shares)| shares != 0)
            .map(|(company, &shares)| Some(price(company)? * f64::from(shares)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn chairman(cash: f64, holdings: &[(usize, i32)]) -> Chairman {
        let mut data = vec![0; PLAYER_BLOB_BYTES];
        data[0] = 1;
        data[4] = 1;
        data[0x154..0x15c].copy_from_slice(&cash.to_le_bytes());
        for &(company, shares) in holdings {
            let at = 0x15d + company * 4;
            data[at..at + 4].copy_from_slice(&shares.to_le_bytes());
        }
        data[0x1dd] = 3;
        Chairman::read(&PlayerRecord { data }).expect("chairman")
    }

    #[test]
    fn net_worth_is_stock_plus_cash() {
        // Negative cash beside a positive net worth: stock bought on margin.
        let player = chairman(-10_000.0, &[(3, 2_000)]);
        let price = |company| (company == 3).then_some(55.0);
        assert_eq!(player.company, 3);
        assert_eq!(player.stock_value(price), Some(110_000.0));
        assert_eq!(player.net_worth(price), Some(100_000.0));
        assert_eq!(player.purchasing_power(price), Some(45_000.0));
        assert_eq!(player.net_worth(|_| None), None);
    }

    #[test]
    fn a_short_position_counts_against_net_worth_and_margin() {
        let player = chairman(100_000.0, &[(2, -1_000)]);
        assert_eq!(player.net_worth(|_| Some(20.0)), Some(80_000.0));
        assert_eq!(player.purchasing_power(|_| Some(20.0)), Some(70_000.0));
    }

    #[test]
    fn refuses_a_short_player_record() {
        let data = vec![0; PLAYER_BLOB_BYTES - 1];
        assert_eq!(Chairman::read(&PlayerRecord { data }), None);
    }

    /// Founding a company took 110,000 of stock for 110,000 of cash: the net
    /// worth of the founder is unchanged at 100,000.
    #[test]
    fn the_control_save_founder_is_worth_what_he_started_with() {
        let Ok(path) = std::env::var("RT3_CONTROL_SAVE") else {
            eprintln!("RT3_CONTROL_SAVE unset; skipping the save check");
            return;
        };
        let bytes = fs::read(path).unwrap();
        let prices: Vec<_> = crate::companies::read(&bytes)
            .unwrap()
            .records
            .iter()
            .map(|record| crate::companies::Finance::read(record).unwrap())
            .map(|finance| (finance.id as usize, f64::from(finance.share_price)))
            .collect();
        let price = |id| prices.iter().find(|p| p.0 == id).map(|p| p.1);
        let founder = Chairman::read(&read(&bytes).unwrap().records[0]).unwrap();
        assert!(founder.human && founder.in_use);
        assert_eq!((founder.company, founder.holdings[3]), (3, 2_000));
        assert_eq!(founder.cash, -10_000.0);
        assert_eq!(founder.net_worth(price), Some(100_000.0));
    }

    #[test]
    fn reads_all_shipped_player_collections() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed player check");
            return;
        };
        let mut paths = Vec::new();
        for dir in ["maps", "Data/Tutorial"] {
            paths.extend(
                fs::read_dir(std::path::Path::new(&home).join(dir))
                    .unwrap()
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("gmp")),
            );
        }
        paths.sort();
        assert_eq!(paths.len(), 43);
        let mut current = 0;
        let mut total = 0;
        for path in paths {
            let bytes = fs::read(&path).unwrap();
            current += 1;
            let collection = read(&bytes).expect("player collection");
            total += collection.records.len();
            for record in collection.records {
                assert_eq!(record.data.len(), PLAYER_BLOB_BYTES);
                assert!(name(&record).is_some());
                let name = name_bytes(&record).unwrap();
                let used = name.split(|byte| *byte == 0).next().unwrap();
                assert!(!used.is_empty());
                assert!(used.iter().all(|byte| (32..127).contains(byte)));
            }
        }
        assert_eq!(current, 43);
        assert_eq!(total, 145);
    }
}
