//! Smart tool discovery: finds languages, runtimes, databases and servers installed anywhere on
//! the machine (PATH, nvm, fnm, volta, scoop, pyenv, Laragon, XAMPP, WAMP, Program Files, ...)
//! and keeps Dotnet's tool store in sync with them.

pub mod scanner;
pub mod specs;
pub mod sync;
pub mod version;

pub use scanner::{DiscoveredInstall, SystemScanner};
pub use specs::{ToolSpec, TOOL_SPECS};
pub use sync::{DiscoverySync, SyncReport};
pub use version::{compare_versions, detect_version, version_from_text};
