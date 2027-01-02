//! `rt3ctl` — RT3Engine command line, and the library its commands and the
//! `rt3play` window host share (the session store of `session_cmd`, #197).
//!
//! Subcommands:
//!
//! - `inventory [--path DIR] [--json]` — a metadata-only inventory of a
//!   Railroad Tycoon 3 installation (file counts and byte sizes, never file
//!   contents). It backs the `docs/evidence/install-inventory-v1.json`
//!   artifact and is the milestone-0 bootstrap tool.
//! - `pk4 list [--path DIR] [--archive FILE]... [--json]` — parse PK4 asset
//!   archives and summarize them; with `--archive` prints that archive's
//!   entries instead of the aggregate summary. Backs
//!   `docs/evidence/pk4-archives-v1.json`.
//!
//! The installation root resolves from `--path`, else `RT3_HOME`. The
//! installation is treated read-only.

pub mod boot_cmd;
pub mod company_cmd;
pub mod diary;
pub mod durable;
pub mod experiment;
pub mod freight_cmd;
pub mod goal;
pub mod heading_cmd;
pub mod inventory;
pub mod map_cmd;
pub mod mirror;
pub mod models_cmd;
pub mod observe_cmd;
pub mod offers;
pub mod orders_cmd;
pub mod pk4_cmd;
pub mod player;
pub mod profile;
pub mod render_cmd;
pub mod save_cmd;
pub mod save_diff;
pub mod session_cmd;
pub mod share;
pub mod sim_cmd;
pub mod typed_cmd;
pub mod whose;

use std::path::PathBuf;

/// Resolves an install-backed fixture named by an environment variable. A
/// relative value is always taken from the repository root, as the evidence
/// docs give it, never from the crate directory the tests run in.
#[cfg(test)]
pub(crate) fn fixture_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    if path.is_absolute() {
        return Some(path);
    }
    Some(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
}

/// The installation root: `--path` if given, else `RT3_HOME`.
pub fn install_root(explicit: Option<PathBuf>) -> Option<PathBuf> {
    explicit.or_else(|| std::env::var_os("RT3_HOME").map(PathBuf::from))
}
