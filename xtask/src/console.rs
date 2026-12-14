use std::path::{Path, PathBuf};

use clap::Subcommand;

use crate::util::{DynError, cargo, repo_root, run};

#[derive(Subcommand)]
pub enum ConsoleCmd {
    #[command(about = "Build the console")]
    Build,
    #[command(about = "Run the console tests")]
    Test,
    #[command(about = "Clippy the console")]
    Lint,
    #[command(about = "Rustfmt the console")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(
        about = "Build the console and the tools it launches into `console/target/distrib` (used by `dist`)"
    )]
    Stage {
        #[arg(
            long,
            help = "Generate the third-party license notices with cargo-about (slow; use it for release artifacts)"
        )]
        license: bool,
    },
    #[command(about = "Stage and start the console")]
    Run,
    #[command(about = "Bump the console version (`console/Cargo.toml`, `dist.toml`, `Cargo.lock`)")]
    BumpVersion {
        #[arg(help = "Version to bump to")]
        version: String,
    },
}

pub fn run_console(cmd: ConsoleCmd) -> Result<(), DynError> {
    let dir = repo_root().join("console");
    match cmd {
        ConsoleCmd::Build => cargo(&["build", "--release"], &dir),
        ConsoleCmd::Test => cargo(&["test"], &dir),
        ConsoleCmd::Lint => cargo(&["clippy", "--all-targets", "--", "-D", "warnings"], &dir),
        ConsoleCmd::Format { fix } => {
            let mut args = vec!["fmt"];
            if !fix {
                args.extend(["--", "--check"]);
            }
            cargo(&args, &dir)
        }
        ConsoleCmd::Stage { license } => stage(license).map(|_| ()),
        ConsoleCmd::Run => {
            let console =
                stage(false)?.join(format!("tixel-console{}", std::env::consts::EXE_SUFFIX));
            run(&console.display().to_string(), &[], &dir)
        }
        ConsoleCmd::BumpVersion { version } => bump_version(&dir, &version),
    }
}

pub(crate) fn bump_version(dir: &Path, version: &str) -> Result<(), DynError> {
    let prev = package_version(&dir.join("Cargo.toml"))?;
    for (file, name) in [
        ("Cargo.toml", "tixel-console"),
        ("Cargo.lock", "tixel-console"),
        ("dist.toml", "console"),
    ] {
        crate::bump::replace_in(
            &dir.join(file),
            &[(
                format!("name = \"{name}\"\nversion = \"{prev}\""),
                format!("name = \"{name}\"\nversion = \"{version}\""),
            )],
        )?;
    }
    Ok(())
}

fn package_version(manifest: &Path) -> Result<String, DynError> {
    let text = std::fs::read_to_string(manifest)?;
    text.lines()
        .find_map(|line| {
            line.strip_prefix("version = \"")
                .and_then(|rest| rest.strip_suffix('"'))
        })
        .map(str::to_string)
        .ok_or_else(|| format!("no version in {}", manifest.display()).into())
}

fn stage(license: bool) -> Result<PathBuf, DynError> {
    let root = repo_root();
    let console = root.join("console");
    let cargo_version = package_version(&console.join("Cargo.toml"))?;
    let dist_version = package_version(&console.join("dist.toml"))?;
    if cargo_version != dist_version {
        return Err(format!(
            "console/Cargo.toml is {cargo_version} but console/dist.toml is {dist_version}; make them match"
        )
        .into());
    }
    crate::license::generate_console(license)?;

    let target = std::env::var("CARGO_DIST_TARGET")
        .ok()
        .filter(|target| !target.is_empty());
    if let Some(target) = &target {
        run("rustup", &["target", "add", target], &root)?;
    }
    let bins: [(&Path, &str, &[&str]); 3] = [
        (&console, "tixel-console", &[]),
        (&root.join("simulator"), "tixel-simulator", &[]),
        (
            &root,
            "tixel-firmware-updater",
            &[
                "-p",
                "tixel-firmware-updater",
                "--bin",
                "tixel-firmware-updater",
            ],
        ),
    ];
    let out = console.join("target").join("distrib");
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    std::fs::create_dir_all(&out)?;
    for (dir, bin, select) in bins {
        let mut args = vec!["build", "--release"];
        args.extend(select);
        let mut built = dir.join("target");
        if let Some(target) = &target {
            args.extend(["--target", target.as_str()]);
            built = built.join(target);
        }
        cargo(&args, dir)?;
        let name = format!("{bin}{}", std::env::consts::EXE_SUFFIX);
        std::fs::copy(built.join("release").join(&name), out.join(&name))?;
    }
    std::fs::copy(root.join("LICENSE"), out.join("LICENSE"))?;
    std::fs::copy(
        console.join(crate::license::THIRD_PARTY),
        out.join(crate::license::THIRD_PARTY),
    )?;
    println!("staged the console in {}", out.display());
    Ok(out)
}
