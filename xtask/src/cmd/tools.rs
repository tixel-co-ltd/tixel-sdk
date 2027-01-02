use clap::Subcommand;

use crate::cmd::utils::run_bin;

#[derive(Subcommand)]
pub enum ToolsCmd {
    #[command(about = "Update the firmware on connected devices using the firmware updater tool")]
    FirmwareUpdater {
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments forwarded to the tool"
        )]
        runner_args: Vec<String>,
    },
    #[command(about = "Measure the communication latency and throughput of connected devices")]
    Perftest {
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments forwarded to the tool"
        )]
        runner_args: Vec<String>,
    },
}

pub fn run(cmd: ToolsCmd) -> anyhow::Result<()> {
    let (name, debug, runner_args) = match cmd {
        ToolsCmd::FirmwareUpdater { debug, runner_args } => {
            ("tixel-firmware-updater", debug, runner_args)
        }
        ToolsCmd::Perftest { debug, runner_args } => ("tixel-perftest", debug, runner_args),
    };
    run_bin(name, name, debug, &runner_args)
}
