use std::process::Command;

use crate::cmd::utils::{repo_root, spawn};

pub fn lint() -> anyhow::Result<()> {
    let mut cmd = Command::new("cargo");
    cmd.args(["clippy", "--workspace", "--all-targets"])
        .args(["--", "-D", "warnings"])
        .current_dir(repo_root()?);
    spawn(cmd)
}

pub fn format(fix: bool) -> anyhow::Result<()> {
    let mut cmd = Command::new("cargo");
    cmd.arg("fmt").current_dir(repo_root()?);
    if !fix {
        cmd.arg("--check");
    }
    spawn(cmd)
}
