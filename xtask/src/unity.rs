use std::path::{Path, PathBuf};

use clap::Subcommand;

use crate::cs::{BindingPkg, PACKAGES, RIDS, host_rid, native_file, write_notice};
use crate::doc::NPM;
use crate::ffi::build_release;
use crate::license::THIRD_PARTY;
use crate::util::{DynError, capture, repo_root, run, workspace_version};

const PKG_PREFIX: &str = "com.tixel.tixel-sdk";

const CLIENT_SAMPLE: &str = "Samples~/FocusSine";

const DOC_FILES: &[&str] = &["README.md", "LICENSE.md", THIRD_PARTY];

#[derive(Subcommand)]
pub enum UnityCmd {
    #[command(about = "Stage the C# sources and the host-RID native libs into the UPM packages")]
    Build {
        #[arg(
            long,
            help = "Also print a `Packages/manifest.json` snippet for the staged packages"
        )]
        manifest: bool,
    },
    #[command(about = "Pack the UPM packages into `bindings/unity/dist/` and verify the tarballs")]
    Pack {
        #[arg(
            long,
            help = "Directory holding the per-RID native libraries (`<dir>/<rid>/`); the host RID only if omitted"
        )]
        native_dir: Option<PathBuf>,
        #[arg(short, long, help = "Directory to write the `.tgz` files to")]
        out: Option<PathBuf>,
        #[arg(
            long,
            help = "Generate the third-party license notices with cargo-about (slow; use it for release artifacts)"
        )]
        license: bool,
    },
    #[command(
        about = "Run the Unity-frame C# tests against the Unity Editor's UnityEngine assemblies"
    )]
    Test {
        #[arg(long, help = "Path to the Unity Editor root")]
        unity_editor: Option<PathBuf>,
    },
}

pub fn run_unity(cmd: UnityCmd) -> Result<(), DynError> {
    let root = repo_root();
    let unity_dir = root.join("bindings").join("unity");
    match cmd {
        UnityCmd::Build { manifest } => {
            let native = build_release(&root)?;
            let rid = host_rid()?;
            for pkg in PACKAGES {
                let pkg_dir = unity_dir.join(pkg.unity_id);
                stage_package(&root, pkg, &pkg_dir, false)?;
                stage_native(&native, rid, pkg, &pkg_dir)?;
            }
            println!(
                "unity build: assembled {} packages under {}",
                PACKAGES.len(),
                unity_dir.display()
            );
            if manifest {
                println!(
                    "\n// add these to your Unity project's Packages/manifest.json \"dependencies\":"
                );
                for pkg in PACKAGES {
                    let path = unity_dir.join(pkg.unity_id);
                    println!("  \"{}\": \"file:{}\",", pkg.unity_id, path.display());
                }
            }
            Ok(())
        }
        UnityCmd::Pack {
            native_dir,
            out,
            license,
        } => pack(&root, &unity_dir, native_dir.as_deref(), out, license),
        UnityCmd::Test { unity_editor } => {
            let editor = unity_editor
                .or_else(|| std::env::var_os("TIXEL_UNITY_EDITOR").map(PathBuf::from))
                .or_else(|| std::env::var_os("UNITY_EDITOR").map(PathBuf::from))
                .ok_or(
                    "Unity Editor path required: pass --unity-editor <editor-root> or set TIXEL_UNITY_EDITOR",
                )?;
            let managed = [
                editor.join("Data").join("Managed").join("UnityEngine"),
                editor.join("Contents").join("Managed").join("UnityEngine"),
                editor.clone(),
            ]
            .into_iter()
            .find(|candidate| candidate.join("UnityEngine.CoreModule.dll").is_file())
            .ok_or_else(|| {
                format!(
                    "UnityEngine.CoreModule.dll not found under {}",
                    editor.display()
                )
            })?;
            let native = build_release(&root)?;
            let proj = root
                .join("bindings")
                .join("csharp")
                .join("tests")
                .join("Tixel.Unity.Tests");
            run(
                "dotnet",
                &[
                    "test",
                    "Tixel.Unity.Tests.csproj",
                    "-c",
                    "Debug",
                    &format!("-p:UnityManagedDir={}", managed.display()),
                    &format!("-p:NativeDir={}", native.display()),
                ],
                &proj,
            )
        }
    }
}

fn pack(
    root: &Path,
    unity_dir: &Path,
    native_dir: Option<&Path>,
    out: Option<PathBuf>,
    license: bool,
) -> Result<(), DynError> {
    let version = workspace_version()?;
    for pkg in PACKAGES {
        let path = unity_dir.join(pkg.unity_id).join("package.json");
        let text = std::fs::read_to_string(&path)?;
        let prefix = format!("\"{PKG_PREFIX}");
        for line in text.lines().map(str::trim_start) {
            let pinned = if let Some(value) = line.strip_prefix("\"version\":") {
                value
            } else if line.starts_with(&prefix) {
                line.split_once(':').map_or("", |(_, value)| value)
            } else {
                continue;
            };
            let pinned = pinned.trim().trim_end_matches(',').trim_matches('"');
            if pinned != version {
                return Err(format!(
                    "{}: `{line}` does not match the workspace version {version}",
                    path.display()
                )
                .into());
            }
        }
    }
    let rids: Vec<(&str, PathBuf)> = match native_dir {
        Some(dir) => {
            let missing: Vec<&str> = RIDS
                .iter()
                .copied()
                .filter(|rid| !dir.join(rid).is_dir())
                .collect();
            if !missing.is_empty() {
                return Err(format!(
                    "native dir {} is missing rid(s): {}",
                    dir.display(),
                    missing.join(", ")
                )
                .into());
            }
            RIDS.iter().map(|rid| (*rid, dir.join(rid))).collect()
        }
        None => vec![(host_rid()?, build_release(root)?)],
    };
    let out = out.unwrap_or_else(|| unity_dir.join("dist"));
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    std::fs::create_dir_all(&out)?;
    for pkg in PACKAGES {
        let pkg_dir = unity_dir.join(pkg.unity_id);
        stage_package(root, pkg, &pkg_dir, license)?;
        for (rid, native) in &rids {
            stage_native(native, rid, pkg, &pkg_dir)?;
        }
        let dest = out.to_string_lossy();
        run(
            NPM[0],
            &[
                &NPM[1..],
                &["pack", "--silent", "--pack-destination", &dest],
            ]
            .concat(),
            &pkg_dir,
        )?;
        let tarball = out.join(format!("{}-{version}.tgz", pkg.unity_id));
        verify_tarball(&tarball, pkg, &rids)?;
    }
    println!(
        "unity pack: wrote {} tarballs ({}) to {}",
        PACKAGES.len(),
        rids.iter()
            .map(|(rid, _)| *rid)
            .collect::<Vec<_>>()
            .join(", "),
        out.display()
    );
    Ok(())
}

fn verify_tarball(
    tarball: &Path,
    pkg: &BindingPkg,
    rids: &[(&str, PathBuf)],
) -> Result<(), DynError> {
    let listing = capture(
        "tar",
        &["-tzf", &tarball.to_string_lossy()],
        tarball.parent().unwrap_or(Path::new(".")),
    )?;
    let mut entries = Vec::new();
    for path in listing.lines() {
        let rel = path
            .strip_prefix("package/")
            .ok_or_else(|| format!("{}: entry outside package/ root: {path}", tarball.display()))?;
        entries.push(rel.to_owned());
    }
    let has = |name: &str| entries.iter().any(|e| e == name);
    let mut required = vec![
        "package.json".to_owned(),
        "package.json.meta".to_owned(),
        format!("{}.asmdef", pkg.assembly),
        format!("{}.asmdef.meta", pkg.assembly),
        "csc.rsp".to_owned(),
        "csc.rsp.meta".to_owned(),
        "README.md".to_owned(),
        "LICENSE.md".to_owned(),
        THIRD_PARTY.to_owned(),
    ];
    for (rid, _) in rids {
        let file = native_file(rid, pkg.lib);
        required.push(format!("Plugins/{rid}/{file}"));
        required.push(format!("Plugins/{rid}/{file}.meta"));
    }
    if let Some(name) = required.iter().find(|name| !has(name)) {
        return Err(format!("{}: missing {name}", tarball.display()).into());
    }
    let sources: Vec<&String> = entries
        .iter()
        .filter(|e| !e.starts_with("Samples~/") && e.ends_with(".cs"))
        .collect();
    if sources.is_empty() {
        return Err(format!("{}: no .cs sources", tarball.display()).into());
    }
    if let Some(src) = sources.iter().find(|src| !has(&format!("{src}.meta"))) {
        return Err(format!("{}: {src} has no .meta", tarball.display()).into());
    }
    let sample = entries.iter().any(|e| e.starts_with(CLIENT_SAMPLE));
    if (pkg.unity_id == PKG_PREFIX) != sample {
        return Err(format!(
            "{}: {CLIENT_SAMPLE} must ship only in {PKG_PREFIX}",
            tarball.display()
        )
        .into());
    }
    Ok(())
}

fn stage_package(
    root: &Path,
    pkg: &BindingPkg,
    pkg_dir: &Path,
    license: bool,
) -> Result<(), DynError> {
    let asmdef = format!("{}.asmdef", pkg.assembly);
    for required in ["package.json", asmdef.as_str(), "csc.rsp", "README.md"] {
        if !pkg_dir.join(required).is_file() {
            return Err(format!(
                "missing committed package file for {}: {required}",
                pkg.unity_id
            )
            .into());
        }
    }
    for entry in std::fs::read_dir(pkg_dir)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if path.is_file() && (name.ends_with(".cs") || name.ends_with(".meta")) {
            std::fs::remove_file(&path)?;
        }
    }
    let plugins = pkg_dir.join("Plugins");
    if plugins.exists() {
        std::fs::remove_dir_all(&plugins)?;
    }

    std::fs::copy(root.join("LICENSE"), pkg_dir.join("LICENSE.md"))?;
    write_notice(root, pkg, &pkg_dir.join(THIRD_PARTY), license)?;

    let src_dir = root
        .join("bindings")
        .join("csharp")
        .join("src")
        .join(pkg.assembly);
    for entry in std::fs::read_dir(&src_dir)? {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "cs") {
            continue;
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        std::fs::copy(&path, pkg_dir.join(&name))?;
        write_meta(
            &pkg_dir.join(format!("{name}.meta")),
            &format!(
                "fileFormatVersion: 2\nguid: {}\nMonoImporter:\n  externalObjects: {{}}\n  serializedVersion: 2\n  defaultReferences: []\n  executionOrder: 0\n  icon: {{instanceID: 0}}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n",
                guid_for(pkg.unity_id, &name)
            ),
        )?;
    }
    write_meta(
        &pkg_dir.join(format!("{asmdef}.meta")),
        &format!(
            "fileFormatVersion: 2\nguid: {}\nAssemblyDefinitionImporter:\n  externalObjects: {{}}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n",
            guid_for(pkg.unity_id, &asmdef)
        ),
    )?;
    write_meta(
        &pkg_dir.join("csc.rsp.meta"),
        &default_meta(&guid_for(pkg.unity_id, "csc.rsp")),
    )?;
    write_meta(
        &pkg_dir.join("package.json.meta"),
        &format!(
            "fileFormatVersion: 2\nguid: {}\nPackageManifestImporter:\n  externalObjects: {{}}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n",
            guid_for(pkg.unity_id, "package.json")
        ),
    )?;
    for doc in DOC_FILES {
        write_meta(
            &pkg_dir.join(format!("{doc}.meta")),
            &default_meta(&guid_for(pkg.unity_id, doc)),
        )?;
    }
    Ok(())
}

fn stage_native(
    native: &Path,
    rid: &str,
    pkg: &BindingPkg,
    pkg_dir: &Path,
) -> Result<(), DynError> {
    let file = native_file(rid, pkg.lib);
    let src = native.join(&file);
    if !src.is_file() {
        return Err(format!("native lib not found: {}", src.display()).into());
    }
    let plugins = pkg_dir.join("Plugins");
    let rid_dir = plugins.join(rid);
    std::fs::create_dir_all(&rid_dir)?;
    std::fs::copy(&src, rid_dir.join(&file))?;

    write_meta(
        &pkg_dir.join("Plugins.meta"),
        &folder_meta(&guid_for(pkg.unity_id, "Plugins")),
    )?;
    write_meta(
        &plugins.join(format!("{rid}.meta")),
        &folder_meta(&guid_for(pkg.unity_id, &format!("Plugins/{rid}"))),
    )?;
    let guid = guid_for(pkg.unity_id, &format!("Plugins/{rid}/{file}"));
    let (cpu, os, standalone) = match rid {
        "win-x64" => ("x86_64", "Windows", "Win64"),
        "osx-arm64" => ("ARM64", "OSX", "OSXUniversal"),
        _ => ("x86_64", "Linux", "Linux64"),
    };
    write_meta(
        &rid_dir.join(format!("{file}.meta")),
        &format!(
            r"fileFormatVersion: 2
guid: {guid}
PluginImporter:
  externalObjects: {{}}
  serializedVersion: 2
  iconMap: {{}}
  executionOrder: {{}}
  defineConstraints: []
  isPreloaded: 0
  isOverridable: 0
  isExplicitlyReferenced: 0
  validateReferences: 1
  platformData:
  - first:
      Any:
    second:
      enabled: 0
      settings: {{}}
  - first:
      Editor: Editor
    second:
      enabled: 1
      settings:
        CPU: {cpu}
        DefaultValueInitialized: true
        OS: {os}
  - first:
      Standalone: {standalone}
    second:
      enabled: 1
      settings:
        CPU: {cpu}
  userData:
  assetBundleName:
  assetBundleVariant:
"
        ),
    )
}

fn write_meta(path: &Path, content: &str) -> Result<(), DynError> {
    std::fs::write(path, content).map_err(|e| format!("writing {}: {e}", path.display()).into())
}

fn guid_for(pkg_id: &str, rel: &str) -> String {
    let input = format!("{pkg_id}/{rel}");
    let a = fnv1a(input.as_bytes(), 0xcbf2_9ce4_8422_2325);
    let b = fnv1a(input.as_bytes(), 0x8422_2325_cbf2_9ce4);
    format!("{a:016x}{b:016x}")
}

fn fnv1a(bytes: &[u8], mut hash: u64) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn default_meta(guid: &str) -> String {
    format!(
        "fileFormatVersion: 2\nguid: {guid}\nDefaultImporter:\n  externalObjects: {{}}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n"
    )
}

fn folder_meta(guid: &str) -> String {
    format!(
        "fileFormatVersion: 2\nguid: {guid}\nfolderAsset: yes\nDefaultImporter:\n  externalObjects: {{}}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n"
    )
}
