use std::path::Path;

use snafu::ensure;
use tap::prelude::*;

use crate::error::{Kind, NotADirectorySnafu, NotFoundSnafu, Result};
use crate::process::exec;

pub fn build_rekey_args(identity: Option<&Path>) -> Vec<String> {
    let mut args = vec!["--rekey".to_string()];
    if let Some(id) = identity {
        args.push("-i".to_string());
        args.push(id.to_string_lossy().to_string());
    }
    args
}

pub async fn rekey(secrets_dir: &Path, identity: Option<&Path>) -> Result<()> {
    ensure!(
        secrets_dir.exists(),
        NotFoundSnafu {
            kind: Kind::Secret,
            name: "secrets".to_string(),
            path: secrets_dir.to_path_buf(),
        }
    );

    ensure!(
        secrets_dir.is_dir(),
        NotADirectorySnafu {
            path: secrets_dir.to_path_buf(),
        }
    );

    let secrets_nix = secrets_dir.join("secrets.nix");
    ensure!(
        secrets_nix.is_file(),
        NotFoundSnafu {
            kind: Kind::Secret,
            name: "secrets.nix".to_string(),
            path: secrets_nix,
        }
    );

    let abs_identity = crate::fs::canonicalize_identity(identity)?;

    let args = build_rekey_args(abs_identity.as_deref());

    exec("agenix", &args, Some(secrets_dir))
        .await
        .map(|_| ())
        .tap_ok(|_| {
            tracing::debug!(
                secrets_dir = %secrets_dir.display(),
                identity = ?identity.map(|p| p.display()),
                "rekeyed agenix secrets"
            );
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_rekey_args_without_identity() {
        let args = build_rekey_args(None);
        assert_eq!(args, vec!["--rekey"]);
    }

    #[test]
    fn test_build_rekey_args_with_identity() {
        let identity = Path::new("/home/user/.ssh/id_ed25519");
        let args = build_rekey_args(Some(identity));
        assert_eq!(args, vec!["--rekey", "-i", "/home/user/.ssh/id_ed25519"]);
    }
}
