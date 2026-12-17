//! The session host over a joined checkpoint and log pair (#197): the
//! [`OrderSink`] that keeps each order and each save in `rt3ctl`'s session
//! store, and the one call that opens a pair for play.
//!
//! The pair is the one `rt3ctl sim session init` makes and every
//! `rt3ctl sim session` command reads: what the window writes, the CLI
//! resumes, and the other way round. Opening takes both locks, so the CLI
//! and a second window are refused while the window has the pair.

use std::path::PathBuf;

use client_core::session_scene::SavedTrack;
use client_core::view::ViewState;
use engine::session::{Session, SessionOrder};
use rt3ctl::session_cmd::SessionStore;

use crate::host::{OrderSink, SessionHost};

/// `rt3ctl`'s store as the host's sink.
pub struct StoreSink {
    store: SessionStore,
}

impl StoreSink {
    pub fn new(store: SessionStore) -> StoreSink {
        StoreSink { store }
    }
}

impl OrderSink for StoreSink {
    fn before(&mut self, session: &Session) -> Result<(), String> {
        self.store.save(session).map_err(|error| error.to_string())
    }

    fn committed(&mut self, session: &Session, order: &SessionOrder) -> Result<(), String> {
        self.store
            .commit(session, order)
            .map_err(|error| error.to_string())
    }

    fn save(&mut self, session: &Session) -> Result<(), String> {
        self.store.save(session).map_err(|error| error.to_string())
    }
}

/// Opens the pair for play: the session as the checkpoint and log produce
/// it, with the save's track pieces to draw, a core in step with the
/// session's history, and every later order and save kept in the pair.
/// `path` is the installation root, else `RT3_HOME`. `view` chooses the
/// opening view from the session (its map's size, say), which is booted once.
/// With an installation, the original's models are read once for the 3D
/// view ([`crate::assets`]); [`open_declared`] plays without them.
pub fn open(
    checkpoint: PathBuf,
    log: PathBuf,
    path: Option<PathBuf>,
    view: impl FnOnce(&Session) -> ViewState,
    width: u32,
    height: u32,
) -> Result<SessionHost, String> {
    play(checkpoint, log, path, view, width, height, true)
}

/// Opens the pair for play as [`open`] does, but without the original's
/// models: the 3D view keeps the declared geometry.
pub fn open_declared(
    checkpoint: PathBuf,
    log: PathBuf,
    path: Option<PathBuf>,
    view: impl FnOnce(&Session) -> ViewState,
    width: u32,
    height: u32,
) -> Result<SessionHost, String> {
    play(checkpoint, log, path, view, width, height, false)
}

fn play(
    checkpoint: PathBuf,
    log: PathBuf,
    path: Option<PathBuf>,
    view: impl FnOnce(&Session) -> ViewState,
    width: u32,
    height: u32,
    with_models: bool,
) -> Result<SessionHost, String> {
    let root = rt3ctl::install_root(path.clone());
    let opened =
        SessionStore::open(checkpoint, log, path).map_err(|refusal| refusal.to_string())?;
    let saved = SavedTrack::from_collection(&opened.track)
        .ok_or("the save's track pieces have a footprint that cannot be decoded")?
        .with_stations(opened.stations);
    let view = view(&opened.session);
    let stations: Vec<String> = opened
        .session
        .track_site()
        .footprints
        .iter()
        .map(|footprint| footprint.building_type.clone())
        .collect();
    let host = SessionHost::new(opened.session, saved, view, width, height)
        .with_sink(Box::new(StoreSink::new(opened.store)));
    // No installation, or one without the models: the declared geometry.
    let assets = root
        .filter(|_| with_models)
        .and_then(|root| crate::assets::Assets::load(&root, &stations));
    Ok(match assets {
        Some(assets) => host.with_assets(std::rc::Rc::new(assets)),
        None => host,
    })
}
