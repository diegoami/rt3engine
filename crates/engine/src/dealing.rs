//! How players whom no person plays deal in the shares of all companies
//! (`docs/evidence/mergers-v1.md`, #433), by the original's rules (`0x00406d00`): once a
//! month each of them buys or sells a thousand shares at a time, always the best deal there
//! is, until none is good enough. What a session does with it is in `session/shares.rs`.
//!
//! Selling short came with the third rules of money: before them nobody has room for it.

use crate::money::{lot, COMMISSION, LOT};

/// By the original's 41 characters, how much in percent they like to buy on borrowed money
/// (`0x005f2d2f` and every 39 bytes after).
const ON_CREDIT: [u16; 41] = [
    100, 100, 75, 25, 115, 100, 115, 180, 85, 185, 100, 70, 200, 200, 185, 100, 100, 40, 100, 70,
    130, 100, 100, 100, 100, 100, 100, 100, 100, 100, 200, 100, 100, 115, 100, 100, 30, 20, 120,
    120, 100,
];
/// How much in percent they like to sell what they do not have (`0x005f2d33` and every 39
/// bytes after).
const SHORT: [u16; 41] = [
    100, 100, 55, 25, 100, 10, 125, 180, 75, 145, 100, 70, 200, 100, 190, 100, 100, 35, 100, 70,
    100, 100, 100, 100, 40, 100, 100, 100, 100, 100, 200, 100, 100, 100, 100, 100, 30, 20, 115, 80,
    100,
];
/// Nothing is sold short for less a share.
pub(crate) const LEAST_SHORT: i64 = 5;
/// So many deals in a month are the most.
pub(crate) const MOST_DEALS: usize = 200;
/// A deal has to be this good.
const GOOD: f64 = 1.15;
/// A share worth less than this is not sold.
const LEAST_SOLD: f64 = 8.0;
const LEAST: f64 = 0.0001;

/// What a player thinks of dealing, by their character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Taste {
    /// How much they like to deal in the shares of others, and to do it on credit: 1 for
    /// the usual player.
    pub deals: f64,
    pub credit: f64,
    /// And to sell what they do not have.
    pub shorts: f64,
}

impl Taste {
    pub fn of(character: u8) -> Taste {
        let of = |all: [u16; 41]| all.get(usize::from(character)).copied();
        let (credit, short) = (of(ON_CREDIT), of(SHORT));
        Taste {
            deals: crate::rivals::deals(character),
            credit: f64::from(credit.unwrap_or(100)) / 100.0,
            shorts: f64::from(short.unwrap_or(100)) / 100.0,
        }
    }
}

/// A company as somebody who deals in its shares sees it now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stock {
    /// What a share is worth by the books, whatever its price.
    pub worth: f64,
    /// The price, and the one after a thousand shares are bought or sold.
    pub price: i64,
    pub bought: i64,
    pub sold: i64,
    /// Shares that no player has, and those that this one has.
    pub public: i64,
    pub held: i64,
    /// Fewer than so many can be sold short by those whom no person plays.
    pub room: i64,
    /// Whether it is the company this player runs.
    pub own: bool,
}

/// The money of a player who deals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Means {
    pub cash: i64,
    /// What all their shares are worth.
    pub stock: i64,
    /// What is sold short, at its price: nothing, or less.
    pub short: i64,
    /// Whether they run a company.
    pub runs: bool,
    /// Whether the map lets nobody borrow for shares.
    pub no_credit: bool,
}

impl Means {
    /// What can be spent on shares.
    pub fn power(&self) -> i64 {
        self.cash + self.stock / 2 + self.short
    }
}

/// A thousand shares of the company at a place of the list, bought or sold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trade {
    Buy(usize),
    Sell(usize),
}

/// `1 + (score - 1) * factor`: how much more or less than even a deal is thought to be.
fn eased(score: f64, factor: f64) -> f64 {
    (score - 1.0) * factor + 1.0
}

/// The best deal a player finds, if one is good enough.
pub(crate) fn best_deal(taste: Taste, means: Means, stocks: &[Stock]) -> Option<Trade> {
    let cash = means.cash as f64;
    // Who has much cash looks for something to buy.
    let rich = (cash / 100_000.0).max(1.0);
    let worth = (means.cash + means.stock) as f64;
    // How much more in shares they have than all they own.
    let lever = if worth == 0.0 {
        0.0
    } else {
        means.stock as f64 / worth
    };
    let mut best: Option<(f64, Trade)> = None;
    let mut look = |score: f64, trade: Trade| {
        if score > best.map_or(0.0, |(most, _)| most) {
            best = Some((score, trade));
        }
    };
    for (index, one) in stocks.iter().enumerate() {
        // The company of another, for somebody who has one.
        let others = means.runs && !one.own;
        let value = one.worth.max(0.01) * if one.own { 1.1 } else { 1.0 };
        let asked = one.price * LOT;
        // What is short can always be bought back.
        let able =
            one.held <= -LOT || asked < means.power() && (!means.no_credit || asked < means.cash);
        if one.public >= LOT && able {
            let price = (one.bought as f64).max(LEAST);
            let mut score = value / price;
            if others {
                score = eased(score, taste.deals);
            }
            if cash < price * LOT as f64 {
                score = eased(score, taste.credit / 2.0);
                if lever > 1.25 {
                    score = eased(score, 1.0 / lever);
                }
            }
            if score > 0.95 {
                score *= rich;
            }
            look(score, Trade::Buy(index));
        }
        let short = lot(one.held.abs());
        let able = one.held >= LOT
            || !one.own
                && !means.no_credit
                && short < one.room
                && one.price >= LEAST_SHORT
                && one.price * short <= means.power();
        if able && value > LEAST_SOLD {
            let mut score = one.sold as f64 / value;
            if others {
                score = eased(score, taste.deals / 2.0);
            }
            if one.held < 1 {
                score = eased(score, taste.shorts / 2.0);
            } else if score > 0.92 {
                // The more they borrowed, the sooner they sell.
                let pressed = if lever > 1.1 {
                    (lever - 1.1) * 3.0 + 1.1
                } else {
                    lever
                };
                score = (score - 0.9) * pressed.max(0.5) + 0.9;
            }
            if !others {
                // Of their own company they keep a thousand.
                score = match one.held <= LOT {
                    true => 0.0,
                    false => eased(score, 0.6),
                };
            }
            look(score, Trade::Sell(index));
        }
    }
    best.filter(|(score, _)| *score >= GOOD)
        .map(|(_, trade)| trade)
}

/// What so many shares cost at a price with the broker's fee, and what they bring.
pub(crate) fn paid(shares: i64, price: i64) -> i64 {
    ((shares * price) as f64 * (1.0 + COMMISSION)) as i64
}

pub(crate) fn brought(shares: i64, price: i64) -> i64 {
    ((shares * price) as f64 * (1.0 - COMMISSION)) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: Taste = Taste {
        deals: 1.0,
        credit: 1.0,
        shorts: 1.0,
    };

    fn stock(worth: f64, price: i64, held: i64) -> Stock {
        Stock {
            worth,
            price,
            bought: price + 1,
            sold: price - 1,
            public: 50_000,
            held,
            room: 0,
            own: false,
        }
    }

    fn means(cash: i64, stock: i64) -> Means {
        Means {
            cash,
            stock,
            short: 0,
            runs: true,
            no_credit: false,
        }
    }

    #[test]
    fn a_player_buys_what_is_worth_more_than_it_costs() {
        let deal = |means: Means, stocks: &[Stock]| best_deal(USUAL, means, stocks);
        // $60 for a share of $50 is good, $57 is not.
        assert_eq!(
            deal(means(90_000, 0), &[stock(57.0, 49, 0), stock(60.0, 49, 0)]),
            Some(Trade::Buy(1))
        );
        assert_eq!(deal(means(90_000, 0), &[stock(57.0, 49, 0)]), None);
        // With three times as much cash it is.
        assert_eq!(
            deal(means(300_000, 0), &[stock(57.0, 49, 0)]),
            Some(Trade::Buy(0))
        );
        // On credit it has to be twice as good, and where the map bars that it is not made.
        assert_eq!(deal(means(20_000, 100_000), &[stock(60.0, 49, 0)]), None);
        let far = [stock(80.0, 49, 0)];
        assert_eq!(deal(means(20_000, 100_000), &far), Some(Trade::Buy(0)));
        let barred = Means {
            no_credit: true,
            ..means(20_000, 100_000)
        };
        assert_eq!(deal(barred, &far), None);
        assert_eq!(
            deal(means(10_000, 20_000), &far),
            None,
            "nobody lends so much"
        );
        let none = Stock {
            public: 900,
            ..far[0]
        };
        assert_eq!(deal(means(90_000, 0), &[none]), None);
    }

    #[test]
    fn a_player_sells_what_costs_more_than_it_is_worth() {
        let deal = |stocks: &[Stock]| best_deal(USUAL, means(5_000, 200_000), stocks);
        assert_eq!(deal(&[stock(30.0, 50, 3_000)]), Some(Trade::Sell(0)));
        assert_eq!(deal(&[stock(30.0, 50, 0)]), None, "nothing is sold short");
        assert_eq!(deal(&[stock(7.0, 50, 3_000)]), None);
        // The last thousand of their own company stay.
        let own = |held| Stock {
            own: true,
            ..stock(20.0, 50, held)
        };
        assert_eq!(deal(&[own(1_000)]), None);
        assert_eq!(deal(&[own(2_000)]), Some(Trade::Sell(0)));
    }

    #[test]
    fn those_who_run_a_company_sell_short_what_costs_far_more_than_it_is_worth() {
        let with_room = |worth, price, held| Stock {
            room: 12_500,
            ..stock(worth, price, held)
        };
        let rich = means(100_000, 0);
        let deal = |means, one| best_deal(USUAL, means, &[one]);
        // Half for another's company and half again for being short: 1.6 times is not enough.
        assert_eq!(deal(rich, with_room(20.0, 32, 0)), None);
        assert_eq!(deal(rich, with_room(20.0, 40, 0)), Some(Trade::Sell(0)));
        let keen = Taste::of(12);
        assert_eq!((keen.shorts, Taste::of(5).shorts), (2.0, 0.1));
        let one = [with_room(20.0, 32, 0)];
        assert_eq!(best_deal(keen, rich, &one), Some(Trade::Sell(0)));
        // Not without room, not under $5 or beyond their means, not where a map bars it, not
        // of their own, and not those who run nothing.
        let far = with_room(20.0, 60, 0);
        assert_eq!(deal(rich, far), Some(Trade::Sell(0)));
        assert_eq!(deal(rich, Stock { room: LOT, ..far }), None);
        assert_eq!(deal(means(50_000, 0), far), None);
        assert_eq!(deal(rich, Stock { own: true, ..far }), None);
        let barred = Means {
            no_credit: true,
            ..rich
        };
        assert_eq!(deal(barred, far), None);
        assert_eq!(
            deal(
                Means {
                    runs: false,
                    ..rich
                },
                far
            ),
            None
        );
        // What is short is bought back with whatever there is.
        let back = with_room(80.0, 40, -1_000);
        let broke = Means {
            short: -40_000,
            ..means(41_000, -40_000)
        };
        assert_eq!(broke.power(), -19_000);
        assert_eq!(deal(broke, back), Some(Trade::Buy(0)));
    }

    #[test]
    fn some_like_it_more() {
        let gould = Taste::of(5);
        assert_eq!((gould.deals, gould.credit), (2.0, 1.0));
        assert_eq!(Taste::of(200), USUAL);
        let one = [stock(56.0, 49, 0)];
        assert_eq!(
            best_deal(gould, means(90_000, 0), &one),
            Some(Trade::Buy(0))
        );
        assert_eq!((paid(1_000, 50), brought(1_000, 50)), (51_000, 49_000));
    }
}
