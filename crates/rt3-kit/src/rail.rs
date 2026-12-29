//! Rail infrastructure collections: stations, cars, trains, track and track
//! lines.
//!
//! Tags, record sizes and framings are established in issue #62 from the
//! original reader (`RT3.exe FUN_00443a50`) and a populated save. Stations,
//! trains and track lines use the fixed-record collection; cars and track use
//! the sparse blob collection. Each section may carry an opaque trailer block
//! between its ending tags; its meaning is not inferred.

use crate::buildings::BuildingMarker;
use crate::fixed::{self, FixedBlobCollection, FixedBlobRecord, Spec as FixedSpec};
use crate::sparse::{
    self, SparseBlobCollection, SparseBlobRecord, Spec as SparseSpec, AS_THE_FILE_HAS_ROOM,
};

pub const STATION_RECORD_BYTES: usize = 1549;
pub const TRAIN_RECORD_BYTES: usize = 473;
pub const TRACK_LINE_RECORD_BYTES: usize = 36;

/// A station's number is kept in 16 bits, in the cells (`+0xd4`, read at `0x0042bc24`)
/// and in the orders of trains (`+0x29`, written at `0x00408db4`). Those of trains, cars,
/// track and its lines are kept in 32 (#533).
const MOST_STATIONS: usize = 1 << 16;

pub fn stations(bytes: &[u8]) -> Option<FixedBlobCollection> {
    fixed::read(
        bytes,
        FixedSpec {
            outer: 0x332a,
            inner: 0x4a9d,
            record_bytes: STATION_RECORD_BYTES,
            header_record_bytes: STATION_RECORD_BYTES as u32,
            alternate_record_bytes: None,
            nominal_slots: 10,
            header_word: fixed::HeaderWord::Fixed(0),
            max_capacity: MOST_STATIONS,
            end_tags: 2,
            trailer: true,
            end: [0x4a3a, 0x4a3b],
        },
    )
}

/// The on-disk database slots associated with a station record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StationLinks {
    pub station_slot: u32,
    pub building_slot: u32,
    pub track_slot: Option<u32>,
}

/// The station's saved database slot and the bytes before its name terminator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StationName<'a> {
    pub station_slot: u32,
    pub name_bytes: &'a [u8],
}

/// Reads a nonempty name bounded by the next known field in the station record.
/// The saved bytes are returned directly so callers can choose an encoding.
pub fn station_name(record: &FixedBlobRecord) -> Option<StationName<'_>> {
    let station_slot = station_slot(record)?;
    let field = &record.data[0x46b..0x4a8];
    let end = field.iter().position(|&byte| byte == 0)?;
    (end > 0).then_some(StationName {
        station_slot,
        name_bytes: &field[..end],
    })
}

fn station_slot(record: &FixedBlobRecord) -> Option<u32> {
    if record.data.len() != STATION_RECORD_BYTES {
        return None;
    }
    decode_optional_slot(slot_word(&record.data, 0)?).flatten()
}

/// Decodes the station record's forward links. Slots are database indices.
/// The referenced building and track collections can be checked separately.
pub fn station_links(record: &FixedBlobRecord) -> Option<StationLinks> {
    let station_slot = station_slot(record)?;
    let bytes = &record.data;
    let building_slot = decode_optional_slot(slot_word(bytes, 4)?).flatten()?;
    let track_slot = station_track_slot(record)?;
    Some(StationLinks {
        station_slot,
        building_slot,
        track_slot,
    })
}

fn station_track_slot(record: &FixedBlobRecord) -> Option<Option<u32>> {
    decode_optional_slot(slot_word(&record.data, 8)?)
}

pub fn cars(bytes: &[u8]) -> Option<SparseBlobCollection> {
    sparse::read_with_limit(
        bytes,
        SparseSpec {
            outer: 0x332b,
            inner: 0x4a39,
            end: 0x4a3a,
            preamble: None,
            blob_bytes: None,
            trailer_end: Some(0x4a3b),
            header2: Some(10),
            header3: Some(20),
        },
        AS_THE_FILE_HAS_ROOM,
    )
}

const SHORT_TRAIN_RECORD_BYTES: usize = 469;
const TRAIN_DESTINATION_BYTES: usize = 51;

pub fn trains(bytes: &[u8]) -> Option<FixedBlobCollection> {
    fixed::read(
        bytes,
        FixedSpec {
            outer: 0x32cd,
            inner: 0x5209,
            record_bytes: TRAIN_RECORD_BYTES,
            header_record_bytes: TRAIN_RECORD_BYTES as u32,
            alternate_record_bytes: Some(SHORT_TRAIN_RECORD_BYTES as u32),
            nominal_slots: 50,
            header_word: fixed::HeaderWord::SerialCounter,
            max_capacity: AS_THE_FILE_HAS_ROOM,
            end_tags: 2,
            trailer: true,
            end: [0x520a, 0x520b],
        },
    )
}

/// A train destination is a station slot or a direct track waypoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrainDestination {
    Station(u16),
    Track(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrainRoute {
    /// Index into destinations. A negative stored value has no destination index.
    pub current_destination: Option<usize>,
    pub destinations: Vec<TrainDestination>,
}

/// Decodes one route per active train, in record order.
///
/// The caller provides a train collection from [trains]. The decoder checks
/// the route boundaries and destination index. Database slots can be resolved
/// separately against the station and track collections.
pub fn train_routes(collection: &FixedBlobCollection) -> Option<Vec<TrainRoute>> {
    let mut trailer = collection.trailer.as_slice();
    let mut routes = Vec::with_capacity(collection.records.len());
    for record in &collection.records {
        if !matches!(
            record.data.len(),
            SHORT_TRAIN_RECORD_BYTES | TRAIN_RECORD_BYTES
        ) {
            return None;
        }
        let count = usize::try_from(slot_word(&record.data, 4)?).ok()?;
        let current = slot_word(&record.data, 8)? as i32;
        let current_destination = if current < 0 {
            None
        } else {
            let index = usize::try_from(current).ok()?;
            if index >= count {
                return None;
            }
            Some(index)
        };
        trailer = trailer.strip_prefix(&0x5dc1u32.to_le_bytes())?;
        let bytes = count.checked_mul(TRAIN_DESTINATION_BYTES)?;
        let entries = trailer
            .get(..bytes)?
            .as_chunks::<TRAIN_DESTINATION_BYTES>()
            .0;
        trailer = trailer
            .get(bytes..)?
            .strip_prefix(&0x5dc2u32.to_le_bytes())?;
        let destinations = entries
            .iter()
            .map(|entry| {
                if entry[0x28] & 0x80 == 0 {
                    TrainDestination::Station(u16::from_le_bytes([entry[0x29], entry[0x2a]]))
                } else {
                    TrainDestination::Track(u32::from_le_bytes(
                        entry[0x2b..0x2f].try_into().unwrap(),
                    ))
                }
            })
            .collect();
        routes.push(TrainRoute {
            current_destination,
            destinations,
        });
    }
    trailer.is_empty().then_some(routes)
}

/// What a train is told to take on at each of its stops, in the order of [`train_routes`]:
/// the least and the most cars, and which cargo. An entry holds eight choices for single cars at `+0x01`,
/// as many as the byte at `+0x00` says, used where bit 6 of `+0x28` is set and then with the least cars of `+0x21`, the least and the most cars at `+0x22` and `+0x23`,
/// and the one choice for all of them at `+0x24` (`0x004ac6d0`). Bits 5 and 4 of `+0x28` say
/// whether it leaves with a caboose and with a dining car (`0x004acaf0`).
#[allow(clippy::type_complexity)]
pub fn train_stop_settings(
    collection: &FixedBlobCollection,
) -> Option<Vec<Vec<(u8, u8, crate::standing::Choice, [bool; 2])>>> {
    use crate::standing::Choice;
    let mut trailer = collection.trailer.as_slice();
    let mut trains = Vec::with_capacity(collection.records.len());
    for record in &collection.records {
        let count = usize::try_from(slot_word(&record.data, 4)?).ok()?;
        let bytes = count.checked_mul(TRAIN_DESTINATION_BYTES)?;
        let entries = trailer.get(4..4 + bytes)?;
        trailer = trailer.get(8 + bytes..)?;
        let stops = entries.as_chunks::<TRAIN_DESTINATION_BYTES>().0;
        let stop = |entry: &[u8; TRAIN_DESTINATION_BYTES]| {
            let by_car = entry[0x28] & 0x40 != 0;
            let cargo = if by_car {
                let mut cars = [0; 8];
                for (nth, car) in cars.iter_mut().enumerate() {
                    *car = slot_word(entry, 1 + 4 * nth)? as i32;
                }
                Choice::ByCar(entry[0].min(8), cars)
            } else {
                Choice::of_number(slot_word(entry, 0x24)? as i32)
            };
            let least = entry[if by_car { 0x21 } else { 0x22 }];
            let extras = [0x20, 0x10].map(|bit| entry[0x28] & bit != 0);
            Some((least, entry[0x23], cargo, extras))
        };
        trains.push(stops.iter().map(stop).collect::<Option<_>>()?);
    }
    Some(trains)
}

/// Run state recorded in the train record.
///
/// The anchor and speed-limit position are in terrain cells. The current
/// speed feeds the original mph display. See `docs/evidence/train-record-fields-v1.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrainRun {
    /// Retained train anchor `(x, z)` at `+0xc4` and `+0xc0`.
    /// Use [`lead_car_position`] for the measured placement on a moving save.
    pub position: [f32; 2],
    /// The current speed, `+0xcc`.
    pub speed: f32,
    /// The running average speed, `+0x3d`.
    pub average_speed: f32,
    /// The track speed limit last evaluated, `+0x55`, with the `(x, z)` where
    /// it was evaluated, `+0x59` and `+0x5d`; `None` for a train that has
    /// never evaluated one (the three words are zero).
    pub speed_limit: Option<(f32, [f32; 2])>,
}

fn float_word(bytes: &[u8], offset: usize) -> Option<f32> {
    let value = f32::from_bits(slot_word(bytes, offset)?);
    value.is_finite().then_some(value)
}

/// Decodes a train record's retained anchor and speed. `None` for a record
/// that is too short or holds a non-finite float in those fields.
pub fn train_run(record: &FixedBlobRecord) -> Option<TrainRun> {
    let data = record.data.as_slice();
    let limit = float_word(data, 0x55)?;
    let spot = [float_word(data, 0x59)?, float_word(data, 0x5d)?];
    Some(TrainRun {
        position: [float_word(data, 0xc4)?, float_word(data, 0xc0)?],
        speed: float_word(data, 0xcc)?,
        average_speed: float_word(data, 0x3d)?,
        speed_limit: (limit != 0.0 || spot != [0.0, 0.0]).then_some((limit, spot)),
    })
}

/// The saved placement of the first car linked by a train, in terrain cells.
/// The train's own position fields can retain an earlier anchor (#140).
pub fn lead_car_position(train: &FixedBlobRecord, cars: &SparseBlobCollection) -> Option<[f32; 2]> {
    let slot = decode_optional_slot(slot_word(&train.data, 0x41)?)??;
    let car = cars.records.iter().find(|car| car.slot == slot as usize)?;
    Some([float_word(&car.data, 0x362)?, float_word(&car.data, 0x366)?])
}

/// A saved destination with its database references resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTrainDestination<'a> {
    Station {
        station: StationName<'a>,
        track_slot: Option<u32>,
    },
    Track {
        track_slot: u32,
    },
}

/// A resolved route in active train order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTrainRoute<'a> {
    pub current_destination: Option<usize>,
    pub destinations: Vec<ResolvedTrainDestination<'a>>,
}

/// Resolves route targets against saved database slots and station names.
///
/// A station can have no attached track. Any referenced track slot must be
/// occupied. Missing or ambiguous station targets fail resolution.
pub fn resolved_train_routes<'a>(
    trains: &FixedBlobCollection,
    stations: &'a FixedBlobCollection,
    track: &SparseBlobCollection,
) -> Option<Vec<ResolvedTrainRoute<'a>>> {
    let tracks: std::collections::BTreeSet<_> =
        track.records.iter().map(|record| record.slot).collect();
    let occupied = |slot: u32| {
        !matches!(slot, 0 | u32::MAX)
            && usize::try_from(slot).is_ok_and(|slot| tracks.contains(&slot))
    };
    let resolve = |destination| match destination {
        TrainDestination::Track(track_slot) => {
            occupied(track_slot).then_some(ResolvedTrainDestination::Track { track_slot })
        }
        TrainDestination::Station(slot) => {
            let mut matches = stations
                .records
                .iter()
                .filter(|record| station_slot(record) == Some(u32::from(slot)));
            let record = matches.next()?;
            if matches.next().is_some() {
                return None;
            }
            let station = station_name(record)?;
            let track_slot = station_track_slot(record)?;
            track_slot
                .is_none_or(occupied)
                .then_some(ResolvedTrainDestination::Station {
                    station,
                    track_slot,
                })
        }
    };
    train_routes(trains)?
        .into_iter()
        .map(|route| {
            let destinations = route
                .destinations
                .into_iter()
                .map(resolve)
                .collect::<Option<_>>()?;
            Some(ResolvedTrainRoute {
                current_destination: route.current_destination,
                destinations,
            })
        })
        .collect()
}

/// A vehicle in the saved train's front-to-back order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedVehicle<'a> {
    pub car_slot: usize,
    /// NUL-trimmed type key used to look up the installed catalogue entry.
    pub type_id: &'a [u8],
    /// The serialized type-database slot, which the original loader rebinds by key.
    pub stored_type_slot: u32,
}

/// The key of the type a car, a tender or a locomotive is of, up to its NUL.
pub fn vehicle_id(car: &SparseBlobRecord) -> Option<&[u8]> {
    let key = car.data.get(0x36a..0x388)?;
    let nul = key.iter().position(|&byte| byte == 0)?;
    (nul != 0).then(|| &key[..nul])
}

/// Reads the vehicle chain for each train in active record order.
///
/// Checks the endpoints and both links of each referenced vehicle. Missing
/// slots, cycles and shared vehicles fail decoding. Unreferenced cars may
/// remain in the collection.
pub fn train_consists<'a>(
    trains: &FixedBlobCollection,
    cars: &'a SparseBlobCollection,
) -> Option<Vec<Vec<SavedVehicle<'a>>>> {
    let mut available = std::collections::BTreeMap::new();
    for car in &cars.records {
        if available.insert(car.slot, &car.data).is_some() {
            return None;
        }
    }

    let mut consists = Vec::with_capacity(trains.records.len());
    for train in &trains.records {
        if !matches!(
            train.data.len(),
            SHORT_TRAIN_RECORD_BYTES | TRAIN_RECORD_BYTES
        ) {
            return None;
        }
        let mut next = decode_optional_slot(slot_word(&train.data, 0x41)?)?;
        let tail = decode_optional_slot(slot_word(&train.data, 0x45)?)?;
        let mut previous = None;
        let mut vehicles = Vec::new();
        while let Some(slot) = next {
            let car_slot = usize::try_from(slot).ok()?;
            let car = available.remove(&car_slot)?;
            if decode_optional_slot(slot_word(car, 0x34e)?)? != previous {
                return None;
            }
            let key = car.get(0x36a..0x388)?;
            let nul = key.iter().position(|&byte| byte == 0)?;
            if nul == 0 {
                return None;
            }
            vehicles.push(SavedVehicle {
                car_slot,
                type_id: &key[..nul],
                stored_type_slot: slot_word(car, 0x388)?,
            });
            previous = next;
            next = decode_optional_slot(slot_word(car, 0x352)?)?;
        }
        if previous != tail {
            return None;
        }
        consists.push(vehicles);
    }
    Some(consists)
}

pub fn track(bytes: &[u8]) -> Option<SparseBlobCollection> {
    sparse::read_with_limit(
        bytes,
        SparseSpec {
            outer: 0x32cf,
            inner: 0x38a5,
            end: 0x38a6,
            preamble: None,
            blob_bytes: None,
            trailer_end: Some(0x38a7),
            header2: None,
            header3: None,
        },
        AS_THE_FILE_HAS_ROOM,
    )
}

/// Decodes the track record's reverse station link at byte offset `0x222`.
///
/// `Some(None)` denotes the stored `-1` sentinel. `None` denotes a
/// missing field or invalid zero slot. A forward link can exist on a
/// station record even when the reverse link is absent.
pub fn track_station_slot(record: &SparseBlobRecord) -> Option<Option<u32>> {
    decode_optional_slot(slot_word(&record.data, 0x222)?)
}

/// Byte offsets of a track piece's four measured corner triples
/// (`docs/evidence/rail-v1.md`, *Measured track footprint correction*).
pub const TRACK_CORNER_OFFSETS: [usize; 4] = [20, 32, 44, 56];

/// A track piece's measured footprint.
///
/// `anchor` is the two-component value at `+12/+16`, the centroid of the
/// corners in components 0 and 2 (world `x` and `z`). The corners start at
/// [`TRACK_CORNER_OFFSETS`]; corners 0–1 form the edge that joins the
/// reversed corners 3–2 of the next piece. The middle component is not
/// decoded (it is consistent with elevation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackFootprint {
    pub anchor: [f32; 2],
    pub corners: [[f32; 3]; 4],
}

impl TrackFootprint {
    /// The piece axis in world `(x, z)`: from the midpoint of the edge of
    /// corners 0–1 to the midpoint of the edge of corners 2–3. Which end is
    /// the front is not decoded; the sign follows the stored corner order.
    pub fn axis(&self) -> [f64; 2] {
        let [a, b, c, d] = self.corners.map(|corner| corner.map(f64::from));
        [
            (c[0] + d[0] - a[0] - b[0]) / 2.0,
            (c[2] + d[2] - a[2] - b[2]) / 2.0,
        ]
    }
}

/// Decodes a track record's anchor and corners; `None` when the blob is
/// short or a value is not finite.
pub fn track_footprint(record: &SparseBlobRecord) -> Option<TrackFootprint> {
    fn word(data: &[u8], offset: usize) -> Option<f32> {
        let value = f32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?);
        value.is_finite().then_some(value)
    }
    let data = &record.data;
    let mut corners = [[0.0f32; 3]; 4];
    for (corner, offset) in corners.iter_mut().zip(TRACK_CORNER_OFFSETS) {
        *corner = [
            word(data, offset)?,
            word(data, offset + 4)?,
            word(data, offset + 8)?,
        ];
    }
    Some(TrackFootprint {
        anchor: [word(data, 12)?, word(data, 16)?],
        corners,
    })
}

/// A station record joined to its building marker and its attached track
/// piece (`docs/evidence/rail-v1.md`, *Station buildings*).
#[derive(Debug, Clone, PartialEq)]
pub struct StationBuilding<'a> {
    pub links: StationLinks,
    /// The marker whose slot is the station's building slot (`+0x04`).
    pub marker: BuildingMarker<'a>,
    /// The footprint of the piece in the station's track slot (`+0x08`);
    /// `None` when the station names no track slot.
    pub track: Option<TrackFootprint>,
}

/// Joins every saved station to its building marker and attached track piece.
///
/// `None` when a collection does not read, or when a station names a building
/// slot with no marker or a track slot with no readable piece: the join is
/// total or absent.
pub fn station_buildings(bytes: &[u8]) -> Option<Vec<StationBuilding<'_>>> {
    let stations = stations(bytes)?;
    if stations.records.is_empty() {
        return Some(Vec::new());
    }
    let buildings = crate::buildings::read(bytes)?;
    let markers = crate::buildings::read_markers(bytes, &buildings)?;
    let track = track(bytes)?;
    stations
        .records
        .iter()
        .map(|record| {
            let links = station_links(record)?;
            let marker = markers
                .iter()
                .find(|marker| marker.slot == links.building_slot as usize)?
                .clone();
            let track = match links.track_slot {
                None => None,
                Some(slot) => Some(track_footprint(
                    track
                        .records
                        .iter()
                        .find(|piece| piece.slot == slot as usize)?,
                )?),
            };
            Some(StationBuilding {
                links,
                marker,
                track,
            })
        })
        .collect()
}

/// What carries a track piece, the i32 at `+0x226` of its record
/// (`docs/evidence/track-structures-v1.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackStructure {
    Ground,
    Bridge(BridgeKind),
    /// `concrete` tells the lining used from 1920 from the brick one.
    Tunnel {
        concrete: bool,
    },
    Overpass,
    /// The piece at which a ramp meets the ground.
    RampFoot,
    /// A piece of the ramp of a bridge or an overpass.
    Ramp,
}

/// The kind of a bridge, the byte at `+0x219`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BridgeKind {
    /// "Iron" in the track pane, "steel" in the model names.
    Steel,
    Stone,
    Suspension,
    Wood,
}

/// How many tracks a piece carries, the byte at `+0x218`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackLayout {
    Single,
    /// Between a single and a double piece.
    Transition,
    Double,
}

/// The state of a track piece beside its footprint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackState {
    pub structure: TrackStructure,
    pub layout: TrackLayout,
    pub electric: bool,
    /// Rail height at the edge of corners 0–1 and at the edge of corners 2–3.
    pub rail_height: [f32; 2],
    /// The pieces joined at the two ends; which end is which is not decoded.
    pub neighbors: [Option<u32>; 2],
    /// The third piece at a junction.
    pub branch: Option<u32>,
    /// The company that owns the piece.
    pub owner: u16,
    /// What the company paid for the piece, upgrades included. Zero in pieces
    /// the editor laid.
    pub paid: i32,
}

/// Decodes the state of a track record; `None` when the blob is short or a
/// field holds a value outside those known.
pub fn track_state(record: &SparseBlobRecord) -> Option<TrackState> {
    let data = record.data.as_slice();
    let byte = |offset: usize| data.get(offset).copied();
    let structure = match slot_word(data, 0x226)? {
        0 => TrackStructure::Ground,
        1 => TrackStructure::Bridge(match byte(0x219)? {
            0 => BridgeKind::Steel,
            1 => BridgeKind::Stone,
            2 => BridgeKind::Suspension,
            3 => BridgeKind::Wood,
            _ => return None,
        }),
        2 => TrackStructure::Tunnel {
            concrete: match byte(0x251)? {
                0 => false,
                1 => true,
                _ => return None,
            },
        },
        3 => TrackStructure::Overpass,
        12 => TrackStructure::RampFoot,
        13 => TrackStructure::Ramp,
        _ => return None,
    };
    let layout = match byte(0x218)? {
        1 => TrackLayout::Single,
        2 => TrackLayout::Transition,
        4 => TrackLayout::Double,
        _ => return None,
    };
    let link = |offset: usize| decode_optional_slot(slot_word(data, offset)?);
    Some(TrackState {
        structure,
        layout,
        electric: byte(0x44)? != 0,
        rail_height: [float_word(data, 0x1f1)?, float_word(data, 0x1ed)?],
        neighbors: [link(0x206)?, link(0x20a)?],
        branch: link(0x20e)?,
        owner: u16::from_le_bytes([byte(0x22e)?, byte(0x22f)?]),
        paid: slot_word(data, 0x230)? as i32,
    })
}

/// The names of the 3D models attached to each track piece, in record order,
/// from the trailer of the track collection. `None` when an entry does not
/// read or bytes are left over.
pub fn track_models(track: &SparseBlobCollection) -> Option<Vec<Vec<&str>>> {
    /// Bytes after a model's names; not decoded.
    const POSE_BYTES: usize = 30;

    fn take<'a>(rest: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
        let (head, tail) = rest.split_at_checked(count)?;
        *rest = tail;
        Some(head)
    }
    fn tag(rest: &mut &[u8], value: u32) -> Option<()> {
        (take(rest, 4)? == value.to_le_bytes()).then_some(())
    }
    fn name<'a>(rest: &mut &'a [u8]) -> Option<&'a str> {
        let count = usize::from(take(rest, 1)?[0]);
        std::str::from_utf8(take(rest, count)?.strip_suffix(&[0])?).ok()
    }

    let mut rest = track.trailer.as_slice();
    take(&mut rest, 4)?;
    let mut pieces = Vec::new();
    for _ in &track.records {
        // A count, then the index of the overhead line's model or -1.
        let head = take(&mut rest, 3)?;
        let mut models = Vec::new();
        for _ in 0..u16::from_le_bytes([head[0], head[1]]) {
            tag(&mut rest, 0x55f1)?;
            take(&mut rest, 2)?;
            models.push(name(&mut rest)?);
            name(&mut rest)?;
            tag(&mut rest, 0x55f2)?;
            take(&mut rest, POSE_BYTES)?;
        }
        pieces.push(models);
    }
    rest.is_empty().then_some(pieces)
}

/// The masts that stand on the pieces of a map or a save, by the piece's slot: whether each is
/// the one for a line's first piece, *R*. `None` as for [`track_models`].
pub fn track_masts(track: &SparseBlobCollection) -> Option<std::collections::BTreeMap<u32, bool>> {
    let models = track_models(track)?;
    let mast = |(record, models): (&SparseBlobRecord, Vec<&str>)| {
        let mut names = models.into_iter().filter(|name| name.contains("Catenary"));
        let slot = u32::try_from(record.slot).ok()?;
        Some((slot, names.next()?.starts_with('R')))
    };
    Some(track.records.iter().zip(models).filter_map(mast).collect())
}

fn slot_word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn decode_optional_slot(slot: u32) -> Option<Option<u32>> {
    match slot {
        0 => None,
        u32::MAX => Some(None),
        slot => Some(Some(slot)),
    }
}

pub fn track_lines(bytes: &[u8]) -> Option<FixedBlobCollection> {
    fixed::read(
        bytes,
        FixedSpec {
            outer: 0x32d3,
            inner: 0x396d,
            record_bytes: TRACK_LINE_RECORD_BYTES,
            header_record_bytes: 74,
            alternate_record_bytes: None,
            nominal_slots: 100,
            header_word: fixed::HeaderWord::Fixed(0),
            max_capacity: AS_THE_FILE_HAS_ROOM,
            end_tags: 1,
            trailer: false,
            end: [0x396e, 0],
        },
    )
}

/// Byte offset of the piece origin (three f32) in a track record blob.
pub const TRACK_ORIGIN_OFFSET: usize = 12;
/// An origin step above this many units starts a new run.
pub const RUN_BREAK_UNITS: f32 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub struct TrackPiece {
    pub origin: [f32; 3],
}

/// A declared connectivity graph over decoded track piece origins.
///
/// Runs split where consecutive origins are more than [`RUN_BREAK_UNITS`]
/// apart; run ends within one median piece step are joined. The rule is a
/// declared model of connectivity, not a recovered game semantic.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackGraph {
    pub pieces: Vec<TrackPiece>,
    pub runs: Vec<std::ops::Range<usize>>,
    pub joins: Vec<(usize, usize)>,
    pub piece_length: f32,
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Distance between two pieces' anchors (origin components 0 and 1).
fn planar_distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}

impl TrackGraph {
    /// Builds the graph from a parsed track collection.
    pub fn from_collection(track: &SparseBlobCollection) -> Option<Self> {
        let mut pieces = Vec::new();
        pieces.try_reserve_exact(track.records.len()).ok()?;
        for record in &track.records {
            let raw = record
                .data
                .get(TRACK_ORIGIN_OFFSET..TRACK_ORIGIN_OFFSET + 12)?;
            let origin = [
                f32::from_le_bytes(raw[0..4].try_into().ok()?),
                f32::from_le_bytes(raw[4..8].try_into().ok()?),
                f32::from_le_bytes(raw[8..12].try_into().ok()?),
            ];
            if !origin.iter().all(|value| value.is_finite()) {
                return None;
            }
            pieces.push(TrackPiece { origin });
        }
        Some(Self::from_pieces(pieces))
    }

    /// Splits runs and joins run ends under the declared rule.
    pub fn from_pieces(pieces: Vec<TrackPiece>) -> Self {
        let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
        if !pieces.is_empty() {
            let mut start = 0;
            for index in 1..pieces.len() {
                if distance(pieces[index - 1].origin, pieces[index].origin) > RUN_BREAK_UNITS {
                    runs.push(start..index);
                    start = index;
                }
            }
            runs.push(start..pieces.len());
        }

        let mut steps: Vec<f32> = Vec::new();
        for run in &runs {
            for index in run.start + 1..run.end {
                steps.push(distance(pieces[index - 1].origin, pieces[index].origin));
            }
        }
        steps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let piece_length = if steps.is_empty() {
            0.0
        } else {
            steps[steps.len() / 2]
        };

        // Two runs join where an end of one lies within one piece length of
        // an end of the other, measured on the anchor (components 0 and 1:
        // the third component is a corner of the piece, which changes with
        // the direction the piece was laid in). The save lists a run in the
        // direction it was built, so a line built from its far end comes
        // out as runs that meet end to end or start to start; the rule does
        // not depend on the direction. The end-to-start pairs come first.
        let mut joins: Vec<(usize, usize)> = Vec::new();
        if piece_length > 0.0 {
            let mut join = |x: usize, y: usize| {
                let seen = joins
                    .iter()
                    .any(|&(p, q)| (p, q) == (x, y) || (p, q) == (y, x));
                if !seen && planar_distance(pieces[x].origin, pieces[y].origin) <= piece_length {
                    joins.push((x, y));
                }
            };
            for a in 0..runs.len() {
                for b in a + 1..runs.len() {
                    let (a_start, a_end) = (runs[a].start, runs[a].end - 1);
                    let (b_start, b_end) = (runs[b].start, runs[b].end - 1);
                    join(a_end, b_start);
                    join(b_end, a_start);
                    join(a_start, b_start);
                    join(a_end, b_end);
                }
            }
        }

        Self {
            pieces,
            runs,
            joins,
            piece_length,
        }
    }

    /// Edges: consecutive pieces within a run, plus the declared joins.
    pub fn edges(&self) -> Vec<(usize, usize)> {
        let mut edges = Vec::new();
        for run in &self.runs {
            for index in run.start + 1..run.end {
                edges.push((index - 1, index));
            }
        }
        edges.extend(self.joins.iter().copied());
        edges
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn push_u32(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_le_bytes());
    }

    fn header(
        out: &mut Vec<u8>,
        outer: u32,
        inner: u32,
        record: u32,
        nominal: u32,
        capacity: u32,
        active: u32,
    ) {
        for word in [outer, inner, 1, record, nominal, 4, capacity, active, 0] {
            push_u32(out, word);
        }
        for level in 0..4 {
            push_u32(out, u32::from(level == 0));
            push_u32(out, 0);
            push_u32(out, 0);
        }
    }

    /// Distance in world `(x, z)` from a footprint's anchor to the centroid
    /// of its four corners.
    fn horizontal_center_error(piece: &TrackFootprint) -> f64 {
        let [center_x, center_z] = [0, 2].map(|axis| {
            let sum: f64 = piece
                .corners
                .iter()
                .map(|point| f64::from(point[axis]))
                .sum();
            sum / 4.0
        });
        (f64::from(piece.anchor[0]) - center_x).hypot(f64::from(piece.anchor[1]) - center_z)
    }

    #[test]
    fn reads_fixed_framing_with_a_raw_trailer() {
        let mut bytes = vec![0u8; 0x3000];
        header(&mut bytes, 0x332a, 0x4a9d, 4, 10, 3, 2);
        bytes.push(0b101); // slots 0 and 2 active
        bytes.extend_from_slice(&[7; 4]);
        bytes.extend_from_slice(&[9; 4]);
        push_u32(&mut bytes, 0x4a3a);
        bytes.extend_from_slice(b"trailer-bytes");
        push_u32(&mut bytes, 0x4a3b);
        let spec = FixedSpec {
            outer: 0x332a,
            inner: 0x4a9d,
            record_bytes: 4,
            header_record_bytes: 4,
            alternate_record_bytes: None,
            nominal_slots: 10,
            header_word: fixed::HeaderWord::Fixed(0),
            max_capacity: 16,
            end_tags: 2,
            trailer: true,
            end: [0x4a3a, 0x4a3b],
        };
        let collection = fixed::read(&bytes, spec).expect("fixed collection");
        assert_eq!(collection.records.len(), 2);
        assert_eq!(collection.records[0].data, [7; 4]);
        assert_eq!(collection.records[1].data, [9; 4]);
        assert_eq!(collection.trailer, b"trailer-bytes");
        for end in 0..bytes.len() {
            assert!(
                fixed::read(&bytes[..end], spec).is_none(),
                "accepted prefix {end}"
            );
        }
    }

    #[test]
    fn reads_sparse_framing_with_variable_blobs_and_a_trailer() {
        let mut bytes = vec![0u8; 0x3000];
        for word in [0x332b, 0x4a39, 0, 6, 10, 20, 3, 2, 0] {
            push_u32(&mut bytes, word);
        }
        for level in 0..4 {
            push_u32(&mut bytes, u32::from(level == 0));
            push_u32(&mut bytes, 0);
            push_u32(&mut bytes, 0);
        }
        bytes.push(0b100); // slots 0 and 1 active
        for (prefix, data) in [(1u8, [2u8, 3].as_slice()), (4, [5, 6, 7].as_slice())] {
            bytes.extend_from_slice(&[prefix; 6]);
            bytes.extend_from_slice(&(data.len() as u16).to_le_bytes());
            bytes.extend_from_slice(data);
        }
        push_u32(&mut bytes, 0x38a6);
        bytes.extend_from_slice(b"car-trailer");
        push_u32(&mut bytes, 0x38a7);
        let spec = SparseSpec {
            outer: 0x332b,
            inner: 0x4a39,
            end: 0x38a6,
            preamble: None,
            blob_bytes: None,
            trailer_end: Some(0x38a7),
            header2: Some(10),
            header3: Some(20),
        };
        let collection = sparse::read(&bytes, spec).expect("sparse collection");
        assert_eq!(collection.records.len(), 2);
        assert_eq!(collection.records[0].data, [2, 3]);
        assert_eq!(collection.records[1].data, [5, 6, 7]);
        assert_eq!(collection.trailer, b"car-trailer");
        for end in 0..bytes.len() {
            assert!(
                sparse::read(&bytes[..end], spec).is_none(),
                "accepted prefix {end}"
            );
        }
    }

    #[test]
    fn reads_single_tag_track_line_like_collection() {
        let mut bytes = vec![0u8; 0x3000];
        header(&mut bytes, 0x32d3, 0x396d, 74, 100, 100, 1);
        bytes.resize(bytes.len() + 13, 0); // capacity 100 mask
        bytes.extend_from_slice(&[0x2a; 36]);
        push_u32(&mut bytes, 0x396e);
        let collection = track_lines(&bytes).expect("track-line collection");
        assert_eq!(collection.records.len(), 1);
        assert_eq!(collection.records[0].data.len(), 36);
        assert!(collection.trailer.is_empty());
    }

    #[test]
    fn reads_all_track_sections_from_the_populated_fixture() {
        let Ok(path) = std::env::var("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping populated track fixture check");
            return;
        };
        let path = std::path::PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            let candidate = repo.join(&path);
            if candidate.exists() {
                candidate
            } else {
                path
            }
        };
        let bytes = fs::read(&path).expect("track fixture");
        let stations = stations(&bytes).expect("station collection");
        let cars = cars(&bytes).expect("car collection");
        let trains = trains(&bytes).expect("train collection");
        let track = track(&bytes).expect("track collection");
        let track_lines = track_lines(&bytes).expect("track-line collection");
        assert_eq!(stations.records.len(), 3);
        assert_eq!(cars.records.len(), 4);
        assert_eq!(trains.records.len(), 1);
        assert_eq!(track.records.len(), 61);
        assert_eq!(track_lines.records.len(), 5);
        assert_eq!(
            check_station_links("populated save", &bytes, &stations, &track, &[]),
            [
                StationLinks {
                    station_slot: 1,
                    building_slot: 511,
                    track_slot: Some(3),
                },
                StationLinks {
                    station_slot: 2,
                    building_slot: 512,
                    track_slot: Some(8),
                },
                StationLinks {
                    station_slot: 3,
                    building_slot: 513,
                    track_slot: Some(23),
                },
            ]
        );
        assert_eq!(
            stations
                .records
                .iter()
                .map(station_name)
                .collect::<Option<Vec<_>>>()
                .unwrap(),
            [
                StationName {
                    station_slot: 1,
                    name_bytes: b"Bath"
                },
                StationName {
                    station_slot: 2,
                    name_bytes: b"Gloucester"
                },
                StationName {
                    station_slot: 3,
                    name_bytes: b"Bath Service Tower"
                },
            ]
        );
        assert_eq!(stations.trailer.len(), 867);
        assert_eq!(
            check_station_trailer_framing("populated save", &stations),
            [261, 228, 378]
        );
        let consists = train_consists(&trains, &cars).expect("populated save consist");
        assert_eq!(
            consists,
            [vec![
                SavedVehicle {
                    car_slot: 1,
                    type_id: b"PlanetL",
                    stored_type_slot: 107
                },
                SavedVehicle {
                    car_slot: 2,
                    type_id: b"PlanetT",
                    stored_type_slot: 108
                },
                SavedVehicle {
                    car_slot: 3,
                    type_id: b"FlatA",
                    stored_type_slot: 71
                },
                SavedVehicle {
                    car_slot: 4,
                    type_id: b"BoxA",
                    stored_type_slot: 20
                },
            ]]
        );
        assert_eq!(cars.trailer.len(), 718);
        assert_eq!(trains.trailer.len(), 110);
        let routes = train_routes(&trains).expect("populated save train routes");
        assert_eq!(routes.len(), 1);
        assert!(routes[0].current_destination.is_some());
        assert_eq!(
            routes[0].destinations,
            [TrainDestination::Station(1), TrainDestination::Station(2)]
        );
        assert_eq!(track.trailer.len(), 339);
        assert!(track_lines.trailer.is_empty());
    }

    #[test]
    fn decodes_train_destination_kinds_and_rejects_bad_routes() {
        let make = |record_bytes, serial: u32| {
            let mut bytes = vec![0; 0x3000];
            header(&mut bytes, 0x32cd, 0x5209, record_bytes, 50, 50, 1);
            // This serial counter may exceed both the active count and capacity.
            bytes[0x3020..0x3024].copy_from_slice(&serial.to_le_bytes());
            bytes.extend_from_slice(&[0xfd, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
            let mut record = vec![0; record_bytes as usize];
            record[4..8].copy_from_slice(&2u32.to_le_bytes());
            bytes.extend_from_slice(&record);
            push_u32(&mut bytes, 0x520a);
            push_u32(&mut bytes, 0x5dc1);
            let mut station = [0; TRAIN_DESTINATION_BYTES];
            station[0x29..0x2b].copy_from_slice(&5u16.to_le_bytes());
            bytes.extend_from_slice(&station);
            let mut way = [0; TRAIN_DESTINATION_BYTES];
            way[0x28] = 0x80;
            way[0x2b..0x2f].copy_from_slice(&123u32.to_le_bytes());
            bytes.extend_from_slice(&way);
            push_u32(&mut bytes, 0x5dc2);
            push_u32(&mut bytes, 0x520b);
            bytes
        };
        for (width, serial) in [(469, 1), (473, 200)] {
            let mut collection = trains(&make(width, serial)).expect("train collection");
            assert_eq!(collection.records[0].data.len(), width as usize);
            assert_eq!(
                train_routes(&collection),
                Some(vec![TrainRoute {
                    current_destination: Some(0),
                    destinations: vec![TrainDestination::Station(5), TrainDestination::Track(123)],
                }])
            );
            let mut station = vec![0; STATION_RECORD_BYTES];
            station[..4].copy_from_slice(&5u32.to_le_bytes());
            station[8..12].fill(0xff);
            station[0x46b..0x471].copy_from_slice(b"Depot\0");
            let mut stations = FixedBlobCollection {
                section_offset: 0,
                capacity: 6,
                records: vec![FixedBlobRecord { data: station }],
                end_offset: 0,
                trailer: Vec::new(),
            };
            let mut track = SparseBlobCollection {
                section_offset: 0,
                capacity: 124,
                records: vec![SparseBlobRecord {
                    slot: 123,
                    prefix: [0; 6],
                    data: Vec::new(),
                }],
                end_offset: 0,
                trailer: Vec::new(),
            };
            assert_eq!(
                resolved_train_routes(&collection, &stations, &track),
                Some(vec![ResolvedTrainRoute {
                    current_destination: Some(0),
                    destinations: vec![
                        ResolvedTrainDestination::Station {
                            station: StationName {
                                station_slot: 5,
                                name_bytes: b"Depot"
                            },
                            track_slot: None,
                        },
                        ResolvedTrainDestination::Track { track_slot: 123 },
                    ],
                }])
            );
            stations.records.push(stations.records[0].clone());
            assert!(resolved_train_routes(&collection, &stations, &track).is_none());
            stations.records.pop();
            stations.records[0].data[8..12].copy_from_slice(&u32::from(122u16).to_le_bytes());
            assert!(resolved_train_routes(&collection, &stations, &track).is_none());
            stations.records[0].data[8..12].fill(0xff);
            track.records.clear();
            assert!(resolved_train_routes(&collection, &stations, &track).is_none());

            let mut short = collection.clone();
            short.trailer.pop();
            assert!(train_routes(&short).is_none());
            let mut surplus = collection.clone();
            surplus.trailer.push(0);
            assert!(train_routes(&surplus).is_none());
            let mut bad_frame = collection.clone();
            bad_frame.trailer[0] ^= 1;
            assert!(train_routes(&bad_frame).is_none());
            let mut overcount = collection.clone();
            overcount.records[0].data[4..8].fill(0xff);
            assert!(train_routes(&overcount).is_none());
            collection.records[0].data[8..12].copy_from_slice(&2u32.to_le_bytes());
            assert!(train_routes(&collection).is_none());
        }
        assert!(trains(&make(470, 1)).is_none());
    }

    #[test]
    fn reads_consists_in_link_order_and_rejects_bad_links() {
        let car = |slot, previous: u32, next: u32| {
            let mut data = vec![0; 980];
            data[0x34e..0x352].copy_from_slice(&previous.to_le_bytes());
            data[0x352..0x356].copy_from_slice(&next.to_le_bytes());
            data[0x36a..0x36e].copy_from_slice(b"key\0");
            data[0x388..0x38c].copy_from_slice(&18u32.to_le_bytes());
            SparseBlobRecord {
                slot,
                prefix: [0; 6],
                data,
            }
        };
        let mut data = vec![0; SHORT_TRAIN_RECORD_BYTES];
        data[0x41..0x45].copy_from_slice(&9u32.to_le_bytes());
        data[0x45..0x49].copy_from_slice(&2u32.to_le_bytes());
        let mut trains = FixedBlobCollection {
            section_offset: 0,
            capacity: 10,
            records: vec![FixedBlobRecord { data }],
            end_offset: 0,
            trailer: Vec::new(),
        };
        let mut cars = SparseBlobCollection {
            section_offset: 0,
            capacity: 10,
            records: vec![car(2, 9, u32::MAX), car(9, u32::MAX, 2)],
            end_offset: 0,
            trailer: Vec::new(),
        };
        let slots = |vehicles: &[SavedVehicle<'_>]| {
            vehicles
                .iter()
                .map(|vehicle| vehicle.car_slot)
                .collect::<Vec<_>>()
        };
        assert_eq!(slots(&train_consists(&trains, &cars).unwrap()[0]), [9, 2]);

        let mut broken = cars.clone();
        broken.records[0].data[0x352..0x356].copy_from_slice(&9u32.to_le_bytes());
        assert!(train_consists(&trains, &broken).is_none());
        let mut broken = cars.clone();
        broken.records[0].data[0x34e..0x352].fill(0xff);
        assert!(train_consists(&trains, &broken).is_none());
        let mut broken = cars.clone();
        broken.records[0].data[0x36a..0x388].fill(b'x');
        assert!(train_consists(&trains, &broken).is_none());
        let mut broken = cars.clone();
        broken.records[0].data.truncate(0x38b);
        assert!(train_consists(&trains, &broken).is_none());
        let mut broken = cars.clone();
        broken.records.pop();
        assert!(train_consists(&trains, &broken).is_none());

        trains.records.push(trains.records[0].clone());
        assert!(train_consists(&trains, &cars).is_none());
        trains.records.pop();
        trains.records[0].data[0x45..0x49].copy_from_slice(&9u32.to_le_bytes());
        assert!(train_consists(&trains, &cars).is_none());
        trains.records[0].data[0x41..0x49].fill(0xff);
        cars.records.clear();
        assert!(train_consists(&trains, &cars).unwrap()[0].is_empty());
    }

    #[test]
    fn decodes_train_routes_and_consists_in_shipped_maps() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping shipped train route check");
            return;
        };
        let home = std::path::PathBuf::from(home);
        let mut widths = [0; 2];
        let mut populated = Vec::new();
        let catalogue = crate::typed::scan_family(
            &home.join("Data/EngineTypes"),
            "car",
            crate::typed::CarType::parse,
        );
        assert!(catalogue.failures.is_empty());
        for directory in ["maps", "Data/Tutorial"] {
            for entry in fs::read_dir(home.join(directory)).expect("map directory") {
                let path = entry.expect("map directory entry").path();
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("gmp"))
                {
                    continue;
                }
                let name = path.file_stem().unwrap().to_string_lossy();
                let bytes = fs::read(&path).unwrap_or_else(|_| panic!("read {name}"));
                let collection =
                    trains(&bytes).unwrap_or_else(|| panic!("{name}: train collection"));
                let width = slot_word(&bytes, collection.section_offset + 12).unwrap();
                widths[usize::from(width == 473)] += 1;
                let routes =
                    train_routes(&collection).unwrap_or_else(|| panic!("{name}: train routes"));
                let cars = cars(&bytes).unwrap_or_else(|| panic!("{name}: car collection"));
                let consists = train_consists(&collection, &cars)
                    .unwrap_or_else(|| panic!("{name}: consists"));
                let vehicles = consists.iter().flatten();
                assert_eq!(
                    vehicles.clone().count(),
                    cars.records.len(),
                    "{name}: linked cars"
                );
                for vehicle in vehicles {
                    assert!(
                        catalogue.records.iter().any(|(_, car)| {
                            car.id_name.as_bytes().eq_ignore_ascii_case(vehicle.type_id)
                        }),
                        "{name}: unresolved car type in slot {}",
                        vehicle.car_slot
                    );
                }
                if routes.is_empty() {
                    continue;
                }
                let stations =
                    stations(&bytes).unwrap_or_else(|| panic!("{name}: station collection"));
                let track = track(&bytes).unwrap_or_else(|| panic!("{name}: track collection"));
                let resolved = resolved_train_routes(&collection, &stations, &track)
                    .unwrap_or_else(|| panic!("{name}: resolved train routes"));
                assert_eq!(routes.len(), resolved.len(), "{name}: resolved route count");
                for (route, resolved) in routes.iter().zip(resolved) {
                    assert_eq!(
                        route.current_destination.is_none(),
                        route.destinations.is_empty(),
                        "{name}: current destination"
                    );
                    assert_eq!(
                        route.current_destination, resolved.current_destination,
                        "{name}"
                    );
                    assert_eq!(
                        route.destinations.len(),
                        resolved.destinations.len(),
                        "{name}"
                    );
                    for (target, destination) in
                        route.destinations.iter().zip(resolved.destinations)
                    {
                        let (
                            TrainDestination::Station(slot),
                            ResolvedTrainDestination::Station {
                                station,
                                track_slot: Some(_),
                            },
                        ) = (target, destination)
                        else {
                            panic!("{name}: expected attached station destination");
                        };
                        assert_eq!(
                            station.station_slot,
                            u32::from(*slot),
                            "{name}: saved station slot"
                        );
                    }
                }
                populated.push((
                    name.into_owned(),
                    width,
                    routes.len(),
                    collection.trailer.len(),
                    routes
                        .iter()
                        .map(|route| route.destinations.len())
                        .sum::<usize>(),
                    cars.records.len(),
                ));
            }
        }
        assert_eq!(widths, [12, 31]);
        populated.sort_unstable();
        let actual: Vec<_> = populated
            .iter()
            .map(|(name, width, trains, trailer, stops, cars)| {
                (name.as_str(), *width, *trains, *trailer, *stops, *cars)
            })
            .collect();
        assert_eq!(
            actual,
            [
                ("East Coast, USA", 473, 4, 440, 8, 8),
                ("Greenland Growing", 473, 1, 161, 3, 9),
                ("Japan Trembles", 473, 4, 440, 8, 4),
                ("Poland", 469, 3, 534, 10, 6),
                ("Tutorial_2", 473, 12, 1422, 26, 75),
                ("War Effort", 473, 5, 40, 0, 8),
            ]
        );
    }

    fn check_station_links(
        label: &str,
        bytes: &[u8],
        stations: &FixedBlobCollection,
        track: &SparseBlobCollection,
        expected_missing_backlinks: &[(u32, u32)],
    ) -> Vec<StationLinks> {
        let buildings = crate::buildings::read(bytes).expect("building collection");
        let links: Vec<_> = stations
            .records
            .iter()
            .map(|record| station_links(record).expect("station links"))
            .collect();
        let mask_len = (stations.capacity + 8) >> 3;
        let mask_end = stations.end_offset - STATION_RECORD_BYTES * links.len();
        let mask = &bytes[mask_end - mask_len..mask_end];
        let active_slots: Vec<_> = (1..stations.capacity)
            .filter(|&slot| mask[slot / 8] & (1 << (slot % 8)) == 0)
            .map(|slot| slot as u32)
            .collect();
        assert_eq!(
            links
                .iter()
                .map(|link| link.station_slot)
                .collect::<Vec<_>>(),
            active_slots,
            "{label}: saved station slots"
        );

        let mut missing_backlinks = Vec::new();
        for link in &links {
            assert!(
                buildings
                    .records
                    .iter()
                    .any(|building| building.slot == link.building_slot as usize),
                "{label}: missing building slot {}",
                link.building_slot
            );
            let track_slot = link.track_slot.expect("occupied track slot");
            let piece = track
                .records
                .iter()
                .find(|piece| piece.slot == track_slot as usize)
                .unwrap_or_else(|| panic!("{label}: missing track slot {track_slot}"));
            match track_station_slot(piece).expect("track station field") {
                Some(station_slot) => {
                    assert_eq!(station_slot, link.station_slot, "{label}: reverse link")
                }
                None => missing_backlinks.push((link.station_slot, track_slot)),
            }
        }
        assert_eq!(
            missing_backlinks, expected_missing_backlinks,
            "{label}: missing reverse links"
        );
        links
    }

    #[test]
    fn decodes_track_footprints_and_their_axis() {
        let mut data = vec![0u8; 68];
        let mut put = |offset: usize, value: f32| {
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes())
        };
        // A skewed 30 by 10 piece centred at (100, 200): its axis is
        // (18, 24) and its half-width (-4, 3). The offsets are the measured
        // layout, written out rather than taken from the decoder's constant.
        let corners = [
            [87.0, 1.0, 191.0],
            [95.0, 1.5, 185.0],
            [113.0, 2.0, 209.0],
            [105.0, 2.5, 215.0],
        ];
        put(12, 100.0);
        put(16, 200.0);
        for (offset, [x, y, z]) in [20, 32, 44, 56].into_iter().zip(corners) {
            put(offset, x);
            put(offset + 4, y);
            put(offset + 8, z);
        }
        let record = |data: Vec<u8>| SparseBlobRecord {
            slot: 1,
            prefix: [0; 6],
            data,
        };
        let piece = track_footprint(&record(data.clone())).expect("footprint");
        assert_eq!(piece.anchor, [100.0, 200.0]);
        assert_eq!(piece.corners, corners);
        assert_eq!(piece.axis(), [18.0, 24.0]);
        assert_eq!(horizontal_center_error(&piece), 0.0);

        let mut short = data.clone();
        short.truncate(67);
        assert_eq!(track_footprint(&record(short)), None);
        let mut infinite = data;
        infinite[48..52].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(track_footprint(&record(infinite)), None);
    }

    #[test]
    fn decodes_station_links_and_missing_slots() {
        let mut record = FixedBlobRecord {
            data: vec![0; STATION_RECORD_BYTES],
        };
        let mut header = Vec::new();
        for value in [7, 45, u32::MAX] {
            push_u32(&mut header, value);
        }
        record.data[..12].copy_from_slice(&header);
        assert_eq!(
            station_links(&record),
            Some(StationLinks {
                station_slot: 7,
                building_slot: 45,
                track_slot: None,
            })
        );
        record.data[8..12].fill(0);
        assert_eq!(station_links(&record), None);
        record.data.truncate(11);
        assert_eq!(station_links(&record), None);

        let mut piece = SparseBlobRecord {
            slot: 1,
            prefix: [0; 6],
            data: vec![0; 599],
        };
        piece.data[0x222..0x226].copy_from_slice(&7u32.to_le_bytes());
        assert_eq!(track_station_slot(&piece), Some(Some(7)));
        piece.data[0x222..0x226].fill(0xff);
        assert_eq!(track_station_slot(&piece), Some(None));
        piece.data[0x222..0x226].fill(0);
        assert_eq!(track_station_slot(&piece), None);
        piece.data.truncate(0x225);
        assert_eq!(track_station_slot(&piece), None);
    }

    // Offsets of the counts the executable takes from each station record.
    fn check_station_trailer_framing(label: &str, collection: &FixedBlobCollection) -> Vec<usize> {
        fn word(bytes: &[u8], offset: usize) -> u32 {
            u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
        }

        let mut trailer = collection.trailer.as_slice();
        let mut sizes = Vec::new();
        for (index, record) in collection.records.iter().enumerate() {
            assert!(trailer.len() >= 12, "{label}: station trailer {index}");
            assert_eq!(word(trailer, 0), 0x4e21, "{label}: station trailer {index}");
            let count = word(trailer, 4);
            assert_eq!(word(&record.data, 0x462), count, "{label}: six-byte count");

            let five_byte_count = word(&record.data, 0x30) as usize;
            let eight_byte_counts = (0..5)
                .map(|group| word(&record.data, 0x590 + 4 * group) as usize)
                .sum::<usize>();
            let twelve_byte_count = word(&record.data, 0x38) as usize;
            let close = 8
                + 6 * count as usize
                + 15 * five_byte_count
                + 8 * eight_byte_counts
                + 12 * twelve_byte_count;
            assert!(
                close + 4 <= trailer.len(),
                "{label}: station trailer {index} length"
            );
            assert_eq!(
                word(trailer, close),
                0x4e24,
                "{label}: station trailer {index}"
            );
            sizes.push(close + 4);
            trailer = &trailer[close + 4..];
        }
        assert!(trailer.is_empty(), "{label}: surplus station trailer bytes");
        sizes
    }

    #[test]
    fn reads_station_name_bytes_within_the_record_boundary() {
        let mut record = FixedBlobRecord {
            data: vec![0; STATION_RECORD_BYTES],
        };
        record.data[..4].copy_from_slice(&12u32.to_le_bytes());
        assert_eq!(station_name(&record), None);
        record.data[0x46b..0x46e].copy_from_slice(&[b'A', 0xe9, 0]);
        assert_eq!(
            station_name(&record),
            Some(StationName {
                station_slot: 12,
                name_bytes: &[b'A', 0xe9]
            })
        );
        record.data[0x46b..0x4a8].fill(b'x');
        assert_eq!(station_name(&record), None);
        record.data[0x4a7] = 0;
        assert_eq!(station_name(&record).unwrap().name_bytes.len(), 60);
        let mut invalid_slot = record.clone();
        invalid_slot.data[..4].fill(0);
        assert_eq!(station_name(&invalid_slot), None);
        record.data.truncate(0x4a8);
        assert_eq!(station_name(&record), None);
    }

    /// One joined station's measured relation to its track piece.
    #[derive(Debug, Clone, PartialEq)]
    struct StationFit {
        map: String,
        station_slot: u32,
        building_type: String,
        /// Distance in world `(x, z)` from the marker to the piece anchor.
        anchor_distance: f64,
        /// Angle between the predicted local `+X` axis `(cos h, -sin h)` and
        /// the piece axis, modulo π, in radians.
        axis_error: f64,
        /// Sign of the cross product piece axis × (marker - anchor): which
        /// side of the stored corner order the building stands on.
        side: i8,
        /// The marker-to-anchor offset in the building's frame: along the
        /// predicted local `+X` `(cos h, -sin h)` and local `+Z`
        /// `(sin h, cos h)`.
        local: [f64; 2],
    }

    fn station_fits(map: &str, joined: &[StationBuilding<'_>]) -> Vec<StationFit> {
        fn wrap(angle: f64) -> f64 {
            let turn = std::f64::consts::TAU;
            let mut value = angle % turn;
            if value > std::f64::consts::PI {
                value -= turn;
            }
            if value <= -std::f64::consts::PI {
                value += turn;
            }
            value
        }
        joined
            .iter()
            .map(|station| {
                let piece = station.track.expect("attached track piece");
                let [ax, az] = piece.axis();
                let heading = f64::from(station.marker.rotation[1]);
                let axis_error = wrap(2.0 * (-heading - az.atan2(ax))).abs() / 2.0;
                let dx = f64::from(station.marker.position[0]) - f64::from(piece.anchor[0]);
                let dz = f64::from(station.marker.position[2]) - f64::from(piece.anchor[1]);
                let cross = ax * dz - az * dx;
                let (sin, cos) = heading.sin_cos();
                let (ox, oz) = (-dx, -dz);
                let local = [ox * cos - oz * sin, ox * sin + oz * cos];
                StationFit {
                    map: map.to_owned(),
                    station_slot: station.links.station_slot,
                    building_type: String::from_utf8_lossy(station.marker.fields[0])
                        .trim_end_matches('\0')
                        .to_owned(),
                    anchor_distance: dx.hypot(dz),
                    axis_error,
                    side: if cross.abs() < 1e-3 {
                        0
                    } else {
                        cross.signum() as i8
                    },
                    local,
                }
            })
            .collect()
    }

    #[test]
    fn joins_station_buildings_in_shipped_maps() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping shipped station building join");
            return;
        };
        let home = std::path::PathBuf::from(home);
        let mut fits = Vec::new();
        for directory in ["maps", "Data/Tutorial"] {
            for entry in fs::read_dir(home.join(directory)).expect("map directory") {
                let path = entry.expect("map directory entry").path();
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("gmp"))
                {
                    continue;
                }
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                let bytes = fs::read(&path).unwrap_or_else(|_| panic!("read {name}"));
                let stations = stations(&bytes).expect("station collection");
                let joined = station_buildings(&bytes)
                    .unwrap_or_else(|| panic!("{name}: station building join"));
                assert_eq!(joined.len(), stations.records.len(), "{name}: total join");
                fits.extend(station_fits(&name, &joined));
            }
        }
        let mut per_map = std::collections::BTreeMap::<&str, usize>::new();
        for fit in &fits {
            *per_map.entry(fit.map.as_str()).or_default() += 1;
        }
        assert_eq!(
            per_map.into_iter().collect::<Vec<_>>(),
            [
                ("East Coast, USA", 8),
                ("Eastern Canada", 1),
                ("Greenland Growing", 54),
                ("Japan Trembles", 23),
                ("Poland", 14),
                ("Rhodes Unfinished", 1),
                ("Southern Pacific", 38),
                ("Tutorial_2", 20),
                ("War Effort", 63),
            ]
        );
        check_station_fit_relation(&fits);
    }

    /// The local `Z` of the track per building type, off the outliers, over
    /// the shipped maps and the populated save (`rail-v1.md`, *Station
    /// buildings*). Its sign is the side of the building the track is on.
    const TRACK_SIDE_RANGES: [(&str, f64, f64); 14] = [
        ("ClpbrdStationLrg", 72.84, 72.86),
        ("ClpbrdStationMed", 53.64, 53.70),
        ("ClpbrdStationSml", 49.81, 49.92),
        ("KyotoStationLrg", 82.39, 82.44),
        ("Maintenance", -24.99, -24.91),
        ("PersianStationLrg", 86.25, 86.26),
        ("ServiceTower", 28.69, 28.81),
        ("SoWestStationLrg", 74.76, 74.77),
        ("TudorStationLrg", 69.00, 69.03),
        ("TudorStationMed", 57.50, 57.56),
        ("TudorStationSml", 51.76, 51.78),
        ("VictorianStationLrg", 65.16, 65.22),
        ("VictorianStationMed", 57.48, 57.53),
        ("VictorianStationSml", 51.75, 51.78),
    ];

    /// The three off-axis stations and their local `Z`.
    const OFF_AXIS_STATIONS: [(&str, u32, f64); 3] = [
        ("Poland", 1, 96.42),
        ("War Effort", 17, 44.89),
        ("War Effort", 62, -25.08),
    ];

    /// The measured station relation (`rail-v1.md`, *Station buildings*).
    /// For every join: the building is within 96.5 units of its piece's
    /// anchor, and the track is on its type's side of the building. Off the
    /// three named outliers: the predicted local `+X` is parallel to the
    /// piece modulo π within 0.005 rad, the anchor's displacement along local
    /// `X` is below 2.61 units, and the track's local `Z` lies in its type's
    /// range, which one table fixes for every fixture.
    fn check_station_fit_relation(fits: &[StationFit]) {
        let mut outliers = Vec::new();
        for fit in fits {
            assert!(fit.anchor_distance < 96.5, "{fit:?}");
            let &(_, low, high) = TRACK_SIDE_RANGES
                .iter()
                .find(|range| range.0 == fit.building_type)
                .unwrap_or_else(|| panic!("unexpected station building type: {fit:?}"));
            assert_eq!(
                fit.local[1].signum(),
                low.signum(),
                "track side of the building: {fit:?}"
            );
            if let Some(&(map, slot, local_z)) = OFF_AXIS_STATIONS
                .iter()
                .find(|outlier| (outlier.0, outlier.1) == (fit.map.as_str(), fit.station_slot))
            {
                assert!(fit.axis_error >= 0.01, "{fit:?}");
                assert!((fit.local[1] - local_z).abs() < 0.01, "{fit:?}");
                outliers.push((map, slot));
                continue;
            }
            assert!(fit.axis_error < 0.005, "{fit:?}");
            assert!(fit.local[0].abs() < 2.61, "{fit:?}");
            assert!(
                (low..=high).contains(&fit.local[1]),
                "local Z outside {low}..{high}: {fit:?}"
            );
        }
        outliers.sort_unstable();
        let mut named: Vec<_> = OFF_AXIS_STATIONS
            .iter()
            .map(|outlier| (outlier.0, outlier.1))
            .filter(|outlier| fits.iter().any(|fit| fit.map == outlier.0))
            .collect();
        named.sort_unstable();
        assert_eq!(outliers, named, "off-axis outliers");
    }

    #[test]
    fn joins_station_buildings_in_the_populated_save() {
        let Ok(path) = std::env::var("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping populated station building join");
            return;
        };
        let bytes = fs::read(path).expect("populated save");
        let joined = station_buildings(&bytes).expect("station building join");
        let triples: Vec<_> = joined
            .iter()
            .map(|station| {
                (
                    station.links.station_slot,
                    station.marker.slot,
                    station.marker.fields[0],
                    station.links.track_slot,
                )
            })
            .collect();
        assert_eq!(
            triples,
            [
                (1, 511, &b"VictorianStationMed\0"[..], Some(3)),
                (2, 512, &b"VictorianStationMed\0"[..], Some(8)),
                (3, 513, &b"ServiceTower\0"[..], Some(23)),
            ]
        );
        check_station_fit_relation(&station_fits("populated save", &joined));
    }

    #[test]
    fn reads_station_framing_in_shipped_maps() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping shipped station trailer check");
            return;
        };
        let home = std::path::PathBuf::from(home);
        let mut populated = Vec::new();
        let mut maps = 0;
        let mut longest_name = 0;
        for directory in ["maps", "Data/Tutorial"] {
            for entry in fs::read_dir(home.join(directory)).expect("map directory") {
                let path = entry.expect("map directory entry").path();
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("gmp"))
                {
                    continue;
                }
                maps += 1;
                let name = path.file_stem().unwrap().to_string_lossy();
                let bytes = fs::read(&path).unwrap_or_else(|_| panic!("read {name}"));
                let stations =
                    stations(&bytes).unwrap_or_else(|| panic!("{name}: station collection"));
                check_station_trailer_framing(&name, &stations);
                if !stations.records.is_empty() {
                    let track = track(&bytes).unwrap_or_else(|| panic!("{name}: track collection"));
                    let missing = if name == "War Effort" {
                        &[
                            (1, 3),
                            (2, 171),
                            (3, 399),
                            (4, 484),
                            (5, 609),
                            (7, 1507),
                            (8, 2667),
                        ][..]
                    } else {
                        &[]
                    };
                    let links = check_station_links(&name, &bytes, &stations, &track, missing);
                    for (record, link) in stations.records.iter().zip(links) {
                        let decoded = station_name(record).unwrap_or_else(|| {
                            panic!("{name}: station name in slot {}", link.station_slot)
                        });
                        assert_eq!(decoded.station_slot, link.station_slot, "{name}");
                        assert!(
                            decoded
                                .name_bytes
                                .iter()
                                .all(|byte| (32..127).contains(byte)),
                            "{name}"
                        );
                        longest_name = longest_name.max(decoded.name_bytes.len());
                    }
                    populated.push((
                        name.into_owned(),
                        stations.capacity,
                        stations.records.len(),
                        stations.trailer.len(),
                    ));
                }
            }
        }
        assert_eq!(maps, 43);
        assert_eq!(longest_name, 48);
        populated.sort_unstable();
        let measured: Vec<_> = populated
            .iter()
            .map(|(name, slots, records, length)| (name.as_str(), *slots, *records, *length))
            .collect();
        assert_eq!(
            measured,
            [
                ("East Coast, USA", 10, 8, 3111),
                ("Eastern Canada", 10, 1, 318),
                ("Greenland Growing", 70, 54, 13662),
                ("Japan Trembles", 30, 23, 8487),
                ("Poland", 30, 14, 4200),
                ("Rhodes Unfinished", 10, 1, 318),
                ("Southern Pacific", 50, 38, 9174),
                ("Tutorial_2", 30, 20, 8652),
                ("War Effort", 70, 63, 24228),
            ]
        );
    }

    #[test]
    fn splits_runs_and_joins_run_ends() {
        let pieces = vec![
            TrackPiece {
                origin: [0.0, 0.0, 0.0],
            },
            TrackPiece {
                origin: [33.0, 0.0, 0.0],
            },
            TrackPiece {
                origin: [1000.0, 0.0, 0.0],
            },
            TrackPiece {
                origin: [33.0, 33.0, 0.0],
            },
            TrackPiece {
                origin: [66.0, 33.0, 0.0],
            },
        ];
        let graph = TrackGraph::from_pieces(pieces);
        assert_eq!(graph.runs, vec![0..2, 2..3, 3..5]);
        assert!((graph.piece_length - 33.0).abs() < 0.01);
        assert_eq!(graph.joins, vec![(1, 3)]);
        assert_eq!(graph.edges().len(), 3);
    }

    fn train_record_with(fields: &[(usize, f32)]) -> FixedBlobRecord {
        let mut data = vec![0u8; TRAIN_RECORD_BYTES];
        for &(offset, value) in fields {
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        FixedBlobRecord { data }
    }

    #[test]
    fn reads_a_train_records_position_and_speed() {
        let record = train_record_with(&[
            (0xc4, 172.5),
            (0xc0, 90.25),
            (0xcc, 13.5),
            (0x3d, 6.25),
            (0x55, 24.5),
            (0x59, 175.0),
            (0x5d, 101.5),
        ]);
        let run = train_run(&record).expect("run state");
        assert_eq!(run.position, [172.5, 90.25]);
        assert_eq!(run.speed, 13.5);
        assert_eq!(run.average_speed, 6.25);
        assert_eq!(run.speed_limit, Some((24.5, [175.0, 101.5])));
        // A never-run train has no limit; a NaN field is not a run state.
        let fresh = train_run(&train_record_with(&[(0xc4, 1.0), (0xc0, 2.0)])).unwrap();
        assert_eq!(fresh.speed_limit, None);
        assert!(train_run(&train_record_with(&[(0xc4, f32::NAN)])).is_none());
        assert!(train_run(&FixedBlobRecord {
            data: vec![0; 0x60]
        })
        .is_none());
    }

    #[test]
    fn the_populated_trains_stand_on_a_track_piece() {
        let Ok(path) = std::env::var("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping saved train position check");
            return;
        };
        let path = std::path::PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            let candidate = repo.join(&path);
            if candidate.exists() {
                candidate
            } else {
                path
            }
        };
        let bytes = fs::read(&path).expect("track fixture");
        let trains = trains(&bytes).expect("train collection");
        let track = track(&bytes).expect("track collection");
        let anchors: Vec<[f64; 2]> = track
            .records
            .iter()
            .filter_map(track_footprint)
            .map(|piece| {
                [
                    f64::from(piece.anchor[0]) / 92.0,
                    f64::from(piece.anchor[1]) / 92.0,
                ]
            })
            .collect();
        assert!(!trains.records.is_empty());
        for record in &trains.records {
            let run = train_run(record).expect("run state");
            let nearest = anchors
                .iter()
                .map(|a| {
                    (a[0] - f64::from(run.position[0])).hypot(a[1] - f64::from(run.position[1]))
                })
                .fold(f64::INFINITY, f64::min);
            // The anchor is a piece's centre; a piece is about a third of a cell long.
            assert!(
                nearest < 0.2,
                "train at {:?}, nearest anchor {nearest}",
                run.position
            );
            assert!(run.speed >= 0.0 && run.speed < 200.0);
        }
    }

    #[test]
    fn builds_the_declared_graph_from_the_populated_fixture() {
        let Ok(path) = std::env::var("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping populated track graph check");
            return;
        };
        let path = std::path::PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            let candidate = repo.join(&path);
            if candidate.exists() {
                candidate
            } else {
                path
            }
        };
        let bytes = fs::read(&path).expect("track fixture");
        let track = track(&bytes).expect("track collection");
        let graph = TrackGraph::from_collection(&track).expect("track graph");
        assert_eq!(graph.pieces.len(), 61);
        assert_eq!(graph.runs, vec![0..5, 5..10, 10..61]);
        assert!((30.0..36.0).contains(&graph.piece_length));
        assert_eq!(graph.joins.len(), 2);
        assert!(graph.joins.contains(&(4, 10)));
        assert!(graph.joins.contains(&(60, 5)));
        assert_eq!(graph.edges().len(), 60);
    }

    #[test]
    fn decodes_piece_corner_geometry_from_the_populated_fixture() {
        let Ok(path) = std::env::var("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping populated track geometry check");
            return;
        };
        let path = std::path::PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            let candidate = repo.join(&path);
            if candidate.exists() {
                candidate
            } else {
                path
            }
        };
        let bytes = fs::read(&path).expect("track fixture");
        let track = track(&bytes).expect("track collection");
        assert_eq!(track.records.len(), 61);
        let mut pieces = Vec::new();
        for record in &track.records {
            assert_eq!(record.data.len(), 599);
            let piece = track_footprint(record).expect("piece corners");
            let error = horizontal_center_error(&piece);
            assert!(
                error < 0.002,
                "slot {}: centroid error {error}",
                record.slot
            );
            pieces.push(piece);
        }

        // A piece's front edge (the corner pair at +20/+32) that exactly
        // equals another piece's back edge (the corner pair at +56/+44,
        // reversed) links the two pieces. The comparison is exact: this
        // fixture serializes a shared edge as identical f32 values.
        let mut links = Vec::new();
        for (i, piece) in pieces.iter().enumerate() {
            for (j, other) in pieces.iter().enumerate() {
                if i != j
                    && piece.corners[0] == other.corners[3]
                    && piece.corners[1] == other.corners[2]
                {
                    links.push((i, j));
                }
            }
        }
        let mut expected: Vec<(usize, usize)> = Vec::new();
        for run in [0..5, 5..10, 10..61] {
            for piece in run.start..run.end - 1 {
                expected.push((piece, piece + 1));
            }
        }
        expected.extend([(4, 10), (60, 5)]);
        links.sort_unstable();
        expected.sort_unstable();
        assert_eq!(links, expected);

        // The links form one path: degree 1 only at the endpoint pieces 0
        // and 9, degree 2 everywhere else.
        let mut degrees = vec![0usize; pieces.len()];
        for &(a, b) in &links {
            degrees[a] += 1;
            degrees[b] += 1;
        }
        let endpoints: Vec<usize> = (0..degrees.len())
            .filter(|&piece| degrees[piece] == 1)
            .collect();
        assert_eq!(endpoints, vec![0, 9]);
        assert!(degrees.iter().all(|&degree| matches!(degree, 1 | 2)));
    }

    #[test]
    fn corroborates_track_footprints_in_shipped_maps() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping shipped track footprint check");
            return;
        };
        let home = std::path::PathBuf::from(home);
        for (map, record_count, blob_size, triple_edges) in [
            ("maps/Dutchlantis.gmp", 50, 599, 0),
            ("maps/East Coast, USA.gmp", 555, 599, 2),
            ("maps/Eastern Canada.gmp", 36, 599, 0),
            ("maps/Rhodes Unfinished.gmp", 75, 600, 1),
            ("Data/Tutorial/Tutorial_2.gmp", 832, 599, 2),
        ] {
            let bytes = fs::read(home.join(map)).unwrap_or_else(|_| panic!("read {map}"));
            let collection = track(&bytes).unwrap_or_else(|| panic!("{map}: track collection"));
            assert_eq!(collection.records.len(), record_count, "{map}");
            let mut edge_counts = std::collections::BTreeMap::new();
            for record in &collection.records {
                assert_eq!(record.data.len(), blob_size, "{map}, slot {}", record.slot);
                let piece = track_footprint(record).expect("piece corners");
                assert!(
                    horizontal_center_error(&piece) < 0.003,
                    "{map}, slot {}: track center must match the corners",
                    record.slot
                );
                for indices in [[0, 1], [2, 3]] {
                    let mut edge = indices.map(|index| piece.corners[index].map(f32::to_bits));
                    edge.sort_unstable();
                    *edge_counts.entry(edge).or_insert(0) += 1;
                }
            }
            assert_eq!(
                edge_counts.values().filter(|&&count| count == 3).count(),
                triple_edges,
                "{map}: count of edges shared by three track pieces"
            );
        }
    }

    #[test]
    fn reads_large_track_collections_from_shipped_maps() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping large track collection check");
            return;
        };
        let home = std::path::PathBuf::from(home);
        // Measured on the shipped maps: (capacity, active records, trailer
        // bytes). All five sit above the sparse reader's former 1,024-slot
        // cap, and a parse that stopped at a wrong end or trailer tag
        // would miss these sizes.
        for (map, capacity, active, trailer_bytes) in [
            ("maps/Japan Trembles.gmp", 2000, 1533, 37_575),
            ("maps/Poland.gmp", 2000, 1666, 9_648),
            ("maps/Southern Pacific.gmp", 2500, 2055, 13_910),
            ("maps/Greenland Growing.gmp", 6000, 5626, 49_331),
            ("maps/War Effort.gmp", 6500, 6269, 112_280),
        ] {
            let bytes = fs::read(home.join(map)).unwrap_or_else(|_| panic!("read {map}"));
            let collection = track(&bytes).unwrap_or_else(|| panic!("{map}: track collection"));
            assert_eq!(collection.capacity, capacity, "{map}: capacity");
            assert_eq!(collection.records.len(), active, "{map}: active records");
            assert_eq!(
                collection.trailer.len(),
                trailer_bytes,
                "{map}: trailer bytes"
            );
        }
    }

    /// A section of fixed records with `active` of `capacity` slots taken and so many
    /// bytes behind each record.
    fn fixed_section(
        tags: [u32; 4],
        record: [u32; 3],
        [capacity, active, each]: [usize; 3],
    ) -> Vec<u8> {
        let [outer, inner, end, last] = tags;
        let [header_record, nominal, stored] = record;
        let mut bytes = vec![0u8; 0x3000];
        header(
            &mut bytes,
            outer,
            inner,
            header_record,
            nominal,
            capacity as u32,
            active as u32,
        );
        bytes.resize(bytes.len() + ((capacity + 8) >> 3), 0);
        bytes.resize(bytes.len() + active * stored as usize, 0);
        push_u32(&mut bytes, end);
        if last != 0 {
            bytes.resize(bytes.len() + active * each, 0);
            push_u32(&mut bytes, last);
        }
        bytes
    }

    /// The same of records that tell their own length.
    fn sparse_section(
        tags: [u32; 4],
        header: [u32; 2],
        [capacity, active, each]: [usize; 3],
    ) -> Vec<u8> {
        let [outer, inner, end, last] = tags;
        let mut bytes = vec![0u8; 0x3000];
        for word in [
            outer,
            inner,
            0,
            6,
            header[0],
            header[1],
            capacity as u32,
            active as u32,
            0,
        ] {
            push_u32(&mut bytes, word);
        }
        for level in 0..12 {
            push_u32(&mut bytes, u32::from(level == 0));
        }
        let mut mask = vec![0xffu8; (capacity + 8) >> 3];
        (0..active).for_each(|slot| mask[slot / 8] &= !(1 << (slot % 8)));
        bytes.extend(mask);
        for _ in 0..active {
            bytes.extend([0, 0, 0, 0, 0, 0, 2, 0, 7, 7]);
        }
        push_u32(&mut bytes, end);
        bytes.resize(bytes.len() + active * each, 0);
        push_u32(&mut bytes, last);
        bytes
    }

    /// What was read of a section: its slots, its records and what follows them.
    type Size = Option<(usize, usize, usize)>;

    fn fixed_size(read: Option<FixedBlobCollection>) -> Size {
        read.map(|all| (all.capacity, all.records.len(), all.trailer.len()))
    }

    fn sparse_size(read: Option<SparseBlobCollection>) -> Size {
        read.map(|all| (all.capacity, all.records.len(), all.trailer.len()))
    }

    /// Each section just above what the reader once took (#533), and with a damaged count.
    #[test]
    fn a_railway_reads_as_large_as_its_file_has_it() {
        let station = STATION_RECORD_BYTES as u32;
        let stations = |size| {
            fixed_section(
                [0x332a, 0x4a9d, 0x4a3a, 0x4a3b],
                [station, 10, station],
                size,
            )
        };
        let train = TRAIN_RECORD_BYTES as u32;
        let trains =
            |size| fixed_section([0x32cd, 0x5209, 0x520a, 0x520b], [train, 50, train], size);
        let lines = |size| {
            let line = TRACK_LINE_RECORD_BYTES as u32;
            fixed_section([0x32d3, 0x396d, 0x396e, 0], [74, 100, line], size)
        };
        let cars = |size| sparse_section([0x332b, 0x4a39, 0x4a3a, 0x4a3b], [10, 20], size);
        let pieces = |size| sparse_section([0x32cf, 0x38a5, 0x38a6, 0x38a7], [0, 0], size);

        // 71 slots; and 171 stations, behind which more than 64 KiB lie.
        for size in [[71, 3, 0], [180, 171, 385]] {
            let [slots, records, each] = size;
            let expected = Some((slots, records, records * each));
            assert_eq!(fixed_size(super::stations(&stations(size))), expected);
        }
        assert_eq!(
            fixed_size(super::trains(&trains([65, 65, 110]))),
            Some((65, 65, 65 * 110))
        );
        assert_eq!(
            fixed_size(super::track_lines(&lines([129, 129, 0]))),
            Some((129, 129, 0))
        );
        // 1,025 slots; and 215 cars, behind which more than 64 KiB lie.
        for size in [[1_025, 3, 0], [220, 215, 312]] {
            let [slots, records, each] = size;
            let expected = Some((slots, records, records * each));
            assert_eq!(sparse_size(super::cars(&cars(size))), expected);
        }
        // *War Effort* had both limits: 6,500 slots with 112,280 bytes.
        let size = [6_501, 6_300, 18];
        assert_eq!(
            sparse_size(super::track(&pieces(size))),
            Some((6_501, 6_300, 113_400))
        );

        // A station's number has 16 bits.
        let most = MOST_STATIONS;
        assert!(super::stations(&stations([most, 1, 0])).is_some());
        assert!(super::stations(&stations([most + 1, 1, 0])).is_none());
        // Counts that the file has no room for.
        type Section = (Vec<u8>, usize, fn(&[u8]) -> bool);
        let sections: [Section; 5] = [
            (stations([71, 3, 0]), 24, |bytes| {
                super::stations(bytes).is_some()
            }),
            (trains([65, 3, 0]), 24, |bytes| {
                super::trains(bytes).is_some()
            }),
            (lines([129, 3, 0]), 24, |bytes| {
                super::track_lines(bytes).is_some()
            }),
            (cars([1_025, 3, 0]), 24, |bytes| {
                super::cars(bytes).is_some()
            }),
            (pieces([6_501, 3, 0]), 24, |bytes| {
                super::track(bytes).is_some()
            }),
        ];
        for (good, at, reads) in sections {
            assert!(reads(&good));
            for (count, value) in [(0, u32::MAX), (0, 1 << 24), (0, 2), (4, 4), (4, 1 << 24)] {
                let mut bad = good.clone();
                bad[0x3000 + at + count..][..4].copy_from_slice(&value.to_le_bytes());
                assert!(!reads(&bad), "{value} at {count}");
            }
        }
        // A closing tag that is lost is not looked for in all the file.
        let mut lost = cars([10, 3, 0]);
        let end = lost.len() - 4;
        lost.splice(end..end, vec![0; 64 * 1024 + 3 * 1024]);
        assert!(super::cars(&lost).is_none());
    }

    fn track_record(fields: &[(usize, &[u8])]) -> SparseBlobRecord {
        let mut data = vec![0u8; 599];
        data[0x218] = 1;
        for offset in [0x206, 0x20a, 0x20e] {
            data[offset..offset + 4].fill(0xff);
        }
        for (offset, bytes) in fields {
            data[*offset..offset + bytes.len()].copy_from_slice(bytes);
        }
        SparseBlobRecord {
            slot: 1,
            prefix: [0; 6],
            data,
        }
    }

    #[test]
    fn decodes_the_state_of_a_track_piece() {
        let state = track_state(&track_record(&[
            (0x44, &[3]),
            (0x1ed, &20f32.to_le_bytes()),
            (0x1f1, &10f32.to_le_bytes()),
            (0x206, &7u32.to_le_bytes()),
            (0x20e, &9u32.to_le_bytes()),
            (0x218, &[4]),
            (0x219, &[2]),
            (0x226, &1u32.to_le_bytes()),
            (0x22e, &5u16.to_le_bytes()),
            (0x230, &20_000i32.to_le_bytes()),
        ]))
        .expect("track state");
        assert_eq!(
            state,
            TrackState {
                structure: TrackStructure::Bridge(BridgeKind::Suspension),
                layout: TrackLayout::Double,
                electric: true,
                rail_height: [10.0, 20.0],
                neighbors: [Some(7), None],
                branch: Some(9),
                owner: 5,
                paid: 20_000,
            }
        );

        let plain = track_state(&track_record(&[])).expect("plain piece");
        assert_eq!(plain.structure, TrackStructure::Ground);
        assert_eq!(plain.layout, TrackLayout::Single);
        assert!(!plain.electric);

        for bad in [
            &[(0x226usize, [4u8].as_slice())] as &[(usize, &[u8])],
            &[(0x218, &[3])],
            &[(0x226, &[1]), (0x219, &[0xff])],
        ] {
            assert_eq!(track_state(&track_record(bad)), None);
        }
        let mut short = track_record(&[]);
        short.data.truncate(0x230);
        assert_eq!(track_state(&short), None);
    }

    #[test]
    fn reads_track_models_and_consumes_the_trailer() {
        let mut trailer = vec![1, 2, 3, 4];
        trailer.extend([0, 0, 0xff]);
        trailer.extend([1, 0, 0xff]);
        push_u32(&mut trailer, 0x55f1);
        trailer.extend([1, 0]);
        for name in [b"A.3dp\0".as_slice(), b"Group\0"] {
            trailer.push(name.len() as u8);
            trailer.extend_from_slice(name);
        }
        push_u32(&mut trailer, 0x55f2);
        trailer.extend([0; 30]);
        let mut collection = SparseBlobCollection {
            section_offset: 0,
            capacity: 2,
            records: vec![track_record(&[]), track_record(&[])],
            end_offset: 0,
            trailer,
        };
        assert_eq!(
            track_models(&collection),
            Some(vec![Vec::new(), vec!["A.3dp"]])
        );
        for end in 0..collection.trailer.len() {
            let mut cut = collection.clone();
            cut.trailer.truncate(end);
            assert_eq!(track_models(&cut), None, "accepted prefix {end}");
        }
        collection.trailer.push(0);
        assert_eq!(track_models(&collection), None);
    }

    /// Every piece of the shipped maps decodes, its rail heights are those of
    /// its corners, and the bridge and tunnel models stand on bridge and
    /// tunnel pieces of the same kind.
    #[test]
    fn decodes_track_structures_in_shipped_maps() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping track structure check");
            return;
        };
        let mut counts = std::collections::BTreeMap::new();
        for map in [
            "Dutchlantis",
            "East Coast, USA",
            "Eastern Canada",
            "Greenland Growing",
            "Japan Trembles",
            "Poland",
            "Rhodes Unfinished",
            "Southern Pacific",
            "War Effort",
        ] {
            let path = std::path::Path::new(&home).join(format!("maps/{map}.gmp"));
            let bytes = fs::read(path).expect("shipped map");
            let track = track(&bytes).expect("track collection");
            let models = track_models(&track).expect("track models");
            for (record, models) in track.records.iter().zip(models) {
                let label = format!("{map} piece {}", record.slot);
                let state = track_state(record).unwrap_or_else(|| panic!("{label}"));
                *counts.entry(state.structure).or_insert(0usize) += 1;
                let corners = track_footprint(record).expect("footprint").corners;
                for (rail, edge) in state.rail_height.iter().zip([[0, 1], [2, 3]]) {
                    let mean = (corners[edge[0]][1] + corners[edge[1]][1]) / 2.0;
                    assert!((rail - mean).abs() < 0.01, "{label}: {rail} against {mean}");
                }
                for model in models {
                    let expected = match state.structure {
                        TrackStructure::Bridge(BridgeKind::Steel) => "Steel",
                        TrackStructure::Bridge(BridgeKind::Stone) => "Stone",
                        TrackStructure::Bridge(BridgeKind::Suspension) => "Suspension",
                        TrackStructure::Bridge(BridgeKind::Wood) => "Wood",
                        TrackStructure::Tunnel { .. } => "Tunnel",
                        TrackStructure::Overpass => "Overpass",
                        _ => "",
                    };
                    let structural = ["Bridge", "Tunnel", "Overpass"]
                        .iter()
                        .any(|prefix| model.starts_with(prefix));
                    assert!(
                        !structural || (!expected.is_empty() && model.contains(expected)),
                        "{label}: {model}"
                    );
                }
            }
        }
        let count = |structure| counts.get(&structure).copied().unwrap_or(0);
        assert_eq!(count(TrackStructure::Bridge(BridgeKind::Steel)), 819);
        assert_eq!(count(TrackStructure::Bridge(BridgeKind::Stone)), 31);
        assert_eq!(count(TrackStructure::Bridge(BridgeKind::Suspension)), 88);
        assert_eq!(count(TrackStructure::Bridge(BridgeKind::Wood)), 250);
        assert_eq!(count(TrackStructure::Overpass), 17);
        assert_eq!(count(TrackStructure::Ramp), 877);
        assert_eq!(count(TrackStructure::RampFoot), 154);
        assert_eq!(count(TrackStructure::Tunnel { concrete: false }), 98);
        assert_eq!(count(TrackStructure::Tunnel { concrete: true }), 570);
    }
}
