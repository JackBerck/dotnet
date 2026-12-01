//! Backwards-compatible facade over the discovery engine (`crate::discovery`).

use crate::discovery::{DiscoverySync, SystemScanner};
use crate::environment::EnvScope;
use crate::error::Result;
use crate::installation::activator::ToolActivator;
use crate::installation::store::InstalledToolStore;

#[derive(Debug, Clone)]
pub struct DiscoveredTool {
    pub tool_id: String,
    pub display_name: String,
    pub detected_version: String,
    pub directory_path: String,
    pub exe_path: String,
}

pub struct AdoptExistingScanner;

impl AdoptExistingScanner {
    /// Scan the entire system for installed developer tools.
    pub fn scan_all() -> Vec<DiscoveredTool> {
        SystemScanner::scan_all()
            .into_iter()
            .map(|d| DiscoveredTool {
                tool_id: d.tool_id,
                display_name: d.display_name,
                detected_version: d.version,
                directory_path: d.install_path,
                exe_path: d.exe_path,
            })
            .collect()
    }

    /// Sync discovered tools into the store, refresh junctions + env scripts.
    /// Returns the number of newly registered installs.
    pub fn adopt_all_discovered(store: &InstalledToolStore) -> Result<usize> {
        let report = DiscoverySync::sync(store)?;
        let _ = ToolActivator::ensure_junctions(store);
        let _ = EnvScope::write_scripts(store);
        Ok(report.added.len())
    }
}
