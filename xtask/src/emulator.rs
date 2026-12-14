use clap::Subcommand;

use crate::util::{
    DynError, cargo, cargo_clippy, cargo_fmt, manifest_version, publish_unless_released, repo_root,
};

const NAME: &str = "tixel-rs-emulator";

#[derive(Subcommand)]
pub enum EmulatorCmd {
    #[command(about = "Build the emulator workspace")]
    Build,
    #[command(about = "Run the emulator workspace tests")]
    Test,
    #[command(about = "Clippy the emulator workspace")]
    Lint,
    #[command(about = "Rustfmt the emulator workspace")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(about = "Publish the emulator to crates.io, skipping an already-published version")]
    Publish {
        #[arg(long, help = "Package without uploading")]
        dry_run: bool,
    },
    #[command(about = "Build and run an emulator example")]
    Example {
        #[arg(help = "Example binary name")]
        name: String,
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
        #[arg(long, help = "Do not plot the computed field")]
        no_plot: bool,
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments forwarded to the example"
        )]
        args: Vec<String>,
    },
}

pub fn run(cmd: EmulatorCmd) -> Result<(), DynError> {
    let dir = repo_root().join("extras").join(NAME);
    match cmd {
        EmulatorCmd::Build => cargo(&["build", "--workspace", "--all-targets"], &dir),
        EmulatorCmd::Test => cargo(&["test", "--workspace", "--all-targets"], &dir),
        EmulatorCmd::Lint => cargo_clippy(&dir, true),
        EmulatorCmd::Format { fix } => cargo_fmt(&dir, true, fix),
        EmulatorCmd::Publish { dry_run } => {
            let version = manifest_version(
                &dir.join("Cargo.toml"),
                &["workspace", "package", "version"],
            )?;
            publish_unless_released(&dir, NAME, &version, &["-p", NAME], dry_run)
        }
        EmulatorCmd::Example {
            name,
            debug,
            no_plot,
            args,
        } => {
            let mut cargo_args = vec!["run", "-p", "tixel-rs-emulator-examples", "--bin", &name];
            if !debug {
                cargo_args.push("--release");
            }
            if no_plot || !args.is_empty() {
                cargo_args.push("--");
                if no_plot {
                    cargo_args.push("--no-plot");
                }
                cargo_args.extend(args.iter().map(String::as_str));
            }
            cargo(&cargo_args, &dir)
        }
    }
}
