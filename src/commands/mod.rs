pub mod check;
pub mod completion;
pub mod env;
pub mod host;
pub mod init;
pub mod logs;
pub mod mesh;
pub mod secret;
pub mod service;
pub mod ssh;
pub mod tui;
pub mod up;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::error::Result;

#[derive(Parser, Debug, Clone)]
#[command(name = "rocky", version, about = "NixOS fleet deployment tool")]
#[command(propagate_version = true)]
pub struct Cli {
    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[arg(
        short = 'i',
        long,
        help = "Path to SSH private key identity file for TUI"
    )]
    pub identity: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Command {
    /// Check fleet configurations and flake outputs
    Check(check::CheckArgs),

    /// Generate shell completion scripts
    Completion(completion::CompletionArgs),

    /// Manage fleet environments
    Env(env::EnvArgs),

    /// Manage fleet hosts
    Host(host::HostArgs),

    /// Initialize a new fleet from the official GitHub templates catalog
    Init(init::InitArgs),

    /// Stream system and container journal logs over the mesh network
    Logs(logs::LogsArgs),

    /// Connect, inspect, or leave the fleet mesh network
    Mesh(mesh::MeshArgs),

    /// Manage encrypted fleet secrets
    Secret(secret::SecretArgs),

    /// Manage fleet services
    Service(service::ServiceArgs),

    /// Connect to a fleet host over the mesh network
    Ssh(ssh::SshArgs),

    /// Deploy and install fleet hosts
    Up(up::UpArgs),
}

pub async fn execute(command: Option<Command>, identity: Option<PathBuf>) -> Result<()> {
    match command {
        Some(Command::Check(args)) => check::run(args, None).await,
        Some(Command::Completion(args)) => completion::run(args),
        Some(Command::Env(args)) => env::run(args, None).await,
        Some(Command::Host(args)) => host::run(args, None).await,
        Some(Command::Init(args)) => init::run(args).await,
        Some(Command::Logs(args)) => logs::run(args, None).await,
        Some(Command::Mesh(args)) => mesh::run(args, None).await,
        Some(Command::Secret(args)) => secret::run(args, None).await,
        Some(Command::Service(args)) => service::run(args, None).await,
        Some(Command::Ssh(args)) => ssh::run(args, None).await,
        Some(Command::Up(args)) => up::run(args, None).await,
        None => tui::run(tui::TuiArgs { identity }, None).await,
    }
}
