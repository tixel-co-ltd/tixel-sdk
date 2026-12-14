use std::path::{Path, PathBuf};

use clap::Subcommand;

use crate::util::{DynError, cargo, cargo_clippy, cargo_fmt, repo_root};

#[derive(Subcommand)]
pub enum FfiCmd {
    #[command(about = "Build the C ABI cdylibs")]
    Build {
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
    },
    #[command(about = "Test the FFI workspace")]
    Test,
    #[command(about = "Clippy the FFI workspace")]
    Lint,
    #[command(about = "Rustfmt the FFI workspace")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(about = "Compare the exported C ABI symbols with the C# DllImport declarations")]
    Drift,
}

pub fn ffi_dir(root: &Path) -> PathBuf {
    root.join("bindings").join("ffi")
}

pub fn build_release(root: &Path) -> Result<PathBuf, DynError> {
    let dir = ffi_dir(root);
    cargo(&["build", "--workspace", "--release"], &dir)?;
    Ok(dir.join("target").join("release"))
}

pub fn run(cmd: FfiCmd) -> Result<(), DynError> {
    let root = repo_root();
    let dir = ffi_dir(&root);
    match cmd {
        FfiCmd::Build { debug: false } => build_release(&root).map(|_| ()),
        FfiCmd::Build { debug: true } => cargo(&["build", "--workspace"], &dir),
        FfiCmd::Test => cargo(&["test", "--workspace"], &dir),
        FfiCmd::Lint => cargo_clippy(&dir, true),
        FfiCmd::Format { fix } => cargo_fmt(&dir, true, fix),
        FfiCmd::Drift => crate::ffi_drift::drift(&root, &dir),
    }
}
