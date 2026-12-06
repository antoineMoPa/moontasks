#!/usr/bin/env bash
# Dispatch GitHub Actions to build, validate, and publish the checked-out version tag.
# Run again from the same tag to retry after a failure.

set -euo pipefail

# Without a named GLAMOUR_STYLE, gh asks the terminal for its background colour; an answer that
# comes back after gh exits is typed into the shell as `11;rgb:0000/0000/0000;1R`.
export GLAMOUR_STYLE=dark

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if (($# > 0)); then
    echo "usage: scripts/bin-release.sh" >&2
    exit 1
fi

TAG="v$(bash scripts/_internal/version.sh)"
WORKFLOW="release.yml"
if [ -n "$(git status --porcelain)" ]; then
    echo "the worktree must be clean before releasing" >&2
    exit 1
fi
if [ "$(git rev-parse "$TAG^{commit}")" != "$(git rev-parse HEAD)" ]; then
    echo "check out $TAG before releasing it" >&2
    exit 1
fi
if [ "$(gh release view "$TAG" --json isDraft --jq .isDraft)" != true ]; then
    echo "$TAG has no draft release to fill" >&2
    exit 1
fi

sh -n install.sh

gh workflow run "$WORKFLOW" --ref "$TAG"
echo "Release build dispatched for $TAG; follow it with: gh run list --workflow $WORKFLOW"
