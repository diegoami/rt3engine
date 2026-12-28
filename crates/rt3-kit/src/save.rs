//! Original `.gmc`/`.gms` save-game structural inventory (milestone 4).

use crate::buildings::BuildingCollection;
use crate::cities::CityCollection;
use crate::companies::CompanyCollection;
use crate::events::EventCollection;
use crate::formats::{self, File, Reading, V9701, V9801, V9901};
use crate::map::GmpMap;
use crate::players::PlayerCollection;
use crate::profile::Rules;
use crate::rail;
use crate::sparse::SparseBlobCollection;
use crate::terrain::{read_framed, HeightGrid};
use crate::tiles::TileSections;

const SOURCE_MAP_OFFSET: usize = 0x73d0;
const SOURCE_MAP_REGION_LEN: usize = 0x7403 - SOURCE_MAP_OFFSET;

pub struct SaveGame {
    pub file_bytes: usize,
    pub sha256: [u8; 32],
    pub source_map: String,
    pub terrain: HeightGrid,
    pub tiles: TileSections,
    pub cities: CityCollection,
    pub buildings: BuildingCollection,
    pub companies: CompanyCollection,
    pub players: PlayerCollection,
    pub events: EventCollection,
    pub stations: crate::fixed::FixedBlobCollection,
    pub cars: SparseBlobCollection,
    pub trains: crate::fixed::FixedBlobCollection,
    pub track: SparseBlobCollection,
    pub track_lines: crate::fixed::FixedBlobCollection,
}

impl SaveGame {
    pub fn sha256_hex(&self) -> String {
        self.sha256.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// The tag before the settings of a save's game, and where they have the map's name.
const SETTINGS: u32 = 0x3714;
const NAME_IN_SETTINGS: usize = 17;

/// Where a save of version 9901 has the source map's name: in the block of
/// 264 bytes behind the tag that follows the scenario's list of building types
/// (`0x00443f1a`). The list is longer there than 1.05's, and grows with the
/// catalogue. In most saves of version 9701 the place is [`SOURCE_MAP_OFFSET`].
fn source_map_offset(bytes: &[u8]) -> Option<usize> {
    let (_, end) = crate::trade::industry_list(bytes)?;
    // The list's own end tag, which `industry_list` has checked, is before it.
    let tag = bytes.get(end + 4..end + 8)?;
    (tag == SETTINGS.to_le_bytes()).then_some(end + 8 + NAME_IN_SETTINGS)
}

/// The same of any version. In a save of 9701 the name is at [`SOURCE_MAP_OFFSET`] at the
/// latest: *Italy* and other maps have a shorter list, and none a longer one. So a save of 9901
/// that calls itself 9701 has no name of a map where it is looked for.
fn map_name_at(bytes: &[u8]) -> Option<usize> {
    let after_the_list = source_map_offset(bytes);
    if GmpMap::peek_version(bytes)? == V9901 {
        return after_the_list;
    }
    let earlier = after_the_list.filter(|at| *at <= SOURCE_MAP_OFFSET);
    Some(earlier.unwrap_or(SOURCE_MAP_OFFSET))
}

/// How many bytes of a save [`heading`] needs.
pub const HEADING_BYTES: usize = 64 * 1024;

/// What the first part of a save says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub version: u32,
    /// The map's file.
    pub source_map: String,
    pub date: crate::calendar::Date,
}

/// Reads the version, the map and the date from the beginning of a save, to list it. That it
/// has them does not say that the rest reads.
pub fn heading(bytes: &[u8]) -> Option<Heading> {
    let version = GmpMap::peek_version(bytes)?;
    let name = match version {
        V9701 | V9801 | V9901 => map_name_at(bytes)?,
        _ => return None,
    };
    Some(Heading {
        version,
        source_map: source_map_name(bytes, name)?,
        date: crate::calendar::read(bytes)?.current,
    })
}

/// The level of difficulty a save's game is played on, 0 (*Easy*) to 3 (*Expert*): a byte of
/// its settings (`+0x7d`, `0x0041be5f`), whose tag stands before them as the map's name
/// stands in them. `None` where they do not read.
pub fn level(bytes: &[u8]) -> Option<u8> {
    let level = *settings(bytes)?.get(0x7d)?;
    (level <= 3).then_some(level)
}

/// Whether a save's game is a sandbox, in which no event of the map is ever looked at
/// (settings `+0x82`, `0x00432f40`). `None` where the settings do not read.
pub fn sandbox(bytes: &[u8]) -> Option<bool> {
    Some(*settings(bytes)?.get(0x82)? != 0)
}

/// The settings of a save's game, from behind their tag on.
fn settings(bytes: &[u8]) -> Option<&[u8]> {
    let name = match GmpMap::peek_version(bytes)? {
        V9701 | V9801 | V9901 => map_name_at(bytes)?,
        _ => source_map_offset(bytes)?,
    };
    source_map_name(bytes, name)?;
    let settings = name - NAME_IN_SETTINGS;
    let tag = bytes.get(settings - 4..settings)?;
    (tag == SETTINGS.to_le_bytes()).then(|| &bytes[settings..])
}

/// The text at the start of a field that ends with a zero, if it can be printed.
fn plain_text(field: &[u8]) -> Option<&str> {
    let end = field.iter().position(|&byte| byte == 0)?;
    let text = std::str::from_utf8(&field[..end]).ok()?;
    let printed = text.bytes().all(|byte| (0x20..=0x7e).contains(&byte));
    (printed && !text.is_empty()).then_some(text)
}

/// The name of the map's file, from the 51 bytes at an offset that have the file the game was
/// opened from, and the field behind them with the map's name for people.
///
/// - A game that was begun with a map named to the program has the way to it, as
///   `..\maps\Italy.gmp`. Only the name counts: a map is looked for by that alone.
/// - One that was opened from a save, and saved again, has that save's name there. Then the
///   field behind says which map it is: in all but one of 635 saves at hand it is the file's
///   name without its ending.
fn source_map_name(bytes: &[u8], offset: usize) -> Option<String> {
    let last = |path: &str| {
        path.rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    let behind = offset + SOURCE_MAP_REGION_LEN;
    let file = last(plain_text(bytes.get(offset..behind)?)?);
    let ending = |ending: &str| {
        // Neither nothing before the ending, nor a drive's letter left of the way.
        file.to_ascii_lowercase().ends_with(ending) && file.len() > 4 && !file.contains(':')
    };
    if ending(".gmp") {
        return Some(file);
    }
    if !ending(".gms") && !ending(".gmc") {
        return None;
    }
    let rest = &bytes[behind..];
    let name = plain_text(&rest[..rest.len().min(SOURCE_MAP_REGION_LEN)])?;
    // Nothing that could lead out of the folder of the maps.
    (last(name) == name && !name.contains(':')).then(|| format!("{name}.gmp"))
}

/// Parses the version-9701 save container and all currently proven
/// structural collections. Any missing proven section rejects the save, and so
/// does any other version: a world can be made of what this returns.
pub fn from_bytes(bytes: &[u8]) -> Option<SaveGame> {
    from_bytes_or_why(bytes).ok()
}

/// [`from_bytes`], with why it is refused.
pub fn from_bytes_or_why(bytes: &[u8]) -> Result<SaveGame, NotListed> {
    if GmpMap::peek_version(bytes) != Some(V9701) {
        return Err(NotListed::Unsupported);
    }
    sections(bytes, map_name_at(bytes).ok_or(NotListed::Unsupported)?)
}

/// Reads a save whose state a session of these rules can begin from
/// ([`crate::formats::reading`]).
pub fn state_from_bytes(rules: Rules, bytes: &[u8]) -> Result<SaveGame, NotListed> {
    let version = GmpMap::peek_version(bytes).ok_or(NotListed::Unsupported)?;
    match formats::reading(rules, File::Save, version) {
        Reading::World | Reading::State => inventory(bytes).map(|read| read.save),
        Reading::Inventory | Reading::Refused(_) => Err(NotListed::Unsupported),
    }
}

/// A save read to list what is in it, of a version that need not make a world
/// ([`crate::formats::reading`]).
pub struct Inventory {
    pub version: u32,
    pub save: SaveGame,
}

/// Why a save is not listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotListed {
    /// Another version, or a file without the name of its map: hardly a save.
    Unsupported,
    /// This section is the first that does not read.
    Missing(&'static str),
}

/// Reads a save of version 9701, 9801 or 9901 to list what is in it.
pub fn inventory(bytes: &[u8]) -> Result<Inventory, NotListed> {
    let version = GmpMap::peek_version(bytes).ok_or(NotListed::Unsupported)?;
    let save = match version {
        V9701 | V9801 | V9901 => map_name_at(bytes)
            .ok_or(NotListed::Unsupported)
            .and_then(|offset| sections(bytes, offset)),
        _ => return Err(NotListed::Unsupported),
    };
    let save = save?;
    Ok(Inventory { version, save })
}

/// All proven sections, or which is the first that does not read.
fn sections(bytes: &[u8], source_map: usize) -> Result<SaveGame, NotListed> {
    let source_map = source_map_name(bytes, source_map).ok_or(NotListed::Unsupported)?;
    let terrain = read_framed(bytes).ok_or(NotListed::Missing("terrain"))?;
    let tiles = crate::tiles::read(bytes, &terrain).ok_or(NotListed::Missing("tiles"))?;
    let cities = crate::cities::read(bytes).ok_or(NotListed::Missing("cities"))?;
    let buildings = crate::buildings::read(bytes).ok_or(NotListed::Missing("buildings"))?;
    let companies = crate::companies::read(bytes).ok_or(NotListed::Missing("companies"))?;
    let players = crate::players::read(bytes).ok_or(NotListed::Missing("players"))?;
    let events = crate::events::read(bytes).ok_or(NotListed::Missing("events"))?;
    let stations = rail::stations(bytes).ok_or(NotListed::Missing("stations"))?;
    let cars = rail::cars(bytes).ok_or(NotListed::Missing("cars"))?;
    let trains = rail::trains(bytes).ok_or(NotListed::Missing("trains"))?;
    let track = rail::track(bytes).ok_or(NotListed::Missing("track"))?;
    let track_lines = rail::track_lines(bytes).ok_or(NotListed::Missing("track lines"))?;
    Ok(SaveGame {
        file_bytes: bytes.len(),
        sha256: sha256(bytes),
        source_map,
        terrain,
        tiles,
        cities,
        buildings,
        companies,
        players,
        events,
        stations,
        cars,
        trains,
        track,
        track_lines,
    })
}

/// SHA-256: it identifies files and checks a session's state, which with a map's freight
/// is megabytes at every order. The `sha2` crate uses the processor's instructions for it
/// where it has them, which it finds out as it runs (decision 0009).
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// SHA-256 as it was here before the `sha2` crate, to compare with.
    fn plain_sha256(bytes: &[u8]) -> [u8; 32] {
        let mut state = [
            0x6a09e667u32,
            0xbb67ae85,
            0x3c6ef372,
            0xa54ff53a,
            0x510e527f,
            0x9b05688c,
            0x1f83d9ab,
            0x5be0cd19,
        ];
        let (blocks, rest) = bytes.as_chunks::<64>();
        for block in blocks {
            sha256_block(&mut state, block);
        }
        // The last bytes, a one bit, zeros and the length in bits.
        let mut end = [0u8; 128];
        end[..rest.len()].copy_from_slice(rest);
        end[rest.len()] = 0x80;
        let size = if rest.len() < 56 { 64 } else { 128 };
        let bits = (bytes.len() as u64).wrapping_mul(8);
        end[size - 8..size].copy_from_slice(&bits.to_be_bytes());
        for block in end[..size].as_chunks::<64>().0 {
            sha256_block(&mut state, block);
        }
        let mut out = [0u8; 32];
        for (slot, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(state) {
            *slot = word.to_be_bytes();
        }
        out
    }

    /// One block of SHA-256. The words are worked out sixteen at a time and the
    /// eight variables change their names instead of their places.
    fn sha256_block(state: &mut [u32; 8], block: &[u8; 64]) {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut w = [0u32; 16];
        for (word, bytes) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        macro_rules! round {
            ($a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident $k:expr, $i:expr) => {
                let s1 = $e.rotate_right(6) ^ $e.rotate_right(11) ^ $e.rotate_right(25);
                let ch = $g ^ ($e & ($f ^ $g));
                let t1 = $h
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add($k[$i])
                    .wrapping_add(w[$i]);
                let s0 = $a.rotate_right(2) ^ $a.rotate_right(13) ^ $a.rotate_right(22);
                let maj = ($a & $b) | ($c & ($a | $b));
                $d = $d.wrapping_add(t1);
                $h = t1.wrapping_add(s0).wrapping_add(maj);
            };
        }
        for (turn, k) in K.as_chunks::<16>().0.iter().enumerate() {
            if turn > 0 {
                for i in 0..16 {
                    let (x, y) = (w[(i + 1) & 15], w[(i + 14) & 15]);
                    let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
                    let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
                    w[i] = w[i]
                        .wrapping_add(s0)
                        .wrapping_add(w[(i + 9) & 15])
                        .wrapping_add(s1);
                }
            }
            round!(a b c d e f g h k, 0);
            round!(h a b c d e f g k, 1);
            round!(g h a b c d e f k, 2);
            round!(f g h a b c d e k, 3);
            round!(e f g h a b c d k, 4);
            round!(d e f g h a b c k, 5);
            round!(c d e f g h a b k, 6);
            round!(b c d e f g h a k, 7);
            round!(a b c d e f g h k, 8);
            round!(h a b c d e f g k, 9);
            round!(g h a b c d e f k, 10);
            round!(f g h a b c d e k, 11);
            round!(e f g h a b c d k, 12);
            round!(d e f g h a b c k, 13);
            round!(c d e f g h a b k, 14);
            round!(b c d e f g h a k, 15);
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }

    /// The same as the implementation every kept digest was made with, at every length
    /// around the ends of blocks and over some megabytes.
    #[test]
    fn sha256_is_what_it_was() {
        let bytes: Vec<u8> = (0..5_000_003_u32)
            .map(|index| (index.wrapping_mul(0x9e37_79b9) >> 24) as u8)
            .collect();
        for size in (0..=300).chain([4_095, 4_096, 65_537, 1 << 20, 5_000_003]) {
            let part = &bytes[..size];
            assert_eq!(sha256(part), plain_sha256(part), "{size} bytes");
        }
        // Nor does it matter where in memory they begin.
        for from in 1..64 {
            let part = &bytes[from..from + 1_000];
            assert_eq!(sha256(part), plain_sha256(part), "from byte {from}");
        }
    }

    #[test]
    fn the_maps_name_of_9901_follows_the_list_of_building_types() {
        for entries in [0usize, 3, 90] {
            let mut bytes = vec![7u8; 100];
            let words = [0x332eu32, 1, 34, 2, 2, entries as u32, entries as u32];
            bytes.extend(words.iter().flat_map(|word| word.to_le_bytes()));
            bytes.extend(vec![0; 4 + 76 - 28 + (entries + 8) / 8 + entries * 34]);
            bytes.extend([0x32dcu32, 0x3714].iter().flat_map(|tag| tag.to_le_bytes()));
            let settings = bytes.len();
            bytes.extend([0; 264]);
            bytes[settings + 17..settings + 23].copy_from_slice(b"My.gmp");
            let offset = source_map_offset(&bytes).expect("a place");
            assert_eq!(offset, settings + 17, "{entries}");
            assert_eq!(source_map_name(&bytes, offset).as_deref(), Some("My.gmp"));
            for tag in [settings - 8, settings - 4] {
                let mut broken = bytes.clone();
                broken[tag] ^= 1;
                assert_eq!(source_map_offset(&broken), None);
            }
        }
    }

    #[test]
    fn sha256_known_vector() {
        let hash = sha256(b"abc");
        assert_eq!(
            hex(&hash),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// Lengths around the ends of a block; the hashes are another program's
    /// (Python's `hashlib`) of the bytes `k % 251`.
    #[test]
    fn sha256_at_the_ends_of_blocks() {
        for (size, expected) in [
            (
                0,
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                1,
                "6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d",
            ),
            (
                55,
                "463eb28e72f82e0a96c0a4cc53690c571281131f672aa229e0d45ae59b598b59",
            ),
            (
                56,
                "da2ae4d6b36748f2a318f23e7ab1dfdf45acdc9d049bd80e59de82a60895f562",
            ),
            (
                63,
                "29af2686fd53374a36b0846694cc342177e428d1647515f078784d69cdb9e488",
            ),
            (
                64,
                "fdeab9acf3710362bd2658cdc9a29e8f9c757fcf9811603a8c447cd1d9151108",
            ),
            (
                65,
                "4bfd2c8b6f1eec7a2afeb48b934ee4b2694182027e6d0fc075074f2fabb31781",
            ),
            (
                119,
                "da18797ed7c3a777f0847f429724a2d8cd5138e6ed2895c3fa1a6d39d18f7ec6",
            ),
            (
                120,
                "f52b23db1fbb6ded89ef42a23ce0c8922c45f25c50b568a93bf1c075420bbb7c",
            ),
            (
                1000,
                "4e4c294b331f7a2099a379bec34b9f9fc03dc46ab465d998f4d683da53487e6d",
            ),
            (
                100000,
                "cd2df694e424bc7968cc37f47751019e5ca0cd1bdf2e479ea537c3a1c32ee1aa",
            ),
        ] {
            let bytes: Vec<u8> = (0..size).map(|k: usize| (k % 251) as u8).collect();
            assert_eq!(hex(&sha256(&bytes)), expected, "{size} bytes");
        }
    }

    fn hex(hash: &[u8; 32]) -> String {
        hash.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn validates_source_map_field() {
        let mut bytes = vec![0u8; SOURCE_MAP_OFFSET + SOURCE_MAP_REGION_LEN];
        bytes[SOURCE_MAP_OFFSET..SOURCE_MAP_OFFSET + 17].copy_from_slice(b"British Isles.gmp");
        assert_eq!(
            source_map_name(&bytes, SOURCE_MAP_OFFSET).as_deref(),
            Some("British Isles.gmp")
        );

        bytes[SOURCE_MAP_OFFSET..SOURCE_MAP_OFFSET + 17].copy_from_slice(b"not-a-map.txt\0\0\0\0");
        assert_eq!(source_map_name(&bytes, SOURCE_MAP_OFFSET), None);

        // The way to the map is not followed: only its name counts.
        let name = |file: &[u8], behind: &[u8]| {
            let mut bytes = vec![0u8; SOURCE_MAP_OFFSET + 2 * SOURCE_MAP_REGION_LEN];
            bytes[SOURCE_MAP_OFFSET..][..file.len()].copy_from_slice(file);
            bytes[SOURCE_MAP_OFFSET + SOURCE_MAP_REGION_LEN..][..behind.len()]
                .copy_from_slice(behind);
            source_map_name(&bytes, SOURCE_MAP_OFFSET)
        };
        let italy = || Some("Italy.gmp".to_string());
        assert_eq!(name(b"..\\maps\\Italy.gmp", b"Italy"), italy());
        assert_eq!(name(b"../Italy.gmp", b""), italy());
        assert_eq!(name(b"../.gmp", b"Italy"), None);
        assert_eq!(name(b"C:Italy.gmp", b"Italy"), None);
        assert_eq!(name(b"plan.gms", b"C:Italy"), None);
        // One that was opened from a save, and saved again.
        assert_eq!(name(b"plan.gms", b"Italy"), italy());
        assert_eq!(name(b"..\\saved games\\plan.GMS", b"Italy"), italy());
        assert_eq!(name(b"plan.gms", b""), None);
        assert_eq!(name(b"plan.gms", b"../Italy"), None);

        bytes.fill(0x20);
        assert_eq!(source_map_name(&bytes, SOURCE_MAP_OFFSET), None);
    }

    #[test]
    fn rejects_missing_sections() {
        let mut bytes = vec![0u8; 16];
        bytes[..4].copy_from_slice(&9701u32.to_le_bytes());
        assert!(from_bytes(&bytes).is_none());
    }

    /// Resolves a fixture named by an environment variable. A relative value
    /// is always taken from the repository root, as the evidence docs give it,
    /// never from the crate directory the tests run in.
    fn fixture(name: &str) -> Option<std::path::PathBuf> {
        let path = std::path::PathBuf::from(std::env::var_os(name)?);
        if path.is_absolute() {
            return Some(path);
        }
        Some(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(path),
        )
    }

    #[test]
    fn reads_original_save() {
        let Some(path) = fixture("RT3_SAVE") else {
            eprintln!("RT3_SAVE unset; skipping original-save check");
            return;
        };
        let bytes = fs::read(path).unwrap();
        let save = from_bytes(&bytes).expect("original save");
        assert_eq!(save.file_bytes, 8_490_851);
        assert_eq!(save.source_map, "Go West!.gmp");
        assert_eq!((save.terrain.rows, save.terrain.cols), (257, 385));
        assert_eq!(save.tiles.records.len(), 6_144);
        assert_eq!(save.cities.records.len(), 59);
        assert_eq!(save.buildings.records.len(), 410);
        assert_eq!(save.companies.records.len(), 0);
        assert_eq!(save.players.records.len(), 4);
        assert_eq!(
            crate::players::name(&save.players.records[3]),
            Some("Unassigned")
        );
        assert_eq!(save.events.records.len(), 17);
        assert_eq!(save.stations.records.len(), 0);
        assert_eq!(save.cars.records.len(), 0);
        assert_eq!(save.trains.records.len(), 0);
        assert_eq!(save.track.records.len(), 0);
        assert_eq!(save.track_lines.records.len(), 0);
        assert_eq!(
            save.sha256_hex(),
            "3c11cbbdde844273c499086a8a4c23df9e1cfe9837910696fa13bf32d121d99b"
        );
    }

    #[test]
    fn reads_independent_control_save() {
        let Some(path) = fixture("RT3_CONTROL_SAVE") else {
            eprintln!("RT3_CONTROL_SAVE unset; skipping controlled-save check");
            return;
        };
        let bytes = fs::read(path).unwrap();
        let save = from_bytes(&bytes).expect("independent controlled save");
        assert_eq!(save.file_bytes, 10_285_120);
        assert_eq!(save.source_map, "British Isles.gmp");
        assert_eq!((save.terrain.rows, save.terrain.cols), (513, 321));
        assert_eq!(save.tiles.records.len(), 10_240);
        assert_eq!(save.cities.records.len(), 68);
        assert_eq!(save.buildings.records.len(), 520);
        assert_eq!(save.companies.records.len(), 3);
        let founded_years = save
            .companies
            .records
            .iter()
            .map(crate::companies::founded_year)
            .collect::<Option<Vec<_>>>();
        assert_eq!(founded_years, Some(vec![1830, 1830, 1829]));
        assert_eq!(
            crate::companies::name(&save.companies.records[2]),
            Some("Great Republic")
        );
        assert_eq!(save.players.records.len(), 3);
        assert_eq!(
            crate::players::name(&save.players.records[0]),
            Some("George Hudson")
        );
        assert_eq!(save.events.records.len(), 39);
        assert_eq!(save.stations.records.len(), 0);
        assert_eq!(save.cars.records.len(), 0);
        assert_eq!(save.trains.records.len(), 0);
        assert_eq!(save.track.records.len(), 0);
        assert_eq!(save.track_lines.records.len(), 0);
        assert_eq!(
            save.sha256_hex(),
            "f892bc28ea1fb3bb1ff60f3ed443e82de7818d3fd7a7c26a93e974cfb69ac6bc"
        );
    }

    #[test]
    fn reads_populated_track_save() {
        let Some(path) = fixture("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping populated track-save check");
            return;
        };
        let bytes = fs::read(path).unwrap();
        let save = from_bytes(&bytes).expect("populated track save");
        assert_eq!(save.source_map, "British Isles.gmp");
        assert_eq!(save.companies.records.len(), 3);
        assert_eq!(save.stations.records.len(), 3);
        assert_eq!(save.cars.records.len(), 4);
        assert_eq!(save.trains.records.len(), 1);
        assert_eq!(save.track.records.len(), 61);
        assert_eq!(save.track_lines.records.len(), 5);
        assert_eq!(save.stations.trailer.len(), 867);
        assert_eq!(save.cars.trailer.len(), 718);
        assert_eq!(save.trains.trailer.len(), 110);
        assert_eq!(save.track.trailer.len(), 339);
        assert!(save.track_lines.trailer.is_empty());
        assert_eq!(
            save.sha256_hex(),
            "2a8f6e723fffcdd7cf9d82fbcc5e9f5b309918108687f8ae985093803830a27a"
        );
    }
}
