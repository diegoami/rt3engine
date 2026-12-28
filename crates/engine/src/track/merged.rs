//! Two networks in one (#433, `docs/evidence/mergers-v1.md`): a company that buys another
//! has the track of both.
//!
//! The lines that stood on the map are the first paths of a network. So the paths of the one
//! that is had come in this order: what stood of the buyer's, what stood of the other's, what
//! the buyer laid, what the other did. Within each part the order stays. The numbers of the
//! paths are others from then on, as after track is taken down, and nothing that was there
//! can be undone.

use super::*;

/// The network of two, and for each of its paths whose it was, 0 the buyer's and 1 the
/// other's, and the number it had there.
pub(crate) struct Merged {
    pub network: Network,
    pub from: Vec<(usize, usize)>,
}

impl Network {
    /// The paths of this network and those of another company's, by its number. What of this
    /// one's joined the other's track ([`Join::Another`]) branches off it from now on.
    pub(crate) fn with(&self, other: &Network, company: u32) -> Merged {
        let both = [self, other];
        let stood = both.map(|one| one.standing_lines().map_or(0, |lines| lines.len()));
        let mut from: Vec<(usize, usize)> = Vec::new();
        for (whose, stood) in stood.into_iter().enumerate() {
            from.extend((0..stood).map(|path| (whose, path)));
        }
        for (whose, stood) in stood.into_iter().enumerate() {
            let laid = stood..both[whose].paths.len();
            from.extend(laid.map(|path| (whose, path)));
        }
        let mut now = both.map(|one| vec![0; one.paths.len()]);
        for (new, (whose, path)) in from.iter().enumerate() {
            now[*whose][*path] = new;
        }
        let join = |whose: usize, join: Join| match join {
            Join::CommittedEnd { path, end } => Join::CommittedEnd {
                path: now[whose][path],
                end,
            },
            Join::Branch { path } => Join::Branch {
                path: now[whose][path],
            },
            other => other,
        };
        let mut network = Network {
            commits: from.len(),
            ..Network::default()
        };
        for (whose, path) in &from {
            let one = both[*whose];
            network.paths.push(one.paths[*path].clone());
            let joins = one.joins[*path].map(|end| end.map(|end| join(*whose, end)));
            network.joins.push(joins);
            network.laid.push(one.laid[*path].clone());
        }
        let mut lines: Vec<StandingLine> = Vec::with_capacity(stood[0] + stood[1]);
        for (whose, one) in both.into_iter().enumerate() {
            let now = &now[whose];
            let ends = |ends: &[(WorldPoint, usize, u8)]| -> Vec<(WorldPoint, usize, u8)> {
                let ends = ends.iter();
                ends.map(|(at, path, end)| (*at, now[*path], *end))
                    .collect()
            };
            network.attached.extend(&one.attached);
            network.extended.extend(&one.extended);
            network.live_ends.extend(ends(&one.live_ends));
            network.consumed_ends.extend(ends(&one.consumed_ends));
            let tracks = one.station_tracks.iter();
            network
                .station_tracks
                .extend(tracks.map(|(path, station)| (now[*path], *station)));
            network.stands.extend(one.stands.iter().map(|stand| Stand {
                path: now[stand.path],
                ..stand.clone()
            }));
            for line in one.standing_lines().into_iter().flat_map(|lines| &**lines) {
                let mut line = line.clone();
                line.onto = line.onto.map(|onto| {
                    let onto = onto.filter(|path| *path < stood[whose]);
                    onto.map(|path| now[path])
                });
                lines.push(line);
            }
        }
        let first = |whose: usize| from.iter().filter(move |one| one.0 == whose);
        for (_, path) in first(0) {
            let path = now[0][*path];
            for end in 0..2 {
                if network.joins[path][end] != Some(Join::Another { company }) {
                    continue;
                }
                let points = &network.paths[path];
                let at = points[if end == 0 { 0 } else { points.len() - 1 }];
                let theirs = first(1).map(|(_, path)| now[1][*path]);
                let onto = theirs
                    .map(|path| (nearest_segment(&network.paths[path], at).1, path))
                    .filter(|(away, _)| *away <= shared::JOINT_REACH)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                network.joins[path][end] = onto.map(|(_, path)| Join::Branch { path });
                match onto {
                    Some((_, onto)) => network.give_point(onto, at),
                    None => network.live_ends.push((at, path, end as u8)),
                }
            }
        }
        Merged {
            network: network.for_good(lines),
            from,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standing::Piece;

    fn stood(points: &[WorldPoint], onto: Option<usize>) -> StandingLine {
        let count = points.len();
        let pieces = vec![Piece::plain(); count - 1];
        StandingLine::new(points.to_vec(), vec![0.0; count], pieces, [onto, None]).expect("a line")
    }

    fn laid(points: &[WorldPoint], joins: [Option<Join>; 2]) -> BuildTrackPath {
        BuildTrackPath {
            points: points.to_vec(),
            joins,
        }
    }

    /// Each has two lines that stood, the second a branch of the first, a path that runs on
    /// from one and one that branches off that, and a station on each.
    fn network(z: f64, station: usize) -> Network {
        let lines = vec![
            stood(&[[0.0, z], [90.0, z], [180.0, z]], None),
            stood(&[[90.0, z], [120.0, z + 60.0]], Some(0)),
        ];
        let mut network = Network::standing(lines, &[(station, 0, [90.0, z])]);
        let on = Join::CommittedEnd { path: 0, end: 1 };
        network.record(&laid(&[[180.0, z], [400.0, z]], [Some(on), None]));
        let off = Join::Branch { path: 2 };
        network.record(&laid(&[[300.0, z], [350.0, z + 80.0]], [Some(off), None]));
        network.record_station(station + 1, [900.0, z], 0.0);
        network.record_stand(station + 2, 2, [250.0, z]);
        network
    }

    #[test]
    fn two_networks_keep_their_lines_joins_and_stations() {
        let (one, other) = (network(0.0, 10), network(5_000.0, 20));
        let merged = one.with(&other, 2);
        let order = [0, 0, 1, 1, 0, 0, 0, 1, 1, 1].into_iter();
        let order: Vec<(usize, usize)> = order.zip([0, 1, 0, 1, 2, 3, 4, 2, 3, 4]).collect();
        assert_eq!(merged.from, order);
        let both = &merged.network;
        assert_eq!(both.standing_lines().map(|lines| lines.len()), Some(4));
        for (new, (whose, path)) in merged.from.iter().enumerate() {
            let old = [&one, &other][*whose];
            assert_eq!(both.paths()[new], old.paths()[*path]);
            assert_eq!(both.standing_line(new).is_some(), *path < 2);
        }
        assert_eq!(
            both.joins()[7][0],
            Some(Join::CommittedEnd { path: 2, end: 1 })
        );
        assert_eq!(both.joins()[8][0], Some(Join::Branch { path: 7 }));
        assert_eq!(both.standing_line(3).unwrap().onto, [Some(2), None]);
        assert_eq!(
            (both.stand_of(12), both.stand_of(22)),
            (one.stand_of(12).map(|_| (4, 1)), Some((7, 1)))
        );
        assert_eq!((both.track_of(11), both.track_of(21)), (Some(6), Some(9)));
        // Two companies' lines do not hang together, and none lost any: as many chains as
        // both had.
        let chains = |network: &Network| network.chains(&[]).len();
        assert_eq!(chains(both), chains(&one) + chains(&other));
        assert_eq!(
            both.pieces().count(),
            one.pieces().count() + other.pieces().count()
        );
        assert_eq!(both.all_free_ends().len(), one.all_free_ends().len() * 2);
        // Nothing can be undone, and what is laid now can.
        assert!(!both.has_builds());
        let mut grown = both.clone();
        let end = Join::CommittedEnd { path: 8, end: 1 };
        grown.record(&laid(
            &[[350.0, 5_080.0], [350.0, 5_400.0]],
            [Some(end), None],
        ));
        assert_eq!(grown.without_last().as_ref(), Some(both));
    }

    #[test]
    fn a_company_without_track_gets_the_others() {
        let other = network(0.0, 10);
        let merged = Network::default().with(&other, 2);
        assert_eq!(merged.network.paths(), other.paths());
        assert_eq!(merged.from[4], (1, 4));
        let same = other.with(&Network::default(), 2);
        assert_eq!(same.network.joins(), other.joins());
    }
}
