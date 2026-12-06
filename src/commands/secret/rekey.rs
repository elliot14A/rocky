use std::path::{Path, PathBuf};

use clap::Args;
use tap::prelude::*;

use crate::error::Result;
use crate::fs::EnvLock;
use crate::{crypto, nix, ui};

#[derive(Args, Debug, Clone)]
pub struct RekeyArgs {
    /// Target environment (auto-detected if only one exists)
    #[arg(short, long)]
    pub env: Option<String>,

    /// Path to identity file for rekeying
    #[arg(short, long)]
    pub identity: Option<PathBuf>,
}

pub async fn run(args: RekeyArgs, target: Option<&Path>) -> Result<()> {
    nix::with_fleet(target, |fleet_root| async move {
        execute(args, &fleet_root).await
    })
    .await
}

async fn execute(args: RekeyArgs, fleet_root: &Path) -> Result<()> {
    let (env_name, env_dir) = nix::resolve_environment(fleet_root, args.env.as_deref())?;
    let secrets_dir = nix::resolve_secrets_dir(&env_dir);
    let secrets_nix = secrets_dir.join("secrets.nix");
    if secrets_nix.is_file() {
        nix::validate_secrets_services(fleet_root, &secrets_nix)?;
    }

    // Held for the whole `agenix --rekey` run so a concurrent `rocky up` or
    // `rocky secret new`/edit against this same environment can't
    // interleave writes to keys.nix/secrets.nix/*.age.
    let mut env_lock = EnvLock::open(&env_dir)?;
    let _lock_guard = env_lock.acquire()?;

    crypto::rekey(&secrets_dir, args.identity.as_deref())
        .await
        .tap_ok(|_| {
            ui::success(format!("Rekeyed secrets in environment '{env_name}'"));
        })?;

    Ok(())
}
