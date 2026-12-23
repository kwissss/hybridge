#!/usr/bin/env bash
# Usage: scripts/agents-clean.sh <integration branch> [<finished branch>...]
# Removes the worktree and the build cache of each finished branch, and the branch. It names its
# branches, because the worktree of an agent that has only started also looks merged. Removes the
# worktree and the cache of the integration branch too, but not the branch, once it is merged into
# origin/main or pushed.
set -euo pipefail

if [[ $# -lt 1 ]]; then
	echo "usage: scripts/agents-clean.sh <integration branch> [<finished branch>...]" >&2
	exit 2
fi
integration=$1
shift
git rev-parse --verify --quiet "refs/heads/$integration" >/dev/null || {
	echo "agents clean: $integration is not a branch" >&2
	exit 2
}
checkout=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
# The current folder can be in a worktree that goes away.
cd "$checkout"

kept=0
keep() {
	echo "kept $1: $2" >&2
	kept=1
}

worktree_of() {
	git worktree list --porcelain |
		awk -v ref="branch refs/heads/$1" '/^worktree /{path = substr($0, 10)} $0 == ref {print path}'
}

# The name that agents-worktree.sh gives the cache.
cache_of() {
	echo "$checkout/target/worktrees/${1//\//+}"
}

# Removes the worktree and the cache of a branch, or says why it keeps them and fails.
remove_worktree() {
	local branch=$1 worktree start
	worktree=$(worktree_of "$branch")
	if [[ -n $worktree ]]; then
		if [[ $worktree != */.claude/worktrees/* ]]; then
			keep "$branch" "checked out in $worktree, which is no agent worktree"
			return 1
		fi
		if [[ -n $(git -C "$worktree" status --porcelain) ]]; then
			keep "$branch" "uncommitted files in $worktree"
			return 1
		fi
		git worktree unlock "$worktree" 2>/dev/null || true
		# The callers test the result of this function, which turns off set -e in it.
		git worktree remove "$worktree" || exit
		# The branch that the worktree started on, which the agent left for its own.
		start=worktree-$(basename "$worktree")
		if git merge-base --is-ancestor "refs/heads/$start" "$integration" 2>/dev/null; then
			git branch --quiet -D "$start"
		fi
	fi
	rm -rf "$(cache_of "$branch")"
}

# A squash merge leaves the branch outside the history of main, so this asks whether a merge would
# still change main.
merged_or_pushed() {
	git merge-base --is-ancestor "$integration" "refs/remotes/origin/$integration" 2>/dev/null ||
		[[ $(git merge-tree --write-tree origin/main "$integration" 2>/dev/null) == "$(git rev-parse 'origin/main^{tree}')" ]]
}

for branch in "$@"; do
	if ! git rev-parse --verify --quiet "refs/heads/$branch" >/dev/null; then
		keep "$branch" "not a branch"
		continue
	fi
	if [[ $branch == "$integration" ]]; then
		keep "$branch" "the integration branch"
		continue
	fi
	if ! git merge-base --is-ancestor "$branch" "$integration"; then
		keep "$branch" "not merged into $integration"
		continue
	fi
	remove_worktree "$branch" || continue
	git branch --quiet -D "$branch"
	echo "removed $branch"
done

if [[ -n $(worktree_of "$integration") || -d $(cache_of "$integration") ]]; then
	if ! merged_or_pushed; then
		keep "$integration" "not merged into origin/main and not pushed"
	elif remove_worktree "$integration"; then
		echo "removed the worktree of $integration"
	fi
fi
exit "$kept"
