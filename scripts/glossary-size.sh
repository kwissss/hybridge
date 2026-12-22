#!/usr/bin/env bash
# Usage: scripts/glossary-size.sh
# Fails when GLOSSARY.md is larger than an agent should read whole.
set -euo pipefail

max=40000
size=$(wc -c <GLOSSARY.md)
if ((size > max)); then
	echo "glossary size: GLOSSARY.md has $size bytes, and the limit is $max. An entry says what its term means and which words to avoid, in one to three sentences. Move a rule on how a feature behaves to docs/standards/ or to a comment of the module that owns it." >&2
	exit 1
fi
