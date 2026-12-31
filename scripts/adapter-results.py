#!/usr/bin/env python3
"""Fail an adapter function that turns a failed call into an Option without a review.

Usage: scripts/adapter-results.py [root]

An adapter result keeps a failed call apart from an empty answer. A function that returns an
`Option` and calls `.ok()` can give the same `None` for both, so each one is listed in
`REVIEWED` with the reason why its `None` cannot be mistaken.
"""

import pathlib
import re
import sys

# The adapters, and the core's parsers of API answers.
SCOPE = [
    "src/discord",
    "src/store",
    "src/store.rs",
    "src/answer_body.rs",
    "src/api.rs",
    "src/heads.rs",
    "src/effects.rs",
    "src/effects/run.rs",
    "src/minecraft.rs",
    "src/minecraft",
    "src/networth.rs",
    "src/networth",
    "src/microsoft_login.rs",
    "src/bridge/guild_api.rs",
    "src/bridge/directory.rs",
    "src/bridge/lookups.rs",
    "src/bridge/player_api.rs",
    "src/bridge/hypixel_news.rs",
    "src/bridge/skyblock_election.rs",
]

REVIEWED = {
    "src/api.rs rate_limit": "missing and unreadable headers both mean no known limit",
    "src/api.rs number": "missing and unreadable headers both mean no header",
    "src/networth.rs prices_of": "a table without a price counts as a failed read too",
    "src/networth.rs items_of": "a table without an item counts as a failed read too",
    "src/store.rs discord_id": "a stored ID that is not a Discord ID is no ID",
    "src/discord/post.rs head_emojis": "an empty list is Some, so None is a failure",
    "src/discord/post.rs upload_emoji": "an uploaded emoji always has an ID",
    "src/discord/panel.rs server_access": "None means the cache cannot tell the access",
    "src/discord/application.rs id": "an application always has an ID",
    "src/microsoft_login.rs parse_token_cache": "an unreadable token needs a new login",
    "src/minecraft/location.rs server_name": "None means an unreadable body, which the caller warns about and skips",
    "src/minecraft/menu.rs click": "None means no menu or item to click, and no menu has a slot past an i16",
    "src/bridge/directory.rs player_of": "a 200 answer always names a player",
    "src/bridge/directory.rs players_of": "an answer with no player is an empty list",
    "src/bridge/player_api.rs museums_of": "an answer with no museum is an empty map",
}

OPTION_FN = re.compile(r"\bfn (\w+)\b[^{;]*?->\s*Option<", re.DOTALL)


def body_end(text: str, start: int) -> int:
    """The index after the brace that closes the one at `start`."""
    depth = 0
    for at in range(start, len(text)):
        if text[at] == "{":
            depth += 1
        elif text[at] == "}":
            depth -= 1
            if depth == 0:
                return at + 1
    return len(text)


def tests(path: pathlib.Path) -> bool:
    return path.stem.endswith("tests") or "tests" in path.parts


def functions(root: pathlib.Path) -> list[tuple[str, str, int]]:
    """Each in-scope function that returns an Option and calls `.ok()`: path, name, line."""
    found = []
    for scope in SCOPE:
        target = root / scope
        paths = [target] if target.is_file() else sorted(target.rglob("*.rs"))
        for path in paths:
            if tests(path.relative_to(root)):
                continue
            text = path.read_text()
            for match in OPTION_FN.finditer(text):
                open_brace = text.find("{", match.end())
                if ".ok()" in text[open_brace : body_end(text, open_brace)]:
                    line = text.count("\n", 0, match.start()) + 1
                    found.append(
                        (path.relative_to(root).as_posix(), match.group(1), line)
                    )
    return found


def main() -> int:
    root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    found = functions(root)
    problems = [
        f"{path}:{line}: {name} turns a failed call into None with .ok(). Return a Result or "
        "an enum that keeps the failure apart, or list it in REVIEWED in "
        "scripts/adapter-results.py with the reason why its None cannot be mistaken."
        for path, name, line in found
        if f"{path} {name}" not in REVIEWED
    ]
    seen = {f"{path} {name}" for path, name, _ in found}
    problems += [
        f"scripts/adapter-results.py: {key} is in REVIEWED but no longer calls .ok() in a "
        "function that returns an Option, so its entry goes."
        for key in REVIEWED
        if key not in seen
    ]
    print("\n".join(problems), file=sys.stderr, end="\n" if problems else "")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
