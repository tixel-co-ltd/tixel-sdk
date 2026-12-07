use clap::Subcommand;

use crate::util::{DynError, cargo, on_crates_io, repo_root};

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
        EmulatorCmd::Lint => cargo(
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            &dir,
        ),
        EmulatorCmd::Format { fix } => {
            let mut args = vec!["fmt", "--all"];
            if !fix {
                args.extend(["--", "--check"]);
            }
            cargo(&args, &dir)
        }
        EmulatorCmd::Publish { dry_run } => {
            let manifest: toml_edit::DocumentMut =
                std::fs::read_to_string(dir.join("Cargo.toml"))?.parse()?;
            let version = manifest["workspace"]["package"]["version"]
                .as_str()
                .ok_or("the emulator workspace has no workspace.package.version")?;
            if on_crates_io(&format!("{NAME}@{version}"))? {
                println!("skipping {NAME} v{version} (already on crates.io)");
                return Ok(());
            }
            let mut args = vec!["publish", "-p", NAME, "--no-verify"];
            if dry_run {
                args.push("--dry-run");
            }
            cargo(&args, &dir)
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
