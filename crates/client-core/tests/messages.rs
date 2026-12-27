//! The message table (#144, M9 gap G10): every refusal the engine can name
//! has a row, no row is stale, and each original string id exists in the
//! installation's `RT3.lng` with the placeholder count the table expects.

use std::path::Path;

use client_core::messages::{for_refusal, message, placeholders, Fit, Source, TABLE};
use engine::session::{BuyRefusal, DispatchRefusal, Refusal, UndoRefusal};
use engine::territory::NoRights;
use engine::track::{Contact, Provenance, Refusal as TrackRefusal, StationRefusal};

fn abroad() -> NoRights {
    NoRights {
        territory: 2,
        name: "Abroad".to_string(),
        price: Some(1_000_000),
    }
}

/// One of each engine refusal, in the order the enums declare them.
fn every_refusal() -> Vec<Refusal> {
    let track = [
        TrackRefusal::OutsideMap { point: 0 },
        TrackRefusal::InWater { point: 0 },
        TrackRefusal::CrossesFootprint {
            slot: 0,
            building_type: "House".to_string(),
            provenance: Provenance::Declared,
            segment: 0,
        },
        TrackRefusal::TooSharp {
            vertex: 0,
            degrees: 0.0,
        },
        TrackRefusal::TooSteep {
            at: [0.0, 0.0],
            grade: 2.0,
        },
        TrackRefusal::TooShort { length: 0.0 },
        TrackRefusal::TooLong { length: 0.0 },
        TrackRefusal::SelfOverlap { segments: [0, 1] },
        TrackRefusal::Unconnected,
        TrackRefusal::JunctionUnsupported {
            contact: Contact::Piece { piece: 0, chain: 0 },
        },
        TrackRefusal::LoopUnsupported,
        TrackRefusal::OverTrack { length: 200.0 },
        TrackRefusal::OpenWater {
            length: 900.0,
            year: 1860,
        },
        TrackRefusal::NoRights(abroad()),
        TrackRefusal::JoinMismatch { end: 0 },
    ];
    let mut all: Vec<Refusal> = vec![Refusal::HorizonNotRaised {
        current: None,
        requested: None,
    }];
    all.extend(track.into_iter().map(Refusal::Track));
    all.extend(
        [
            DispatchRefusal::UnknownTrain { train: 0 },
            DispatchRefusal::TooFewStops { count: 0 },
            DispatchRefusal::StopNotOnChain { station: 0 },
            DispatchRefusal::StopsOnDifferentChains { station: 0 },
            DispatchRefusal::RepeatedStop { index: 0 },
            DispatchRefusal::NoRights(abroad()),
        ]
        .into_iter()
        .map(Refusal::Dispatch),
    );
    all.extend(
        [
            UndoRefusal::NothingToRemove,
            UndoRefusal::TrainOnTrack { train: 0 },
        ]
        .into_iter()
        .map(Refusal::Undo),
    );
    all.extend(
        [
            BuyRefusal::BadLocomotiveName,
            BuyRefusal::BadCarName { index: 0 },
        ]
        .into_iter()
        .map(Refusal::Buy),
    );
    all.push(Refusal::Station(StationRefusal::NoRights(abroad())));
    all
}

/// Reasons the client raises itself and labels it shows: rows that are not
/// an engine refusal.
const CLIENT_ROWS: &[&str] = &[
    "NoCompany",
    "UndoTip",
    "UndoLabel",
    "RotateMapClockwise",
    "RotateMapCounterclockwise",
    "RadarClick",
    "GradeLegend",
    "RotateBuildingAuto",
    "RotateBuildingKeys",
];

#[test]
fn every_engine_refusal_has_a_row_and_no_row_is_stale() {
    let refusals = every_refusal();
    for refusal in &refusals {
        let row = for_refusal(refusal);
        assert_eq!(row.reason, refusal.name());
    }
    let names: Vec<&str> = refusals.iter().map(Refusal::name).collect();
    for row in TABLE {
        assert!(
            names.contains(&row.reason) || CLIENT_ROWS.contains(&row.reason),
            "{} is neither an engine refusal nor a client row",
            row.reason
        );
    }
    for reason in CLIENT_ROWS {
        assert!(message(reason).is_some(), "{reason}");
    }
    assert_eq!(TABLE.len(), names.len() + CLIENT_ROWS.len());
}

#[test]
fn the_design_examples_use_the_strings_it_names() {
    let id = |reason: &str| match message(reason).expect(reason).source {
        Source::Original { id, fit, .. } => (id, fit),
        Source::Own(_) => panic!("{reason} is the client's own"),
    };
    assert_eq!(id("NoCompany"), (335, Fit::Same));
    assert_eq!(id("TrainOnTrack"), (423, Fit::Same));
    assert_eq!(id("InWater").0, 737);
    // What the original does not express stays the client's own.
    for reason in ["CrossesFootprint", "OutsideMap"] {
        assert!(matches!(message(reason).unwrap().source, Source::Own(_)));
    }
}

#[test]
fn every_original_id_is_in_rt3_lng_with_its_placeholder_count() {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the RT3.lng message-table check");
        return;
    };
    let path = Path::new(&home).join("Data/Language/RT3.lng");
    let bytes = std::fs::read(&path).expect("RT3.lng");
    // 8-bit text (Windows codepage): decode lossily, as rt3-kit's own check.
    let text = String::from_utf8_lossy(&bytes);
    let lng = rt3_kit::typed::LanguageFile::parse(&path, &text).expect("parse RT3.lng");
    let mut checked = 0;
    for row in TABLE {
        if let Source::Original {
            id,
            placeholders: expected,
            ..
        } = row.source
        {
            let string = lng
                .strings
                .get(&i64::from(id))
                .unwrap_or_else(|| panic!("{}: RT3.lng has no string {id}", row.reason));
            assert_eq!(
                placeholders(string),
                expected,
                "{}: string {id} has another placeholder count",
                row.reason
            );
            assert!(
                !string.trim().is_empty(),
                "{}: string {id} is empty",
                row.reason
            );
            checked += 1;
        }
    }
    assert!(checked >= 15, "{checked} original ids checked");
}
