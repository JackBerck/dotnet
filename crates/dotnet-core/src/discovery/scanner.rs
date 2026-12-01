//! System-wide tool discovery: PATH entries, version managers and well-known install roots.

use super::specs::{ToolSpec, TOOL_SPECS};
use super::version::{detect_version, version_from_text};
use crate::persistence::AppPaths;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// One concrete installation found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredInstall {
    pub tool_id: String,
    pub display_name: String,
    pub version: String,
    /// Canonical install root.
    pub install_path: String,
    /// Bin directory relative to `install_path` (`"."` = root).
    pub bin_subdir: String,
    pub exe_path: String,
    /// Origin label: `dotnet`, `nvm`, `scoop`, `laragon`, `system`, `path`, ...
    pub source: String,
}

pub struct SystemScanner;

impl SystemScanner {
    /// Scan every known tool in parallel.
    pub fn scan_all() -> Vec<DiscoveredInstall> {
        let path_dirs = effective_path_dirs();
        let mut all = Vec::new();
        std::thread::scope(|scope| {
            let handles: Vec<_> = TOOL_SPECS
                .iter()
                .map(|spec| {
                    let dirs = &path_dirs;
                    scope.spawn(move || Self::scan_spec(spec, dirs))
                })
                .collect();
            for h in handles {
                if let Ok(found) = h.join() {
                    all.extend(found);
                }
            }
        });
        all
    }

    /// Scan a single tool id.
    pub fn scan_tool(id: &str) -> Vec<DiscoveredInstall> {
        match ToolSpec::find(id) {
            Some(spec) => Self::scan_spec(spec, &effective_path_dirs()),
            None => Vec::new(),
        }
    }

    fn scan_spec(spec: &ToolSpec, path_dirs: &[PathBuf]) -> Vec<DiscoveredInstall> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut out = Vec::new();

        let mut consider = |root: PathBuf| {
            let Some((root, bin_subdir, exe)) = resolve_root(spec, &root) else {
                return;
            };
            let key = canonical_key(&root);
            if !seen.insert(key) {
                return;
            }
            let root_str = display_path(&root);
            let version = detect_version(&exe, spec.version_args)
                .or_else(|| version_from_text(&root_str))
                .unwrap_or_else(|| "unknown".to_string());
            out.push(DiscoveredInstall {
                tool_id: spec.id.to_string(),
                display_name: spec.display_name.to_string(),
                version,
                source: classify_source(&root_str),
                install_path: root_str,
                bin_subdir,
                exe_path: display_path(&exe),
            });
        };

        for pattern in spec.roots {
            for root in expand_pattern(pattern) {
                consider(root);
            }
        }

        if spec.scan_path {
            for dir in path_dirs {
                if is_ignored_path_dir(dir)
                    || is_nested_runtime_dir(spec, dir)
                    || !dir.join(spec.exe).is_file()
                {
                    continue;
                }
                // Derive the install root from the bin dir (e.g. `...\MySQL\bin` → `...\MySQL`).
                let root = spec
                    .bin_candidates
                    .iter()
                    .filter(|b| **b != ".")
                    .find_map(|b| strip_suffix_dir(dir, b))
                    .unwrap_or_else(|| dir.clone());
                consider(root);
            }
        }

        out
    }
}

/// Given a candidate root, find the bin dir containing the spec's executable.
fn resolve_root(spec: &ToolSpec, root: &Path) -> Option<(PathBuf, String, PathBuf)> {
    if !root.is_dir() {
        return None;
    }
    let canonical = canonicalize(root);
    for bin in spec.bin_candidates {
        let bin_dir = if *bin == "." {
            canonical.clone()
        } else {
            canonical.join(bin)
        };
        let exe = bin_dir.join(spec.exe);
        if exe.is_file() {
            return Some((canonical, (*bin).to_string(), exe));
        }
    }
    None
}

fn strip_suffix_dir(dir: &Path, suffix: &str) -> Option<PathBuf> {
    let mut cur = dir.to_path_buf();
    for part in suffix.split(['\\', '/']).rev() {
        let name = cur.file_name()?.to_string_lossy().to_lowercase();
        if name != part.to_lowercase() {
            return None;
        }
        cur = cur.parent()?.to_path_buf();
    }
    Some(cur)
}

/// Directories on PATH that only contain shims/stubs and must not be adopted.
fn is_ignored_path_dir(dir: &Path) -> bool {
    let s = dir.to_string_lossy().to_lowercase();
    s.contains("\\windowsapps")
        || s.contains("\\scoop\\shims")
        || s.contains("\\chocolatey\\bin")
        || s.contains("\\volta\\bin")
        || s.contains("\\.pyenv\\pyenv-win\\shims")
        || s.contains("\\system32")
}

/// Bundled copies inside another distribution (e.g. Git's own `mingw64\bin\git.exe`).
fn is_nested_runtime_dir(spec: &ToolSpec, dir: &Path) -> bool {
    let s = dir.to_string_lossy().to_lowercase();
    match spec.id {
        "git" => s.contains("\\mingw64") || s.contains("\\usr\\bin"),
        _ => false,
    }
}

/// Label the origin of an install by its path.
pub fn classify_source(path: &str) -> String {
    let p = path.to_lowercase();
    let tools = AppPaths::tools_dir().to_string_lossy().to_lowercase();
    let label = if !tools.is_empty() && p.starts_with(&tools) {
        "dotnet"
    } else if p.contains("\\nvm") {
        "nvm"
    } else if p.contains("\\fnm\\") {
        "fnm"
    } else if p.contains("\\volta\\") {
        "volta"
    } else if p.contains("\\scoop\\") {
        "scoop"
    } else if p.contains("\\laragon\\") {
        "laragon"
    } else if p.contains("\\xampp\\") {
        "xampp"
    } else if p.contains("\\wamp") {
        "wamp"
    } else if p.contains("\\.pyenv\\") {
        "pyenv"
    } else if p.contains("\\herd\\") {
        "herd"
    } else if p.contains("\\chocolatey\\") {
        "chocolatey"
    } else if p.contains("\\program files") || p.contains("\\programdata") {
        "system"
    } else if std::env::var("USERPROFILE")
        .map(|u| !u.is_empty() && p.starts_with(&u.to_lowercase()))
        .unwrap_or(false)
    {
        "user"
    } else {
        "custom"
    };
    label.to_string()
}

/// Ordered list of PATH directories as Windows resolves them for a *new* process:
/// machine PATH first, then user PATH, then anything only present in this process.
pub fn effective_path_dirs() -> Vec<PathBuf> {
    let mut raw: Vec<String> = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(p) = dotnet_windows::get_system_path() {
            raw.push(p);
        }
        if let Ok(p) = dotnet_windows::get_user_path() {
            raw.push(p);
        }
    }
    if let Ok(p) = std::env::var("PATH") {
        raw.push(p);
    }

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for chunk in raw {
        for entry in chunk.split(';') {
            let expanded = expand_env_vars(entry.trim().trim_matches('"'));
            if expanded.is_empty() {
                continue;
            }
            let key = expanded.trim_end_matches('\\').to_lowercase();
            if seen.insert(key) {
                out.push(PathBuf::from(expanded));
            }
        }
    }
    out
}

/// Expand `%VAR%` tokens. Unknown variables expand to an empty marker so the path never matches.
pub fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let name = &after[..end];
        let value = if name.eq_ignore_ascii_case("DOTNET_TOOLS") {
            Some(AppPaths::tools_dir().to_string_lossy().to_string())
        } else {
            std::env::var(name).ok()
        };
        match value {
            Some(v) if !v.is_empty() => out.push_str(&v),
            _ => return String::new(),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Expand a root pattern into existing directories.
pub fn expand_pattern(pattern: &str) -> Vec<PathBuf> {
    let expanded = expand_env_vars(pattern);
    if expanded.is_empty() {
        return Vec::new();
    }

    let mut starts: Vec<String> = Vec::new();
    if let Some(rest) = expanded.strip_prefix("?:") {
        for letter in b'C'..=b'Z' {
            let drive = format!("{}:\\", letter as char);
            if Path::new(&drive).exists() {
                starts.push(format!("{}:{}", letter as char, rest));
            }
        }
    } else {
        starts.push(expanded);
    }

    let mut out = Vec::new();
    for start in starts {
        let normalized = start.replace('/', "\\");
        let mut parts = normalized.split('\\').filter(|p| !p.is_empty());
        let Some(first) = parts.next() else { continue };
        let mut current: Vec<PathBuf> = vec![if first.ends_with(':') {
            PathBuf::from(format!("{first}\\"))
        } else {
            PathBuf::from(first)
        }];

        for part in parts {
            let mut next = Vec::new();
            for base in &current {
                if part.contains('*') {
                    let Ok(entries) = fs::read_dir(base) else {
                        continue;
                    };
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.eq_ignore_ascii_case("current") {
                            continue; // scoop/dotnet `current` links duplicate a real version dir
                        }
                        if wildcard_match(part, &name) && entry.path().is_dir() {
                            next.push(entry.path());
                        }
                    }
                } else {
                    let p = base.join(part);
                    if p.exists() {
                        next.push(p);
                    }
                }
            }
            current = next;
            if current.is_empty() {
                break;
            }
        }
        out.extend(current.into_iter().filter(|p| p.is_dir()));
    }
    out
}

/// Case-insensitive `*` wildcard matcher.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == t[ti] || p[pi] == '?') {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Resolve symlinks/junctions and strip the `\\?\` verbatim prefix.
pub fn canonicalize(path: &Path) -> PathBuf {
    match fs::canonicalize(path) {
        Ok(p) => PathBuf::from(display_path(&p)),
        Err(_) => path.to_path_buf(),
    }
}

pub fn canonical_key(path: &Path) -> String {
    display_path(&canonicalize(path))
        .trim_end_matches('\\')
        .to_lowercase()
}

/// Render a path without the `\\?\` prefix.
pub fn display_path(path: &Path) -> String {
    let s = path.to_string_lossy().to_string();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_matching() {
        assert!(wildcard_match("v*", "v22.1.0"));
        assert!(wildcard_match("MySQL Server *", "mysql server 8.4"));
        assert!(wildcard_match("php*", "PHP"));
        assert!(!wildcard_match("php*", "nginx"));
        assert!(wildcard_match("*jdk*", "temurin21-jdk"));
    }

    #[test]
    fn expand_env_unknown_var_yields_empty() {
        assert_eq!(expand_env_vars("%DEFINITELY_NOT_SET_123%\\x"), "");
        assert_eq!(expand_env_vars("C:\\plain"), "C:\\plain");
    }

    #[test]
    fn expand_pattern_finds_wildcard_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("nvm").join("v20.1.0")).unwrap();
        fs::create_dir_all(tmp.path().join("nvm").join("v22.3.0")).unwrap();
        fs::create_dir_all(tmp.path().join("nvm").join("current")).unwrap();
        fs::write(tmp.path().join("nvm").join("vfile"), "x").unwrap();

        let pattern = format!("{}\\nvm\\v*", tmp.path().display());
        let mut found = expand_pattern(&pattern);
        found.sort();
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn resolve_root_finds_bin_subdir() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("MySQL Server 8.4");
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::write(root.join("bin").join("mysqld.exe"), "").unwrap();
        let spec = ToolSpec::find("mysql").unwrap();
        let (r, bin, exe) = resolve_root(spec, &root).unwrap();
        assert_eq!(bin, "bin");
        assert!(exe.ends_with("mysqld.exe"));
        assert!(r.ends_with("MySQL Server 8.4"));
    }

    #[test]
    fn strip_suffix_dir_works() {
        let p = PathBuf::from("C:\\Program Files\\Go\\bin");
        assert_eq!(
            strip_suffix_dir(&p, "bin"),
            Some(PathBuf::from("C:\\Program Files\\Go"))
        );
        assert_eq!(strip_suffix_dir(&p, "cmd"), None);
    }

    #[test]
    fn classify_source_labels() {
        assert_eq!(classify_source("C:\\laragon\\bin\\php\\php-8.3"), "laragon");
        assert_eq!(
            classify_source("C:\\Users\\x\\AppData\\Roaming\\nvm\\v20.0.0"),
            "nvm"
        );
        assert_eq!(classify_source("C:\\Program Files\\Git"), "system");
    }

    #[test]
    fn scan_all_does_not_panic() {
        let found = SystemScanner::scan_all();
        assert!(found.iter().all(|f| !f.tool_id.is_empty()));
    }
}
