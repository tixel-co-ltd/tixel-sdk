use clap::{Subcommand, ValueEnum};

use crate::util::{DynError, capture, cargo_env, repo_root};

const MIRI_PACKAGES: &[&str] = &["tixel-protocol", "tixel-rs-core"];

const MUTANTS_PACKAGES: &[&str] = &[
    "tixel-protocol",
    "tixel-rs-core",
    "tixel-rs-pattern",
    "tixel-rs-pattern-holo",
    "tixel-rs-modulation",
];

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SanitizerKind {
    Address,
    Leak,
    Thread,
}

#[derive(Subcommand)]
pub enum CheckCmd {
    #[command(about = "Detect undefined behavior with Miri (nightly + the `miri` component)")]
    Miri {
        #[arg(long, short, help = "Check this package instead of the Miri-clean set")]
        package: Vec<String>,
    },
    #[command(about = "Run the tests under an LLVM sanitizer (nightly + `rust-src`, Linux only)")]
    Sanitizer {
        #[arg(value_enum)]
        kind: SanitizerKind,
        #[arg(
            long,
            short,
            help = "Check this package instead of the whole workspace"
        )]
        package: Vec<String>,
    },
    #[command(about = "Run the tests against a std built with debug assertions (cargo-careful)")]
    Careful {
        #[arg(
            long,
            short,
            help = "Check this package instead of the whole workspace"
        )]
        package: Vec<String>,
    },
    #[command(about = "Measure how many mutations the tests catch (cargo-mutants)")]
    Mutants {
        #[arg(long, short, help = "Mutate this package instead of the default set")]
        package: Vec<String>,
        #[arg(long, help = "List the mutants instead of testing them")]
        list: bool,
        #[arg(long, help = "Test only one shard of the mutants, given as `k/n`")]
        shard: Option<String>,
    },
}

pub fn run_check(cmd: CheckCmd) -> Result<(), DynError> {
    let root = repo_root();
    let target = |name: &str| root.join("target").join(name).display().to_string();
    match cmd {
        CheckCmd::Miri { package } => {
            let target_dir = target("miri");
            for package in selection(&package, MIRI_PACKAGES) {
                cargo_env(
                    &[
                        "+nightly",
                        "miri",
                        "test",
                        "--package",
                        &package,
                        "--lib",
                        "--tests",
                    ],
                    &root,
                    &[("CARGO_TARGET_DIR", &target_dir)],
                )?;
            }
            Ok(())
        }
        CheckCmd::Sanitizer { kind, package } => {
            if !cfg!(target_os = "linux") {
                return Err("`check sanitizer` is wired up for Linux only".into());
            }
            let kind = match kind {
                SanitizerKind::Address => "address",
                SanitizerKind::Leak => "leak",
                SanitizerKind::Thread => "thread",
            };
            let host = host_triple()?;
            let scope = scope_args(&package);
            let mut args = vec![
                "+nightly",
                "test",
                "-Zbuild-std",
                "--target",
                &host,
                "--lib",
                "--tests",
            ];
            args.extend(scope.iter().map(String::as_str));
            let flags = format!("-Zsanitizer={kind}");
            let target_dir = target(&format!("sanitizer-{kind}"));
            let mut env = vec![
                ("CARGO_TARGET_DIR", target_dir.as_str()),
                ("RUSTFLAGS", flags.as_str()),
            ];
            if kind == "address" {
                env.push(("ASAN_OPTIONS", "detect_leaks=0"));
            }
            cargo_env(&args, &root, &env)
        }
        CheckCmd::Careful { package } => {
            let scope = scope_args(&package);
            let mut args = vec!["+nightly", "careful", "test", "--lib", "--bins", "--tests"];
            args.extend(scope.iter().map(String::as_str));
            cargo_env(&args, &root, &[("CARGO_TARGET_DIR", &target("careful"))])
        }
        CheckCmd::Mutants {
            package,
            list,
            shard,
        } => {
            let output = target("mutants");
            let scratch = target("mutants-scratch");
            std::fs::create_dir_all(&scratch)?;
            let packages: Vec<String> = selection(&package, MUTANTS_PACKAGES)
                .iter()
                .flat_map(|name| ["--package".to_owned(), name.clone()])
                .collect();
            let mut args = vec!["mutants", "--output", &output, "--gitignore", "true"];
            args.extend(packages.iter().map(String::as_str));
            if list {
                args.push("--list");
            }
            if let Some(shard) = &shard {
                args.extend(["--shard", shard]);
            }
            cargo_env(&args, &root, &[("TMPDIR", &scratch)])
        }
    }
}

fn selection(requested: &[String], fallback: &[&str]) -> Vec<String> {
    if requested.is_empty() {
        fallback.iter().map(|name| (*name).to_owned()).collect()
    } else {
        requested.to_vec()
    }
}

fn scope_args(packages: &[String]) -> Vec<String> {
    if packages.is_empty() {
        vec!["--workspace".to_owned()]
    } else {
        packages
            .iter()
            .flat_map(|name| ["--package".to_owned(), name.clone()])
            .collect()
    }
}

fn host_triple() -> Result<String, DynError> {
    capture("rustc", &["-vV"], &repo_root())?
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .map(str::to_owned)
        .ok_or_else(|| "`rustc -vV` reported no host triple".into())
}
