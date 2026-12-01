# Releasing Dotnet

Releases are fully automatic. Every push to `master` runs CI; when **all checks are green**
the pipeline computes the next version, tags the commit and publishes a GitHub Release with
the downloadable files attached. Other branches never release.

Pipeline file: [`.github/workflows/ci.yml`](../.github/workflows/ci.yml)
Version logic: [`scripts/next-version.sh`](../scripts/next-version.sh)

```
push to master ──► fmt ─┐
                   clippy ├─► all green? ──► next-version.sh ──► build + package ──► tag vX.Y.Z + GitHub Release
                   tests ─┘
pull request ────► fmt + clippy + tests + package check (artifact only, no release)
```

## How the version is chosen

The bump is derived from the commit messages since the last `vX.Y.Z` tag, using
[Conventional Commits](https://www.conventionalcommits.org/):

| Commits since last tag contain...                               | Bump      | Example            |
|-----------------------------------------------------------------|-----------|--------------------|
| `type!:` subject, `BREAKING CHANGE` in the body, or `[major]`   | **major** | `1.4.2` → `2.0.0`  |
| a `feat:` / `feat(scope):` subject, or `[minor]`                | **minor** | `1.4.2` → `1.5.0`  |
| anything else (`fix`, `perf`, `refactor`, `chore`, `docs`, ...) | **patch** | `1.4.2` → `1.4.3`  |

The highest matching rule wins. Examples:

```text
fix(tools): handle missing nvm folder          -> patch
feat(ui): Windows 7 style dashboard            -> minor
refactor(api)!: rename /api/tools endpoints    -> major
chore: bump deps [minor]                        -> minor (forced by marker)
docs: typo [skip release]                       -> no release
```

### Overrides

- **Force a bump**: Actions → *CI / Release* → *Run workflow* → choose `patch`, `minor` or `major`.
- **Skip a release**: put `[skip release]` (or `[no release]`) in any commit message.
  `[skip ci]` skips the whole pipeline (GitHub built-in).
- **Jump to a specific version**: raise `version` under `[workspace.package]` in `Cargo.toml`
  (e.g. to `2.0.0`). If it is higher than the computed version, it is used as-is.
- Pushes that only touch Markdown, `docs/` or `LICENSE` do not run the pipeline.

The workflow stamps the computed version into `Cargo.toml` inside the runner before building,
so `dotnet --version` and the app's *Settings → About* show the released version. The commit
itself is not modified (no bot commits on `master`).

## Release assets

| File                          | Contents                                              |
|-------------------------------|-------------------------------------------------------|
| `Dotnet-vX.Y.Z-win-x64.zip`   | Portable bundle: app, CLI, icon, README, LICENSE      |
| `dotnet-app.exe`              | Desktop app only                                      |
| `dotnet.exe`                  | CLI only                                              |
| `checksums.txt`               | SHA-256 of the files above                            |

Release notes are generated from the commit subjects, grouped into *Breaking Changes*,
*Features*, *Bug Fixes*, *Performance* and *Other Changes*, with a compare link to the
previous tag.

## Dry run locally

```bash
bash scripts/next-version.sh                 # prints the next tag and writes release-notes.md
BUMP_INPUT=major bash scripts/next-version.sh
pwsh ./scripts/package-release.ps1 -Version 1.2.3 -NoSystemIntegration
```

> `package-release.ps1` stops running `dotnet-app.exe` processes before copying files.

## Repository settings checklist

- *Settings → Actions → General → Workflow permissions*: **Read and write** (the release job
  needs `contents: write`; the workflow requests it explicitly).
- Optional: protect `master` and require the `Formatting`, `Clippy` and `Tests` checks on PRs.
