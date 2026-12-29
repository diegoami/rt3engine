//! What another game refused, and the bot leaves alone for a time (`docs/mirror-protocol.md`).
//! A game of this engine has nothing of it, and is played as ever.

use engine::session::{Session, SessionOrder};
use engine::track::{distance, WorldPoint};

/// So near to a place that was refused another is the same, in world units: half a cell.
const SAME_PLACE: f64 = 46.0;

/// Something that was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum Shunned {
    /// A station there, or an industry that was to be built.
    Place(WorldPoint),
    /// A line between two towns, by their names.
    Line([String; 2]),
    /// Buying, or selling, the industry there.
    Industry(WorldPoint),
    /// Every order of a kind, by its word in the protocol.
    Kind(String),
}

/// The word of the protocol for an order; `None` for what never crosses.
pub(crate) fn word(order: &SessionOrder) -> Option<&'static str> {
    use engine::money::Deal;
    Some(match order {
        SessionOrder::BuildStation { .. }
        | SessionOrder::BuildTracksideStation { .. }
        | SessionOrder::BuildStationOnTrack { .. } => "build-station",
        SessionOrder::BuildTrackPath(_) | SessionOrder::LayTrack { .. } => "lay-track",
        SessionOrder::DoubleTrack { .. } => "double-track",
        SessionOrder::Electrify { .. } => "hang-wire",
        SessionOrder::BuildService { .. } => "build-service",
        SessionOrder::TakeDownBuilding { .. } => "take-down-building",
        SessionOrder::TakeDownTrack { .. } => "take-down-track",
        SessionOrder::TakeDownStation { .. } => "take-down-station",
        SessionOrder::TakeDownService { .. } => "take-down-service",
        SessionOrder::BuyTrain { .. } => "buy-train",
        SessionOrder::AssignSchedule { .. } => "send-train",
        SessionOrder::ChooseCargo { .. } => "train-takes",
        SessionOrder::RetireTrain { .. } => "retire-train",
        SessionOrder::BuyIndustry { .. } => "buy-industry",
        SessionOrder::BuildIndustry { .. } => "build-industry",
        SessionOrder::SellIndustry { .. } => "sell-industry",
        SessionOrder::BuyAccess { .. } => "buy-access",
        SessionOrder::Deal(deal) => match deal {
            Deal::IssueBond => "issue-bond",
            Deal::RepayBond(_) => "repay-bond",
            Deal::SetDividend(_) => "set-dividend",
            Deal::IssueShares => "issue-shares",
            Deal::BuyBackShares => "buy-back-shares",
            Deal::BuyShares(_) | Deal::BuySharesOf { .. } => "buy-shares",
            Deal::SellShares(_) | Deal::SellSharesOf { .. } => "sell-shares",
            Deal::OfferMerger { .. } => "offer-merger",
            Deal::Bankruptcy => "declare-bankruptcy",
            // The bot gives neither.
            Deal::BuyRailway { .. } | Deal::TakeOver { .. } => return None,
        },
        _ => return None,
    })
}

/// What is left alone after an order was refused. `None` where that is nothing lasting: what a
/// train is told is asked for when it is needed, and lines are told by their towns.
pub(crate) fn after(order: &SessionOrder, session: &Session) -> Option<Shunned> {
    match order {
        SessionOrder::BuildTracksideStation { at, .. } | SessionOrder::BuildIndustry { at, .. } => {
            Some(Shunned::Place(*at))
        }
        SessionOrder::BuyIndustry { works } | SessionOrder::SellIndustry { works } => {
            Some(Shunned::Industry(session.industry(*works)?.at))
        }
        _ => None,
    }
}

/// What was refused, all together.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Shuns(pub Vec<Shunned>);

impl Shuns {
    pub fn place(&self, at: WorldPoint) -> bool {
        let near = |one: &Shunned| matches!(one, Shunned::Place(there) if distance(*there, at) < SAME_PLACE);
        self.0.iter().any(near)
    }

    pub fn line(&self, ends: [&str; 2]) -> bool {
        let same = |one: &Shunned| match one {
            Shunned::Line([a, b]) => [a.as_str(), b] == ends || [b.as_str(), a] == ends,
            _ => false,
        };
        self.0.iter().any(same)
    }

    pub fn industry(&self, at: WorldPoint) -> bool {
        let near = |one: &Shunned| matches!(one, Shunned::Industry(there) if distance(*there, at) < SAME_PLACE);
        self.0.iter().any(near)
    }

    /// Whether an order is one of those. A line is asked for by its towns and not here.
    pub fn order(&self, order: &SessionOrder, session: &Session) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let kind = word(order).is_some_and(|word| {
            let same = |one: &Shunned| matches!(one, Shunned::Kind(kind) if kind == word);
            self.0.iter().any(same)
        });
        kind || match order {
            SessionOrder::BuildTracksideStation { at, .. }
            | SessionOrder::BuildIndustry { at, .. } => self.place(*at),
            SessionOrder::BuyIndustry { works } | SessionOrder::SellIndustry { works } => session
                .industry(*works)
                .is_some_and(|one| self.industry(one.at)),
            _ => false,
        }
    }
}

/// The builds that were taken back again, with what took them back.
pub(crate) fn undone(orders: &[engine::session::TimedOrder]) -> Vec<bool> {
    let mut stays = vec![true; orders.len()];
    let mut standing = Vec::new();
    for (index, one) in orders.iter().enumerate() {
        match one.order {
            SessionOrder::BuildTrackPath(_)
            | SessionOrder::LayTrack { .. }
            | SessionOrder::DoubleTrack { .. }
            | SessionOrder::Electrify { .. }
            | SessionOrder::BuildStation { .. }
            | SessionOrder::BuildTracksideStation { .. }
            | SessionOrder::BuildStationOnTrack { .. }
            | SessionOrder::BuildService { .. } => standing.push(index),
            SessionOrder::RemoveLastBuild => {
                stays[index] = false;
                if let Some(built) = standing.pop() {
                    stays[built] = false;
                }
            }
            _ => {}
        }
    }
    stays
}
