#!/usr/bin/env bash
# Usage: scripts/agents-worktree.sh <ref> <command>...
# Runs the command in a throwaway worktree of the ref, with a warm build cache of its own. Both go
# away when the command ends, also after Ctrl-C, so save what you want to keep somewhere else.
set -euo pipefail

if [[ $# -lt 2 ]]; then
	echo "usage: scripts/agents-worktree.sh <ref> <command>..." >&2
	exit 2
fi
ref=$1
shift
commit=$(git rev-parse --verify --quiet "$ref^{commit}") || {
	echo "agents worktree: $ref is not a commit" >&2
	exit 2
}

# The main checkout holds target/, also when this runs in another worktree. The build cache goes
# there, because a copy that shares its blocks works only on the same file system.
checkout=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
mkdir -p "$checkout/target/worktrees"
run=$(mktemp -d "$checkout/target/worktrees/run.XXXXXX")
clean() {
	cd "$checkout"
	git worktree remove --force "$run/tree" 2>/dev/null || true
	rm -rf "$run"
}
trap clean EXIT
trap 'exit 130' INT TERM

git worktree add --quiet --detach "$run/tree" "$commit"
mkdir "$run/target"
if [[ -d $checkout/target/debug ]]; then
	cp -a --reflink=auto "$checkout/target/debug" "$run/target/"
fi
cd "$run/tree"
CARGO_TARGET_DIR=$run/target "$@"
