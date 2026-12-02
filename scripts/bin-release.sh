#!/usr/bin/env bash
# bin-release.sh - fills the draft release of the checked-out version tag and publishes it. This
# machine builds its own target and uploads it; GitHub Actions (.github/workflows/release.yml)
# builds the others. Nothing is published until every archive is on the draft and checks out.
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
# Every archive the release carries, as the program it holds; install.sh downloads one of these
# for each target.
ARCHIVES=(
    "moontasks:moon"
    "moon-mux:moon-mux"
)
TARGET_TRIPLES=(
    "aarch64-apple-darwin"
    "x86_64-unknown-linux-gnu"
    "aarch64-unknown-linux-gnu"
)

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

LOCAL_TARGET="$(bash scripts/_internal/host-target.sh)"
bash scripts/_internal/build-release.sh "$LOCAL_TARGET"
gh release upload "$TAG" "target/release-artifacts/$TAG/"*"-${LOCAL_TARGET}.tar.gz"* --clobber

find_newest_release_run_id() {
    # GitHub's --branch and --event filters can miss a fresh run, so filter on headBranch here.
    gh run list --workflow "$WORKFLOW" --limit 20 \
        --json databaseId,headBranch \
        --jq "[.[] | select(.headBranch == \"$TAG\")][0].databaseId // \"\""
}

previous_run_id="$(find_newest_release_run_id)"
dispatch_output="$(gh workflow run "$WORKFLOW" --ref "$TAG" -f local_target="$LOCAL_TARGET" 2>&1)"
echo "$dispatch_output"
# Recent gh prints the run's URL; older gh does not, so then the run is the newest once it is
# not the one that was newest before.
run_id="$(printf '%s\n' "$dispatch_output" | sed -n 's|.*/actions/runs/\([0-9][0-9]*\).*|\1|p' | head -n 1)"
if [ -z "$run_id" ]; then
    run_id="$previous_run_id"
    for _ in $(seq 60); do
        run_id="$(find_newest_release_run_id)"
        [ "$run_id" != "$previous_run_id" ] && break
        sleep 2
    done
fi
if [ -z "$run_id" ] || [ "$run_id" = "$previous_run_id" ]; then
    echo "the $WORKFLOW run did not appear; $TAG stays a draft" >&2
    exit 1
fi
gh run watch "$run_id" --exit-status

# Into an empty folder, so a file left from an earlier attempt cannot stand in for a missing upload.
downloaded_dir="target/release-artifacts/$TAG/downloaded"
rm -rf "$downloaded_dir"
gh release download "$TAG" --dir "$downloaded_dir"
for target_triple in "${TARGET_TRIPLES[@]}"; do
    for archive in "${ARCHIVES[@]}"; do
        archive_name="${archive%%:*}-${target_triple}.tar.gz"
        program="${archive#*:}"
        (cd "$downloaded_dir" && shasum -a 256 -c "$archive_name.sha256")
        if [ "$(tar -tzf "$downloaded_dir/$archive_name")" != "$program" ]; then
            echo "$archive_name holds something other than just $program" >&2
            exit 1
        fi
    done
done

gh release edit "$TAG" --draft=false --latest
echo "Release ready: $TAG"
