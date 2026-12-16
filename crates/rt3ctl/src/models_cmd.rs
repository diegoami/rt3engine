//! `rt3ctl models corpus` — read every `.3dp` entry of the three `Data/3D`
//! model archives and report what they hold (metadata only:
//! `docs/evidence/three-dp-corpus-v1.json`).

use std::path::PathBuf;
use std::process::ExitCode;

use rt3_kit::pk4::Pk4Archive;
use rt3_kit::three_dp::{self, Chunk, Survey, MOVED_THRESHOLDS};
use serde_json::{json, Map, Value};

/// The archives that hold `.3dp` entries.
pub const ARCHIVES: [&str; 3] = ["rt3_3DPF.PK4", "rt3_3DPW.PK4", "rt3_Expansion.PK4"];

/// The entries milestone 10 draws, each by archive.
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
