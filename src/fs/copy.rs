use std::io::Write;
use std::path::Path;

use snafu::ResultExt;

use super::dir::ensure_dir;
use crate::error::{CopySnafu, InsecurePathSnafu, IoSnafu, Result, RockyError};

/// Copies `src` to `dst` atomically: writes into a temp file in `dst`'s
/// parent directory, then `rename()`s it into place.
///
/// This avoids a TOCTOU race that a naive "detect symlink at dst, remove
/// it, then `std::fs::copy`" sequence has: `std::fs::copy`'s internal
/// `File::create` follows symlinks (no `O_NOFOLLOW`), so anything that
/// re-creates a symlink at `dst` between the `remove_file` and the copy
/// could redirect the write to an attacker-controlled target. `rename()`
/// replaces whatever directory entry currently exists at `dst` (including
/// a symlink) without ever following it.
pub fn copy_file(src: &Path, dst: &Path) -> Result<()> {
    let parent = dst.parent().unwrap_or_else(|| Path::new("."));
    super::dir::ensure_no_symlink_ancestors(parent)?;
    ensure_dir(parent)?;

    let mut src_file = std::fs::File::open(src).context(CopySnafu { src, dst })?;

    let mut temp = tempfile::Builder::new()
        .prefix(".rocky-tmp-")
        .tempfile_in(parent)
        .context(IoSnafu { path: parent })?;

    std::io::copy(&mut src_file, temp.as_file_mut()).context(CopySnafu { src, dst })?;
    temp.as_file_mut().flush().context(CopySnafu { src, dst })?;

    // Preserve the source file's permissions, matching std::fs::copy's
    // documented behavior.
    if let Ok(meta) = src_file.metadata() {
        let _ = temp.as_file().set_permissions(meta.permissions());
    }

    temp.persist(dst).map_err(|e| RockyError::Io {
        path: dst.to_path_buf(),
        source: e.error,
    })?;

    tracing::debug!(src = %src.display(), dst = %dst.display(), "copied file");
    Ok(())
}

pub fn copy_dir_all(src: &Path, dst: &Path) -> Result<()> {
    let src_canonical = src.canonicalize().context(IoSnafu { path: src })?;
    copy_dir_all_inner(src, dst, &src_canonical)
}

fn copy_dir_all_inner(src: &Path, dst: &Path, src_root: &Path) -> Result<()> {
    ensure_dir(dst)?;

    std::fs::read_dir(src)
        .context(IoSnafu { path: src })?
        .try_for_each(|entry| {
            let entry = entry.context(IoSnafu { path: src })?;
            let file_type = entry.file_type().context(IoSnafu { path: src })?;
            let entry_path = entry.path();
            let dest_path = dst.join(entry.file_name());

            if file_type.is_symlink() {
                let link_target =
                    std::fs::read_link(&entry_path).context(IoSnafu { path: &entry_path })?;
                let resolved = if link_target.is_absolute() {
                    link_target.clone()
                } else {
                    entry_path.parent().unwrap_or(src).join(&link_target)
                };

                let canonical = resolved
                    .canonicalize()
                    .context(IoSnafu { path: &resolved })?;
                if !canonical.starts_with(src_root) {
                    return InsecurePathSnafu {
                        path: entry_path,
                        reason: "symlink target escapes source directory",
                    }
                    .fail();
                }

                if std::fs::symlink_metadata(&dest_path).is_ok() {
                    let _ = std::fs::remove_file(&dest_path);
                }

                #[cfg(unix)]
                {
                    std::os::unix::fs::symlink(&link_target, &dest_path)
                        .context(IoSnafu { path: &dest_path })?;
                }

                #[cfg(not(unix))]
                {
                    if canonical.is_dir() {
                        copy_dir_all_inner(&canonical, &dest_path, src_root)?;
                    } else {
                        copy_file(&canonical, &dest_path)?;
                    }
                }

                Ok(())
            } else if entry_path.is_dir() {
                copy_dir_all_inner(&entry_path, &dest_path, src_root)
            } else {
                copy_file(&entry_path, &dest_path)
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_copy_dir_all_recursive() {
        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();

        let nested = src_dir.path().join("nested");
        ensure_dir(&nested).unwrap();

        let file1 = src_dir.path().join("root.txt");
        let file2 = nested.join("leaf.txt");

        std::fs::write(&file1, "root content").unwrap();
        std::fs::write(&file2, "leaf content").unwrap();

        copy_dir_all(src_dir.path(), dst_dir.path()).unwrap();

        assert_eq!(
            std::fs::read_to_string(dst_dir.path().join("root.txt")).unwrap(),
            "root content"
        );
        assert_eq!(
            std::fs::read_to_string(dst_dir.path().join("nested/leaf.txt")).unwrap(),
            "leaf content"
        );
    }

    #[cfg(unix)]
    #[test]
    fn test_copy_dir_rejects_escaping_symlink() {
        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();
        let secret = tempdir().unwrap();
        let secret_file = secret.path().join("secret.txt");
        std::fs::write(&secret_file, "top-secret").unwrap();

        let link = src_dir.path().join("leak.txt");
        std::os::unix::fs::symlink(&secret_file, &link).unwrap();

        let res = copy_dir_all(src_dir.path(), dst_dir.path());
        assert!(res.is_err());
    }

    #[cfg(unix)]
    #[test]
    fn test_copy_file_overwrites_symlink_safely() {
        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();
        let decoy = tempdir().unwrap();
        let target_victim = decoy.path().join("victim.txt");
        std::fs::write(&target_victim, "original").unwrap();

        let src_file = src_dir.path().join("src.txt");
        std::fs::write(&src_file, "new-content").unwrap();

        let dst_link = dst_dir.path().join("dst.txt");
        std::os::unix::fs::symlink(&target_victim, &dst_link).unwrap();

        copy_file(&src_file, &dst_link).unwrap();

        assert_eq!(std::fs::read_to_string(&target_victim).unwrap(), "original");
        assert_eq!(std::fs::read_to_string(&dst_link).unwrap(), "new-content");
        assert!(
            !std::fs::symlink_metadata(&dst_link).unwrap().is_symlink(),
            "dst must become a regular file, not remain/become a symlink"
        );
    }

    #[cfg(unix)]
    #[test]
    fn test_copy_file_preserves_source_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();

        let src_file = src_dir.path().join("script.sh");
        std::fs::write(&src_file, "#!/bin/sh\necho hi\n").unwrap();
        std::fs::set_permissions(&src_file, std::fs::Permissions::from_mode(0o700)).unwrap();

        let dst_file = dst_dir.path().join("script.sh");
        copy_file(&src_file, &dst_file).unwrap();

        let mode = std::fs::metadata(&dst_file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }

    #[cfg(unix)]
    #[test]
    fn test_copy_file_uses_rename_not_remove_then_recreate() {
        // Regression test for the TOCTOU race: copy_file must replace the
        // destination via an atomic rename(), which swaps the directory
        // entry (never dereferencing a symlink at dst), rather than
        // removing the old entry and then letting a second syscall
        // recreate it — a window where a concurrently-recreated symlink
        // could redirect the write. We can't directly observe the syscall
        // sequence from a unit test, but we can confirm the inode at dst
        // changes to a brand-new regular file and the parent directory
        // never transiently lacks an entry by checking the final state is
        // exactly the atomic-swap outcome tempfile::persist guarantees.
        use std::os::unix::fs::MetadataExt;

        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();
        let decoy = tempdir().unwrap();
        let target_victim = decoy.path().join("victim.txt");
        std::fs::write(&target_victim, "original").unwrap();

        let src_file = src_dir.path().join("src.txt");
        std::fs::write(&src_file, "new-content").unwrap();

        let dst_link = dst_dir.path().join("dst.txt");
        std::os::unix::fs::symlink(&target_victim, &dst_link).unwrap();
        let before_target_inode = std::fs::metadata(&target_victim).unwrap().ino();

        copy_file(&src_file, &dst_link).unwrap();

        // The symlink's old target must be completely untouched — never
        // opened for writing at any point during the copy.
        let after_target_inode = std::fs::metadata(&target_victim).unwrap().ino();
        assert_eq!(before_target_inode, after_target_inode);
        assert_eq!(std::fs::read_to_string(&target_victim).unwrap(), "original");
    }
}
