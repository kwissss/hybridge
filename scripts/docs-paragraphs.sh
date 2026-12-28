#!/usr/bin/env bash
# Usage: scripts/docs-paragraphs.sh [file]...
# Fails when a paragraph or a list item of the README or of a user docs page has more than four
# sentences, as docs/standards/words.md says.
set -euo pipefail

if (($# == 0)); then
	set -- README.md docs/*.md
fi

long=$(awk -v max=4 '
	function check(rest, count) {
		rest = text
		# A lowercase letter after the period means an abbreviation inside the sentence.
		count = 1 + gsub(/[.?!]["`)*_]* +[^a-z ]/, "", rest)
		if (count > max) printf "%s:%d: a paragraph has %d sentences, and the limit is %d.\n", file, line, count, max
		text = ""
	}
	FNR == 1 { check(); file = FILENAME; code = 0 }
	/^ *```/ { check(); code = !code; next }
	code || /^[ >]*$/ || /^ *[|#]/ { check(); next }
	/^ *([-*]|[0-9]+\.) / { check(); sub(/^ *([-*]|[0-9]+\.) +/, "") }
	{ if (text == "") line = FNR; text = text (text == "" ? "" : " ") $0 }
	END { check() }
' "$@")
if [[ -n $long ]]; then
	printf '%s\n' "$long" >&2
	echo "docs-paragraphs: split the paragraph, make steps a numbered list, or cut what the reader does not need." >&2
	exit 1
fi
