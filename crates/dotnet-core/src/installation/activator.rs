//! Version switching: point `tools\<id>\current` at the chosen install, keep a single stable
//! PATH entry per tool in the user PATH, and regenerate the scoped env scripts.

use crate::discovery::scanner::{canonical_key, display_path, effective_path_dirs};
use crate::discovery::specs::ToolSpec;
use crate::environment::{EnvScope, PathEditor};
use crate::error::{CoreError, Result};
use crate::installation::junction::JunctionManager;
use crate::installation::store::{normalize_path_key, InstalledToolStore};
use crate::persistence::AppPaths;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct ActivationOutcome {
    pub tool_id: String,
    pub version: String,
    pub install_path: String,
    /// PATH entries that now point at this version.
    pub path_entries: Vec<String>,
    /// A directory earlier in the effective PATH that still wins over this version, if any.
    pub shadowed_by: Option<String>,
}

pub struct ToolActivator;

impl ToolActivator {
    /// `%LOCALAPPDATA%\Dotnet\tools\<id>\current`
    pub fn current_link(tool_id: &str) -> PathBuf {
        AppPaths::tools_dir().join(tool_id).join("current")
    }

    /// Make `install_path` the active version of `tool_id`.
    ///
    /// When `update_user_path` is true the user PATH gets `tools\<id>\current\<bin>` prepended
    /// (once — later switches only re-point the junction).
    pub fn activate(
        store: &InstalledToolStore,
        tool_id: &str,
        install_path: &str,
        update_user_path: bool,
    ) -> Result<ActivationOutcome> {
        let record = store.find_by_path(tool_id, install_path)?.ok_or_else(|| {
            CoreError::Validation(format!("{tool_id} is not installed at '{install_path}'"))
        })?;
        if !Path::new(&record.install_path).is_dir() {
            return Err(CoreError::Validation(format!(
                "Install directory no longer exists: {}",
                record.install_path
            )));
        }

        store.set_active(tool_id, &record.install_path)?;

        // 1. Re-point the `current` junction.
        let link = Self::current_link(tool_id);
        let junction_ok =
            JunctionManager::create_or_update_junction(&link, &record.install_path).is_ok();

        // 2. Compute PATH entries (through the junction when possible).
        let base = if junction_ok {
            link.clone()
        } else {
            PathBuf::from(&record.install_path)
        };
        let mut via = record.clone();
        via.install_path = base.to_string_lossy().to_string();
        let entries: Vec<String> = EnvScope::record_dirs(&via)
            .iter()
            .map(|d| d.to_string_lossy().to_string())
            .collect();

        // 3. Update user PATH.
        if update_user_path {
            Self::rewrite_user_path(store, tool_id, &entries)?;
        }

        // 4. Regenerate scoped env scripts.
        let _ = EnvScope::write_scripts(store);

        let shadowed_by = Self::shadow_check(tool_id, &record.bin_dir());
        tracing::info!(
            "Activated {} {} ({})",
            tool_id,
            record.version,
            record.install_path
        );

        Ok(ActivationOutcome {
            tool_id: tool_id.to_string(),
            version: record.version,
            install_path: record.install_path,
            path_entries: entries,
            shadowed_by,
        })
    }

    #[cfg(windows)]
    fn rewrite_user_path(
        store: &InstalledToolStore,
        tool_id: &str,
        entries: &[String],
    ) -> Result<()> {
        let current = dotnet_windows::get_user_path()?;
        let mut updated = Self::strip_tool_entries(store, tool_id, &current)?;
        for e in entries.iter().rev() {
            updated = PathEditor::add_path(&updated, e, true);
        }
        if updated != current {
            dotnet_windows::set_user_path(&updated)?;
        }
        let entries = entries.to_vec();
        store.update(|records| {
            for r in records
                .iter_mut()
                .filter(|r| r.tool_id.eq_ignore_ascii_case(tool_id))
            {
                r.added_path_entries = if r.is_active {
                    entries.clone()
                } else {
                    Vec::new()
                };
            }
        })?;
        Ok(())
    }

    #[cfg(not(windows))]
    fn rewrite_user_path(_: &InstalledToolStore, _: &str, _: &[String]) -> Result<()> {
        Ok(())
    }

    /// Remove every PATH entry Dotnet previously added for this tool.
    fn strip_tool_entries(store: &InstalledToolStore, tool_id: &str, path: &str) -> Result<String> {
        let link_prefix = normalize_path_key(&Self::current_link(tool_id).to_string_lossy());
        let owned: Vec<String> = store
            .get_tool_versions(tool_id)?
            .into_iter()
            .flat_map(|r| r.added_path_entries)
            .map(|p| normalize_path_key(&p))
            .collect();

        let kept: Vec<String> = PathEditor::split_path(path)
            .into_iter()
            .filter(|e| {
                let k = normalize_path_key(e);
                !(k == link_prefix
                    || k.starts_with(&format!("{link_prefix}\\"))
                    || owned.contains(&k))
            })
            .collect();
        Ok(PathEditor::join_path(&kept))
    }

    /// Remove Dotnet's PATH entries + junction for a tool that has no versions left.
    pub fn deactivate(store: &InstalledToolStore, tool_id: &str) -> Result<()> {
        #[cfg(windows)]
        {
            let current = dotnet_windows::get_user_path()?;
            let updated = Self::strip_tool_entries(store, tool_id, &current)?;
            if updated != current {
                dotnet_windows::set_user_path(&updated)?;
            }
        }
        let _ = JunctionManager::delete_junction(Self::current_link(tool_id));
        let _ = EnvScope::write_scripts(store);
        Ok(())
    }

    /// Make sure every active record's `current` junction points at it.
    pub fn ensure_junctions(store: &InstalledToolStore) -> Result<usize> {
        let mut fixed = 0;
        for r in store.load_all()?.into_iter().filter(|r| r.is_active) {
            let link = Self::current_link(&r.tool_id);
            let target_key = canonical_key(Path::new(&r.install_path));
            let link_key = if link.exists() {
                fs::read_link(&link)
                    .map(|t| canonical_key(&t))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            if link_key != target_key
                && JunctionManager::create_or_update_junction(&link, &r.install_path).is_ok()
            {
                fixed += 1;
            }
        }
        Ok(fixed)
    }

    /// Return the first PATH directory that resolves this tool's executable before `bin_dir`.
    pub fn shadow_check(tool_id: &str, bin_dir: &Path) -> Option<String> {
        let spec = ToolSpec::find(tool_id)?;
        // Canonicalisation resolves the `current` junction, so `current\bin` == real bin dir.
        let wanted = canonical_key(bin_dir);
        let first_hit = effective_path_dirs()
            .into_iter()
            .find(|dir| dir.join(spec.exe).is_file())?;
        if canonical_key(&first_hit) == wanted {
            None
        } else {
            Some(display_path(&first_hit))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installation::store::InstalledToolRecord;

    #[test]
    fn strip_tool_entries_removes_owned_and_link_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let store = InstalledToolStore::with_path(tmp.path().join("s.json"));
        store
            .register_tool(InstalledToolRecord {
                tool_id: "node".into(),
                install_path: "C:\\old\\node".into(),
                added_path_entries: vec!["C:\\old\\node".into()],
                ..Default::default()
            })
            .unwrap();
        let link = ToolActivator::current_link("node");
        let path = format!(
            "C:\\Windows;{};C:\\old\\node\\;{}\\bin;C:\\keep",
            link.display(),
            link.display()
        );
        let out = ToolActivator::strip_tool_entries(&store, "node", &path).unwrap();
        assert_eq!(out, "C:\\Windows;C:\\keep");
    }
}
