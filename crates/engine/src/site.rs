//! The track site of a save session: the building footprints its markers
//! imply (#206, claim C5).
//!
//! A building's position and heading are decoded (`docs/evidence/gmp-building-markers-v1.md`);
//! its extent is not (gap G3), so every footprint here is a rectangle that
//! carries [`Provenance::Declared`]. Its half extents come from the
//! building type's own footprint grid (`.bty`, *typed formats*) at the
//! **declared scale** [`SAMPLE_UNITS`], and from the declared per-family table
//! below when no grid is loaded or the type has none (decision of the owner,
//! 2026-12-09, after the shipped placements contradicted the table:
//! `docs/evidence/building-extent-bound-v1.md`). The scale and the table are
//! design choices, not measurements: changing a number changes which paths a
//! session refuses, so each is one place, named, and tested.
//!
//! Stations and service buildings also have declared footprints. These
//! footprints constrain new builds. Existing track at these buildings stays
//! in the saved chain. Station type names contain `Station`.

use std::collections::HashMap;
use std::path::Path;

use rt3_kit::buildings::{read, read_markers, BuildingMarker};
use rt3_kit::typed::{scan_family, BuildingType, FootprintGrid};

use crate::exact::Angles;
use crate::track::{Footprint, Provenance, TrackSite, WorldPoint};

/// Half extents of a house (one terrain cell square), in world units. The
/// fallback when no footprint grid is loaded for a house type.
pub const HOUSE_HALF: [f64; 2] = [46.0, 46.0];
/// Half extents of every other building: industries, farms, commerce, the
/// church and the port (two terrain cells square). The fallback when no
/// footprint grid is loaded for the type.
pub const WORKS_HALF: [f64; 2] = [92.0, 92.0];

/// Declared: world units per footprint-grid sample. A grid tile is 48
/// samples across and the declared model takes a tile to be one terrain cell
/// (92 units). The shipped placements bound a sample at 1.8 to 2.3 units
/// under every heading reading (`building-extent-bound-v1.md`); 92 / 48 is
/// inside that and a little under the 2.19 of the per-type fit, so a
/// footprint is no larger than the original's.
pub const SAMPLE_UNITS: f64 = 92.0 / 48.0;

/// The grid values that are obstacles: 1 to 3. Value 4 is the track lane,
/// which a path may cross.
const OBSTACLE_VALUES: std::ops::RangeInclusive<u8> = 1..=3;

/// The half extents along local X (columns) and Z (rows) of the rectangle
/// about the grid's centre that holds every obstacle sample, in world units
/// at [`SAMPLE_UNITS`]. `None` when the grid has no obstacle sample.
pub fn grid_half_extent(grid: &FootprintGrid) -> Option<[f64; 2]> {
    let (rows, cols) = (grid.rows() as f64, grid.cols() as f64);
    let mut half = [0.0_f64; 2];
    let mut any = false;
    for row in 0..grid.rows() {
        for col in 0..grid.cols() {
            if grid
                .get(row, col)
                .is_some_and(|v| OBSTACLE_VALUES.contains(&v))
            {
                any = true;
                // The far edge of the sample from the centre.
                let (c, r) = (col as f64, row as f64);
                half[0] = half[0].max((c - cols / 2.0).abs().max((c + 1.0 - cols / 2.0).abs()));
                half[1] = half[1].max((r - rows / 2.0).abs().max((r + 1.0 - rows / 2.0).abs()));
            }
        }
    }
    any.then(|| [half[0] * SAMPLE_UNITS, half[1] * SAMPLE_UNITS])
}

/// Half extents by saved building type name, from the footprint grids; a
/// type without an entry takes the declared family table.
#[derive(Debug, Clone, Default)]
pub struct Extents {
    half: HashMap<String, [f64; 2]>,
}

impl Extents {
    /// No grids: every type takes the declared family table.
    pub fn declared() -> Extents {
        Extents::default()
    }

    /// The extents of the loaded building types. A record is known by the
    /// third name in its header, the one markers carry (`Coalmine` for
    /// `Coal Mine.bty`). Types that share a name, as they share a model,
    /// have its extent where all of their grids agree on it; otherwise the
    /// name is dropped and falls back to the table.
    pub fn from_building_types(records: &[(String, BuildingType)]) -> Extents {
        let mut half: HashMap<String, Option<[f64; 2]>> = HashMap::new();
        for (_, record) in records {
            let extent = record.grid.as_ref().and_then(grid_half_extent);
            half.entry(record.names[2].clone())
                .and_modify(|known| {
                    if *known != extent {
                        *known = None;
                    }
                })
                .or_insert(extent);
        }
        Extents {
            half: half
                .into_iter()
                .filter_map(|(name, extent)| Some((name, extent?)))
                .collect(),
        }
    }

    /// Reads `Data/BuildingTypes/*.bty` under the installation `home`;
    /// declared extents when the directory does not read.
    pub fn load(home: &Path) -> Extents {
        let scan = scan_family(
            &home.join("Data").join("BuildingTypes"),
            "bty",
            BuildingType::parse,
        );
        Extents::from_building_types(&scan.records)
    }

    /// The half extents for a building type.
    pub fn half_extent(&self, building_type: &str) -> [f64; 2] {
        self.half
            .get(building_type)
            .copied()
            .unwrap_or_else(|| declared_half_extent(building_type))
    }

    /// How many types have a grid extent.
    pub fn len(&self) -> usize {
        self.half.len()
    }

    /// Whether no type has a grid extent.
    pub fn is_empty(&self) -> bool {
        self.half.is_empty()
    }
}

/// Whether a building type is a station building.
pub fn is_station(building_type: &str) -> bool {
    building_type.contains("Station")
}

/// Whether a building belongs to the station or service family.
pub fn is_trackside(building_type: &str) -> bool {
    is_station(building_type) || matches!(building_type, "ServiceTower" | "Maintenance")
}

/// The declared fallback half extents along a building's local X and Z
/// axes, by the family its type name belongs to.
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
    rectangle_by(Angles::Rounded, centre, heading, half)
}

/// The same by a game's own angles.
pub(crate) fn rectangle_by(
    angles: Angles,
    centre: WorldPoint,
    heading: f64,
    half: [f64; 2],
) -> Vec<WorldPoint> {
    let (sin, cos) = angles.sin_cos(heading);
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

/// The footprint of one marker. A non-finite position or heading has no footprint.
pub fn footprint(marker: &BuildingMarker, extents: &Extents) -> Option<Footprint> {
    footprint_by(Angles::Rounded, marker, extents)
}

fn footprint_by(angles: Angles, marker: &BuildingMarker, extents: &Extents) -> Option<Footprint> {
    // The saved type name is NUL-terminated.
    let building_type = String::from_utf8_lossy(marker.fields[0])
        .trim_end_matches('\0')
        .to_owned();
    let heading = f64::from(marker.rotation[1]);
    let centre = [f64::from(marker.position[0]), f64::from(marker.position[2])];
    if !heading.is_finite() || !centre[0].is_finite() || !centre[1].is_finite() {
        return None;
    }
    let half = extents.half_extent(&building_type);
    let polygon = rectangle_by(angles, centre, heading, half);
    Some(Footprint {
        slot: marker.slot,
        building_type,
        provenance: Provenance::Declared,
        polygon,
    })
}

/// A saved station building for drawing, placed by its marker.
#[derive(Debug, Clone, PartialEq)]
pub struct StationMark {
    pub slot: usize,
    pub building_type: String,
    pub centre: WorldPoint,
    pub heading: f64,
    /// Half extents along the building's local X and Z, from its type's grid
    /// when `extents` has it, else the declared table.
    pub half_extent: [f64; 2],
}

/// The station buildings of a save in record order. `None` when the save's
/// building collection or marker stream does not read.
pub fn station_marks(bytes: &[u8], extents: &Extents) -> Option<Vec<StationMark>> {
    let collection = read(bytes)?;
    let markers = read_markers(bytes, &collection)?;
    Some(
        markers
            .iter()
            .filter_map(|marker| {
                let building_type = String::from_utf8_lossy(marker.fields[0])
                    .trim_end_matches('\0')
                    .to_owned();
                let heading = f64::from(marker.rotation[1]);
                let centre = [f64::from(marker.position[0]), f64::from(marker.position[2])];
                if !is_station(&building_type)
                    || !heading.is_finite()
                    || !centre[0].is_finite()
                    || !centre[1].is_finite()
                {
                    return None;
                }
                Some(StationMark {
                    slot: marker.slot,
                    half_extent: extents.half_extent(&building_type),
                    building_type,
                    centre,
                    heading,
                })
            })
            .collect(),
    )
}

/// The site a save implies: a declared footprint for each valid
/// building marker, in record order, and no station points. `None` when the
/// save's building collection or marker stream does not read.
pub fn site_from_save(bytes: &[u8], extents: &Extents) -> Option<TrackSite> {
    site_of(Angles::Rounded, bytes, extents)
}

/// The same by a game's own angles.
pub fn site_of(angles: Angles, bytes: &[u8], extents: &Extents) -> Option<TrackSite> {
    let collection = read(bytes)?;
    let markers = read_markers(bytes, &collection)?;
    Some(TrackSite {
        footprints: markers
            .iter()
            .filter_map(|marker| footprint_by(angles, marker, extents))
            .collect(),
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

    fn grid(rows: usize, cols: usize, occupied: &[(usize, usize, u8)]) -> FootprintGrid {
        let mut samples = vec![0u8; rows * cols];
        for &(row, col, value) in occupied {
            samples[row * cols + col] = value;
        }
        FootprintGrid::from_samples(rows, cols, samples).unwrap()
    }

    /// The rectangle is about the grid's centre and holds every obstacle
    /// sample: an off-centre block takes the farther edge on each side.
    #[test]
    fn a_grid_gives_a_centred_rectangle_that_holds_its_obstacles() {
        // 4 rows by 6 columns, centre at (2, 3). Columns 1..=2 and rows 0..=0
        // occupied: far column edge 3 - 1 = 2 samples, far row edge 2 - 0 = 2.
        let off_centre = grid(4, 6, &[(0, 1, 1), (0, 2, 2)]);
        let [x, z] = grid_half_extent(&off_centre).unwrap();
        assert!((x - 2.0 * SAMPLE_UNITS).abs() < 1e-9, "{x}");
        assert!((z - 2.0 * SAMPLE_UNITS).abs() < 1e-9, "{z}");
        // A block on the far side of centre takes its far edge there.
        let far = grid(4, 6, &[(3, 5, 3)]);
        let [x, z] = grid_half_extent(&far).unwrap();
        assert!((x - 3.0 * SAMPLE_UNITS).abs() < 1e-9, "{x}");
        assert!((z - 2.0 * SAMPLE_UNITS).abs() < 1e-9, "{z}");
    }

    /// The lane (value 4) and unused samples are not obstacles.
    #[test]
    fn the_lane_is_not_an_obstacle() {
        let lane_only = grid(4, 6, &[(1, 0, 4), (1, 5, 4)]);
        assert_eq!(grid_half_extent(&lane_only), None);
        let with_house = grid(4, 6, &[(1, 0, 4), (1, 5, 4), (2, 3, 1)]);
        let [x, z] = grid_half_extent(&with_house).unwrap();
        assert!((x - SAMPLE_UNITS).abs() < 1e-9 && (z - SAMPLE_UNITS).abs() < 1e-9);
    }

    fn record(name: &str, grid: Option<FootprintGrid>) -> (String, BuildingType) {
        (
            format!("{name}.bty"),
            BuildingType {
                names: [
                    name.to_owned(),
                    name.to_owned(),
                    name.to_owned(),
                    String::new(),
                    String::new(),
                    String::new(),
                ],
                dims: (1, 1, 2),
                u32s: [0; 4],
                u16s: [0; 2],
                blob_len: 0,
                grid,
                crop: String::new(),
                size: 1,
                record_len: 0,
            },
        )
    }

    /// A type with a grid takes its grid's extent, one without takes the
    /// declared family table. Types of one name have to agree.
    #[test]
    fn a_footprint_takes_its_types_grid_extent_or_the_family_table() {
        let small = grid(4, 6, &[(2, 3, 1)]);
        let extents = Extents::from_building_types(&[
            record("TudorHouse02", Some(small)),
            record("Coalmine", None),
            record("Twin", Some(grid(4, 6, &[(2, 3, 1)]))),
            record("Twin", Some(grid(4, 6, &[(2, 3, 1)]))),
            record("Odd", Some(grid(4, 6, &[(2, 3, 1)]))),
            record("Odd", Some(grid(4, 6, &[(3, 3, 1)]))),
            record("Odd", Some(grid(4, 6, &[(3, 3, 1)]))),
            record("Half", Some(grid(4, 6, &[(2, 3, 1)]))),
            record("Half", None),
            record("Bare", None),
            record("Bare", Some(grid(4, 6, &[(2, 3, 1)]))),
        ]);
        assert_eq!(extents.len(), 2);
        assert_eq!(
            extents.half_extent("TudorHouse02"),
            [SAMPLE_UNITS, SAMPLE_UNITS]
        );
        assert_eq!(extents.half_extent("Coalmine"), WORKS_HALF);
        assert_eq!(extents.half_extent("Twin"), [SAMPLE_UNITS, SAMPLE_UNITS]);
        // They differ, whichever comes last, or one has no grid, either way round.
        for name in ["Odd", "Half", "Bare"] {
            assert_eq!(extents.half_extent(name), WORKS_HALF, "{name}");
        }
        assert_eq!(extents.half_extent("TudorHouse99"), HOUSE_HALF);
        let house = footprint(
            &marker(b"TudorHouse02\0", [920.0, 5.0, 1840.0], 0.0),
            &extents,
        )
        .unwrap();
        assert!(close(
            house.polygon[0],
            [920.0 - SAMPLE_UNITS, 1840.0 - SAMPLE_UNITS]
        ));
        assert_eq!(house.provenance, Provenance::Declared);
    }

    /// No two types of the vanilla installation share a name, so what is done
    /// with a shared one moves nothing there. The full community patch has two
    /// such names, and vanilla's footprints for both.
    #[test]
    fn only_the_full_patch_has_types_that_share_a_name() {
        let shared = |variable: &str| {
            let Some(home) = std::env::var_os(variable).map(std::path::PathBuf::from) else {
                eprintln!("{variable} unset; skipping its shared names");
                return None;
            };
            let types = rt3_kit::catalogue::buildings(&home).expect("types");
            let mut names: Vec<String> = (types.iter())
                .map(|(_, one)| one.names[2].to_ascii_lowercase())
                .collect();
            names.sort();
            let mut twice: Vec<String> = (names.windows(2))
                .filter(|two| two[0] == two[1])
                .map(|two| two[0].clone())
                .collect();
            twice.dedup();
            Some((twice, Extents::load(&home)))
        };
        let vanilla = shared("RT3_HOME");
        if let Some((names, _)) = &vanilla {
            assert_eq!(names, &Vec::<String>::new());
        }
        let Some((names, full)) = shared("RT3_HOME_106_FULL") else {
            return;
        };
        assert_eq!(names, ["farmcotton", "warehouse"]);
        if let Some((_, vanilla)) = vanilla {
            for name in ["FarmCotton", "Warehouse"] {
                assert!(vanilla.half.contains_key(name), "{name}");
                assert_eq!(full.half.get(name), vanilla.half.get(name), "{name}");
            }
        }
    }

    /// Against the installation: the grids give every house a smaller extent
    /// than the declared table, the works a bound that is not the table's,
    /// and each non-trackside building of the saves resolves to a grid.
    #[test]
    fn the_installation_grids_resolve_the_saves_buildings() {
        let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping the installation grid extents");
            return;
        };
        let extents = Extents::load(&home);
        assert!(extents.len() > 100, "types with a grid: {}", extents.len());
        for house in ["TudorHouse01", "VictorianHouse07", "ClpbrdHouse08"] {
            let [x, z] = extents.half_extent(house);
            assert!(x < HOUSE_HALF[0] && z < HOUSE_HALF[1], "{house}: {x} x {z}");
            assert!(x > 10.0 && z > 10.0, "{house}: {x} x {z}");
        }
        assert_ne!(extents.half_extent("Coalmine"), WORKS_HALF);
        for var in [
            "RT3_TRACK_SAVE",
            "RT3_CONTROL_SAVE",
            "RT3_CONTROL_SAVE_2",
            "RT3_SAVE",
        ] {
            let Some(save) = std::env::var_os(var) else {
                continue;
            };
            let bytes = std::fs::read(save).unwrap();
            let collection = read(&bytes).unwrap();
            for marker in read_markers(&bytes, &collection).unwrap() {
                let name = String::from_utf8_lossy(marker.fields[0])
                    .trim_end_matches('\0')
                    .to_owned();
                if is_trackside(&name) {
                    continue;
                }
                let [x, z] = extents.half_extent(&name);
                assert!(
                    extents.half.contains_key(&name),
                    "{var}: {name} has no grid extent (fell back to {x} x {z})"
                );
            }
        }
    }

    /// Against a save: the drawn stations and the site use the same markers.
    #[test]
    fn the_saves_station_buildings_have_matching_site_footprints() {
        let Some(path) = std::env::var_os("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping the station marks");
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        let extents = Extents::declared();
        let marks = station_marks(&bytes, &extents).expect("markers read");
        assert!(!marks.is_empty(), "the track fixture has stations");
        assert!(marks.iter().all(|m| is_station(&m.building_type)));
        let site = site_from_save(&bytes, &extents).unwrap();
        let collection = read(&bytes).unwrap();
        let markers = read_markers(&bytes, &collection).unwrap();
        for mark in &marks {
            let obstacle = site
                .footprints
                .iter()
                .find(|f| f.slot == mark.slot)
                .unwrap();
            assert_eq!(obstacle.building_type, mark.building_type);
            assert_eq!(
                obstacle.polygon,
                rectangle(mark.centre, mark.heading, mark.half_extent)
            );
            let marker = markers.iter().find(|m| m.slot == mark.slot).unwrap();
            assert_eq!(
                mark.centre,
                [f64::from(marker.position[0]), f64::from(marker.position[2])]
            );
            assert_eq!(mark.heading, f64::from(marker.rotation[1]));
        }
    }

    #[test]
    fn classifies_trackside_building_names() {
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
        let house = footprint(
            &marker(b"TudorHouse02\0", [920.0, 5.0, 1840.0], 0.0),
            &Extents::declared(),
        )
        .unwrap();
        assert_eq!(house.building_type, "TudorHouse02");
        assert_eq!(house.slot, 7);
        let none = Extents::declared();
        assert_eq!(house.provenance, Provenance::Declared);
        assert!(close(house.polygon[0], [874.0, 1794.0]));
        assert!(close(house.polygon[2], [966.0, 1886.0]));
        assert!(footprint(&marker(b"ServiceTower\0", [920.0, 5.0, 1840.0], 0.0), &none).is_some());
        assert!(footprint(
            &marker(b"VictorianStationMed\0", [920.0, 5.0, 1840.0], 0.0),
            &none
        )
        .is_some());
        assert!(footprint(&marker(b"Coalmine\0", [f32::NAN, 5.0, 1840.0], 0.0), &none).is_none());
        assert!(footprint(
            &marker(b"Coalmine\0", [920.0, 5.0, 1840.0], f32::INFINITY),
            &none
        )
        .is_none());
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
