#!/usr/bin/env bash

set -euo pipefail

# Without a named GLAMOUR_STYLE, gh asks the terminal for its background colour; an answer that
# comes back after gh exits is typed into the shell as `11;rgb:0000/0000/0000;1R`.
export GLAMOUR_STYLE=dark

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if (($# > 0)); then
    echo "usage: scripts/publish-flow.sh" >&2
    exit 1
fi

if [ -n "$(git status --porcelain)" ]; then
    echo "the worktree must be clean before publishing" >&2
    exit 1
fi

if ! git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' >/dev/null 2>&1; then
    echo "the current branch must have an upstream before publishing" >&2
    exit 1
fi

gh auth status
git push --dry-run --follow-tags

# moon-mux is a workspace of its own, and build-release.sh builds it with --locked. A lockfile
# behind its manifest would fail there, after the tag is pushed.
check_moon_mux_lockfile_is_current() {
    manifest=crates/moon_mux/Cargo.toml
    if ! cargo metadata --locked --format-version 1 --manifest-path "$manifest" >/dev/null; then
        echo "$(dirname "$manifest")/Cargo.lock is stale: run \`cargo check --manifest-path $manifest\` and commit it" >&2
        exit 1
    fi
}
check_moon_mux_lockfile_is_current

# The release version is the crate's, so the bump is a commit on Cargo.toml and its lockfile
# entry, tagged the way the release assets are named.
VERSION="$(bash scripts/_internal/version.sh)"
NEXT_VERSION="$(awk -F. '{ printf "%s.%s.0", $1, $2 + 1 }' <<<"$VERSION")"
echo "Bumping $VERSION to $NEXT_VERSION..."
(
    manifest_tmp="$(mktemp)"
    trap 'rm -f "$manifest_tmp"' EXIT
    awk -v version="$NEXT_VERSION" '
        /^\[/ { in_package = ($0 == "[package]") }
        in_package && /^version = / { $0 = "version = \"" version "\"" }
        { print }
    ' Cargo.toml > "$manifest_tmp"
    cat "$manifest_tmp" > Cargo.toml
)
cargo update --workspace --offline
git commit -am "v$NEXT_VERSION"
# Annotated, since `git push --follow-tags` below skips lightweight tags.
git tag -a "v$NEXT_VERSION" -m "v$NEXT_VERSION"

git push --follow-tags
# A draft until bin-release.sh has every target's archive on it, so install.sh, which reads the
# latest release, never meets one with an archive missing.
gh release create "v$NEXT_VERSION" --verify-tag --draft --title "v$NEXT_VERSION" \
    --notes "moontasks $NEXT_VERSION"
bash scripts/_internal/clean-builds-of-package.sh
bash scripts/bin-release.sh
