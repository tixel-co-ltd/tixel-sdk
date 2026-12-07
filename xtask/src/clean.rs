use std::path::Path;

use clap::Args;

use crate::util::{DynError, repo_root};

#[derive(Args)]
pub struct CleanArgs {
    #[arg(
        long,
        short = 'n',
        help = "List what would be removed without removing it"
    )]
    dry_run: bool,
    #[arg(long, help = "Also remove the fetched dependency trees (node_modules)")]
    deps: bool,
}

const OUTPUTS: &[&str] = &[
    "target",
    "doc/dist",
    "doc/.astro",
    "doc/.cache",
    "doc/env.d.ts",
    "doc/codes/rust/target",
    "doc/codes/csharp/bin",
    "doc/codes/csharp/obj",
    "bindings/ffi/target",
    "extras/tixel-rs-pattern-holo-wgpu/target",
    "extras/tixel-rs-emulator/target",
    "bindings/csharp/dist",
    "bindings/csharp/src/Tixel/bin",
    "bindings/csharp/src/Tixel/obj",
    "bindings/csharp/src/Tixel/runtimes",
    "bindings/csharp/src/Tixel.Core/bin",
    "bindings/csharp/src/Tixel.Core/obj",
    "bindings/csharp/src/Tixel.Core/runtimes",
    "bindings/csharp/src/Tixel.Pattern/bin",
    "bindings/csharp/src/Tixel.Pattern/obj",
    "bindings/csharp/src/Tixel.Pattern/runtimes",
    "bindings/csharp/src/Tixel.Pattern.Holo/bin",
    "bindings/csharp/src/Tixel.Pattern.Holo/obj",
    "bindings/csharp/src/Tixel.Pattern.Holo/runtimes",
    "bindings/csharp/src/Tixel.Modulation/bin",
    "bindings/csharp/src/Tixel.Modulation/obj",
    "bindings/csharp/src/Tixel.Modulation/runtimes",
    "bindings/csharp/tests/Tixel.Tests/bin",
    "bindings/csharp/tests/Tixel.Tests/obj",
    "bindings/csharp/tests/Tixel.Unity.Samples/bin",
    "bindings/csharp/tests/Tixel.Unity.Samples/obj",
    "bindings/csharp/tests/Tixel.Unity.Tests/bin",
    "bindings/csharp/tests/Tixel.Unity.Tests/obj",
    "bindings/unity/dist",
    "bindings/python/target",
    "bindings/python/.pytest_cache",
    "bindings/python/.mypy_cache",
];
const DEPS: &[&str] = &["doc/node_modules", "bindings/python/.venv"];

pub fn run(args: &CleanArgs) -> Result<(), DynError> {
    fn size(path: &Path) -> u64 {
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return 0;
        };
        if !meta.is_dir() {
            return meta.len();
        }
        std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| size(&entry.path()))
            .sum()
    }

    let root = repo_root();
    let deps = if args.deps { DEPS } else { &[] };
    let mut removed = 0usize;
    let mut freed = 0u64;
    for rel in OUTPUTS.iter().chain(deps) {
        let path = root.join(rel);
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        freed += size(&path);
        removed += 1;
        if args.dry_run {
            println!("would remove {rel}");
            continue;
        }
        if meta.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        }
        .map_err(|e| format!("removing {}: {e}", path.display()))?;
        println!("removed {rel}");
    }
    if removed == 0 {
        println!("nothing to clean");
    } else {
        let verb = if args.dry_run { "would free" } else { "freed" };
        println!("{verb} {:.1} MiB", freed as f64 / (1024.0 * 1024.0));
    }
    Ok(())
}
