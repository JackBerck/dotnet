//! Version detection (with timeout + cache) and loose semantic version comparison.

use std::cmp::Ordering;
use std::collections::HashMap;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;
const VERSION_TIMEOUT: Duration = Duration::from_secs(6);

type VersionCache = Mutex<HashMap<String, (SystemTime, String)>>;

fn cache() -> &'static VersionCache {
    static CACHE: OnceLock<VersionCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn version_regex() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(\d+\.\d+(?:\.\d+)?(?:\.\d+)?)").expect("valid regex"))
}

/// Extract the first `x.y[.z[.w]]` token from text.
pub fn version_from_text(text: &str) -> Option<String> {
    version_regex()
        .captures(text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}

/// Run `exe args...` (hidden, with timeout) and parse a version from its output.
/// Results are cached per executable path + modification time.
pub fn detect_version(exe: &Path, args: &[&str]) -> Option<String> {
    let key = exe.to_string_lossy().to_lowercase();
    let mtime = std::fs::metadata(exe).and_then(|m| m.modified()).ok();

    if let Some(mtime) = mtime {
        if let Ok(c) = cache().lock() {
            if let Some((cached_time, v)) = c.get(&key) {
                if *cached_time == mtime {
                    return Some(v.clone());
                }
            }
        }
    }

    let output = run_with_timeout(exe, args, VERSION_TIMEOUT)?;
    let version = version_from_text(&output)?;

    if let Some(mtime) = mtime {
        if let Ok(mut c) = cache().lock() {
            c.insert(key, (mtime, version.clone()));
        }
    }
    Some(version)
}

fn run_with_timeout(exe: &Path, args: &[&str], timeout: Duration) -> Option<String> {
    let is_script = exe
        .extension()
        .map(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"))
        .unwrap_or(false);

    let mut cmd = if is_script {
        let mut c = Command::new("cmd.exe");
        c.arg("/c").arg(exe);
        c
    } else {
        Command::new(exe)
    };
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => return None,
        }
    }
    let out = child.wait_with_output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
}

/// Compare two loose version strings numerically (`22.10.0` > `22.9.1`, `v1.2` == `1.2`).
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let pa = numeric_parts(a);
    let pb = numeric_parts(b);
    let len = pa.len().max(pb.len());
    for i in 0..len {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

fn numeric_parts(v: &str) -> Vec<u64> {
    let core = v.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['+', '-', ' ']).next().unwrap_or(core);
    core.split('.')
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .collect()
}

/// `"22.14.0"` → `"22"`, `"8.4.4"` → `"8.4"` style grouping key (`depth` numeric parts).
pub fn version_prefix(v: &str, depth: usize) -> String {
    numeric_parts(v)
        .iter()
        .take(depth)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_versions() {
        assert_eq!(version_from_text("v22.14.0\n").as_deref(), Some("22.14.0"));
        assert_eq!(
            version_from_text("PHP 8.3.7 (cli) (built: ...)").as_deref(),
            Some("8.3.7")
        );
        assert_eq!(
            version_from_text("go version go1.24.0 windows/amd64").as_deref(),
            Some("1.24.0")
        );
        assert_eq!(
            version_from_text("git version 2.48.1.windows.1").as_deref(),
            Some("2.48.1")
        );
        assert_eq!(version_from_text("no version"), None);
    }

    #[test]
    fn compares_versions() {
        assert_eq!(compare_versions("22.10.0", "22.9.1"), Ordering::Greater);
        assert_eq!(compare_versions("v1.2", "1.2.0"), Ordering::Equal);
        assert_eq!(compare_versions("8.4.4", "8.10.0"), Ordering::Less);
        assert_eq!(compare_versions("21.0.5+11", "21.0.5"), Ordering::Equal);
    }

    #[test]
    fn prefixes() {
        assert_eq!(version_prefix("22.14.0", 1), "22");
        assert_eq!(version_prefix("v8.4.4", 2), "8.4");
    }
}
