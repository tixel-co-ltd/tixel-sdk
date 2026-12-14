use std::path::Path;

use crate::util::{DynError, repo_root};

const LOCK_WORKSPACES: &[&str] = &[
    ".",
    "bindings/ffi",
    "bindings/python",
    "console",
    "doc/codes/rust",
    "extras/tixel-rs-emulator",
    "extras/tixel-rs-pattern-holo-wgpu",
    "recipes/nucleo-f439zi-embassy",
    "simulator",
];

pub fn run(version: &str) -> Result<(), DynError> {
    if version == "doc" {
        return crate::doc::versions::freeze_release_series();
    }
    let root = repo_root();
    let prev = update_workspace_version(&root.join("Cargo.toml"), version)?;
    for manifest in [
        "bindings/ffi/Cargo.toml",
        "bindings/python/Cargo.toml",
        "extras/tixel-rs-emulator/Cargo.toml",
    ] {
        update_workspace_version(&root.join(manifest), version)?;
    }
    update_package_version(
        &root.join("extras/tixel-rs-pattern-holo-wgpu/Cargo.toml"),
        version,
    )?;
    for path in files_named(&root.join("bindings/python"), "pyproject.toml")? {
        replace_in(
            &path,
            &[(
                format!("version = \"{prev}\""),
                format!("version = \"{version}\""),
            )],
        )?;
        let text = std::fs::read_to_string(&path)?;
        std::fs::write(
            &path,
            text.replace(&format!("=={prev}\""), &format!("=={version}\"")),
        )?;
    }
    replace_in(
        &root.join("bindings/csharp/Directory.Build.props"),
        &[(
            format!("<Version>{prev}</Version>"),
            format!("<Version>{version}</Version>"),
        )],
    )?;
    let parts = |v: &str| -> Result<Vec<String>, DynError> {
        let core = v.split(['-', '+']).next().unwrap_or(v);
        let parts: Vec<String> = core.split('.').map(str::to_owned).collect();
        if parts.len() != 3 || parts.iter().any(|p| p.parse::<u16>().is_err()) {
            return Err(format!("`{v}` is not a MAJOR.MINOR.PATCH version").into());
        }
        Ok(parts)
    };
    let abi: Vec<(String, String)> = ["Major", "Minor", "Patch"]
        .into_iter()
        .zip(parts(&prev)?.into_iter().zip(parts(version)?))
        .map(|(name, (old, new))| {
            (
                format!("internal const ushort {name} = {old};"),
                format!("internal const ushort {name} = {new};"),
            )
        })
        .collect();
    replace_in(&root.join("bindings/csharp/src/Tixel.Core/Native.cs"), &abi)?;
    for path in files_named(&root.join("bindings/unity"), "package.json")? {
        replace_in(&path, &[(format!("\"{prev}\""), format!("\"{version}\""))])?;
    }
    crate::console::bump_version(&root.join("console"), version)?;

    println!();
    println!("Next (do these manually after reviewing the diff):");
    for dir in LOCK_WORKSPACES {
        println!("  cargo update --workspace --manifest-path {dir}/Cargo.toml");
    }
    println!("  cargo xtask changelog");
    println!("  cargo xtask bump-version doc   # freeze the docs of this release series");
    println!("  git add -u");
    println!("  git commit -m \"chore: release v{version}\"");
    Ok(())
}

fn files_named(dir: &Path, name: &str) -> Result<Vec<std::path::PathBuf>, DynError> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read {}: {}", dir.display(), e))?
        .filter_map(Result::ok)
        .map(|e| e.path().join(name))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no {name} found under {}", dir.display()).into());
    }
    Ok(files)
}

pub(crate) fn replace_in(path: &Path, pairs: &[(String, String)]) -> Result<(), DynError> {
    let mut text = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {}", path.display(), e))?;
    for (from, to) in pairs {
        if from != to && !text.contains(from.as_str()) && !text.contains(to.as_str()) {
            return Err(format!("`{from}` not found in {}", path.display()).into());
        }
        text = text.replace(from.as_str(), to);
    }
    std::fs::write(path, text).map_err(|e| format!("failed to write {}: {}", path.display(), e))?;
    println!("Updated {}", path.display());
    Ok(())
}

fn update_workspace_version(manifest: &Path, version: &str) -> Result<String, DynError> {
    let raw = std::fs::read_to_string(manifest)
        .map_err(|e| format!("failed to read {}: {}", manifest.display(), e))?;
    let mut doc: toml_edit::DocumentMut = raw
        .parse()
        .map_err(|e| format!("failed to parse {}: {}", manifest.display(), e))?;

    let workspace = doc
        .get_mut("workspace")
        .and_then(|v| v.as_table_mut())
        .ok_or_else(|| format!("{} has no [workspace] table", manifest.display()))?;
    let package = workspace
        .get_mut("package")
        .and_then(|v| v.as_table_mut())
        .ok_or_else(|| format!("{} has no [workspace.package] table", manifest.display()))?;

    let prev = package
        .get("version")
        .and_then(|v| v.as_str())
        .map(|s| s.to_owned())
        .unwrap_or_default();

    package["version"] = toml_edit::value(version);

    let deps = workspace
        .get_mut("dependencies")
        .and_then(|v| v.as_table_like_mut())
        .ok_or_else(|| {
            format!(
                "{} has no [workspace.dependencies] table",
                manifest.display()
            )
        })?;
    for (_, dep) in deps.iter_mut() {
        if let Some(dep) = dep.as_table_like_mut()
            && dep.contains_key("version")
            && dep
                .get("path")
                .and_then(|p| p.as_str())
                .is_some_and(|p| p.starts_with("./crates/") || p.starts_with("../../crates/"))
        {
            dep.insert("version", toml_edit::value(version));
        }
    }

    std::fs::write(manifest, doc.to_string())
        .map_err(|e| format!("failed to write {}: {}", manifest.display(), e))?;
    println!(
        "Updated {} workspace.package.version: {} -> {}",
        manifest.display(),
        prev,
        version,
    );
    Ok(prev)
}

fn update_package_version(manifest: &Path, version: &str) -> Result<(), DynError> {
    let mut doc: toml_edit::DocumentMut = std::fs::read_to_string(manifest)
        .map_err(|e| format!("failed to read {}: {}", manifest.display(), e))?
        .parse()
        .map_err(|e| format!("failed to parse {}: {}", manifest.display(), e))?;
    doc["package"]["version"] = toml_edit::value(version);
    if let Some(deps) = doc
        .get_mut("dependencies")
        .and_then(|v| v.as_table_like_mut())
    {
        for (name, dep) in deps.iter_mut() {
            if let Some(dep) = dep.as_table_like_mut()
                && name.starts_with("tixel-")
                && dep.contains_key("version")
            {
                dep.insert("version", toml_edit::value(version));
            }
        }
    }
    std::fs::write(manifest, doc.to_string())
        .map_err(|e| format!("failed to write {}: {}", manifest.display(), e))?;
    println!(
        "Updated {} package.version -> {version}",
        manifest.display()
    );
    Ok(())
}
