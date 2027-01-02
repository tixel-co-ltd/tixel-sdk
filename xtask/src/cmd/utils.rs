use std::{path::PathBuf, process::Command};

use anyhow::Result;

pub fn repo_root() -> anyhow::Result<PathBuf> {
    Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Failed to get repository root"))?
        .to_path_buf())
}

pub fn run_bin(package: &str, bin: &str, debug: bool, runner_args: &[String]) -> Result<()> {
    let mut cmd = Command::new("cargo");
    cmd.args(["run", "-p", package, "--bin", bin])
        .current_dir(repo_root()?);
    if !debug {
        cmd.arg("--release");
    }
    if !runner_args.is_empty() {
        cmd.arg("--").args(runner_args);
    }
    spawn(cmd)
}

pub fn spawn(mut cmd: Command) -> Result<()> {
    let current_dir = cmd
        .get_current_dir()
        .map(|p| p.to_path_buf())
        .unwrap_or(std::env::current_dir()?);
    let program = cmd.get_program().to_string_lossy().into_owned();
    let args = cmd
        .get_args()
        .map(|arg| arg.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    println!("Executing (in {:?}): {} {}", current_dir, program, args);
    let status = cmd.status()?;
    if !status.success() {
        anyhow::bail!("`{} {}` failed", program, args);
    }
    Ok(())
}
