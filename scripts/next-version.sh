#!/usr/bin/env bash
# Compute the next semantic version for an automatic release.
#
# Rules (see docs/RELEASING.md):
#   * BUMP_INPUT=major|minor|patch forces the bump (workflow_dispatch input).
#   * Otherwise the bump is derived from commits since the last vX.Y.Z tag:
#       major  - "type!:" subject, "BREAKING CHANGE" in a body, or "[major]"
#       minor  - "feat:" / "feat(scope):" subject, or "[minor]"
#       patch  - anything else (fix, perf, refactor, chore, docs, ...)
#   * "[skip release]" / "[no release]" in any commit skips the release (unless forced).
#   * If Cargo.toml [workspace.package] version is higher than the computed one, it wins
#     (lets you jump versions manually).
#   * With no tag yet, the Cargo.toml version is released as-is.
#
# Writes `skip`, `version`, `tag`, `bump`, `previous` and `notes_file` to $GITHUB_OUTPUT
# (or stdout when run locally).
set -euo pipefail

BUMP_INPUT="${BUMP_INPUT:-auto}"
OUT="${GITHUB_OUTPUT:-/dev/stdout}"
NOTES_FILE="${NOTES_FILE:-release-notes.md}"
REPO_URL="${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY:-JackBerck/dotnet}"

emit() { echo "$1=$2" >> "$OUT"; }

git fetch --tags --force --quiet 2>/dev/null || true

CARGO_VERSION=$(sed -n '/^\[workspace\.package\]/,/^\[/ s/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n1)
if [ -z "$CARGO_VERSION" ]; then
  echo "Could not read [workspace.package] version from Cargo.toml" >&2
  exit 1
fi

LAST_TAG=$(git tag --list 'v[0-9]*.[0-9]*.[0-9]*' --sort=-v:refname | head -n1 || true)
if [ -n "$LAST_TAG" ]; then
  RANGE="$LAST_TAG..HEAD"
  BASE="${LAST_TAG#v}"
else
  RANGE="HEAD"
  BASE=""
fi

SUBJECTS=$(git log "$RANGE" --no-merges --format='%s' || true)
BODIES=$(git log "$RANGE" --no-merges --format='%b' || true)

if [ -n "$LAST_TAG" ] && [ -z "$SUBJECTS" ]; then
  echo "No commits since $LAST_TAG - nothing to release."
  emit skip true
  exit 0
fi

if [ "$BUMP_INPUT" = "auto" ] && printf '%s\n%s\n' "$SUBJECTS" "$BODIES" | grep -qiE '\[(skip release|no release)\]'; then
  echo "Release skipped by commit message marker."
  emit skip true
  exit 0
fi

ALL_TEXT=$(printf '%s\n%s\n' "$SUBJECTS" "$BODIES")
if [ "$BUMP_INPUT" != "auto" ]; then
  BUMP="$BUMP_INPUT"
elif echo "$SUBJECTS" | grep -qE '^[a-zA-Z]+(\([^)]*\))?!:' \
  || echo "$ALL_TEXT" | grep -qE 'BREAKING[ -]CHANGE|\[major\]'; then
  BUMP=major
elif echo "$SUBJECTS" | grep -qE '^feat(\([^)]*\))?:' || echo "$ALL_TEXT" | grep -q '\[minor\]'; then
  BUMP=minor
else
  BUMP=patch
fi

if [ -z "$BASE" ]; then
  NEXT="$CARGO_VERSION"
  BUMP="initial"
else
  IFS='.' read -r MAJ MIN PAT <<< "${BASE%%-*}"
  case "$BUMP" in
    major) NEXT="$((MAJ + 1)).0.0" ;;
    minor) NEXT="$MAJ.$((MIN + 1)).0" ;;
    patch) NEXT="$MAJ.$MIN.$((PAT + 1))" ;;
    *) echo "Unknown bump '$BUMP'" >&2; exit 1 ;;
  esac
  # A manually raised Cargo.toml version takes precedence.
  HIGHEST=$(printf '%s\n%s\n' "$NEXT" "$CARGO_VERSION" | sort -V | tail -n1)
  if [ "$HIGHEST" != "$NEXT" ]; then
    echo "Cargo.toml version $CARGO_VERSION is ahead of computed $NEXT - using it."
    NEXT="$HIGHEST"
  fi
fi

TAG="v$NEXT"
if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
  echo "Tag $TAG already exists - skipping release." >&2
  emit skip true
  exit 0
fi

# ---- Release notes grouped by conventional-commit type -------------------------------
section() {
  local title="$1" pattern="$2" lines
  lines=$(echo "$SUBJECTS" | grep -E "$pattern" | sed -E 's/^[a-zA-Z]+\(([^)]*)\)!?: */- **\1:** /; t; s/^[a-zA-Z]+!?: */- /' || true)
  if [ -n "$lines" ]; then
    printf '### %s\n\n%s\n\n' "$title" "$lines"
  fi
}
{
  echo "## Dotnet $TAG"
  echo
  section "Breaking Changes" '^[a-zA-Z]+(\([^)]*\))?!:'
  section "Features" '^feat(\([^)]*\))?:'
  section "Bug Fixes" '^fix(\([^)]*\))?:'
  section "Performance" '^perf(\([^)]*\))?:'
  OTHER=$(echo "$SUBJECTS" | grep -vE '^(feat|fix|perf)(\([^)]*\))?!?:' | grep -vE '^[a-zA-Z]+(\([^)]*\))?!:' | sed 's/^/- /' || true)
  if [ -n "$OTHER" ]; then printf '### Other Changes\n\n%s\n\n' "$OTHER"; fi
  echo "### Downloads"
  echo
  echo "- \`Dotnet-$TAG-win-x64.zip\` - full portable bundle (recommended)"
  echo "- \`dotnet-app.exe\` - desktop app only"
  echo "- \`dotnet.exe\` - command-line interface only"
  echo "- \`checksums.txt\` - SHA-256 of every asset"
  if [ -n "$LAST_TAG" ]; then
    echo
    echo "**Full changelog:** $REPO_URL/compare/$LAST_TAG...$TAG"
  fi
} > "$NOTES_FILE"

echo "Next release: $TAG (bump: $BUMP, previous: ${LAST_TAG:-none})"
emit skip false
emit version "$NEXT"
emit tag "$TAG"
emit bump "$BUMP"
emit previous "${LAST_TAG:-none}"
emit notes_file "$NOTES_FILE"
