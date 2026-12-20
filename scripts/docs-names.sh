#!/usr/bin/env bash
# Usage: scripts/docs-names.sh
# Fails when a backticked code name in the docs no longer appears in src/.
set -euo pipefail

allow_file=.docs-names-allow
docs=(GLOSSARY.md docs/standards/*.md)
problems=()

declare -A words=()
while IFS= read -r word; do
	words[$word]=1
done < <(grep -rhoIE '[A-Za-z_][A-Za-z0-9_]*' src | sort -u)

declare -A allowed=()
if [[ -f $allow_file ]]; then
	while IFS= read -r name; do
		[[ -z $name || $name == \#* ]] || allowed[$name]=1
	done <"$allow_file"
fi

in_src() {
	[[ -n ${words[$1]+set} ]]
}

# Prints "file:line<TAB>span" for each backticked span outside fenced code blocks.
spans() {
	awk '
		/^[[:space:]]*```/ { fenced = !fenced; next }
		fenced { next }
		{
			line = $0
			while (match(line, /`[^`]+`/)) {
				printf "%s:%d\t%s\n", FILENAME, FNR, substr(line, RSTART + 1, RLENGTH - 2)
				line = substr(line, RSTART + RLENGTH)
			}
		}
	' "$@"
}

ident='[A-Za-z_][A-Za-z0-9_]*'
while IFS=$'\t' read -r place span; do
	if [[ -n ${allowed[$span]+set} ]]; then
		continue
	fi

	# A game command: the code sends it without the slash, as "g setrank ..." or "g members".
	if [[ $span =~ ^/g\ ([a-z][a-z\ ]*)$ ]]; then
		command=${BASH_REMATCH[1]}
		if ! grep -rqE "\"g ${command}[\" {]" src; then
			problems+=("$place: the game command \`$span\` is not sent as \"g $command\" anywhere in src/.")
		fi
		continue
	fi

	# A file path, a slash command, or a file name.
	if [[ $span == */* || $span =~ \.(rs|md|toml|json|sh|pkl|ya?ml|db)$ ]]; then
		continue
	fi

	# A setting key, which src/ holds as a quoted string.
	if [[ $span =~ ^[a-z_]+(\.[a-z_]+)+$ ]]; then
		if ! grep -rqF "\"$span\"" src; then
			problems+=("$place: the setting key \`$span\` does not appear as \"$span\" in src/.")
		fi
		continue
	fi

	# A Rust name, a path of them, a macro (pages!), or a call (all()).
	if [[ ! $span =~ ^$ident(::$ident)*(!|\(\))?$ ]]; then
		continue
	fi
	name=${span%!}
	name=${name%()}
	# An environment variable of the bridge, which the code builds from its setting key.
	if [[ $name == *__* ]]; then
		continue
	fi
	# A plain word, such as `embed` or `k`, or a single letter, such as `M`.
	if [[ $name =~ ^[a-z][a-z0-9]*$ || $name =~ ^[A-Z]$ ]]; then
		continue
	fi
	IFS=: read -ra segments <<<"${name//::/:}"
	for segment in "${segments[@]}"; do
		if ! in_src "$segment"; then
			problems+=("$place: \`$span\` names \`$segment\`, which does not appear in src/.")
			break
		fi
	done
done < <(spans "${docs[@]}")

if ((${#problems[@]} > 0)); then
	printf '%s\n' "${problems[@]}" >&2
	echo "docs names: change each name above to the name the code uses now, or reword the text. If the name is not code, add it to $allow_file." >&2
	exit 1
fi
