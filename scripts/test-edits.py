#!/usr/bin/env python3
"""Fail when a branch changes or removes a line of an existing test.

Usage: scripts/test-edits.py <base>

It compares the working tree with the merge base of <base> and HEAD, and prints each line of a
test file, a snapshot, or a `mod tests` block that the branch changed or removed. A wider
visibility, such as `fn feed` to `pub(super) fn feed`, passes, so a new test can share a helper.
"""

import re
import subprocess
import sys

HUNK = re.compile(r"^@@ -(\d+)")
TEST_FILE = re.compile(r"(^|/)tests/|tests\.rs$|\.snap$|\.proptest-regressions$")
TEST_BLOCK = re.compile(r"^#\[cfg\(test\)\]\nmod \w+ \{$", re.MULTILINE)
VISIBILITY = re.compile(r"^(\s*)pub(?:\([a-z]+\))? ")


def git(*args: str) -> str:
    return subprocess.run(
        ["git", *args], check=True, capture_output=True, text=True
    ).stdout


def tests_from(path: str, old: str) -> int | None:
    """The first line that belongs to the tests of the file, or None without tests."""
    if TEST_FILE.search(path):
        return 1
    block = TEST_BLOCK.search(old)
    return old.count("\n", 0, block.start()) + 1 if block else None


def edits(base: str, path: str) -> list[str]:
    start = tests_from(path, git("show", f"{base}:{path}"))
    if start is None:
        return []
    diff = git("diff", "--no-renames", "--unified=0", base, "--", path).splitlines()
    hunks = [at for at, line in enumerate(diff) if HUNK.match(line)]
    lines = diff[hunks[0] :] if hunks else []
    widened = {
        VISIBILITY.sub(r"\1", line[1:])
        for line in lines
        if line.startswith("+") and VISIBILITY.match(line[1:])
    }
    found = []
    number = 0
    for line in lines:
        if hunk := HUNK.match(line):
            number = int(hunk.group(1))
        elif line.startswith("-"):
            text = line[1:]
            if number >= start and text.strip() and text not in widened:
                found.append(f"{path}:{number}: {text.strip()}")
            number += 1
    return found


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: scripts/test-edits.py <base>", file=sys.stderr)
        return 2
    base = git("merge-base", sys.argv[1], "HEAD").strip()
    changed = git(
        "diff", "--no-renames", "--name-only", "--diff-filter=MD", base, "--", "src"
    )
    found = [edit for path in changed.splitlines() for edit in edits(base, path)]
    if found:
        print("\n".join(found), file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
