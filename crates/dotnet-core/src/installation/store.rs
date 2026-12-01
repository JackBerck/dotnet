//! Installed tools persistent state store (%LOCALAPPDATA%\Dotnet\state\installed-tools.json).
//!
//! A record is identified by `(tool_id, install_path)` so the same version can exist
//! in several places (e.g. Node 22 from nvm *and* from Program Files) without clobbering.

use crate::error::Result;
use crate::persistence::{AppPaths, JsonStore};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Serialises read-modify-write cycles on the state file across threads/tasks.
static STORE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn store_guard() -> std::sync::MutexGuard<'static, ()> {
    STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledToolRecord {
    pub tool_id: String,
    pub display_name: String,
    pub version: String,
    /// Root directory of this installation (the junction `current` points here).
    pub install_path: String,
    /// `true` when the install was found on the system (not downloaded by Dotnet).
    pub is_adopted: bool,
    pub is_active: bool,
    /// PATH entries Dotnet itself added to the user PATH for this record.
    pub added_path_entries: Vec<String>,
    pub installed_at_secs: u64,
    /// Directory (relative to `install_path`) that holds the main executable. `"."` = root.
    #[serde(default)]
    pub bin_subdir: String,
    /// Where the install came from: `dotnet`, `nvm`, `scoop`, `laragon`, `path`, `system`, ...
    #[serde(default)]
    pub source: String,
}

impl InstalledToolRecord {
    /// Absolute bin directory of this installation.
    pub fn bin_dir(&self) -> PathBuf {
        let root = PathBuf::from(&self.install_path);
        match self.bin_subdir.trim() {
            "" | "." => root,
            sub => root.join(sub),
        }
    }

    /// Case-insensitive, separator-normalised identity of the install path.
    pub fn path_key(&self) -> String {
        normalize_path_key(&self.install_path)
    }
}

/// Normalise a filesystem path for identity comparisons on Windows.
pub fn normalize_path_key(path: &str) -> String {
    path.trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

#[derive(Debug, Clone)]
pub struct InstalledToolStore {
    state_file: PathBuf,
}

impl Default for InstalledToolStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InstalledToolStore {
    pub fn new() -> Self {
        let state_file = AppPaths::get_path("state").join("installed-tools.json");
        Self { state_file }
    }

    pub fn with_path(path: PathBuf) -> Self {
        Self { state_file: path }
    }

    /// Load all installed tool records from persistent JSON store.
    pub fn load_all(&self) -> Result<Vec<InstalledToolRecord>> {
        let records =
            JsonStore::load::<Vec<InstalledToolRecord>, _>(&self.state_file)?.unwrap_or_default();
        Ok(records)
    }

    /// Replace the full record list (atomic write).
    pub fn save_all(&self, records: &[InstalledToolRecord]) -> Result<()> {
        let _guard = store_guard();
        JsonStore::save_atomic(&self.state_file, &records)?;
        Ok(())
    }

    /// Run a read-modify-write transaction on the record list.
    pub fn update<T>(&self, f: impl FnOnce(&mut Vec<InstalledToolRecord>) -> T) -> Result<T> {
        let _guard = store_guard();
        let mut records = self.load_all()?;
        let out = f(&mut records);
        JsonStore::save_atomic(&self.state_file, &records)?;
        Ok(out)
    }

    /// Retrieve the currently active record for a tool ID.
    pub fn get_active_tool(&self, tool_id: &str) -> Result<Option<InstalledToolRecord>> {
        let records = self.load_all()?;
        Ok(records
            .into_iter()
            .find(|t| t.tool_id.eq_ignore_ascii_case(tool_id) && t.is_active))
    }

    /// Retrieve all installed versions for a tool ID.
    pub fn get_tool_versions(&self, tool_id: &str) -> Result<Vec<InstalledToolRecord>> {
        let records = self.load_all()?;
        Ok(records
            .into_iter()
            .filter(|t| t.tool_id.eq_ignore_ascii_case(tool_id))
            .collect())
    }

    /// Find a record by tool id and install path.
    pub fn find_by_path(
        &self,
        tool_id: &str,
        install_path: &str,
    ) -> Result<Option<InstalledToolRecord>> {
        let key = normalize_path_key(install_path);
        Ok(self
            .load_all()?
            .into_iter()
            .find(|r| r.tool_id.eq_ignore_ascii_case(tool_id) && r.path_key() == key))
    }

    /// Register or update an installed tool record (keyed by tool id + install path).
    pub fn register_tool(&self, record: InstalledToolRecord) -> Result<()> {
        self.update(|records| {
            // If newly registered version is active, deactivate other versions of this tool
            if record.is_active {
                for existing in records.iter_mut() {
                    if existing.tool_id.eq_ignore_ascii_case(&record.tool_id) {
                        existing.is_active = false;
                    }
                }
            }

            let key = record.path_key();
            if let Some(pos) = records.iter().position(|r| {
                r.tool_id.eq_ignore_ascii_case(&record.tool_id) && r.path_key() == key
            }) {
                records[pos] = record;
            } else {
                records.push(record);
            }
        })
    }

    /// Mark exactly one record (by install path) as the active version of its tool.
    pub fn set_active(&self, tool_id: &str, install_path: &str) -> Result<bool> {
        let key = normalize_path_key(install_path);
        self.update(|records| {
            let exists = records
                .iter()
                .any(|r| r.tool_id.eq_ignore_ascii_case(tool_id) && r.path_key() == key);
            if exists {
                for r in records.iter_mut() {
                    if r.tool_id.eq_ignore_ascii_case(tool_id) {
                        r.is_active = r.path_key() == key;
                    }
                }
            }
            exists
        })
    }

    /// Unregister a specific tool version (all install paths with that version).
    pub fn unregister_tool(&self, tool_id: &str, version: &str) -> Result<bool> {
        self.update(|records| {
            let initial_len = records.len();
            records.retain(|r| {
                !(r.tool_id.eq_ignore_ascii_case(tool_id)
                    && r.version.eq_ignore_ascii_case(version))
            });
            records.len() != initial_len
        })
    }

    /// Unregister a single install by its path.
    pub fn unregister_path(&self, tool_id: &str, install_path: &str) -> Result<bool> {
        let key = normalize_path_key(install_path);
        self.update(|records| {
            let initial_len = records.len();
            records.retain(|r| !(r.tool_id.eq_ignore_ascii_case(tool_id) && r.path_key() == key));
            records.len() != initial_len
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(version: &str, path: &str, active: bool) -> InstalledToolRecord {
        InstalledToolRecord {
            tool_id: "node".into(),
            display_name: "Node.js".into(),
            version: version.into(),
            install_path: path.into(),
            is_active: active,
            bin_subdir: ".".into(),
            source: "dotnet".into(),
            ..Default::default()
        }
    }

    #[test]
    fn test_store_register_and_query() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = InstalledToolStore::with_path(temp_dir.path().join("installed-tools.json"));

        store
            .register_tool(rec("20.10.0", "C:\\tools\\node\\20.10.0", true))
            .unwrap();
        assert_eq!(
            store.get_active_tool("node").unwrap().unwrap().version,
            "20.10.0"
        );

        store
            .register_tool(rec("22.0.0", "C:\\tools\\node\\22.0.0", true))
            .unwrap();
        assert_eq!(
            store.get_active_tool("node").unwrap().unwrap().version,
            "22.0.0"
        );

        let all_node = store.get_tool_versions("node").unwrap();
        assert_eq!(all_node.len(), 2);
        assert!(
            !all_node
                .iter()
                .find(|r| r.version == "20.10.0")
                .unwrap()
                .is_active
        );

        assert!(store.unregister_tool("node", "20.10.0").unwrap());
        assert_eq!(store.get_tool_versions("node").unwrap().len(), 1);
    }

    #[test]
    fn test_same_version_different_paths_and_switch() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = InstalledToolStore::with_path(temp_dir.path().join("s.json"));

        store
            .register_tool(rec("22.1.0", "C:\\nvm\\v22.1.0", true))
            .unwrap();
        store
            .register_tool(rec("22.1.0", "C:\\Program Files\\nodejs", false))
            .unwrap();
        assert_eq!(store.get_tool_versions("node").unwrap().len(), 2);

        assert!(store
            .set_active("node", "c:/program files/nodejs/")
            .unwrap());
        let active = store.get_active_tool("node").unwrap().unwrap();
        assert_eq!(active.install_path, "C:\\Program Files\\nodejs");

        assert!(store.unregister_path("node", "C:\\nvm\\v22.1.0").unwrap());
        assert_eq!(store.get_tool_versions("node").unwrap().len(), 1);
        assert!(!store.set_active("node", "C:\\missing").unwrap());
    }

    #[test]
    fn test_bin_dir() {
        let mut r = rec("1", "C:\\x", false);
        assert_eq!(r.bin_dir(), PathBuf::from("C:\\x"));
        r.bin_subdir = "bin".into();
        assert_eq!(r.bin_dir(), PathBuf::from("C:\\x\\bin"));
    }
}
