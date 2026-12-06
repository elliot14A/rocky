use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use fd_lock::{RwLock, RwLockWriteGuard};
use snafu::ResultExt;

use crate::error::{IoSnafu, Result};

const LOCK_FILE_NAME: &str = ".rocky.lock";

/// Guards concurrent, cross-process mutation of a single environment's
/// `keys.nix` and `secrets.nix`/`*.age` files.
///
/// `rocky up` (host key registration + Agenix rekey) and `rocky secret
/// new`/`edit`/`rekey` all read-modify-write these files. Two `rocky`
/// processes (two operators, or a human and a CI job) touching the same
/// environment at the same time can otherwise interleave writes and corrupt
/// `keys.nix` or `secrets.nix`, or rekey against a stale recipient list.
///
/// This takes an OS advisory lock (`flock(2)` via the `fd-lock` crate) on
/// `environments/<env>/.rocky.lock`, scoped per-environment so unrelated
/// environments never block each other. Advisory locks are released by the
/// kernel automatically when the holding process exits or crashes, so a
/// killed `rocky` process can never leave a stale lock behind.
///
/// Every call site that mutates `keys.nix`/`secrets.nix` for an environment
/// — the CLI commands *and* the TUI actions that bypass them — must acquire
/// this lock itself, once, around its own critical section. Do not acquire
/// it in more than one place within the same call stack (e.g. both in
/// `rocky up` and inside the `agenix --rekey` helper it calls): `flock` is
/// per open-file-description, so a second `open()` + lock from the *same*
/// process on the *same* file blocks forever instead of succeeding.
pub struct EnvLock {
    inner: RwLock<File>,
    path: PathBuf,
}

impl EnvLock {
    /// Opens (creating if necessary) the lock file for `env_dir`. Does not
    /// block or acquire the lock yet — call [`EnvLock::acquire`] for that.
    pub fn open(env_dir: &Path) -> Result<Self> {
        let path = env_dir.join(LOCK_FILE_NAME);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .context(IoSnafu { path: path.clone() })?;
        Ok(Self {
            inner: RwLock::new(file),
            path,
        })
    }

    /// Blocks until an exclusive lock on this environment is held. Prints an
    /// informational message if another process already holds it, so a
    /// human doesn't mistake the wait for a hang.
    pub fn acquire(&mut self) -> Result<RwLockWriteGuard<'_, File>> {
        let already_held = self.inner.try_write().is_err();
        if already_held {
            crate::ui::info(format!(
                "Waiting for lock on environment at '{}' (another rocky process is modifying it)...",
                self.path.display()
            ));
        }

        self.inner.write().context(IoSnafu {
            path: self.path.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn test_acquire_is_exclusive_across_handles() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path();

        let mut first = EnvLock::open(env_dir).unwrap();
        let _first_guard = first.acquire().unwrap();

        // A second, independent `EnvLock::open` on the same directory
        // (simulating a second process) must not be able to acquire the
        // lock while the first guard is alive.
        let mut second = EnvLock::open(env_dir).unwrap();
        assert!(second.inner.try_write().is_err());
    }

    #[test]
    fn test_acquire_succeeds_after_release() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path();

        {
            let mut first = EnvLock::open(env_dir).unwrap();
            let _guard = first.acquire().unwrap();
        } // guard and `first` dropped here, releasing the lock

        let mut second = EnvLock::open(env_dir).unwrap();
        assert!(second.acquire().is_ok());
    }

    #[test]
    fn test_blocking_acquire_waits_for_release_across_threads() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().to_path_buf();
        let (ready_tx, ready_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let (done_tx, done_rx) = mpsc::channel::<()>();

        let holder_dir = env_dir.clone();
        let holder = std::thread::spawn(move || {
            let mut lock = EnvLock::open(&holder_dir).unwrap();
            let _guard = lock.acquire().unwrap();
            ready_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        });

        ready_rx.recv_timeout(Duration::from_secs(5)).unwrap();

        let waiter_dir = env_dir.clone();
        let waiter = std::thread::spawn(move || {
            let mut lock = EnvLock::open(&waiter_dir).unwrap();
            let _guard = lock.acquire().unwrap();
            done_tx.send(()).unwrap();
        });

        // The waiter must still be blocked a moment later, since the holder
        // hasn't released yet.
        assert!(done_rx.recv_timeout(Duration::from_millis(200)).is_err());

        release_tx.send(()).unwrap();
        holder.join().unwrap();

        // Now the waiter must succeed promptly.
        done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        waiter.join().unwrap();
    }
}
