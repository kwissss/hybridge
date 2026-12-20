#!/usr/bin/env python3
"""Fail a guild rank that goes into Discord Markdown through as_str.

Usage: scripts/rank-text.py [folder]

A `format!` whose text holds Markdown makes Discord text, so a rank in it goes through
`Display`, which escapes it. `Rank::as_str` is for plain text only.
"""

import pathlib
import re
import sys

MARKDOWN = re.compile(r"\*\*|__|(?:^|\\n)\s*(?:#{1,3}|-#|>) ")
PLAIN_RANK = re.compile(r"Rank::as_str|\brank(?:\.\w+)*\.as_str\(\)")


def literal_end(text: str, start: int) -> int:
    """The index after the string literal that starts at `start`."""
    at = start + 1
    while text[at] != '"':
        at += 2 if text[at] == "\\" else 1
    return at + 1


def call_end(text: str, start: int) -> int:
    """The index after the parenthesis that closes the one at `start`."""
    depth = 0
    at = start
    while at < len(text):
        char = text[at]
        if char == '"':
            at = literal_end(text, at)
            continue
        if char == "'" and text[at + 1] == "\\":
            at = text.index("'", at + 2) + 1
            continue
        if char == "'" and text[at + 2 : at + 3] == "'":
            at += 3
            continue
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
            if depth == 0:
                return at + 1
        at += 1
    return at


def problems(path: pathlib.Path) -> list[str]:
    text = path.read_text()
    found = []
    for call in re.finditer(r"\bformat!\(\s*", text):
        if not text.startswith('"', call.end()):
            continue
        end = literal_end(text, call.end())
        args = text[end : call_end(text, call.start() + len("format!"))]
        if MARKDOWN.search(text[call.end() + 1 : end - 1]) and PLAIN_RANK.search(args):
            line = text.count("\n", 0, call.start()) + 1
            found.append(
                f"{path}:{line}: a rank goes into Discord Markdown through as_str. "
                'Take it through Display, as format!("**{rank}**") does.'
            )
    return found


def main() -> int:
    folder = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "src")
    found = [
        problem for path in sorted(folder.rglob("*.rs")) for problem in problems(path)
    ]
    print("\n".join(found), file=sys.stderr, end="\n" if found else "")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
