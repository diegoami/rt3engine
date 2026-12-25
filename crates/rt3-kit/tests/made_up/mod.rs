//! Made-up installations, which the tests of several crates share: valid typed
//! data of our own and, for those that play, a small map (#453, #459). No byte is
//! of the original game.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use rt3_kit::profile::{Digest, Profile, Records, Resolver, Rules};

pub fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes[at..at + value.len()].copy_from_slice(value);
}

pub fn cargo(name: &str, car: &str) -> Vec<u8> {
    let mut d = vec![0; 62];
    put(&mut d, 0, &1002i32.to_le_bytes());
    put(&mut d, 4, name.as_bytes());
    put(&mut d, 24, &30_000f32.to_le_bytes());
    put(&mut d, 33, &1800u32.to_le_bytes());
    put(&mut d, 37, car.as_bytes());
    d
}

/// A works that makes the first cargo from the second.
pub fn works(name: &str, makes: &str, takes: &str) -> Vec<u8> {
    let mut d = vec![0; 55 + 188 + 169];
    put(&mut d, 0, &1010i32.to_le_bytes());
    put(&mut d, 4, name.as_bytes());
    d[0x32] = 2;
    put(&mut d, 0x33, &1u32.to_le_bytes());
    put(&mut d, 55 + 4, &1f32.to_le_bytes());
    put(&mut d, 55 + 8, makes.as_bytes());
    put(&mut d, 55 + 0x20, &[8, 7, 15, 39]); // 1800 to 9999
    put(&mut d, 55 + 0x2c, &1i32.to_le_bytes());
    put(&mut d, 55 + 0x30, takes.as_bytes());
    put(&mut d, 55 + 0x30 + 24, &1f32.to_le_bytes());
    d
}

pub fn building(name: &str, behaviour: &str) -> Vec<u8> {
    let mut d = vec![0; 0xCF + 2 + 8 + 60 + 30 + 50];
    put(&mut d, 0, &1004i32.to_le_bytes());
    for (at, name) in [name, behaviour, name].iter().enumerate() {
        put(&mut d, 4 + 30 * at, name.as_bytes());
    }
    put(&mut d, 0xB8, &[1, 1, 2]);
    d
}

pub fn descriptor(name: &str) -> Vec<u8> {
    let mut d = vec![0; 91];
    put(&mut d, 0, &2005i32.to_le_bytes());
    put(&mut d, 4, name.as_bytes());
    d
}

pub fn body(title: &str, descriptor: &str) -> Vec<u8> {
    let mut d = vec![0; 272];
    put(&mut d, 0, &1002i32.to_le_bytes());
    put(&mut d, 4, &2u32.to_le_bytes());
    put(&mut d, 12, title.as_bytes());
    put(&mut d, 72, descriptor.as_bytes());
    d
}

pub fn hold(kind: &str) -> Vec<u8> {
    let mut d = vec![0; 25];
    put(&mut d, 4, kind.as_bytes());
    d
}

pub fn write(root: &Path, file: &str, bytes: &[u8]) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// The files of a made-up installation: a mill, a locomotive, and with the
/// full patch a second chain and a second locomotive.
pub fn files(profile: Profile) -> Vec<(&'static str, Vec<u8>)> {
    let mut files = vec![
        ("maps/M.gmp", b"map".to_vec()),
        ("Data/CargoTypes/Grain.cty", cargo("Grain", "Hopper")),
        ("Data/CargoTypes/Flour.cty", cargo("Flour", "Box")),
        (
            "Data/BuildingTypes/Mill.bca",
            works("Mill", "Flour", "Grain"),
        ),
        ("Data/BuildingTypes/Mill.bty", building("Mill", "Mill")),
        ("Data/EngineTypes/Old Loco.lco", descriptor("OldL")),
        (
            "Data/EngineTypes/Old Loco.car",
            body("Old 4-4-0", "Old Loco"),
        ),
        ("Data/EngineTypes/BoxA.cgo", hold("Box")),
        ("Data/EngineTypes/HopperA.cgo", hold("Hopper")),
    ];
    if profile != Profile::Vanilla105 {
        files.push(("Data/PopTopExtraContent/Dialog.win", b"dialog".to_vec()));
    }
    if profile == Profile::Community106Full {
        files.extend([
            ("Data/CargoTypes/~4505Ore.cty", cargo("~4505Ore", "Hopper")),
            (
                "Data/CargoTypes/~4488Ingots.cty",
                cargo("~4488Ingots", "Box"),
            ),
            (
                "Data/BuildingTypes/Furnace.bca",
                works("Furnace", "~4488Ingots", "~4505Ore"),
            ),
            (
                "Data/BuildingTypes/Furnace.bty",
                building("Furnace", "Furnace"),
            ),
            ("Data/EngineTypes/new.lco", descriptor("NewL")),
            ("Data/EngineTypes/new.car", body("New 2-6-0", "New")),
        ]);
    }
    files
}

/// Records of three folders, whose executables nobody asks for.
pub fn recorded([a, b, c]: &[PathBuf; 3]) -> Resolver {
    let none = [
        (Rules::V105, Digest::of(b"5")),
        (Rules::Community106, Digest::of(b"6")),
    ];
    Resolver::new(Records::read([a, b, c], none).unwrap())
}

/// The name of the made-up map.
pub const MAP: &str = "Made Up";
/// Its terrain cells on a side.
const SIDE: usize = 128;

/// A map without towns, buildings or events: hills, and nothing on them.
pub fn map() -> Vec<u8> {
    let mut d = vec![0u8; 4 + 20_268 + 4 + 2 * 3001];
    put(&mut d, 0, &9701u32.to_le_bytes());
    for (word, value) in [SIDE as u32, SIDE as u32, 1850, 1850, 1850]
        .into_iter()
        .enumerate()
    {
        put(&mut d, 12 + 4 * word, &value.to_le_bytes());
    }
    let words = |d: &mut Vec<u8>, words: &[u32]| {
        d.extend(words.iter().flat_map(|word| word.to_le_bytes()));
    };
    let side = SIDE as u32;
    words(
        &mut d,
        &[0x32dd, 0x2ee1, 11001, 3002, side, side, 11002, 11004],
    );
    for row in 0..=SIDE {
        for col in 0..=SIDE {
            let height = 60.0 + 20.0 * ((row + col) as f32 * 0.05).sin();
            d.extend(height.to_le_bytes());
        }
    }
    // Two empty collections and their lists of markers, which are empty too.
    for (outer, inner, end, last) in [
        (0x332d, 0x5209, 0x520a, Some(0x520b)),
        (0x3315, 0x36b1, 0x36b2, None),
    ] {
        words(&mut d, &[outer, inner, 0, 6, 10, 20, 0, 0, 0]);
        words(&mut d, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        if outer == 0x3315 {
            d.push(0); // its mask has a byte for no record too
        }
        words(&mut d, &[end]);
        words(&mut d, last.as_slice());
    }
    d
}

/// An installation of the profile with the map in it, at `root`.
pub fn install(root: &Path, profile: Profile) {
    for (file, bytes) in files(profile) {
        write(root, file, &bytes);
    }
    write(root, &format!("maps/{MAP}.gmp"), &map());
}
