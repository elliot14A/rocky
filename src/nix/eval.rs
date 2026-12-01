use snafu::ensure;
use std::path::Path;

use crate::error::{Kind, NotFoundSnafu, Result};
use crate::process;

pub async fn eval(expr: &str) -> Result<String> {
    eval_with_args(expr, &[]).await
}

pub async fn eval_with_args(expr: &str, arg_strs: &[(&str, &str)]) -> Result<String> {
    if !arg_strs.is_empty() {
        let mut inst_args: Vec<&str> = vec![
            "--eval",
            "--json",
            "--strict",
            "--extra-experimental-features",
            "nix-command flakes",
        ];
        for &(name, value) in arg_strs {
            inst_args.push("--argstr");
            inst_args.push(name);
            inst_args.push(value);
        }
        inst_args.push("--expr");
        inst_args.push(expr);
        return process::exec("nix-instantiate", inst_args, None).await;
    }

    process::exec(
        "nix",
        ["eval", "--offline", "--json", "--impure", "--expr", expr],
        None,
    )
    .await
}

pub async fn eval_default_provider(fleet_path: &Path) -> Result<String> {
    let abs_path = std::fs::canonicalize(fleet_path).unwrap_or_else(|_| fleet_path.to_path_buf());
    let abs_str = abs_path.to_string_lossy();
    let expr = "{ fleetPath }: let flake = (builtins.getFlake (toString fleetPath)); in if flake ? config.defaultProvider && builtins.isString flake.config.defaultProvider && flake.config.defaultProvider != \"\" then flake.config.defaultProvider else null";

    let raw = eval_with_args(expr, &[("fleetPath", &abs_str)]).await?;
    let trimmed = raw.trim().trim_matches('"').trim();
    ensure!(
        trimmed != "null" && !trimmed.is_empty(),
        NotFoundSnafu {
            kind: Kind::Provider,
            name: "defaultProvider".to_string(),
            path: fleet_path.join("flake.nix"),
        }
    );

    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_eval_expression() {
        let res = eval("1 + 1").await;
        assert_eq!(res.unwrap().trim(), "2");
    }

    #[tokio::test]
    async fn test_eval_complex_expression() {
        let res = eval(r#"{ a = 1; b = "rocky"; }"#).await;
        assert!(res.is_ok());
        let json_str = res.unwrap();
        assert!(json_str.contains("\"a\":1"));
        assert!(json_str.contains("\"b\":\"rocky\""));
    }

    #[tokio::test]
    async fn test_eval_invalid_expression() {
        let res = eval("throw \"deliberate evaluation failure\"").await;
        match res {
            Err(crate::error::RockyError::CommandExecution { command, .. }) => {
                assert!(command.starts_with("nix"));
            }
            other => panic!("expected CommandExecution error, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_eval_default_provider_success() {
        let dir = tempdir().unwrap();
        let flake_content = r#"{
  description = "test";
  outputs = inputs: {
    config = {
      defaultProvider = "hetzner";
    };
  };
}
"#;
        std::fs::write(dir.path().join("flake.nix"), flake_content).unwrap();

        let res = eval_default_provider(dir.path()).await;
        assert_eq!(res.unwrap(), "hetzner");
    }

    #[tokio::test]
    async fn test_eval_default_provider_missing() {
        let dir = tempdir().unwrap();
        let flake_content = r#"{
  description = "test";
  outputs = inputs: {};
}
"#;
        std::fs::write(dir.path().join("flake.nix"), flake_content).unwrap();

        let res = eval_default_provider(dir.path()).await;
        match res {
            Err(crate::error::RockyError::NotFound { kind, name, .. }) => {
                assert_eq!(kind, Kind::Provider);
                assert_eq!(name, "defaultProvider");
            }
            other => panic!("expected NotFound Provider, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_eval_default_provider_empty_string() {
        let dir = tempdir().unwrap();
        let flake_content = r#"{
  description = "test";
  outputs = inputs: {
    config = {
      defaultProvider = "";
    };
  };
}
"#;
        std::fs::write(dir.path().join("flake.nix"), flake_content).unwrap();

        let res = eval_default_provider(dir.path()).await;
        match res {
            Err(crate::error::RockyError::NotFound { kind, name, .. }) => {
                assert_eq!(kind, Kind::Provider);
                assert_eq!(name, "defaultProvider");
            }
            other => panic!("expected NotFound Provider, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_eval_default_provider_rejects_nix_injection_in_path() {
        let dir = tempdir().unwrap();
        let evil_dir = dir.path().join("evil\"${builtins.abort \"pwn\"}");
        std::fs::create_dir_all(&evil_dir).unwrap();
        let flake_content = r#"{
  description = "test";
  outputs = inputs: {
    config = {
      defaultProvider = "hetzner";
    };
  };
}
"#;
        std::fs::write(evil_dir.join("flake.nix"), flake_content).unwrap();

        let res = eval_default_provider(&evil_dir).await;
        assert_eq!(res.unwrap(), "hetzner");
    }
}
