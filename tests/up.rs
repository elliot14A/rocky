mod common;

use std::fs;

use common::{setup_env_with_hosts, setup_fleet, TestWorkspace};
use rocky::commands::up::{self, UpArgs};
use rocky::error::{Kind, RockyError};

#[tokio::test]
async fn test_up_rejects_non_fleet_directory() {
    let ws = TestWorkspace::new();
    let non_fleet_path = ws.path.join("random_dir");
    fs::create_dir_all(&non_fleet_path).unwrap();

    let args = UpArgs {
        environment: "prod".to_string(),
        target: Vec::new(),
        identity: None,
        yes: true,
        non_interactive: true,
        concurrency: None,
    };

    let res = up::run(args, Some(&non_fleet_path)).await;
    match res {
        Err(RockyError::NotFound { kind, .. }) => {
            assert_eq!(kind, Kind::Fleet);
        }
        other => panic!("expected NotFound(Kind::Fleet), got: {:?}", other),
    }
}

#[tokio::test]
async fn test_up_rejects_missing_environment() {
    let ws = TestWorkspace::new();
    let fleet_path = setup_fleet(&ws);

    let args = UpArgs {
        environment: "nonexistent-env".to_string(),
        target: Vec::new(),
        identity: None,
        yes: true,
        non_interactive: true,
        concurrency: None,
    };

    let res = up::run(args, Some(&fleet_path)).await;
    match res {
        Err(RockyError::NotFound { kind, name, .. }) => {
            assert_eq!(kind, Kind::Environment);
            assert_eq!(name, "nonexistent-env");
        }
        other => panic!("expected NotFound(Kind::Environment), got: {:?}", other),
    }
}

#[tokio::test]
async fn test_up_rejects_missing_fleet_nix() {
    let ws = TestWorkspace::new();
    let fleet_path = setup_fleet(&ws);

    let env_dir = fleet_path.join("environments").join("broken-env");
    fs::create_dir_all(&env_dir).unwrap();

    let args = UpArgs {
        environment: "broken-env".to_string(),
        target: Vec::new(),
        identity: None,
        yes: true,
        non_interactive: true,
        concurrency: None,
    };

    let res = up::run(args, Some(&fleet_path)).await;
    match res {
        Err(RockyError::NotFound { kind, name, .. }) => {
            assert_eq!(kind, Kind::Fleet);
            assert_eq!(name, "fleet.nix");
        }
        other => panic!("expected NotFound(Kind::Fleet), got: {:?}", other),
    }
}

#[tokio::test]
async fn test_up_empty_fleet_is_up_to_date() {
    let ws = TestWorkspace::new();
    let fleet_path = setup_fleet(&ws);
    setup_env_with_hosts(&fleet_path, "prod", "", None);

    let args = UpArgs {
        environment: "prod".to_string(),
        target: Vec::new(),
        identity: None,
        yes: true,
        non_interactive: true,
        concurrency: None,
    };

    let res = up::run(args, Some(&fleet_path)).await;
    assert!(res.is_ok(), "up::run on empty fleet failed: {:?}", res);
}

#[tokio::test]
async fn test_up_fails_on_pending_host_without_target_ip() {
    let ws = TestWorkspace::new();
    let fleet_path = setup_fleet(&ws);
    setup_env_with_hosts(
        &fleet_path,
        "staging",
        r#"    "node-01" = { services = [ "web" ]; };"#,
        None,
    );

    let args = UpArgs {
        environment: "staging".to_string(),
        target: Vec::new(),
        identity: None,
        yes: true,
        non_interactive: true,
        concurrency: None,
    };

    let res = up::run(args, Some(&fleet_path)).await;
    match res {
        Err(RockyError::MissingTargetIp { host }) => {
            assert_eq!(host, "node-01");
        }
        other => panic!("expected MissingTargetIp(node-01), got: {:?}", other),
    }
}

#[tokio::test]
async fn test_up_fails_on_invalid_target_syntax() {
    let ws = TestWorkspace::new();
    let fleet_path = setup_fleet(&ws);
    setup_env_with_hosts(
        &fleet_path,
        "staging",
        r#"    "node-01" = { services = [ ]; };"#,
        None,
    );

    let args = UpArgs {
        environment: "staging".to_string(),
        target: vec!["invalid-syntax-no-equals".to_string()],
        identity: None,
        yes: true,
        non_interactive: true,
        concurrency: None,
    };

    let res = up::run(args, Some(&fleet_path)).await;
    match res {
        Err(RockyError::TargetParse { raw, .. }) => {
            assert_eq!(raw, "invalid-syntax-no-equals");
        }
        other => panic!("expected TargetParse, got: {:?}", other),
    }
}

#[tokio::test]
async fn test_up_fails_when_target_specifies_wrong_host() {
    let ws = TestWorkspace::new();
    let fleet_path = setup_fleet(&ws);
    setup_env_with_hosts(
        &fleet_path,
        "staging",
        r#"    "node-01" = { services = [ ]; };"#,
        None,
    );

    let args = UpArgs {
        environment: "staging".to_string(),
        target: vec!["other-node=192.168.1.10".to_string()],
        identity: None,
        yes: true,
        non_interactive: true,
        concurrency: None,
    };

    let res = up::run(args, Some(&fleet_path)).await;
    match res {
        Err(RockyError::MissingTargetIp { host }) => {
            assert_eq!(host, "node-01");
        }
        other => panic!("expected MissingTargetIp(node-01), got: {:?}", other),
    }
}

#[tokio::test]
async fn test_up_aborts_when_unconfirmed_in_non_interactive_mode() {
    let ws = TestWorkspace::new();
    let fleet_path = setup_fleet(&ws);
    setup_env_with_hosts(
        &fleet_path,
        "staging",
        r#"    "node-01" = { services = [ ]; };"#,
        None,
    );

    let args = UpArgs {
        environment: "staging".to_string(),
        target: vec!["node-01=192.168.1.10".to_string()],
        identity: None,
        yes: false, // unconfirmed
        non_interactive: true,
        concurrency: None,
    };

    let res = up::run(args, Some(&fleet_path)).await;
    assert!(
        res.is_ok(),
        "expected aborted deployment to return Ok(()), got: {:?}",
        res
    );

    // Verify no keys were registered because plan was aborted
    let keys_path = fleet_path
        .join("environments")
        .join("staging")
        .join("keys.nix");
    assert!(!keys_path.exists());
}

#[test]
fn test_up_parse_targets_with_comma_separated_inputs() {
    use clap::Parser;
    use rocky::commands::{Cli, Command};
    use rocky::ssh::parse_targets;

    let cli = Cli::try_parse_from([
        "rocky",
        "up",
        "prod",
        "-t",
        "node-01=192.168.1.10:2222,node-02=192.168.1.11:2223",
    ])
    .unwrap();

    let targets = match cli.command {
        Some(Command::Up(args)) => parse_targets(&args.target).unwrap(),
        _ => panic!("unexpected command parsed"),
    };

    assert_eq!(targets.len(), 2);
    let t1 = targets.get("node-01").unwrap();
    assert_eq!(t1.address, "192.168.1.10");
    assert_eq!(t1.port, 2222);

    let t2 = targets.get("node-02").unwrap();
    assert_eq!(t2.address, "192.168.1.11");
    assert_eq!(t2.port, 2223);
}

#[tokio::test]
async fn test_up_rejects_path_traversal_environment() {
    let ws = TestWorkspace::new();
    let fleet_path = setup_fleet(&ws);

    let evil_dir = ws.path.join("evil");
    fs::create_dir_all(&evil_dir).unwrap();
    fs::write(evil_dir.join("fleet.nix"), "{ hosts = {}; }\n").unwrap();

    for bad_env in ["../evil", "../../tmp/evil", "prod/sub", "-flag", ""] {
        let args = UpArgs {
            environment: bad_env.to_string(),
            target: Vec::new(),
            identity: None,
            yes: true,
            non_interactive: true,
            concurrency: None,
        };

        let res = up::run(args, Some(&fleet_path)).await;
        match res {
            Err(RockyError::InvalidName { kind, name }) => {
                assert_eq!(kind, Kind::Environment);
                assert_eq!(name, bad_env);
            }
            other => panic!("expected InvalidName(Environment) for '{bad_env}', got: {other:?}"),
        }
    }
}

#[test]
fn test_reconcile_partial_install_keys_keeps_succeeded_and_strips_failed() {
    let ws = TestWorkspace::new();
    let keys_path = ws.path.join("keys.nix");
    let orig = "{\n  \"existing\" = \"ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI0 existing\";\n}\n";
    fs::write(&keys_path, orig).unwrap();

    up::reconcile_partial_install_keys(
        &keys_path,
        Some(orig),
        &[("node-01", "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI1 node-01")],
    )
    .unwrap();

    let updated = fs::read_to_string(&keys_path).unwrap();
    assert!(updated.contains("existing"));
    assert!(updated.contains("node-01"));
    assert!(!updated.contains("node-02"));

    up::reconcile_partial_install_keys(&ws.path.join("fresh-keys.nix"), None, &[]).unwrap();
    assert!(!ws.path.join("fresh-keys.nix").exists());
}

#[test]
fn test_rollback_restores_keys_nix_when_reconcile_partial_install_keys_fails() {
    // Regression test: `install_hosts` must keep its `Rollback` guard
    // armed until *after* `reconcile_partial_install_keys` succeeds. If
    // that reconciliation itself fails, the guard (not yet committed)
    // must still restore keys.nix to its pristine pre-install content
    // instead of leaving it in whatever partially-mutated state
    // `register_host_key` left it in during the per-item registration
    // loop.
    let ws = TestWorkspace::new();
    let keys_path = ws.path.join("keys.nix");
    let original = "{\n}\n";
    fs::write(&keys_path, original).unwrap();

    let mut rollback = rocky::fs::Rollback::new();
    rollback.restore_file_on_failure(&keys_path, original.to_string());

    // Simulate register_host_key having already mutated keys.nix during
    // the per-item loop, before any install result was known.
    fs::write(
        &keys_path,
        "{\n  \"node-01\" = \"ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI1 node-01\";\n}\n",
    )
    .unwrap();

    // Force reconcile_partial_install_keys to fail (invalid host name
    // fails validate_name inside insert_host_key), mirroring any fallible
    // rewrite that could occur on a real partial-install failure.
    let result = up::reconcile_partial_install_keys(
        &keys_path,
        Some(original),
        &[("../evil", "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI1 evil")],
    );
    assert!(result.is_err());

    // Mirror the fixed ordering in `install_hosts`: `rollback.commit()`
    // only runs after reconcile succeeds. Since it failed here, dropping
    // `rollback` un-committed must restore keys.nix to its pristine
    // pre-install content.
    drop(rollback);

    let restored = fs::read_to_string(&keys_path).unwrap();
    assert_eq!(
        restored, original,
        "keys.nix must be restored to its pristine state when reconcile_partial_install_keys \
         fails before rollback.commit() runs"
    );
}
