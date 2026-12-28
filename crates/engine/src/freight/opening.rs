//! The buildings of a new game as the original draws them, draw for draw
//! (`docs/evidence/new-game-openings-v1.md`, #616): `0x004235c0`, `0x00422ee0` and
//! `0x00419860`. Everything is counted in single precision where the original keeps it so.

use std::collections::BTreeSet;
use std::sync::Arc;

use rt3_kit::quarters::{Quarters, QUARTERS};
use rt3_kit::typed::BuildingType;

use super::draws::{OpeningDraws, Original};
use super::settle::{is_open, original_sizes, range, target};
use super::settle::{Builder, Class, Settlement, Town, FITTING};
use super::{Ground, Land, Placed, CELL_SIDE};
use crate::exact::sine_and_cosine;

/// What a quarter of a terrain cell under a building must be, as its type says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Under {
    /// Dry and free, and no street.
    Land,
    /// Water, and free.
    Water,
    /// Free.
    Free,
    /// Nothing is asked and nothing taken.
    Nothing,
}

/// The ground under a building type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Body {
    /// Half its width and depth, in quarters.
    half: [i32; 2],
    /// Sixteenths of a cell, by what they ask for: column, row.
    parts: Vec<(i32, i32, Under)>,
    /// The same in the order in which the original looks at them.
    in_order: Vec<Part>,
    /// It has parts in water, or parts that may be.
    port: bool,
}

/// The kinds of parts in the order of the original's passes (`0x00419b6e`).
const PASSES: [Under; 4] = [Under::Nothing, Under::Land, Under::Water, Under::Free];

/// A part of a [`Body`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Part {
    /// Column and row.
    at: [i32; 2],
    /// Its place in [`PASSES`].
    pass: u8,
    /// By the terrain cell, its quarter and the sixteenth of that. After the last one of a
    /// quarter there is a gap.
    place: i32,
}

impl Body {
    pub fn of(kind: &BuildingType) -> Body {
        let mut parts = Vec::new();
        for (value, under) in [
            (1, Under::Land),
            (2, Under::Water),
            (3, Under::Free),
            (4, Under::Nothing),
        ] {
            let Some(grid) = &kind.grid else { continue };
            for row in 0..grid.rows() / 3 {
                for col in 0..grid.cols() / 3 {
                    let sample = |k: usize| grid.get(row * 3 + k / 3, col * 3 + k % 3);
                    if (0..9).any(|k| sample(k) == Some(value)) {
                        // The original swaps the pairs of rows in each block of four.
                        parts.push((col as i32, (row ^ 2) as i32, under));
                    }
                }
            }
        }
        Body::new(
            [kind.dims.0, kind.dims.1].map(|side| i32::from(side) * 2),
            parts,
        )
    }

    fn new(half: [i32; 2], parts: Vec<(i32, i32, Under)>) -> Body {
        let mut in_order: Vec<Part> = parts
            .iter()
            .map(|&(col, row, under)| {
                let quarter = [row / 16, col / 16, row % 16 / 4, col % 16 / 4];
                let quarter = quarter.into_iter().fold(0, |sum, one| sum * 16 + one);
                Part {
                    at: [col, row],
                    pass: PASSES.iter().position(|one| *one == under).unwrap_or(0) as u8,
                    place: quarter * 32 + row % 4 * 4 + col % 4,
                }
            })
            .collect();
        in_order.sort_by_key(|part| (part.pass, part.place));
        let port = |part: &(i32, i32, Under)| matches!(part.2, Under::Water | Under::Free);
        Body {
            half,
            port: parts.iter().any(port),
            in_order,
            parts,
        }
    }

    /// The quarters it would take where it stands turned by so many radians, with what each
    /// part asks for, as the original counts them (`0x004197e0`): by whole degrees.
    fn parts_at(
        &self,
        at: [f32; 2],
        [sine, cosine]: [f32; 2],
    ) -> impl Iterator<Item = (i32, i32, Under)> + '_ {
        let quarter = self.quarter_at(at, [sine, cosine]);
        self.parts.iter().map(move |&(col, row, under)| {
            let (x, z) = quarter([col, row]);
            (x, z, under)
        })
    }

    /// In which quarter a part comes to lie.
    fn quarter_at(&self, at: [f32; 2], turn: [f32; 2]) -> impl Fn([i32; 2]) -> (i32, i32) {
        let [sine, cosine] = turn.map(f64::from);
        let [half_x, half_z] = self.half.map(f64::from);
        let [x4, z4] = at.map(|at| single(f64::from(at) * 4.0));
        let west = single(f64::from(x4) - half_x);
        let north = single(f64::from(z4) + half_z);
        let middle_x = f64::from(single(half_x + f64::from(west)));
        let middle_z = f64::from(single(f64::from(north) - half_z));
        move |part| {
            let [u, w] = part.map(|at| f64::from(single(f64::from(at) - half_x * 4.0)));
            let x = f64::from(single(u * cosine - w * sine));
            let z = f64::from(single(w * cosine + u * sine));
            ((x / 4.0 + middle_x) as i32, (middle_z - z / 4.0) as i32)
        }
    }

    /// Hands on the quarters under it as the original marks them, each once for a kind of part,
    /// till one is refused. What asks nothing is marked first, and nothing is asked of a
    /// quarter that has it; one marked as land is asked for land each time. Behind a part that
    /// marks a new quarter the next one of its sixteen is passed over.
    fn mark(
        &self,
        at: [f32; 2],
        turn: [f32; 2],
        mut taken: impl FnMut(i32, i32, Under) -> Result<(), Refused>,
    ) -> Result<(), Refused> {
        let quarter = self.quarter_at(at, turn);
        // No part is farther from the middle than across.
        let reach = self.half[0].max(self.half[1]) * 3 / 2 + 3;
        let side = reach * 2 + 1;
        let corner = at.map(|at| (f64::from(at) * 4.0) as i32 - reach);
        let mut marks = vec![0u8; (side * side) as usize];
        let mut passed = None;
        for part in &self.in_order {
            if passed == Some((part.pass, part.place)) {
                continue;
            }
            let (x, z) = quarter(part.at);
            let (col, row) = (x - corner[0], z - corner[1]);
            debug_assert!((0..side).contains(&col) && (0..side).contains(&row));
            let mark = &mut marks[(row * side + col) as usize];
            if *mark >> part.pass & 1 == 1 {
                continue;
            }
            *mark |= 1 << part.pass;
            passed = Some((part.pass, part.place + 1));
            if PASSES[usize::from(part.pass)] != Under::Nothing {
                taken(x, z, PASSES[mark.trailing_zeros() as usize])?;
            }
        }
        Ok(())
    }

    /// The quarters it covers with its body, likewise.
    pub fn turned(&self, at: [f64; 2], turn: f32) -> impl Iterator<Item = (i32, i32)> + '_ {
        let parts = self.parts_at(at.map(single), degree(whole_degrees(turn)));
        let body = parts.filter(|part| part.2 == Under::Land);
        body.map(|(x, z, _)| (x, z))
    }
}

/// A turn that is no less than nothing, by whole circles added to it (`0x004199d0`): some of
/// those that stand on a map have one the other way round.
fn turned_up(mut turn: f32) -> f32 {
    while turn < 0.0 {
        turn = single(f64::from(turn) + CIRCLE);
    }
    turn
}

/// A turn in whole degrees, of a circle.
fn whole_degrees(turn: f32) -> i32 {
    (f64::from(turn) * 180.0 / PI_LONG) as i32 % 360
}

/// The sine and cosine of a whole degree.
fn degree(degree: i32) -> [f32; 2] {
    let angle = f64::from(degree) * (1.0 / 180.0) * PI_SINGLE;
    sine_and_cosine(angle).map(single)
}

/// Which model a drawn building is, by its index, and its turn in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stood {
    pub model: usize,
    pub turn: f32,
    /// What is sown around it, for a farm.
    pub field: Option<Field>,
}

/// The sown cells around a farm, 8 by 8 cells of the terrain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The column and the row of the first of them.
    pub first: [i32; 2],
    /// Row by row from there. The highest bit is the first column.
    pub rows: [u8; 8],
}

impl Field {
    /// The cells that are sown, by column and row.
    pub fn sown(&self) -> impl Iterator<Item = [i32; 2]> + '_ {
        let [x, z] = self.first;
        let rows = self.rows.iter().zip(z..);
        rows.flat_map(move |(row, z)| {
            let sown = (0..FIELD).filter(move |dx| row >> (FIELD - 1 - dx) & 1 == 1);
            sown.map(move |dx| [x + dx, z])
        })
    }
}

/// A building that stands on the map before a new game draws its own.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Standing {
    pub body: Arc<Body>,
    pub crop: bool,
    /// In terrain cells, and the turn in radians.
    pub at: [f32; 2],
    pub turn: f32,
}

/// What the original's drawing needs to know of a map beside [`super::Settlement`].
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Plot {
    /// The heights of the corners of the terrain cells, one more each way than these.
    pub heights: Vec<f32>,
    pub streets: Quarters,
    pub taken: Quarters,
    /// The terrain cells with a bridge, a tunnel or an overpass of a railway that stands, or a
    /// ramp of one.
    pub raised: BTreeSet<(i32, i32)>,
    /// By the index of [`super::Settlement::models`].
    pub bodies: Vec<Arc<Body>>,
    /// What the installation calls each of them, likewise.
    pub names: Vec<String>,
    /// What is planted around each, likewise: empty for all but farms.
    pub crops: Vec<String>,
    pub standing: Vec<Standing>,
}

/// A look at a place is given up, and nothing changes.
struct Refused;

/// The fields a farm may have around it, 8 by 8 cells (`0x005edd30`).
#[rustfmt::skip]
const FIELDS: [[u8; 8]; 12] = [
    [0b1111_1111, 0b1111_1111, 0b1111_1100, 0b1111_0000, 0b1110_0000, 0b1110_0000, 0b1111_0000, 0b1111_1000],
    [0b1111_1111, 0b1111_1111, 0b1111_1111, 0b0000_1111, 0b0000_1111, 0b0000_1111, 0b0000_1111, 0b0000_1111],
    [0b0000_0111, 0b0000_1111, 0b0000_1111, 0b0001_1111, 0b0111_1111, 0b1111_1111, 0b1111_1111, 0b1111_1111],
    [0b1111_0000, 0b1110_0000, 0b1110_0000, 0b1111_1000, 0b1111_1100, 0b1111_1110, 0b1111_1110, 0b1111_1110],
    [0b0000_0000, 0b0000_0000, 0b1110_0111, 0b1110_0111, 0b1111_1111, 0b1111_1111, 0b1111_1111, 0b1111_1111],
    [0b0000_0000, 0b0000_0000, 0b0000_0000, 0b1100_0011, 0b1111_1111, 0b1111_1111, 0b1111_1111, 0b1111_1111],
    [0b1111_1111, 0b1111_1111, 0b1111_1111, 0b1111_1111, 0b1100_0011, 0b0000_0000, 0b0000_0000, 0b0000_0000],
    [0b1111_1111, 0b1111_1111, 0b1111_1111, 0b1110_0111, 0b1110_0111, 0b1110_0111, 0b0000_0000, 0b0000_0000],
    [0b0111_1100, 0b1111_1110, 0b1111_1111, 0b0000_1111, 0b1100_0111, 0b1100_0111, 0b0111_1110, 0b0011_1100],
    [0b0011_1100, 0b0111_1110, 0b1111_1100, 0b1111_0000, 0b1110_0000, 0b1110_0000, 0b0111_0000, 0b0011_1000],
    [0b0000_0000, 0b0111_1000, 0b0111_1000, 0b0110_0000, 0b0110_0000, 0b0110_0000, 0b0110_0000, 0b0110_0000],
    [0b0000_0000, 0b0111_1100, 0b0111_1110, 0b0110_0110, 0b0110_0110, 0b0000_0110, 0b0000_0000, 0b0000_0000],
];
/// Cells along the side of the ground a field takes.
const FIELD: i32 = 8;
/// Of them, those before the farm's own first.
const FIELD_BEFORE: i32 = 3;
/// The most a field may rise and fall while towns are built.
const FIELD_SLOPE: f32 = 150.0;
/// How far a corner under a building may be from the level of those already made even, in a
/// region and in a town.
const UNEVEN: [f32; 2] = [40.0, 4.0];
/// Places tried for one building, and for one at a shore.
const PLACES: [i32; 2] = [35, 700];
/// Looks of a kind tried for one building. The thirteenth draws from a number of its own.
const LOOKS: usize = 15;
const FIXED_LOOK: (usize, u32) = (13, 0xa7);
/// Coarse cells drawn for one place in a region before the building is given up.
const CELLS_DRAWN: usize = 120;

/// Pi as the original writes it for degrees, and in single precision elsewhere.
#[allow(clippy::approx_constant)]
const PI_LONG: f64 = 3.14159265359;
#[allow(clippy::approx_constant)]
const CIRCLE: f64 = 6.28318530718;
const PI_SINGLE: f64 = std::f32::consts::PI as f64;
const TURN_SINGLE: f64 = std::f32::consts::TAU as f64;

/// Kept in single precision.
fn single(value: f64) -> f32 {
    value as f32
}

/// The ground while buildings go up.
struct Site<'a> {
    /// Of the opening's rules.
    version: u32,
    land: &'a Land,
    ground: &'a Ground,
    owners: &'a [u16],
    streets: Quarters,
    taken: Quarters,
    /// Those of the buildings alone, by which the ground is made even (`0x00414d44`): track that
    /// stands is not among them. The first version took all that is taken.
    built: Quarters,
    raised: &'a BTreeSet<(i32, i32)>,
    /// Terrain cells under a farm's field.
    fields: Vec<bool>,
    heights: Vec<f32>,
    /// Corners that were made even.
    even: Vec<bool>,
    /// The sine and cosine of each whole degree.
    circle: Vec<[f32; 2]>,
}

/// A building at a place it is tried at.
struct Try<'a> {
    body: &'a Body,
    crop: bool,
    at: [f32; 2],
    turn: f32,
    /// The town it is for; `None` for one that stands on the map, which asks nothing.
    town: Option<&'a Town>,
}

/// Terrain cells from and to, both included.
#[derive(Clone, Copy)]
struct Span {
    x: [i32; 2],
    z: [i32; 2],
}

impl Span {
    fn cells(self) -> impl Iterator<Item = (i32, i32)> {
        let [from, to] = self.x;
        (self.z[0]..=self.z[1]).flat_map(move |z| (from..=to).map(move |x| (x, z)))
    }
}

impl Site<'_> {
    fn side(&self) -> [i32; 2] {
        [self.land.cols as i32, self.land.rows as i32]
    }

    fn class(&self, x: i32, z: i32) -> Option<u8> {
        let [cols, rows] = self.side();
        let on = x >= 0 && z >= 0 && x < cols && z < rows;
        on.then(|| self.land.classes[(z * cols + x) as usize])
    }

    fn is_water(&self, x: i32, z: i32) -> bool {
        matches!(self.class(x, z), Some(1 | 3 | 4 | 5))
    }

    /// Neither the cell nor one beside it is of a shore (`0x004499c0`).
    fn is_dry(&self, x: i32, z: i32) -> bool {
        let mut around = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (x + dx, z + dz)));
        around.all(|(x, z)| self.class(x, z).unwrap_or(0) == 0)
    }

    /// Whether a coarse cell has both water and land among those around it, as that of a port
    /// must (`0x0041a740`).
    fn is_shore(&self, cell: usize) -> bool {
        let around = || self.ground.ways(cell, 1);
        let water = |way| self.ground.is_water(self.ground.next(cell, way, 1));
        around().any(water) && !around().all(water)
    }

    fn corner(&self, x: i32, z: i32) -> usize {
        z as usize * (self.land.cols + 1) + x as usize
    }

    fn cell(&self, x: i32, z: i32) -> usize {
        z as usize * self.land.cols + x as usize
    }

    /// Whether a quarter is on the map and what a part of a building asks of it.
    fn allows(&self, one: &Try, x: i32, z: i32, under: Under) -> Result<(), Refused> {
        let [cols, rows] = self.side().map(|side| side * QUARTERS as i32);
        if x < 0 || z < 0 || x >= cols || z >= rows {
            return Err(Refused);
        }
        if one.town.is_none() {
            return Ok(());
        }
        let (cell_x, cell_z) = (x / 4, z / 4);
        let free = !self.taken.at(x, z);
        let good = match under {
            Under::Land => {
                let dry = match one.body.port {
                    true => !self.is_water(cell_x, cell_z),
                    false => self.is_dry(cell_x, cell_z),
                };
                free && dry && !self.streets.at(x, z)
            }
            Under::Water => free && self.is_water(cell_x, cell_z),
            Under::Free => free,
            Under::Nothing => true,
        };
        good.then_some(()).ok_or(Refused)
    }

    /// The quarters a building would take, or why it cannot be there.
    fn under(&self, one: &Try) -> Result<Vec<(i32, i32, Under)>, Refused> {
        let turn = match self.version {
            // It was taken for the same turn the right way round.
            1 => one.turn.abs(),
            _ => turned_up(one.turn),
        };
        let circle = self.circle[whole_degrees(turn) as usize];
        let mut quarters = Vec::new();
        let mut look = |x, z, under| {
            self.allows(one, x, z, under)?;
            quarters.push((x, z, under));
            Ok(())
        };
        match self.version {
            1 => {
                let mut parts = one.body.parts_at(one.at, circle);
                parts.try_for_each(|(x, z, under)| look(x, z, under))?;
            }
            _ => one.body.mark(one.at, circle, look)?,
        }
        if quarters.is_empty() {
            return Err(Refused);
        }
        Ok(quarters)
    }

    /// Whether a field of a shape fits a farm whose ground begins at a cell.
    fn has_room(&self, x: i32, z: i32, shape: usize) -> bool {
        let [cols, rows] = self.side();
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for (dz, row) in FIELDS[shape].iter().enumerate() {
            for dx in 0..FIELD {
                let (x, z) = (x + dx - FIELD_BEFORE, z + dz as i32 - FIELD_BEFORE);
                if x < 0 || z < 0 || x >= cols - 1 || z >= rows - 1 {
                    return false;
                }
                let sown = row >> (FIELD - 1 - dx) & 1 == 1;
                if sown
                    && (self.taken.at(x * 4, z * 4)
                        || !self.is_dry(x, z)
                        || self.fields[self.cell(x, z)])
                {
                    return false;
                }
                let height = self.heights[self.corner(x, z)];
                (low, high) = (low.min(height), high.max(height));
            }
        }
        high - low <= FIELD_SLOPE
    }

    /// Puts a building down where it can stand (`0x00419860`) and makes the ground even. Says
    /// what is sown around it.
    fn put(&mut self, one: &Try, draws: &mut Original) -> Result<Option<Field>, Refused> {
        let quarters = self.under(one)?;
        let [cols, rows] = self.side();
        let bounds = |of: fn(&(i32, i32, Under)) -> i32, most: i32| {
            let cells = quarters.iter().map(|quarter| of(quarter) / 4);
            let (low, high) = cells.fold((i32::MAX, i32::MIN), |(low, high), cell| {
                (low.min(cell), high.max(cell))
            });
            [low, (high + 1).min(most)]
        };
        let mut span = Span {
            x: bounds(|quarter| quarter.0, cols),
            z: bounds(|quarter| quarter.1, rows),
        };
        if self.version > 1 && one.town.is_some() {
            // A cell more before it and after (`0x004166dd`, `0x00494240`).
            let near = |of: [i32; 2]| of[0] - 1..=of[1] + 1;
            let mut near_by = near(span.z).flat_map(|z| near(span.x).map(move |x| (x, z)));
            if !self.raised.is_empty() && near_by.any(|cell| self.raised.contains(&cell)) {
                return Err(Refused);
            }
        }
        let in_town = one.town.is_some_and(|town| !town.region);
        if in_town && !one.crop {
            let mut on_map = span.cells().filter(|(x, z)| *x < cols && *z < rows);
            if on_map.any(|(x, z)| self.fields[self.cell(x, z)]) {
                return Err(Refused);
            }
        }
        let mut shape = None;
        if one.crop {
            let (x, z) = (span.x[0], span.z[0]);
            let drawn = draws.between(0, FIELDS.len() as i32 - 1) as usize;
            let mut shapes = std::iter::once(drawn).chain(0..FIELDS.len());
            let fits = shapes.find(|shape| self.has_room(x, z, *shape));
            shape = Some(fits.ok_or(Refused)?);
            span = Span {
                x: [x - FIELD_BEFORE, x - FIELD_BEFORE + FIELD],
                z: [z - FIELD_BEFORE, z - FIELD_BEFORE + FIELD],
            };
        }
        let inside = |ends: [i32; 2], side: i32| ends.iter().all(|end| *end > 0 && *end < side - 1);
        if !inside(span.x, cols) || !inside(span.z, rows) {
            return Err(Refused);
        }

        let (mut sum, mut count) = (0.0f32, 0);
        for (x, z) in span.cells() {
            let corner = self.corner(x, z);
            if self.even[corner] {
                sum += self.heights[corner];
                count += 1;
            }
        }
        let mut level = (count > 0).then_some(sum / count as f32);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for (x, z) in span.cells() {
            let corner = self.corner(x, z);
            let height = self.heights[corner];
            // In a town only the corners that were made even are asked.
            if one.town.is_some_and(|town| town.region) || (in_town && self.even[corner]) {
                let level = *level.get_or_insert(height);
                if !one.body.port && (height - level).abs() > UNEVEN[usize::from(in_town)] {
                    return Err(Refused);
                }
            }
            (low, high) = (low.min(height), high.max(height));
        }
        if let Some(town) = one.town {
            let cell = self
                .ground
                .cell_at(f64::from(one.at[0] as i32), f64::from(one.at[1] as i32));
            if cell.and_then(|cell| self.owners.get(cell)) != Some(&town.id) {
                return Err(Refused);
            }
            if self.version > 1 && one.body.port && !cell.is_some_and(|cell| self.is_shore(cell)) {
                return Err(Refused);
            }
        }

        for &(x, z, under) in &quarters {
            if under != Under::Nothing || one.town.is_none() {
                self.taken.set(x, z);
                self.built.set(x, z);
            }
        }
        let field = shape.map(|shape| Field {
            first: [span.x[0], span.z[0]],
            rows: FIELDS[shape],
        });
        for [x, z] in field.iter().flat_map(Field::sown) {
            let cell = self.cell(x, z);
            self.fields[cell] = true;
        }
        if one.crop && !one.body.port {
            self.even_a_field(span);
        } else if !one.body.port {
            self.make_even(span, level.unwrap_or((low + high) * 0.5));
        }
        for (x, z) in span.cells() {
            let corner = self.corner(x, z);
            self.even[corner] = true;
        }
        Ok(field)
    }

    /// The cells under a farm get the height of its middle (`0x004159e0`).
    fn even_a_field(&mut self, span: Span) {
        let middle = |[from, to]: [i32; 2]| (from + to) >> 1;
        let level = self.heights[self.corner(middle(span.x), middle(span.z))];
        for (x, z) in span.cells() {
            let taken = (0..4).any(|dz| (0..4).any(|dx| self.built.at(x * 4 + dx, z * 4 + dz)));
            if taken && !self.even[self.corner(x, z)] {
                for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let corner = self.corner(x + dx, z + dz);
                    self.heights[corner] = level;
                }
            }
        }
    }

    /// Corners under a building come to its level, and those beside it nearer to it
    /// (`0x004159e0`).
    fn make_even(&mut self, span: Span, level: f32) {
        for (x, z) in span.cells() {
            let mut near: Option<f32> = None;
            for (dx, dz) in (-4..4).flat_map(|dz| (-4..4).map(move |dx| (dx, dz))) {
                let (at_x, at_z) = (x * 4 + dx, z * 4 + dz);
                if at_x > 0 && at_z > 0 && self.built.at(at_x, at_z) {
                    let [dx, dz] = [dx, dz].map(|by| f64::from(by) + 0.5);
                    let away = f64::from(single((dx * dx + dz * dz).sqrt())) / 4.0;
                    if near.is_none_or(|near| f64::from(near) > away) {
                        near = Some(single(away));
                    }
                }
            }
            let Some(near) = near.map(f64::from) else {
                continue;
            };
            let near = if near <= 0.1875 { 0.0 } else { near };
            let give = |most: f64| match near < 0.01 {
                true => 0.0,
                false => single(1.0 / (1.0 - near.min(0.95)) * most * 1.1),
            };
            let corner = self.corner(x, z);
            let height = self.heights[corner];
            self.heights[corner] = match height > level {
                true => height.min(give(10.0) + level),
                false => height.max(level - give(18.0)),
            };
        }
    }
}

/// The streets of a town: a cross of four arms from its marker, with a square at each end
/// and two strips beside the middle (`0x0041fb00`).
fn lay_streets(town: &Town, streets: &mut Quarters) {
    const ACROSS: [i32; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
    const DOWN: [i32; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];
    let [x, z] = [town.x, town.z].map(|at| (at * QUARTERS as f64) as i32);
    let turn = (x + z) & 3;
    for step in 0..=42 {
        let wider = match step {
            31.. => 6,
            29.. => 4,
            27.. => 2,
            25.. => 1,
            _ => 0,
        };
        for way in [0, 2, 4, 6] {
            let side = (way + 2) & 7;
            let (mut before, mut after) = (wider, wider + 2);
            // By the turn, one side is a quarter wider.
            let later = match turn {
                0 => side == 0 || side == 6,
                1 => side == 4 || side == 6,
                2 => side == 2 || side == 4,
                _ => side == 0 || side == 2,
            };
            if later {
                after += 1;
            } else {
                before += 1;
            }
            let (x, z) = (x + ACROSS[way] * step, z + DOWN[way] * step);
            for aside in -before - 1..after {
                streets.set(x + ACROSS[side] * aside, z + DOWN[side] * aside);
            }
        }
    }
    for along in -1..12 {
        for aside in 1..=6 {
            for (across, down) in [(along, aside), (aside, along)] {
                let across = if turn >= 2 { -across } else { across };
                let down = if turn == 1 || turn == 2 { -down } else { down };
                streets.set(x + across, z + down);
            }
        }
    }
}

/// Draws the sizes of all towns and then the buildings of all towns and regions in their
/// order, and returns `standing` with them added.
pub(super) fn raise(
    plot: &Plot,
    land: &Land,
    ground: &Ground,
    rules: &Settlement,
    standing: Vec<Placed>,
    drawn: OpeningDraws,
) -> (Vec<Placed>, Vec<Stood>) {
    let mut rng = Original {
        state: drawn.number,
    };
    let sizes = original_sizes(rules, drawn.version, &mut rng);
    let mut builder = Builder {
        land,
        ground,
        rules,
        rng,
        placed: standing,
        year: rules.year,
        looks: LOOKS,
        shore_tries: PLACES[1],
        clear: None,
    };
    let mut site = Site {
        version: drawn.version,
        land,
        ground,
        owners: &rules.owners,
        streets: plot.streets.clone(),
        taken: plot.taken.clone(),
        built: match drawn.version {
            1 => plot.taken.clone(),
            _ => Quarters::none(plot.taken.cols, plot.taken.rows),
        },
        raised: &plot.raised,
        fields: vec![false; land.cols * land.rows],
        heights: plot.heights.clone(),
        even: vec![false; plot.heights.len()],
        circle: (0..360).map(degree).collect(),
    };
    for town in rules.towns.iter().filter(|town| !town.region) {
        lay_streets(town, &mut site.streets);
    }
    for one in &plot.standing {
        // The field of a farm that stands is not known; its draw is none of the game's.
        let mut aside = Original {
            state: drawn.number,
        };
        let one = Try {
            body: &one.body,
            crop: one.crop,
            at: one.at,
            turn: one.turn,
            town: None,
        };
        // One at the very edge takes no ground.
        let _ = site.put(&one, &mut aside);
    }
    let mut stood = Vec::new();
    for (town, size) in rules.towns.iter().zip(sizes) {
        build_up((&mut builder, &mut stood), &mut site, plot, town, size);
    }
    (builder.placed, stood)
}

fn build_up(
    (builder, stood): (&mut Builder<'_, Original>, &mut Vec<Stood>),
    site: &mut Site,
    plot: &Plot,
    town: &Town,
    size: f64,
) {
    let (rules, ground) = (builder.rules, builder.ground);
    let open: Vec<usize> = (0..ground.cells())
        .filter(|cell| rules.owners.get(*cell) == Some(&town.id))
        .filter(|cell| is_open(builder.land, ground, *cell))
        .collect();
    if town.region && open.is_empty() {
        return;
    }
    let ends = |of: &dyn Fn(usize) -> usize| {
        let all = open.iter().map(|cell| of(*cell) as i32);
        let low = all.clone().min().unwrap_or(0);
        [low, all.max().unwrap_or(0)]
    };
    let span = Span {
        x: ends(&|cell| cell % ground.cols),
        z: ends(&|cell| cell / ground.cols),
    };
    for class in [Class::Industry, Class::Municipal, Class::House] {
        let of_class = |b: &&Placed| b.town == town.id && rules.traits[b.kind].class == class;
        let standing = builder.placed.iter().filter(of_class);
        let standing: u32 = standing.map(|b| b.size).sum();
        let cells = open.len();
        let wanted = target(town, size, cells, class, rules.economy, rules.density);
        let lack = single(f64::from(single(wanted)) - f64::from(standing));
        let mut left = lack.max(0.0) as i64;
        while left > 0 {
            let Some(kind) = builder.choose(town, size, class) else {
                break;
            };
            let house = class == Class::House;
            let built = place(builder, site, plot, (town, size, span), (kind, house));
            stood.extend(built);
            let size = built.map_or(0, |one| rules.models[one.model].size);
            left -= i64::from(size).max(1);
        }
    }
}

/// Puts one of a kind's models down and returns how it stands, or `None` when no place was found
/// (`0x00422ee0`).
fn place(
    builder: &mut Builder<'_, Original>,
    site: &mut Site,
    plot: &Plot,
    (town, size, span): (&Town, f64, Span),
    (kind, house): (usize, bool),
) -> Option<Stood> {
    let rules = builder.rules;
    let has = |styles: u32| town.style > 31 || styles >> town.style & 1 == 1;
    let models: Vec<usize> = (0..rules.models.len())
        .filter(|&at| rules.models[at].kind == kind && has(rules.models[at].styles))
        .collect();
    if models.is_empty() {
        return None;
    }
    let fitting = f64::from(single(FITTING[range(size)][usize::from(house)]));
    let places = PLACES[usize::from(rules.traits[kind].at_shore)];
    let draws = &mut builder.rng;
    for look in 1..=LOOKS {
        let suited = |draws: &mut Original| {
            let mut tries = 0;
            loop {
                tries += 1;
                let model = models[draws.between(0, models.len() as i32 - 1) as usize];
                let suits = suits(
                    rules.models[model].size,
                    fitting,
                    (town.region, house),
                    tries,
                    draws,
                );
                if suits || tries >= 30 {
                    return model;
                }
            }
        };
        let model = match look == FIXED_LOOK.0 {
            true => suited(&mut Original {
                state: FIXED_LOOK.1,
            }),
            false => suited(draws),
        };
        let crop = rules.models[model].outside;
        let base = single(f64::from(draws.between(0, 3)) / 4.0 * TURN_SINGLE);
        for attempt in 1..=places {
            let at = match town.region {
                true => in_region(site, town, span, draws)?,
                false if crop => outside_town(town, draws),
                false => in_town(town, attempt, draws),
            };
            let turn = match attempt {
                ..=25 => single(f64::from(attempt) * PI_SINGLE * 0.5 + f64::from(base)),
                _ => single(f64::from(draws.between(0, 999)) / 1000.0 * TURN_SINGLE),
            };
            let one = Try {
                body: &plot.bodies[model],
                crop,
                at,
                turn,
                town: Some(town),
            };
            if let Ok(field) = site.put(&one, draws) {
                let size = rules.models[model].size;
                builder.placed.push(Placed {
                    kind,
                    x: f64::from(at[0]),
                    z: f64::from(at[1]),
                    size,
                    town: town.id,
                });
                return Some(Stood { model, turn, field });
            }
        }
    }
    None
}

/// Whether a model of a size suits a town that wants another.
fn suits(
    size: u32,
    fitting: f64,
    (region, house): (bool, bool),
    tries: i32,
    draws: &mut Original,
) -> bool {
    if region && tries < 10 {
        return size == 1;
    }
    let off = f64::from(single((f64::from(size) - fitting).abs()));
    if house {
        let chance = single((3.0 - off) / off * 100.0);
        return off < 1.5 || (chance > 0.0 && (draws.between(0, 100) as f32) < chance);
    }
    let chance = (100.0 - off * 50.0) as i32;
    let chance = if tries > 20 { chance.max(20) } else { chance };
    draws.between(0, 100) < chance
}

/// Somewhere in a coarse cell of a region, or `None` when none of its own was drawn.
fn in_region(site: &Site, town: &Town, span: Span, draws: &mut Original) -> Option<[f32; 2]> {
    let mut cell = None;
    for _ in 0..CELLS_DRAWN {
        let x = draws.between(span.x[0], span.x[1]);
        let z = draws.between(span.z[0], span.z[1]);
        if site.owners[z as usize * site.ground.cols + x as usize] == town.id {
            cell = Some([x, z]);
            break;
        }
    }
    let side = CELL_SIDE as i32;
    let mut inside =
        |cell: i32| single(f64::from(draws.between(0, 39)) / 10.0 + f64::from(cell * side));
    let [x, z] = cell?;
    Some([inside(x), inside(z)])
}

/// On the ring around a town where its farms with fields stand.
fn outside_town(town: &Town, draws: &mut Original) -> [f32; 2] {
    let reach = f64::from(single(town.reach));
    let away = draws.between((reach * 4.0) as i32, (reach * 9.5) as i32);
    let away = f64::from(single(f64::from(away) / 10.0));
    let angle = f64::from(draws.between(0, 1000)) / 1000.0 * TURN_SINGLE;
    let [sine, cosine] = sine_and_cosine(f64::from(single(angle)));
    [single(sine * away + town.x), single(cosine * away + town.z)]
}

/// Close to a town's marker at first, and wider with each attempt.
fn in_town(town: &Town, attempt: i32, draws: &mut Original) -> [f32; 2] {
    let mut reach = f64::from(single(town.reach));
    if attempt < 20 {
        reach = f64::from(single(f64::from(attempt + 2) / 22.0 * reach));
    }
    let [least, most] = [reach * -10.0, reach * 10.0].map(|end| end as i32);
    [town.x, town.z].map(|at| single(f64::from(draws.between(least, most)) / 10.0 + at))
}

#[cfg(test)]
mod tests {
    use super::super::settle::{Model, Trait};
    use super::*;

    const SIDE: usize = 64;

    /// One town in the middle of flat land, which builds houses of one cell.
    fn town(streets: Quarters) -> (Land, Ground, Settlement, Plot) {
        let land = Land {
            cols: SIDE,
            rows: SIDE,
            heights: vec![10.0; SIDE * SIDE],
            classes: vec![0; SIDE * SIDE],
        };
        let ground = Ground::new(&land).unwrap();
        let rules = Settlement {
            towns: vec![Town {
                id: 1,
                name: "Middle".to_owned(),
                region: false,
                x: 32.0,
                z: 32.0,
                reach: 14.0,
                size: 100.0,
                style: 0,
                industries: Vec::new(),
            }],
            owners: vec![1; ground.cells()],
            traits: vec![Trait {
                class: Class::House,
                at_shore: false,
                first_year: 1800,
                allowed: true,
                most: 99,
                weights: [0; 5],
            }],
            models: vec![Model {
                kind: 0,
                size: 2,
                styles: 1,
                outside: false,
            }],
            economy: 2,
            density: 1.0,
            year: 1830,
            campaign: false,
        };
        let middle = 48 - 8..48 + 8;
        let parts = middle
            .clone()
            .flat_map(|row| middle.clone().map(move |col| (col, row)));
        let parts = parts.map(|(col, row)| (col, row, Under::Land));
        let body = Body::new([12, 12], parts.collect());
        let plot = Plot {
            heights: vec![10.0; (SIDE + 1) * (SIDE + 1)],
            streets,
            taken: Quarters::none(SIDE * QUARTERS, SIDE * QUARTERS),
            raised: BTreeSet::new(),
            bodies: vec![Arc::new(body)],
            names: Vec::new(),
            crops: vec![String::new()],
            standing: Vec::new(),
        };
        (land, ground, rules, plot)
    }

    /// A quarter that a part marks which asks nothing is asked for nothing else, one that has
    /// land is asked for land even where water is marked, and the part behind one that marked a
    /// quarter is passed over.
    #[test]
    fn a_quarter_is_marked_once_for_each_kind_of_part() {
        let marked = |parts: &[(i32, i32, Under)]| {
            let body = Body::new([2, 2], parts.to_vec());
            let mut marked = Vec::new();
            let took = body.mark([10.0, 10.0], degree(0), |x, z, under| {
                marked.push((x, z, under));
                Ok(())
            });
            assert!(took.is_ok());
            marked
        };
        let [land, water, nothing] = [Under::Land, Under::Water, Under::Nothing];
        let of =
            |one: &[(i32, i32, Under)]| marked(one).iter().map(|one| one.2).collect::<Vec<_>>();
        assert_eq!(of(&[(0, 0, land)]), [land]);
        assert_eq!(of(&[(0, 0, land), (2, 0, nothing)]), [nothing]);
        assert_eq!(of(&[(0, 0, water), (2, 0, land)]), [land, land]);
        // All in one quarter but turned a little, the last part lies in the next one.
        let body = Body::new([2, 2], vec![(2, 0, land), (3, 0, land)]);
        let count = |turn| {
            let mut count = 0;
            let done = body.mark([10.0, 10.0], degree(turn), |_, _, _| {
                count += 1;
                Ok(())
            });
            assert!(done.is_ok());
            count
        };
        let quarters = |turn| {
            let parts = body.parts_at([10.0, 10.0], degree(turn));
            parts
                .map(|one| (one.0, one.1))
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        };
        assert!((0..360).any(|turn| quarters(turn) == 2));
        assert!((0..360).all(|turn| count(turn) == 1));
    }

    /// Each stands as it is said to: no two on the same quarter, by which each was placed.
    #[test]
    fn what_was_drawn_covers_what_it_was_placed_on() {
        let (land, ground, rules, plot) = town(Quarters::none(SIDE * QUARTERS, SIDE * QUARTERS));
        for number in 100..120 {
            let drawn = OpeningDraws::of(1 + number % 2, Some(number), 0).unwrap();
            let (all, stood) = raise(&plot, &land, &ground, &rules, Vec::new(), drawn);
            assert_eq!(all.len(), stood.len());
            assert!(!all.is_empty());
            let mut taken = std::collections::BTreeSet::new();
            for (one, stood) in all.iter().zip(&stood) {
                assert_eq!(rules.models[stood.model].kind, one.kind);
                assert_eq!(rules.models[stood.model].size, one.size);
                let body = plot.bodies[stood.model].turned([one.x, one.z], stood.turn);
                let quarters: std::collections::BTreeSet<_> = body.collect();
                assert!(quarters.iter().all(|quarter| taken.insert(*quarter)));
            }
        }
    }

    fn raised(streets: Quarters, number: u32) -> Vec<Placed> {
        let (land, ground, rules, plot) = town(streets);
        let drawn = OpeningDraws::of(1, Some(number), 0).unwrap();
        raise(&plot, &land, &ground, &rules, Vec::new(), drawn).0
    }

    #[test]
    fn houses_stand_apart_and_beside_the_streets() {
        let none = || Quarters::none(SIDE * QUARTERS, SIDE * QUARTERS);
        let houses = raised(none(), 314);
        assert!(houses.len() >= 7, "{}", houses.len());
        assert_eq!(houses, raised(none(), 314));
        assert_ne!(houses, raised(none(), 315));
        let mut crossed = none();
        let (_, _, rules, _) = town(none());
        lay_streets(&rules.towns[0], &mut crossed);
        for (at, house) in houses.iter().enumerate() {
            let [x, z] = [house.x, house.z].map(|at| (at * 4.0) as i32);
            assert!(!crossed.at(x, z), "on a street: {house:?}");
            for other in &houses[at + 1..] {
                let away = (house.x - other.x).hypot(house.z - other.z);
                assert!(away > 0.7, "{house:?} on {other:?}");
            }
        }
        // Where the map has streets everywhere there is no room.
        let mut all = none();
        for z in 0..(SIDE * QUARTERS) as i32 {
            for x in 0..(SIDE * QUARTERS) as i32 {
                all.set(x, z);
            }
        }
        assert!(raised(all, 314).is_empty());
    }
}
