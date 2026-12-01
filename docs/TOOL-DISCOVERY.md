# Tool discovery, version switching & scoped environment

Dotnet works like Laragon: it keeps **its own environment scope** instead of depending on
whatever order the Windows PATH happens to have — but unlike Laragon it also **finds tools
you already installed elsewhere** and keeps them in sync automatically.

## 1. Discovery (`dotnet-core/src/discovery`)

Every tool is described declaratively in [`specs.rs`](../crates/dotnet-core/src/discovery/specs.rs):
main executable, bin folder(s), version command and known install roots.

Sources scanned (in parallel, ~1 s on a typical machine):

| Source            | Examples                                                                 |
|-------------------|--------------------------------------------------------------------------|
| PATH              | machine PATH, user PATH and the process PATH (shim dirs are ignored)     |
| Version managers  | nvm-windows, fnm, Volta, pyenv-win, scoop, `~/.jdks`, `~/sdk/go*`         |
| Dev stacks        | Laragon, XAMPP, WAMP, Herd, PhpWebStudy-style `C:\tools\*`                |
| Installers        | `Program Files\nodejs`, `MySQL Server *`, `PostgreSQL\*`, `Eclipse Adoptium\*`, `Git`, ... |
| Dotnet itself     | `%LOCALAPPDATA%\Dotnet\tools\<id>\<version>`                              |

Patterns support `%ENV%` variables, `?:` (every drive C:–Z:) and `*` wildcards. Paths are
canonicalised (symlinks/junctions resolved), so the same install found through PATH, nvm's
symlink and Dotnet's `current` junction is registered once.

Supported tools: Node.js, PHP, Python, Go, Java, Bun, Deno, Ruby, Rust, Git, Composer, Nginx,
Apache, MySQL, MariaDB, PostgreSQL, Redis/Memurai, MongoDB, Mailpit.
Add a tool by appending a `ToolSpec` (and optionally a download manifest, see below).

## 2. Sync

`DiscoverySync::sync` reconciles `state/installed-tools.json` with the machine:

- new installs are added (`source` = `nvm`, `scoop`, `laragon`, `system`, `user`, `dotnet`, ...);
- records whose folder disappeared are removed;
- in-place upgrades update the version;
- every tool keeps exactly one **active** version — on first sight the one a fresh terminal
  would resolve via PATH, otherwise the newest.

Sync runs at app start-up, **every 10 minutes** in the background, from *Sync Tools* in the UI,
and via `dotnet tools --action sync`.

## 3. Downloading other versions

Download catalogs are embedded manifests (`catalog/manifests/*.json`) plus live version lists
fetched from the official sources ([`remote.rs`](../crates/dotnet-core/src/catalog/remote.rs)):

| Tool      | Live source                                   | Checksum                          |
|-----------|-----------------------------------------------|-----------------------------------|
| Node.js   | nodejs.org `dist/index.json`                  | `SHASUMS256.txt`                  |
| PHP       | windows.php.net `releases.json` (NTS x64)     | sha256 in feed                    |
| Go        | go.dev `?mode=json`                           | sha256 in feed                    |
| Java      | Adoptium API (Temurin JDK)                    | sha256 in feed                    |
| Python    | NuGet `python` package (full CPython)         | none (HTTPS + host allow-list)    |
| Composer  | getcomposer.org `/versions`                   | `.sha256sum`                      |
| Bun, Deno, Mailpit, Git (MinGit) | GitHub Releases (API, `releases.atom` fallback) | asset digest / checksum asset |
| Nginx     | nginx.org download page                       | none (HTTPS + host allow-list)    |
| MySQL, PostgreSQL | built-in list (cdn.mysql.com, EDB)    | none (HTTPS + host allow-list)    |

Lists are cached for 6 hours in `cache/versions/`; offline, the stale cache or the built-in
list is used. Set `GITHUB_TOKEN` to lift GitHub's anonymous rate limit.
Downloads without a published checksum are only allowed for manifests with
`"allowUnverified": true`; everything else is verified with SHA-256 before extraction.

## 4. Switching versions

`ToolActivator::activate` (UI *Use*, or `dotnet tools --action use --id node --ver 22.14.0`):

1. marks the record active in the store;
2. points the junction `%LOCALAPPDATA%\Dotnet\tools\<id>\current` at that install
   (works for discovered installs too, e.g. an nvm folder);
3. keeps a single user-PATH entry `tools\<id>\current\<bin>` (added once, prepended) and
   removes entries Dotnet added earlier — later switches only re-point the junction;
4. regenerates the scoped env scripts.

If a **system** PATH entry still resolves the executable first (system PATH precedes user
PATH on Windows), the UI shows a warning naming that folder.

## 5. Scoped environment (the Laragon part)

`%LOCALAPPDATA%\Dotnet\env\dotnet-env.cmd` and `dotnet-env.ps1` prepend the bin folders of
every active version (plus `JAVA_HOME`, `GOROOT`, Python `Scripts`). *Terminal* on the toolbar
(or `dotnet tools --action terminal`) opens a console with this scope, so it always uses the
selected versions regardless of the system PATH.

```powershell
. "$env:LOCALAPPDATA\Dotnet\env\dotnet-env.ps1"   # PowerShell
call "%LOCALAPPDATA%\Dotnet\env\dotnet-env.cmd"    # cmd.exe
```

## Safety

- Only Dotnet-managed installs (under `tools\`) can be uninstalled from Dotnet; discovered
  installs are left to their own installer and drop out on the next sync.
- Downloads: HTTPS only, per-tool host allow-list, Zip-Slip and Zip-Bomb guards.
