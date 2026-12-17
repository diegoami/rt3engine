//! `rt3ctl models corpus` — read every `.3dp` entry of the three `Data/3D`
//! model archives and report what they hold (metadata only:
//! `docs/evidence/three-dp-corpus-v1.json`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use engine::site::grid_half_extent;
use rt3_kit::pk4::Pk4Archive;
use rt3_kit::three_dp::{self, Chunk, Survey, MOVED_THRESHOLDS};
use rt3_kit::typed::{scan_family, BuildingType, CarType};
use rt3_kit::vehicle;
use serde_json::{json, Map, Value};

/// The archives that hold `.3dp` entries.
pub const ARCHIVES: [&str; 3] = ["rt3_3DPF.PK4", "rt3_3DPW.PK4", "rt3_Expansion.PK4"];

/// Examples of the entries milestone 10 draws (the first locomotive with its
/// wheel sets, a car and a station): every vehicle type's parts are named
/// from its `.car` record, as `vehicles` below reports.
pub const NAMED: [(&str, &str); 7] = [
    ("rt3_3DPF.PK4", "PlanetL_body.3dp"),
    ("rt3_3DPF.PK4", "PlanetL_bogie1.3dp"),
    ("rt3_3DPF.PK4", "PlanetL_bogie2.3dp"),
    ("rt3_3DPF.PK4", "PlanetL_bogie3.3dp"),
    ("rt3_3DPF.PK4", "PlanetL_bogie4.3dp"),
    ("rt3_3DPF.PK4", "boxA_body.3dp"),
    ("rt3_3DPF.PK4", "ClpbrdStationSml_body.3dp"),
];

/// Arguments of `rt3ctl models corpus`.
pub struct ModelsCorpus {
    pub path: Option<PathBuf>,
    pub json: bool,
}

/// Parses the arguments after `models corpus`.
pub fn parse<'a, I>(args: I) -> ModelsCorpus
where
    I: Iterator<Item = &'a String>,
{
    let mut command = ModelsCorpus {
        path: None,
        json: false,
    };
    let mut rest = args;
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--json" => command.json = true,
            "--path" => {
                if let Some(value) = rest.next() {
                    command.path = Some(PathBuf::from(value));
                }
            }
            other => eprintln!("rt3ctl: ignoring unknown models corpus argument: {other}"),
        }
    }
    command
}

/// What one survey holds, without the measures that only mean something
/// over the whole corpus.
fn summary(survey: &Survey) -> Value {
    json!({
        "entries": survey.entries,
        "models": survey.models,
        "not_models": survey.not_models
            .iter()
            .map(|(first, entries)| json!({"opens_with": three_dp::hex(*first), "entries": entries}))
            .collect::<Vec<_>>(),
        "meshes": survey.meshes,
        "vertices": survey.vertices,
        "faces": survey.faces,
        "lights": survey.lights[0] + survey.lights[1],
        "lights_by_kind": {"1": survey.lights[0], "2": survey.lights[1]},
    })
}

fn object(value: Value) -> Map<String, Value> {
    value.as_object().expect("an object").clone()
}

/// The whole corpus: one survey's summary and the measures over all of it.
fn total(survey: &Survey) -> Value {
    let mut object = object(summary(survey));
    object.insert("lights_off_origin".into(), json!(survey.lights_off_origin));
    object.insert(
        "lights_sharing_an_entry".into(),
        json!(survey.lights_sharing_an_entry),
    );
    object.insert(
        "models_by_chunk_count".into(),
        Value::Object(
            survey
                .models_by_chunks
                .iter()
                .map(|(chunks, models)| (chunks.to_string(), json!(models)))
                .collect(),
        ),
    );
    object.insert("models_of_points_only".into(), json!(survey.point_models));
    object.insert("vertex_count_rises_in".into(), json!(survey.rising));
    object.insert("later_meshes".into(), json!(survey.later_meshes));
    if let Some((least, greatest)) = survey.normal_lengths() {
        object.insert(
            "corner_normal_length_hundred_thousandths".into(),
            json!({"least": least, "greatest": greatest}),
        );
    }
    if let Some((least, greatest)) = survey.last_words() {
        object.insert(
            "face_last_word".into(),
            json!({"least": least, "greatest": greatest}),
        );
    }
    if let Some((u, v)) = survey.texture_coordinates() {
        object.insert(
            "texture_coordinate_hundredths".into(),
            json!({"u": [u.0, u.1], "v": [v.0, v.1]}),
        );
    }
    object.insert(
        "later_mesh_box_moves_more_than".into(),
        Value::Object(
            MOVED_THRESHOLDS
                .iter()
                .zip(survey.moved)
                .map(|(limit, meshes)| (format!("{}%", (*limit * 100.0) as u32), json!(meshes)))
                .collect(),
        ),
    );
    Value::Object(object)
}

/// The model archive, under an installation root.
const MODELS: &str = "Data/3D/rt3_3DPF.PK4";

/// A building type's model against its footprint grid, over every type
/// that has both: the box of the model's first mesh (in model units)
/// against the box of the grid's obstacle samples (in world units, at the
/// engine's declared size of a sample), along each axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scale {
    /// The types compared.
    pub types: usize,
    /// The halves compared: up to two a type.
    pub halves: usize,
    /// The model's half extent over the grid's, in thousandths: the least,
    /// the middle and the greatest.
    pub least: i64,
    pub middle: i64,
    pub greatest: i64,
    /// How many halves lie within 15 % of one, either way.
    pub within: usize,
}

impl Scale {
    fn json(&self) -> Value {
        json!({
            "types_compared": self.types,
            "halves": self.halves,
            "model_half_over_grid_half_thousandths": {
                "least": self.least,
                "middle": self.middle,
                "greatest": self.greatest
            },
            "within_15_percent_of_one": self.within
        })
    }
}

/// Compares every building type's model with its footprint grid, as
/// [`Scale`] says. `None` when the archive, the building types or a type's
/// entry cannot be read.
pub fn scale(home: &Path) -> Option<Scale> {
    let models = Pk4Archive::open(&home.join(MODELS)).ok()?;
    let index: HashMap<String, usize> = models
        .entries()
        .iter()
        .enumerate()
        .map(|(at, entry)| (entry.name.to_ascii_lowercase(), at))
        .collect();
    let types = scan_family(
        &home.join("Data").join("BuildingTypes"),
        "bty",
        BuildingType::parse,
    );
    let mut ratios: Vec<i64> = Vec::new();
    let mut compared = 0usize;
    for (_, record) in &types.records {
        let grid = record.grid.as_ref().and_then(grid_half_extent);
        let Some(grid) = grid else {
            continue;
        };
        let wanted = format!("{}_body.3dp", record.names[2].to_ascii_lowercase());
        let Some(&at) = index.get(&wanted) else {
            continue;
        };
        let bytes = models.read(&models.entries()[at]).ok()?;
        let model = three_dp::read(&bytes).ok()?;
        let Some(mesh) = model.meshes().next() else {
            continue;
        };
        let (mut least, mut greatest) = ([f32::MAX; 3], [f32::MIN; 3]);
        for position in &mesh.positions {
            for axis in 0..3 {
                least[axis] = least[axis].min(position[axis]);
                greatest[axis] = greatest[axis].max(position[axis]);
            }
        }
        compared += 1;
        for (axis, grid_half) in grid.iter().enumerate() {
            if *grid_half > 0.0 {
                let model_half = f64::from(greatest[axis] - least[axis]) / 2.0;
                ratios.push((model_half / grid_half * 1000.0).round() as i64);
            }
        }
    }
    ratios.sort_unstable();
    Some(Scale {
        types: compared,
        halves: ratios.len(),
        least: *ratios.first()?,
        middle: *ratios.get(ratios.len() / 2)?,
        greatest: *ratios.last()?,
        within: ratios
            .iter()
            .filter(|ratio| (850..=1150).contains(*ratio))
            .count(),
    })
}

/// One vehicle type against the installation, by the executable's rules
/// ([`rt3_kit::vehicle`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleFacts {
    pub kind: u32,
    pub body: bool,
    pub trucks: u32,
    pub wheel_sets: u32,
    /// The texture family, and how many images it has.
    pub texture: String,
    pub images: usize,
    /// The `LengthPoint`'s and the `TrackPoint`'s front and rear points, in
    /// thousandths of a model unit.
    pub couplers: Option<(i64, i64)>,
    pub axles: Option<(i64, i64)>,
    /// The tender's `id`, when the catalogue pairs the type with one.
    pub tender: Option<String>,
}

impl VehicleFacts {
    fn json(&self) -> Value {
        let thousandths = |pair: Option<(i64, i64)>| match pair {
            Some((front, rear)) => json!([front, rear]),
            None => Value::Null,
        };
        json!({
            "kind": self.kind,
            "body": self.body,
            "trucks": self.trucks,
            "wheel_sets": self.wheel_sets,
            "texture": self.texture,
            "texture_images": self.images,
            "length_point_thousandths": thousandths(self.couplers),
            "track_point_thousandths": thousandths(self.axles),
            "tender": self.tender,
        })
    }
}

/// The vehicle types of the catalogue against the installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vehicles {
    /// The `.car` records by kind.
    pub kinds: BTreeMap<u32, usize>,
    pub with_body: usize,
    pub with_points: usize,
    /// Records without a body model, and with one but without a
    /// `LengthPoint`.
    pub without_body: Vec<String>,
    pub without_points: Vec<String>,
    pub most_trucks: u32,
    pub most_wheel_sets: u32,
    /// Records with a texture chain of no image.
    pub without_texture: usize,
    /// Records whose texture family is the `id`, the `short` name, or
    /// another.
    pub family: [usize; 3],
    /// The tender records, how many pair with exactly one engine, and the
    /// engines paired with one.
    pub tenders: [usize; 3],
    /// Some types by `id`.
    pub named: BTreeMap<String, VehicleFacts>,
}

impl Vehicles {
    fn json(&self) -> Value {
        json!({
            "car_types": self.kinds.values().sum::<usize>(),
            "by_kind": self.kinds,
            "with_body": self.with_body,
            "with_length_point": self.with_points,
            "without_body": self.without_body,
            "without_length_point": self.without_points,
            "most_trucks": self.most_trucks,
            "most_wheel_sets": self.most_wheel_sets,
            "without_texture": self.without_texture,
            "texture_family_id_short_other": self.family,
            "tenders_paired_engines_with_one": self.tenders,
            "named": self.named.iter().map(|(id, facts)| (id.clone(), facts.json())).collect::<BTreeMap<_, _>>(),
        })
    }
}

/// The types reported by name.
pub const VEHICLE_TYPES: [&str; 6] = [
    "PlanetL", "PlanetT", "BoxA", "242_A1L", "AMD103L", "BigBoyL",
];

/// The vehicle types of the catalogue against the models and textures the
/// installation at `root` holds, by the executable's rules
/// (`docs/evidence/rt3-exe-assets-v1.md`). `None` when an archive or the
/// catalogue cannot be read.
pub fn vehicles(root: &Path) -> Option<Vehicles> {
    let mut names: HashSet<String> = HashSet::new();
    for archive in std::fs::read_dir(root.join("Data").join("3D")).ok()? {
        let opened = Pk4Archive::open(&archive.ok()?.path()).ok()?;
        names.extend(
            opened
                .entries()
                .iter()
                .map(|entry| entry.name.to_ascii_lowercase()),
        );
    }
    let opens = |name: &str| names.contains(&name.to_ascii_lowercase());
    let models = Pk4Archive::open(&root.join(MODELS)).ok()?;
    let index: HashMap<String, usize> = models
        .entries()
        .iter()
        .enumerate()
        .map(|(at, entry)| (entry.name.to_ascii_lowercase(), at))
        .collect();
    let points = |which: &str, id: &str| -> Option<(i64, i64)> {
        let &at = index.get(&vehicle::point_model(id, which).to_ascii_lowercase())?;
        let bytes = models.read(&models.entries()[at]).ok()?;
        let (front, rear) = vehicle::points(&three_dp::read(&bytes).ok()?)?;
        Some((
            (f64::from(front) * 1000.0).round() as i64,
            (f64::from(rear) * 1000.0).round() as i64,
        ))
    };
    let scanned = scan_family(
        &root.join("Data").join("EngineTypes"),
        "car",
        CarType::parse,
    );
    if !scanned.failures.is_empty() {
        return None;
    }
    let cars: Vec<CarType> = scanned
        .records
        .into_iter()
        .map(|(_, record)| record)
        .collect();
    let tender_of = |id: &str| -> Option<String> {
        let wanted = vehicle::tender_id(id)?;
        cars.iter()
            .find(|other| {
                other.flag == vehicle::TENDER_KIND && other.id_name.eq_ignore_ascii_case(&wanted)
            })
            .map(|other| other.id_name.clone())
    };
    let facts = |car: &CarType| -> VehicleFacts {
        let id = &car.id_name;
        let parts = vehicle::Parts::of(id, opens);
        let texture = vehicle::texture_family(id, Some(&car.short_name), opens);
        let images = ('A'..='H')
            .take_while(|letter| opens(&format!("{}_{}.dds", texture, letter)))
            .count();
        VehicleFacts {
            kind: car.flag,
            body: parts.body,
            trucks: parts.trucks,
            wheel_sets: parts.wheel_sets,
            images,
            texture,
            couplers: points("LengthPoint", id),
            axles: points("TrackPoint", id),
            tender: tender_of(id),
        }
    };
    let all: Vec<(CarType, VehicleFacts)> =
        cars.iter().map(|car| (car.clone(), facts(car))).collect();
    let mut kinds: BTreeMap<u32, usize> = BTreeMap::new();
    let mut out = Vehicles {
        kinds: BTreeMap::new(),
        with_body: 0,
        with_points: 0,
        without_body: Vec::new(),
        without_points: Vec::new(),
        most_trucks: 0,
        most_wheel_sets: 0,
        without_texture: 0,
        family: [0; 3],
        tenders: [0; 3],
        named: BTreeMap::new(),
    };
    for (car, facts) in &all {
        *kinds.entry(car.flag).or_default() += 1;
        if !facts.body {
            out.without_body.push(car.id_name.clone());
            continue;
        }
        out.with_body += 1;
        out.most_trucks = out.most_trucks.max(facts.trucks);
        out.most_wheel_sets = out.most_wheel_sets.max(facts.wheel_sets);
        out.without_texture += (facts.images == 0) as usize;
        let family = if facts.texture.eq_ignore_ascii_case(&car.id_name) {
            0
        } else if facts.texture.eq_ignore_ascii_case(&car.short_name) {
            1
        } else {
            2
        };
        out.family[family] += 1;
        match facts.couplers {
            Some(_) => out.with_points += 1,
            None => out.without_points.push(car.id_name.clone()),
        }
    }
    out.kinds = kinds;
    let tender_records: Vec<&CarType> = cars
        .iter()
        .filter(|car| car.flag == vehicle::TENDER_KIND)
        .collect();
    out.tenders[0] = tender_records.len();
    out.tenders[1] = tender_records
        .iter()
        .filter(|tender| {
            let engines = cars
                .iter()
                .filter(|car| car.flag == vehicle::LOCOMOTIVE_KIND)
                .filter(|car| {
                    vehicle::tender_id(&car.id_name)
                        .is_some_and(|wanted| wanted.eq_ignore_ascii_case(&tender.id_name))
                })
                .count();
            engines == 1
        })
        .count();
    out.tenders[2] = cars
        .iter()
        .filter(|car| car.flag == vehicle::LOCOMOTIVE_KIND && tender_of(&car.id_name).is_some())
        .count();
    for id in VEHICLE_TYPES {
        if let Some((car, facts)) = all
            .iter()
            .find(|(car, _)| car.id_name.eq_ignore_ascii_case(id))
        {
            out.named.insert(car.id_name.clone(), facts.clone());
        }
    }
    Some(out)
}

/// Runs `rt3ctl models corpus`.
pub fn run(command: ModelsCorpus) -> ExitCode {
    let Some(root) = crate::install_root(command.path) else {
        eprintln!("rt3ctl: models corpus needs --path or RT3_HOME");
        return ExitCode::from(2);
    };
    let data = root.join("Data/3D");
    let mut opened: Vec<(&str, Pk4Archive)> = Vec::new();
    let mut surveys: Vec<(&str, Survey)> = Vec::new();
    let mut whole = Survey::default();
    let mut failures = 0usize;
    for name in ARCHIVES {
        let archive = match Pk4Archive::open(&data.join(name)) {
            Ok(archive) => archive,
            Err(error) => {
                eprintln!("rt3ctl: {name}: {error}");
                failures += 1;
                continue;
            }
        };
        let mut survey = Survey::default();
        for entry in archive
            .entries()
            .iter()
            .filter(|entry| entry.name.to_ascii_lowercase().ends_with(".3dp"))
        {
            let read = archive
                .read(entry)
                .map_err(|error| error.to_string())
                .and_then(|bytes| {
                    survey
                        .add(&entry.name, &bytes)
                        .and_then(|()| whole.add(&entry.name, &bytes))
                        .map_err(|error| error.to_string())
                });
            if let Err(error) = read {
                eprintln!("rt3ctl: {name}/{}: {error}", entry.name);
                failures += 1;
            }
        }
        opened.push((name, archive));
        surveys.push((name, survey));
    }

    let mut named = Vec::new();
    for (name, entry) in NAMED {
        let read = opened
            .iter()
            .find(|(archive, _)| *archive == name)
            .and_then(|(_, archive)| archive.find(entry).map(|found| (archive, found)))
            .ok_or_else(|| format!("{name} has no entry {entry}"))
            .and_then(|(archive, found)| archive.read(found).map_err(|error| error.to_string()))
            .and_then(|bytes| three_dp::read(&bytes).map_err(|error| error.to_string()));
        let model = match read {
            Ok(model) => model,
            Err(error) => {
                eprintln!("rt3ctl: {name}/{entry}: {error}");
                failures += 1;
                continue;
            }
        };
        let chunks: Vec<Value> = model
            .chunks
            .iter()
            .map(|chunk| match chunk {
                Chunk::Mesh(mesh) => json!({
                    "mesh": {"vertices": mesh.positions.len(), "faces": mesh.faces.len()}
                }),
                Chunk::Light(light) => json!({"light": {"kind": light.kind}}),
            })
            .collect();
        // The first mesh's box, in thousandths of a model unit.
        let thousandths = |value: f32| (value * 1000.0).round() as i64;
        let first = model.meshes().next().map(|mesh| {
            let mut corners = [[f32::MAX; 3], [f32::MIN; 3]];
            for position in &mesh.positions {
                for axis in 0..3 {
                    corners[0][axis] = corners[0][axis].min(position[axis]);
                    corners[1][axis] = corners[1][axis].max(position[axis]);
                }
            }
            let side = |corner: usize| {
                [
                    thousandths(corners[corner][0]),
                    thousandths(corners[corner][1]),
                    thousandths(corners[corner][2]),
                ]
            };
            json!({"least": side(0), "greatest": side(1)})
        });
        // The last words of the first mesh's faces, each once.
        let last_words: Vec<u32> = {
            let mut words: Vec<u32> = model
                .meshes()
                .next()
                .into_iter()
                .flat_map(|mesh| mesh.faces.iter().map(|face| face.material))
                .collect();
            words.sort_unstable();
            words.dedup();
            words
        };
        named.push(json!({
            "archive": name,
            "entry": entry,
            "chunks": chunks,
            "first_mesh_box_thousandths": first,
            "first_mesh_last_words": last_words,
        }));
    }
    if failures > 0 {
        return ExitCode::from(1);
    }
    // The model unit against the world unit, over the building types, and
    // the vehicle types against the models and textures.
    let Some(buildings) = scale(&root) else {
        eprintln!("rt3ctl: the building types' models could not be compared");
        return ExitCode::from(1);
    };
    let Some(vehicles) = vehicles(&root) else {
        eprintln!("rt3ctl: the vehicle types' models could not be read");
        return ExitCode::from(1);
    };

    if command.json {
        let archives: Vec<Value> = surveys
            .iter()
            .map(|(name, survey)| {
                let mut object = object(summary(survey));
                object.insert("archive".into(), json!(name));
                Value::Object(object)
            })
            .collect();
        let report = json!({
            "archives": archives,
            "total": total(&whole),
            "named": named,
            "buildings": buildings.json(),
            "vehicles": vehicles.json(),
        });
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("rt3ctl: models corpus: {error}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }

    for (name, survey) in &surveys {
        println!(
            "{:<20} {:>5} entries {:>5} models {:>5} other {:>6} meshes {:>8} vertices {:>8} faces {:>4} lights",
            name,
            survey.entries,
            survey.models,
            survey.not_models.values().sum::<usize>(),
            survey.meshes,
            survey.vertices,
            survey.faces,
            survey.lights[0] + survey.lights[1]
        );
    }
    println!(
        "total: {} entries, {} models, {} not models, {} meshes, {} vertices, {} faces, {} lights ({:?} by kind)",
        whole.entries,
        whole.models,
        whole.not_models.values().sum::<usize>(),
        whole.meshes,
        whole.vertices,
        whole.faces,
        whole.lights[0] + whole.lights[1],
        whole.lights
    );
    println!(
        "buildings: {} types compared, {} halves; a model's half extent over its grid's, in thousandths: least {}, middle {}, greatest {}; {} within 15 % of one",
        buildings.types,
        buildings.halves,
        buildings.least,
        buildings.middle,
        buildings.greatest,
        buildings.within
    );
    println!(
        "vehicles: {} car types, {} with a body, {} of those with a LengthPoint; at most {} trucks and {} wheel sets a type; texture family the id for {}, the short name for {}, other for {}; {} tenders, {} paired with one engine, {} engines with one",
        vehicles.kinds.values().sum::<usize>(),
        vehicles.with_body,
        vehicles.with_points,
        vehicles.most_trucks,
        vehicles.most_wheel_sets,
        vehicles.family[0],
        vehicles.family[1],
        vehicles.family[2],
        vehicles.tenders[0],
        vehicles.tenders[1],
        vehicles.tenders[2]
    );
    for (name, entry) in NAMED {
        println!("named {name}/{entry}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn parses_json_and_the_installation_root() {
        let list = args(&["--json", "--path", "somewhere"]);
        let command = parse(list.iter());
        assert!(command.json);
        assert_eq!(command.path, Some(PathBuf::from("somewhere")));
        let none = args(&[]);
        let command = parse(none.iter());
        assert!(!command.json);
        assert_eq!(command.path, None);
    }

    #[test]
    fn the_named_entries_are_in_the_archives_and_the_archives_are_the_three() {
        assert!(NAMED.iter().all(|(archive, _)| ARCHIVES.contains(archive)));
        let mut names: Vec<&str> = NAMED.iter().map(|(_, entry)| *entry).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), NAMED.len(), "no entry is named twice");
    }
}
