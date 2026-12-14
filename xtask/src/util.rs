use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub type DynError = Box<dyn std::error::Error>;

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under the repository root")
        .to_path_buf()
}

pub fn cargo(args: &[&str], dir: &Path) -> Result<(), DynError> {
    cargo_env(args, dir, &[])
}

pub fn cargo_env(args: &[&str], dir: &Path, env: &[(&str, &str)]) -> Result<(), DynError> {
    let mut cmd = Command::new("cargo");
    cmd.args(args).current_dir(dir);
    for var in ["CC", "CXX"] {
        if std::env::var(var).as_deref() == Ok("cl.exe") {
            cmd.env_remove(var);
        }
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    spawn(cmd, "cargo", args, dir)
}

pub fn cargo_fmt(dir: &Path, all: bool, fix: bool) -> Result<(), DynError> {
    let mut args = vec!["fmt"];
    if all {
        args.push("--all");
    }
    if !fix {
        args.extend(["--", "--check"]);
    }
    cargo(&args, dir)
}

pub fn cargo_clippy(dir: &Path, workspace: bool) -> Result<(), DynError> {
    let mut args = vec!["clippy"];
    if workspace {
        args.push("--workspace");
    }
    args.extend(["--all-targets", "--", "-D", "warnings"]);
    cargo(&args, dir)
}

pub fn run(program: &str, args: &[&str], dir: &Path) -> Result<(), DynError> {
    let mut cmd = Command::new(program);
    cmd.args(args).current_dir(dir);
    spawn(cmd, program, args, dir)
}

fn spawn(mut cmd: Command, program: &str, args: &[&str], dir: &Path) -> Result<(), DynError> {
    println!(
        "Executing (in {}): {} {}",
        dir.display(),
        program,
        args.join(" ")
    );
    let status = cmd
        .status()
        .map_err(|e| format!("failed to spawn `{program}`: {e}"))?;
    if !status.success() {
        return Err(format!("`{} {}` failed", program, args.join(" ")).into());
    }
    Ok(())
}

pub fn build_and_run_bin(
    package: &str,
    bin: &str,
    debug: bool,
    args: &[String],
) -> Result<(), DynError> {
    let root = repo_root();
    let mut build_args = vec!["build", "-p", package, "--bin", bin];
    if !debug {
        build_args.push("--release");
    }
    cargo(&build_args, &root)?;

    let path = root
        .join("target")
        .join(if debug { "debug" } else { "release" })
        .join(bin);

    let path = path.display().to_string();
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    run(&path, &argv, &root)
}

pub fn succeeds(program: &str, args: &[&str], dir: &Path) -> Result<bool, DynError> {
    Ok(Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("failed to spawn `{program}`: {e}"))?
        .success())
}

pub fn workspace_version() -> Result<String, DynError> {
    manifest_version(
        &repo_root().join("Cargo.toml"),
        &["workspace", "package", "version"],
    )
}

pub fn manifest_version(manifest: &Path, keys: &[&str]) -> Result<String, DynError> {
    let doc: toml_edit::DocumentMut = std::fs::read_to_string(manifest)?.parse()?;
    keys.iter()
        .try_fold(doc.as_item(), |item, key| item.get(key))
        .and_then(toml_edit::Item::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("{} has no {}", manifest.display(), keys.join(".")).into())
}

pub fn publishable_crates() -> Result<Vec<String>, DynError> {
    let mut names = std::fs::read_dir(repo_root().join("crates"))?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, DynError>>()?;
    names.sort();
    Ok(names)
}

pub fn on_crates_io(spec: &str) -> Result<bool, DynError> {
    succeeds(
        "cargo",
        &["info", spec, "--registry", "crates-io"],
        &repo_root(),
    )
}

pub fn publish_unless_released(
    dir: &Path,
    name: &str,
    version: &str,
    select: &[&str],
    dry_run: bool,
) -> Result<(), DynError> {
    if on_crates_io(&format!("{name}@{version}"))? {
        println!("skipping {name} v{version} (already on crates.io)");
        return Ok(());
    }
    let mut args = [&["publish"], select, &["--no-verify"]].concat();
    if dry_run {
        args.push("--dry-run");
    }
    cargo(&args, dir)
}

pub fn capture(program: &str, args: &[&str], dir: &Path) -> Result<String, DynError> {
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("failed to spawn `{program}`: {e}"))?;
    if !output.status.success() {
        return Err(format!("`{} {}` failed", program, args.join(" ")).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

pub fn on_path(program: &str) -> bool {
    succeeds(program, &["--version"], Path::new(".")).unwrap_or(false)
}

pub const NPM: &[&str] = if cfg!(windows) {
    &["cmd", "/C", "npm"]
} else {
    &["npm"]
};

pub fn run_npm(args: &[&str], dir: &Path) -> Result<(), DynError> {
    run(NPM[0], &[&NPM[1..], args].concat(), dir)
}
