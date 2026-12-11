use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use clap::Subcommand;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

use crate::py::{develop, pip_install, venv_for, venv_python};
use crate::util::{DynError, capture, repo_root, run, succeeds};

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

pub fn run_doc(cmd: DocCmd) -> Result<(), DynError> {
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
    run("lychee", &args, doc)
}

pub(crate) fn freeze_release_series() -> Result<(), DynError> {
    let doc = repo_root().join("doc");
    let version = crate::util::workspace_version()?;
    let (series, _) = version
        .rsplit_once('.')
        .ok_or(format!("`{version}` is not a MAJOR.MINOR.PATCH version"))?;
    let slug = format!("{series}.x");
    if version_slugs(&doc)?.contains(&slug) {
        println!(
            "doc: {slug} is already frozen; run `cargo xtask doc remove-version {slug}` first to re-snapshot it"
        );
        return Ok(());
    }
    freeze_version(&doc, &slug)?;
    println!();
    println!("Next (do these manually after reviewing the diff):");
    println!("  git add doc/");
    Ok(())
}

fn freeze_version(doc: &Path, slug: &str) -> Result<(), DynError> {
    if !on_path("node") {
        return Err("`node` is required for `doc freeze-version`".into());
    }
    if !version_slugs(doc)?.iter().any(|s| s == slug) {
        declare_version(doc, slug)?;
    }
    let docs = doc.join("src/content/docs");
    for path in remove_dirs_named(&docs, &[slug.to_string()])? {
        println!("doc: removed stale snapshot {}", path.display());
    }
    npm_install(doc)?;
    npm(doc, &["run", "build"])?;
    if !docs.join(slug).is_dir() {
        return Err(format!(
            "`astro build` did not generate src/content/docs/{slug}/; starlight-versions \
             generates one version per build, so build again if another version was pending"
        )
        .into());
    }
    run("node", &["scripts/freeze-version-codes.mjs", slug], doc)?;
    let others: Vec<String> = version_slugs(doc)?
        .into_iter()
        .filter(|s| s != slug)
        .collect();
    let mut roots = vec![docs.join(slug)];
    for entry in fs::read_dir(&docs)? {
        let nested = entry?.path().join(slug);
        if nested.is_dir() {
            roots.push(nested);
        }
    }
    for root in &roots {
        for path in remove_dirs_named(root, &others)? {
            println!("doc: removed nested snapshot {}", path.display());
        }
    }
    edit_gitignore(doc, |lines| {
        for line in [
            format!("!src/content/versions/{slug}.json"),
            format!("!src/content/docs/{slug}/"),
            format!("!src/content/docs/*/{slug}/"),
        ] {
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
    })
}

fn declare_version(doc: &Path, slug: &str) -> Result<(), DynError> {
    let path = doc.join("astro.config.mjs");
    let text = fs::read_to_string(&path)?;
    let (open, close) = versions_array(&text)?;
    let inner = text[open + 1..close].trim();
    let entry = if inner.is_empty() {
        format!("{{ slug: \"{slug}\" }}")
    } else {
        format!("{{ slug: \"{slug}\" }}, {inner}")
    };
    fs::write(
        &path,
        format!("{}{entry}{}", &text[..=open], &text[close..]),
    )?;
    println!("doc: declared version {slug} in {}", path.display());
    run("node", &["scripts/version-config.mjs", slug], doc)
}

fn remove_version(doc: &Path, slug: &str) -> Result<(), DynError> {
    let slugs = version_slugs(doc)?;
    if !slugs.iter().any(|s| s == slug) {
        return Err(format!("version {slug} is not declared in astro.config.mjs").into());
    }
    let path = doc.join("astro.config.mjs");
    let text = fs::read_to_string(&path)?;
    let (open, close) = versions_array(&text)?;
    let kept: Vec<String> = slugs
        .iter()
        .filter(|s| *s != slug)
        .map(|s| format!("{{ slug: \"{s}\" }}"))
        .collect();
    fs::write(
        &path,
        format!("{}{}{}", &text[..=open], kept.join(", "), &text[close..]),
    )?;
    println!("doc: undeclared version {slug} in {}", path.display());
    let mut removed = remove_dirs_named(&doc.join("src/content/docs"), &[slug.to_string()])?;
    let config = doc
        .join("src/content/versions")
        .join(format!("{slug}.json"));
    if config.is_file() {
        fs::remove_file(&config)?;
        removed.push(config);
    }
    for path in &removed {
        println!("doc: removed {}", path.display());
    }
    edit_gitignore(doc, |lines| {
        let doomed = [
            format!("!src/content/versions/{slug}.json"),
            format!("!src/content/docs/{slug}/"),
            format!("!src/content/docs/*/{slug}/"),
        ];
        lines.retain(|l| !doomed.contains(l));
    })
}

const VERSIONS_DECL: &str = "const versions = [";

fn versions_array(text: &str) -> Result<(usize, usize), DynError> {
    let open = text
        .find(VERSIONS_DECL)
        .ok_or(format!("`{VERSIONS_DECL}` not found in astro.config.mjs"))?
        + VERSIONS_DECL.len()
        - 1;
    let close = open
        + text[open..]
            .find(']')
            .ok_or("unterminated `versions` array in astro.config.mjs")?;
    Ok((open, close))
}

fn version_slugs(doc: &Path) -> Result<Vec<String>, DynError> {
    let text = fs::read_to_string(doc.join("astro.config.mjs"))?;
    let (open, close) = versions_array(&text)?;
    Ok(text[open + 1..close]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect())
}

fn edit_gitignore(doc: &Path, edit: impl FnOnce(&mut Vec<String>)) -> Result<(), DynError> {
    let path = doc.join(".gitignore");
    let text = fs::read_to_string(&path)?;
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    edit(&mut lines);
    let new_text = lines.join("\n") + "\n";
    if new_text != text {
        fs::write(&path, new_text)?;
        println!("doc: updated {}", path.display());
    }
    Ok(())
}

fn remove_dirs_named(dir: &Path, names: &[String]) -> Result<Vec<PathBuf>, DynError> {
    let mut removed = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(removed);
    };
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        if names.iter().any(|n| entry.file_name() == n.as_str()) {
            fs::remove_dir_all(&path)?;
            removed.push(path);
        } else {
            removed.extend(remove_dirs_named(&path, names)?);
        }
    }
    Ok(removed)
}

fn verify_frozen_versions(doc: &Path) -> Result<(), DynError> {
    let slugs = version_slugs(doc)?;
    if slugs.is_empty() || !on_path("git") {
        return Ok(());
    }
    let missing: Vec<String> = slugs
        .iter()
        .map(|slug| format!("src/content/versions/{slug}.json"))
        .filter(|rel| capture("git", &["ls-files", "--error-unmatch", rel], doc).is_err())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "declared version(s) have no committed config file:\n  {}\n\
             run `cargo xtask doc freeze-version <slug>` and commit the file.",
            missing.join("\n  ")
        )
        .into());
    }
    let tracked = capture("git", &["ls-files", "src/content/docs"], doc)?;
    let mut unfrozen = Vec::new();
    let mut nested = Vec::new();
    for rel in tracked.lines() {
        if !matches!(
            Path::new(rel).extension().and_then(|e| e.to_str()),
            Some("md" | "mdx")
        ) || !doc.join(rel).is_file()
        {
            continue;
        }
        let hits = rel
            .split('/')
            .filter(|seg| slugs.iter().any(|s| s == seg))
            .count();
        if hits > 1 {
            nested.push(rel.to_owned());
        } else if hits == 1 {
            let text = fs::read_to_string(doc.join(rel))?;
            if (text.contains("@codes/") && text.contains("?raw")) || text.contains("excerpt(") {
                unfrozen.push(rel.to_owned());
            }
        }
    }
    if !unfrozen.is_empty() {
        return Err(format!(
            "committed version snapshot(s) still depend on live `@codes` sources:\n  {}\n\
             run `cargo xtask doc freeze-version <slug>` for each affected version, then re-commit.",
            unfrozen.join("\n  ")
        )
        .into());
    }
    if !nested.is_empty() {
        return Err(format!(
            "committed page(s) sit under two version directories:\n  {}\n\
             run `cargo xtask doc freeze-version <slug>` for the new version (it prunes them), then re-commit.",
            nested.join("\n  ")
        )
        .into());
    }
    Ok(())
}

fn build_samples(samples: &Path) -> Result<(), DynError> {
    sync_examples(samples, false)?;
    run("cargo", &["build", "--examples"], samples)
}

fn build_csharp_samples(doc: &Path) -> Result<(), DynError> {
    if !on_path("dotnet") {
        return Err("`dotnet` is required for the C# doc samples (install the .NET SDK)".into());
    }
    run(
        "dotnet",
        &[
            "build",
            "codes/csharp/Tixel.DocSamples.csproj",
            "-c",
            "Release",
        ],
        doc,
    )
}

const PYTHON_LONG_RUNNING: &[&str] = &[
    "tutorial/moving-focus-software.py",
    "tutorial/moving-focus-stm.py",
    "tutorial/single-device.py",
];

const PYTHON_EXPECT_ERROR: &[&str] = &["tutorial/silencer.py"];

fn run_python_samples(doc: &Path) -> Result<(), DynError> {
    let bindings = repo_root().join("bindings").join("python");
    let venv = venv_for(&bindings, None)?;
    develop(&bindings, &venv, false)?;
    pip_install(&bindings, &venv, &["numpy", "polars"])?;

    let py_codes = doc.join("codes").join("python");
    let runner = py_codes.join("scripts").join("run_sample.py");
    let examples_dir = py_codes.join("examples");
    let mut rels = Vec::new();
    sources(&examples_dir, &examples_dir, "py", &mut rels)?;
    rels.sort();

    let python = venv_python(&venv);
    let mut failures = Vec::new();
    for rel in &rels {
        let script = examples_dir.join(rel);
        let expect_error = PYTHON_EXPECT_ERROR.contains(&rel.as_str());
        let long_running = PYTHON_LONG_RUNNING.contains(&rel.as_str());
        let limit = if long_running {
            Duration::from_secs(8)
        } else {
            Duration::from_secs(60)
        };
        let mut child = Command::new(&python)
            .arg("-B")
            .arg(&runner)
            .arg(&script)
            .current_dir(&py_codes)
            .spawn()?;
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break Some(status);
            }
            if start.elapsed() >= limit {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            sleep(Duration::from_millis(100));
        };
        let reason = match status {
            Some(status) if long_running => {
                (!status.success()).then(|| format!("exited early with {status}"))
            }
            Some(status) => (status.success() == expect_error).then(|| {
                let want = if expect_error { "non-zero" } else { "success" };
                format!("expected {want}, got {status}")
            }),
            None if long_running => None,
            None => Some(format!("timed out after {}s", limit.as_secs())),
        };
        match reason {
            Some(reason) => {
                println!("doc: python sample FAILED: {rel} ({reason})");
                failures.push(format!("  {rel} ({reason})"));
            }
            None => println!("doc: python sample ok: {rel}"),
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "{} python sample(s) failed:\n{}",
            failures.len(),
            failures.join("\n")
        )
        .into());
    }
    Ok(())
}

fn sources(
    dir: &Path,
    base: &Path,
    extension: &str,
    out: &mut Vec<String>,
) -> Result<(), DynError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "__pycache__") {
                sources(&path, base, extension, out)?;
            }
        } else if path.extension().is_some_and(|e| e == extension) {
            let rel = path.strip_prefix(base)?;
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

fn sync_examples(samples: &Path, check: bool) -> Result<(), DynError> {
    let examples_dir = samples.join("examples");
    let mut rels = Vec::new();
    sources(&examples_dir, &examples_dir, "rs", &mut rels)?;
    rels.sort();

    let manifest_path = samples.join("Cargo.toml");
    let text = fs::read_to_string(&manifest_path)?;
    let mut manifest = text.parse::<DocumentMut>()?;

    let mut tables = ArrayOfTables::new();
    for rel in &rels {
        let name = rel
            .strip_suffix(".rs")
            .unwrap_or(rel)
            .replace(['/', '-'], "_");
        let mut t = Table::new();
        t.decor_mut().set_prefix("\n");
        t["name"] = value(name);
        t["path"] = value(format!("examples/{rel}"));
        tables.push(t);
    }
    manifest["example"] = Item::ArrayOfTables(tables);

    let new_text = manifest.to_string();
    if new_text == text {
        return Ok(());
    }
    if check {
        return Err(format!(
            "example list in {} is out of sync with the filesystem; run `cargo xtask doc samples`",
            manifest_path.display()
        )
        .into());
    }
    fs::write(&manifest_path, new_text)?;
    println!(
        "doc: synced {} example entries in {}",
        rels.len(),
        manifest_path.display()
    );
    Ok(())
}

fn on_path(program: &str) -> bool {
    succeeds(program, &["--version"], Path::new(".")).unwrap_or(false)
}

pub(crate) const NPM: &[&str] = if cfg!(windows) {
    &["cmd", "/C", "npm"]
} else {
    &["npm"]
};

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
    run(NPM[0], &[&NPM[1..], args].concat(), doc)
}
