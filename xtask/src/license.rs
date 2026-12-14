use std::path::Path;

use clap::Subcommand;

use crate::util::{DynError, cargo, publishable_crates, repo_root};

pub const THIRD_PARTY: &str = "THIRD-PARTY-LICENSES.md";

const PLACEHOLDER: &str = "# Third-party licenses\n\nThis notice was not generated for this build.\nRun `cargo xtask license generate`, or pass `--license` to `cargo xtask console stage`,\nto produce the real notices with cargo-about.\n";

#[derive(Subcommand)]
pub enum LicenseCmd {
    #[command(
        about = "Check that every crate bundles the root LICENSE and the dependency licenses pass cargo-deny"
    )]
    Check,
    #[command(
        about = "Check the dependencies for security advisories, duplicates and unknown sources"
    )]
    Audit,
    #[command(
        about = "Generate the third-party license notices of the console and the tools it bundles with cargo-about"
    )]
    Generate,
}

pub fn run(cmd: LicenseCmd) -> Result<(), DynError> {
    let root = repo_root();
    match cmd {
        LicenseCmd::Check => {
            let text = std::fs::read_to_string(root.join("LICENSE"))?;
            let mut broken = Vec::new();
            let crates = publishable_crates()?
                .into_iter()
                .map(|name| root.join("crates").join(name))
                .chain([
                    root.join("extras/tixel-rs-pattern-holo-wgpu"),
                    root.join("extras/tixel-rs-emulator"),
                ]);
            for dir in crates {
                let path = dir.join("LICENSE");
                match std::fs::read_to_string(&path) {
                    Ok(bundled) if bundled == text => {}
                    Ok(_) => {
                        broken.push(format!("{}: differs from the root LICENSE", path.display()))
                    }
                    Err(_) => broken.push(format!("{}: missing", path.display())),
                }
            }
            if !broken.is_empty() {
                return Err(format!(
                    "publishable crates must bundle the root LICENSE (`cargo package` cannot reach outside the crate directory):\n  {}",
                    broken.join("\n  ")
                )
                .into());
            }
            println!("bundled license text: ok");
            deny(&root, &["licenses"])
        }
        LicenseCmd::Audit => deny(&root, &["advisories", "bans", "sources"]),
        LicenseCmd::Generate => generate_console(true),
    }
}

const BINDING_WORKSPACES: &[(&str, &[&str])] = &[
    ("bindings/ffi/Cargo.toml", &[]),
    ("bindings/python/Cargo.toml", &[]),
    ("extras/tixel-rs-pattern-holo-wgpu/Cargo.toml", &[]),
    (
        "extras/tixel-rs-emulator/Cargo.toml",
        &["--exclude", "tixel-rs-emulator-examples"],
    ),
];

fn deny(root: &Path, checks: &[&str]) -> Result<(), DynError> {
    cargo(&[&["deny", "check"], checks].concat(), root)?;
    let config = root.join("deny.toml").display().to_string();
    for (manifest, scope) in BINDING_WORKSPACES {
        let manifest = root.join(manifest).display().to_string();
        let args = [
            &["deny", "--manifest-path", &manifest, "--workspace"],
            *scope,
            &["--config", &config, "check"],
            checks,
        ]
        .concat();
        cargo(&args, root)?;
    }
    Ok(())
}

pub fn generate_console(generate: bool) -> Result<(), DynError> {
    let root = repo_root();
    let out = root.join("console").join(THIRD_PARTY);
    if !generate {
        std::fs::write(&out, PLACEHOLDER)?;
        return Ok(());
    }
    let sections = [
        ("console/Cargo.toml", "Console dependencies"),
        ("simulator/Cargo.toml", "Simulator dependencies"),
        (
            "tools/firmware-updater/Cargo.toml",
            "Firmware updater dependencies",
        ),
    ];
    let mut combined = String::new();
    for (manifest, title) in sections {
        let part = root
            .join("console")
            .join("target")
            .join("third-party-part.md");
        about(&root, &root.join(manifest), &part)?;
        if !combined.is_empty() {
            combined.push_str(&format!("\n\n---\n\n# {title}\n\n"));
        }
        combined.push_str(&std::fs::read_to_string(&part)?);
        std::fs::remove_file(&part)?;
    }
    std::fs::write(&out, combined)?;
    println!("wrote {}", out.display());
    Ok(())
}

pub fn notice(
    root: &Path,
    manifest: &Path,
    out: &Path,
    generate: bool,
    placeholder: &str,
) -> Result<(), DynError> {
    if !generate {
        std::fs::write(out, placeholder)?;
        return Ok(());
    }
    about(root, manifest, out)
}

fn about(root: &Path, manifest: &Path, out: &Path) -> Result<(), DynError> {
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let config = root.join("about.toml").display().to_string();
    let manifest = manifest.display().to_string();
    let template = root.join("about.hbs").display().to_string();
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
