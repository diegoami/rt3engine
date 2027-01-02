//! Bonds, shares and the player's own money (#403,
//! `docs/evidence/money-and-shares-v1.md`): what a game with them starts with, the
//! player's purse, and why a deal is refused. The company's formulas are the original's
//! as [`rt3_kit::companies::Finance`] has them; what a session does with them is in
//! `session/money.rs`.

use std::fmt::Write;

use rt3_kit::companies::{earned_on_cash, Finance, Founding};
pub use rt3_kit::money::Bars;

use crate::prices::Shortfall;

/// The version of these rules a new game is started with. Before the second the player's own
/// company went on however badly it did. Since the fourth the books of a map's company are
/// turned over the three years before the game. Since the fifth a train that is retired is a loss.
/// Since the sixth who loses their company goes on without, and may found another or take one
/// over (`docs/evidence/without-a-company-v1.md`).
pub const MONEY_VERSION: u32 = 6;
/// Since this one a scenario is not lost with the player's company.
pub const GOES_ON_VERSION: u32 = 6;
/// Since this one the price of a train that is retired is a cost of the year.
pub const RETIRED_VERSION: u32 = 5;
/// Shares can be sold that somebody does not have.
pub const SHORT_VERSION: u32 = 3;
/// Since this one the years that a map's company has behind it are those before the three
/// that run before the game.
const TURNED_VERSION: u32 = 4;

/// A player buys and sells shares by the thousand.
pub const LOT: i64 = 1_000;
/// What a broker takes of a trade (`0x00477110`, `0x00476460`).
pub const COMMISSION: f64 = 0.02;
/// How long a bankruptcy keeps another away, in years.
pub const BETWEEN_BANKRUPTCIES: i32 = 5;

/// What the money of a new game starts with: a boot input.
#[derive(Debug, Clone, PartialEq)]
pub struct Opening {
    /// The player's cash before a company is founded.
    pub cash: i64,
    /// The company the map has them run and their shares of it, or `None` where they
    /// found one.
    pub company: Option<(Finance, i64)>,
    /// The company keeps the railway it has on the map ([`crate::standing`]), and so its
    /// books. Without it is taken over with its money alone, as in games made before.
    pub railway: bool,
    pub bars: Bars,
}

impl From<rt3_kit::money::Start> for Opening {
    fn from(start: rt3_kit::money::Start) -> Opening {
        Opening {
            cash: start.cash,
            company: start.company,
            railway: false,
            bars: start.bars,
        }
    }
}

impl Opening {
    /// The company and the player's purse on the first day of a year, by the rules of a
    /// version.
    pub fn begin(&self, version: u32, year: u16, minutes: i32) -> (Finance, Purse) {
        match &self.company {
            Some((company, held)) => {
                let purse = Purse::of(self.cash, *held);
                let company = match self.railway {
                    true if version >= TURNED_VERSION => company.taken_over_turned(year, minutes),
                    true => company.taken_over_running(year, minutes),
                    false => company.taken_over(year, minutes),
                };
                (company, purse)
            }
            None => {
                let founding = Founding::of(self.cash);
                let purse = Purse::of(self.cash - founding.paid, founding.founders);
                (Finance::founded(1, year, minutes, &founding), purse)
            }
        }
    }

    /// What the company starts with in cash.
    pub fn company_cash(&self) -> i64 {
        self.begin(1, 1, 0).0.cash() as i64
    }

    /// The opening as text for a digest, by the rules of a version.
    pub fn canonical_of(&self, version: u32) -> String {
        let mut out = self.canonical();
        if version >= 2 {
            let bars = [self.bars.merging, self.bars.dismissal].map(u8::from);
            write!(out, " later {}{}", bars[0], bars[1]).unwrap();
        }
        out
    }

    /// The opening as text for a digest.
    pub fn canonical(&self) -> String {
        let bars = self.bars;
        let bars = [
            bars.trading,
            bars.margin,
            bars.stock,
            bars.bonds,
            bars.bankruptcy,
            bars.dividend,
        ];
        let bars: String = bars.map(|bar| if bar { '1' } else { '0' }).iter().collect();
        let mut out = format!("{} {bars}", self.cash);
        if let Some((company, held)) = &self.company {
            write!(
                out,
                " {} {held} {:08x} {:08x} {:016x}",
                company.shares,
                company.first_share_price.to_bits(),
                company.dividend_rate.to_bits(),
                company.cash().to_bits()
            )
            .unwrap();
            if self.railway {
                let (books, _) = self.begin(1, u16::MAX, i32::MAX);
                let books = format!(
                    "{} {} {} {} {:08x}\n{}",
                    books.founded_year,
                    books.chairman_salary,
                    books.yearly_overhead,
                    books.performance,
                    books.trade_pressure.to_bits(),
                    books.canonical_ledger()
                );
                let books = rt3_kit::save::sha256(books.as_bytes());
                out.push_str(" railway ");
                for byte in books {
                    write!(out, "{byte:02x}").unwrap();
                }
            }
        }
        out
    }
}

/// How many shares change hands at once at most for somebody who holds so many of them.
pub(crate) fn lot(held: i64) -> i64 {
    let lot = (held as f64 * 0.04 + 1_000.0) as i64 / LOT * LOT;
    (lot - LOT).max(LOT)
}

/// The player's own money.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Purse {
    /// Less than nothing where stock was bought with borrowed money.
    pub cash: i64,
    /// Shares of the company.
    pub shares: i64,
    /// The month, counted from the start of the game, in which the broker sells what
    /// it takes: a margin call is open until then.
    pub called: Option<u32>,
    /// Cash and the worth of the shares as each year ended, the last first.
    pub years: Vec<[i64; 2]>,
}

impl Purse {
    pub fn of(cash: i64, shares: i64) -> Purse {
        Purse {
            cash,
            shares,
            ..Purse::default()
        }
    }

    /// What the shares are worth at a price.
    pub fn stock(&self, price: i64) -> i64 {
        self.shares * price
    }

    pub fn net_worth(&self, price: i64) -> i64 {
        self.cash + self.stock(price)
    }

    /// What the player can still spend on shares: the cash, and half of what the shares
    /// are worth, which a broker lends (`0x004763b0`).
    pub fn power(&self, price: i64) -> i64 {
        self.cash + self.stock(price) / 2
    }

    /// How many shares at most change hands at once: a thousand, and one more for
    /// each 25,000 held from the second on (`0x00476e50`).
    pub fn lot(&self) -> i64 {
        lot(self.shares)
    }

    /// A month's interest on the cash (`0x00476560`): four points under prime, or prime
    /// for what is borrowed.
    pub fn interest(&self, prime: f64) -> i64 {
        let cash = self.cash as f64;
        let rate = if self.cash > 0 {
            earned_on_cash(cash, prime).max(0.0)
        } else {
            prime
        };
        (rate * cash / 12.0) as i64
    }

    pub(crate) fn canonical(&self) -> String {
        let called = self
            .called
            .map_or("none".to_string(), |month| month.to_string());
        let mut out = format!("purse {} {} {called}", self.cash, self.shares);
        for [cash, stock] in &self.years {
            write!(out, " {cash}:{stock}").unwrap();
        }
        out.push('\n');
        out
    }
}

/// A deal with bonds or shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Deal {
    IssueBond,
    /// The bond at this place of the company's list, from 0.
    RepayBond(usize),
    IssueShares,
    BuyBackShares,
    /// The new yearly dividend in cents a share.
    SetDividend(u32),
    Bankruptcy,
    /// So many shares for the player.
    BuyShares(i64),
    SellShares(i64),
    /// So many shares of another company for the player, by the company's number.
    BuySharesOf {
        company: u32,
        shares: i64,
    },
    SellSharesOf {
        company: u32,
        shares: i64,
    },
    /// The company offers so much a share for all of another, whose shareholders vote on it.
    OfferMerger {
        company: u32,
        price: i64,
    },
    /// The company buys what stands of one that was wound up.
    BuyRailway {
        company: u32,
    },
    /// The player asks the shareholders of a company to make them its chairman.
    TakeOver {
        company: u32,
    },
}

/// What a deal comes to before it is made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quote {
    pub deal: Deal,
    /// Shares that change hands, and dollars for each; 0 for a deal without shares.
    pub shares: i64,
    pub price: i64,
    /// Dollars that change hands without the fee, and the fee.
    pub sum: i64,
    pub fee: i64,
    /// The yearly rate of a bond.
    pub rate: f64,
    /// Whether the player borrows for it.
    pub margin: bool,
    /// The company's cash afterwards, or the player's for a deal of their own.
    pub left: i64,
}

/// Why a deal is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoneyRefusal {
    /// The game has neither bonds nor shares.
    NotInThisGame,
    /// The scenario bars it.
    Barred,
    /// Twenty bonds are the most.
    ManyBonds,
    /// The rating is under the least that bonds are issued at.
    PoorCredit {
        rating: i32,
    },
    NoSuchBond,
    /// The company's cash does not do for it.
    CompanyShort(Shortfall),
    /// The underwriters do not touch stock so cheap.
    WeakPrice {
        price: i64,
    },
    /// Stock was issued twice within a year.
    IssuedTwice,
    /// Nobody but the player has any.
    NonePublic,
    /// The last shares are not bought back.
    LastShares,
    /// The board bears no more a share and year, in cents.
    HighDividend {
        most: u32,
    },
    /// The judge had the company there before, and hears it again from this year on.
    BankruptBefore {
        until: i32,
    },
    /// It takes two years of losses.
    NoLosses,
    /// Shares are traded by whole thousands, and so many at most at once.
    BadLot {
        most: i64,
    },
    NoneHeld,
    /// The player's cash does not do for it, nor what a broker lends.
    PlayerShort(Shortfall),
    /// Nobody can sell what they do not have: the map bars it, as it bars buying on credit.
    ShortBarred,
    /// So few shares may be sold short of a company that a thousand more are too many.
    ShortFull,
    /// A share costs too little to be sold short.
    ShortTooCheap {
        least: i64,
    },
    /// It takes borrowed money, which the scenario bars.
    MarginBarred(Shortfall),
    /// There is no company with this number any more, or nothing of it stands.
    NoSuchCompany,
    /// It takes so many of its shares to ask for its chair.
    FewShares {
        needs: i64,
    },
    /// The player lost a vote for a chair less than a year ago; they can ask for one again in
    /// so many months.
    VotedDown {
        months: u32,
    },
    /// An offer was voted down less than a year ago; another can be made in so many months.
    CoolingOff {
        months: u32,
    },
    /// An offer has to be from the price of a share to twice as much.
    OfferOutOfRange {
        least: i64,
        most: i64,
    },
    /// The player runs no company any more.
    NoCompany,
}

impl MoneyRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            MoneyRefusal::NotInThisGame => "NoMoneyDeals",
            MoneyRefusal::Barred => "DealBarred",
            MoneyRefusal::ManyBonds => "ManyBonds",
            MoneyRefusal::PoorCredit { .. } => "PoorCredit",
            MoneyRefusal::NoSuchBond => "NoSuchBond",
            MoneyRefusal::CompanyShort(_) => "CompanyShort",
            MoneyRefusal::WeakPrice { .. } => "WeakSharePrice",
            MoneyRefusal::IssuedTwice => "IssuedTwice",
            MoneyRefusal::NonePublic => "NonePublic",
            MoneyRefusal::LastShares => "LastShares",
            MoneyRefusal::HighDividend { .. } => "HighDividend",
            MoneyRefusal::BankruptBefore { .. } => "BankruptBefore",
            MoneyRefusal::NoLosses => "NoLosses",
            MoneyRefusal::BadLot { .. } => "BadLot",
            MoneyRefusal::NoneHeld => "NoneHeld",
            MoneyRefusal::PlayerShort(_) => "PlayerShort",
            MoneyRefusal::MarginBarred(_) => "MarginBarred",
            MoneyRefusal::ShortBarred => "ShortBarred",
            MoneyRefusal::ShortFull => "ShortFull",
            MoneyRefusal::ShortTooCheap { .. } => "ShortTooCheap",
            MoneyRefusal::NoSuchCompany => "NoSuchCompany",
            MoneyRefusal::FewShares { .. } => "FewShares",
            MoneyRefusal::VotedDown { .. } => "VotedDown",
            MoneyRefusal::CoolingOff { .. } => "CoolingOff",
            MoneyRefusal::OfferOutOfRange { .. } => "OfferOutOfRange",
            MoneyRefusal::NoCompany => "NoCompany",
        }
    }
}

/// Something that happened to the money by itself, which the player is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyNews {
    /// The board lowered the dividend to so many cents a share and year.
    DividendCut {
        cents: u32,
    },
    DividendSuspended,
    /// So many shares for one.
    Split {
        into: i32,
    },
    /// So many bonds fell due and were repaid, for so much.
    BondsDue {
        count: usize,
        sum: i64,
    },
    /// The player got a bonus from the company.
    Bonus {
        sum: i64,
    },
    /// The broker wants the borrowed money back by the end of the next month.
    MarginCall {
        short: i64,
    },
    /// The broker sold so many of the player's shares.
    SoldByBroker {
        shares: i64,
    },
    /// The same of another company's.
    SoldOthersByBroker {
        company: u32,
        shares: i64,
    },
    /// The broker bought back so many shares the player had sold short, for what they owe.
    BoughtBackByBroker {
        company: u32,
        shares: i64,
    },
    /// The same, because the public has too few of them left.
    Squeezed {
        company: u32,
        shares: i64,
    },
    /// The shareholders give the player a year to do better.
    ShareholdersWarn,
    /// Creditors would wind the company up after another year like the last two.
    CreditorsWarn,
    /// The player's company is wound up, or its shareholders dismissed the player.
    CompanyLost(Loss),
}

/// How the player lost their company.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    /// Its creditors wound it up: its trains are sold, its shares are worth nothing.
    WoundUp,
    /// Its shareholders dismissed the player. It runs on without them.
    Dismissed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lot_grows_by_the_original_steps() {
        let lot = |shares| Purse::of(0, shares).lot();
        assert_eq!(
            [0, 2_000, 25_000, 49_000, 50_000, 100_000].map(lot),
            [1_000, 1_000, 1_000, 1_000, 2_000, 4_000]
        );
    }

    /// The two chairmen of the save made six weeks on.
    #[test]
    fn a_months_interest_is_what_the_save_has() {
        assert_eq!(Purse::of(-10_000 + 833, 2_000).interest(0.07), -53);
        assert_eq!(Purse::of(150_000, 0).interest(0.07), 375);
        // In a boom the bank gives a point.
        assert_eq!(Purse::of(12_000, 0).interest(0.05), 10);
    }

    #[test]
    fn half_the_shares_secure_a_loan() {
        let purse = Purse::of(-10_000, 2_000);
        assert_eq!((purse.net_worth(55), purse.power(55)), (100_000, 45_000));
        assert!(purse.power(9) < 0);
    }
}
