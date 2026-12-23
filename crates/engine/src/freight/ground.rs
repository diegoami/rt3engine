//! The coarse grid under the freight: which cells are water, which hold a
//! river, and what each step from cell to cell costs
//! (`docs/evidence/freight-movement-v1.md`, *The distance of an edge*).

/// Terrain cells along one side of a coarse cell.
pub const CELL_SIDE: usize = 4;

/// The eight neighbours as `(column, row)` steps, in the original's order
/// (`0x00624b28`, `0x00624b48`). Odd ones are diagonals.
pub const DIRECTIONS: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

pub(super) const WATER: u8 = 1;
pub(super) const RIVER: u8 = 2;
/// The cell is land or touches land.
const SHORE: u8 = 8;

/// The terrain the grid is made from. Row 0 is the southern edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Land {
    /// Terrain cells across and down, both multiples of [`CELL_SIDE`].
    pub cols: usize,
    pub rows: usize,
    /// The stored height of each terrain cell, row after row.
    pub heights: Vec<f32>,
    /// The shore class of each terrain cell, 0 for land without water
    /// (`docs/evidence/terrain-cell-state-v1.md`).
    pub classes: Vec<u8>,
}

/// The grid of coarse cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    pub cols: usize,
    pub rows: usize,
    pub(super) flags: Vec<u8>,
    /// The distance to each neighbour; 0 off the map, where nothing looks.
    pub(super) edges: Vec<[u16; 8]>,
    /// The four distances on the way to the cell four away in each direction,
    /// added up.
    pub(super) far_edges: Vec<[u32; 8]>,
    /// The directions with a cell next to this one on the map, and those with
    /// one that is also of the same kind, land or water.
    pub(super) near: Vec<(u8, u8)>,
    /// The directions with a cell of the same kind four away.
    pub(super) far: Vec<u8>,
}

impl Ground {
    /// `None` when the sides are not multiples of [`CELL_SIDE`] or the arrays
    /// do not fit them.
    pub fn new(land: &Land) -> Option<Ground> {
        let (cols, rows) = (land.cols / CELL_SIDE, land.rows / CELL_SIDE);
        let count = land.cols.checked_mul(land.rows)?;
        if cols == 0
            || rows == 0
            || cols * CELL_SIDE != land.cols
            || rows * CELL_SIDE != land.rows
            || land.heights.len() != count
            || land.classes.len() != count
        {
            return None;
        }
        let mut ground = Ground {
            cols,
            rows,
            flags: vec![0; cols * rows],
            edges: vec![[0; 8]; cols * rows],
            far_edges: vec![[0; 8]; cols * rows],
            near: vec![(0, 0); cols * rows],
            far: vec![0; cols * rows],
        };
        for (cell, flags) in ground.flags.iter_mut().enumerate() {
            *flags = wetness(land, cell % cols, cell / cols);
        }
        for cell in 0..cols * rows {
            let near_land = ground.flags[cell] & WATER == 0
                || ground
                    .ways(cell, 1)
                    .any(|way| ground.flags[ground.next(cell, way, 1)] & WATER == 0);
            if near_land {
                ground.flags[cell] |= SHORE;
            }
        }
        for cell in 0..cols * rows {
            for way in ground.ways(cell, 1) {
                ground.edges[cell][way] = distance(
                    land,
                    (cell % cols, cell / cols),
                    way,
                    ground.flags[cell],
                    ground.flags[ground.next(cell, way, 1)],
                );
            }
        }
        for cell in 0..cols * rows {
            let alike = |next: usize| (ground.flags[cell] ^ ground.flags[next]) & WATER == 0;
            for way in ground.ways(cell, 1) {
                ground.near[cell].0 |= 1 << way;
                ground.near[cell].1 |= u8::from(alike(ground.next(cell, way, 1))) << way;
            }
            for way in ground.ways(cell, 4) {
                ground.far[cell] |= u8::from(alike(ground.next(cell, way, 4))) << way;
                ground.far_edges[cell][way] = (0..4)
                    .map(|steps| u32::from(ground.edges[ground.next(cell, way, steps)][way]))
                    .sum();
            }
        }
        Some(ground)
    }

    pub fn cells(&self) -> usize {
        self.cols * self.rows
    }

    /// The coarse cell over a point given in terrain cells.
    pub fn cell_at(&self, x: f64, z: f64) -> Option<usize> {
        let side = CELL_SIDE as f64;
        if !(x >= 0.0 && z >= 0.0) {
            return None;
        }
        let (col, row) = ((x / side) as usize, (z / side) as usize);
        (col < self.cols && row < self.rows).then_some(row * self.cols + col)
    }

    /// The middle of a cell in terrain cells.
    pub fn centre(&self, cell: usize) -> (f64, f64) {
        let side = CELL_SIDE as f64;
        (
            ((cell % self.cols) as f64 + 0.5) * side,
            ((cell / self.cols) as f64 + 0.5) * side,
        )
    }

    pub fn is_water(&self, cell: usize) -> bool {
        self.flags[cell] & WATER != 0
    }

    pub fn has_river(&self, cell: usize) -> bool {
        self.flags[cell] & RIVER != 0
    }

    /// The cell's flags as the original keeps them, without the port's.
    pub fn flags(&self, cell: usize) -> u8 {
        self.flags[cell]
    }

    /// The distance to the neighbour in [`DIRECTIONS`]`[way]`.
    pub fn edge(&self, cell: usize, way: usize) -> Option<u16> {
        self.ways(cell, 1)
            .any(|open| open == way)
            .then(|| self.edges[cell][way])
    }

    /// The directions in which a cell `steps` away is on the map.
    pub(super) fn ways(&self, cell: usize, steps: usize) -> impl Iterator<Item = usize> {
        let (col, row) = (cell % self.cols, cell / self.cols);
        let fits = move |at: usize, side: usize, by: i32| match by {
            -1 => at >= steps,
            1 => at + steps < side,
            _ => true,
        };
        let (cols, rows) = (self.cols, self.rows);
        (0..8).filter(move |&way| {
            let (dx, dy) = DIRECTIONS[way];
            fits(col, cols, dx) && fits(row, rows, dy)
        })
    }

    /// The cell `steps` away in one of [`Ground::ways`].
    pub(super) fn next(&self, cell: usize, way: usize, steps: usize) -> usize {
        let (dx, dy) = DIRECTIONS[way];
        let step = dy as isize * self.cols as isize + dx as isize;
        cell.wrapping_add_signed(step * steps as isize)
    }

    /// The distances added up from one cell to another, going slantwise first
    /// (`0x0042c580`).
    pub(super) fn way_to(&self, mut from: usize, to: usize) -> f32 {
        let mut distance = 0.0;
        while from != to {
            let toward = |to: usize, from: usize| (to > from) as i32 - (to < from) as i32;
            let step = (
                toward(to % self.cols, from % self.cols),
                toward(to / self.cols, from / self.cols),
            );
            let way = DIRECTIONS.iter().position(|way| *way == step);
            let way = way.expect("a step is one of the eight");
            distance += f32::from(self.edges[from][way]);
            from = self.next(from, way, 1);
        }
        distance
    }
}

/// Water when at least half of the 16 terrain cells are, river when two are
/// (`0x0042b050`).
fn wetness(land: &Land, col: usize, row: usize) -> u8 {
    let (mut water, mut river) = (0, 0);
    for y in row * CELL_SIDE..(row + 1) * CELL_SIDE {
        for x in col * CELL_SIDE..(col + 1) * CELL_SIDE {
            let class = land.classes[y * land.cols + x];
            water += usize::from(matches!(class, 1 | 3 | 4 | 5));
            river += usize::from(matches!(class, 2 | 4 | 5));
        }
    }
    u8::from(water >= 8) * WATER + u8::from(river >= 2) * RIVER
}

/// Walks the edge in four steps of one terrain cell between the two middles
/// (`0x0044fb70`). Results are rounded to f32 where the original stores one.
fn distance(land: &Land, (col, row): (usize, usize), way: usize, here: u8, there: u8) -> u16 {
    const DIAGONAL: f64 = 1.414;
    let at = |x: i32, y: i32| y as usize * land.cols + x as usize;
    let dry = |x: i32, y: i32| !matches!(land.classes[at(x, y)], 1 | 4);
    // A cell without a height counts as level with the sea (declared).
    let height = |x: i32, y: i32| {
        let height = land.heights[at(x, y)];
        if height.is_finite() {
            f64::from(height)
        } else {
            0.0
        }
    };
    let (dx, dy) = DIRECTIONS[way];
    let diagonal = way % 2 == 1;
    let mut x = (col * CELL_SIDE + CELL_SIDE / 2) as i32;
    let mut y = (row * CELL_SIDE + CELL_SIDE / 2) as i32;
    let start_dry = dry(x, y);
    let by_sea = 0.09
        * [1.0, 0.8, 0.8 * 0.8][[here, there]
            .iter()
            .filter(|flags| **flags & SHORE != 0)
            .count()];
    let mut sum = 0.0f32;
    for _ in 0..CELL_SIDE {
        let (nx, ny) = (x + dx, y + dy);
        let next_dry = dry(nx, ny);
        let mut rise = height(nx, ny) - height(x, y);
        let mut base = if start_dry || next_dry { 0.4 } else { by_sea };
        if diagonal {
            rise /= DIAGONAL;
            base *= DIAGONAL;
        }
        let mut slope = rise / 15.0;
        if slope < 0.0 {
            slope = -slope / 3.0;
        }
        sum = (f64::from(sum) + base * (slope * slope + 1.2) / 1.2) as f32;
        if next_dry != start_dry {
            sum = (f64::from(sum) + 0.8) as f32;
        }
        (x, y) = (nx, ny);
    }
    let rivers = (here & RIVER != 0, there & RIVER != 0);
    let with_ground = match rivers {
        (true, true) => 0.4,
        (false, false) => 1.12,
        _ if (here | there) & WATER != 0 => 1.0,
        _ => 1.5,
    };
    (f64::from(sum) * with_ground * 336.0).min(65_000.0) as u16
}
