//! The track site of a save session: the building footprints its markers
//! imply (#206, claim C5).
//!
//! A building's position and heading are decoded (`docs/evidence/gmp-building-markers-v1.md`);
//! its extent is not (gap G3), so every footprint here is a rectangle from
//! the **declared per-family table** below and carries
//! [`Provenance::Declared`]. The table is a design choice, not a measurement:
//! changing a number changes which paths a session refuses, so it is one
//! place, named, and tested.
//!
//! Trackside buildings are left out. A saved station is the target a path
//! joins, and the original's connection points are not decoded (G2, G8); a
//! footprint there would refuse the extension from the station's own track.
//! The service buildings (`ServiceTower`, `Maintenance`) are built on the
//! track itself: the fixture's tower lies on a saved piece. Station buildings
//! are the ones whose type name contains `Station`.

use rt3_kit::buildings::{read, read_markers, BuildingMarker};

use crate::track::{Footprint, Provenance, TrackSite, WorldPoint};

/// Half extents of a house (one terrain cell square), in world units.
pub const HOUSE_HALF: [f64; 2] = [46.0, 46.0];
/// Half extents of every other building: industries, farms, commerce, the
/// church and the port (two terrain cells square).
pub const WORKS_HALF: [f64; 2] = [92.0, 92.0];

/// Whether a building type is a station building.
pub fn is_station(building_type: &str) -> bool {
    building_type.contains("Station")
}

/// Whether the site leaves a building type out: a station building or a
/// service building, which stand on the track they serve.
pub fn is_trackside(building_type: &str) -> bool {
    is_station(building_type) || matches!(building_type, "ServiceTower" | "Maintenance")
}

/// The declared half extents along a building's local X and Z axes, by the
/// family its type name belongs to.
pub fn declared_half_extent(building_type: &str) -> [f64; 2] {
    match building_type {
        name if name.contains("House") => HOUSE_HALF,
        _ => WORKS_HALF,
    }
}

/// The rectangle of half extents `half` centred at `centre` and turned by
/// `heading`: local X is `(cos h, -sin h)` and local Z that turned a quarter
/// turn, as the scene draws it. Corners in order around it.
pub fn rectangle(centre: WorldPoint, heading: f64, half: [f64; 2]) -> Vec<WorldPoint> {
    let (sin, cos) = heading.sin_cos();
    let x = [cos, -sin];
    let z = [sin, cos];
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|(sx, sz)| {
            [
                centre[0] + sx * half[0] * x[0] + sz * half[1] * z[0],
                centre[1] + sx * half[0] * x[1] + sz * half[1] * z[1],
            ]
        })
        .collect()
}

/// The footprint of one marker: `None` for a trackside building or a marker
/// with a non-finite position or heading.
pub fn footprint(marker: &BuildingMarker) -> Option<Footprint> {
    // The saved type name is NUL-terminated.
    let building_type = String::from_utf8_lossy(marker.fields[0])
        .trim_end_matches('\0')
        .to_owned();
    let heading = f64::from(marker.rotation[1]);
    let centre = [f64::from(marker.position[0]), f64::from(marker.position[2])];
    if is_trackside(&building_type)
        || !heading.is_finite()
        || !centre[0].is_finite()
        || !centre[1].is_finite()
    {
        return None;
    }
    let polygon = rectangle(centre, heading, declared_half_extent(&building_type));
    Some(Footprint {
        slot: marker.slot,
        building_type,
        provenance: Provenance::Declared,
        polygon,
    })
}

/// The site a save implies: a declared footprint for each non-station
/// building marker, in record order, and no station points. `None` when the
/// save's building collection or marker stream does not read.
pub fn site_from_save(bytes: &[u8]) -> Option<TrackSite> {
    let collection = read(bytes)?;
    let markers = read_markers(bytes, &collection)?;
    Some(TrackSite {
        footprints: markers.iter().filter_map(footprint).collect(),
        stations: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: WorldPoint, b: WorldPoint) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn families_get_their_declared_extent() {
        assert_eq!(declared_half_extent("VictorianHouse07"), HOUSE_HALF);
        assert_eq!(declared_half_extent("TudorHouse02"), HOUSE_HALF);
        assert_eq!(declared_half_extent("ClpbrdHouse08"), HOUSE_HALF);
        assert_eq!(declared_half_extent("Coalmine"), WORKS_HALF);
        assert_eq!(declared_half_extent("Church"), WORKS_HALF);
    }

    #[test]
    fn trackside_buildings_are_not_in_the_site() {
        for name in [
            "VictorianStationMed",
            "ClpbrdStationSml",
            "KyotoStationLrg",
            "ServiceTower",
            "Maintenance",
        ] {
            assert!(is_trackside(name), "{name}");
        }
        assert!(is_station("PersianStationLrg") && !is_station("ServiceTower"));
        for name in ["Coalmine", "VictorianHouse01", "Church", "Port"] {
            assert!(!is_trackside(name), "{name}");
        }
    }

    fn marker(name: &'static [u8], position: [f32; 3], heading: f32) -> BuildingMarker<'static> {
        BuildingMarker {
            slot: 7,
            fields: [name, b"", name],
            position,
            rotation: [0.0, heading, 0.0],
            flags: 0,
            nested: [name, name],
            nested_flag: 0,
            words: [0, 0],
        }
    }

    /// The saved names end in a NUL; the family and the trackside rules see
    /// the name without it, and so does the refusal's `building_type`.
    #[test]
    fn a_saved_name_is_read_without_its_terminator() {
        let house = footprint(&marker(b"TudorHouse02\0", [920.0, 5.0, 1840.0], 0.0)).unwrap();
        assert_eq!(house.building_type, "TudorHouse02");
        assert_eq!(house.slot, 7);
        assert_eq!(house.provenance, Provenance::Declared);
        assert!(close(house.polygon[0], [874.0, 1794.0]));
        assert!(close(house.polygon[2], [966.0, 1886.0]));
        assert!(footprint(&marker(b"ServiceTower\0", [920.0, 5.0, 1840.0], 0.0)).is_none());
        assert!(footprint(&marker(b"VictorianStationMed\0", [920.0, 5.0, 1840.0], 0.0)).is_none());
        assert!(footprint(&marker(b"Coalmine\0", [f32::NAN, 5.0, 1840.0], 0.0)).is_none());
        assert!(footprint(&marker(b"Coalmine\0", [920.0, 5.0, 1840.0], f32::INFINITY)).is_none());
    }

    #[test]
    fn a_rectangle_is_turned_by_its_heading() {
        let square = rectangle([100.0, 200.0], 0.0, [10.0, 20.0]);
        assert!(close(square[0], [90.0, 180.0]));
        assert!(close(square[2], [110.0, 220.0]));
        // A quarter turn: local X points along world -z, so the long (Z)
        // half extent lies along world x.
        let turned = rectangle([100.0, 200.0], std::f64::consts::FRAC_PI_2, [10.0, 20.0]);
        let xs: Vec<f64> = turned.iter().map(|p| p[0]).collect();
        let zs: Vec<f64> = turned.iter().map(|p| p[1]).collect();
        let span = |v: &[f64]| {
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!((span(&xs) - 40.0).abs() < 1e-9);
        assert!((span(&zs) - 20.0).abs() < 1e-9);
    }
}
