use std::process::ExitCode;

use clap::Parser;
use tap::prelude::*;

use rocky::commands::{self, Cli};
use rocky::process::log;
use rocky::ui;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();

    log::init(cli.verbose);

    tokio::select! {
        res = commands::execute(cli.command, cli.identity) => {
            res.tap_err(|err| {
                ui::error(err.to_string());
                tracing::error!(%err, "command failed");
            })
            .map(|_| ExitCode::SUCCESS)
            .unwrap_or(ExitCode::FAILURE)
        }
        sig = rocky::process::shutdown_signal() => {
            ui::error(format!("Interrupted by {sig}; cleaned up temporary state."));
            tracing::warn!(signal = sig, "process interrupted by signal");
            if sig == "SIGTERM" {
                ExitCode::from(143)
            } else {
                ExitCode::from(130)
            }
        }
    }
}
