//! Company collections (`0x32ce` / `0x61a9`) from shipped maps and saves.
//!
//! Original loader: `RT3.exe 0x00429b90` (`gpdCompanyDB`). Fixed records are
//! 30,340 bytes; the raw name field begins at record offset 4. A little-endian
//! year is at offset 67: the constructor (`0x00428420`) and every change of
//! chairman (`0x00427c70`) write it, so it is the year the present chairman
//! took over, and the founding date itself is the packed date at offset 343.
//!
//! [`Finance`] reads the money fields: cash, bonds, shares, the yearly ledger
//! lines, the haulage counters and the per-territory accounts
//! (`docs/evidence/company-finance-v1.md`). Mask semantics remain open.

use crate::fixed::{FixedBlobCollection, FixedBlobRecord, HeaderWord, Spec};

mod deals;
mod merger;
mod rival;

pub use merger::{carries, Confidence, Mood, SALVAGE};
pub use rival::{Deeds, Holders, YEARS_OF_LOSS};

pub use deals::{
    earned_on_cash, Dividend, Founding, Range, BOND, BOND_FEE, BOND_YEARS, BUY_BACK_FEE,
    FOUNDERS_SALARY, ISSUE_FEE, LEAST_ISSUE_PRICE, LEAST_RATING, MONTH_MINUTES, MOST_BONDS,
    OVERHEAD_AT_FIRST, YEAR_MINUTES,
};

pub type CompanyRecord = FixedBlobRecord;
pub type CompanyCollection = FixedBlobCollection;
pub const COMPANY_BLOB_BYTES: usize = 30_340;
pub const COMPANY_NAME_OFFSET: usize = 4;
pub const COMPANY_NAME_BYTES: usize = 64;
pub const COMPANY_FOUNDED_YEAR_OFFSET: usize = 67;

pub fn name_bytes(record: &CompanyRecord) -> Option<&[u8]> {
    record
        .data
        .get(COMPANY_NAME_OFFSET..COMPANY_NAME_OFFSET + COMPANY_NAME_BYTES)
}

pub fn name(record: &CompanyRecord) -> Option<&str> {
    let used = name_bytes(record)?.split(|byte| *byte == 0).next()?;
    if used.is_empty() || !used.iter().all(|byte| (32..127).contains(byte)) {
        return None;
    }
    std::str::from_utf8(used).ok()
}

/// How far a company is from what the level of difficulty gives a person's to what it gives
/// a computer's, 0 to 1 (`docs/evidence/difficulty-v1.md`).
pub fn leans(record: &CompanyRecord) -> Option<f32> {
    f32_at(&record.data, 0xd31).filter(|leans| (0.0..=1.0).contains(leans))
}

pub fn founded_year(record: &CompanyRecord) -> Option<u32> {
    let end = COMPANY_FOUNDED_YEAR_OFFSET.checked_add(4)?;
    Some(u32::from_le_bytes(
        record
            .data
            .get(COMPANY_FOUNDED_YEAR_OFFSET..end)?
            .try_into()
            .ok()?,
    ))
}

pub fn read(bytes: &[u8]) -> Option<CompanyCollection> {
    crate::fixed::read(
        bytes,
        Spec {
            outer: 0x32ce,
            inner: 0x61a9,
            record_bytes: COMPANY_BLOB_BYTES,
            header_record_bytes: COMPANY_BLOB_BYTES as u32,
            alternate_record_bytes: None,
            nominal_slots: 5,
            header_word: HeaderWord::ActiveCount,
            max_capacity: 64,
            end_tags: 2,
            trailer: false,
            end: [0x61aa, 0x61ab],
        },
    )
}

/// Ledger lines kept per year, in the executable's numbering. The labels are
/// the ones the string table at `RT3.exe 0x00620b8c` gives the same indices.
/// Costs and debt are stored as negative numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Line {
    ExpressRevenue = 1,
    FreightRevenue = 2,
    IndustryProfits = 3,
    MiscRevenue = 4,
    TrackMaintenance = 5,
    StationMaintenance = 6,
    TrainMaintenance = 7,
    Fuel = 8,
    Interest = 9,
    Overhead = 10,
    Salaries = 11,
    MiscCosts = 12,
    Cash = 13,
    Stations = 14,
    Track = 15,
    Trains = 16,
    IndustryBuildings = 17,
    /// Outstanding bonds, as a negative number.
    Bonds = 18,
}

impl Line {
    const REVENUE: [Line; 4] = [
        Line::ExpressRevenue,
        Line::FreightRevenue,
        Line::IndustryProfits,
        Line::MiscRevenue,
    ];
    /// Every cost but interest (computed line `0x2e`).
    const OPERATING: [Line; 7] = [
        Line::TrackMaintenance,
        Line::StationMaintenance,
        Line::TrainMaintenance,
        Line::Fuel,
        Line::Overhead,
        Line::Salaries,
        Line::MiscCosts,
    ];
    const ASSETS: [Line; 5] = [
        Line::Cash,
        Line::Stations,
        Line::Track,
        Line::Trains,
        Line::IndustryBuildings,
    ];
}

/// Per-year lines above the ledger, valid for finished years only.
const LINE_BOOK_VALUE_PER_SHARE: usize = 29;
const LINE_REVENUE_PER_SHARE: usize = 30;
const LINE_EARNINGS_PER_SHARE: usize = 31;
const LINE_DIVIDEND_PER_SHARE: usize = 32;

/// What the state of the economy makes of a price.
const ECONOMY: [f64; 5] = [0.8, 0.9, 1.0, 1.1, 1.2];

/// The loads hauled, and the next line times their miles: of all, of what travels, of goods.
const LOADS_HAULED: usize = 22;

/// The trains that broke down, and the next line those that crashed.
const BREAKDOWNS: usize = 19;

const LINES: usize = 43;
/// The current year and the ten before it.
pub const LEDGER_YEARS: usize = 11;
const LEDGER: usize = 0xd7f;
const LIFETIME: usize = 0x1c47;
const MAX_BONDS: usize = MOST_BONDS;
/// Cargo slots of every per-cargo table. A slot is the one-based position in
/// the installed cargo catalogue sorted by name; slot 0 is unused.
pub const CARGO_SLOTS: usize = 53;
/// Territory accounts in a company record, indexed by territory slot; slot 0
/// names no territory.
pub const TERRITORY_SLOTS: usize = 25;
const TERRITORY_ACCOUNTS: usize = 0x1d9f;
const TERRITORY_ACCOUNT_BYTES: usize = 0x38d;
/// The entry of the effect tables that scales a share price.
const SHARE_PRICE_EFFECT: usize = 0x37;
const COMPANY_EFFECTS: usize = 0x35b;
const TRACK_LEFT: usize = 0x7680;
/// The year in which the shareholders warned the chairman last (`0x00429623`).
const WARNED_IN: usize = 0x357;

/// One issued bond.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bond {
    pub principal: i32,
    pub due_year: i32,
    /// Yearly rate as a fraction.
    pub rate: f32,
}

/// A counter kept for the current year and for all the years before it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Counter {
    pub this_year: f32,
    pub prior_years: f32,
}

impl Counter {
    /// The "LTD" value of the event variables.
    pub fn lifetime(self) -> f32 {
        self.this_year + self.prior_years
    }
}

/// Which loads are asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hauled {
    All = 0,
    /// Passengers, mail and troops.
    Express = 1,
    Goods = 2,
}

/// How fast a company hauled, of one kind of cargo or of all (`0x0042a2e0`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Haste {
    /// This year's loads times the miles they went.
    pub miles: f32,
    /// The same, each times its train's mean speed.
    pub sped: f32,
    /// The mean speed of the finished years ([`speed_to_date`]).
    pub before: f64,
}

/// What a company did in one territory.
#[derive(Debug, Clone, PartialEq)]
pub struct TerritoryAccount {
    /// Whether the company may lay track and run trains there.
    pub access: bool,
    /// Loads delivered to stations in the territory.
    pub loads_to: Counter,
    /// Delivered loads whose train last stopped in the territory: the start
    /// of the leg, not where the cargo was made.
    pub loads_from: Counter,
    pub revenue_to: Counter,
    pub revenue_from: Counter,
    /// Single, double and transition track pieces.
    pub track_pieces: [i32; 3],
    pub cargo_to: Vec<Counter>,
    pub cargo_from: Vec<Counter>,
}

/// The money side of one company record.
#[derive(Debug, Clone, PartialEq)]
pub struct Finance {
    pub id: u32,
    /// False once the company is liquidated or merged away.
    pub active: bool,
    /// Player slot of the chairman, 0 for none.
    pub chairman: i32,
    pub founded_year: u16,
    /// The year in which its chairman took the chair (`+0x43`). No part of the books' text.
    pub chaired_since: u16,
    /// Shares outstanding.
    pub shares: i32,
    /// Dividend per share and year, paid in quarters.
    pub dividend_rate: f32,
    /// Buying pressure of recent trades, in shares; sales are negative.
    pub trade_pressure: f32,
    pub first_share_price: f32,
    /// The share price as last computed.
    pub share_price: f32,
    pub bonds: Vec<Bond>,
    pub chairman_salary: i32,
    /// Overhead for this year, charged in twelfths.
    pub yearly_overhead: i32,
    pub bankruptcy_year: i32,
    pub founded_minutes: i32,
    /// Paid out per share in this year.
    pub dividends_paid: f32,
    /// How the chairman did, about -100 to 100 (ledger line 41).
    pub performance: i32,
    /// The year of the chairman's last bonus, 0 for none.
    pub bonus_year: i32,
    /// This year's trains that broke down, and those that crashed (`0x00423fe0`,
    /// `0x00423fd0`). No part of the books' text.
    pub mishaps_now: [i32; 2],
    /// When stock was issued last and the time before, in minutes; `None` for
    /// never.
    pub issued: [Option<i32>; 2],
    /// `[line][years ago]`; read it through [`Finance::line`].
    ledger: Vec<[f64; LEDGER_YEARS]>,
    lifetime: Vec<f64>,
    pub loads: Counter,
    pub express_loads: Counter,
    pub freight_loads: Counter,
    /// Of all, of what travels and of goods.
    pub haste: [Haste; 3],
    pub cargo: Vec<Counter>,
    pub territories: Vec<TerritoryAccount>,
    /// The four company variables of the event editor.
    pub variables: [i32; 4],
    share_price_effect: i32,
    /// How many pieces of track the scenario still lets it lay; `None` for no limit.
    pub track_left: Option<usize>,
    /// The year in which the shareholders warned the chairman last, 0 before the first time.
    pub warned_in: u32,
}

/// What a share price depends on outside the company record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Market {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub minutes: i32,
    /// 0 depression to 4 boom, 2 normal.
    pub economy: usize,
    /// Prime rate as a fraction.
    pub prime_rate: f32,
    /// What events multiply every share price by.
    pub share_price_factor: f64,
    /// Points that events add to every credit rating, and to the prime rate of the
    /// companies in percent.
    pub credit_effect: i32,
    pub prime_effect: i32,
}

fn bytes_at<const N: usize>(data: &[u8], at: usize) -> Option<[u8; N]> {
    data.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn i32_at(data: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(bytes_at(data, at)?))
}

fn f32_at(data: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_le_bytes(bytes_at(data, at)?))
}

fn f64_at(data: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(bytes_at(data, at)?))
}

/// A company's mean speed since its founding once a year has ended whose own mean was
/// `year` (`0x00425bc0`): the mean of the years, but the first two and those with less
/// than a tenth of a mile an hour in a way of its own. `years` is how many after the
/// founding's the year is.
pub fn speed_to_date(before: f64, year: f64, years: i32) -> f64 {
    const LEAST: f64 = 0.1;
    if year < LEAST {
        return before;
    }
    if before <= LEAST {
        return year;
    }
    let years = f64::from(years.max(1));
    (years * before + year) / (years + 1.0)
}

/// An entry of an effect table as a factor.
fn effect_factor(effect: i32) -> f64 {
    1.0 + f64::from(effect.max(-99)) / 100.0
}

/// A date of a stock issue in minutes. A company that issued none has the year
/// 1800 there.
fn issue_date(data: &[u8], at: usize) -> Option<Option<i32>> {
    let year = i32::from(u16::from_le_bytes(bytes_at(data, at)?));
    let [month, _, day] = bytes_at::<3>(data, at + 2)?.map(i32::from);
    let days = (year * 12 + month - 1) * 28 + day - 1;
    Some((year > 1_800).then_some(days * 1_440))
}

fn counter(data: &[u8], this_year: usize, prior_years: usize) -> Option<Counter> {
    Some(Counter {
        this_year: f32_at(data, this_year)?,
        prior_years: f32_at(data, prior_years)?,
    })
}

fn cargo_counters(data: &[u8], this_year: usize, prior_years: usize) -> Option<Vec<Counter>> {
    (0..CARGO_SLOTS)
        .map(|slot| counter(data, this_year + slot * 4, prior_years + slot * 4))
        .collect()
}

impl TerritoryAccount {
    fn read(data: &[u8], territory: usize) -> Option<Self> {
        let at = TERRITORY_ACCOUNTS + territory * TERRITORY_ACCOUNT_BYTES;
        Some(Self {
            access: *data.get(at)? != 0,
            loads_to: counter(data, at + 0x01, at + 0x05)?,
            loads_from: counter(data, at + 0x09, at + 0x0d)?,
            revenue_to: counter(data, at + 0x11, at + 0x15)?,
            revenue_from: counter(data, at + 0x19, at + 0x1d)?,
            track_pieces: [
                i32_at(data, at + 0x21)?,
                i32_at(data, at + 0x25)?,
                i32_at(data, at + 0x29)?,
            ],
            cargo_to: cargo_counters(data, at + 0x3d, at + 0x111)?,
            cargo_from: cargo_counters(data, at + 0x1e5, at + 0x2b9)?,
        })
    }
}

impl Finance {
    /// Reads the money fields, or `None` for a short record or a bond count
    /// the original does not allow.
    pub fn read(record: &CompanyRecord) -> Option<Self> {
        let data = record.data.as_slice();
        if data.len() != COMPANY_BLOB_BYTES {
            return None;
        }
        let bond_count = usize::try_from(i32_at(data, 0x5b)?).ok()?;
        if bond_count > MAX_BONDS {
            return None;
        }
        let bonds = (0..bond_count)
            .map(|bond| {
                let at = 0x5f + bond * 12;
                Some(Bond {
                    principal: i32_at(data, at)?,
                    due_year: i32_at(data, at + 4)?,
                    rate: f32_at(data, at + 8)?,
                })
            })
            .collect::<Option<_>>()?;
        let mut ledger = vec![[0.0; LEDGER_YEARS]; LINES];
        for (line, years) in ledger.iter_mut().enumerate() {
            for (year, value) in years.iter_mut().enumerate() {
                *value = f64_at(data, LEDGER + (line * LEDGER_YEARS + year) * 8)?;
            }
        }
        let lifetime = (0..LINES)
            .map(|line| f64_at(data, LIFETIME + line * 8))
            .collect::<Option<Vec<_>>>()?;
        // The counters of this year live outside the ledger; the lifetime
        // table holds the finished years (`0x0042a5d0`).
        let hauled = |this_year: usize, line: usize| {
            Some(Counter {
                this_year: f32_at(data, this_year)?,
                prior_years: lifetime[line] as f32,
            })
        };
        let haste = |miles: usize, line: usize| {
            Some(Haste {
                miles: f32_at(data, miles)?,
                sped: f32_at(data, miles + 4)?,
                before: lifetime[line],
            })
        };
        let mut variables = [0; 4];
        for (index, value) in variables.iter_mut().enumerate() {
            *value = i32_at(data, 0x407 + index * 4)?;
        }
        Some(Self {
            id: i32_at(data, 0)? as u32,
            active: i32_at(data, 0x3f)? != 0,
            chairman: i32_at(data, 0x3b)?,
            founded_year: u16::from_le_bytes(bytes_at(data, 0x157)?),
            chaired_since: u16::from_le_bytes(bytes_at(data, 0x43)?),
            shares: i32_at(data, 0x47)?,
            dividend_rate: f32_at(data, 0x4b)?,
            trade_pressure: f32_at(data, 0x4f)?,
            first_share_price: f32_at(data, 0x57)?,
            share_price: f32_at(data, 0xd7b)?,
            bonds,
            chairman_salary: i32_at(data, 0x14f)?,
            yearly_overhead: i32_at(data, 0x153)?,
            bankruptcy_year: i32_at(data, 0x163)?,
            founded_minutes: i32_at(data, 0xd07)?,
            dividends_paid: f32_at(data, 0x53)?,
            performance: i32_at(data, 0x34b)?,
            bonus_year: i32_at(data, 0x34f)?,
            mishaps_now: [i32_at(data, 0xd0b)?, i32_at(data, 0xd0f)?],
            issued: [issue_date(data, 0x16b)?, issue_date(data, 0x173)?],
            loads: hauled(0x323, 22)?,
            express_loads: hauled(0x32f, 24)?,
            freight_loads: hauled(0x33b, 26)?,
            haste: [haste(0x327, 38)?, haste(0x333, 39)?, haste(0x33f, 40)?],
            ledger,
            lifetime,
            cargo: cargo_counters(data, 0x24f, 0x17b)?,
            territories: (0..TERRITORY_SLOTS)
                .map(|territory| TerritoryAccount::read(data, territory))
                .collect::<Option<_>>()?,
            variables,
            share_price_effect: i32_at(data, COMPANY_EFFECTS + SHARE_PRICE_EFFECT * 4)?,
            track_left: usize::try_from(i32_at(data, TRACK_LEFT)?).ok(),
            warned_in: u32::try_from(i32_at(data, WARNED_IN)?).unwrap_or(0),
        })
    }

    /// Takes the record's own part of what events do to a share's price out, where someone
    /// else keeps it with the rest that stands.
    pub fn leave_the_effects(&mut self) {
        self.share_price_effect = 0;
    }

    /// A ledger line `years_ago` years back, 0 being the running year; `None`
    /// beyond the ten years kept. Years before the founding read as stored.
    pub fn line(&self, line: Line, years_ago: usize) -> Option<f64> {
        self.ledger[line as usize].get(years_ago).copied()
    }

    /// The sum of a ledger line since the founding, this year included. For
    /// the balance lines, cash to bonds, it is the present balance.
    pub fn line_lifetime(&self, line: Line) -> f64 {
        self.lifetime[line as usize]
    }

    /// The loads the company hauled in a year, 0 years ago being the running one, and the same
    /// times the miles they went; `None` beyond the ten years kept.
    pub fn hauled(&self, what: Hauled, years_ago: usize) -> Option<[f64; 2]> {
        let kind = what as usize;
        if years_ago == 0 {
            let loads = [self.loads, self.express_loads, self.freight_loads][kind];
            return Some([loads.this_year, self.haste[kind].miles].map(f64::from));
        }
        let line = LOADS_HAULED + 2 * kind;
        let year = |line: usize| self.ledger[line].get(years_ago).copied();
        Some([year(line)?, year(line + 1)?])
    }

    /// The same since the founding.
    pub fn hauled_in_all(&self, what: Hauled) -> [f64; 2] {
        // The table has the finished years, and this one is counted apart (`0x0042a5d0`).
        let line = LOADS_HAULED + 2 * what as usize;
        let [loads, miles] = self.hauled(what, 0).unwrap_or_default();
        [self.lifetime[line] + loads, self.lifetime[line + 1] + miles]
    }

    /// The trains that broke down and those that crashed in a year, or since the founding.
    pub fn mishaps(&self, years_ago: Option<usize>) -> Option<[f64; 2]> {
        let lines = [BREAKDOWNS, BREAKDOWNS + 1];
        let now = self.mishaps_now.map(f64::from);
        match years_ago {
            None => {
                let [down, crashed] = lines.map(|line| self.lifetime[line]);
                Some([down + now[0], crashed + now[1]])
            }
            Some(0) => Some(now),
            Some(ago) => {
                let [down, crashed] = lines.map(|line| self.ledger[line].get(ago).copied());
                Some([down?, crashed?])
            }
        }
    }

    fn sum(&self, lines: &[Line], years_ago: usize) -> Option<f64> {
        lines.iter().map(|&line| self.line(line, years_ago)).sum()
    }

    pub fn cash(&self) -> f64 {
        self.ledger[Line::Cash as usize][0]
    }

    /// Outstanding bonds as a positive amount.
    pub fn debt(&self) -> f64 {
        -self.ledger[Line::Bonds as usize][0]
    }

    /// Total revenue of a year (computed line `0x2c`).
    pub fn revenue(&self, years_ago: usize) -> Option<f64> {
        self.sum(&Line::REVENUE, years_ago)
    }

    /// Net profit of a year (computed line `0x2b`).
    pub fn profit(&self, years_ago: usize) -> Option<f64> {
        Some(
            self.revenue(years_ago)?
                + self.sum(&Line::OPERATING, years_ago)?
                + self.line(Line::Interest, years_ago)?,
        )
    }

    /// Total assets at the end of a year (computed line `0x30`).
    pub fn assets(&self, years_ago: usize) -> Option<f64> {
        self.sum(&Line::ASSETS, years_ago)
    }

    /// Book value at the end of a year: assets less bonds (computed line
    /// `0x31`, `RT3.exe 0x00429e1f`).
    pub fn book_value(&self, years_ago: usize) -> Option<f64> {
        Some(self.assets(years_ago)? + self.line(Line::Bonds, years_ago)?)
    }

    /// Book value per share: computed for the running year, as stored for a
    /// finished one.
    /// What a share stood for in a year that is over, the last as 1: its price, its part of the
    /// book value, of the revenue and of the profit, and what it was paid. `None` before the
    /// company was founded, as seen in `year`.
    pub fn a_share_in(&self, years_ago: usize, year: u16) -> Option<[f64; 5]> {
        let since = usize::from(year.checked_sub(self.founded_year)?);
        if years_ago == 0 || years_ago > since || years_ago >= LEDGER_YEARS {
            return None;
        }
        let lines = [
            deals::LINE_SHARE_PRICE,
            LINE_BOOK_VALUE_PER_SHARE,
            LINE_REVENUE_PER_SHARE,
            LINE_EARNINGS_PER_SHARE,
            LINE_DIVIDEND_PER_SHARE,
        ];
        Some(lines.map(|line| self.ledger[line][years_ago]))
    }

    pub fn book_value_per_share(&self, years_ago: usize) -> Option<f64> {
        if years_ago > 0 {
            return self.ledger[LINE_BOOK_VALUE_PER_SHARE]
                .get(years_ago)
                .copied();
        }
        (self.shares > 0).then_some(self.book_value(0)? / f64::from(self.shares))
    }

    /// The running year's figure blended with last year's by the part of the
    /// year gone (`0x0042a130`).
    fn estimate(&self, market: &Market, figure: impl Fn(usize) -> Option<f64>) -> Option<f64> {
        let current = figure(0)?;
        if market.month == 12 && market.day == 28 {
            return Some(current);
        }
        let days = f64::from(market.month) * 28.0 + f64::from(market.day) - 28.0;
        let gone = (days / 336.0).clamp(0.05, 0.95);
        if market.year <= self.founded_year {
            return Some(current / gone);
        }
        let industry = self.line(Line::IndustryProfits, 1)?;
        Some(gone * (current + gone * industry) + (1.0 - gone) * figure(1)?)
    }

    /// The share price the accounts justify before recent trades
    /// (`0x004248d0`).
    pub fn fundamental_share_price(&self, market: &Market) -> Option<f64> {
        if !self.active || self.shares <= 0 {
            return Some(0.0);
        }
        let (parts, weights) = self.price_parts(market)?;
        let total: f64 = weights.iter().sum();
        let sum: f64 = parts.iter().zip(weights).map(|(part, w)| part * w).sum();
        let mut value = ECONOMY.get(market.economy)? * sum / total;
        let since_bankruptcy = i32::from(market.year) - self.bankruptcy_year;
        if since_bankruptcy < 10 {
            value *= f64::from(since_bankruptcy) * 0.025 + 0.75;
        }
        Some(value.max(1.0))
    }

    /// What a player no person plays thinks a share is worth (`+0xd19`, which `0x004248d0`
    /// writes): the same without what the dividends are worth, half as much moved by the
    /// economy, and at least half a dollar.
    pub fn dealers_value(&self, market: &Market) -> Option<f64> {
        if !self.active || self.shares <= 0 {
            return Some(0.0);
        }
        let (parts, weights) = self.price_parts(market)?;
        let of = |list: [f64; 4]| list[3] + list[1] + list[0];
        let products = [0, 1, 2, 3].map(|part| parts[part] * weights[part]);
        let economy = (ECONOMY.get(market.economy)? + 1.0) / 2.0;
        Some((of(products) / of(weights) * economy).max(0.5))
    }

    /// What earnings, revenue, dividends and book value make a share worth, and how much
    /// each counts.
    fn price_parts(&self, market: &Market) -> Option<([f64; 4], [f64; 4])> {
        const WEIGHTS: [f64; 4] = [40.0, 10.0, 20.0, 30.0];
        // Percent of each weight in the company's first five calendar years.
        const YOUNG: [[f64; 4]; 5] = [
            [0.0, 0.0, 0.0, 100.0],
            [25.0, 25.0, 35.0, 100.0],
            [50.0, 50.0, 65.0, 100.0],
            [75.0, 75.0, 85.0, 100.0],
            [100.0, 100.0, 100.0, 100.0],
        ];
        let shares = f64::from(self.shares);
        // An edited scenario can predate a company it carries: no year of
        // the ledger counts then.
        let age = market.year.checked_sub(self.founded_year).map(usize::from);

        let (mut weight, mut earnings, mut revenue) = (0.0, 0.0, 0.0);
        for ago in 0..age.map_or(0, |age| age.min(4) + 1) {
            let (part, earned, took) = if ago == 0 {
                (
                    f64::from(market.month) * 5.0 - 5.0,
                    self.estimate(market, |year| self.profit(year))? / shares,
                    self.estimate(market, |year| self.revenue(year))? / shares,
                )
            } else {
                (
                    (5 - ago) as f64 * 12.0,
                    self.ledger[LINE_EARNINGS_PER_SHARE][ago],
                    self.ledger[LINE_REVENUE_PER_SHARE][ago],
                )
            };
            weight += part;
            earnings += part * earned;
            revenue += part * took;
        }
        let dividend = |ago: usize| self.ledger[LINE_DIVIDEND_PER_SHARE][ago];
        let (mut paid_weight, mut paid, mut rising) = (0.0, 0.0, 0.0);
        for ago in 1..=age.map_or(0, |age| age.min(8)) {
            let part = (10 - ago) as f64;
            paid_weight += part;
            paid += part * dividend(ago);
            if Some(ago) < age && dividend(ago + 1) < dividend(ago) {
                rising += part;
            }
        }
        let mut parts = [0.0; 4];
        if weight > 0.0 {
            parts[0] = earnings / weight * 10.0;
            parts[1] = revenue / weight;
        }
        if paid_weight > 0.0 {
            let average = paid / paid_weight;
            let recent = (2.0 * dividend(1) + average) / 3.0;
            parts[2] = (rising / paid_weight * 0.5 + 0.6) * average.min(recent) * 30.0;
        }
        parts[3] = self.book_value(0)? / shares;
        let ceiling = parts[0].max(1.0).max(parts[1]).max(parts[3]) * 1.13;
        parts[2] = parts[2].min(ceiling);
        parts = parts.map(|part| part.max(0.0));

        let mut weights = WEIGHTS;
        if let Some(percent) = YOUNG.get(age.unwrap_or(0)) {
            for (weight, percent) in weights.iter_mut().zip(percent) {
                *weight *= percent;
            }
        }
        // The largest part counts for more, the smallest for less; the
        // first of equal parts wins.
        let (mut high, mut low) = (0, 0);
        for index in 1..4 {
            if parts[index] > parts[high] {
                high = index;
            }
            if parts[index] < parts[low] {
                low = index;
            }
        }
        weights[high] *= 1.25;
        weights[low] *= 0.8;
        Some((parts, weights))
    }

    /// The quoted share price (`0x00424fd0`) without the chairman's own
    /// effect entry, which is zero in every record seen.
    pub fn computed_share_price(&self, market: &Market) -> Option<f64> {
        self.price_with(market, f64::from(self.trade_pressure))
    }

    /// The quote with so much pressure of recent trades.
    fn price_with(&self, market: &Market, pressure: f64) -> Option<f64> {
        if !self.active || self.shares <= 0 {
            return Some(0.001);
        }
        let mut value = self.fundamental_share_price(market)?;
        let first = f64::from(self.first_share_price);
        let age = i32::from(market.year) - i32::from(self.founded_year);
        if first < value && age <= 5 {
            // A young company moves away from its first price by the month.
            let months = (market.minutes.saturating_sub(self.founded_minutes)).max(0) / 40_320;
            let months = f64::from(months.min(50));
            value = ((50.0 - months) * first + (50.0 + months) * value) / 100.0;
        }
        let shares = f64::from(self.shares);
        let push = deals::power(shares / 20_000.0, 0.33) * 1.4 * pressure;
        let mut factor = (shares + push) / shares;
        for floor in [0.6, 0.45] {
            if factor < floor {
                factor = (factor - floor) * 0.5 + floor;
            }
        }
        factor = factor.max(0.3);
        for ceiling in [1.7, 2.5, 4.0] {
            if factor > ceiling {
                factor = (factor - ceiling) * 0.5 + ceiling;
            }
        }
        value *= factor.min(6.0);
        value *= market.share_price_factor * effect_factor(self.share_price_effect);
        Some((value + 0.5).trunc().max(0.0001))
    }
}

impl Market {
    /// Reads the date, the economy and the prime rate from a map or save.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        crate::formats::meaning(bytes)?;
        let calendar = crate::calendar::read(bytes)?;
        let payload = crate::map::scenario_payload(bytes)?;
        // Payload offsets are four less than the scenario object's.
        let effect = |entry: usize| i32_at(payload, 0x86 + entry * 4);
        Some(Self {
            year: calendar.current.year,
            month: calendar.current.month,
            day: calendar.current.day,
            minutes: i32::try_from(calendar.minutes).ok()?,
            economy: usize::try_from(i32_at(payload, 0x29)?).ok()?,
            prime_rate: f32_at(payload, 0x25)?,
            share_price_factor: effect_factor(effect(SHARE_PRICE_EFFECT)?),
            credit_effect: effect(SHARE_PRICE_EFFECT + 1)?,
            prime_effect: effect(SHARE_PRICE_EFFECT + 2)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::fs;

    fn put(data: &mut [u8], at: usize, bytes: &[u8]) {
        data[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn put_line(data: &mut [u8], line: usize, years_ago: usize, value: f64) {
        let at = LEDGER + (line * LEDGER_YEARS + years_ago) * 8;
        put(data, at, &value.to_le_bytes());
    }

    /// A company of 20,000 shares with one bond, built from declared numbers.
    fn company() -> CompanyRecord {
        let mut data = vec![0; COMPANY_BLOB_BYTES];
        for (at, value) in [(0, 3i32), (0x3b, 2), (0x3f, 1), (0x47, 20_000), (0x5b, 1)] {
            put(&mut data, at, &value.to_le_bytes());
        }
        put(&mut data, 0x5f, &500_000i32.to_le_bytes());
        put(&mut data, 0x63, &1860i32.to_le_bytes());
        put(&mut data, 0x67, &0.07f32.to_le_bytes());
        put(&mut data, 0x157, &1830u16.to_le_bytes());
        put(&mut data, 0x57, &50f32.to_le_bytes());
        for (line, value) in [
            (Line::ExpressRevenue, 90_000.0),
            (Line::FreightRevenue, 60_000.0),
            (Line::IndustryProfits, -5_000.0),
            (Line::Fuel, -20_000.0),
            (Line::Interest, -35_000.0),
            (Line::MiscCosts, -10_000.0),
            (Line::Cash, 700_000.0),
            (Line::Stations, 200_000.0),
            (Line::Track, 600_000.0),
            (Line::Trains, 100_000.0),
            (Line::IndustryBuildings, 400_000.0),
            (Line::Bonds, -500_000.0),
        ] {
            put_line(&mut data, line as usize, 0, value);
        }
        put_line(&mut data, Line::Cash as usize, 1, 650_000.0);
        // Territory 2: access, one load of cargo slot 10 from it this year
        // on top of four before.
        let account = TERRITORY_ACCOUNTS + 2 * TERRITORY_ACCOUNT_BYTES;
        data[account] = 1;
        put(&mut data, account + 0x09, &1f32.to_le_bytes());
        put(&mut data, account + 0x0d, &4f32.to_le_bytes());
        put(&mut data, account + 0x1e5 + 40, &1f32.to_le_bytes());
        put(&mut data, account + 0x2b9 + 40, &4f32.to_le_bytes());
        CompanyRecord { data }
    }

    fn market(year: u16, month: u8, day: u8) -> Market {
        Market {
            year,
            month,
            day,
            minutes: 0,
            economy: 2,
            prime_rate: 0.07,
            share_price_factor: 1.0,
            credit_effect: 0,
            prime_effect: 0,
        }
    }

    #[test]
    fn book_value_is_assets_less_bonds_and_not_cash() {
        let finance = Finance::read(&company()).expect("company");
        assert_eq!((finance.id, finance.chairman), (3, 2));
        assert_eq!(finance.cash(), 700_000.0);
        assert_eq!(finance.debt(), 500_000.0);
        assert_eq!(finance.assets(0), Some(2_000_000.0));
        assert_eq!(finance.book_value(0), Some(1_500_000.0));
        assert_eq!(finance.book_value(1), Some(650_000.0));
        assert_eq!(finance.book_value_per_share(0), Some(75.0));
        assert_eq!(finance.revenue(0), Some(145_000.0));
        assert_eq!(finance.profit(0), Some(80_000.0));
        assert_eq!(finance.book_value(LEDGER_YEARS), None);
        assert_eq!(
            finance.bonds,
            [Bond {
                principal: 500_000,
                due_year: 1860,
                rate: 0.07
            }]
        );
    }

    #[test]
    fn territory_accounts_keep_access_and_directional_cargo() {
        let finance = Finance::read(&company()).expect("company");
        assert_eq!(finance.territories.len(), TERRITORY_SLOTS);
        let mexico = &finance.territories[2];
        assert!(mexico.access && !finance.territories[1].access);
        assert_eq!(mexico.loads_from.lifetime(), 5.0);
        assert_eq!(mexico.loads_to.lifetime(), 0.0);
        assert_eq!(mexico.cargo_from[10].lifetime(), 5.0);
        assert_eq!(mexico.cargo_to[10].lifetime(), 0.0);
        assert_eq!(mexico.cargo_from[9].lifetime(), 0.0);
    }

    #[test]
    fn a_company_in_its_first_year_is_priced_on_book_value() {
        let mut finance = Finance::read(&company()).expect("company");
        let now = market(1830, 1, 1);
        assert_eq!(finance.fundamental_share_price(&now), Some(75.0));
        // Half way between the first price of 50 and 75, rounded.
        assert_eq!(finance.computed_share_price(&now), Some(63.0));
        finance.trade_pressure = -1_000.0;
        assert!(finance.computed_share_price(&now).unwrap() < 63.0);
        let before = finance.fundamental_share_price(&market(1829, 1, 1));
        assert_eq!(before, Some(75.0));
        finance.active = false;
        assert_eq!(finance.fundamental_share_price(&now), Some(0.0));
    }

    #[test]
    fn refuses_short_records_and_impossible_bond_counts() {
        let mut record = company();
        put(&mut record.data, 0x5b, &21i32.to_le_bytes());
        assert_eq!(Finance::read(&record), None);
        put(&mut record.data, 0x5b, &(-1i32).to_le_bytes());
        assert_eq!(Finance::read(&record), None);
        record = company();
        record.data.pop();
        assert_eq!(Finance::read(&record), None);
    }

    fn install_maps() -> Option<Vec<std::path::PathBuf>> {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed finance check");
            return None;
        };
        let mut paths = Vec::new();
        for dir in ["maps", "Data/Tutorial"] {
            paths.extend(
                fs::read_dir(std::path::Path::new(&home).join(dir))
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
                    .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("gmp")),
            );
        }
        paths.sort();
        Some(paths)
    }

    /// Each record's parts agree with one another: bonds with the debt line,
    /// balances with their lifetime entry, per-territory loads and cargo
    /// loads with the company's.
    #[test]
    fn shipped_company_records_are_consistent() {
        let Some(paths) = install_maps() else { return };
        let close = |a: f32, b: f32| (a - b).abs() <= 0.01 + a.abs() * 1e-4;
        let mut companies = 0;
        let mut hauled = 0;
        for path in paths {
            let bytes = fs::read(&path).unwrap();
            for record in read(&bytes).unwrap().records {
                let finance = Finance::read(&record).expect("finance");
                let name = path.display();
                companies += 1;
                assert!((1..=TERRITORY_SLOTS as u32).contains(&finance.id), "{name}");
                assert!(finance.shares > 0, "{name}");
                let bonds: i64 = finance.bonds.iter().map(|b| i64::from(b.principal)).sum();
                assert_eq!(finance.debt(), bonds as f64, "{name}");
                for line in &Line::ASSETS[1..] {
                    let balance = finance.line(*line, 0).unwrap();
                    assert!(
                        (balance - finance.line_lifetime(*line)).abs() < 5.0,
                        "{name}"
                    );
                }
                let accounts = &finance.territories;
                for direction in [
                    |account: &TerritoryAccount| account.loads_to,
                    |account: &TerritoryAccount| account.loads_from,
                ] {
                    let sum: f32 = accounts.iter().map(|a| direction(a).this_year).sum();
                    assert!(close(sum, finance.loads.this_year), "{name}");
                    let sum: f32 = accounts.iter().map(|a| direction(a).prior_years).sum();
                    assert!(close(sum, finance.loads.prior_years), "{name}");
                }
                let cargo: f32 = finance.cargo.iter().map(|c| c.lifetime()).sum();
                assert!(close(cargo, finance.loads.lifetime()), "{name}");
                let parts = finance.express_loads.lifetime() + finance.freight_loads.lifetime();
                assert!(close(parts, finance.loads.lifetime()), "{name}");
                // Mail, passengers and troops, by catalogue position.
                let express: f32 = [22, 27, 37]
                    .iter()
                    .map(|&slot: &usize| finance.cargo[slot].lifetime())
                    .sum();
                assert!(close(express, finance.express_loads.lifetime()), "{name}");
                hauled += usize::from(cargo > 0.0);
            }
        }
        assert_eq!((companies, hauled), (37, 2));
    }

    /// The second tutorial map is a game eight years on, never edited since:
    /// the price the formula gives is the one stored.
    #[test]
    fn the_share_price_formula_reproduces_a_played_map() {
        let Some(paths) = install_maps() else { return };
        let path = paths.iter().find(|p| p.ends_with("Tutorial_2.gmp"));
        let bytes = fs::read(path.unwrap()).unwrap();
        let market = Market::read(&bytes).unwrap();
        let records = read(&bytes).unwrap().records;
        let mut book = Vec::new();
        for record in &records {
            let finance = Finance::read(record).unwrap();
            let price = finance.computed_share_price(&market).unwrap();
            assert_eq!(price, f64::from(finance.share_price));
            book.push(finance.book_value(0).unwrap().round());
        }
        assert_eq!(book, [4_131_707.0, 3_236_249.0]);
        let first = Finance::read(&records[0]).unwrap();
        // The value the executable cached within the same minute, before
        // whatever else that minute charged.
        let cached = f64_at(&records[0].data, 0xcff).unwrap();
        let computed = first.fundamental_share_price(&market).unwrap();
        assert!((computed - cached).abs() < 0.01, "{computed} {cached}");
        // What it cached for the players that deal in shares, by both companies (#433).
        for record in &records {
            let finance = Finance::read(record).unwrap();
            let cached = f64::from(f32_at(&record.data, 0xd19).unwrap());
            let computed = finance.dealers_value(&market).unwrap();
            assert!((computed - cached).abs() < 1e-5, "{computed} {cached}");
        }
        // The return to those who hold its shares, as each finished year has it.
        let mut years = 0;
        for record in &records {
            let finance = Finance::read(record).unwrap();
            for ago in 1..10 {
                let year = i32::from(market.year) - ago as i32;
                if year < i32::from(finance.founded_year) {
                    break;
                }
                let mut then = finance.clone();
                for line in &mut then.ledger {
                    line.copy_within(ago.., 0);
                }
                let [stored, paid, price] = [33, 35, 28].map(|line| then.ledger[line][0]);
                let computed = then.return_by(12, price, paid, year);
                assert!(
                    (computed - stored).abs() < 1e-9,
                    "{year}: {computed} {stored}"
                );
                years += 1;
            }
        }
        assert_eq!(years, 15);
    }

    /// Six weeks of the populated save: what the income lines add up to is
    /// what the book value lost.
    #[test]
    fn a_save_moves_book_value_by_its_profit() {
        let Ok(path) = std::env::var("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping the save check");
            return;
        };
        let bytes = fs::read(path).unwrap();
        let record = &read(&bytes).unwrap().records[2];
        let finance = Finance::read(record).unwrap();
        assert!(finance.active);
        let change = finance.book_value(0).unwrap() - finance.book_value(1).unwrap();
        let profit = finance.profit(0).unwrap();
        assert!(profit < -1_500.0);
        assert!((change - profit).abs() < 0.2, "{change} {profit}");
        // One month at five percent a year, and a twelfth of the yearly sums.
        let near = |line, value: f64| (finance.line(line, 0).unwrap() - value).abs() < 0.01;
        let stations = finance.line(Line::Stations, 0).unwrap();
        assert!(near(Line::StationMaintenance, -stations * 0.05 / 12.0));
        assert!(near(
            Line::Overhead,
            -f64::from(finance.yearly_overhead) / 12.0
        ));
        assert!(near(
            Line::Salaries,
            -f64::from(finance.chairman_salary) / 12.0
        ));
    }

    #[test]
    fn reads_all_shipped_company_collections() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed company check");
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
        let mut years = BTreeMap::new();
        for path in paths {
            let bytes = fs::read(&path).unwrap();
            current += 1;
            let collection = read(&bytes).expect("company collection");
            total += collection.records.len();
            for record in collection.records {
                assert_eq!(record.data.len(), COMPANY_BLOB_BYTES);
                assert!(name(&record).is_some());
                let name = name_bytes(&record).unwrap();
                let used = name.split(|byte| *byte == 0).next().unwrap();
                assert!(!used.is_empty());
                assert!(used.iter().all(|byte| (32..127).contains(byte)));
                *years.entry(founded_year(&record).unwrap()).or_insert(0) += 1;
            }
        }
        assert_eq!(current, 43);
        assert_eq!(total, 37);
        assert_eq!(
            years,
            BTreeMap::from([
                (1830, 19),
                (1832, 1),
                (1867, 3),
                (1870, 8),
                (1871, 1),
                (1872, 1),
                (1939, 2),
                (1964, 2),
            ])
        );
    }
}
