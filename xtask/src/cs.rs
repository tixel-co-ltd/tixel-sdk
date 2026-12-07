use std::path::{Path, PathBuf};

use clap::Subcommand;

use crate::ffi::{build_release, ffi_dir};
use crate::license::THIRD_PARTY;
use crate::util::{DynError, cargo, repo_root, run};

const SOLUTION: &str = "Tixel.slnx";

pub struct BindingPkg {
    pub assembly: &'static str,
    pub unity_id: &'static str,
    pub ffi_crate: &'static str,
    pub lib: &'static str,
}

pub const PACKAGES: &[BindingPkg] = &[
    BindingPkg {
        assembly: "Tixel.Core",
        unity_id: "com.tixel.tixel-sdk.core",
        ffi_crate: "tixel-ffi-core",
        lib: "tixel_core",
    },
    BindingPkg {
        assembly: "Tixel",
        unity_id: "com.tixel.tixel-sdk",
        ffi_crate: "tixel-ffi",
        lib: "tixelcapi",
    },
    BindingPkg {
        assembly: "Tixel.Pattern",
        unity_id: "com.tixel.tixel-sdk.pattern",
        ffi_crate: "tixel-ffi-pattern",
        lib: "tixel_pattern",
    },
    BindingPkg {
        assembly: "Tixel.Pattern.Holo",
        unity_id: "com.tixel.tixel-sdk.pattern.holo",
        ffi_crate: "tixel-ffi-pattern-holo",
        lib: "tixel_pattern_holo",
    },
    BindingPkg {
        assembly: "Tixel.Modulation",
        unity_id: "com.tixel.tixel-sdk.modulation",
        ffi_crate: "tixel-ffi-modulation",
        lib: "tixel_modulation",
    },
];

pub const RIDS: &[&str] = &["win-x64", "linux-x64", "osx-arm64"];

const PLACEHOLDER: &str = "# Third-party licenses\n\nThis notice was not generated for this build.\nPass `--license` to the pack command to produce the real notices with cargo-about.\n";

#[derive(Subcommand)]
pub enum CsCmd {
    #[command(about = "Build the C# solution")]
    Build {
        #[arg(long, help = "Build the Debug configuration instead of Release")]
        debug: bool,
    },
    #[command(about = "Build the FFI cdylibs and the UDP emulator, then run the C# tests")]
    Test,
    #[command(about = "Build the C# solution with warnings as errors and run the analyzers")]
    Lint,
    #[command(about = "`dotnet format` the C# solution")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(
        about = "Pack the NuGet packages (native libs from `--native-dir`, host RID otherwise)"
    )]
    Pack {
        #[arg(
            long,
            help = "Directory holding the per-RID native libraries (`<dir>/<rid>/`)"
        )]
        native_dir: Option<PathBuf>,
        #[arg(short, long, help = "Directory to write the `.nupkg` files to")]
        out: Option<PathBuf>,
        #[arg(
            long,
            help = "Generate the third-party license notices with cargo-about (slow; use it for release artifacts)"
        )]
        license: bool,
    },
}

pub fn run_cs(cmd: CsCmd) -> Result<(), DynError> {
    let root = repo_root();
    let dir = root.join("bindings").join("csharp");
    match cmd {
        CsCmd::Build { debug } => {
            let config = if debug { "Debug" } else { "Release" };
            run("dotnet", &["build", SOLUTION, "-c", config], &dir)
        }
        CsCmd::Test => {
            let native = build_release(&root)?;
            cargo(&["build", "--release", "-p", "tixel-udp-emulator"], &root)?;
            let emulator = root
                .join("target")
                .join("release")
                .join(format!("udp-emulator{}", std::env::consts::EXE_SUFFIX));
            let (var, value) = if cfg!(target_os = "windows") {
                let existing = std::env::var("PATH").unwrap_or_default();
                ("PATH", format!("{};{existing}", native.display()))
            } else if cfg!(target_os = "macos") {
                ("DYLD_LIBRARY_PATH", native.display().to_string())
            } else {
                ("LD_LIBRARY_PATH", native.display().to_string())
            };
            let emulator = emulator.display().to_string();
            let mut cmd = std::process::Command::new("dotnet");
            cmd.args(["test", SOLUTION, "-c", "Debug"])
                .current_dir(&dir)
                .env(var, value)
                .env("TIXEL_UDP_EMULATOR", emulator);
            println!("Executing (in {}): dotnet test {SOLUTION}", dir.display());
            if !cmd.status()?.success() {
                return Err("`dotnet test` failed".into());
            }
            Ok(())
        }
        CsCmd::Lint => run(
            "dotnet",
            &[
                "build",
                SOLUTION,
                "-c",
                "Release",
                "-warnaserror",
                "-p:EnforceCodeStyleInBuild=true",
            ],
            &dir,
        ),
        CsCmd::Format { fix } => {
            let mut args = vec!["format", SOLUTION];
            if !fix {
                args.push("--verify-no-changes");
            }
            run("dotnet", &args, &dir)
        }
        CsCmd::Pack {
            native_dir,
            out,
            license,
        } => pack(&root, &dir, native_dir, out, license),
    }
}

fn pack(
    root: &Path,
    dir: &Path,
    native_dir: Option<PathBuf>,
    out: Option<PathBuf>,
    license: bool,
) -> Result<(), DynError> {
    let staged: Vec<(&str, PathBuf)> = match &native_dir {
        Some(native) => RIDS
            .iter()
            .filter(|rid| native.join(rid).is_dir())
            .map(|rid| (*rid, native.join(rid)))
            .collect(),
        None => vec![(host_rid()?, build_release(root)?)],
    };
    if staged.is_empty() {
        return Err("no per-RID native library directory found".into());
    }
    let out = out.unwrap_or_else(|| dir.join("dist"));
    std::fs::create_dir_all(&out)?;
    for pkg in PACKAGES {
        let pkg_dir = dir.join("src").join(pkg.assembly);
        let runtimes = pkg_dir.join("runtimes");
        if runtimes.exists() {
            std::fs::remove_dir_all(&runtimes)?;
        }
        for (rid, from) in &staged {
            let file = native_file(rid, pkg.lib);
            let dst = runtimes.join(rid).join("native");
            std::fs::create_dir_all(&dst)?;
            std::fs::copy(from.join(&file), dst.join(&file))
                .map_err(|e| format!("staging {}: {e}", from.join(&file).display()))?;
        }
        write_notice(root, pkg, &pkg_dir.join(THIRD_PARTY), license)?;
        let proj = pkg_dir.join(format!("{}.csproj", pkg.assembly));
        run(
            "dotnet",
            &[
                "pack",
                &proj.to_string_lossy(),
                "-c",
                "Release",
                "-o",
                &out.to_string_lossy(),
            ],
            dir,
        )?;
    }
    println!("cs pack: nupkg written to {}", out.display());
    Ok(())
}

pub fn write_notice(
    root: &Path,
    pkg: &BindingPkg,
    out: &Path,
    generate: bool,
) -> Result<(), DynError> {
    if !generate {
        std::fs::write(out, PLACEHOLDER)?;
        return Ok(());
    }
    let config = root.join("about.toml").display().to_string();
    let template = root.join("about.hbs").display().to_string();
    let manifest = ffi_dir(root)
        .join(pkg.ffi_crate)
        .join("Cargo.toml")
        .display()
        .to_string();
    let out = out.display().to_string();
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
    )
}

pub fn native_file(rid: &str, lib: &str) -> String {
    if rid.starts_with("win") {
        format!("{lib}.dll")
    } else if rid.starts_with("osx") {
        format!("lib{lib}.dylib")
    } else {
        format!("lib{lib}.so")
    }
}

pub fn host_rid() -> Result<&'static str, DynError> {
    Ok(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("windows", "x86_64") => "win-x64",
        ("macos", "aarch64") => "osx-arm64",
        (os, arch) => return Err(format!("unsupported host {os}/{arch}").into()),
    })
}
