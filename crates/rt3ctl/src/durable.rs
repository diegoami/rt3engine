//! Durable, exclusive writes for a checkpoint and log pair (#112), shared by
//! the order commands (`orders_cmd`) and the session commands
//! (`session_cmd`).
//!
//! A file is replaced through a private temporary file in its directory, a
//! rename and a directory sync; a new file is published with a hard link, so
//! it never replaces one that appeared meanwhile. Each file of a pair has a
//! lock file beside it, held for the whole command.

use std::fs;
use std::path::{Path, PathBuf};

use rt3_kit::save::sha256;

fn digest_hex(bytes: &[u8]) -> String {
    sha256(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// How a file replacement failed.
#[derive(Debug)]
pub(crate) enum WriteFailure {
    /// The file was not replaced; it keeps its previous contents.
    NotReplaced(std::io::Error),
    /// The new contents are in place, but syncing the directory failed, so
    /// the replacement may not survive a power loss.
    NotDurable(std::io::Error),
}

/// Replaces `path` with `bytes`: they go to a new, exclusively created
/// temporary file in the same directory, private (`0600` on Unix) while it
/// is written. It then takes the replaced file's permissions, or the default
/// a new file would get, is flushed, and is renamed over `path`. The
/// directory is then synced (on Unix). A failure before the rename leaves
/// `path` as it was ([`WriteFailure::NotReplaced`]); a failed sync after it
/// is [`WriteFailure::NotDurable`].
pub(crate) fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), WriteFailure> {
    let directory = parent_directory(path);
    let temporary = write_temporary(directory, path, bytes).map_err(WriteFailure::NotReplaced)?;
    if let Err(error) = rename_over(&temporary, path) {
        fs::remove_file(&temporary).ok();
        return Err(WriteFailure::NotReplaced(error));
    }
    sync_directory(directory).map_err(WriteFailure::NotDurable)
}

/// Renames a file over another. On Windows that is refused while anybody has the other open,
/// as a virus scanner or the search index has for a moment after it was written: it is tried
/// again for two seconds, as long as that is the reason.
pub fn rename_over(from: &Path, to: &Path) -> std::io::Result<()> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        // Access denied, a sharing and a locking violation.
        let held = |error: &std::io::Error| matches!(error.raw_os_error(), Some(5 | 32 | 33));
        match fs::rename(from, to) {
            Err(error) if cfg!(windows) && held(&error) && std::time::Instant::now() < end => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            done => return done,
        }
    }
}

/// Creates `path` with `bytes` only if nothing exists there: the temporary
/// file is hard-linked to `path`, which fails rather than replacing a file
/// that appeared in the meantime.
/// Only that collision reports `ErrorKind::AlreadyExists`.
pub(crate) fn publish_new(path: &Path, bytes: &[u8]) -> Result<(), WriteFailure> {
    let directory = parent_directory(path);
    let temporary = write_temporary(directory, path, bytes).map_err(WriteFailure::NotReplaced)?;
    let linked = fs::hard_link(&temporary, path);
    fs::remove_file(&temporary).ok();
    linked.map_err(WriteFailure::NotReplaced)?;
    sync_directory(directory).map_err(WriteFailure::NotDurable)
}

/// Writes `bytes` to a new temporary file in `directory` and returns its
/// path. The file is private while written, then takes `target`'s
/// permissions if it exists, otherwise those it was created with.
fn write_temporary(directory: &Path, target: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    let (temporary, mut file) = create_temporary(directory)?;
    let written = (|| {
        let permissions = match fs::metadata(target) {
            Ok(existing) => existing.permissions(),
            Err(_) => default_permissions(directory)?,
        };
        file.write_all(bytes)?;
        file.set_permissions(permissions)?;
        file.sync_all()
    })();
    drop(file);
    match written {
        Ok(()) => Ok(temporary),
        Err(error) => {
            fs::remove_file(&temporary).ok();
            Err(error)
        }
    }
}

/// Creates a new temporary file with a short name in `directory`, private
/// to its owner from the start on Unix (mode `0600`).
fn create_temporary(directory: &Path) -> std::io::Result<(PathBuf, fs::File)> {
    for attempt in 0..64u32 {
        let path = directory.join(format!(".rt3ctl-{}-{attempt}.tmp", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    // Not `AlreadyExists`: that kind means the destination is occupied.
    Err(std::io::Error::other("no free temporary file name"))
}

/// The permissions an ordinary new file in `directory` gets (the umask
/// applied on Unix), read from a short-lived probe file.
fn default_permissions(directory: &Path) -> std::io::Result<fs::Permissions> {
    for attempt in 0..64u32 {
        let path = directory.join(format!(".rt3ctl-{}-{attempt}.mode", std::process::id()));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => {
                let permissions = file.metadata().map(|m| m.permissions());
                drop(file);
                fs::remove_file(&path).ok();
                return permissions;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    // Not `AlreadyExists`: that kind means the destination is occupied.
    Err(std::io::Error::other("no free probe file name"))
}

pub(crate) fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// Where `path` really is: its directory resolved through links, and a
/// link in its own name followed to the end (a dangling one too), up to a
/// bound. `None` when the directory does not exist or the chain does not
/// end: such a path holds nothing yet, and the command fails on it later
/// with its own reason.
fn resolved_place(path: &Path) -> Option<PathBuf> {
    let mut current = path.to_path_buf();
    for _ in 0..40 {
        if !fs::symlink_metadata(&current).is_ok_and(|meta| meta.file_type().is_symlink()) {
            let directory = fs::canonicalize(parent_directory(&current)).ok()?;
            return Some(directory.join(current.file_name()?));
        }
        let target = fs::read_link(&current).ok()?;
        current = if target.is_absolute() {
            target
        } else {
            parent_directory(&current).join(target)
        };
    }
    None
}

/// Refuses a checkpoint or log path inside the installation root (#163).
/// The installation is read-only: the writing commands put nothing in it,
/// neither the files nor the lock files that sit beside them, so a pair's
/// directories are what count. Paths are compared as they resolve, through
/// links, so a link into the installation is refused as the directory
/// itself is. With no root given (`--path`, else `RT3_HOME`), or a root
/// that does not exist, there is nothing to protect and nothing is refused.
pub(crate) fn refuse_inside_installation(
    root: Option<PathBuf>,
    paths: &[&Path],
) -> Result<(), String> {
    let Some(root) = root.and_then(|root| fs::canonicalize(root).ok()) else {
        return Ok(());
    };
    for path in paths {
        if resolved_place(path).is_some_and(|place| place.starts_with(&root)) {
            return Err(format!(
                "{}: inside the installation root, which is read-only; keep a session's \
                 checkpoint and log (and their lock files) outside it",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Refuses to write any other file inside an installation: the one given (`--path`) and those
/// the environment names, of every profile. They are read alone.
pub fn refuse_file_in_an_installation(given: Option<&Path>, file: &Path) -> Result<(), String> {
    let named = rt3_kit::profile::Profile::ALL
        .into_iter()
        .filter_map(|profile| std::env::var_os(profile.root_variable()).map(PathBuf::from));
    for root in given.map(Path::to_path_buf).into_iter().chain(named) {
        let Ok(root) = fs::canonicalize(root) else {
            continue;
        };
        if resolved_place(file).is_some_and(|place| place.starts_with(&root)) {
            return Err(format!(
                "{}: inside the installation root, which is read-only; write it elsewhere",
                file.display()
            ));
        }
    }
    Ok(())
}

/// Syncs a directory so renames in it are durable (Unix; a no-op elsewhere,
/// where the standard library offers no directory flush).
pub(crate) fn sync_directory(directory: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    fs::File::open(directory)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = directory;
    Ok(())
}

/// Makes an existing file and its directory entry durable. Windows flushes
/// only through a handle with write access.
pub(crate) fn sync_existing(path: &Path) -> std::io::Result<()> {
    let file = if cfg!(windows) {
        fs::OpenOptions::new().write(true).open(path)?
    } else {
        fs::File::open(path)?
    };
    file.sync_all()?;
    sync_directory(parent_directory(path))
}

/// The lock file for one file of a pair: `.rt3ctl-<16 hex digits>.lock`
/// beside it, named from a hash of its lower-cased file name, so the length
/// is fixed and two spellings of one name on a case-insensitive file system
/// share a lock.
pub(crate) fn lock_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let hash = digest_hex(name.as_bytes());
    parent_directory(path).join(format!(".rt3ctl-{}.lock", &hash[..16]))
}

/// Takes exclusive locks for both files of a pair for the rest of the
/// command, so two commands that share either file never write at once.
/// The locks are released when the returned files close, including when
/// the process ends.
pub(crate) fn lock_pair(checkpoint: &Path, log: &Path) -> Result<Vec<Lock>, String> {
    let mut paths = vec![lock_path(checkpoint), lock_path(log)];
    paths.sort();
    paths.dedup();
    paths
        .iter()
        .map(|path| lock_file(path, checkpoint))
        .collect()
}

/// Like [`lock_pair`], but a lock file is never reached through a symbolic
/// link: an existing lock path that is not a regular file is refused, a new
/// one is created exclusively (which does not follow a link), and the file
/// opened must still be the regular file at the path. Taking a lock thus
/// never creates or opens a file elsewhere, such as the pair's own log.
pub(crate) fn lock_pair_no_follow(checkpoint: &Path, log: &Path) -> Result<Vec<Lock>, String> {
    let mut paths = vec![lock_path(checkpoint), lock_path(log)];
    paths.sort();
    paths.dedup();
    paths
        .iter()
        .map(|path| lock_file_no_follow(path, checkpoint))
        .collect()
}

fn lock_file_no_follow(path: &Path, checkpoint: &Path) -> Result<Lock, String> {
    let not_regular = || {
        format!(
            "{}: the lock file is not a regular file (a symbolic link or another kind); \
             remove it and try again",
            path.display()
        )
    };
    let mut opened = None;
    for _ in 0..8 {
        match fs::symlink_metadata(path) {
            Ok(metadata) if !metadata.file_type().is_file() => return Err(not_regular()),
            Ok(_) => {
                // Without create: a path swapped for a link meanwhile cannot
                // create anything, and is caught by the check below.
                let file = fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(path)
                    .or_else(|_| fs::File::open(path))
                    .map_err(|error| {
                        format!("{}: cannot open the lock file ({error})", path.display())
                    })?;
                opened = Some(file);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .open(path)
                {
                    Ok(file) => {
                        opened = Some(file);
                        break;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(create) => {
                        return Err(format!(
                            "{}: cannot create the lock file ({create}); the first command on \
                             a pair needs write access to the directories of the checkpoint \
                             and the log",
                            path.display()
                        ))
                    }
                }
            }
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    let file = opened.ok_or_else(|| format!("{}: the lock file keeps changing", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let held = file
            .metadata()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        match fs::symlink_metadata(path) {
            Ok(now)
                if now.file_type().is_file()
                    && now.dev() == held.dev()
                    && now.ino() == held.ino() => {}
            _ => return Err(not_regular()),
        }
    }
    take_lock(file, path, checkpoint)
}

fn lock_file(path: &Path, checkpoint: &Path) -> Result<Lock, String> {
    let file = match fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
    {
        Ok(file) => file,
        Err(create) => fs::File::open(path).map_err(|_| {
            format!(
                "{}: cannot create the lock file ({create}); the first command on a pair \
                 needs write access to the directories of the checkpoint and the log",
                path.display()
            )
        })?,
    };
    take_lock(file, path, checkpoint)
}

/// A lock file that is held. It is unlocked when it is let go, not only closed: a
/// child process that another thread is starting has the open file too for a
/// moment, and would hold the lock on.
#[derive(Debug)]
pub(crate) struct Lock(fs::File);

impl Drop for Lock {
    fn drop(&mut self) {
        // Closing it is what is left if this fails.
        let _ = self.0.unlock();
    }
}

/// Locks an opened lock file without waiting.
fn take_lock(file: fs::File, path: &Path, checkpoint: &Path) -> Result<Lock, String> {
    match file.try_lock() {
        Ok(()) => Ok(Lock(file)),
        Err(fs::TryLockError::WouldBlock) => Err(format!(
            "another rt3ctl command is updating {} or its log; try again when it has \
             finished",
            checkpoint.display()
        )),
        Err(fs::TryLockError::Error(error)) => {
            Err(format!("{}: cannot lock: {error}", path.display()))
        }
    }
}

/// Whether two paths may name the same file: equal lock keys (same
/// directory spelling and case-folded name), or equal canonical directories
/// with case-folded names.
pub(crate) fn same_file_path(a: &Path, b: &Path) -> bool {
    let canonical = |path: &Path| {
        fs::canonicalize(parent_directory(path))
            .ok()
            .map(|directory| {
                directory.join(
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase(),
                )
            })
    };
    lock_path(a) == lock_path(b)
        || matches!((canonical(a), canonical(b)), (Some(x), Some(y)) if x == y)
}

/// A command line over a checkpoint and log pair, with each path quoted for
/// the platform's shell when it needs quoting: `rt3ctl <subcommand>
/// --checkpoint <file> --log <file>`.
pub(crate) fn pair_command(subcommand: &str, checkpoint: &Path, log: &Path) -> String {
    format!(
        "rt3ctl {subcommand} --checkpoint {} --log {}",
        shell_quote(checkpoint),
        shell_quote(log)
    )
}

/// Quotes a path for the platform's shell when it needs quoting: single
/// quotes for a POSIX shell, double quotes on Windows.
pub(crate) fn shell_quote(path: &Path) -> String {
    let text = path.display().to_string();
    let plain = !text.is_empty()
        && text.chars().all(|c| {
            c.is_ascii_alphanumeric() || "/._-+=:,@".contains(c) || (cfg!(windows) && c == '\\')
        });
    if plain {
        text
    } else if cfg!(windows) {
        format!("\"{text}\"")
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that another program has open for a moment, as a virus scanner does, is replaced
    /// when it lets go; one that is held for good is left as it was, and that is said.
    #[cfg(windows)]
    #[test]
    fn a_file_held_for_a_moment_is_replaced_all_the_same() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("rt3ctl-held-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("checkpoint.json");
        fs::write(&path, b"before").unwrap();
        // Reading and writing are shared, and replacing is not.
        let hold = || fs::OpenOptions::new().read(true).share_mode(3).open(&path);
        let held = hold().unwrap();
        assert!(fs::rename(&path, dir.join("other")).is_err(), "it is held");
        std::thread::scope(|scope| {
            scope.spawn(move || {
                std::thread::sleep(Duration::from_millis(400));
                drop(held);
            });
            replace_file(&path, b"after").unwrap();
        });
        assert_eq!(fs::read(&path).unwrap(), b"after");
        let held = hold().unwrap();
        let refused = replace_file(&path, b"later");
        assert!(matches!(refused, Err(WriteFailure::NotReplaced(_))));
        drop(held);
        assert_eq!(fs::read(&path).unwrap(), b"after");
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            1,
            "nothing is left over"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A lock let go can be taken at once while other threads start programs,
    /// which have its open file until they run.
    #[cfg(unix)]
    #[test]
    fn a_lock_let_go_is_free_while_a_child_starts() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let dir = std::env::temp_dir().join(format!("rt3ctl-lock-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.lock");
        let done = AtomicBool::new(false);
        let refused = std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        // Another directory makes it fork and exec.
                        let mut child = std::process::Command::new("true");
                        let _ = child.current_dir("/").status();
                    }
                });
            }
            let end = std::time::Instant::now() + std::time::Duration::from_secs(1);
            let mut refused = 0;
            while std::time::Instant::now() < end {
                refused += usize::from(lock_file(&path, &path).is_err());
            }
            done.store(true, Ordering::Relaxed);
            refused
        });
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(refused, 0);
    }

    /// #156: the lock key folds the case of the file name only, so two
    /// spellings of one name share a lock (the protection on a
    /// case-insensitive file system) while the same name in two directories,
    /// and different names, do not.
    #[test]
    fn lock_path_folds_case_in_the_name_only() {
        let lower = lock_path(Path::new("data/Orders.JSONL"));
        assert_eq!(lower, lock_path(Path::new("data/orders.jsonl")));
        assert_eq!(lower.parent(), Some(Path::new("data")));
        assert_ne!(lower, lock_path(Path::new("other/orders.jsonl")));
        assert_ne!(
            lock_path(Path::new("d/a.jsonl")),
            lock_path(Path::new("d/b.jsonl"))
        );
        let name = lower.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with(".rt3ctl-") && name.ends_with(".lock") && name.len() == 29,
            "{name}"
        );
    }

    /// #112: running out of temporary names is not reported as the
    /// destination being occupied, which is what `AlreadyExists` means to
    /// init.
    #[test]
    fn exhausted_temporary_names_are_not_a_collision() {
        let directory =
            std::env::temp_dir().join(format!("rt3ctl-exhausted-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        for attempt in 0..64u32 {
            let name = format!(".rt3ctl-{}-{attempt}.tmp", std::process::id());
            fs::write(directory.join(name), b"").unwrap();
        }
        let target = directory.join("orders.jsonl");
        let result = publish_new(&target, b"");
        let vacant = !target.exists();
        fs::remove_dir_all(&directory).ok();
        match result {
            Err(WriteFailure::NotReplaced(error)) => {
                assert_ne!(error.kind(), std::io::ErrorKind::AlreadyExists, "{error}");
            }
            _ => panic!("publishing without a temporary name must fail"),
        }
        assert!(vacant);
    }

    /// #112: a replacement is private to its owner before any byte is
    /// written to it.
    #[cfg(unix)]
    #[test]
    fn temporary_files_are_private_from_creation() {
        use std::os::unix::fs::PermissionsExt;
        let directory = std::env::temp_dir().join(format!("rt3ctl-private-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let (path, file) = create_temporary(&directory).unwrap();
        let mode = file.metadata().unwrap().permissions().mode() & 0o777;
        drop(file);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&directory).ok();
        assert_eq!(mode, 0o600);
    }
}
