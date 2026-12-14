use clap::Subcommand;

use crate::util::{DynError, cargo, cargo_clippy, cargo_fmt, repo_root};

#[derive(Subcommand)]
pub enum SimulatorCmd {
    #[command(about = "Build the simulator")]
    Build,
    #[command(about = "Run the simulator tests")]
    Test,
    #[command(about = "Clippy the simulator")]
    Lint,
    #[command(about = "Rustfmt the simulator")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(about = "Build and start the simulator")]
    Run {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments forwarded to the simulator"
        )]
        args: Vec<String>,
    },
}

pub fn run(cmd: SimulatorCmd) -> Result<(), DynError> {
    let dir = repo_root().join("simulator");
    match cmd {
        SimulatorCmd::Build => cargo(&["build", "--release"], &dir),
        SimulatorCmd::Test => cargo(&["test"], &dir),
        SimulatorCmd::Lint => cargo_clippy(&dir, false),
        SimulatorCmd::Format { fix } => cargo_fmt(&dir, false, fix),
        SimulatorCmd::Run { args } => {
            let mut argv = vec!["run", "--release", "--"];
            argv.extend(args.iter().map(String::as_str));
            cargo(&argv, &dir)
        }
    }
}
