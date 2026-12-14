mod samples;
pub(crate) mod versions;

use std::path::Path;

use clap::Subcommand;

use crate::util::{self, DynError, NPM, on_path, repo_root, run_npm, succeeds};
use samples::{build_csharp_samples, build_samples, run_python_samples, sync_examples};
use versions::{freeze_version, remove_version, verify_frozen_versions, version_slugs};

#[derive(Subcommand)]
pub enum DocCmd {
    #[command(about = "Build the static site into `doc/dist/`")]
    Build {
        #[arg(long, help = "Skip compiling the Rust samples")]
        no_samples: bool,
    },
    #[command(about = "Run the Astro dev server")]
    Serve {
        #[arg(long, help = "Open the site in a browser")]
        open: bool,
    },
    #[command(
        about = "Sync the example list of `doc/codes/rust`, compile the Rust and C# samples and run the Python samples"
    )]
    Samples {
        #[arg(
            long,
            help = "Only detect drift in the example list (no rewrite, no build)"
        )]
        check: bool,
        #[arg(long, help = "Only run the Python samples")]
        python: bool,
        #[arg(long, help = "Only compile the C# samples")]
        csharp: bool,
    },
    #[command(about = "Type-check the site without building it")]
    Check,
    #[command(about = "Fail on high or critical vulnerabilities in the site's npm dependencies")]
    Audit,
    #[command(about = "Check the built site under doc/dist for broken links")]
    LinkCheck {
        #[arg(long, help = "Only check links inside the site (no network requests)")]
        offline: bool,
    },
    #[command(
        about = "Snapshot the current docs as a frozen version (declaring it if needed) and inline its code examples"
    )]
    FreezeVersion {
        #[arg(help = "Target version slug (e.g. 0.1.x)")]
        slug: String,
    },
    #[command(about = "Drop a frozen version: undeclare it and delete its snapshot and config")]
    RemoveVersion {
        #[arg(help = "Target version slug (e.g. 0.1.x)")]
        slug: String,
    },
}

pub fn run(cmd: DocCmd) -> Result<(), DynError> {
    let doc = repo_root().join("doc");
    let samples = doc.join("codes").join("rust");
    match cmd {
        DocCmd::Samples {
            check,
            python,
            csharp,
        } => {
            if check {
                return sync_examples(&samples, true);
            }
            if !python && !csharp {
                build_samples(&samples)?;
            }
            if python || !csharp {
                run_python_samples(&doc)?;
            }
            if csharp || !python {
                build_csharp_samples(&doc)?;
            }
            Ok(())
        }
        DocCmd::Build { no_samples } => {
            verify_frozen_versions(&doc)?;
            if !no_samples {
                build_samples(&samples)?;
            }
            npm_install(&doc)?;
            npm(&doc, &["run", "build"])
        }
        DocCmd::Serve { open } => {
            npm_install(&doc)?;
            let mut args = vec!["run", "dev"];
            if open {
                args.extend_from_slice(&["--", "--open"]);
            }
            npm(&doc, &args)
        }
        DocCmd::Check => {
            verify_frozen_versions(&doc)?;
            sync_examples(&samples, true)?;
            npm_install(&doc)?;
            npm(&doc, &["run", "check"])
        }
        DocCmd::Audit => npm(&doc, &["audit", "--audit-level=high"]),
        DocCmd::LinkCheck { offline } => link_check(&doc, offline),
        DocCmd::FreezeVersion { slug } => freeze_version(&doc, &slug),
        DocCmd::RemoveVersion { slug } => remove_version(&doc, &slug),
    }
}

fn link_check(doc: &Path, offline: bool) -> Result<(), DynError> {
    if !on_path("lychee") {
        return Err(
            "`lychee` is required for `doc link-check` (`cargo install lychee --locked`)".into(),
        );
    }
    let dist = doc.join("dist");
    if !dist.is_dir() {
        return Err(format!(
            "{} does not exist; run `cargo xtask doc build` first",
            dist.display()
        )
        .into());
    }
    let dist_path = dist.to_string_lossy().replace('\\', "/");
    let base = if dist_path.starts_with('/') {
        format!("file://{dist_path}")
    } else {
        format!("file:///{dist_path}")
    };
    let mut args = vec![
        "--no-progress".to_string(),
        "--root-dir".to_string(),
        dist.to_string_lossy().into_owned(),
        "--remap".to_string(),
        format!("{base}/tixel-sdk/?(.*) {base}/$1"),
        "--index-files".to_string(),
        "index.html".to_string(),
        "--include-fragments".to_string(),
        "--exclude".to_string(),
        "^https://tixel-co-ltd\\.github\\.io/tixel-sdk".to_string(),
        "--accept".to_string(),
        "200..=299,403,429".to_string(),
    ];
    for slug in version_slugs(doc)? {
        args.push("--exclude-path".to_string());
        args.push(format!("dist/(en/)?{}", slug.replace('.', "\\.")));
    }
    if offline {
        args.push("--offline".to_string());
    }
    args.push("dist/**/*.html".to_string());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    util::run("lychee", &args, doc)
}

fn npm_install(doc: &Path) -> Result<(), DynError> {
    if doc.join("package-lock.json").is_file() {
        npm(doc, &["ci"])
    } else {
        npm(doc, &["install"])
    }
}

fn npm(doc: &Path, args: &[&str]) -> Result<(), DynError> {
    if !succeeds(NPM[0], &[&NPM[1..], &["--version"]].concat(), doc).unwrap_or(false) {
        return Err("`npm` is required for `cargo xtask doc` (install Node.js)".into());
    }
    run_npm(args, doc)
}
