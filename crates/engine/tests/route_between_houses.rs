//! Where the search for a way finds none in whole steps it looks again in half steps, but
//! only in a game whose buildings are in the way of track (`obstacles` 1). An older game that
//! is asked for the same way refuses it as it did.

use engine::route::find_route_between;
use engine::site::rectangle;
use engine::track::{Footprint, Provenance, SnapTarget, TrackWorld, WorldPoint};

/// Level ground with a yard walled in but for one gap, too narrow for a whole step.
struct Yard {
    obstacles: bool,
}

impl TrackWorld for Yard {
    fn targets(&self) -> Vec<SnapTarget> {
        Vec::new()
    }
    fn inside_map(&self, at: WorldPoint) -> bool {
        at.iter().all(|part| part.abs() < 5_000.0)
    }
    fn is_water(&self, _: WorldPoint) -> bool {
        false
    }
    fn height(&self, _: WorldPoint) -> f64 {
        10.0
    }
    /// As every game has it whose buildings are in the way.
    fn bridge_year(&self) -> Option<u32> {
        Some(1870)
    }
    fn has_obstacles(&self) -> bool {
        self.obstacles
    }
    fn footprints(&self) -> Vec<Footprint> {
        // From and to, west to east and south to north; the gap is at 36 to 56 in the east.
        let walls = [
            [-220.0, 80.0, 200.0, 220.0],
            [-220.0, 80.0, -220.0, -200.0],
            [-220.0, -200.0, -220.0, 220.0],
            [60.0, 80.0, -220.0, 36.0],
            [60.0, 80.0, 56.0, 220.0],
        ];
        let walls = walls.into_iter().enumerate();
        let wall = |(slot, [west, east, south, north]): (usize, [f64; 4])| Footprint {
            slot,
            building_type: "House".to_string(),
            provenance: Provenance::Declared,
            polygon: rectangle(
                [(west + east) / 2.0, (south + north) / 2.0],
                0.0,
                [(east - west) / 2.0, (north - south) / 2.0],
            ),
        };
        walls.map(wall).collect()
    }
}

#[test]
fn half_steps_are_for_games_with_buildings_in_the_way() {
    let way = |obstacles: bool| {
        let east = Some([1.0, 0.0]);
        find_route_between(&Yard { obstacles }, [0.0, 0.0], east, [1_000.0, 0.0], None)
    };
    assert_eq!(way(false), None, "as before");
    let found = way(true).expect("through the gap");
    let through = found.points.windows(2).any(|leg| {
        let [a, b] = [leg[0], leg[1]];
        let part = (70.0 - a[0]) / (b[0] - a[0]);
        (0.0..=1.0).contains(&part) && (36.0..56.0).contains(&(a[1] + (b[1] - a[1]) * part))
    });
    assert!(through, "{:?}", found.points);
}
