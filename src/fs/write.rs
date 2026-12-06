use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use snafu::ResultExt;
use tap::prelude::*;

use super::dir::{ensure_dir, ensure_no_symlink_ancestors};
use crate::error::{AlreadyExistsSnafu, InsecurePathSnafu, IoSnafu, Kind, Result, RockyError};

fn ensure_safe_parent(parent: &Path) -> Result<()> {
    ensure_no_symlink_ancestors(parent)?;
    if let Ok(meta) = std::fs::symlink_metadata(parent) {
        if meta.file_type().is_symlink() {
            return InsecurePathSnafu {
                path: parent.to_path_buf(),
                reason: "parent directory cannot be a symlink".to_string(),
            }
            .fail();
        }
    }
    ensure_dir(parent)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    ensure_safe_parent(parent)?;

    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            let _ = std::fs::remove_file(path);
        }
    }

    let mut temp = tempfile::Builder::new()
        .prefix(".rocky-tmp-")
        .tempfile_in(parent)
        .context(IoSnafu { path: parent })?;

    temp.write_all(bytes).context(IoSnafu { path })?;
    temp.flush().context(IoSnafu { path })?;

    temp.persist(path).map_err(|e| RockyError::Io {
        path: path.to_path_buf(),
        source: e.error,
    })?;

    Ok(())
}

pub fn write_file(path: &Path, content: &str) -> Result<()> {
    atomic_write(path, content.as_bytes())
        .tap_ok(|_| tracing::debug!(path = %path.display(), "wrote file"))
}

pub fn write_file_bytes(path: &Path, content: &[u8]) -> Result<()> {
    atomic_write(path, content)
        .tap_ok(|_| tracing::debug!(path = %path.display(), "wrote file bytes"))
}

pub fn write_file_bytes_new(path: &Path, content: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    ensure_safe_parent(parent)?;

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                AlreadyExistsSnafu {
                    kind: Kind::Secret,
                    name: path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string()),
                    path: path.to_path_buf(),
                }
                .build()
            } else {
                RockyError::Io {
                    path: path.to_path_buf(),
                    source: e,
                }
            }
        })?;

    file.write_all(content).context(IoSnafu { path })?;
    file.flush().context(IoSnafu { path })?;
    tracing::debug!(path = %path.display(), "created new file bytes atomically");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_write_file_creates_nested_parent_dirs() {
        let dir = tempdir().unwrap();
        let target = dir.path().join("nested").join("sub").join("file.txt");

        assert!(write_file(&target, "content").is_ok());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "content");
    }

    #[test]
    fn test_write_file_removes_existing_symlink_safely() {
        let dir = tempdir().unwrap();
        let sensitive = dir.path().join("sensitive.txt");
        std::fs::write(&sensitive, "original-sensitive").unwrap();

        let link = dir.path().join("link.txt");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&sensitive, &link).unwrap();

        #[cfg(unix)]
        {
            assert!(write_file(&link, "new-content").is_ok());
            // Link is replaced with regular file, target is untouched
            assert_eq!(
                std::fs::read_to_string(&sensitive).unwrap(),
                "original-sensitive"
            );
            assert_eq!(std::fs::read_to_string(&link).unwrap(), "new-content");
            assert!(!link.is_symlink());
        }
    }

    #[cfg(unix)]
    #[test]
    fn test_write_file_rejects_symlinked_parent_dir() {
        let dir = tempdir().unwrap();
        let outside = tempdir().unwrap();
        let link_dir = dir.path().join("linked-parent");
        std::os::unix::fs::symlink(outside.path(), &link_dir).unwrap();

        let target = link_dir.join("file.txt");
        let res = write_file(&target, "secret");
        assert!(matches!(res, Err(RockyError::InsecurePath { .. })));
        assert!(!outside.path().join("file.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn test_write_file_rejects_two_level_ancestor_symlink_escape() {
        let dir = tempdir().unwrap();
        let fleet = dir.path().join("fleet");
        let outside = tempdir().unwrap();
        std::fs::create_dir_all(&fleet).unwrap();
        std::os::unix::fs::symlink(outside.path(), fleet.join("environments")).unwrap();

        let target = fleet.join("environments/evil-target/secret.age");
        let res = write_file(&target, "pwn");
        assert!(matches!(res, Err(RockyError::InsecurePath { .. })));
        assert!(!outside.path().join("evil-target").exists());

        let res_new = write_file_bytes_new(&target, b"pwn");
        assert!(matches!(res_new, Err(RockyError::InsecurePath { .. })));
        assert!(!outside.path().join("evil-target").exists());
    }

    #[test]
    fn test_write_file_bytes_new_rejects_existing_file() {
        let dir = tempdir().unwrap();
        let target = dir.path().join("new.age");
        assert!(write_file_bytes_new(&target, b"first").is_ok());
        let err = write_file_bytes_new(&target, b"second");
        assert!(matches!(err, Err(RockyError::AlreadyExists { .. })));
        assert_eq!(std::fs::read(&target).unwrap(), b"first");
    }
}
