#!/usr/bin/env bash
# Usage: scripts/mutants.sh [base]
# Breaks the lines that the branch changed since the base, one small break at a time, and lists the
# breaks that no test catches. cargo-mutants knows no break for some lines, such as the value of a
# constant. A break in the list shows a missing test, or one that makes no difference, so a person
# reads the list and the task passes. It covers src/bridge, src/config, and src/store, because the
# other code has few test seams.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
base=${1:-origin/main}
commit=$(git rev-parse HEAD)
if [[ -n $(git status --porcelain -- src) ]]; then
	echo "mutants: commit the changes in src first, because each run tests the last commit" >&2
	exit 2
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
export work commit
git diff "$base...$commit" -- 'src/*.rs' >"$work/changes.diff"
if [[ ! -s $work/changes.diff ]]; then
	echo "mutants: no Rust code changed since $base"
	exit
fi

# Four runs, each in a worktree of its own. cargo-mutants can also run jobs in parallel, but its
# copy of the build cache loses the permission to execute the build scripts.
# It exits with 2 for a missed change and with 3 for a timeout.
shard() {
	local code=0
	scripts/agents-worktree.sh "$commit" cargo mutants --in-place --in-diff "$work/changes.diff" \
		--file 'src/bridge/**' --file 'src/config/**' --file src/config.rs \
		--file 'src/store/**' --file src/store.rs \
		--test-tool nextest --sharding round-robin --shard "$1/4" --no-shuffle --colors never \
		--output "$work/$1" >"$work/$1.log" 2>&1 || code=$?
	case $code in
	0 | 2 | 3) ;;
	130) exit 130 ;;
	*)
		tail -n 40 "$work/$1.log" >&2
		exit 1
		;;
	esac
}
export -f shard
mkdir "$work"/{0..3}
# xargs, because Bash starts a background job with Ctrl-C ignored, so its worktree would stay.
printf '%s\n' {0..3} | xargs -P 4 -I{} bash -c 'shard "$1"' mutants {}

list() { cat "$work"/*/mutants.out/"$1.txt" 2>/dev/null || true; }
list missed | sort -t: -k1,1 -k2,2n
list timeout | sort -t: -k1,1 -k2,2n | sed 's/$/ (timeout)/'
count() { list "$1" | wc -l; }
if [[ -z $(for kind in missed timeout caught unviable; do list "$kind"; done) ]]; then
	echo "mutants: nothing was tested, because no change since $base is one that cargo-mutants can break in src/bridge, src/config, or src/store"
	exit
fi
echo "mutants: $(count missed) missed, $(count timeout) timed out, $(count caught) caught, $(count unviable) did not compile"
