use clap::Subcommand;

use crate::util::{DynError, cargo, on_crates_io, repo_root};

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
        HoloWgpuCmd::Lint => cargo(&["clippy", "--all-targets", "--", "-D", "warnings"], &dir),
        HoloWgpuCmd::Format { fix } => {
            let mut args = vec!["fmt"];
            if !fix {
                args.extend(["--", "--check"]);
            }
            cargo(&args, &dir)
        }
        HoloWgpuCmd::Publish { dry_run } => {
            let manifest: toml_edit::DocumentMut =
                std::fs::read_to_string(dir.join("Cargo.toml"))?.parse()?;
            let version = manifest["package"]["version"]
                .as_str()
                .ok_or("the wgpu holo backend has no package.version")?;
            if on_crates_io(&format!("{NAME}@{version}"))? {
                println!("skipping {NAME} v{version} (already on crates.io)");
                return Ok(());
            }
            let mut args = vec!["publish", "--no-verify"];
            if dry_run {
                args.push("--dry-run");
            }
            cargo(&args, &dir)
        }
    }
}
