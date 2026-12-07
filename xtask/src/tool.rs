use clap::Subcommand;

use crate::util::{DynError, build_and_run_bin};

#[derive(Subcommand)]
pub enum ToolCmd {
    #[command(
        about = "Write a .txlfw bundle to the devices over the application protocol (`tools/firmware-updater`)"
    )]
    FirmwareUpdater {
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments forwarded to the tool"
        )]
        args: Vec<String>,
    },
    #[command(about = "Serve emulated Units over loopback UDP (`tools/udp-emulator`)")]
    UdpEmulator {
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments forwarded to the tool"
        )]
        args: Vec<String>,
    },
}

pub fn run(cmd: ToolCmd) -> Result<(), DynError> {
    match cmd {
        ToolCmd::FirmwareUpdater { debug, args } => build_and_run_bin(
            "tixel-firmware-updater",
            "tixel-firmware-updater",
            debug,
            &args,
        ),
        ToolCmd::UdpEmulator { debug, args } => {
            build_and_run_bin("tixel-udp-emulator", "udp-emulator", debug, &args)
        }
    }
}
