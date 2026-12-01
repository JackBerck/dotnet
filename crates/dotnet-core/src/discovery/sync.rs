//! Reconcile the persistent tool store with what is actually installed on the machine.

use super::scanner::{canonical_key, effective_path_dirs, DiscoveredInstall, SystemScanner};
use super::version::compare_versions;
use crate::error::Result;
use crate::installation::store::{normalize_path_key, InstalledToolRecord, InstalledToolStore};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncReport {
    /// `tool@version (path)` entries newly registered.
    pub added: Vec<String>,
    /// Entries removed because their directory disappeared.
    pub removed: Vec<String>,
    /// Entries whose detected version changed in place (e.g. upgraded installer).
    pub updated: Vec<String>,
    /// Tools that had no active version and got one picked automatically.
    pub activated: Vec<String>,
    /// Total records after sync.
    pub total: usize,
}

impl SyncReport {
    pub fn has_changes(&self) -> bool {
        !(self.added.is_empty()
            && self.removed.is_empty()
            && self.updated.is_empty()
            && self.activated.is_empty())
    }

    pub fn summary(&self) -> String {
        format!(
            "{} added, {} removed, {} updated, {} activated ({} total)",
            self.added.len(),
            self.removed.len(),
            self.updated.len(),
            self.activated.len(),
            self.total
        )
    }
}

pub struct DiscoverySync;

impl DiscoverySync {
    /// Scan the machine and reconcile the store. Does not touch the user PATH.
    pub fn sync(store: &InstalledToolStore) -> Result<SyncReport> {
        let discovered = SystemScanner::scan_all();
        let path_order: Vec<String> = effective_path_dirs()
            .iter()
            .map(|p| canonical_key(p))
            .collect();
        Self::reconcile(store, &discovered, &path_order)
    }

    /// Pure reconciliation step (testable without touching the real machine).
    pub fn reconcile(
        store: &InstalledToolStore,
        discovered: &[DiscoveredInstall],
        path_order: &[String],
    ) -> Result<SyncReport> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        store.update(|records| {
            let mut report = SyncReport::default();

            // 1. Drop records whose install directory no longer exists, and legacy adopted
            //    records (pre-discovery format, no `bin_subdir`) that discovery now reports
            //    under a canonical root — they would otherwise show up as duplicates.
            let discovered_keys: Vec<(String, String)> = discovered
                .iter()
                .map(|d| {
                    (
                        d.tool_id.to_lowercase(),
                        normalize_path_key(&d.install_path),
                    )
                })
                .collect();
            records.retain(|r| {
                let legacy_duplicate = r.is_adopted
                    && r.bin_subdir.is_empty()
                    && !discovered_keys.contains(&(r.tool_id.to_lowercase(), r.path_key()));
                let keep = Path::new(&r.install_path).is_dir() && !legacy_duplicate;
                if !keep {
                    report
                        .removed
                        .push(format!("{}@{} ({})", r.tool_id, r.version, r.install_path));
                }
                keep
            });

            // 2. Add / refresh discovered installs.
            for d in discovered {
                let key = normalize_path_key(&d.install_path);
                if let Some(existing) = records
                    .iter_mut()
                    .find(|r| r.tool_id.eq_ignore_ascii_case(&d.tool_id) && r.path_key() == key)
                {
                    if existing.version != d.version && d.version != "unknown" {
                        report.updated.push(format!(
                            "{}: {} -> {}",
                            d.tool_id, existing.version, d.version
                        ));
                        existing.version = d.version.clone();
                    }
                    if existing.bin_subdir.is_empty() {
                        existing.bin_subdir = d.bin_subdir.clone();
                    }
                    if existing.source.is_empty() {
                        existing.source = d.source.clone();
                    }
                    continue;
                }

                report
                    .added
                    .push(format!("{}@{} ({})", d.tool_id, d.version, d.install_path));
                records.push(InstalledToolRecord {
                    tool_id: d.tool_id.clone(),
                    display_name: d.display_name.clone(),
                    version: d.version.clone(),
                    install_path: d.install_path.clone(),
                    is_adopted: d.source != "dotnet",
                    is_active: false,
                    added_path_entries: Vec::new(),
                    installed_at_secs: now,
                    bin_subdir: d.bin_subdir.clone(),
                    source: d.source.clone(),
                });
            }

            // 3. Every tool must have exactly one active record.
            let tool_ids: BTreeSet<String> =
                records.iter().map(|r| r.tool_id.to_lowercase()).collect();
            for id in tool_ids {
                let active_count = records
                    .iter()
                    .filter(|r| r.tool_id.eq_ignore_ascii_case(&id) && r.is_active)
                    .count();
                if active_count == 1 {
                    continue;
                }
                if active_count > 1 {
                    // Keep the first, clear the rest.
                    let mut first = true;
                    for r in records
                        .iter_mut()
                        .filter(|r| r.tool_id.eq_ignore_ascii_case(&id) && r.is_active)
                    {
                        r.is_active = first;
                        first = false;
                    }
                    continue;
                }
                if let Some(idx) = pick_default(records, &id, path_order) {
                    records[idx].is_active = true;
                    report
                        .activated
                        .push(format!("{}@{}", records[idx].tool_id, records[idx].version));
                }
            }

            report.total = records.len();
            report
        })
    }
}

/// Choose the version a fresh shell would resolve first via PATH, else the newest.
fn pick_default(records: &[InstalledToolRecord], id: &str, path_order: &[String]) -> Option<usize> {
    let candidates: Vec<usize> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| r.tool_id.eq_ignore_ascii_case(id))
        .map(|(i, _)| i)
        .collect();

    let by_path = candidates
        .iter()
        .filter_map(|&i| {
            let bin = canonical_key(&records[i].bin_dir());
            path_order
                .iter()
                .position(|p| *p == bin)
                .map(|pos| (pos, i))
        })
        .min_by_key(|(pos, _)| *pos)
        .map(|(_, i)| i);

    by_path.or_else(|| {
        candidates
            .into_iter()
            .max_by(|&a, &b| compare_versions(&records[a].version, &records[b].version))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn found(id: &str, version: &str, path: &Path, source: &str) -> DiscoveredInstall {
        DiscoveredInstall {
            tool_id: id.into(),
            display_name: id.into(),
            version: version.into(),
            install_path: path.to_string_lossy().to_string(),
            bin_subdir: ".".into(),
            exe_path: path.join("x.exe").to_string_lossy().to_string(),
            source: source.into(),
        }
    }

    #[test]
    fn reconcile_adds_removes_and_activates_newest() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("node20");
        let b = tmp.path().join("node22");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();

        let store = InstalledToolStore::with_path(tmp.path().join("state.json"));
        // Stale record pointing to a deleted directory.
        store
            .register_tool(InstalledToolRecord {
                tool_id: "node".into(),
                version: "18.0.0".into(),
                install_path: tmp.path().join("gone").to_string_lossy().to_string(),
                is_active: true,
                ..Default::default()
            })
            .unwrap();

        let discovered = vec![
            found("node", "20.1.0", &a, "nvm"),
            found("node", "22.3.0", &b, "nvm"),
        ];
        let report = DiscoverySync::reconcile(&store, &discovered, &[]).unwrap();
        assert_eq!(report.added.len(), 2);
        assert_eq!(report.removed.len(), 1);
        assert_eq!(report.activated, vec!["node@22.3.0".to_string()]);

        // Second run is a no-op.
        let again = DiscoverySync::reconcile(&store, &discovered, &[]).unwrap();
        assert!(!again.has_changes());
        assert_eq!(again.total, 2);
    }

    #[test]
    fn reconcile_prefers_path_order() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("old");
        let b = tmp.path().join("new");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let store = InstalledToolStore::with_path(tmp.path().join("state.json"));
        let discovered = vec![
            found("php", "8.1.0", &a, "laragon"),
            found("php", "8.4.0", &b, "laragon"),
        ];
        let order = vec![canonical_key(&a)];
        let report = DiscoverySync::reconcile(&store, &discovered, &order).unwrap();
        assert_eq!(report.activated, vec!["php@8.1.0".to_string()]);
    }
}
