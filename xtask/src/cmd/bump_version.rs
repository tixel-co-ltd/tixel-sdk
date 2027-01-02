use std::process::Command;

use anyhow::Context;

use crate::cmd::utils::{repo_root, spawn};

pub fn run(version: &str) -> anyhow::Result<()> {
    let root = repo_root()?;
    let manifest = root.join("Cargo.toml");
    let mut doc: toml_edit::DocumentMut = std::fs::read_to_string(&manifest)?.parse()?;

    let workspace = &mut doc["workspace"];
    println!(
        "{}:{} -> \"{version}\"",
        manifest.display(),
        workspace["package"]["version"]
    );
    workspace["package"]["version"] = toml_edit::value(version);

    let dependencies = workspace["dependencies"]
        .as_table_like_mut()
        .context("[workspace.dependencies] is missing")?;
    for (_, dependency) in dependencies.iter_mut() {
        if dependency.get("path").is_some() {
            dependency["version"] = toml_edit::value(version);
        }
    }
    std::fs::write(&manifest, doc.to_string())?;

    let mut cmd = Command::new("cargo");
    cmd.args(["update", "--workspace"]).current_dir(&root);
    spawn(cmd)
}
