use clap::Subcommand;

use crate::util::{
    DynError, build_and_run_bin, cargo, on_crates_io, publishable_crates, repo_root,
    workspace_version,
};

#[derive(Subcommand)]
pub enum RustCmd {
    #[command(about = "Build the client workspace")]
    Build,
    #[command(about = "Run the client workspace tests")]
    Test,
    #[command(about = "Clippy the client workspace")]
    Lint,
    #[command(about = "Rustfmt the client workspace")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(
        about = "Check `crates/` for SemVer violations against crates.io, skipping unreleased crates"
    )]
    Semver,
    #[command(about = "Publish `crates/` to crates.io, skipping versions already there")]
    Publish {
        #[arg(long, help = "Package and verify without uploading")]
        dry_run: bool,
    },
    #[command(
        about = "List public items no indexed workspace references (rust-analyzer SCIP), narrowed by a repository-wide grep"
    )]
    Deadcode {
        #[arg(
            long,
            help = "Reuse the indexes left in `target/deadcode/` instead of regenerating them"
        )]
        reuse: bool,
        #[arg(long, short, help = "Print every grep hit instead of the first few")]
        verbose: bool,
    },
    #[command(about = "Build and run an example from `examples/`")]
    Example {
        #[arg(help = "Example binary name (see `examples/src/bin`)")]
        name: String,
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments forwarded to the example"
        )]
        args: Vec<String>,
    },
}

pub fn run(cmd: RustCmd) -> Result<(), DynError> {
    let root = repo_root();
    match cmd {
        RustCmd::Build => {
            cargo(&["build", "--workspace"], &root)?;
            cargo(&no_std(&["build"], &[]), &root)
        }
        RustCmd::Test => {
            cargo(&["test", "--workspace"], &root)?;
            cargo(
                &[
                    "test",
                    "-p",
                    "tixel-rs-core",
                    "-p",
                    "tixel-rs",
                    "--no-default-features",
                ],
                &root,
            )
        }
        RustCmd::Lint => {
            cargo(&["clippy", "--workspace", "--", "-D", "warnings"], &root)?;
            cargo(&no_std(&["clippy"], &["--", "-D", "warnings"]), &root)?;
            cargo(
                &["clippy", "--locked", "--", "-D", "warnings"],
                &root.join("recipes/nucleo-f439zi-embassy"),
            )
        }
        RustCmd::Format { fix } => {
            let mut args = vec!["fmt", "--all"];
            if !fix {
                args.extend(["--", "--check"]);
            }
            cargo(&args, &root)
        }
        RustCmd::Semver => {
            let released = publishable_crates()?
                .into_iter()
                .map(|name| Ok(on_crates_io(&name)?.then_some(name)))
                .filter_map(Result::transpose)
                .collect::<Result<Vec<_>, DynError>>()?;
            if released.is_empty() {
                println!("no crate is on crates.io yet; nothing to compare against");
                return Ok(());
            }
            let mut args = vec!["semver-checks"];
            for name in &released {
                args.extend(["--package", name]);
            }
            cargo(&args, &root)
        }
        RustCmd::Publish { dry_run } => {
            let version = workspace_version()?;
            let mut args = vec!["publish".to_owned(), "--workspace".to_owned()];
            let mut pending = Vec::new();
            for name in publishable_crates()? {
                if on_crates_io(&format!("{name}@{version}"))? {
                    println!("skipping {name} v{version} (already on crates.io)");
                    args.extend(["--exclude".to_owned(), name]);
                } else {
                    pending.push(name);
                }
            }
            if pending.is_empty() {
                println!("nothing to publish; every crate is already on crates.io");
                return Ok(());
            }
            println!("publishing v{version}: {}", pending.join(", "));
            if dry_run {
                args.push("--dry-run".to_owned());
            }
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            cargo(&args, &root)
        }
        RustCmd::Deadcode { reuse, verbose } => {
            Ok(crate::deadcode::run_deadcode(&root, reuse, verbose)?)
        }
        RustCmd::Example { name, debug, args } => {
            build_and_run_bin("tixel-examples", &name, debug, &args)
        }
    }
}

fn no_std<'a>(head: &[&'a str], tail: &[&'a str]) -> Vec<&'a str> {
    [
        head,
        &[
            "-p",
            "tixel-rs-core",
            "-p",
            "tixel-rs",
            "--no-default-features",
            "--target",
            "thumbv7em-none-eabihf",
        ],
        tail,
    ]
    .concat()
}
