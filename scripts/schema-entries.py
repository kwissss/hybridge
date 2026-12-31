#!/usr/bin/env python3
"""Fail when an entry of a schema list that a release has is changed, moved, or gone.

Usage: scripts/schema-entries.py [old] [new]

It compares each `MIGRATIONS` at the ref `old`, by default the latest release tag, with the ref
`new`, by default the working tree. New entries at the end pass, and so does the list of the player
history while the old ref does not have it. Without a comparison it exits with 2, so it never passes
on a checkout without tags. It does not fetch: with outdated tags it compares with the latest
release that the checkout knows.
"""

import pathlib
import re
import subprocess
import sys

# The list of hybridge.db, and where an older release holds it.
SCHEMA = "src/store/schema.rs"
OLD_SCHEMA = "src/store.rs"
# The list of player-history.db, which the releases up to 0.3.0 do not have.
HISTORY_SCHEMA = "src/player_history/schema.rs"
RELEASE_TAG = re.compile(r"\d+\.\d+\.\d+")
LIST_START = re.compile(r"\b(?:const|static) MIGRATIONS: &\[&str\] = &\[")
BETWEEN = re.compile(r"(?:\s|//[^\n]*\n)*")
ENTRY = re.compile(r'"((?:[^"\\]|\\.)*)"', re.DOTALL)


class CannotCompare(Exception):
    pass


def git(*args: str) -> str:
    result = subprocess.run(["git", *args], check=False, capture_output=True, text=True)
    if result.returncode != 0:
        raise CannotCompare(result.stderr.strip())
    return result.stdout


def latest_release() -> str:
    tags = [tag for tag in git("tag", "--list").split() if RELEASE_TAG.fullmatch(tag)]
    if not tags:
        raise CannotCompare("no release tag here. Get the tags with git fetch --tags.")
    latest = max(tags, key=lambda tag: [int(part) for part in tag.split(".")])
    return f"refs/tags/{latest}"


def entries(text: str, schema: str, where: str) -> list[str]:
    """The entries without the whitespace around them, which a new entry after one changes."""
    unreadable = CannotCompare(
        f"cannot read MIGRATIONS in {schema} {where}. It needs to be a list of plain string "
        "literals, or scripts/schema-entries.py needs to learn its new form."
    )
    starts = list(LIST_START.finditer(text))
    if len(starts) != 1:
        raise unreadable
    found = []
    at = BETWEEN.match(text, starts[0].end()).end()
    while entry := ENTRY.match(text, at):
        found.append(entry.group(1).strip())
        at = BETWEEN.match(text, entry.end()).end()
        if not text.startswith(",", at):
            break
        at = BETWEEN.match(text, at + 1).end()
    if not found or not text.startswith("];", at):
        raise unreadable
    return found


def entries_at(ref: str, schema: str) -> list[str]:
    places = [HISTORY_SCHEMA] if schema == HISTORY_SCHEMA else [SCHEMA, OLD_SCHEMA]
    for place in places:
        if git("ls-tree", "--name-only", ref, "--", place):
            return entries(git("show", f"{ref}:{place}"), schema, f"at {ref}")
    if schema == HISTORY_SCHEMA:
        return []
    raise CannotCompare(f"no {schema} at {ref}")


def entries_here(schema: str) -> list[str]:
    try:
        text = pathlib.Path(schema).read_text()
    except OSError as err:
        raise CannotCompare(f"cannot read {schema}: {err.strerror}") from err
    return entries(text, schema, "in the working tree")


def problems_of(schema: str, released: list[str], now: list[str]) -> list[str]:
    return [
        f"{schema}: entry {number} moved to {now.index(entry) + 1}."
        if entry in now
        else f"{schema}: entry {number} is changed or gone."
        for number, entry in enumerate(released, 1)
        if now[number - 1 : number] != [entry]
    ]


def main() -> int:
    problems = []
    compared = 0
    try:
        old = sys.argv[1] if len(sys.argv) > 1 else latest_release()
        for schema in [SCHEMA, HISTORY_SCHEMA]:
            released = entries_at(old, schema)
            now = (
                entries_at(sys.argv[2], schema)
                if len(sys.argv) > 2
                else entries_here(schema)
            )
            problems += problems_of(schema, released, now)
            compared += len(released)
    except CannotCompare as err:
        print(f"schema entries: {err}", file=sys.stderr)
        return 2
    old = old.removeprefix("refs/tags/")
    if problems:
        problems.append(
            f"schema entries: {old} has each entry above, and a database that ran it never runs "
            "it again. Put the entry back, and make the change in a new entry at the end of "
            f"MIGRATIONS. If the branch is older than {old}, merge main first. See "
            "docs/standards/database.md."
        )
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"schema entries: no entry of {old} changed ({compared} compared)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
