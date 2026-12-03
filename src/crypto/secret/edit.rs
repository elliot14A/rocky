use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::Stdio;

use snafu::{ensure, ResultExt};
use tap::prelude::*;
use tokio::process::Command;

use super::eval_secret_recipients;
use crate::crypto::age;
use crate::crypto::secret::format::{detect_secret_format, validate_key_value, SecretFormat};
use crate::error::{
    CommandExecutionSnafu, IoSnafu, Kind, NotFoundSnafu, ProcessSpawnSnafu, Result, RockyError,
};
use crate::validate::validate_name;
use crate::{fs, nix};

pub async fn edit_secret(env_dir: &Path, name: &str, identity: Option<&Path>) -> Result<bool> {
    ensure!(
        env_dir.is_dir(),
        NotFoundSnafu {
            kind: Kind::Environment,
            name: env_dir.display().to_string(),
            path: env_dir.to_path_buf(),
        }
    );

    let clean_name = name.strip_suffix(".age").unwrap_or(name);
    validate_name(Kind::Secret, clean_name)?;
    let file_name = format!("{clean_name}.age");

    let secrets_dir = nix::resolve_secrets_dir(env_dir);
    let secrets_nix = secrets_dir.join("secrets.nix");
    if secrets_nix.is_file() {
        if let Some(fleet_root) = env_dir.parent().and_then(|p| p.parent()) {
            nix::validate_secrets_services(fleet_root, &secrets_nix)?;
        }
    }

    let secret_path = secrets_dir.join(&file_name);
    ensure!(
        secret_path.is_file(),
        NotFoundSnafu {
            kind: Kind::Secret,
            name: file_name.clone(),
            path: secret_path.clone(),
        }
    );

    let ciphertext = fs::read_file_bytes(&secret_path)?;
    let decrypted = age::decrypt(&ciphertext, identity).await?;
    let original_content = String::from_utf8(decrypted).map_err(|e| RockyError::Io {
        path: secret_path.clone(),
        source: std::io::Error::new(std::io::ErrorKind::InvalidData, e),
    })?;
    let was_key_value = detect_secret_format(&original_content) == SecretFormat::KeyValue;

    let temp_dir = fs::secure_temp_dir();
    let mut temp_file = tempfile::Builder::new()
        .prefix("rocky-secret-")
        .tempfile_in(&temp_dir)
        .context(IoSnafu {
            path: temp_dir,
        })?;

    temp_file
        .write_all(original_content.as_bytes())
        .context(IoSnafu {
            path: temp_file.path().to_path_buf(),
        })?;
    temp_file.flush().context(IoSnafu {
        path: temp_file.path().to_path_buf(),
    })?;

    let temp_path = temp_file.path().to_path_buf();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temp_path, std::fs::Permissions::from_mode(0o600));
    }

    let editor = crate::process::editor::resolve_editor();

    let updated_content = loop {
        let mut command = Command::new(&editor.program);
        for arg in &editor.args {
            command.arg(arg);
        }
        command.arg(&temp_path);
        command.stdin(Stdio::inherit());
        command.stdout(Stdio::inherit());
        command.stderr(Stdio::inherit());
        command.kill_on_drop(true);

        let child_future = command.status();
        let status = tokio::select! {
            res = child_future => {
                res.context(ProcessSpawnSnafu { command: editor.program.clone() })?
            }
            sig = crate::process::shutdown_signal() => {
                let status = if sig == "SIGTERM" { 143 } else { 130 };
                return Err(RockyError::CommandExecution {
                    command: format!("{} {}", editor.display, temp_path.display()),
                    status,
                    stderr: format!("Secret edit cancelled by user ({sig})"),
                    log_path: None,
                });
            }
        };

        if !status.success() {
            return CommandExecutionSnafu {
                command: format!("{} {}", editor.display, temp_path.display()),
                status: status.code().unwrap_or(1),
                stderr: "Editor exited with non-zero status; secret edit aborted".to_string(),
                log_path: None,
            }
            .fail();
        }

        let content = fs::read_file(&temp_path)?;
        if content == original_content {
            return Ok(false);
        }

        if was_key_value {
            if let Err(err) = validate_key_value(&content) {
                if io::stdin().is_terminal() {
                    eprintln!("{err}");
                    eprint!("Edit again to fix syntax? [Y/n]: ");
                    io::stderr().flush().ok();

                    let mut input = String::new();
                    let read_bytes = io::stdin().read_line(&mut input).unwrap_or(0);
                    let trimmed = input.trim();
                    if read_bytes > 0
                        && (trimmed.is_empty()
                            || trimmed.eq_ignore_ascii_case("y")
                            || trimmed.eq_ignore_ascii_case("yes"))
                    {
                        continue;
                    }
                }
                return Err(err);
            }
        }

        break content;
    };

    let recipients = eval_secret_recipients(&secrets_dir, &file_name).await?;
    let new_ciphertext = age::encrypt(updated_content.as_bytes(), &recipients).await?;
    fs::write_file_bytes(&secret_path, &new_ciphertext)?;

    Ok(true).tap_ok(|_| {
        tracing::debug!(path = %secret_path.display(), "edited secret");
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_edit_secret_missing_file_fails() {
        let dir = tempfile::tempdir().unwrap();
        let res = edit_secret(dir.path(), "missing", None).await;
        assert!(matches!(res, Err(RockyError::NotFound { .. })));
    }

    #[tokio::test]
    async fn test_edit_secret_path_traversal_fails() {
        let dir = tempfile::tempdir().unwrap();
        let res = edit_secret(dir.path(), "../../evil", None).await;
        assert!(matches!(
            res,
            Err(RockyError::InvalidName {
                kind: Kind::Secret,
                ..
            })
        ));
    }
}
