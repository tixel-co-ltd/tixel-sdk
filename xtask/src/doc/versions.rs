use std::fs;
use std::path::{Path, PathBuf};

use super::{npm, npm_install};
use crate::util::{DynError, capture, on_path, repo_root, run};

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

pub(super) fn freeze_version(doc: &Path, slug: &str) -> Result<(), DynError> {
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

pub(super) fn remove_version(doc: &Path, slug: &str) -> Result<(), DynError> {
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

pub(super) fn version_slugs(doc: &Path) -> Result<Vec<String>, DynError> {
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

pub(super) fn verify_frozen_versions(doc: &Path) -> Result<(), DynError> {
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
