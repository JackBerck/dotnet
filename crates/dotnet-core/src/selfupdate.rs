//! Self-update: check GitHub Releases for a newer Dotnet build, verify it (SHA-256) and swap
//! the installed files in place.
//!
//! Windows refuses to overwrite or delete a running `.exe`, but it does allow renaming one.
//! Existing files are therefore renamed to `<name>.old` and the new files copied in; the
//! leftovers are removed by [`cleanup_old_files`] on the next start.

use crate::catalog::remote::{parse_checksum, RemoteCatalog};
use crate::discovery::version::compare_versions;
use crate::error::{CoreError, Result};
use crate::installation::{SafeExtractor, ToolDownloader};
use serde::Serialize;
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

/// Version of the running build (stamped from the release tag by CI).
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const ALLOWED_HOSTS: &[&str] = &["github.com", "githubusercontent.com"];
const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    /// Version without the leading `v`.
    pub version: String,
    pub tag: String,
    pub asset_url: String,
    pub sha256: String,
    /// Relative to the running build: `newer`, `same` or `older`.
    pub relation: String,
}

impl UpdateInfo {
    pub fn is_newer(&self) -> bool {
        self.relation == "newer"
    }
}

fn repo_slug() -> Result<String> {
    REPOSITORY
        .trim_end_matches('/')
        .strip_prefix("https://github.com/")
        .map(str::to_string)
        .ok_or_else(|| CoreError::Config(format!("Unsupported repository URL: {REPOSITORY}")))
}

/// Look up the latest release, or a specific one (`Some("0.2.0")` / `Some("v0.2.0")`).
///
/// Deliberately avoids `api.github.com` (60 requests/hour per IP, shared with the tool version
/// catalogs). The `releases/latest` page redirects to the newest tag, and release assets are
/// plain downloads, so neither counts against the API quota.
pub async fn check(target: Option<&str>) -> Result<UpdateInfo> {
    let slug = repo_slug()?;
    let tag = match target.map(|t| t.trim().trim_start_matches('v')) {
        Some(v) if !v.is_empty() => format!("v{v}"),
        _ => latest_tag(&slug).await?,
    };
    let base = format!("https://github.com/{slug}/releases/download/{tag}");
    let checksums = RemoteCatalog::client()?
        .get(format!("{base}/checksums.txt"))
        .send()
        .await?;
    if checksums.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(CoreError::Validation(format!(
            "Release '{tag}' not found or has no checksums.txt"
        )));
    }
    let checksums = checksums.error_for_status()?.text().await?;
    build_info(&tag, &base, &checksums)
}

async fn latest_tag(slug: &str) -> Result<String> {
    let client = reqwest::Client::builder()
        .use_rustls_tls()
        .user_agent(concat!("Dotnet-DevManager/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(25))
        .build()?;
    let resp = client
        .get(format!("https://github.com/{slug}/releases/latest"))
        .send()
        .await?;
    resp.headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|loc| loc.rsplit_once("/tag/").map(|(_, t)| t.trim().to_string()))
        .filter(|t| !t.is_empty())
        .ok_or_else(|| CoreError::Validation("No published release found".into()))
}

fn build_info(tag: &str, base: &str, checksums: &str) -> Result<UpdateInfo> {
    let version = tag.trim_start_matches('v').to_string();
    if version.is_empty() {
        return Err(CoreError::Validation("Release has no tag name".into()));
    }
    let zip_name = format!("Dotnet-v{version}-win-x64.zip");
    let sha256 = parse_checksum(checksums, &zip_name).ok_or_else(|| {
        CoreError::Validation(format!("No SHA-256 published for {zip_name}; refusing"))
    })?;
    Ok(UpdateInfo {
        relation: match compare_versions(&version, CURRENT_VERSION) {
            Ordering::Greater => "newer",
            Ordering::Equal => "same",
            Ordering::Less => "older",
        }
        .into(),
        asset_url: format!("{base}/{zip_name}"),
        version,
        tag: tag.to_string(),
        sha256,
    })
}

/// Directory holding the running executable.
pub fn install_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| CoreError::Config("Cannot resolve install directory".into()))
}

/// Download, verify and install `info` into `dest_dir`. Returns the number of files replaced.
pub async fn apply<F>(info: &UpdateInfo, dest_dir: &Path, progress: F) -> Result<usize>
where
    F: FnMut(f64),
{
    let hosts: Vec<String> = ALLOWED_HOSTS.iter().map(|h| h.to_string()).collect();
    let zip = ToolDownloader::download(&info.asset_url, &info.sha256, &hosts, progress).await?;

    let staging = tempfile::tempdir()?;
    SafeExtractor::extract_zip(&zip, staging.path(), false, MAX_UNPACKED_BYTES, |_| {})?;

    // Sanity: a release must ship both binaries, otherwise do not touch the install.
    for exe in ["dotnet.exe", "dotnet-app.exe"] {
        if !staging.path().join(exe).is_file() {
            return Err(CoreError::Validation(format!(
                "Release archive is missing {exe}; install left untouched"
            )));
        }
    }
    install_tree(staging.path(), dest_dir)
}

fn old_name(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".old");
    PathBuf::from(s)
}

fn install_tree(src: &Path, dst: &Path) -> Result<usize> {
    fs::create_dir_all(dst)?;
    let mut count = 0;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            count += install_tree(&from, &to)?;
            continue;
        }
        let old = old_name(&to);
        let had_old = to.exists();
        if had_old {
            let _ = fs::remove_file(&old);
            // Rename works on a running .exe; delete does not.
            fs::rename(&to, &old)?;
        }
        if let Err(e) = fs::copy(&from, &to) {
            // Roll this file back so a failed copy never leaves a hole in the install.
            if had_old {
                let _ = fs::rename(&old, &to);
            }
            return Err(e.into());
        }
        count += 1;
    }
    Ok(count)
}

/// Remove `*.old` files left behind by a previous update (best effort).
pub fn cleanup_old_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            cleanup_old_files(&path);
        } else if path.extension().is_some_and(|e| e == "old") {
            let _ = fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SUMS: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  Dotnet-v999.0.0-win-x64.zip
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  dotnet.exe
";

    #[test]
    fn builds_info_and_orders_versions() {
        let newer = build_info(
            "v999.0.0",
            "https://github.com/o/r/releases/download/v999.0.0",
            SUMS,
        )
        .unwrap();
        assert_eq!(newer.version, "999.0.0");
        assert_eq!(newer.sha256, "a".repeat(64));
        assert!(newer.asset_url.ends_with("/Dotnet-v999.0.0-win-x64.zip"));
        assert!(newer.is_newer());
    }

    #[test]
    fn rejects_release_without_zip_checksum() {
        assert!(build_info(
            "v1.0.0",
            "https://github.com/o/r/releases/download/v1.0.0",
            SUMS
        )
        .is_err());
    }

    #[test]
    fn install_tree_replaces_and_keeps_old() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        fs::write(src.path().join("a.exe"), "new").unwrap();
        fs::create_dir(src.path().join("assets")).unwrap();
        fs::write(src.path().join("assets").join("i.png"), "img").unwrap();
        fs::write(dst.path().join("a.exe"), "old").unwrap();

        assert_eq!(install_tree(src.path(), dst.path()).unwrap(), 2);
        assert_eq!(fs::read_to_string(dst.path().join("a.exe")).unwrap(), "new");
        assert_eq!(
            fs::read_to_string(dst.path().join("a.exe.old")).unwrap(),
            "old"
        );
        cleanup_old_files(dst.path());
        assert!(!dst.path().join("a.exe.old").exists());
        assert!(dst.path().join("assets").join("i.png").exists());
    }
}
