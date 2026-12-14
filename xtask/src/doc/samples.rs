use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

use crate::py::{develop, pip_install, venv_for, venv_python};
use crate::util::{DynError, on_path, repo_root, run};

pub(super) fn build_samples(samples: &Path) -> Result<(), DynError> {
    sync_examples(samples, false)?;
    run("cargo", &["build", "--examples"], samples)
}

pub(super) fn build_csharp_samples(doc: &Path) -> Result<(), DynError> {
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

pub(super) fn run_python_samples(doc: &Path) -> Result<(), DynError> {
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

pub(super) fn sync_examples(samples: &Path, check: bool) -> Result<(), DynError> {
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
