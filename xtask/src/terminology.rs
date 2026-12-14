use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::util::{DynError, cargo, repo_root};

const API_CRATES: &[&str] = &[
    "tixel-rs",
    "tixel-rs-core",
    "tixel-rs-pattern",
    "tixel-rs-pattern-holo",
    "tixel-rs-modulation",
];

const ANY_CASE_WORDS: &[&str] = &[
    "gateway",
    "gateways",
    "mcu",
    "mcus",
    "lane",
    "lanes",
    "unit",
    "units",
    "tile",
    "tiles",
    "stm32",
    "stm32f427",
    "rp2040",
    "rp2350",
    "rp2354a",
    "ksz",
    "ksz9563",
    "core1",
    "pio",
    "uart",
    "cobs",
    "relay",
    "realign",
    "enumerate",
    "enumeration",
];

const CAPITALIZED_WORDS: &[&str] = &["Array", "Arrays", "Block", "Blocks"];

const SCREAMING_WORDS: &[&str] = &["ARRAY", "ARRAYS", "BLOCK", "BLOCKS"];

const DENIED_TOKENS: &[&str] = &["sync_u", "wave_count", "WaveCount", "block_id", "array_id"];

const JAPANESE_WORDS: &[&str] = &[
    "ゲートウェイ",
    "アレイモジュール",
    "タイル",
    "ブロック",
    "レーン",
    "ユニット",
];

const EXEMPT_PHRASES: &[&str] = &[
    "Tixel Unit",
    "Tixel Units",
    "phased array",
    "Phased array",
    "unit vector",
    "unit quaternion",
    "Unit<",
    "Unit <",
    "ArrayChunks",
    "array_chunks",
    "Enumerate",
    "Amplitude units",
    "amplitude unit",
    "in units where",
    "/units/",
    "[Units](",
    "fn enumerate",
    "フェーズドアレイ",
    "UnitQuaternion",
    "UnitVector3",
    "enumerate(",
    "units::",
    "::units",
    "map_lanes",
    "ArrayStorage",
    "ToArray",
    "MathBlock",
    "UnitX",
    "UnitY",
    "UnitZ",
    "HoloUnits",
    "Tixel.Units",
    "tixel.units",
];

struct Allow {
    token: &'static str,
    path: &'static str,
    reason: &'static str,
}

const ALLOW: &[Allow] = &[
    Allow {
        token: "units",
        path: "/units/",
        reason: "the physical units module (mm, deg) means units of measure",
    },
    Allow {
        token: "*",
        path: "api/basics/units.mdx",
        reason: "the page of the physical units module",
    },
    Allow {
        token: "units",
        path: "index.html",
        reason: "module lists name the physical units module",
    },
    Allow {
        token: "block_id",
        path: "crates/tixel-rs/src/error.rs",
        reason: "FociBlockIdOutOfRange is hidden and only reachable through the hidden ConfigFociTransducers",
    },
    Allow {
        token: "*",
        path: "struct.Quaternion.html",
        reason: "nalgebra's own docs inlined for the re-exported type",
    },
    Allow {
        token: "units",
        path: "console/src/panel/firmware/mod.rs",
        reason: "serde alias that reads settings saved by console 0.0.1",
    },
];

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Hit {
    location: String,
    token: String,
}

pub fn run() -> Result<(), DynError> {
    let root = repo_root();
    let mut hits = BTreeSet::new();
    scan_api(&root, &mut hits)?;
    scan_documents(&root, &mut hits)?;
    scan_messages(&root, &mut hits)?;
    scan_cli_help(&root, &mut hits)?;
    for hit in &hits {
        println!("{}: {}", hit.location, hit.token);
    }
    if hits.is_empty() {
        println!("No developer vocabulary found on the public surface.");
        Ok(())
    } else {
        Err(format!("{} developer term(s) on the public surface", hits.len()).into())
    }
}

fn scan_api(root: &Path, hits: &mut BTreeSet<Hit>) -> Result<(), DynError> {
    let mut args = vec!["doc", "--no-deps"];
    for krate in API_CRATES {
        args.extend(["-p", krate]);
    }
    cargo(&args, root)?;
    let doc = root.join("target").join("doc");
    for krate in API_CRATES {
        let dir = doc.join(krate.replace('-', "_"));
        for file in walk(&dir)? {
            if file.extension().is_some_and(|e| e == "html") {
                let text = html_text(&fs::read_to_string(&file)?);
                let location = file
                    .strip_prefix(&doc)
                    .unwrap_or(&file)
                    .display()
                    .to_string();
                check_text(&location, &text, hits);
            }
        }
    }
    Ok(())
}

fn scan_documents(root: &Path, hits: &mut BTreeSet<Hit>) -> Result<(), DynError> {
    let mut files = Vec::new();
    for file in tracked(root, "doc/src/content/docs")? {
        let versioned = file.components().any(|c| c.as_os_str() == "0.0.x");
        let markdown = file.extension().is_some_and(|e| e == "md" || e == "mdx");
        if markdown && !versioned {
            files.push(file);
        }
    }
    files.extend(tracked(root, "doc/codes")?);
    files.extend(tracked(root, "examples/src")?);
    files.push(root.join("README.md"));
    for krate in API_CRATES {
        files.push(root.join("crates").join(krate).join("README.md"));
    }
    for file in files {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        let location = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        for (n, line) in content.lines().enumerate() {
            check_text(&format!("{location}:{}", n + 1), line, hits);
        }
    }
    Ok(())
}

fn scan_messages(root: &Path, hits: &mut BTreeSet<Hit>) -> Result<(), DynError> {
    const TRIGGERS: &[&str] = &[
        "#[error(", "info!(", "warn!(", "error!(", "panic!(", "bail!(", "anyhow!(", "write!(",
        "reason:",
    ];
    for krate in API_CRATES {
        for file in tracked(root, &format!("crates/{krate}/src"))? {
            if file.parent().is_some_and(|p| p.ends_with("instruction"))
                && !file.ends_with("mod.rs")
            {
                continue;
            }
            scan_literals(root, &file, Some(TRIGGERS), hits)?;
        }
    }
    for dir in [
        "tools/firmware-updater/src",
        "tools/udp-emulator/src",
        "console/src",
    ] {
        for file in tracked(root, dir)? {
            scan_literals(root, &file, None, hits)?;
        }
    }
    Ok(())
}

fn scan_cli_help(root: &Path, hits: &mut BTreeSet<Hit>) -> Result<(), DynError> {
    let output = Command::new("cargo")
        .args(["run", "-q", "-p", "tixel-firmware-updater", "--", "--help"])
        .current_dir(root)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "tixel-firmware-updater --help failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    for (n, line) in String::from_utf8_lossy(&output.stdout).lines().enumerate() {
        check_text(
            &format!("tixel-firmware-updater --help:{}", n + 1),
            line,
            hits,
        );
    }
    Ok(())
}

fn scan_literals(
    root: &Path,
    file: &Path,
    triggers: Option<&[&str]>,
    hits: &mut BTreeSet<Hit>,
) -> Result<(), DynError> {
    if file.extension().is_none_or(|e| e != "rs") {
        return Ok(());
    }
    let content = fs::read_to_string(file)?;
    let location = file
        .strip_prefix(root)
        .unwrap_or(file)
        .display()
        .to_string();
    for (line, literal) in string_literals(&content, triggers) {
        check_text(&format!("{location}:{line}"), &literal, hits);
    }
    Ok(())
}

fn string_literals(src: &str, triggers: Option<&[&str]>) -> Vec<(usize, String)> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut line = 1;
    let mut i = 0;
    let mut depth = 0usize;
    let mut skip_until_depth: Option<usize> = None;
    let mut pending_test = false;
    let mut trigger_depth: Option<usize> = None;
    while i < bytes.len() {
        let rest = &src[i..];
        if rest.starts_with("//") {
            let end = rest.find('\n').unwrap_or(rest.len());
            i += end;
            continue;
        }
        if rest.starts_with("/*") {
            let end = rest.find("*/").map_or(rest.len(), |e| e + 2);
            line += rest[..end].matches('\n').count();
            i += end;
            continue;
        }
        if rest.starts_with("#[cfg(test)]") {
            pending_test = true;
        }
        if trigger_depth.is_none()
            && triggers.is_some_and(|t| t.iter().any(|t| rest.starts_with(t)))
        {
            trigger_depth = Some(depth);
        }
        let raw = rest.starts_with("r\"") || rest.starts_with("r#");
        if rest.starts_with('"') || (raw && rest[1..].trim_start_matches('#').starts_with('"')) {
            let (literal, len) = if raw {
                let hashes = rest[1..].chars().take_while(|&c| c == '#').count();
                let open = 2 + hashes;
                let close = format!("\"{}", "#".repeat(hashes));
                let end = rest[open..].find(&close).map_or(rest.len(), |e| open + e);
                (rest[open..end].to_string(), end + close.len())
            } else {
                let mut j = 1;
                while j < rest.len() {
                    match bytes[i + j] {
                        b'\\' => j += 2,
                        b'"' => break,
                        _ => j += 1,
                    }
                }
                (rest[1..j.min(rest.len())].to_string(), j + 1)
            };
            let wanted = triggers.is_none() || trigger_depth.is_some();
            if skip_until_depth.is_none() && wanted {
                out.push((line, literal.clone()));
            }
            line += literal.matches('\n').count();
            i += len.min(rest.len());
            continue;
        }
        if let Some(after) = rest.strip_prefix('\'') {
            let quoted = after
                .char_indices()
                .take(3)
                .find(|&(_, c)| c == '\'')
                .map(|(k, _)| k);
            if let Some(k) = quoted.filter(|&k| k > 0) {
                i += k + 2;
                continue;
            }
        }
        let c = bytes[i];
        match c {
            b'\n' => line += 1,
            b'(' | b'[' | b'{' => {
                if c == b'{' && pending_test && skip_until_depth.is_none() {
                    skip_until_depth = Some(depth);
                    pending_test = false;
                }
                depth += 1;
            }
            b')' | b']' | b'}' => {
                if c == b'}' {
                    pending_test = false;
                }
                depth = depth.saturating_sub(1);
                if skip_until_depth == Some(depth) && c == b'}' {
                    skip_until_depth = None;
                }
                if trigger_depth == Some(depth) {
                    trigger_depth = None;
                }
            }
            b';' | b',' => pending_test = false,
            _ => {}
        }
        i += 1;
    }
    out
}

fn check_text(location: &str, text: &str, hits: &mut BTreeSet<Hit>) {
    let mut text = text.to_string();
    for phrase in EXEMPT_PHRASES {
        text = text.replace(phrase, " ");
    }
    for word in JAPANESE_WORDS {
        if text.contains(word) {
            report(location, word, hits);
        }
    }
    for token in text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
    {
        if is_denied(token) {
            report(location, token, hits);
        }
    }
}

fn report(location: &str, token: &str, hits: &mut BTreeSet<Hit>) {
    let allowed = ALLOW.iter().any(|a| {
        (a.token == "*" || a.token == token) && location.contains(a.path) && !a.reason.is_empty()
    });
    if !allowed {
        hits.insert(Hit {
            location: location.to_string(),
            token: token.to_string(),
        });
    }
}

fn is_denied(token: &str) -> bool {
    if DENIED_TOKENS.iter().any(|d| token.contains(d)) {
        return true;
    }
    let words = split_words(token);
    let compound = words.len() > 1;
    words.iter().any(|w| {
        ANY_CASE_WORDS.contains(&w.to_ascii_lowercase().as_str())
            || CAPITALIZED_WORDS.contains(w)
            || (compound && SCREAMING_WORDS.contains(w))
    })
}

fn split_words(token: &str) -> Vec<&str> {
    let mut words = Vec::new();
    for part in token.split('_').filter(|p| !p.is_empty()) {
        let chars: Vec<(usize, char)> = part.char_indices().collect();
        let mut start = 0;
        for k in 1..chars.len() {
            let (pos, c) = chars[k];
            let prev = chars[k - 1].1;
            let next_lower = chars
                .get(k + 1)
                .is_some_and(|&(_, n)| n.is_ascii_lowercase());
            let boundary = c.is_ascii_uppercase()
                && (prev.is_ascii_lowercase() || (prev.is_ascii_uppercase() && next_lower));
            if boundary {
                words.push(&part[start..pos]);
                start = pos;
            }
        }
        words.push(&part[start..]);
    }
    words
}

fn html_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let html = html.replace("<wbr>", "");
    let mut rest = html.as_str();
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        out.push(' ');
        let tag = &rest[start..];
        let skip_to = if tag.starts_with("<script") {
            "</script>"
        } else if tag.starts_with("<style") {
            "</style>"
        } else {
            ">"
        };
        rest = tag
            .find(skip_to)
            .map_or("", |end| &tag[end + skip_to.len()..]);
    }
    out.push_str(rest);
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn walk(dir: &Path) -> Result<Vec<PathBuf>, DynError> {
    let mut files = Vec::new();
    if !dir.is_dir() {
        return Ok(files);
    }
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d)? {
            let path = entry?.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn tracked(root: &Path, dir: &str) -> Result<Vec<PathBuf>, DynError> {
    let output = Command::new("git")
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            dir,
        ])
        .current_dir(root)
        .output()?;
    if !output.status.success() {
        return Err(format!("git ls-files {dir} failed").into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| root.join(l))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn denied(text: &str) -> Vec<String> {
        let mut hits = BTreeSet::new();
        check_text("t", text, &mut hits);
        hits.into_iter().map(|h| h.token).collect()
    }

    #[test]
    fn developer_terms_are_found_in_identifiers_and_prose() {
        assert_eq!(denied("UnitStats"), ["UnitStats"]);
        assert_eq!(denied("lane_diag"), ["lane_diag"]);
        assert_eq!(denied("ArrayInit"), ["ArrayInit"]);
        assert_eq!(denied("unit 3 does not exist"), ["unit"]);
        assert_eq!(denied("restarted sync_u late"), ["sync_u"]);
        assert_eq!(denied("BlockId"), ["BlockId"]);
        assert_eq!(denied("Gateway"), ["Gateway"]);
        assert_eq!(denied("ゲートウェイ"), ["ゲートウェイ"]);
    }

    #[test]
    fn user_vocabulary_and_exempt_phrases_pass() {
        assert!(denied("a Tixel Unit has 280 transducers").is_empty());
        assert!(denied("UnitQuaternion UnitVector3").is_empty());
        assert!(denied("a phased array of devices").is_empty());
        assert!(denied("returns an array; it blocks until done").is_empty());
        assert!(denied("for (i, d) in devices.iter().enumerate() {}").is_empty());
        assert!(denied("num_devices DeviceError").is_empty());
        assert!(denied("let array_center = from_array(xs);").is_empty());
        assert_eq!(
            denied("TRANSDUCERS_PER_BLOCK block_id"),
            ["TRANSDUCERS_PER_BLOCK", "block_id"]
        );
    }

    #[test]
    fn literals_skip_comments_tests_and_untriggered_code() {
        let src = r#"
fn f() {
    // "lane"
    let a = 'x';
    tracing::debug!("unit {u}");
    tracing::warn!(
        "unit {u}"
    );
}
#[cfg(test)]
mod tests {
    fn g() { panic!("lane"); }
}
"#;
        let lits = string_literals(src, Some(&["warn!("]));
        assert_eq!(lits, [(7, "unit {u}".to_string())]);
        let all = string_literals(src, None);
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn split_words_handles_camel_and_snake_case() {
        assert_eq!(split_words("UnitStats"), ["Unit", "Stats"]);
        assert_eq!(split_words("lane_diag"), ["lane", "diag"]);
        assert_eq!(split_words("TIXEL_UDP_PORT"), ["TIXEL", "UDP", "PORT"]);
        assert_eq!(split_words("RP2040"), ["RP2040"]);
        assert_eq!(split_words("HTTPServer"), ["HTTP", "Server"]);
    }
}
