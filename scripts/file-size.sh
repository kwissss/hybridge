#!/usr/bin/env bash
# Usage: scripts/file-size.sh [base], where base defaults to origin/main.
set -euo pipefail

config=.file-size.json
base=${1:-origin/main}
bytes_per_token=4

if ! git rev-parse --verify --quiet "$base^{commit}" >/dev/null; then
	echo "file size: $base is not a commit" >&2
	exit 2
fi

# A broken configuration would measure no files, so it fails the check.
valid='select(type == "object" and (keys == ["extensions", "max_bytes", "skip"])
	and (.max_bytes | type == "number" and . > 0)
	and all(.extensions, .skip; type == "array" and all(.[]; type == "string" and . != "")))'
if ! now=$(jq --compact-output --exit-status "$valid" "$config"); then
	echo "file size: $config needs exactly max_bytes above 0, and extensions and skip as lists of names" >&2
	exit 2
fi
max=$(jq '.max_bytes' <<<"$now")
mapfile -t extensions < <(jq --raw-output '.extensions[]' <<<"$now")
mapfile -t skips < <(jq --raw-output '.skip[]' <<<"$now")
problems=()

if was=$(git show "$base:$config" 2>/dev/null); then
	if ! was=$(jq --compact-output --exit-status "$valid" <<<"$was"); then
		echo "file size: $config at $base is not valid" >&2
		exit 2
	fi
	looser=$(jq --raw-output --null-input --argjson now "$now" --argjson was "$was" --arg config "$config" '
		(if $now.max_bytes > $was.max_bytes then "\($config): max_bytes grew from \($was.max_bytes) to \($now.max_bytes)." else empty end),
		(($now.skip - $was.skip)[] | "\($config): skip has the new entry \(.)."),
		(($was.extensions - $now.extensions)[] | "\($config): extensions lost the entry \(.).")')
	if [[ -n $looser ]]; then
		mapfile -t looser <<<"$looser"
		problems+=("${looser[@]}" "$config: only a maintainer makes the limit looser, by hand. Take the change back, and move code out of the file that is too large. If the file is generated or the move needs design, stop and ask the maintainer. See \"File size\" in docs/standards/code.md.")
	fi
else
	echo "file size: no $config at $base, so the check of the limit itself is skipped"
fi

covers() {
	local file=$1 extension skip
	for skip in "${skips[@]}"; do
		if [[ $file == "$skip" || ($skip == */ && $file == "$skip"*) ]]; then
			return 1
		fi
	done
	for extension in "${extensions[@]}"; do
		[[ $file == *"$extension" ]] && return 0
	done
	return 1
}

# A CRLF line end counts as one byte.
size_of() {
	tr -d '\r' | wc -c
}

declare -A renamed_from
while IFS= read -r -d '' _ && IFS= read -r -d '' from && IFS= read -r -d '' to; do
	renamed_from[$to]=$from
done < <(git diff --name-status -M -z --diff-filter=R "$base" --)

oversized=0
while IFS= read -r -d '' file; do
	if [[ ! -f $file ]] || ! covers "$file"; then
		continue
	fi
	size=$(size_of <"$file")
	if ((size <= max)); then
		continue
	fi
	old=${renamed_from[$file]:-$file}
	limit="The limit in $config is $max bytes, about $((max / bytes_per_token)) tokens."
	if [[ $(git cat-file -t "$base:$old" 2>/dev/null) != blob ]]; then
		problems+=("$file: a new file of $size bytes. $limit")
		oversized=1
	elif before=$(git show "$base:$old" | size_of) && ((before <= max)); then
		problems+=("$file: grew from $before to $size bytes. $limit")
		oversized=1
	fi
done < <(git ls-files -z --cached --others --exclude-standard)

if ((oversized)); then
	problems+=("file size: an agent reads a whole file, so a large file fills its context. Move code out of each file above, in a commit of its own that only moves code:
  1. Move one whole responsibility: the functions and types that are used together, not only the lines that you added.
  2. Move it to a module next to the file, whose name fits and that stays under the limit. If there is none, make a new module.
  3. Name the module for what it holds, in the words of GLOSSARY.md.
  4. If the move needs a new folder or makes a private item public, stop and ask the maintainer.
A generated file needs an entry in \"skip\" of $config, which only a maintainer adds: ask. See \"File size\" in docs/standards/code.md.")
fi

if ((${#problems[@]} > 0)); then
	printf '%s\n' "${problems[@]}" >&2
	exit 1
fi
