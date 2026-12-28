//! The session host over a joined checkpoint and log pair (#197): the
//! [`OrderSink`] that keeps each order and each save in `rt3ctl`'s session
//! store, and the one call that opens a pair for play.
//!
//! The pair is the one `rt3ctl sim session init` makes and every
//! `rt3ctl sim session` command reads: what the window writes, the CLI
//! resumes, and the other way round. Opening takes both locks, so the CLI
//! and a second window are refused while the window has the pair. The
//! window's Reopen (#314) lets go of the pair and opens it again.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use client_core::session_scene::SavedTrack;
use client_core::view::ViewState;
use engine::session::{Session, SessionOrder};
use engine::site::StationMark;
use rt3_kit::profile::Profile;
use rt3_kit::sparse::SparseBlobCollection;
use rt3ctl::session_cmd::{Choice, Opened, Progress, SessionStore};

use crate::assets::{ground, map_file, Assets};
use crate::host::{OrderSink, SessionHost};
use crate::launch::{Seen, Shelf};

/// `rt3ctl`'s store as the host's sink. It reopens the pair it keeps.
pub struct StoreSink {
    store: SessionStore,
    /// The original's models, read once, which a reopened session draws
    /// with as well.
    assets: Option<Rc<Assets>>,
}

impl StoreSink {
    pub fn new(store: SessionStore) -> StoreSink {
        StoreSink {
            store,
            assets: None,
        }
    }

    /// The folder the game lies in.
    fn shelf(&self) -> Shelf {
        let profile = self.store.profile().unwrap_or_default();
        Shelf::around(&self.store.command().checkpoint, profile)
    }

    /// The same with the models its host draws with already.
    pub(crate) fn with_assets(self, assets: Option<Rc<Assets>>) -> StoreSink {
        StoreSink { assets, ..self }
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

    fn keep_state(&mut self, session: &Session, title: &str) -> Result<(), String> {
        self.shelf().keep_state(&self.store, session, title)
    }

    fn states(&self, session: &Session) -> Vec<(String, String)> {
        let map = session.world().map_name.trim_end_matches(".gmp");
        self.shelf().named_states(map)
    }

    fn kept_in(&self) -> String {
        let command = self.store.command();
        format!(
            "{} + {}",
            file_name(&command.checkpoint),
            file_name(&command.log)
        )
    }

    fn profile(&self) -> Profile {
        self.store.profile().unwrap_or_default()
    }

    fn reopen(&mut self) -> Result<(Session, SavedTrack), String> {
        // The pair is locked while this store holds it: let go of it, and
        // take it back if it cannot be opened again.
        self.store.release_locks();
        let opened = self.store.reopen().map_err(|refusal| refusal.to_string())?;
        let saved = SavedTrack::from_collection(&opened.track)
            .ok_or("the save's track pieces have a footprint that cannot be decoded")?
            .with_stations(opened.stations);
        self.store = opened.store;
        Ok((opened.session, saved))
    }

    fn lock_again(&mut self) -> Result<(), String> {
        self.store
            .lock_again()
            .map_err(|refusal| refusal.to_string())
    }

    fn models(&self) -> Option<Rc<Assets>> {
        self.assets.clone()
    }
}

/// A pair's file name, else its path, as the window names where the
/// session is kept.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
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
    let kept = Opening::new(checkpoint, log, path);
    open_as(kept, view, width, height)
}

/// A pair and how it is opened.
pub struct Opening {
    pub checkpoint: PathBuf,
    pub log: PathBuf,
    /// The installation root, else the profile's variable.
    pub path: Option<PathBuf>,
    /// The profile it is played under.
    pub choice: Choice,
    /// The declared geometry instead of the installation's models.
    pub boxes: bool,
}

impl Opening {
    /// With no profile named, and with the models.
    pub fn new(checkpoint: PathBuf, log: PathBuf, path: Option<PathBuf>) -> Opening {
        Opening {
            checkpoint,
            log,
            path,
            choice: Choice::default(),
            boxes: false,
        }
    }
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
    let mut kept = Opening::new(checkpoint, log, path);
    kept.boxes = true;
    open_as(kept, view, width, height)
}

/// Opens the pair for play under its profile. The models come from the folder
/// the session was booted from.
pub fn open_as(
    kept: Opening,
    view: impl FnOnce(&Session) -> ViewState,
    width: u32,
    height: u32,
) -> Result<SessionHost, String> {
    let diary = rt3ctl::diary::beside(&kept.checkpoint);
    let progress = Progress::default();
    let seen = Seen::of(&progress);
    let opened =
        SessionStore::open_seen(kept.checkpoint, kept.log, kept.path, kept.choice, &progress)
            .map_err(|refusal| refusal.to_string())?;
    let mut host = show(opened, kept.boxes, view, width, height)?;
    host.go_on_with_log(seen.take(), &diary);
    Ok(host)
}

/// A host for a pair that is open.
pub fn show(
    opened: Opened,
    boxes: bool,
    view: impl FnOnce(&Session) -> ViewState,
    width: u32,
    height: u32,
) -> Result<SessionHost, String> {
    let drawn = Drawn {
        track: opened.track,
        stations: opened.stations,
        root: opened.root.filter(|_| !boxes),
    };
    let (host, assets) = host_of(opened.session, drawn, view, width, height)?;
    let store = opened.store;
    Ok(host.with_sink(Box::new(StoreSink { store, assets })))
}

/// What a session is drawn with beside itself: the save's track and stations, and the
/// installation whose models are read.
pub(crate) struct Drawn {
    pub track: SparseBlobCollection,
    pub stations: Vec<StationMark>,
    pub root: Option<PathBuf>,
}

/// A host for a session that is kept nowhere, and the models it draws with.
pub(crate) fn host_of(
    session: Session,
    drawn: Drawn,
    view: impl FnOnce(&Session) -> ViewState,
    width: u32,
    height: u32,
) -> Result<(SessionHost, Option<Rc<Assets>>), String> {
    let saved = SavedTrack::from_collection(&drawn.track)
        .ok_or("the save's track pieces have a footprint that cannot be decoded")?
        .with_stations(drawn.stations);
    let view = view(&session);
    let types = session.track_site().footprints.iter();
    let industries = session.industry_rules().into_iter();
    let models: Vec<String> = types
        .map(|footprint| footprint.building_type.clone())
        .chain(
            industries
                .flat_map(|rules| rules.types.iter().chain(&rules.houses))
                .map(|one| one.model.clone()),
        )
        // What the player builds beside the track.
        .chain(engine::services::Serves::ALL.map(|one| one.building_type().to_string()))
        .chain(crate::assets::STATIONS.map(str::to_string))
        // What stands in its towns, and may come to stand there.
        .chain(session.building_looks())
        .collect();
    // No installation, or one without the models: the declared geometry.
    let host = SessionHost::new(session, saved, view, width, height);
    let assets = drawn.root.and_then(|root| {
        let mut assets = Assets::load(&root, &models)?;
        let world = host.session().world();
        if let Some(bytes) = map_file(&root, world) {
            assets.ground = (host.terrain()).and_then(|terrain| ground(&bytes, terrain));
            assets.plant(&root, &bytes);
            assets.labels = rt3_kit::labels::read(&bytes);
            let standing = rt3_kit::standing::read(&bytes);
            let pieces = standing.map(|all| all.pieces).unwrap_or_default();
            let track = rt3_kit::rail::track(&bytes);
            let masts = track.and_then(|track| rt3_kit::rail::track_masts(&track));
            let masts = masts.unwrap_or_default();
            assets.saved_pieces = crate::world::SavedPieces::new(&pieces, &masts);
            // A save has a ground of its own.
            let grid = rt3_kit::terrain::read_framed(&bytes);
            assets.flat = grid.is_some_and(|grid| grid != world.terrain);
            assets.map = bytes;
        }
        Some(assets)
    });
    let assets = assets.map(Rc::new);
    Ok(match &assets {
        Some(all) => (host.with_assets(Rc::clone(all)), assets),
        None => (host, None),
    })
}
