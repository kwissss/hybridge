#!/usr/bin/env bash
# Usage: scripts/glossary.sh
# Fails when GLOSSARY.md is larger than an agent should read whole, or when an entry says more
# than what its term means.
set -euo pipefail

max_bytes=32000
max_sentences=3
problems=()

size=$(wc -c <GLOSSARY.md)
if ((size > max_bytes)); then
	problems+=("GLOSSARY.md has $size bytes, and the limit is $max_bytes.")
fi

# A lowercase letter after the period means an abbreviation or a quote inside the sentence.
entries=$(awk -v max="$max_sentences" '
	function check(rest, count) {
		avoided = 0
		if (term == "") return
		rest = text
		count = 1 + gsub(/[.?!]["`)*_]* +[^a-z ]/, "", rest)
		if (count > max) printf "GLOSSARY.md:%d: %s has %d sentences, and the limit is %d.\n", line, term, count, max
		term = text = ""
	}
	/^\*\*.*\*\*:$/ { check(); term = substr($0, 3, length($0) - 5); line = NR; next }
	/^\*\*/ { check(); printf "GLOSSARY.md:%d: a term stands alone on its line, as **Term**:\n", NR; next }
	/^#/ { check(); next }
	/^_Avoid_/ { check(); avoided = 1; next }
	avoided && /./ { printf "GLOSSARY.md:%d: the _Avoid_ line is the last line of an entry.\n", NR; next }
	term != "" { text = text (text == "" ? "" : " ") $0 }
	END { check() }
' GLOSSARY.md)
if [[ -n $entries ]]; then
	problems+=("$entries")
fi

if ((${#problems[@]} > 0)); then
	printf '%s\n' "${problems[@]}" >&2
	echo "glossary: an entry says what its term means and which words to avoid. Move a rule on how a feature behaves to docs/standards/ or to a comment of the module that owns it." >&2
	exit 1
fi
