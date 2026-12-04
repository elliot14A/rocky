use std::io;

use clap::{Args, CommandFactory};
use clap_complete::{generate, Shell};

use crate::error::Result;

#[derive(Args, Debug, Clone)]
pub struct CompletionArgs {
    /// Target shell to generate completions for
    #[arg(value_enum)]
    pub shell: Shell,
}

pub fn generate_completion<C: CommandFactory, W: io::Write>(shell: Shell, buf: &mut W) {
    let mut cmd = C::command();
    generate(shell, &mut cmd, "rocky", buf);
}

pub fn run(args: CompletionArgs) -> Result<()> {
    let mut stdout = io::stdout();
    generate_completion::<super::Cli, _>(args.shell, &mut stdout);
    Ok(())
}
