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
use serde_json::Value;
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
    pub notes: String,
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
pub async fn check(target: Option<&str>) -> Result<UpdateInfo> {
    let slug = repo_slug()?;
    let url = match target.map(|t| t.trim().trim_start_matches('v')) {
        Some(v) if !v.is_empty() => {
            format!("https://api.github.com/repos/{slug}/releases/tags/v{v}")
        }
        _ => format!("https://api.github.com/repos/{slug}/releases/latest"),
    };

    let mut req = RemoteCatalog::client()?
        .get(&url)
        .header("Accept", "application/vnd.github+json");
    if let Ok(token) = std::env::var("GITHUB_TOKEN").or_else(|_| std::env::var("GH_TOKEN")) {
        if !token.trim().is_empty() {
            req = req.bearer_auth(token.trim());
        }
    }
    let resp = req.send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(CoreError::Validation(match target {
            Some(t) => format!("Release '{t}' not found"),
            None => "No published release found".into(),
        }));
    }
    if matches!(
        resp.status(),
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS
    ) {
        return Err(CoreError::Validation(
            "GitHub API rate limit reached. Retry later or set GITHUB_TOKEN.".into(),
        ));
    }
    let release: Value = serde_json::from_slice(&resp.error_for_status()?.bytes().await?)?;
    parse_release(&release)
}

fn parse_release(release: &Value) -> Result<UpdateInfo> {
    let tag = release["tag_name"].as_str().unwrap_or_default().to_string();
    let version = tag.trim_start_matches('v').to_string();
    if version.is_empty() {
        return Err(CoreError::Validation("Release has no tag name".into()));
    }

    let assets = release["assets"].as_array().cloned().unwrap_or_default();
    let zip_name = format!("Dotnet-v{version}-win-x64.zip");
    let zip = assets
        .iter()
        .find(|a| a["name"].as_str() == Some(zip_name.as_str()))
        .ok_or_else(|| CoreError::Validation(format!("Release {tag} has no asset {zip_name}")))?;
    let asset_url = zip["browser_download_url"]
        .as_str()
        .ok_or_else(|| CoreError::Validation("Asset has no download URL".into()))?
        .to_string();

    // Prefer the digest GitHub computed itself; fall back to the release's checksums.txt.
    let sha256 = zip["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_lowercase)
        .unwrap_or_default();

    Ok(UpdateInfo {
        relation: match compare_versions(&version, CURRENT_VERSION) {
            Ordering::Greater => "newer",
            Ordering::Equal => "same",
            Ordering::Less => "older",
        }
        .into(),
        version,
        tag,
        asset_url,
        sha256,
        notes: release["body"].as_str().unwrap_or_default().to_string(),
    })
}

/// Fill in `info.sha256` from the release's `checksums.txt` when GitHub exposed no digest.
async fn ensure_checksum(info: &mut UpdateInfo) -> Result<()> {
    if !info.sha256.is_empty() {
        return Ok(());
    }
    let url = info
        .asset_url
        .rsplit_once('/')
        .map(|(base, _)| format!("{base}/checksums.txt"))
        .unwrap_or_default();
    let text = RemoteCatalog::client()?
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let name = info.asset_url.rsplit('/').next().unwrap_or_default();
    info.sha256 = parse_checksum(&text, name).ok_or_else(|| {
        CoreError::Validation("No SHA-256 published for this release; refusing to install".into())
    })?;
    Ok(())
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
    let mut info = info.clone();
    ensure_checksum(&mut info).await?;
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
    use serde_json::json;

    fn release(tag: &str, digest: Option<&str>) -> Value {
        let v = tag.trim_start_matches('v');
        let mut asset = json!({
            "name": format!("Dotnet-v{v}-win-x64.zip"),
            "browser_download_url": format!("https://github.com/o/r/releases/download/{tag}/Dotnet-v{v}-win-x64.zip"),
        });
        if let Some(d) = digest {
            asset["digest"] = json!(format!("sha256:{d}"));
        }
        json!({ "tag_name": tag, "body": "notes", "assets": [asset] })
    }

    #[test]
    fn parses_release_and_orders_versions() {
        let newer = parse_release(&release("v999.0.0", Some("ABCD"))).unwrap();
        assert_eq!(newer.version, "999.0.0");
        assert_eq!(newer.sha256, "abcd");
        assert!(newer.is_newer());
        assert_eq!(
            parse_release(&release("v0.0.1", None)).unwrap().relation,
            "older"
        );
    }

    #[test]
    fn rejects_release_without_zip_asset() {
        let r = json!({ "tag_name": "v1.0.0", "assets": [] });
        assert!(parse_release(&r).is_err());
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
