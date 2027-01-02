mod cmd;

use cmd::*;

use anyhow::Result;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "cargo xtask")]
#[command(bin_name = "cargo xtask")]
#[command(about = "tixel-sdk dev task runner")]
struct Cli {
    #[command(subcommand)]
    cmd: TopCmd,
}

#[derive(Subcommand)]
enum TopCmd {
    Example {
        #[command(subcommand)]
        cmd: example::ExampleCmd,
    },
    Tools {
        #[command(subcommand)]
        cmd: tools::ToolsCmd,
    },
    #[command(about = "Run clippy and fail on any warning")]
    Lint,
    #[command(about = "Check the formatting")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(about = "Set the version of every crate")]
    BumpVersion {
        #[arg(help = "MAJOR.MINOR.PATCH")]
        version: String,
    },
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        TopCmd::Example { cmd } => example::run_cmd(cmd),
        TopCmd::Tools { cmd } => tools::run(cmd),
        TopCmd::Lint => lint::lint(),
        TopCmd::Format { fix } => lint::format(fix),
        TopCmd::BumpVersion { version } => bump_version::run(&version),
    }
}
