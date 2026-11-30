use std::path::{Path, PathBuf};

use snafu::OptionExt;

use crate::error::{Kind, NotFoundSnafu, Result};
use crate::validate::validate_name;

pub fn pinned_known_hosts_path(fleet_root: &Path, env: &str, host: &str) -> Result<PathBuf> {
    validate_name(Kind::Environment, env)?;
    validate_name(Kind::Host, host)?;
    Ok(fleet_root
        .join(".rocky")
        .join(format!("{env}-{host}.known_hosts")))
}

pub fn format_known_host_entry(target: &str, port: u16, public_key: &str) -> String {
    let clean_key = public_key.trim();
    if port == 22 {
        format!("{target} {clean_key}")
    } else {
        format!("[{target}]:{port} {clean_key}")
    }
}

pub fn sync_pinned_known_hosts(
    fleet_root: &Path,
    env: &str,
    host: &str,
    targets: &[(&str, u16)],
) -> Result<PathBuf> {
    validate_name(Kind::Environment, env)?;
    validate_name(Kind::Host, host)?;

    let keys_nix = fleet_root.join("environments").join(env).join("keys.nix");
    let content = crate::fs::read_file(&keys_nix)?;
    let host_keys = crate::nix::extract_host_public_keys(&content, &keys_nix)?;
    let pubkey = host_keys.get(host).context(NotFoundSnafu {
        kind: Kind::Host,
        name: host.to_string(),
        path: keys_nix,
    })?;

    let known_hosts_path = pinned_known_hosts_path(fleet_root, env, host)?;
    let mut lines = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for &(target, port) in targets {
        let trimmed = target.trim();
        if trimmed.is_empty() {
            continue;
        }
        let line = format_known_host_entry(trimmed, port, pubkey);
        if seen.insert(line.clone()) {
            lines.push(line);
        }
    }

    let alias = format!("{env}-{host}");
    for &(_, port) in targets {
        let line = format_known_host_entry(&alias, port, pubkey);
        if seen.insert(line.clone()) {
            lines.push(line);
        }
    }
    if lines.is_empty() {
        lines.push(format_known_host_entry(&alias, 22, pubkey));
    }

    let body = format!("{}\n", lines.join("\n"));
    crate::fs::write_file(&known_hosts_path, &body)?;
    Ok(known_hosts_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_format_known_host_entry_default_and_custom_port() {
        assert_eq!(
            format_known_host_entry("100.64.0.2", 22, "ssh-ed25519 AAAA test"),
            "100.64.0.2 ssh-ed25519 AAAA test"
        );
        assert_eq!(
            format_known_host_entry("100.64.0.2", 2222, "ssh-ed25519 AAAA test"),
            "[100.64.0.2]:2222 ssh-ed25519 AAAA test"
        );
    }

    #[test]
    fn test_sync_pinned_known_hosts_writes_key_from_keys_nix() {
        let dir = tempdir().unwrap();
        let env_dir = dir.path().join("environments").join("prod");
        std::fs::create_dir_all(&env_dir).unwrap();
        std::fs::write(
            env_dir.join("keys.nix"),
            "{\n  \"edge\" = \"ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAITestKey host-key:edge\";\n}\n",
        )
        .unwrap();

        let kh = sync_pinned_known_hosts(dir.path(), "prod", "edge", &[("100.64.0.2", 22)])
            .unwrap();
        assert!(kh.is_file());
        let contents = std::fs::read_to_string(&kh).unwrap();
        assert!(contents.contains("100.64.0.2 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAITestKey"));
        assert!(contents.contains("prod-edge ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAITestKey"));
    }
}
