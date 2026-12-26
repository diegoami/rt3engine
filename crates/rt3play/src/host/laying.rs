//! How the Track tool lays (#427, `docs/evidence/building-structures-v1.md`): what the
//! pane's buttons chose, and a second track beside a line that is there, with the question
//! before it is laid.

use std::collections::BTreeSet;

use client_core::{Tool, WorldPoint};
use engine::bridge::BridgeKind;
use engine::laying::{BridgeChoice, Laying, Tunnels};
use engine::session::{DoubleRefusal, Doubled, SessionOrder};
use engine::track::{distance, SessionTrackWorld, TrackWorld};

use super::standing::of;
use super::takedown::{Chosen, NEAR_TRACK};
use super::{money, ActionError, SessionHost};
use crate::railway::{LayingView, TakeCard};
use crate::words;

/// A drag along track means a second one beside it where the way over the track is not
/// longer than this times the straight line, and so many units more (declared).
const ALONG: (f64, f64) = (1.25, 300.0);

/// What the pane begins with, as the original's (`0x00484590`): one track, wood, tunnels on
/// *Average* and overpasses.
pub(super) fn first() -> Laying {
    Laying {
        double: false,
        bridge: BridgeChoice::Wood,
        tunnels: Tunnels::Average,
        overpasses: true,
        rivers: false,
    }
}

impl SessionHost {
    /// How track is laid now.
    pub fn laid_as(&self) -> Laying {
        self.laid_as
    }

    /// The world the Track tool drafts in.
    pub(super) fn world_to_lay(&self) -> SessionTrackWorld<'_> {
        self.session.track_world_for(self.laid_as)
    }

    /// The kinds of bridge the pane offers now: steel comes with its year. None where track
    /// lies on the water.
    fn offered_bridges(&self) -> Vec<BridgeChoice> {
        let Some(year) = self.session.track_world().bridge_year() else {
            return Vec::new();
        };
        let all = BridgeChoice::ALL.into_iter();
        all.filter(|one| one.since().is_none_or(|since| since <= year))
            .collect()
    }

    /// Lays one track, or two, and takes nothing down.
    pub fn lay_double(&mut self, double: bool) {
        self.stop_taking_down();
        self.laid_as.double = double;
        self.start_afresh();
    }

    pub fn choose_bridge(&mut self, bridge: BridgeChoice) {
        if self.offered_bridges().contains(&bridge) {
            self.laid_as.bridge = bridge;
            self.start_afresh();
        }
    }

    /// The next of the original's four settings, as its button goes through them: down, and
    /// from *Never* to *Common*.
    pub fn turn_tunnels(&mut self) {
        let all = Tunnels::ALL;
        let at = all.iter().position(|one| *one == self.laid_as.tunnels);
        self.laid_as.tunnels = all[(at.unwrap_or(0) + all.len() - 1) % all.len()];
        self.start_afresh();
    }

    pub fn turn_overpasses(&mut self) {
        self.laid_as.overpasses = !self.laid_as.overpasses;
        self.start_afresh();
    }

    /// What was refused before says nothing of track that is laid otherwise.
    fn start_afresh(&mut self) {
        self.core.forget_refusal();
        (self.route_notice, self.session_refusal) = (None, None);
    }

    pub(super) fn laying_view(&self) -> LayingView {
        let bridges = self.offered_bridges();
        LayingView {
            double: self.laid_as.double,
            steel: bridges.contains(&BridgeChoice::Steel),
            bridges: !bridges.is_empty(),
            bridge: self.laid_as.bridge,
            tunnels: self.laid_as.tunnels,
            overpasses: self.laid_as.overpasses,
        }
    }

    /// Whether a line that is pointed at can get a second track now.
    pub(super) fn doubling(&self) -> bool {
        self.laid_as.double && self.core.tool() == Tool::Track && !self.taking_down()
    }

    /// The track from where a drag began to where it is now, if the drag runs along it.
    pub(super) fn second_to(&self, from: WorldPoint, to: WorldPoint) -> Option<Chosen> {
        if !self.doubling() {
            return None;
        }
        let (px, least) = NEAR_TRACK;
        let reach = (px * self.core.view().world_per_px()).max(least);
        let known = self.known();
        let near = |at: WorldPoint| {
            let found = known.pieces.nearest(at, |_| true);
            found
                .filter(|(_, away)| *away <= reach)
                .map(|(piece, _)| piece)
        };
        let (first, last) = (near(from)?, near(to)?);
        let way = known.pieces.between(first, last)?;
        let long = way.len() as f64 * engine::bridge::PIECE;
        let (times, more) = ALONG;
        let along = first != last && long <= distance(from, to) * times + more;
        along.then_some(Chosen::Track(way, first))
    }

    /// The line a click chooses: all of it to the next junctions, if any of it is single.
    pub(super) fn second_at(&self, at: WorldPoint) -> Option<Chosen> {
        // Points are being laid by clicks.
        if !self.doubling() || self.core.track().draft().is_some() {
            return None;
        }
        let (px, least) = NEAR_TRACK;
        let reach = (px * self.core.view().world_per_px()).max(least);
        let known = self.known();
        let (piece, away) = known.pieces.nearest(at, |_| true)?;
        let line = known.pieces.line_through(piece, |_| false);
        let single = |piece: &usize| {
            let (path, piece) = known.pieces.place(*piece);
            let layouts = self.session.network().layouts(path);
            layouts[piece] == engine::standing::Layout::Single
        };
        (away <= reach && line.iter().any(single)).then_some(Chosen::Track(line, piece))
    }

    fn seconds_verdict(&self, pieces: &BTreeSet<usize>) -> Result<Doubled, DoubleRefusal> {
        let key = (self.session.orders().len(), self.session.tick());
        let mut kept = self.taking.doubled.borrow_mut();
        if let Some((_, said)) = kept.as_ref().filter(|(at, _)| *at == key) {
            return said.clone();
        }
        let stretches = self.known().pieces.stretches(pieces);
        let said = self.session.check_double(&stretches);
        *kept = Some((key, said.clone()));
        said
    }

    /// The question before a second track is laid.
    pub(super) fn second_card(&self) -> Option<TakeCard> {
        if !self.doubling() {
            return None;
        }
        let chosen = self.chosen()?;
        let Chosen::Track(pieces, from) = chosen else {
            return None;
        };
        let line = self.known().pieces.line_through(*from, |_| false);
        let card = TakeCard {
            second: true,
            line: !line.is_subset(pieces),
            left: self.card_goes_left(chosen),
            ..TakeCard::default()
        };
        let said = match self.seconds_verdict(pieces) {
            Ok(said) => said,
            Err(refusal) => {
                let (reason, next) = words::double(&refusal);
                return Some(TakeCard {
                    title: format!("{reason}."),
                    lines: vec![next],
                    ..card
                });
            }
        };
        let miles = match said.pieces / 2 {
            0 | 1 => String::new(),
            miles => format!(", {miles} miles"),
        };
        let mut lines = Vec::new();
        if self.session.prices().is_some() {
            let cash = self.session.player().cash;
            lines.push(format!(
                "It costs {}. You have {}, and then {}.",
                money(said.cost),
                money(cash),
                money(cash - said.cost)
            ));
            let [before, after] = said.upkeep;
            lines.push(format!(
                "The railway costs {} a year to keep, and then {}.",
                money(before),
                money(after)
            ));
        } else {
            lines.push("It costs nothing in this game.".to_string());
        }
        lines.push("Trains that meet on two tracks pass each other.".to_string());
        if said.on_wood > 0 {
            lines.push(format!(
                "{} on a wooden bridge keep one track.",
                of(said.on_wood, "piece")
            ));
        }
        if said.pieces > pieces.len() {
            lines.push("A bridge or a tunnel gets it as a whole.".to_string());
        }
        if let Some(left) = self.session.track_left() {
            lines.push(format!(
                "It takes {} of the {left} this map still lets you lay.",
                of(said.pieces, "piece")
            ));
        }
        Some(TakeCard {
            title: format!(
                "Lay a second track beside {}{miles}?",
                of(said.pieces, "piece")
            ),
            lines,
            sure: true,
            ..card
        })
    }

    /// Lays the second track that is asked about.
    pub fn double_it(&mut self) -> Result<(), ActionError> {
        let Some(Chosen::Track(pieces, _)) = self.chosen() else {
            return Ok(());
        };
        let stretches = self.known().pieces.stretches(pieces);
        self.flush()?;
        self.apply(SessionOrder::DoubleTrack { stretches })?;
        self.core.adopt_session(&self.session);
        self.leave_chosen();
        Ok(())
    }

    /// What a draft is laid as, in words: two tracks, and what takes it off the ground.
    pub(super) fn draft_structures(&self) -> Vec<String> {
        let Some(points) = self.drawn_draft().filter(|points| points.len() > 1) else {
            return Vec::new();
        };
        let raised = engine::bridge::raised(&points, &self.world_to_lay());
        let name = |kind: BridgeKind| match kind {
            BridgeKind::Wood => "wooden bridge",
            BridgeKind::Stone => "stone bridge",
            BridgeKind::Steel => "steel bridge",
            BridgeKind::Suspension => "suspension bridge",
            BridgeKind::Tunnel => "tunnel",
            BridgeKind::Overpass => "overpass",
        };
        let kinds = [
            BridgeKind::Wood,
            BridgeKind::Stone,
            BridgeKind::Steel,
            BridgeKind::Suspension,
            BridgeKind::Tunnel,
            BridgeKind::Overpass,
        ];
        let count = |kind: BridgeKind| {
            let kind = Some(kind);
            raised.iter().filter(|one| one.bridge == kind).count()
        };
        kinds
            .into_iter()
            .filter_map(|kind| match (count(kind), name(kind)) {
                (0, _) => None,
                (1, name) => Some(name.to_string()),
                (count, name) => Some(format!("{count} {name}s")),
            })
            .collect()
    }
}
