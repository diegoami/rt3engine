//! Lines between works, which are no towns: from a group of farms, mines or mills to
//! somebody who needs what they make (`docs/evidence/scenario-plays-v1.md`, *Lines between
//! works*). Their ends become places of the player's list beside the towns, few of them, by
//! what the window shows a person: the industry's sheet has what it makes or takes and what
//! it sold in its last full year, a station's list has the price at a place.

use std::collections::{BTreeMap, BTreeSet};

use engine::session::{IndustryView, Session};
use engine::track::{distance, TERRAIN_CELL_UNITS};

/// So far apart two makers may lie that one station takes from both.
const TOGETHER: f64 = 8.0 * TERRAIN_CELL_UNITS;
/// How near and how far from them somebody who buys it is looked for.
const NEAR: f64 = 18.0 * TERRAIN_CELL_UNITS;
const FAR: f64 = 60.0 * TERRAIN_CELL_UNITS;
/// An end so near another place is that place.
const SAME: f64 = 3.0 * TERRAIN_CELL_UNITS;

/// A line between works: where it begins and ends, and what it should bring in a year if
/// all of it were hauled.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pair {
    pub cargo: String,
    pub makers: usize,
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub worth: f64,
}

/// The best pairs of the map, the best first, no two from the same makers to the same buyer.
pub(super) fn pairs(session: &Session, asked: &[String], most: usize) -> Vec<Pair> {
    // Where the company has no rights it can build no end.
    let open = |one: &IndustryView| {
        let rights = session.rights();
        rights.is_none_or(|rights| rights.lacking(one.at).is_none())
    };
    let all: Vec<IndustryView> = session.industries().into_iter().filter(open).collect();
    let mut cargoes: BTreeSet<&str> = BTreeSet::new();
    for one in &all {
        let made = one.trade.makes.iter().map(String::as_str);
        cargoes.extend(made.filter(|made| asked.iter().any(|one| one.eq_ignore_ascii_case(made))));
    }
    let mut found: Vec<Pair> = Vec::new();
    for cargo in cargoes {
        let makes = |one: &&IndustryView| one.trade.makes.iter().any(|made| made == cargo);
        let takes = |one: &&IndustryView| one.trade.ways.iter().flatten().any(|in_| in_ == cargo);
        let makers: Vec<&IndustryView> = all.iter().filter(makes).collect();
        let buyers: Vec<&IndustryView> = all.iter().filter(takes).collect();
        let at = |place: [f64; 2]| session.goods_at(place, cargo);
        let pays: BTreeMap<usize, i32> = (buyers.iter())
            .filter_map(|one| Some((one.works, at(one.at)?.price)))
            .collect();
        for (centre, count, sold) in groups(&makers) {
            let Some(here) = at(centre).filter(|here| here.price > 0) else {
                continue;
            };
            let loads = here.loads + sold / f64::from(here.price);
            let in_reach = |one: &&&IndustryView| (NEAR..FAR).contains(&distance(one.at, centre));
            for buyer in buyers.iter().filter(in_reach) {
                let Some(price) = pays.get(&buyer.works) else {
                    continue;
                };
                let worth = f64::from(price - here.price) * loads;
                if worth > 0.0 {
                    found.push(Pair {
                        cargo: cargo.to_string(),
                        makers: count,
                        from: centre,
                        to: buyer.at,
                        worth,
                    });
                }
            }
        }
    }
    found.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    let mut kept: Vec<Pair> = Vec::new();
    for one in found {
        let same = kept.iter().filter(|had| had.cargo == one.cargo).count();
        let like = |had: &Pair| {
            distance(had.from, one.from) < TOGETHER && distance(had.to, one.to) < TOGETHER
        };
        if same < most && !kept.iter().any(like) {
            kept.push(one);
        }
    }
    kept
}

/// What works that need nothing for it sold in their last full year. A mill makes as much only
/// if somebody feeds it.
fn sells_unaided(one: &IndustryView) -> f64 {
    match one.trade.unaided {
        true => f64::from(one.books.revenue[1]),
        false => 0.0,
    }
}

/// How many loads of a cargo come to a place in a year from works that need nothing for it: by
/// what those in reach sold in their last full year, at the price there.
pub(super) fn comes_a_year(all: &[IndustryView], at: [f64; 2], cargo: &str, price: i32) -> f64 {
    let makers = all.iter().filter(|one| {
        distance(one.at, at) < TOGETHER && one.trade.makes.iter().any(|made| made == cargo)
    });
    makers.map(sells_unaided).sum::<f64>() / f64::from(price.max(1))
}

/// The makers of a cargo in groups about each of them: the middle, how many, and what they
/// sold in their last full year.
fn groups(makers: &[&IndustryView]) -> Vec<([f64; 2], usize, f64)> {
    let about = |one: &&IndustryView| {
        let near = makers
            .iter()
            .filter(|other| distance(other.at, one.at) < TOGETHER);
        let near: Vec<_> = near.collect();
        let count = near.len() as f64;
        let middle = [0, 1].map(|axis| near.iter().map(|one| one.at[axis]).sum::<f64>() / count);
        let sold = near.iter().map(|one| sells_unaided(one)).sum();
        (middle, near.len(), sold)
    };
    makers.iter().map(about).collect()
}

/// The ends of the best pairs that are no place the player knows, each with a name.
pub(super) fn ends(
    session: &Session,
    known: &[[f64; 2]],
    asked: &[String],
    most: usize,
) -> Vec<(String, [f64; 2])> {
    let mut all: Vec<(String, [f64; 2])> = Vec::new();
    for pair in pairs(session, asked, most) {
        for (at, what) in [(pair.from, "makers"), (pair.to, "buyer")] {
            let had = known.iter().chain(all.iter().map(|(_, at)| at));
            if had.into_iter().all(|had| distance(*had, at) >= SAME) {
                let number = all.len() + 1;
                all.push((format!("{} {what} {number}", pair.cargo), at));
            }
        }
    }
    all
}
