//! Live version catalogs fetched from each tool's official distribution endpoint.
//!
//! Results are cached in `%LOCALAPPDATA%\Dotnet\cache\versions\<id>.json` for
//! [`CACHE_TTL_SECS`]; when offline the stale cache or the embedded manifest versions are used.

use crate::discovery::version::{compare_versions, version_prefix};
use crate::error::{CoreError, Result};
use crate::models::{ToolManifest, ToolSource, ToolVersion};
use crate::persistence::{AppPaths, JsonStore};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

pub const CACHE_TTL_SECS: u64 = 6 * 60 * 60;
const USER_AGENT: &str = concat!("Dotnet-DevManager/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Serialize, Deserialize)]
struct CachedVersions {
    fetched_at: u64,
    versions: Vec<ToolVersion>,
}

/// Result of a catalog lookup.
#[derive(Debug, Clone, Serialize)]
pub struct VersionList {
    pub versions: Vec<ToolVersion>,
    /// `live`, `cache`, `stale-cache` or `embedded`.
    pub origin: String,
    pub fetched_at: u64,
    pub error: Option<String>,
}

pub struct RemoteCatalog;

impl RemoteCatalog {
    fn now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    fn cache_path(id: &str) -> std::path::PathBuf {
        AppPaths::get_path("cache")
            .join("versions")
            .join(format!("{id}.json"))
    }

    pub fn client() -> Result<reqwest::Client> {
        Ok(reqwest::Client::builder()
            .use_rustls_tls()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(25))
            .build()?)
    }

    /// List installable versions for a manifest (newest first).
    pub async fn list(manifest: &ToolManifest, force_refresh: bool) -> VersionList {
        let cache_path = Self::cache_path(&manifest.id);
        let cached: Option<CachedVersions> = JsonStore::load(&cache_path).ok().flatten();

        if !force_refresh {
            if let Some(c) = &cached {
                if Self::now().saturating_sub(c.fetched_at) < CACHE_TTL_SECS
                    && !c.versions.is_empty()
                {
                    return VersionList {
                        versions: c.versions.clone(),
                        origin: "cache".into(),
                        fetched_at: c.fetched_at,
                        error: None,
                    };
                }
            }
        }

        match Self::fetch(manifest).await {
            Ok(mut live) if !live.is_empty() => {
                merge_static(&mut live, &manifest.versions);
                sort_desc(&mut live);
                let entry = CachedVersions {
                    fetched_at: Self::now(),
                    versions: live.clone(),
                };
                let _ = JsonStore::save_atomic(&cache_path, &entry);
                VersionList {
                    versions: live,
                    origin: "live".into(),
                    fetched_at: entry.fetched_at,
                    error: None,
                }
            }
            other => {
                let error = match other {
                    Err(e) => Some(e.to_string()),
                    _ => None,
                };
                if let Some(c) = cached.filter(|c| !c.versions.is_empty()) {
                    VersionList {
                        versions: c.versions,
                        origin: "stale-cache".into(),
                        fetched_at: c.fetched_at,
                        error,
                    }
                } else {
                    let mut versions = manifest.versions.clone();
                    sort_desc(&mut versions);
                    VersionList {
                        versions,
                        origin: "embedded".into(),
                        fetched_at: 0,
                        error,
                    }
                }
            }
        }
    }

    /// Find a specific version (live/cached list first, then embedded manifest).
    pub async fn find_version(manifest: &ToolManifest, version: &str) -> Option<ToolVersion> {
        let wanted = version.trim().trim_start_matches('v');
        let pick = |list: &[ToolVersion]| {
            list.iter()
                .find(|v| v.version.trim_start_matches('v') == wanted)
                .cloned()
        };
        let list = Self::list(manifest, false).await;
        pick(&list.versions).or_else(|| pick(&manifest.versions))
    }

    /// Fetch the expected SHA-256 for a version whose manifest entry only has `checksumUrl`.
    pub async fn resolve_checksum(source: &ToolSource) -> Result<Option<String>> {
        if !source.sha256.trim().is_empty() {
            return Ok(Some(source.sha256.trim().to_lowercase()));
        }
        let Some(url) = source.checksum_url.as_deref() else {
            return Ok(None);
        };
        let text = Self::client()?
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let file_name = source.url.rsplit('/').next().unwrap_or_default();
        Ok(parse_checksum(&text, file_name))
    }

    async fn get_json(url: &str) -> Result<Value> {
        let mut req = Self::client()?
            .get(url)
            .header("Accept", "application/json");
        if url.starts_with("https://api.github.com/") {
            if let Ok(token) = std::env::var("GITHUB_TOKEN").or_else(|_| std::env::var("GH_TOKEN"))
            {
                if !token.trim().is_empty() {
                    req = req.bearer_auth(token.trim());
                }
            }
        }
        let bytes = req.send().await?.error_for_status()?.bytes().await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    async fn get_text(url: &str) -> Result<String> {
        Ok(Self::client()?
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?)
    }

    async fn fetch(manifest: &ToolManifest) -> Result<Vec<ToolVersion>> {
        match manifest.id.as_str() {
            "node" => Self::fetch_node().await,
            "php" => Self::fetch_php().await,
            "go" => Self::fetch_go().await,
            "python" => Self::fetch_python().await,
            "java" => Self::fetch_java().await,
            "composer" => Self::fetch_composer().await,
            "nginx" => Self::fetch_nginx().await,
            "bun" => Self::fetch_github(&GH_BUN).await,
            "deno" => Self::fetch_github(&GH_DENO).await,
            "mailpit" => Self::fetch_github(&GH_MAILPIT).await,
            "git" => Self::fetch_github(&GH_GIT).await,
            _ => Ok(Vec::new()),
        }
    }

    async fn fetch_node() -> Result<Vec<ToolVersion>> {
        let index = Self::get_json("https://nodejs.org/dist/index.json").await?;
        let mut per_major: BTreeMap<u64, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for item in index.as_array().into_iter().flatten() {
            let Some(tag) = item["version"].as_str() else {
                continue;
            };
            let v = tag.trim_start_matches('v');
            if v.contains('-') {
                continue; // alpha / rc / nightly
            }
            let has_zip = item["files"]
                .as_array()
                .map(|f| f.iter().any(|x| x.as_str() == Some("win-x64-zip")))
                .unwrap_or(false);
            if !has_zip {
                continue;
            }
            let major: u64 = version_prefix(v, 1).parse().unwrap_or(0);
            if major < 16 {
                continue;
            }
            let count = per_major.entry(major).or_insert(0);
            if *count >= 4 {
                continue;
            }
            *count += 1;
            let lts_name = item["lts"].as_str().map(str::to_string);
            out.push(ToolVersion {
                version: v.to_string(),
                variant: Some("win-x64".into()),
                lts: lts_name.is_some(),
                channel: Some(match lts_name {
                    Some(name) => format!("LTS ({name})"),
                    None => "Current".into(),
                }),
                date: item["date"].as_str().map(str::to_string),
                source: ToolSource {
                    source_type: "zip".into(),
                    url: format!("https://nodejs.org/dist/v{v}/node-v{v}-win-x64.zip"),
                    sha256: String::new(),
                    strip_root: true,
                    file_name: None,
                    checksum_url: Some(format!("https://nodejs.org/dist/v{v}/SHASUMS256.txt")),
                },
            });
        }
        Ok(out)
    }

    async fn fetch_php() -> Result<Vec<ToolVersion>> {
        let base = "https://downloads.php.net/~windows/releases/";
        let json = Self::get_json(&format!("{base}releases.json")).await?;
        let mut out = Vec::new();
        for (branch, info) in json.as_object().into_iter().flatten() {
            let Some(version) = info["version"].as_str() else {
                continue;
            };
            let Some(obj) = info.as_object() else {
                continue;
            };
            let variant = obj.iter().find(|(k, _)| {
                let k = k.to_lowercase();
                k.starts_with("nts-") && k.ends_with("-x64")
            });
            let Some((variant_name, variant)) = variant else {
                continue;
            };
            let Some(path) = variant["zip"]["path"].as_str() else {
                continue;
            };
            out.push(ToolVersion {
                version: version.to_string(),
                variant: Some(variant_name.clone()),
                lts: false,
                channel: Some(format!("{branch} branch")),
                date: variant["mtime"]
                    .as_str()
                    .map(|d| d.chars().take(10).collect()),
                source: ToolSource {
                    source_type: "zip".into(),
                    url: format!("{base}{path}"),
                    sha256: variant["zip"]["sha256"].as_str().unwrap_or("").to_string(),
                    strip_root: false,
                    file_name: None,
                    checksum_url: None,
                },
            });
        }
        Ok(out)
    }

    async fn fetch_go() -> Result<Vec<ToolVersion>> {
        let list = Self::get_json("https://go.dev/dl/?mode=json&include=all").await?;
        let mut seen_minor: HashSet<String> = HashSet::new();
        let mut out = Vec::new();
        for rel in list.as_array().into_iter().flatten() {
            if rel["stable"].as_bool() != Some(true) {
                continue;
            }
            let Some(tag) = rel["version"].as_str() else {
                continue;
            };
            let v = tag.trim_start_matches("go");
            let minor = version_prefix(v, 2);
            if !seen_minor.insert(minor) || seen_minor.len() > 12 {
                continue;
            }
            let file =
                rel["files"].as_array().into_iter().flatten().find(|f| {
                    f["os"] == "windows" && f["arch"] == "amd64" && f["kind"] == "archive"
                });
            let Some(file) = file else { continue };
            let Some(name) = file["filename"].as_str() else {
                continue;
            };
            out.push(ToolVersion {
                version: v.to_string(),
                variant: Some("windows-amd64".into()),
                lts: false,
                channel: Some(format!("go{}", version_prefix(v, 2))),
                date: None,
                source: ToolSource {
                    source_type: "zip".into(),
                    url: format!("https://go.dev/dl/{name}"),
                    sha256: file["sha256"].as_str().unwrap_or("").to_string(),
                    strip_root: true,
                    file_name: None,
                    checksum_url: None,
                },
            });
        }
        Ok(out)
    }

    async fn fetch_python() -> Result<Vec<ToolVersion>> {
        let idx =
            Self::get_json("https://api.nuget.org/v3-flatcontainer/python/index.json").await?;
        let mut versions: Vec<String> = idx["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .filter(|v| !v.contains('-'))
            .map(str::to_string)
            .collect();
        versions.sort_by(|a, b| compare_versions(b, a));
        let mut seen_minor = HashSet::new();
        let mut out = Vec::new();
        for v in versions {
            let minor = version_prefix(&v, 2);
            if compare_versions(&minor, "3.8") == std::cmp::Ordering::Less
                || !seen_minor.insert(minor.clone())
            {
                continue;
            }
            out.push(ToolVersion {
                version: v.clone(),
                variant: Some("amd64".into()),
                lts: false,
                channel: Some(format!("Python {minor}")),
                date: None,
                source: ToolSource {
                    source_type: "zip".into(),
                    url: format!(
                        "https://api.nuget.org/v3-flatcontainer/python/{v}/python.{v}.nupkg"
                    ),
                    sha256: String::new(),
                    strip_root: false,
                    file_name: None,
                    checksum_url: None,
                },
            });
        }
        Ok(out)
    }

    async fn fetch_java() -> Result<Vec<ToolVersion>> {
        let info = Self::get_json("https://api.adoptium.net/v3/info/available_releases").await?;
        let lts: Vec<u64> = info["available_lts_releases"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        let mut majors: Vec<u64> = lts.iter().copied().filter(|m| *m >= 8).collect();
        if let Some(latest) = info["most_recent_feature_release"].as_u64() {
            if !majors.contains(&latest) {
                majors.push(latest);
            }
        }
        majors.sort_unstable_by(|a, b| b.cmp(a));

        let mut out = Vec::new();
        for major in majors {
            let url = format!(
                "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture=x64&image_type=jdk&os=windows&vendor=eclipse"
            );
            let Ok(assets) = Self::get_json(&url).await else {
                continue;
            };
            let Some(asset) = assets.as_array().and_then(|a| {
                a.iter().find(|x| {
                    x["binary"]["package"]["name"]
                        .as_str()
                        .is_some_and(|n| n.ends_with(".zip"))
                })
            }) else {
                continue;
            };
            let pkg = &asset["binary"]["package"];
            let ver = &asset["version"];
            let version = format!(
                "{}.{}.{}",
                ver["major"].as_u64().unwrap_or(major),
                ver["minor"].as_u64().unwrap_or(0),
                ver["security"].as_u64().unwrap_or(0)
            );
            out.push(ToolVersion {
                version,
                variant: Some("temurin-jdk-x64".into()),
                lts: lts.contains(&major),
                channel: Some(if lts.contains(&major) {
                    format!("Java {major} LTS")
                } else {
                    format!("Java {major}")
                }),
                date: asset["binary"]["updated_at"]
                    .as_str()
                    .map(|d| d.chars().take(10).collect()),
                source: ToolSource {
                    source_type: "zip".into(),
                    url: pkg["link"].as_str().unwrap_or_default().to_string(),
                    sha256: pkg["checksum"].as_str().unwrap_or_default().to_string(),
                    strip_root: true,
                    file_name: None,
                    checksum_url: None,
                },
            });
        }
        Ok(out)
    }

    async fn fetch_composer() -> Result<Vec<ToolVersion>> {
        let json = Self::get_json("https://getcomposer.org/versions").await?;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for channel in ["stable", "2.2"] {
            for item in json[channel].as_array().into_iter().flatten() {
                let Some(v) = item["version"].as_str() else {
                    continue;
                };
                if !seen.insert(v.to_string()) {
                    continue;
                }
                let lts = item["lts"].as_bool().unwrap_or(false) || channel == "2.2";
                out.push(ToolVersion {
                    version: v.to_string(),
                    variant: Some("phar".into()),
                    lts,
                    channel: Some(if lts { "LTS".into() } else { "Stable".into() }),
                    date: None,
                    source: ToolSource {
                        source_type: "single-file".into(),
                        url: format!("https://getcomposer.org/download/{v}/composer.phar"),
                        sha256: String::new(),
                        strip_root: false,
                        file_name: Some("composer.phar".into()),
                        checksum_url: Some(format!(
                            "https://getcomposer.org/download/{v}/composer.phar.sha256sum"
                        )),
                    },
                });
            }
        }
        Ok(out)
    }

    async fn fetch_nginx() -> Result<Vec<ToolVersion>> {
        let html = Self::get_text("https://nginx.org/en/download.html").await?;
        let re = regex::Regex::new(r"nginx-(\d+\.\d+\.\d+)\.zip")
            .map_err(|e| CoreError::Config(e.to_string()))?;
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for cap in re.captures_iter(&html) {
            let v = cap[1].to_string();
            if !seen.insert(v.clone()) {
                continue;
            }
            let minor: u64 = version_prefix(&v, 2)
                .split('.')
                .nth(1)
                .and_then(|m| m.parse().ok())
                .unwrap_or(0);
            out.push(ToolVersion {
                version: v.clone(),
                variant: Some("win32".into()),
                lts: minor.is_multiple_of(2),
                channel: Some(if minor.is_multiple_of(2) {
                    "Stable".into()
                } else {
                    "Mainline".into()
                }),
                date: None,
                source: ToolSource {
                    source_type: "zip".into(),
                    url: format!("https://nginx.org/download/nginx-{v}.zip"),
                    sha256: String::new(),
                    strip_root: true,
                    file_name: None,
                    checksum_url: None,
                },
            });
        }
        Ok(out)
    }

    /// GitHub releases provider: REST API first (has asset digests), `releases.atom` feed as a
    /// rate-limit-free fallback (checksums then come from predictable checksum assets).
    async fn fetch_github(gh: &GhRepo) -> Result<Vec<ToolVersion>> {
        match Self::fetch_github_api(gh).await {
            Ok(list) if !list.is_empty() => Ok(list),
            api_result => {
                let api_err = api_result.err();
                match Self::fetch_github_atom(gh).await {
                    Ok(list) if !list.is_empty() => Ok(list),
                    Ok(_) | Err(_) => Err(api_err.unwrap_or_else(|| {
                        CoreError::Config(format!("No releases found for {}", gh.repo))
                    })),
                }
            }
        }
    }

    fn github_version(gh: &GhRepo, tag: &str, published: Option<&str>) -> Option<ToolVersion> {
        let version = (gh.version_of_tag)(tag)?;
        let asset = (gh.asset)(&version);
        let base = format!("https://github.com/{}/releases/download/{tag}", gh.repo);
        Some(ToolVersion {
            version,
            variant: Some("windows-x64".into()),
            lts: false,
            channel: Some("Stable".into()),
            date: published.map(|d| d.chars().take(10).collect()),
            source: ToolSource {
                source_type: "zip".into(),
                url: format!("{base}/{asset}"),
                sha256: String::new(),
                strip_root: gh.strip_root,
                file_name: None,
                checksum_url: (gh.checksum_asset)(&asset).map(|c| format!("{base}/{c}")),
            },
        })
    }

    async fn fetch_github_api(gh: &GhRepo) -> Result<Vec<ToolVersion>> {
        let url = format!(
            "https://api.github.com/repos/{}/releases?per_page=25",
            gh.repo
        );
        let releases = Self::get_json(&url).await?;
        let mut out = Vec::new();
        for rel in releases.as_array().into_iter().flatten() {
            if rel["prerelease"].as_bool() == Some(true) || rel["draft"].as_bool() == Some(true) {
                continue;
            }
            let tag = rel["tag_name"].as_str().unwrap_or_default();
            let Some(mut v) = Self::github_version(gh, tag, rel["published_at"].as_str()) else {
                continue;
            };
            let asset_name = v
                .source
                .url
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string();
            let Some(asset) = rel["assets"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|a| a["name"].as_str() == Some(asset_name.as_str()))
            else {
                continue;
            };
            v.source.sha256 = asset_digest(asset)
                .or_else(|| parse_checksum(rel["body"].as_str().unwrap_or_default(), &asset_name))
                .unwrap_or_default();
            out.push(v);
        }
        Ok(out)
    }

    async fn fetch_github_atom(gh: &GhRepo) -> Result<Vec<ToolVersion>> {
        let feed = Self::get_text(&format!("https://github.com/{}/releases.atom", gh.repo)).await?;
        let re = regex::Regex::new(r"/releases/tag/([^\x22<]+)\x22")
            .map_err(|e| CoreError::Config(e.to_string()))?;
        let mut seen = HashSet::new();
        Ok(re
            .captures_iter(&feed)
            .filter_map(|c| {
                let tag = c[1].to_string();
                if !seen.insert(tag.clone()) {
                    return None;
                }
                Self::github_version(gh, &tag, None)
            })
            .collect())
    }
}

/// Description of a GitHub-hosted tool.
struct GhRepo {
    repo: &'static str,
    /// Map a release tag to a version; `None` skips the tag (pre-releases, other products).
    version_of_tag: fn(&str) -> Option<String>,
    /// Windows asset file name for a version.
    asset: fn(&str) -> String,
    /// Checksum asset name for an asset, if the project publishes one.
    checksum_asset: fn(&str) -> Option<String>,
    strip_root: bool,
}

fn stable_semver(v: &str) -> Option<String> {
    let ok = !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.');
    ok.then(|| v.to_string())
}

const GH_BUN: GhRepo = GhRepo {
    repo: "oven-sh/bun",
    version_of_tag: |t| t.strip_prefix("bun-v").and_then(stable_semver),
    asset: |_| "bun-windows-x64.zip".into(),
    checksum_asset: |_| Some("SHASUMS256.txt".into()),
    strip_root: true,
};

const GH_DENO: GhRepo = GhRepo {
    repo: "denoland/deno",
    version_of_tag: |t| t.strip_prefix('v').and_then(stable_semver),
    asset: |_| "deno-x86_64-pc-windows-msvc.zip".into(),
    checksum_asset: |a| Some(format!("{a}.sha256sum")),
    strip_root: false,
};

const GH_MAILPIT: GhRepo = GhRepo {
    repo: "axllent/mailpit",
    version_of_tag: |t| t.strip_prefix('v').and_then(stable_semver),
    asset: |_| "mailpit-windows-amd64.zip".into(),
    checksum_asset: |_| None,
    strip_root: false,
};

/// Git for Windows tags look like `v2.47.1.windows.1`; the MinGit asset drops `.1`.
const GH_GIT: GhRepo = GhRepo {
    repo: "git-for-windows/git",
    version_of_tag: |t| {
        let rest = t.strip_prefix('v')?;
        let (base, n) = rest.split_once(".windows.")?;
        stable_semver(base)?;
        stable_semver(n)?;
        Some(if n == "1" {
            base.to_string()
        } else {
            format!("{base}.{n}")
        })
    },
    asset: |v| format!("MinGit-{v}-64-bit.zip"),
    checksum_asset: |_| None,
    strip_root: false,
};

/// GitHub exposes `digest: "sha256:<hex>"` on release assets.
fn asset_digest(asset: &Value) -> Option<String> {
    asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(|h| h.to_lowercase())
}

/// Find the SHA-256 for `file_name` in a checksum listing (or the only hash in a single-hash file).
pub fn parse_checksum(text: &str, file_name: &str) -> Option<String> {
    let is_hex64 = |t: &str| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit());
    let token_hash = |line: &str| {
        line.split(|c: char| c.is_whitespace() || c == '|' || c == '*')
            .find(|t| is_hex64(t))
            .map(|t| t.to_lowercase())
    };
    if !file_name.is_empty() {
        for line in text.lines() {
            if line.contains(file_name) {
                if let Some(h) = token_hash(line) {
                    return Some(h);
                }
            }
        }
    }
    let all: Vec<String> = text.lines().filter_map(token_hash).collect();
    if all.len() == 1 {
        all.into_iter().next()
    } else {
        None
    }
}

fn merge_static(live: &mut Vec<ToolVersion>, embedded: &[ToolVersion]) {
    for v in embedded {
        if !live.iter().any(|l| l.version == v.version) {
            live.push(v.clone());
        }
    }
}

fn sort_desc(list: &mut [ToolVersion]) {
    list.sort_by(|a, b| compare_versions(&b.version, &a.version));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_checksum_listings() {
        let sums = "abc  other.zip\n\
            f51a44e5904ef23a07675f2ee1df149b1ff5bc39ca0f9b6eef760c4aa30560b4  node-v22.14.0-win-x64.zip\n\
            1111111111111111111111111111111111111111111111111111111111111111  node-v22.14.0-x64.msi";
        assert_eq!(
            parse_checksum(sums, "node-v22.14.0-win-x64.zip").as_deref(),
            Some("f51a44e5904ef23a07675f2ee1df149b1ff5bc39ca0f9b6eef760c4aa30560b4")
        );
        let table = "MinGit-2.56.1.2-64-bit.zip | E9A9CAD9BE796C049D2BF709AADB728D85615011675B8E0C67548BDA66F30D28";
        assert_eq!(
            parse_checksum(table, "MinGit-2.56.1.2-64-bit.zip").as_deref(),
            Some("e9a9cad9be796c049d2bf709aadb728d85615011675b8e0c67548bda66f30d28")
        );
        let single =
            "43015f8386e885cf83d2f2d93e18a0e88bead9a212ea0bb574d61c1ad54101e4  composer.phar";
        assert!(parse_checksum(single, "nomatch.zip").is_some());
        assert!(parse_checksum("nothing here", "x").is_none());
    }

    #[test]
    fn digest_extraction() {
        let asset = serde_json::json!({"digest": "sha256:ABCDEF"});
        assert_eq!(asset_digest(&asset).as_deref(), Some("abcdef"));
    }
}
