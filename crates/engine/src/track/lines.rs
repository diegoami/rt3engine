//! The paths of a network as lines of standing track (#431): what a company has built is to
//! all others what stood on the map as the game began, to be drawn, crossed and counted.

use super::*;
use crate::bridge::{point_at, vertex_distances};
use crate::standing::RAILS_AT;

/// Two places along a line closer than this are one.
const SAME: f64 = 1e-3;

impl Network {
    /// Every path as a line, in order.
    pub(crate) fn lines(&self, world: &dyn TrackWorld) -> Vec<StandingLine> {
        let line = |path: usize| {
            let stood = self.standing_line(path);
            let as_it_was = stood.filter(|_| self.laid(path).is_plain());
            as_it_was.cloned().or_else(|| self.line_of(path, world))
        };
        (0..self.paths.len()).filter_map(line).collect()
    }

    fn line_of(&self, path: usize, world: &dyn TrackWorld) -> Option<StandingLine> {
        let points = &self.paths[path];
        let stood = self.standing_line(path);
        let vertices = vertex_distances(points);
        let ends = self.piece_ends(path);
        let layouts = self.layouts(path);
        let raised = self.raised(path, world);
        // A point at each bend, each end of a piece, and each change of height.
        let mut along: Vec<f64> = vertices.clone();
        along.extend(&ends);
        for one in &raised {
            along.extend(one.points.iter().map(|point| point.along));
        }
        let end = vertices[vertices.len() - 1];
        along.retain(|at| (0.0..=end).contains(at));
        along.sort_by(f64::total_cmp);
        along.dedup_by(|later, first| *later - *first < SAME);
        // The last one is the end itself, not one that lay a hair before it.
        let last = along.len() - 1;
        along[last] = end;
        let ground = |at: WorldPoint| Some(world.height(at)).filter(|h| h.is_finite());
        let at = |along: f64| {
            let vertex = vertices.iter().position(|one| (one - along).abs() < SAME);
            vertex.map_or_else(
                || point_at(points, &vertices, along),
                |vertex| points[vertex],
            )
        };
        let (mut line, mut heights, mut pieces) = (Vec::new(), Vec::new(), Vec::new());
        for along in &along {
            let place = at(*along);
            let mut decks = raised.iter().filter_map(|one| one.height(*along));
            let height = decks.next().or_else(|| ground(place)).unwrap_or(0.0);
            line.push(place);
            heights.push(height + RAILS_AT);
        }
        let mut before = None;
        for pair in along.windows(2) {
            let middle = (pair[0] + pair[1]) / 2.0;
            let piece = ends[1..]
                .partition_point(|end| *end < middle)
                .min(layouts.len() - 1);
            let mut on = raised.iter();
            let on = on.find(|one| one.from() <= middle && middle <= one.to());
            let carrier = match on {
                None => Carrier::Ground,
                Some(one) => one.bridge.map_or(Carrier::Ramp, Carrier::Built),
            };
            let electric = stood.is_some_and(|line| line.piece_at(middle).electric);
            pieces.push(Piece {
                begins: before != Some(piece),
                ..Piece::of(carrier, layouts[piece], electric)
            });
            before = Some(piece);
        }
        let onto = self.joins[path].map(|join| match join {
            Some(Join::Branch { path }) => Some(path),
            _ => None,
        });
        StandingLine::new(line, heights, pieces, onto)
    }
}
