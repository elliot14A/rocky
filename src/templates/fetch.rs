use std::path::{Path, PathBuf};

use snafu::ResultExt;

use crate::error::{IoSnafu, Kind, NotFoundSnafu, Result, TargetNotEmptySnafu};
use crate::validate::validate_name;
use crate::{fs, nix};

include!(concat!(env!("OUT_DIR"), "/embedded_templates.rs"));

async fn write_embedded_dir(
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

    let prefix = format!("{}/", rel_path.trim_end_matches('/'));
    let matching: Vec<(&str, &[u8])> = EMBEDDED_TEMPLATES
        .iter()
        .filter_map(|&(path, bytes)| path.strip_prefix(&prefix).map(|sub| (sub, bytes)))
        .collect();

    if matching.is_empty() {
        return NotFoundSnafu {
            kind,
            name: name.to_string(),
            path: PathBuf::from(rel_path),
        }
        .fail();
    }

    fs::ensure_dir(target)?;

    for (sub_path, bytes) in matching {
        let dest = target.join(sub_path);
        if let Some(parent) = dest.parent() {
            fs::ensure_dir(parent)?;
        }
        std::fs::write(&dest, bytes).context(IoSnafu { path: dest })?;
    }

    if format {
        nix::fmt([target.as_os_str()]).await?;
    }

    Ok(())
}

pub async fn fetch_template(template: &str, target: &Path, force: bool) -> Result<()> {
    validate_name(Kind::Template, template)?;
    write_embedded_dir(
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
    write_embedded_dir(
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
    write_embedded_dir(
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
    use tempfile::tempdir;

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

    #[tokio::test]
    async fn test_fetch_embedded_template_provider_and_partitions() {
        let dir = tempdir().unwrap();
        let target = dir.path();

        fetch_template("base", target, false).await.unwrap();
        assert!(target.join("flake.nix").is_file());
        assert!(target.join(".gitignore").is_file());
        assert!(target.join("system/baseline.nix").is_file());

        let provider_dir = target.join("hosts/edge");
        fetch_provider("hetzner", &provider_dir).await.unwrap();
        assert!(provider_dir.join("hardware.nix").is_file());

        fetch_partitions(&provider_dir).await.unwrap();
        assert!(provider_dir.join("disko.nix").is_file());
    }
}
