#!/usr/bin/env python3
"""Fail code that decides something by the name of one command.

Usage: scripts/command-names.py [root]

A command keeps its rules in its `Definition`, so other code reads a field of it. A comparison of
a name with one command, such as `definition.name == LINK.name`, is listed in `REVIEWED` with its
reason. Each entry allows one comparison, so a second one in the same file fails too.
"""

import collections
import pathlib
import re
import sys

REVIEWED = {
    "src/bridge/chat_authors.rs LINK": "only /link has a code, whose waiting reply it answers",
}

COMMAND = r"(?:\w+::)*([A-Z][A-Z0-9_]*)\.name\b"
BY_NAME = re.compile(
    rf"\.name\s*[!=]=\s*{COMMAND}"
    rf"|{COMMAND}\s*[!=]="
    r'|\bdefinition\.name\s*[!=]=\s*"([^"]*)"'
    r"|\bmatch\s+(?:\w+\.)*(definition\.name)\b"
)


def main() -> int:
    root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    found = collections.defaultdict(list)
    for path in sorted((root / "src").rglob("*.rs")):
        file = path.relative_to(root)
        if file.stem.endswith("tests") or "tests" in file.parts:
            continue
        text = path.read_text()
        for match in BY_NAME.finditer(text):
            command = next(group for group in match.groups() if group is not None)
            line = text.count("\n", 0, match.start()) + 1
            found[f"{file.as_posix()} {command}"].append(f"{file.as_posix()}:{line}")
    problems = [
        f"{', '.join(places)}: decides by the name of a command. Put the rule in a field of "
        "Definition and read it here, or list the one comparison in REVIEWED in "
        "scripts/command-names.py with its reason. See Commands in docs/standards/code.md."
        for key, places in found.items()
        if key not in REVIEWED or len(places) > 1
    ]
    problems += [
        f"scripts/command-names.py: {key} is in REVIEWED but no longer in the code, so its "
        "entry goes."
        for key in REVIEWED
        if key not in found
    ]
    print("\n".join(problems), file=sys.stderr, end="\n" if problems else "")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
