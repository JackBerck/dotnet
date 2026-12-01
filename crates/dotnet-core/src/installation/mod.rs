//! Tool download, verification, installation and version switching.

pub mod activator;
pub mod adopt_scanner;
pub mod downloader;
pub mod extractor;
pub mod installer;
pub mod junction;
pub mod post_install;
pub mod store;

pub use activator::{ActivationOutcome, ToolActivator};
pub use adopt_scanner::{AdoptExistingScanner, DiscoveredTool};
pub use downloader::ToolDownloader;
pub use extractor::SafeExtractor;
pub use installer::ToolInstaller;
pub use junction::JunctionManager;
pub use post_install::PostInstallRunner;
pub use store::{InstalledToolRecord, InstalledToolStore};
