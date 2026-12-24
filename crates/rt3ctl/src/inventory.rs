//! Metadata-only inventory of an original installation.
//!
//! Walks the installation root and aggregates, for the files the game ships,
//! file counts and byte sizes per top-level entry and per file extension. It
//! never reads file contents and never emits timestamps, so the same tree
//! always produces the same JSON.
//!
//! What the installation is, is decided by `rt3_kit::install`: a user's
//! saves, screenshots and logs, and this project's own programs beside the
//! game are not the installation. They are left out of every total, so that
//! the evidence describes the game and not the machine it lies on, and they
//! are listed on request (`--excluded`): a diagnostic, never an artifact.
//! Only aggregate metadata is committed as evidence (`docs/evidence/`), never
//! original bytes or full file listings.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use rt3_kit::install::{classify, Class};

/// Aggregated counts for one bucket (top-level entry or extension).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Bucket {
    pub files: u64,
    pub bytes: u64,
}

impl Bucket {
    fn add_file(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
}

/// The full inventory report: the installation, and nothing beside it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub root_label: String,
    pub total: Bucket,
    /// Aggregates per top-level entry, sorted by name. An entry is listed
    /// when it holds a counted file and only then: an empty folder, and a
    /// folder that holds only what was set aside, is not part of the
    /// installation, and a fresh installation measures the same as one that
    /// was played in.
    pub top_level: BTreeMap<String, Bucket>,
    /// Aggregates per lowercase file extension (`""` for none), sorted.
    pub extensions: BTreeMap<String, Bucket>,
}

impl Report {
    /// Renders deterministic JSON with two-space indentation.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\n");
        out.push_str(&format!("  \"root\": {},\n", json_string(&self.root_label)));
        out.push_str("  \"total\": ");
        bucket_json(&mut out, &self.total, 2);
        out.push_str(",\n");
        out.push_str("  \"top_level\": {\n");
        write_map(&mut out, &self.top_level, 4);
        out.push_str("  },\n");
        out.push_str("  \"extensions\": {\n");
        write_map(&mut out, &self.extensions, 4);
        out.push_str("  }\n}\n");
        out
    }

    /// Renders the human-readable tables of the installation, then says what
    /// was set aside.
    pub fn print(&self, out: &mut impl Write, left_out: &[LeftOut]) {
        let _ = writeln!(out, "RT3 installation inventory: {}", self.root_label);
        let _ = writeln!(
            out,
            "total: {} files, {} bytes",
            self.total.files, self.total.bytes
        );
        let _ = writeln!(out, "\nper top-level entry:");
        for (name, bucket) in &self.top_level {
            let _ = writeln!(
                out,
                "  {name:<24} {:>7} files {:>13} bytes",
                bucket.files, bucket.bytes
            );
        }
        let _ = writeln!(out, "\nper extension:");
        let mut extensions: Vec<_> = self.extensions.iter().collect();
        extensions.sort_by_key(|(_, bucket)| std::cmp::Reverse(bucket.bytes));
        for (name, bucket) in extensions {
            let label = if name.is_empty() { "(none)" } else { name };
            let _ = writeln!(
                out,
                "  .{label:<24} {:>7} files {:>13} bytes",
                bucket.files, bucket.bytes
            );
        }
        let _ = writeln!(out, "\nnot counted: {}", summarize(left_out));
    }
}

/// A file the inventory set aside: where it is, what it is, how big.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub path: String,
    pub class: Class,
    pub bytes: u64,
}

/// One walk of an installation: its report, and what was set aside (sorted
/// by path).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Scan {
    pub report: Report,
    pub left_out: Vec<LeftOut>,
}

impl Scan {
    /// Lists what was set aside, one line each. Nothing here is an artifact:
    /// the paths are this machine's.
    pub fn print_left_out(&self, out: &mut impl Write) {
        if self.left_out.is_empty() {
            let _ = writeln!(out, "nothing was set aside");
            return;
        }
        let _ = writeln!(out, "\nset aside (not the installation):");
        for file in &self.left_out {
            let _ = writeln!(
                out,
                "  {:<16} {:>13} bytes  {}",
                file.class.name(),
                file.bytes,
                file.path
            );
        }
    }
}

fn summarize(left_out: &[LeftOut]) -> String {
    let mut own = Bucket::default();
    let mut user = Bucket::default();
    for file in left_out {
        match file.class {
            Class::ProjectTooling => own.add_file(file.bytes),
            Class::UserGenerated => user.add_file(file.bytes),
            _ => {}
        }
    }
    format!(
        "{} files of the user's (saves, screenshots, logs), {} of this project's own programs; \
         `rt3ctl inventory --excluded` lists them",
        user.files, own.files
    )
}

fn write_map(out: &mut String, map: &BTreeMap<String, Bucket>, indent: usize) {
    let pad = " ".repeat(indent);
    for (position, (name, bucket)) in map.iter().enumerate() {
        let comma = if position + 1 == map.len() { "" } else { "," };
        out.push_str(&format!("{pad}{}", json_string(name)));
        out.push_str(": ");
        bucket_json(out, bucket, indent);
        out.push_str(comma);
        out.push('\n');
    }
}

fn bucket_json(out: &mut String, bucket: &Bucket, indent: usize) {
    let pad = " ".repeat(indent + 2);
    out.push_str("{\n");
    out.push_str(&format!("{pad}\"files\": {},\n", bucket.files));
    out.push_str(&format!("{pad}\"bytes\": {}\n", bucket.bytes));
    out.push_str(&format!("{}}}", " ".repeat(indent)));
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn extension_of(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Walks `root` and builds the aggregate report of the installation, with
/// the files that are not the installation set aside. Fails if `root` is not
/// a readable directory.
pub fn inventory(root: &Path) -> Result<Scan, String> {
    if !root.is_dir() {
        return Err(format!("not a directory: {}", root.display()));
    }
    let mut scan = Scan {
        report: Report {
            root_label: root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| root.display().to_string()),
            ..Report::default()
        },
        left_out: Vec::new(),
    };
    let mut top: Vec<PathBuf> = fs::read_dir(root)
        .map_err(|e| format!("read_dir {}: {e}", root.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    top.sort();
    for path in top {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let directory = path.is_dir();
        let mut visit = |relative: &str, bytes: u64| {
            let class = classify(relative);
            if class.is_counted() {
                let top = relative
                    .split_once('/')
                    .map_or(relative, |(first, _)| first);
                scan.report
                    .top_level
                    .entry(top.to_owned())
                    .or_default()
                    .add_file(bytes);
                scan.report.total.add_file(bytes);
                scan.report
                    .extensions
                    .entry(extension_of(relative))
                    .or_default()
                    .add_file(bytes);
            } else {
                scan.left_out.push(LeftOut {
                    path: relative.to_owned(),
                    class,
                    bytes,
                });
            }
        };
        if directory {
            // The path is taken from the root, so that it names the entry it
            // lies under and meets the rules as the audit writes them.
            walk(&path, &name, &mut visit)?;
        } else {
            visit(&name, file_size(&path)?);
        }
    }
    scan.left_out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(scan)
}

/// Recursively walks `dir`, calling `visit` with each file's size and its
/// path from the installation root (`above`, then the names under `dir`,
/// `/`-separated), in sorted order.
fn walk(dir: &Path, above: &str, visit: &mut dyn FnMut(&str, u64)) -> Result<(), String> {
    let mut children: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("read_dir {}: {e}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    children.sort();
    for child in children {
        let name = child
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let relative = if above.is_empty() {
            name
        } else {
            format!("{above}/{name}")
        };
        if child.is_dir() {
            walk(&child, &relative, visit)?;
        } else {
            visit(&relative, file_size(&child)?);
        }
    }
    Ok(())
}

fn file_size(path: &Path) -> Result<u64, String> {
    fs::metadata(path)
        .map(|m| m.len())
        .map_err(|e| format!("metadata {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture_tree(base: &Path) {
        // A miniature RT3-shaped tree: names/structure only matter, sizes are
        // chosen so aggregates are easy to assert.
        fs::create_dir_all(base.join("Data/CargoTypes")).unwrap();
        fs::create_dir_all(base.join("Data/2D")).unwrap();
        fs::create_dir_all(base.join("maps")).unwrap();
        fs::write(base.join("RT3.exe"), vec![0u8; 100]).unwrap();
        fs::write(base.join("Data/CargoTypes/Grain.cty"), vec![0u8; 10]).unwrap();
        fs::write(base.join("Data/CargoTypes/Steel.cty"), vec![0u8; 20]).unwrap();
        fs::write(base.join("Data/2D/rt3_2DDS.PK4"), vec![0u8; 40]).unwrap();
        fs::write(base.join("maps/Britain.gmp"), vec![0u8; 30]).unwrap();
    }

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("rt3ctl-tests")
            .join(format!("{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn aggregates_files_bytes_and_extensions() {
        let root = temp_root("aggregate");
        fixture_tree(&root);
        let report = inventory(&root).unwrap().report;
        assert_eq!(report.total.files, 5);
        assert_eq!(report.total.bytes, 200);
        let data = &report.top_level["Data"];
        assert_eq!((data.files, data.bytes), (3, 70));
        let maps = &report.top_level["maps"];
        assert_eq!((maps.files, maps.bytes), (1, 30));
        let exe = &report.top_level["RT3.exe"];
        assert_eq!((exe.files, exe.bytes), (1, 100));
        assert_eq!(
            (
                report.extensions["exe"].files,
                report.extensions["exe"].bytes
            ),
            (1, 100)
        );
        assert_eq!(
            (
                report.extensions["cty"].files,
                report.extensions["cty"].bytes
            ),
            (2, 30)
        );
        assert_eq!(
            (
                report.extensions["pk4"].files,
                report.extensions["pk4"].bytes
            ),
            (1, 40)
        );
        assert_eq!(
            (
                report.extensions["gmp"].files,
                report.extensions["gmp"].bytes
            ),
            (1, 30)
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn json_is_deterministic_and_sorted() {
        let root = temp_root("json");
        fixture_tree(&root);
        let first = inventory(&root).unwrap().report.to_json();
        let second = inventory(&root).unwrap().report.to_json();
        assert_eq!(first, second);
        assert!(first.starts_with("{\n  \"root\": \""));
        // Top-level map stays name-sorted (byte order: uppercase first):
        // Data before RT3.exe before maps.
        let data = first.find("\"Data\"").unwrap();
        let exe = first.find("\"RT3.exe\"").unwrap();
        let maps = first.find("\"maps\"").unwrap();
        assert!(data < exe && exe < maps);
        assert!(first.contains("\"files\": 5"));
        assert!(first.contains("\"bytes\": 200"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_missing_root() {
        let root = temp_root("missing").join("nope");
        assert!(inventory(&root).is_err());
    }
}
