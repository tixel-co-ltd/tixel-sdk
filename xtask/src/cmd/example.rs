use clap::Subcommand;

use crate::cmd::utils::run_bin;

#[derive(Subcommand)]
pub enum ExampleCmd {
    #[command(about = "Run an example from `examples/`")]
    Run {
        #[arg(help = "Example binary name (see `examples/src/bin`)")]
        name: String,
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments forwarded to the example"
        )]
        args: Vec<String>,
    },
}

pub fn run_cmd(cmd: ExampleCmd) -> anyhow::Result<()> {
    match cmd {
        ExampleCmd::Run { name, debug, args } => run_bin("tixel-examples", &name, debug, &args),
    }
}
