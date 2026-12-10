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
    let manifest = repo_root().join("Cargo.toml");
    let doc: toml_edit::DocumentMut = std::fs::read_to_string(&manifest)?.parse()?;
    doc["workspace"]["package"]["version"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{} has no workspace.package.version", manifest.display()).into())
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
