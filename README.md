# Dotnet — Standalone Dev Manager (Rust Engine)

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-lightgrey.svg)](https://microsoft.com/windows)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange.svg)](https://www.rust-lang.org)
[![CI / Release](https://github.com/JackBerck/dotnet/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/JackBerck/dotnet/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/JackBerck/dotnet)](https://github.com/JackBerck/dotnet/releases/latest)

High-performance, native Windows local development environment manager rewritten in Rust. Replaces the original C# .NET WinForms architecture for sub-10MB RAM usage, near-instant startup, and zero runtime dependencies.

**Download:** grab `Dotnet-vX.Y.Z-win-x64.zip` from the [latest release](https://github.com/JackBerck/dotnet/releases/latest).

---

## Highlights

- **Smart tool discovery** — finds Node, PHP, Python, Go, Java, Bun, Deno, Git, Composer, Nginx, MySQL, PostgreSQL and more wherever they live (PATH, nvm, fnm, Volta, scoop, pyenv, Laragon, XAMPP, Program Files, ...) and re-syncs every 10 minutes.
- **Multiple versions per tool** — download other versions from the official sources (with SHA-256 verification) and switch the active one with a click: *Tools & Versions* → *Use*.
- **Laragon-style scope** — Dotnet terminals put the active versions first on PATH, independent of the system PATH order.
- **Classic Windows 7 style desktop UI** — services, projects, hosts, PHP config, diagnostics and logs.

- **Self-update** — `dotnet self-update` installs the latest release (SHA-256 verified) and restarts the tray app; `--ver 0.2.0` up/downgrades to a specific version, `--check` only looks.

See [docs/TOOL-DISCOVERY.md](docs/TOOL-DISCOVERY.md) for how discovery and switching work.

```powershell
dotnet tools                                        # list detected tools and versions
dotnet tools --action sync                          # rescan this PC
dotnet tools --action versions --id node            # list downloadable versions
dotnet tools --action install  --id node --ver 22.14.0
dotnet tools --action use      --id node --ver 22.14.0
dotnet tools --action terminal                      # console with the Dotnet scope
```

---

## Workspace Architecture

- **`crates/dotnet-windows`**: Direct Win32 FFI bindings (`iphlpapi.dll` for `GetExtendedTcpTable`, Registry `REG_EXPAND_SZ`, and `WM_SETTINGCHANGE` broadcast).
- **`crates/dotnet-core`**: Core domain logic, tool catalog with embedded manifests, environment PATH editor, atomic JSON persistence, and INI configuration engine.
- **`crates/dotnet-cli`**: Command-line developer client (`dotnet.exe`).
- **`crates/dotnet-app`**: Desktop GUI and System Tray companion.

---

## Migration Documentation

Detailed architecture specifications and community coding standards are located in the `docs/` folder:

- 📘 [**MIGRATION-SPEC.md**](docs/MIGRATION-SPEC.md) — Technical mapping from C# to Rust.
- 🦀 [**RUST-BEST-PRACTICES.md**](docs/RUST-BEST-PRACTICES.md) — Rust community best practices and performance guidelines.
- 💡 [**DOMAIN-KNOWLEDGE.md**](docs/DOMAIN-KNOWLEDGE.md) — Ported business rules, managed blocks, and security models.
- 📊 [**MIGRATION-PROGRESS.md**](docs/MIGRATION-PROGRESS.md) — Phase-by-phase task tracking.
- 🔎 [**TOOL-DISCOVERY.md**](docs/TOOL-DISCOVERY.md) — Discovery, version switching and the scoped environment.
- 🚀 [**RELEASING.md**](docs/RELEASING.md) — Automatic versioning, tagging and GitHub Releases from `master`.

---

## Building from Source

### Prerequisites
- Windows 10/11 64-bit
- [Rust toolchain](https://rustup.rs/) (Stable channel with MSVC target)

```powershell
# 1. Clone repository
git clone https://github.com/JackBerck/dotnet.git
cd dotnet/dotnet-rs

# 2. Check compilation across workspace
cargo check

# 3. Run unit tests
cargo test

# 4. Run CLI tool
cargo run -p dotnet-cli -- ports
```

---

## License
MIT License.
