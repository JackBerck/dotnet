//! Declarative descriptions of every tool Dotnet knows how to discover on a Windows machine.
//!
//! Root patterns support:
//! * `%VAR%` environment variable expansion (`%USERPROFILE%`, `%LOCALAPPDATA%`, ...)
//! * `%DOTNET_TOOLS%` → Dotnet's managed tools directory
//! * `?:` as the drive → every fixed drive `C:` .. `Z:` that exists
//! * `*` wildcards inside a path component (case-insensitive)
//!
//! Every matched directory is treated as an install *root*; the main executable must live in
//! one of `bin_candidates` (relative to that root) for the root to count.

/// Static description of a discoverable tool.
#[derive(Debug, Clone, Copy)]
pub struct ToolSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub category: &'static str,
    /// Main executable file name (e.g. `node.exe`).
    pub exe: &'static str,
    /// Alternative executable names accepted in place of `exe` (e.g. `memurai.exe`).
    pub exe_aliases: &'static [&'static str],
    /// Bin directories relative to the install root, tried in order (`"."` = root itself).
    pub bin_candidates: &'static [&'static str],
    /// Extra directories relative to the bin dir that belong on PATH (e.g. Python `Scripts`).
    pub extra_bins: &'static [&'static str],
    /// Arguments printing the version.
    pub version_args: &'static [&'static str],
    /// Known install root patterns.
    pub roots: &'static [&'static str],
    /// Whether PATH entries should be scanned for this executable.
    pub scan_path: bool,
}

impl ToolSpec {
    /// Look up a spec by tool id.
    /// The main executable (or an alias) inside `dir`, if present.
    pub fn find_exe(&self, dir: &std::path::Path) -> Option<std::path::PathBuf> {
        std::iter::once(self.exe)
            .chain(self.exe_aliases.iter().copied())
            .map(|name| dir.join(name))
            .find(|p| p.is_file())
    }

    pub fn find(id: &str) -> Option<&'static ToolSpec> {
        TOOL_SPECS.iter().find(|s| s.id.eq_ignore_ascii_case(id))
    }
}

pub static TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        id: "node",
        display_name: "Node.js",
        category: "language",
        exe: "node.exe",
        exe_aliases: &[],
        bin_candidates: &["."],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &[
            "%DOTNET_TOOLS%\\node\\*",
            "%NVM_HOME%\\v*",
            "%APPDATA%\\nvm\\v*",
            "%LOCALAPPDATA%\\nvm\\v*",
            "%APPDATA%\\fnm\\node-versions\\v*\\installation",
            "%LOCALAPPDATA%\\Volta\\tools\\image\\node\\*",
            "%USERPROFILE%\\scoop\\apps\\nodejs*\\*",
            "%ProgramFiles%\\nodejs",
            "?:\\laragon\\bin\\nodejs\\*",
            "?:\\tools\\node*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "php",
        display_name: "PHP",
        category: "language",
        exe: "php.exe",
        exe_aliases: &[],
        bin_candidates: &["."],
        extra_bins: &[],
        version_args: &["-v"],
        roots: &[
            "%DOTNET_TOOLS%\\php\\*",
            "?:\\laragon\\bin\\php\\*",
            "?:\\xampp\\php",
            "?:\\wamp64\\bin\\php\\php*",
            "?:\\tools\\php*",
            "?:\\php*",
            "%USERPROFILE%\\scoop\\apps\\php*\\*",
            "%USERPROFILE%\\.config\\herd\\bin\\php*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "python",
        display_name: "Python",
        category: "language",
        exe: "python.exe",
        exe_aliases: &[],
        bin_candidates: &[".", "tools"],
        extra_bins: &["Scripts"],
        version_args: &["--version"],
        roots: &[
            "%DOTNET_TOOLS%\\python\\*",
            "%LOCALAPPDATA%\\Programs\\Python\\Python*",
            "%ProgramFiles%\\Python*",
            "?:\\Python*",
            "%USERPROFILE%\\.pyenv\\pyenv-win\\versions\\*",
            "%USERPROFILE%\\scoop\\apps\\python*\\*",
            "?:\\laragon\\bin\\python\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "go",
        display_name: "Go",
        category: "language",
        exe: "go.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["version"],
        roots: &[
            "%DOTNET_TOOLS%\\go\\*",
            "%ProgramFiles%\\Go",
            "?:\\Go",
            "%USERPROFILE%\\sdk\\go*",
            "%USERPROFILE%\\scoop\\apps\\go\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "java",
        display_name: "Java (JDK)",
        category: "language",
        exe: "java.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["-version"],
        roots: &[
            "%DOTNET_TOOLS%\\java\\*",
            "%ProgramFiles%\\Java\\*",
            "%ProgramFiles%\\Eclipse Adoptium\\*",
            "%ProgramFiles%\\Microsoft\\jdk-*",
            "%ProgramFiles%\\Zulu\\*",
            "%ProgramFiles%\\Amazon Corretto\\*",
            "%USERPROFILE%\\.jdks\\*",
            "%USERPROFILE%\\scoop\\apps\\*jdk*\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "bun",
        display_name: "Bun",
        category: "language",
        exe: "bun.exe",
        exe_aliases: &[],
        bin_candidates: &[".", "bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &[
            "%DOTNET_TOOLS%\\bun\\*",
            "%USERPROFILE%\\.bun",
            "%USERPROFILE%\\scoop\\apps\\bun\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "deno",
        display_name: "Deno",
        category: "language",
        exe: "deno.exe",
        exe_aliases: &[],
        bin_candidates: &[".", "bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &[
            "%DOTNET_TOOLS%\\deno\\*",
            "%USERPROFILE%\\.deno",
            "%USERPROFILE%\\scoop\\apps\\deno\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "ruby",
        display_name: "Ruby",
        category: "language",
        exe: "ruby.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &["?:\\Ruby*", "%USERPROFILE%\\scoop\\apps\\ruby\\*"],
        scan_path: true,
    },
    ToolSpec {
        id: "rust",
        display_name: "Rust (rustc)",
        category: "language",
        exe: "rustc.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &["%USERPROFILE%\\.cargo"],
        scan_path: false,
    },
    ToolSpec {
        id: "git",
        display_name: "Git",
        category: "vcs",
        exe: "git.exe",
        exe_aliases: &[],
        bin_candidates: &["cmd", "bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &[
            "%DOTNET_TOOLS%\\git\\*",
            "%ProgramFiles%\\Git",
            "%LOCALAPPDATA%\\Programs\\Git",
            "%USERPROFILE%\\scoop\\apps\\git\\*",
            "?:\\laragon\\bin\\git",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "composer",
        display_name: "Composer",
        category: "package-manager",
        exe: "composer.bat",
        exe_aliases: &[],
        bin_candidates: &[".", "bin"],
        extra_bins: &[],
        version_args: &["--version", "--no-ansi"],
        roots: &[
            "%DOTNET_TOOLS%\\composer\\*",
            "%ProgramData%\\ComposerSetup",
            "?:\\laragon\\bin\\composer",
            "%USERPROFILE%\\scoop\\apps\\composer\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "nginx",
        display_name: "Nginx",
        category: "web-server",
        exe: "nginx.exe",
        exe_aliases: &[],
        bin_candidates: &["."],
        extra_bins: &[],
        version_args: &["-v"],
        roots: &[
            "%DOTNET_TOOLS%\\nginx\\*",
            "?:\\tools\\nginx*",
            "?:\\nginx*",
            "?:\\laragon\\bin\\nginx\\*",
            "%USERPROFILE%\\scoop\\apps\\nginx\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "apache",
        display_name: "Apache httpd",
        category: "web-server",
        exe: "httpd.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["-v"],
        roots: &[
            "?:\\laragon\\bin\\apache\\*",
            "?:\\xampp\\apache",
            "?:\\Apache24",
            "?:\\wamp64\\bin\\apache\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "mysql",
        display_name: "MySQL",
        category: "database",
        exe: "mysqld.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &[
            "%DOTNET_TOOLS%\\mysql\\*",
            "%ProgramFiles%\\MySQL\\MySQL Server *",
            "?:\\laragon\\bin\\mysql\\*",
            "?:\\xampp\\mysql",
            "?:\\wamp64\\bin\\mysql\\*",
            "?:\\tools\\mysql*",
            "?:\\Apps\\MySQL",
            "%USERPROFILE%\\scoop\\apps\\mysql*\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "mariadb",
        display_name: "MariaDB",
        category: "database",
        exe: "mariadbd.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &[
            "%ProgramFiles%\\MariaDB *",
            "?:\\laragon\\bin\\mariadb\\*",
            "%USERPROFILE%\\scoop\\apps\\mariadb\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "postgres",
        display_name: "PostgreSQL",
        category: "database",
        exe: "postgres.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &[
            "%DOTNET_TOOLS%\\postgres\\*",
            "%ProgramFiles%\\PostgreSQL\\*",
            "?:\\laragon\\bin\\postgresql\\*",
            "%USERPROFILE%\\scoop\\apps\\postgresql*\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "redis",
        display_name: "Redis / Memurai",
        category: "database",
        exe: "redis-server.exe",
        exe_aliases: &["memurai.exe"],
        bin_candidates: &["."],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &[
            "%ProgramFiles%\\Redis",
            "%ProgramFiles%\\Memurai",
            "?:\\laragon\\bin\\redis\\*",
            "%USERPROFILE%\\scoop\\apps\\redis\\*",
        ],
        scan_path: true,
    },
    ToolSpec {
        id: "mongodb",
        display_name: "MongoDB",
        category: "database",
        exe: "mongod.exe",
        exe_aliases: &[],
        bin_candidates: &["bin"],
        extra_bins: &[],
        version_args: &["--version"],
        roots: &["%ProgramFiles%\\MongoDB\\Server\\*"],
        scan_path: true,
    },
    ToolSpec {
        id: "mailpit",
        display_name: "Mailpit",
        category: "utility",
        exe: "mailpit.exe",
        exe_aliases: &[],
        bin_candidates: &["."],
        extra_bins: &[],
        version_args: &["version"],
        roots: &[
            "%DOTNET_TOOLS%\\mailpit\\*",
            "?:\\Apps\\Mailpit",
            "?:\\tools\\mailpit",
            "%ProgramFiles%\\Mailpit",
            "?:\\laragon\\bin\\mailpit",
            "%USERPROFILE%\\scoop\\apps\\mailpit\\*",
        ],
        scan_path: true,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn spec_ids_are_unique_and_well_formed() {
        let mut seen = HashSet::new();
        for s in TOOL_SPECS {
            assert!(seen.insert(s.id), "duplicate spec id {}", s.id);
            assert!(!s.bin_candidates.is_empty());
            assert!(s.exe.contains('.'));
        }
        assert!(ToolSpec::find("NODE").is_some());
    }
}
