#!/usr/bin/env bash
# Usage: scripts/agents-worktree.sh <branch>
#        scripts/agents-worktree.sh <ref> <command>...
# With only a branch, makes a worktree of it that stays, with a warm build cache, and prints the
# paths of both. A worktree or cache that exists is kept as it is. agents-clean.sh removes them.
# With a command, runs it in a throwaway worktree of the ref, with a warm build cache of its own.
# Both go away when the command ends, also after Ctrl-C, so save what you want to keep somewhere
# else.
set -euo pipefail

if [[ $# -lt 1 ]]; then
	echo "usage: scripts/agents-worktree.sh <branch> | <ref> <command>..." >&2
	exit 2
fi
# The main checkout holds target/, also when this runs in another worktree. The build cache goes
# there, because a copy that shares its blocks works only on the same file system.
checkout=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")

# Copies the build cache of the main checkout into the folder, or says why there is none and fails.
copy_cache() {
	if [[ ! -d $checkout/target/debug ]]; then
		echo "no cache: $checkout/target/debug does not exist" >&2
		return 1
	fi
	echo probe >"$1/probe"
	if ! cp --reflink=always "$1/probe" "$1/copy" 2>/dev/null; then
		rm -f "$1/probe" "$1/copy"
		echo "no cache: the file system of $checkout/target has no reflinks, and a full copy is too large" >&2
		return 1
	fi
	rm "$1/probe" "$1/copy"
	cp -a --reflink=always "$checkout/target/debug" "$1/"
}

if [[ $# -eq 1 ]]; then
	branch=$1
	git rev-parse --verify --quiet "refs/heads/$branch" >/dev/null || {
		echo "agents worktree: $branch is not a branch" >&2
		exit 2
	}
	worktree=$(git worktree list --porcelain |
		awk -v ref="branch refs/heads/$branch" '/^worktree /{path = substr($0, 10)} $0 == ref {print path}')
	if [[ $worktree == "$checkout" ]]; then
		printf 'worktree: %s\nCARGO_TARGET_DIR=%s\n' "$checkout" "$checkout/target"
		exit
	fi
	# Git still lists a worktree whose folder is gone, for example from a tmpfs after a reboot.
	if [[ -n $worktree && ! -d $worktree ]]; then
		git worktree remove "$worktree"
		worktree=
	fi
	# agents-clean.sh looks for the cache under the same name.
	name=${branch//\//+}
	if [[ -z $worktree ]]; then
		worktree=$checkout/.claude/worktrees/$name
		git worktree add --quiet "$worktree" "$branch"
	fi
	echo "worktree: $worktree"

	cache=$checkout/target/worktrees/$name
	if [[ ! -d $cache ]]; then
		mkdir -p "$checkout/target/worktrees"
		# The copy gets its name once it is complete, so a stopped copy never counts as a cache.
		new=$(mktemp -d "$checkout/target/worktrees/new.XXXXXX")
		trap 'rm -rf "$new"' EXIT
		trap 'exit 130' INT TERM
		copy_cache "$new" || exit 0
		mv -T "$new" "$cache"
	fi
	echo "CARGO_TARGET_DIR=$cache"
	exit
fi

ref=$1
shift
commit=$(git rev-parse --verify --quiet "$ref^{commit}") || {
	echo "agents worktree: $ref is not a commit" >&2
	exit 2
}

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
copy_cache "$run/target" || true
cd "$run/tree"
CARGO_TARGET_DIR=$run/target "$@"
