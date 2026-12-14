use clap::Subcommand;

use crate::util::{
    DynError, cargo, cargo_clippy, cargo_fmt, manifest_version, publish_unless_released, repo_root,
};

const NAME: &str = "tixel-rs-pattern-holo-wgpu";

#[derive(Subcommand)]
pub enum HoloWgpuCmd {
    #[command(about = "Build the wgpu holo backend")]
    Build,
    #[command(
        about = "Run the wgpu holo backend tests (the GPU-dependent ones skip without an adapter)"
    )]
    Test,
    #[command(about = "Run the ignored measurement tests (needs a GPU and a quiet machine)")]
    Bench {
        #[arg(help = "Only run tests whose name contains this string")]
        filter: Option<String>,
    },
    #[command(about = "Clippy the wgpu holo backend")]
    Lint,
    #[command(about = "Rustfmt the wgpu holo backend")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(
        about = "Publish the wgpu holo backend to crates.io, skipping an already-published version"
    )]
    Publish {
        #[arg(long, help = "Package without uploading")]
        dry_run: bool,
    },
}

pub fn run(cmd: HoloWgpuCmd) -> Result<(), DynError> {
    let dir = repo_root().join("extras").join(NAME);
    match cmd {
        HoloWgpuCmd::Build => cargo(&["build", "--all-targets"], &dir),
        HoloWgpuCmd::Test => cargo(&["test", "--release"], &dir),
        HoloWgpuCmd::Bench { filter } => {
            let mut args = vec!["test", "--release"];
            if let Some(filter) = &filter {
                args.push(filter);
            }
            args.extend(["--", "--ignored", "--nocapture", "--test-threads=1"]);
            cargo(&args, &dir)
        }
        HoloWgpuCmd::Lint => cargo_clippy(&dir, false),
        HoloWgpuCmd::Format { fix } => cargo_fmt(&dir, false, fix),
        HoloWgpuCmd::Publish { dry_run } => {
            let version = manifest_version(&dir.join("Cargo.toml"), &["package", "version"])?;
            publish_unless_released(&dir, NAME, &version, &[], dry_run)
        }
    }
}
