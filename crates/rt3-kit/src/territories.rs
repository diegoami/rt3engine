//! Territories: their records and the per-cell map
//! (`docs/evidence/territories-v1.md`).
//!
//! The collection (`0x32d2` / `0x61a9`) is `gpdTerritoryDB`, read by
//! `RT3.exe 0x00487cc0`. The map is one byte per game cell in the terrain
//! section, read by `0x0044cfb0`: its upper five bits are the territory slot.

use crate::companies::{Counter, CARGO_SLOTS};
use crate::sparse::Spec;

pub const TERRITORY_BLOB_BYTES: usize = 3_537;
pub const TERRITORY_NAME_OFFSET: usize = 4;
pub const TERRITORY_NAME_BYTES: usize = 41;
/// World units per game cell.
const CELL_UNITS: f32 = 92.0;

/// One territory record.
#[derive(Debug, Clone, PartialEq)]
pub struct Territory {
    /// Collection slot, equal to [`Territory::id`]; slot 0 is never used.
    pub slot: usize,
    data: Vec<u8>,
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

impl Territory {
    // The reader fixes the record length, so every offset here is in range.
    fn int(&self, at: usize) -> i32 {
        u32_at(&self.data, at).map_or(0, |value| value as i32)
    }

    fn counter(&self, this_year: usize, prior_years: usize) -> Counter {
        let float = |at| u32_at(&self.data, at).map_or(0.0, f32::from_bits);
        Counter {
            this_year: float(this_year),
            prior_years: float(prior_years),
        }
    }

    /// The whole record.
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.data
    }

    pub fn id(&self) -> i32 {
        self.int(0)
    }

    pub fn name_bytes(&self) -> &[u8] {
        let field = &self.data[TERRITORY_NAME_OFFSET..][..TERRITORY_NAME_BYTES];
        field.split(|&byte| byte == 0).next().unwrap_or_default()
    }

    /// The name, when it is printable ASCII.
    pub fn name(&self) -> Option<&str> {
        let used = self.name_bytes();
        if used.is_empty() || !used.iter().all(|byte| (32..127).contains(byte)) {
            return None;
        }
        std::str::from_utf8(used).ok()
    }

    /// Whether a new company starts without the right to build and run here.
    pub fn restricted(&self) -> bool {
        self.int(0x2d) != 0
    }

    pub fn border_visible(&self) -> bool {
        self.int(0x31) != 0
    }

    /// The territory whose border this one is drawn in: itself while its own
    /// border is visible.
    pub fn border_territory(&self) -> i32 {
        if self.border_visible() {
            self.id()
        } else {
            self.int(0x35)
        }
    }

    /// The access price before the price effects.
    pub fn access_price(&self) -> i32 {
        self.int(0x39)
    }

    /// The price quoted and charged, given the product of the price effects
    /// (1.0 for none): rounded to a thousand (`0x004879f0`).
    pub fn quoted_access_price(&self, effect: f64) -> i64 {
        ((f64::from(self.access_price()) * effect) as i64 + 500) / 1000 * 1000
    }

    /// Dry cells painted with this territory.
    pub fn land_cells(&self) -> i32 {
        self.int(0x3d)
    }

    /// Loads all companies delivered to stations here.
    pub fn loads_to(&self) -> Counter {
        self.counter(0x45, 0x1fd)
    }

    /// Delivered loads of all companies whose train last stopped here.
    pub fn loads_from(&self) -> Counter {
        self.counter(0x49, 0x201)
    }

    /// [`Territory::loads_to`] for one cargo slot.
    pub fn cargo_to(&self, cargo: usize) -> Option<Counter> {
        (cargo < CARGO_SLOTS).then(|| self.counter(0x55 + cargo * 4, 0x20d + cargo * 4))
    }

    /// [`Territory::loads_from`] for one cargo slot.
    pub fn cargo_from(&self, cargo: usize) -> Option<Counter> {
        (cargo < CARGO_SLOTS).then(|| self.counter(0x129 + cargo * 4, 0x2e1 + cargo * 4))
    }

    /// The four territory variables of the event editor.
    pub fn variables(&self) -> [i32; 4] {
        [0x481, 0x485, 0x489, 0x48d].map(|at| self.int(at))
    }
}

/// Reads every territory record of a map or save, unpainted ones included.
pub fn read(bytes: &[u8]) -> Option<Vec<Territory>> {
    crate::formats::meaning(bytes)?;
    let collection = crate::sparse::read(
        bytes,
        Spec {
            outer: 0x32d2,
            inner: 0x61a9,
            end: 0x61aa,
            preamble: None,
            blob_bytes: Some(TERRITORY_BLOB_BYTES),
            trailer_end: Some(0x61ab),
            header2: Some(10),
            header3: Some(20),
        },
    )?;
    Some(
        collection
            .records
            .into_iter()
            .map(|record| Territory {
                slot: record.slot,
                data: record.data,
            })
            .collect(),
    )
}

/// The territory of every game cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerritoryMap {
    pub cols: usize,
    /// Row 0 is the southern edge.
    pub rows: usize,
    /// File offset of the first cell.
    pub offset: usize,
    cells: Vec<u8>,
}

impl TerritoryMap {
    /// The raw byte: the territory slot above three flag bits.
    pub fn cell(&self, col: usize, row: usize) -> Option<u8> {
        if col >= self.cols {
            return None;
        }
        self.cells
            .get(row.checked_mul(self.cols)?.checked_add(col)?)
            .copied()
    }

    pub fn territory(&self, col: usize, row: usize) -> Option<usize> {
        Some(usize::from(self.cell(col, row)? >> 3))
    }

    /// The territory at a world position, such as a city marker's `x`, `z`.
    /// The original truncates `position / 92` (`0x0047f170`).
    pub fn territory_at(&self, x: f32, z: f32) -> Option<usize> {
        if !(x >= 0.0 && z >= 0.0) {
            return None;
        }
        self.territory((x / CELL_UNITS) as usize, (z / CELL_UNITS) as usize)
    }

    /// Whether a territory slot covers any cell.
    pub fn is_painted(&self, territory: usize) -> bool {
        self.cells
            .iter()
            .any(|&cell| usize::from(cell >> 3) == territory)
    }
}

/// Reads the per-cell map, found by the nine size words and the tags around
/// it.
pub fn read_map(bytes: &[u8]) -> Option<TerritoryMap> {
    crate::formats::meaning(bytes)?;
    let mut pair = [0; 8];
    pair[..4].copy_from_slice(&0x2ee3u32.to_le_bytes());
    pair[4..].copy_from_slice(&0x2ef4u32.to_le_bytes());
    bytes
        .windows(pair.len())
        .enumerate()
        .filter(|(_, window)| *window == pair)
        .find_map(|(at, _)| map_after(bytes, at))
}

fn map_after(bytes: &[u8], tag: usize) -> Option<TerritoryMap> {
    const MAX_SIDE: usize = 4096;
    let header = tag.checked_sub(36)?;
    let word = |index: usize| Some(u32_at(bytes, header + index * 4)? as usize);
    let (cols, rows) = (word(4)?, word(5)?);
    if !(1..=MAX_SIDE).contains(&cols)
        || !(1..=MAX_SIDE).contains(&rows)
        || word(6)? != cols * 4
        || word(7)? != rows * 4
    {
        return None;
    }
    // A bit per quarter cell stands between the header and the map.
    let bits = (cols * 4 * rows * 4).div_ceil(8);
    let tags = tag + 8 + bits;
    if u32_at(bytes, tags)? != 0x2ef5 || u32_at(bytes, tags + 4)? != 0x2ef6 {
        return None;
    }
    let offset = tags + 8;
    let end = offset + cols * rows;
    let cells = bytes.get(offset..end)?.to_vec();
    // The next tag follows an array of (cols + 1) x (rows + 1) corner bytes,
    // which the older maps do not store.
    let corners = (cols + 1) * (rows + 1);
    if u32_at(bytes, end)? != 0x2ee4 && u32_at(bytes, end + corners)? != 0x2ee4 {
        return None;
    }
    Some(TerritoryMap {
        cols,
        rows,
        offset,
        cells,
    })
}

/// How the country is painted for the ear: a number for each block of 4 x 4 cells, 0 mild,
/// 1 swamp, 2 jungle, 3 mountains and 4 a desert (`0x0040b920`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Airs {
    pub cols: usize,
    pub rows: usize,
    pub blocks: Vec<u8>,
}

/// Reads them, behind the per-cell map: a tag, a bit per quarter cell, a tag, and four bytes a
/// block, of which it is the last (`0x0044cfb0`).
pub fn read_airs(bytes: &[u8]) -> Option<Airs> {
    let map = read_map(bytes)?;
    let bits = (map.cols * 4 * map.rows * 4).div_ceil(8);
    // Tag, bits and two tags stand between its size and the map.
    let header = map.offset.checked_sub(8 + bits + 8 + 36)?;
    let word = |index: usize| Some(u32_at(bytes, header + index * 4)? as usize);
    let (cols, rows) = (word(2)?, word(3)?);
    if cols != map.cols.div_ceil(4) || rows != map.rows.div_ceil(4) {
        return None;
    }
    let end = map.offset + map.cols * map.rows;
    let corners = (map.cols + 1) * (map.rows + 1);
    let tag = match u32_at(bytes, end)? {
        0x2ee4 => end,
        _ => end + corners,
    };
    let after = tag + 4 + bits;
    if u32_at(bytes, tag)? != 0x2ee4 || u32_at(bytes, after)? != 0x2ee5 {
        return None;
    }
    let start = after + 4;
    let blocks = bytes.get(start..start + 4 * cols * rows)?;
    Some(Airs {
        cols,
        rows,
        blocks: blocks.iter().skip(3).step_by(4).copied().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companies::{self, Finance};
    use std::fs;

    fn push(out: &mut Vec<u8>, words: &[u32]) {
        out.extend(words.iter().flat_map(|word| word.to_le_bytes()));
    }

    /// A 3 x 2 map with the northern row in territory 2.
    fn map_section() -> Vec<u8> {
        let mut out = vec![0; 11];
        push(&mut out, &[1, 1, 1, 1, 3, 2, 12, 8, 0, 0x2ee3, 0x2ef4]);
        out.extend([0xff; 12]); // 12 x 8 quarter cells
        push(&mut out, &[0x2ef5, 0x2ef6]);
        out.extend([8, 8 | 2, 8, 16, 16, 16 | 7]);
        out.extend([0; 12]); // 4 x 3 corners
        push(&mut out, &[0x2ee4]);
        out
    }

    #[test]
    fn reads_the_cell_map_and_drops_the_flag_bits() {
        let bytes = map_section();
        let map = read_map(&bytes).expect("map");
        assert_eq!((map.cols, map.rows), (3, 2));
        assert_eq!(map.territory(1, 0), Some(1));
        assert_eq!(map.cell(1, 0), Some(10));
        assert_eq!(map.territory(2, 1), Some(2));
        assert_eq!(map.territory(3, 0), None);
        assert_eq!(map.territory(0, 2), None);
        assert_eq!(map.territory_at(91.9, 91.9), Some(1));
        assert_eq!(map.territory_at(91.9, 92.0), Some(2));
        assert_eq!(map.territory_at(-1.0, 0.0), None);
        assert_eq!(map.territory_at(f32::NAN, 0.0), None);
        assert!(map.is_painted(2) && !map.is_painted(3));
        for end in 0..bytes.len() {
            assert_eq!(read_map(&bytes[..end]), None, "accepted prefix {end}");
        }
    }

    #[test]
    fn reads_how_the_country_is_painted() {
        let mut bytes = map_section();
        assert_eq!(read_airs(&bytes), None);
        bytes.extend([0; 12]);
        push(&mut bytes, &[0x2ee5]);
        bytes.extend([9, 0, 0, 3]);
        let airs = read_airs(&bytes).expect("airs");
        assert_eq!((airs.cols, airs.rows, airs.blocks), (1, 1, vec![3]));
        assert_eq!(read_airs(&bytes[..bytes.len() - 1]), None);
    }

    #[test]
    fn the_originals_maps_are_painted() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping how the maps are painted");
            return;
        };
        let maps = std::path::Path::new(&home).join("maps");
        let painted = |name: &str| {
            let bytes = fs::read(maps.join(name)).unwrap();
            read_airs(&bytes).expect(name).blocks
        };
        let rhodes = painted("Rhodes Unfinished.gmp");
        assert!((0..=4).all(|air| rhodes.contains(&air)));
        assert!(painted("Italy.gmp").iter().all(|air| *air == 0));
    }

    #[test]
    fn reads_records_by_slot() {
        let mut data = vec![0; TERRITORY_BLOB_BYTES];
        let mut put = |at: usize, value: i32| {
            data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        };
        put(0, 1);
        put(0x2d, 1);
        put(0x35, 4);
        put(0x39, 1_234_567);
        put(0x49, 2f32.to_bits() as i32);
        put(0x201, 3f32.to_bits() as i32);
        data[4..10].copy_from_slice(b"Border");
        let mut bytes = vec![0; 0x3000];
        push(&mut bytes, &[0x32d2, 0x61a9, 0, 6, 10, 20, 3, 1, 0]);
        push(&mut bytes, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        bytes.push(0b1111_1101); // only slot 1 is live
        bytes.extend([0; 6]);
        bytes.extend((TERRITORY_BLOB_BYTES as u16).to_le_bytes());
        bytes.extend(&data);
        push(&mut bytes, &[0x61aa, 0x61ab]);

        let territories = read(&bytes).expect("territories");
        let [border] = territories.as_slice() else {
            panic!("{} records", territories.len());
        };
        assert_eq!((border.slot, border.id()), (1, 1));
        assert_eq!(border.name(), Some("Border"));
        assert!(border.restricted() && !border.border_visible());
        assert_eq!(border.border_territory(), 4);
        assert_eq!(border.quoted_access_price(1.0), 1_235_000);
        assert_eq!(border.quoted_access_price(0.5), 617_000);
        assert_eq!(border.loads_from().lifetime(), 5.0);
        assert_eq!(border.cargo_to(CARGO_SLOTS), None);
        assert_eq!(read(&bytes[..bytes.len() - 1]), None);
    }

    fn install_maps() -> Option<Vec<std::path::PathBuf>> {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed territory check");
            return None;
        };
        let mut paths = Vec::new();
        for dir in ["maps", "Data/Tutorial"] {
            paths.extend(
                fs::read_dir(std::path::Path::new(&home).join(dir))
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
                    .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("gmp")),
            );
        }
        paths.sort();
        Some(paths)
    }

    #[test]
    fn every_shipped_map_has_territories_and_a_cell_map() {
        let Some(paths) = install_maps() else { return };
        assert_eq!(paths.len(), 43);
        let (mut painted, mut restricted) = (0, 0);
        for path in &paths {
            let name = path.display();
            let bytes = fs::read(path).unwrap();
            let map = read_map(&bytes).unwrap_or_else(|| panic!("{name}: no cell map"));
            let territories = read(&bytes).unwrap_or_else(|| panic!("{name}: no records"));
            assert_eq!(territories.len(), 24, "{name}");
            for territory in &territories {
                assert_eq!(territory.id(), territory.slot as i32, "{name}");
                assert!(territory.name().is_some(), "{name}");
                if map.is_painted(territory.slot) {
                    painted += 1;
                    restricted += usize::from(territory.restricted());
                }
            }
            assert!(!map.is_painted(0), "{name}");
            assert!((25..32).all(|slot| !map.is_painted(slot)), "{name}");

            // The stored land count is of the cells the water test calls dry.
            let grid = crate::terrain::read_framed(&bytes).expect("grid");
            assert_eq!(
                (grid.cols - 1, grid.rows - 1),
                (map.cols, map.rows),
                "{name}"
            );
            let state = crate::cellstate::read(&bytes, &grid).expect("cell state");
            let mut land = [0; 32];
            for row in 0..map.rows {
                for col in 0..map.cols {
                    if state.shore_class(row * (grid.cols + 1) + col) == Some(0) {
                        land[map.territory(col, row).unwrap()] += 1;
                    }
                }
            }
            for territory in &territories {
                assert_eq!(territory.land_cells(), land[territory.slot], "{name}");
            }
        }
        assert_eq!((painted, restricted), (272, 128));
    }

    #[test]
    fn texas_tea_puts_the_border_cities_on_their_sides() {
        let Some(paths) = install_maps() else { return };
        let path = paths.iter().find(|p| p.ends_with("Texas Tea.gmp")).unwrap();
        let bytes = fs::read(path).unwrap();
        let map = read_map(&bytes).unwrap();
        let territories = read(&bytes).unwrap();
        let mexico = &territories[1];
        assert_eq!(mexico.name(), Some("Mexico"));
        assert!(mexico.restricted() && !territories[0].restricted());
        assert_eq!(mexico.access_price(), 1_000_000);
        let cities = crate::cities::read(&bytes).unwrap();
        let markers = crate::cities::read_markers(&bytes, &cities).unwrap();
        for (label, expected) in [
            ("Monterrey", 2),
            ("Ciudad Juarea", 2),
            ("McAllen", 1),
            ("El Paso", 1),
            ("Laredo", 1),
        ] {
            let index = cities
                .records
                .iter()
                .position(|city| {
                    let bytes = city.label_bytes().unwrap();
                    bytes.split(|&b| b == 0).next() == Some(label.as_bytes())
                })
                .unwrap_or_else(|| panic!("{label} is not on the map"));
            let [x, _, z] = markers[index].position;
            assert_eq!(map.territory_at(x, z), Some(expected), "{label}");
        }
    }

    /// Access is the company's own byte. It follows the territory's flag at
    /// the founding; two maps changed the flag afterwards.
    #[test]
    fn companies_lack_access_where_the_territory_was_restricted() {
        let Some(paths) = install_maps() else { return };
        let mut refused = 0;
        let mut open_now = std::collections::BTreeMap::new();
        for path in &paths {
            let bytes = fs::read(path).unwrap();
            let companies = companies::read(&bytes).unwrap();
            if companies.records.is_empty() {
                continue;
            }
            // The territories are stored after the companies.
            let territories = read(&bytes[companies.end_offset - 0x3000..]).unwrap();
            for record in companies.records {
                let finance = Finance::read(&record).unwrap();
                for territory in &territories {
                    if finance.territories[territory.slot].access {
                        continue;
                    }
                    refused += 1;
                    if !territory.restricted() {
                        let map = path.file_stem().unwrap().to_str().unwrap();
                        *open_now.entry(map.to_owned()).or_insert(0) += 1;
                    }
                }
            }
        }
        assert_eq!(refused, 163);
        let expected = [("Germany".to_owned(), 8), ("Tutorial_2".to_owned(), 1)];
        assert_eq!(open_now, expected.into());
    }
}
