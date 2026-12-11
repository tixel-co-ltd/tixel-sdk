mod actions;
mod bump;
mod changelog;
mod check;
mod clean;
mod console;
mod cs;
mod deadcode;
mod doc;
mod emulator;
mod ffi;
mod holo_wgpu;
mod license;
mod py;
mod rust;
mod simulator;
mod terminology;
mod tool;
mod unity;
mod util;

use clap::{Parser, Subcommand};

use actions::ActionsCmd;
use check::CheckCmd;
use clean::CleanArgs;
use console::ConsoleCmd;
use cs::CsCmd;
use doc::DocCmd;
use emulator::EmulatorCmd;
use ffi::FfiCmd;
use holo_wgpu::HoloWgpuCmd;
use license::LicenseCmd;
use py::PyCmd;
use rust::RustCmd;
use simulator::SimulatorCmd;
use tool::ToolCmd;
use unity::UnityCmd;
use util::DynError;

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
    #[command(about = "The PC-side Rust workspace (`crates/`, `tools/`, `examples/`)")]
    Rust {
        #[command(subcommand)]
        cmd: RustCmd,
    },
    #[command(
        about = "The wgpu holo backend (`extras/tixel-rs-pattern-holo-wgpu/`, a separate workspace)"
    )]
    HoloWgpu {
        #[command(subcommand)]
        cmd: HoloWgpuCmd,
    },
    #[command(about = "The emulator (`extras/tixel-rs-emulator/`, a separate workspace)")]
    Emulator {
        #[command(subcommand)]
        cmd: EmulatorCmd,
    },
    #[command(about = "The sound-field simulator (`simulator/`, a separate workspace)")]
    Simulator {
        #[command(subcommand)]
        cmd: SimulatorCmd,
    },
    #[command(about = "The GUI console that launches the tools (`console/`, a separate workspace)")]
    Console {
        #[command(subcommand)]
        cmd: ConsoleCmd,
    },
    #[command(about = "The Python bindings (`bindings/python/`, a separate workspace)")]
    Py {
        #[command(subcommand)]
        cmd: PyCmd,
    },
    #[command(about = "The C ABI cdylibs (`bindings/ffi/`, a separate workspace)")]
    Ffi {
        #[command(subcommand)]
        cmd: FfiCmd,
    },
    #[command(about = "The C# bindings (`bindings/csharp/`)")]
    Cs {
        #[command(subcommand)]
        cmd: CsCmd,
    },
    #[command(about = "The Unity packages (`bindings/unity/`)")]
    Unity {
        #[command(subcommand)]
        cmd: UnityCmd,
    },
    #[command(about = "The auxiliary tools (`tools/`)")]
    Tool {
        #[command(subcommand)]
        cmd: ToolCmd,
    },
    #[command(
        about = "Nightly-only dynamic checks (Miri, sanitizers, cargo-careful, cargo-mutants)"
    )]
    Check {
        #[command(subcommand)]
        cmd: CheckCmd,
    },
    #[command(about = "The documentation site (`doc/`)")]
    Doc {
        #[command(subcommand)]
        cmd: DocCmd,
    },
    #[command(about = "The GitHub Actions workflow lockfile (`.github/workflows/actions.lock`)")]
    Actions {
        #[command(subcommand)]
        cmd: ActionsCmd,
    },
    #[command(about = "Remove the build outputs of the workspace and the documentation site")]
    Clean(CleanArgs),
    #[command(
        about = "Find developer vocabulary (Gateway, lane, unit, ...) on the public SDK surface"
    )]
    Terminology,
    #[command(about = "Dependency license and advisory checks with cargo-deny")]
    License {
        #[command(subcommand)]
        cmd: LicenseCmd,
    },
    #[command(
        about = "Regenerate CHANGELOG.md with git-cliff, naming the unreleased section after the workspace version"
    )]
    Changelog,
    #[command(
        about = "Bump the workspace version, the bindings and the console, or freeze the docs of the current release series with `doc`"
    )]
    BumpVersion {
        #[arg(help = "Version to bump to, or `doc`")]
        version: String,
    },
}

fn main() -> Result<(), DynError> {
    match Cli::parse().cmd {
        TopCmd::Rust { cmd } => rust::run(cmd),
        TopCmd::HoloWgpu { cmd } => holo_wgpu::run(cmd),
        TopCmd::Emulator { cmd } => emulator::run(cmd),
        TopCmd::Simulator { cmd } => simulator::run(cmd),
        TopCmd::Console { cmd } => console::run_console(cmd),
        TopCmd::Py { cmd } => py::run_py(cmd),
        TopCmd::Ffi { cmd } => ffi::run_ffi(cmd),
        TopCmd::Cs { cmd } => cs::run_cs(cmd),
        TopCmd::Unity { cmd } => unity::run_unity(cmd),
        TopCmd::Tool { cmd } => tool::run(cmd),
        TopCmd::Check { cmd } => check::run_check(cmd),
        TopCmd::Doc { cmd } => doc::run_doc(cmd),
        TopCmd::Actions { cmd } => actions::run_actions(cmd),
        TopCmd::Clean(args) => clean::run(&args),
        TopCmd::License { cmd } => license::run_license(cmd),
        TopCmd::Terminology => terminology::run_terminology(),
        TopCmd::Changelog => changelog::run_changelog(),
        TopCmd::BumpVersion { version } => bump::run(&version),
    }
}
