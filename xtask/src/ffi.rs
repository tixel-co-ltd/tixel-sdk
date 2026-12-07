use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use clap::Subcommand;

use crate::util::{DynError, cargo, repo_root};

const CSHARP_UNUSED_EXPORTS: &[&str] = &[
    "tixel_core_sampling_config_freq_4k",
    "tixel_core_sampling_config_freq_40k",
];

#[derive(Subcommand)]
pub enum FfiCmd {
    #[command(about = "Build the C ABI cdylibs")]
    Build {
        #[arg(long, help = "Build the dev profile instead of release")]
        debug: bool,
    },
    #[command(about = "Test the FFI workspace")]
    Test,
    #[command(about = "Clippy the FFI workspace")]
    Lint,
    #[command(about = "Rustfmt the FFI workspace")]
    Format {
        #[arg(long, help = "Rewrite the files instead of only checking them")]
        fix: bool,
    },
    #[command(about = "Compare the exported C ABI symbols with the C# DllImport declarations")]
    Drift,
}

pub fn ffi_dir(root: &Path) -> PathBuf {
    root.join("bindings").join("ffi")
}

pub fn build_release(root: &Path) -> Result<PathBuf, DynError> {
    let dir = ffi_dir(root);
    cargo(&["build", "--workspace", "--release"], &dir)?;
    Ok(dir.join("target").join("release"))
}

pub fn run_ffi(cmd: FfiCmd) -> Result<(), DynError> {
    let root = repo_root();
    let dir = ffi_dir(&root);
    match cmd {
        FfiCmd::Build { debug } => {
            let mut args = vec!["build", "--workspace"];
            if !debug {
                args.push("--release");
            }
            cargo(&args, &dir)
        }
        FfiCmd::Test => cargo(&["test", "--workspace"], &dir),
        FfiCmd::Lint => cargo(
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            &dir,
        ),
        FfiCmd::Format { fix } => {
            let mut args = vec!["fmt", "--all"];
            if !fix {
                args.extend(["--", "--check"]);
            }
            cargo(&args, &dir)
        }
        FfiCmd::Drift => drift(&root, &dir),
    }
}

fn drift(root: &Path, ffi: &Path) -> Result<(), DynError> {
    let exported = exported_symbols(ffi)?;
    let declared = declared_symbols(&root.join("bindings").join("csharp").join("src"))?;
    let mut problems = Vec::new();
    for (lib, declarations) in &declared {
        let Some(symbols) = exported.get(lib) else {
            problems.push(format!(
                "C# imports `{lib}`, which is not a cdylib in bindings/ffi"
            ));
            continue;
        };
        for symbol in declarations.difference(symbols) {
            problems.push(format!(
                "C# declares `{symbol}` in `{lib}`, which exports no such symbol"
            ));
        }
    }
    let empty = BTreeSet::new();
    for (lib, symbols) in &exported {
        let declarations = declared.get(lib).unwrap_or(&empty);
        for symbol in symbols.difference(declarations) {
            if !CSHARP_UNUSED_EXPORTS.contains(&symbol.as_str()) {
                problems.push(format!(
                    "`{lib}` exports `{symbol}`, which no C# binding declares"
                ));
            }
        }
    }
    if problems.is_empty() {
        let total: usize = exported.values().map(BTreeSet::len).sum();
        println!(
            "ffi drift: {total} exported symbols across {} cdylibs match the C# declarations",
            exported.len()
        );
        return Ok(());
    }
    for problem in &problems {
        eprintln!("{problem}");
    }
    Err(format!(
        "{} binding drift(s) between bindings/ffi and C#",
        problems.len()
    )
    .into())
}

fn exported_symbols(ffi: &Path) -> Result<BTreeMap<String, BTreeSet<String>>, DynError> {
    let crates = ffi_crates(ffi)?;
    let mut exporters = BTreeMap::new();
    for dir in &crates {
        for file in files_with_extension(&dir.join("src"), "rs")? {
            let text = std::fs::read_to_string(&file)?;
            for (name, body) in macro_definitions(&text) {
                if body.contains("no_mangle") {
                    let mut fixed = BTreeSet::new();
                    collect_plain_exports(body, &mut fixed);
                    exporters.insert(name, fixed);
                }
            }
        }
    }
    let mut exported = BTreeMap::new();
    for dir in &crates {
        let Some(lib) = cdylib_name(&dir.join("Cargo.toml"))? else {
            continue;
        };
        let mut symbols = BTreeSet::new();
        for file in files_with_extension(&dir.join("src"), "rs")? {
            let text = std::fs::read_to_string(&file)?;
            collect_plain_exports(&text, &mut symbols);
            collect_macro_exports(&text, &exporters, &mut symbols);
        }
        exported.insert(lib, symbols);
    }
    Ok(exported)
}

fn declared_symbols(csharp: &Path) -> Result<BTreeMap<String, BTreeSet<String>>, DynError> {
    if !csharp.is_dir() {
        return Err(format!("{} does not exist", csharp.display()).into());
    }
    let mut declared: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for file in files_with_extension(csharp, "cs")? {
        let text = std::fs::read_to_string(&file)?;
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let mut constants = BTreeMap::new();
        for (index, line) in lines.iter().enumerate() {
            if let Some((name, value)) = line
                .split("const string ")
                .nth(1)
                .and_then(|rest| rest.split_once('='))
                && let Some(literal) = value
                    .trim()
                    .trim_end_matches(';')
                    .trim()
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
            {
                constants.insert(name.trim().to_owned(), literal.to_owned());
                continue;
            }
            let Some(rest) = line.strip_prefix("[DllImport(") else {
                continue;
            };
            let lib_end = rest
                .find([',', ')'])
                .ok_or_else(|| format!("unterminated DllImport in {}", file.display()))?;
            let lib_expr = rest[..lib_end].trim();
            let lib = constants
                .get(lib_expr)
                .cloned()
                .unwrap_or_else(|| lib_expr.trim_matches('"').to_owned());
            let symbol = declared_name(&lines[index + 1..]).ok_or_else(|| {
                format!(
                    "cannot resolve the imported symbol at {}:{}",
                    file.display(),
                    index + 1
                )
            })?;
            declared.entry(lib).or_default().insert(symbol.to_owned());
        }
    }
    Ok(declared)
}

fn declared_name<'a>(lines: &[&'a str]) -> Option<&'a str> {
    let line = lines.iter().take(3).find(|line| !line.starts_with('['))?;
    let head = &line[..line.find('(')?];
    let start = head.rfind(|c: char| !is_ident_char(c)).map_or(0, |i| i + 1);
    (start < head.len()).then_some(&head[start..])
}

fn cdylib_name(manifest: &Path) -> Result<Option<String>, DynError> {
    let doc: toml_edit::DocumentMut = std::fs::read_to_string(manifest)?.parse()?;
    let Some(lib) = doc.get("lib") else {
        return Ok(None);
    };
    let is_cdylib = lib
        .get("crate-type")
        .and_then(toml_edit::Item::as_array)
        .is_some_and(|kinds| kinds.iter().any(|k| k.as_str() == Some("cdylib")));
    if !is_cdylib {
        return Ok(None);
    }
    lib.get("name")
        .and_then(toml_edit::Item::as_str)
        .map(|name| Some(name.to_owned()))
        .ok_or_else(|| format!("no [lib] name in {}", manifest.display()).into())
}

fn ffi_crates(ffi: &Path) -> Result<Vec<PathBuf>, DynError> {
    let mut dirs = Vec::new();
    for entry in std::fs::read_dir(ffi)? {
        let dir = entry?.path();
        if dir.join("Cargo.toml").is_file() {
            dirs.push(dir);
        }
    }
    dirs.sort();
    Ok(dirs)
}

fn files_with_extension(dir: &Path, ext: &str) -> Result<Vec<PathBuf>, DynError> {
    fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default();
            if path.is_dir() {
                if name != "bin" && name != "obj" && name != "target" {
                    walk(&path, ext, out)?;
                }
            } else if path.extension().is_some_and(|e| e == ext) {
                out.push(path);
            }
        }
        Ok(())
    }

    let mut files = Vec::new();
    if dir.is_dir() {
        walk(dir, ext, &mut files)?;
    }
    files.sort();
    Ok(files)
}

fn macro_definitions(text: &str) -> Vec<(String, &str)> {
    let key = "macro_rules!";
    let mut definitions = Vec::new();
    let mut from = 0;
    while let Some(offset) = text[from..].find(key) {
        let after = from + offset + key.len();
        let name_start = after + (text[after..].len() - text[after..].trim_start().len());
        let name_end = name_start
            + text[name_start..]
                .find(|c: char| !is_ident_char(c))
                .unwrap_or(0);
        let Some(brace) = text[name_end..].find('{').map(|i| name_end + i) else {
            break;
        };
        let end = matching(text, brace, b'{', b'}');
        if name_end > name_start {
            definitions.push((text[name_start..name_end].to_owned(), &text[brace..end]));
        }
        from = end;
    }
    definitions
}

fn collect_macro_exports(
    text: &str,
    exporters: &BTreeMap<String, BTreeSet<String>>,
    symbols: &mut BTreeSet<String>,
) {
    let mut from = 0;
    while let Some(offset) = text[from..].find("!(") {
        let bang = from + offset;
        from = bang + 2;
        let name_start = text[..bang]
            .rfind(|c: char| !is_ident_char(c))
            .map_or(0, |i| i + 1);
        let Some(fixed) = exporters.get(&text[name_start..bang]) else {
            continue;
        };
        symbols.extend(fixed.iter().cloned());
        let end = matching(text, bang + 1, b'(', b')');
        let mut rest = &text[bang + 2..end];
        while let Some(start) = rest.find("tixel_") {
            let preceded_by_ident = rest[..start].chars().next_back().is_some_and(is_ident_char);
            let symbol_end = start
                + rest[start..]
                    .find(|c: char| !is_ident_char(c))
                    .unwrap_or(rest.len() - start);
            if !preceded_by_ident && !rest[symbol_end..].starts_with("::") {
                symbols.insert(rest[start..symbol_end].to_owned());
            }
            rest = &rest[symbol_end..];
        }
        from = end;
    }
}

fn collect_plain_exports(text: &str, symbols: &mut BTreeSet<String>) {
    fn extern_fn_name(line: &str) -> Option<&str> {
        let rest = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub "))
            .unwrap_or(line);
        let rest = rest.strip_prefix("unsafe ").unwrap_or(rest);
        let rest = rest.strip_prefix("extern \"C\" fn ")?;
        let end = rest.find(|c: char| !is_ident_char(c)).unwrap_or(rest.len());
        (end > 0).then(|| &rest[..end])
    }

    let mut tagged = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("#[") {
            tagged |= line.contains("no_mangle");
            continue;
        }
        if tagged && let Some(name) = extern_fn_name(line) {
            symbols.insert(name.to_owned());
        }
        tagged = false;
    }
}

fn matching(text: &str, open: usize, opener: u8, closer: u8) -> usize {
    let mut depth = 0usize;
    for (index, byte) in text.as_bytes()[open..].iter().enumerate() {
        if *byte == opener {
            depth += 1;
        } else if *byte == closer {
            depth -= 1;
            if depth == 0 {
                return open + index;
            }
        }
    }
    text.len()
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
