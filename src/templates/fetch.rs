use std::path::Path;

use snafu::ResultExt;
use tempfile::tempdir;

use super::{REPO, REPO_REV};
use crate::error::{InsecurePathSnafu, IoSnafu, Kind, NotFoundSnafu, Result, TargetNotEmptySnafu};
use crate::validate::validate_name;
use crate::{fs, nix, process};

pub(crate) fn verify_checked_out_revision(actual_head: &str, expected: &str) -> Result<()> {
    let actual = actual_head.trim();
    if actual.len() != 40
        || !actual.chars().all(|c| c.is_ascii_hexdigit())
        || actual != expected
    {
        return InsecurePathSnafu {
            path: std::path::PathBuf::from(REPO),
            reason: format!(
                "checked-out template revision '{actual}' does not match pinned commit '{expected}'"
            ),
        }
        .fail();
    }
    Ok(())
}

async fn fetch_pinned_repo(repo: &str, rev: &str, rel_path: &str, temp_dir: &Path) -> Result<()> {
    process::exec("git", ["init"], Some(temp_dir)).await?;
    process::exec("git", ["remote", "add", "origin", repo], Some(temp_dir)).await?;
    process::exec("git", ["sparse-checkout", "set", "--", rel_path], Some(temp_dir)).await?;
    process::exec(
        "git",
        ["fetch", "--depth", "1", "--filter=blob:none", "origin", rev],
        Some(temp_dir),
    )
    .await?;
    process::exec("git", ["checkout", "FETCH_HEAD"], Some(temp_dir)).await?;

    let actual_head = process::exec("git", ["rev-parse", "HEAD"], Some(temp_dir)).await?;
    verify_checked_out_revision(&actual_head, rev)
}

async fn fetch_git_path(
    rel_path: &str,
    target: &Path,
    force: bool,
    kind: Kind,
    name: &str,
    format: bool,
) -> Result<()> {
    if !force && !fs::is_dir_empty(target)? {
        return TargetNotEmptySnafu { path: target }.fail();
    }

    fs::ensure_dir(target)?;

    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let manifest_path = Path::new(&manifest_dir);
        let local_src = manifest_path.join(rel_path);
        if local_src.exists() {
            fs::copy_dir_all(&local_src, target)?;
            if format {
                nix::fmt([target.as_os_str()]).await?;
            }
            return Ok(());
        }

        if let Some(parent) = Path::new(rel_path).parent() {
            let category_dir = manifest_path.join(parent);
            if category_dir.is_dir() {
                return NotFoundSnafu {
                    kind,
                    name: name.to_string(),
                    path: local_src,
                }
                .fail();
            }
        }
    }

    tracing::info!(path = %rel_path, rev = REPO_REV, target = %target.display(), "fetching pinned template from origin");

    let temp_workspace = tempdir().context(IoSnafu {
        path: std::env::temp_dir(),
    })?;
    let temp_dir = temp_workspace.path();

    fetch_pinned_repo(REPO, REPO_REV, rel_path, temp_dir).await?;

    let src = temp_dir.join(rel_path);
    if !src.exists() {
        return NotFoundSnafu {
            kind,
            name: name.to_string(),
            path: src,
        }
        .fail();
    }

    fs::copy_dir_all(&src, target)?;

    if format {
        nix::fmt([target.as_os_str()]).await?;
    }

    Ok(())
}

pub async fn fetch_template(template: &str, target: &Path, force: bool) -> Result<()> {
    validate_name(Kind::Template, template)?;
    fetch_git_path(
        &format!("templates/{}", template),
        target,
        force,
        Kind::Template,
        template,
        true,
    )
    .await
}

pub async fn fetch_provider(provider: &str, target: &Path) -> Result<()> {
    validate_name(Kind::Provider, provider)?;
    fetch_git_path(
        &format!("templates/providers/{}", provider),
        target,
        true,
        Kind::Provider,
        provider,
        false,
    )
    .await
}

pub async fn fetch_partitions(target: &Path) -> Result<()> {
    fetch_git_path(
        "templates/partitions",
        target,
        true,
        Kind::Template,
        "partitions",
        false,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_fetch_rejects_non_empty_target() {
        let dir = tempdir().unwrap();
        let target = dir.path();
        let file = target.join("existing.txt");
        fs::write_file(&file, "content").unwrap();

        let res = fetch_template("base", target, false).await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn test_fetch_rejects_unknown_template() {
        let dir = tempdir().unwrap();
        let target = dir.path();

        let res = fetch_template("nonexistent-template-123", target, false).await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn test_fetch_rejects_path_traversal_template() {
        let dir = tempdir().unwrap();
        let target = dir.path();

        let res = fetch_template("../.git", target, false).await;
        match res {
            Err(crate::error::RockyError::InvalidName { kind, name }) => {
                assert_eq!(kind, Kind::Template);
                assert_eq!(name, "../.git");
            }
            other => panic!("expected InvalidName, got {:?}", other),
        }
    }

    #[test]
    fn test_is_valid_name_rules() {
        use crate::is_valid_name;
        assert!(is_valid_name("base"));
        assert!(is_valid_name("my-template_1"));
        assert!(!is_valid_name(""));
        assert!(!is_valid_name("../evil"));
        assert!(!is_valid_name("--help"));
        assert!(!is_valid_name("temp/late"));
        assert!(!is_valid_name("temp\\late"));
    }

    #[test]
    fn test_repo_rev_is_pinned_sha_and_verified() {
        assert_eq!(REPO_REV.len(), 40);
        assert!(REPO_REV.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(verify_checked_out_revision(REPO_REV, REPO_REV).is_ok());
        assert!(verify_checked_out_revision(
            "0000000000000000000000000000000000000000",
            REPO_REV
        )
        .is_err());
        assert!(verify_checked_out_revision("main", REPO_REV).is_err());
    }

    #[tokio::test]
    async fn test_fetch_pinned_repo_verifies_commit_and_rejects_mismatch() {
        let origin = tempdir().unwrap();
        let origin_path = origin.path();
        std::fs::create_dir_all(origin_path.join("templates/base")).unwrap();
        std::fs::write(origin_path.join("templates/base/flake.nix"), "{ }\n").unwrap();

        process::exec("git", ["init"], Some(origin_path)).await.unwrap();
        process::exec("git", ["config", "user.email", "test@example.com"], Some(origin_path))
            .await
            .unwrap();
        process::exec("git", ["config", "user.name", "Test"], Some(origin_path))
            .await
            .unwrap();
        process::exec("git", ["add", "."], Some(origin_path)).await.unwrap();
        process::exec("git", ["commit", "-m", "init"], Some(origin_path))
            .await
            .unwrap();

        let rev = process::exec("git", ["rev-parse", "HEAD"], Some(origin_path))
            .await
            .unwrap()
            .trim()
            .to_string();
        let file_url = format!("file://{}", origin_path.display());

        let dest = tempdir().unwrap();
        fetch_pinned_repo(&file_url, &rev, "templates/base", dest.path())
            .await
            .unwrap();
        assert!(dest.path().join("templates/base/flake.nix").is_file());

        let bad_dest = tempdir().unwrap();
        let err = fetch_pinned_repo(
            &file_url,
            "0000000000000000000000000000000000000000",
            "templates/base",
            bad_dest.path(),
        )
        .await;
        assert!(err.is_err());
    }
}
