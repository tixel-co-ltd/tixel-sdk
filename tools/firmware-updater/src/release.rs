use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};

use crate::report::log;
use tixel_firmware_bundle::FirmwareBundle;

const REPO: &str = "tixel-co-ltd/tixel-sdk";
const TAG_PREFIX: &str = "firmware-v";

pub(crate) fn parse_version(version: &str) -> Option<(u8, u8, u16)> {
    let mut parts = version.trim_start_matches('v').split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    parts.next().is_none().then_some((major, minor, patch))
}

fn get(url: &str, timeout: Duration) -> Result<Vec<u8>> {
    let resp = ureq::get(url)
        .header("User-Agent", "tixel-firmware-updater")
        .config()
        .timeout_global(Some(timeout))
        .build()
        .call()
        .with_context(|| format!("failed to download {url}"))?;
    let mut bytes = Vec::new();
    resp.into_body()
        .into_reader()
        .read_to_end(&mut bytes)
        .with_context(|| format!("failed to read {url}"))?;
    Ok(bytes)
}

pub(crate) fn versions_from_releases(json: &[u8]) -> Result<Vec<String>> {
    let releases: serde_json::Value =
        serde_json::from_slice(json).context("failed to parse the GitHub releases response")?;
    let releases = releases
        .as_array()
        .context("unexpected GitHub releases response (expected a JSON array)")?;
    let mut versions: Vec<_> = releases
        .iter()
        .filter_map(|r| r.get("tag_name")?.as_str()?.strip_prefix(TAG_PREFIX))
        .filter_map(|v| Some((parse_version(v)?, v.to_string())))
        .collect();
    versions.sort_by_key(|v| std::cmp::Reverse(v.0));
    versions.dedup_by(|a, b| a.0 == b.0);
    Ok(versions.into_iter().map(|(_, v)| v).collect())
}

pub(crate) fn list() -> Result<Vec<String>> {
    let json = get(
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=100"),
        Duration::from_secs(30),
    )?;
    versions_from_releases(&json)
}

pub(crate) fn fetch(version: &str, force_download: bool) -> Result<PathBuf> {
    let (major, minor, patch) = parse_version(version).with_context(|| {
        format!("`{version}` is not a release version (expected MAJOR.MINOR.PATCH, e.g. 0.1.0)")
    })?;
    let version = format!("{major}.{minor}.{patch}");
    let name = format!("tixel-firmware-{version}.txlfw");
    let dest = std::env::temp_dir().join(&name);
    if dest.is_file() && !force_download {
        log!("Using cached firmware bundle at {}", dest.display());
        return Ok(dest);
    }
    let url = format!("https://github.com/{REPO}/releases/download/{TAG_PREFIX}{version}/{name}");
    log!("Downloading {url}");
    let bytes = get(&url, Duration::from_secs(600))?;
    FirmwareBundle::from_bytes(&bytes)
        .with_context(|| format!("downloaded file is not a valid firmware bundle: {url}"))?;
    let staging = dest.with_extension(format!("{}.partial", std::process::id()));
    std::fs::write(&staging, &bytes)
        .with_context(|| format!("failed to write {}", staging.display()))?;
    std::fs::rename(&staging, &dest)
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&staging);
        })
        .with_context(|| format!("failed to cache the bundle at {}", dest.display()))?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_version_parses_with_or_without_the_v_prefix() {
        assert_eq!(parse_version("0.1.2"), Some((0, 1, 2)));
        assert_eq!(parse_version("v0.1.2"), Some((0, 1, 2)));
        for bad in ["0.1", "0.1.2.3", "0.1.x", "0.1.2-rc1", ""] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_firmware_releases_are_listed_newest_first() {
        let json = br#"[
            {"tag_name": "v0.2.0"},
            {"tag_name": "console-v0.3.0"},
            {"tag_name": "firmware-v0.1.10"},
            {"tag_name": "firmware-v0.2.0"},
            {"tag_name": "firmware-v0.1.9"},
            {"tag_name": "firmware-v0.2.0-rc1"},
            {"name": "no tag"}
        ]"#;
        assert_eq!(
            versions_from_releases(json).unwrap(),
            ["0.2.0", "0.1.10", "0.1.9"]
        );
    }

    #[test]
    fn a_non_array_response_is_an_error() {
        assert!(versions_from_releases(br#"{"message": "rate limited"}"#).is_err());
    }
}
