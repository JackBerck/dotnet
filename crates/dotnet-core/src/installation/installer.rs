//! Tool installer orchestrating download, safe extraction, registration and activation.

use crate::catalog::RemoteCatalog;
use crate::discovery::compare_versions;
use crate::error::{CoreError, Result};
use crate::installation::activator::ToolActivator;
use crate::installation::downloader::ToolDownloader;
use crate::installation::extractor::SafeExtractor;
use crate::installation::post_install::PostInstallRunner;
use crate::installation::store::{InstalledToolRecord, InstalledToolStore};
use crate::models::{ToolManifest, ToolVersion};
use crate::persistence::AppPaths;
use std::fs;
use std::path::{Path, PathBuf};

pub struct ToolInstaller;

impl ToolInstaller {
    /// Return the root tools directory (%LOCALAPPDATA%\Dotnet\tools).
    pub fn tools_root() -> PathBuf {
        AppPaths::tools_dir()
    }

    /// Install a tool version from manifest.
    ///
    /// The new version becomes active when `activate` is true or when the tool has no active
    /// version yet. Progress is reported in percent (0–100).
    pub async fn install<F>(
        manifest: &ToolManifest,
        version: &ToolVersion,
        store: &InstalledToolStore,
        activate: bool,
        mut progress_cb: F,
    ) -> Result<PathBuf>
    where
        F: FnMut(f64),
    {
        let root = Self::tools_root();
        let target_dir = root.join(&manifest.id).join(&version.version);
        let staging_id = format!(
            "staging_{}_{}_{}",
            manifest.id,
            version.version,
            std::process::id()
        );
        let staging_dir = root.join(".staging").join(staging_id);
        if staging_dir.exists() {
            let _ = fs::remove_dir_all(&staging_dir);
        }
        fs::create_dir_all(&staging_dir)?;

        let result = async {
            // 0. Resolve checksum (lazily for live catalogs).
            let sha = RemoteCatalog::resolve_checksum(&version.source)
                .await
                .unwrap_or_else(|e| {
                    tracing::warn!("Checksum lookup failed for {}: {e}", version.source.url);
                    None
                })
                .unwrap_or_default();
            if sha.is_empty() && !manifest.allow_unverified {
                return Err(CoreError::Validation(format!(
                    "No SHA-256 checksum available for {} {} - refusing unverified download",
                    manifest.display_name, version.version
                )));
            }

            // 1. Download (0% - 70%)
            let archive_path =
                ToolDownloader::download(&version.source.url, &sha, &manifest.allowed_hosts, |p| {
                    progress_cb(p * 0.7)
                })
                .await?;

            // 2. Extract / place (70% - 90%)
            match version.source.source_type.as_str() {
                "zip" | "archive" => SafeExtractor::extract_zip(
                    &archive_path,
                    &staging_dir,
                    version.source.strip_root,
                    crate::installation::extractor::DEFAULT_MAX_UNCOMPRESSED_BYTES,
                    |p| progress_cb(70.0 + p * 0.2),
                )?,
                "single-file" => {
                    let name = version
                        .source
                        .file_name
                        .clone()
                        .or_else(|| version.source.url.rsplit('/').next().map(str::to_string))
                        .unwrap_or_else(|| format!("{}.bin", manifest.id));
                    SafeExtractor::install_single_file(&archive_path, &staging_dir, &name)?;
                }
                other => {
                    return Err(CoreError::Validation(format!(
                        "Unsupported source type: {other}"
                    )))
                }
            }
            progress_cb(90.0);

            // 3. Post-install hooks
            PostInstallRunner::run(manifest, &staging_dir)?;
            Ok(())
        }
        .await;

        if let Err(e) = result {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(e);
        }

        // 4. Move staging to target directory
        if target_dir.exists() {
            fs::remove_dir_all(&target_dir)?;
        }
        if let Some(parent) = target_dir.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&staging_dir, &target_dir)?;

        // 5. Register in tool store
        let bin_subdir = manifest
            .layout
            .bin_dirs
            .first()
            .cloned()
            .unwrap_or_else(|| ".".into());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let install_path = target_dir.to_string_lossy().to_string();
        let had_active = store.get_active_tool(&manifest.id)?.is_some();

        store.register_tool(InstalledToolRecord {
            tool_id: manifest.id.clone(),
            display_name: manifest.display_name.clone(),
            version: version.version.clone(),
            install_path: install_path.clone(),
            is_adopted: false,
            is_active: false,
            added_path_entries: Vec::new(),
            installed_at_secs: now,
            bin_subdir,
            source: "dotnet".into(),
        })?;

        // 6. Activate (junction + PATH + env scripts)
        if activate || !had_active {
            ToolActivator::activate(store, &manifest.id, &install_path, true)?;
        }

        progress_cb(100.0);
        tracing::info!(
            "Successfully installed {} v{}",
            manifest.display_name,
            version.version
        );

        Ok(target_dir)
    }

    /// Uninstall a Dotnet-managed tool version. Adopted (system) installs are never deleted.
    pub fn uninstall(record: &InstalledToolRecord, store: &InstalledToolStore) -> Result<()> {
        if record.is_adopted {
            return Err(CoreError::Validation(format!(
                "{} {} at '{}' was not installed by Dotnet. Remove it with its own installer \
                 (nvm, scoop, Laragon, ...); Dotnet will drop it on the next sync.",
                record.display_name, record.version, record.install_path
            )));
        }

        let install_path = Path::new(&record.install_path);
        let tools_root = Self::tools_root();
        if !install_path.starts_with(&tools_root) {
            return Err(CoreError::Validation(format!(
                "Refusing to delete '{}' outside the Dotnet tools directory",
                record.install_path
            )));
        }

        if record.is_active {
            // Detach the junction before deleting the target.
            let _ = crate::installation::JunctionManager::delete_junction(
                ToolActivator::current_link(&record.tool_id),
            );
        }
        if install_path.exists() {
            fs::remove_dir_all(install_path)?;
        }
        store.unregister_path(&record.tool_id, &record.install_path)?;

        // Re-activate the newest remaining version, or clean up entirely.
        if record.is_active {
            let remaining = store.get_tool_versions(&record.tool_id)?;
            match remaining
                .iter()
                .max_by(|a, b| compare_versions(&a.version, &b.version))
            {
                Some(next) => {
                    ToolActivator::activate(store, &record.tool_id, &next.install_path, true)?;
                }
                None => ToolActivator::deactivate(store, &record.tool_id)?,
            }
        }

        tracing::info!("Uninstalled {} v{}", record.display_name, record.version);
        Ok(())
    }
}
