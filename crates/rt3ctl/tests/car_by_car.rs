//! A save of the original in which a stop's cars are chosen one by one (*Custom Consist*,
//! `docs/evidence/express-v1.md`) is taken over so since `save_state` 11.

use std::fs;
use std::path::PathBuf;

use engine::carriage::{CarChoice, CargoChoice};
use engine::standing::LeftOut;
use rt3ctl::session_cmd::new_imported_save_session;

/// How long a stop's order is, and where it says that each car is chosen by itself.
const STOP: usize = 51;
const HOW: usize = 0x28;

#[test]
fn a_saves_choice_for_each_car_is_taken_over() {
    let runs = std::env::var_os("RT3_RIVALS_RUNS").map(PathBuf::from);
    let save = runs.map(|runs| runs.join("first-line/b5-1854.gms"));
    let save = save.filter(|save| save.is_file());
    let (Some(home), Some(save)) = (std::env::var_os("RT3_HOME").map(PathBuf::from), save) else {
        eprintln!("RT3_HOME or the original's own runs are not there; skipping a choice by car");
        return;
    };
    let mut bytes = fs::read(&save).expect("the save");
    // The trains' stops follow their records, each train's between two marks.
    let marks: Vec<u8> = [0x520a_u32, 0x5dc1]
        .iter()
        .flat_map(|one| one.to_le_bytes())
        .collect();
    let at = bytes.windows(marks.len()).position(|part| part == marks);
    let first = at.expect("the first train's stops") + marks.len();
    // Two of coal, any cargo and any express at its first stop, the least of them 3, and no
    // car at its second.
    for (stop, cars, least) in [(first, &[9, 9, 900, 902][..], 3), (first + STOP, &[], 0)] {
        assert_eq!(bytes[stop + HOW] & 0x40, 0);
        bytes[stop + HOW] |= 0x40;
        bytes[stop] = cars.len() as u8;
        for (nth, car) in cars.iter().enumerate() {
            let at = stop + 1 + 4 * nth;
            bytes[at..at + 4].copy_from_slice(&i32::to_le_bytes(*car));
        }
        bytes[stop + 0x21] = least;
    }
    let dir = std::env::temp_dir().join(format!("rt3-car-by-car-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("a directory");
    let changed = dir.join("changed.gms");
    fs::write(&changed, &bytes).expect("the changed save");
    let session = |save| new_imported_save_session(&home, save, 12, 1).expect("a game");
    let (before, game) = (session(&save), session(&changed));
    let _ = fs::remove_dir_all(&dir);

    let trains = game.trains();
    let coal = || CarChoice::One("Coal".to_string());
    let wanted = CargoChoice::Cars(vec![coal(), coal(), CarChoice::Any, CarChoice::Express]);
    let differ: Vec<_> = (trains.iter().zip(before.trains()))
        .filter(|(now, then)| now.choices != then.choices)
        .map(|(now, _)| now)
        .collect();
    let [train] = differ[..] else {
        panic!("{} trains are told otherwise", differ.len());
    };
    let choices = train.choices.expect("it takes what it is told");
    let (_, schedule) = train.route.expect("a way");
    let [here, there] = [0, 1].map(|nth| schedule.stops[nth].station.slot);
    assert_eq!(*choices.at(here), wanted);
    assert_eq!(*choices.at(there), CargoChoice::Cars(Vec::new()));
    assert_eq!(train.least.expect("it can wait").at(here), 3);
    let left = game.not_taken_over();
    assert!(!left.contains_key(&LeftOut::ChoiceByCar), "{left:?}");
}
