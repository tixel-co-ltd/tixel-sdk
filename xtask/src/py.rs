use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Subcommand;

use crate::license::THIRD_PARTY;
use crate::util::{DynError, capture, cargo, repo_root, run};

pub const WHEELS: &[&str] = &[
    "tixel-core",
    "tixel-pattern",
    "tixel-pattern-holo",
    "tixel-modulation",
    "tixel",
    "tixel-emulator",
];
const FREE_THREADED_UNMET_DEPS: &[&str] = &["tixel-emulator"];
const FREE_THREADED_UNAVAILABLE: &[&str] = &["polars"];

const PLACEHOLDER: &str = "# Third-party licenses\n\nThis notice was not generated for this build.\nPass `--license` to `cargo xtask py build` to produce the real notices with cargo-about.\n";

#[derive(Subcommand)]
pub enum PyCmd {
    #[command(about = "Build the wheels into `bindings/python/target/wheels`")]
    Build {
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
        #[arg(
            long,
            help = "Build with this interpreter (a uv request such as `3.15t`) instead of the default one"
        )]
        python: Option<String>,
        #[arg(
            long,
            help = "Generate the third-party license notices with cargo-about (slow; use it for release artifacts)"
        )]
        license: bool,
    },
    #[command(
        about = "Write the LICENSE and the cargo-about third-party notices into every wheel source (for release builds that run maturin themselves)"
    )]
    License,
    #[command(about = "Install the wheels into the local venv in editable mode")]
    Develop {
        #[arg(long, help = "Build the release profile instead of dev")]
        release: bool,
        #[arg(
            long,
            help = "Use `.venv-<python>` created with this interpreter (a uv request such as `3.15t`)"
        )]
        python: Option<String>,
    },
    #[command(about = "Clippy the Python binding workspace and type-check the tests with mypy")]
    Lint,
    #[command(about = "Rustfmt the Python binding workspace")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(about = "Install the wheels into the local venv and run pytest")]
    Test {
        #[arg(
            long,
            help = "Use `.venv-<python>` created with this interpreter (a uv request such as `3.15t`)"
        )]
        python: Option<String>,
    },
}

pub fn run_py(cmd: PyCmd) -> Result<(), DynError> {
    let root = repo_root();
    let dir = root.join("bindings").join("python");
    match cmd {
        PyCmd::Build {
            debug,
            python,
            license,
        } => {
            generate_licenses(&root, &dir, license)?;
            let interpreter = python
                .as_deref()
                .map(|spec| venv_for(&dir, Some(spec)).map(|venv| venv_python(&venv)))
                .transpose()?
                .map(|python| python.to_string_lossy().into_owned());
            let out = dir
                .join("target")
                .join("wheels")
                .to_string_lossy()
                .into_owned();
            for wheel in WHEELS {
                drop_stale_extension_modules(&dir, wheel);
                let manifest = manifest(wheel);
                let mut args = vec!["build", "-m", &manifest, "-o", &out];
                if !debug {
                    args.push("--release");
                }
                if let Some(interpreter) = &interpreter {
                    args.extend(["-i", interpreter]);
                }
                maturin(&dir, None, &args)?;
            }
            Ok(())
        }
        PyCmd::License => generate_licenses(&root, &dir, true),
        PyCmd::Develop { release, python } => {
            let venv = venv_for(&dir, python.as_deref())?;
            develop(&dir, &venv, release)
        }
        PyCmd::Lint => {
            cargo(
                &[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ],
                &dir,
            )?;
            let venv = venv_for(&dir, None)?;
            develop(&dir, &venv, false)?;
            pip_install(
                &dir,
                &venv,
                &["mypy==2.4.0", "pytest", "numpy", "scipy", "polars"],
            )?;
            run(&venv_python(&venv).to_string_lossy(), &["-m", "mypy"], &dir)
        }
        PyCmd::Format { fix } => {
            if fix {
                cargo(&["fmt", "--all"], &dir)
            } else {
                cargo(&["fmt", "--all", "--check"], &dir)
            }
        }
        PyCmd::Test { python } => {
            cargo(&["test", "-p", "tixel-python-cell"], &dir)?;
            let venv = venv_for(&dir, python.as_deref())?;
            develop(&dir, &venv, false)?;
            let free_threaded = is_free_threaded(&dir, &venv)?;
            let packages: Vec<&str> = ["pytest", "numpy", "scipy", "polars"]
                .into_iter()
                .filter(|p| !free_threaded || !FREE_THREADED_UNAVAILABLE.contains(p))
                .collect();
            pip_install(&dir, &venv, &packages)?;
            run(
                &venv_python(&venv).to_string_lossy(),
                &["-m", "pytest", "tests"],
                &dir,
            )
        }
    }
}

fn generate_licenses(root: &Path, dir: &Path, generate: bool) -> Result<(), DynError> {
    let license = std::fs::read_to_string(root.join("LICENSE"))?;
    for wheel in WHEELS {
        let wheel_dir = dir.join(wheel);
        std::fs::write(wheel_dir.join("LICENSE"), &license)?;
        let notice = wheel_dir.join(THIRD_PARTY);
        if !generate {
            std::fs::write(&notice, PLACEHOLDER)?;
            continue;
        }
        let config = root.join("about.toml").display().to_string();
        let template = root.join("about.hbs").display().to_string();
        let manifest = wheel_dir.join("Cargo.toml").display().to_string();
        let out = notice.display().to_string();
        cargo(
            &[
                "about",
                "generate",
                "-c",
                &config,
                "--manifest-path",
                &manifest,
                &template,
                "-o",
                &out,
            ],
            root,
        )?;
    }
    Ok(())
}

fn manifest(wheel: &str) -> String {
    format!("{wheel}/Cargo.toml")
}

fn module_name(wheel: &str) -> String {
    wheel.replace('-', "_")
}

fn drop_stale_extension_modules(dir: &Path, wheel: &str) {
    let module = module_name(wheel);
    let prefix = format!("_{module}.");
    let Ok(entries) = std::fs::read_dir(dir.join(wheel).join("python").join(&module)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&prefix)
            && (name.ends_with(".so") || name.ends_with(".pyd") || name.ends_with(".dylib"))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn is_free_threaded(dir: &Path, venv: &Path) -> Result<bool, DynError> {
    let flag = capture(
        &venv_python(venv).to_string_lossy(),
        &[
            "-c",
            "import sysconfig; print(sysconfig.get_config_var('Py_GIL_DISABLED') or 0)",
        ],
        dir,
    )?;
    Ok(flag.trim() == "1")
}

pub fn develop(dir: &Path, venv: &Path, release: bool) -> Result<(), DynError> {
    let free_threaded = is_free_threaded(dir, venv)?;
    for wheel in WHEELS {
        drop_stale_extension_modules(dir, wheel);
        if free_threaded && FREE_THREADED_UNMET_DEPS.contains(wheel) {
            let out = dir.join("target").join("no-deps-wheels").join(wheel);
            if out.exists() {
                std::fs::remove_dir_all(&out)?;
            }
            let manifest = manifest(wheel);
            let python = venv_python(venv).to_string_lossy().into_owned();
            let out_arg = out.to_string_lossy().into_owned();
            let mut args = vec!["build", "-m", &manifest, "-i", &python, "-o", &out_arg];
            if release {
                args.push("--release");
            }
            maturin(dir, None, &args)?;
            let built = std::fs::read_dir(&out)?
                .flatten()
                .map(|entry| entry.path())
                .find(|path| path.extension().is_some_and(|ext| ext == "whl"))
                .ok_or_else(|| format!("maturin produced no wheel in {}", out.display()))?;
            let built = built.to_string_lossy().into_owned();
            run(
                "uv",
                &[
                    "pip",
                    "install",
                    "--python",
                    &python,
                    "--no-deps",
                    "--reinstall",
                    &built,
                ],
                dir,
            )?;
            continue;
        }
        let manifest = manifest(wheel);
        let mut args = vec!["develop", "-m", &manifest];
        if release {
            args.push("--release");
        }
        maturin(dir, Some(venv), &args)?;
    }
    Ok(())
}

pub fn pip_install(dir: &Path, venv: &Path, packages: &[&str]) -> Result<(), DynError> {
    let python = venv_python(venv).to_string_lossy().into_owned();
    let mut args = vec!["pip", "install", "--python", &python];
    args.extend(packages);
    run("uv", &args, dir)
}

pub fn venv_for(dir: &Path, python: Option<&str>) -> Result<PathBuf, DynError> {
    if let Some(spec) = python
        && !spec
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
    {
        return Err(format!(
            "`--python` takes a uv version request such as `3.15t`, not a path: {spec}"
        )
        .into());
    }
    let venv = match python {
        Some(spec) => dir.join(format!(".venv-{spec}")),
        None => dir.join(".venv"),
    };
    if !venv.join("pyvenv.cfg").is_file() {
        let path = venv.to_string_lossy();
        let mut args = vec!["venv", &*path];
        if let Some(spec) = python {
            args.extend(["--python", spec]);
        }
        run("uv", &args, dir)?;
    }
    Ok(venv)
}

pub fn venv_python(venv: &Path) -> PathBuf {
    if cfg!(windows) {
        venv.join("Scripts").join("python.exe")
    } else {
        venv.join("bin").join("python")
    }
}

fn maturin(dir: &Path, venv: Option<&Path>, args: &[&str]) -> Result<(), DynError> {
    let from = if cfg!(target_os = "linux") {
        "maturin[patchelf]>=1.14,<2.0"
    } else {
        "maturin>=1.14,<2.0"
    };
    println!(
        "Executing (in {}): uv tool run --from {from} maturin {}",
        dir.display(),
        args.join(" ")
    );
    let mut cmd = Command::new("uv");
    cmd.args(["tool", "run", "--from", from, "maturin"])
        .args(args)
        .current_dir(dir);
    if let Some(venv) = venv {
        cmd.env("VIRTUAL_ENV", OsStr::new(venv));
    }
    let status = cmd
        .status()
        .map_err(|e| format!("failed to spawn `uv`: {e}"))?;
    if !status.success() {
        return Err(format!("`maturin {}` failed", args.join(" ")).into());
    }
    Ok(())
}
