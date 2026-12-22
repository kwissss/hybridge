#!/usr/bin/env bash
# Usage: scripts/agents-clean.sh <integration branch> <finished branch>...
# Removes the worktree of each finished branch, and the branch. It names its branches, because
# the worktree of an agent that has only started also looks merged.
set -euo pipefail

if [[ $# -lt 2 ]]; then
	echo "usage: scripts/agents-clean.sh <integration branch> <finished branch>..." >&2
	exit 2
fi
integration=$1
shift
git rev-parse --verify --quiet "refs/heads/$integration" >/dev/null || {
	echo "agents clean: $integration is not a branch" >&2
	exit 2
}

kept=0
keep() {
	echo "kept $1: $2" >&2
	kept=1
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
	worktree=$(git worktree list --porcelain |
		awk -v ref="branch refs/heads/$branch" '/^worktree /{path = substr($0, 10)} $0 == ref {print path}')
	if [[ -n $worktree ]]; then
		if [[ $worktree != */.claude/worktrees/* ]]; then
			keep "$branch" "checked out in $worktree, which is no agent worktree"
			continue
		fi
		if [[ -n $(git -C "$worktree" status --porcelain) ]]; then
			keep "$branch" "uncommitted files in $worktree"
			continue
		fi
		git worktree unlock "$worktree" 2>/dev/null || true
		git worktree remove "$worktree"
		# The branch that the worktree started on, which the agent left for its own.
		start=worktree-$(basename "$worktree")
		if git merge-base --is-ancestor "refs/heads/$start" "$integration" 2>/dev/null; then
			git branch --quiet -D "$start"
		fi
	fi
	git branch --quiet -D "$branch"
	echo "removed $branch"
done
exit "$kept"
