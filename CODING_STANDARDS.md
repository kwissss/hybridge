# Coding standards

This file is an index. The rules live in `docs/standards/`, and checks enforce more rules. Read each file with a command of its own, because the output of a command that prints several of them is cut off.

- When you write or review Rust code, read `docs/standards/code.md`. It covers the core and the adapters, players, Discord text, commands, panel pages, names, comments, and file size.
- When a change adds or changes an action, a request to Discord, Hypixel, or Mojang, or a queue, read `docs/standards/requests.md`.
- When a change touches `src/store.rs` or `src/store/`, read `docs/standards/database.md`.
- When you write or review a test, read `docs/standards/tests.md`.
- When you write or review an answer that goes into the game, read `docs/standards/answers.md`.
- When you write or review any text that a player or an admin reads, read `docs/standards/words.md`.

## Rules and their checks

Each repeated mistake gets a rule and, where it can, a check that fails on it. When a rule marked "judgment" breaks a second time, the same change adds a check for it. A rule goes away once its mistake cannot happen.

- rustfmt formats the code
  - Check: `mise run fmt`, the `hk` pre-commit hook, CI
- clippy has no warnings
  - Check: `mise run clippy`, the `hk` pre-commit hook, CI
- All tests pass
  - Check: `mise run test`, CI
- Dependencies pass the license and advisory rules
  - Check: `mise run deny`, CI, and a weekly advisory scan
- Workflows pass actionlint and zizmor
  - Check: `mise run actionlint`, `mise run zizmor`, the `hk` pre-commit hook, CI
- Renovate accepts `.renovaterc.json5`
  - Check: `mise run renovate-check`, by hand before a push that changes the file
- Shell scripts pass shellcheck
  - Check: `mise run shellcheck`, the `hk` pre-commit hook, CI
- JSON, YAML, TOML, and Markdown files follow oxfmt
  - Check: `mise run format`, the `hk` pre-commit hook, CI
- Shell scripts follow shfmt
  - Check: `mise run format`, the `hk` pre-commit hook, CI
- Python scripts pass ruff and follow its format
  - Check: `mise run lint`, `mise run format`, the `hk` pre-commit hook, CI
- The files have no spelling mistake that typos knows
  - Check: `mise run lint`, the `hk` pre-commit hook, CI
- The Dockerfile passes hadolint
  - Check: `mise run lint`, the `hk` pre-commit hook, CI
- The image starts as another user with a read-only root filesystem
  - Check: `mise run image-test`, CI
- A code file stays under the limit in `.file-size.json`
  - Check: `mise run file-size`, the `hk` pre-commit hook, CI
- A backticked code name or `/g` command in `GLOSSARY.md` and `docs/standards/` exists in `src/`
  - Check: `mise run docs-names`, the `hk` pre-commit hook, CI
- `GLOSSARY.md` has at most 32 KB
  - Check: `mise run glossary-size`, the `hk` pre-commit hook, CI
- The core does no I/O and reads no clock
  - Check: judgment
- An adapter result keeps a failed call apart from an empty answer
  - Check: `scripts/adapter-results.py` in `mise run lint`, the `hk` pre-commit hook, CI: an adapter function that returns an `Option` and calls `.ok()` needs a reviewed entry with its reason. Judgment for the rest
- Code uses the terms of `GLOSSARY.md`
  - Check: judgment
- A line that Hypixel sends to every player is dropped before a command in flight can take it. See `docs/standards/code.md`, Core and adapters
  - Check: judgment
- An alert logs at ERROR for a problem that a person must fix, at WARN for a problem that heals or touches one action, and at INFO for good news. See `docs/standards/code.md`, Core and adapters
  - Check: `each_alert_kind_logs_at_its_level` makes each new kind take a level. The choice of level is judgment
- A player is identified by UUID; a name is only shown or parsed. `PlayerUuid` refuses a name where a UUID belongs, but not state that keys or matches a player by name
  - Check: judgment
- A stored row holds a player's UUID and no name; the shown name comes from the player directory
  - Check: judgment
- A card, a page, an alert, or an audit entry takes a `Rank` through `Display`; `as_str()` is for plain text
  - Check: `scripts/rank-text.py` in `mise run lint`, the `hk` pre-commit hook, CI
- A command keeps its rules in its `Definition`, and no other code decides them by the command's name
  - Check: `scripts/command-names.py` in `mise run lint`, the `hk` pre-commit hook, CI: a comparison with one command needs a reviewed entry with its reason
- An answer from the cache changes no state a second time, and a request that any member can cause has a limit that holds after a failure too. See `docs/standards/requests.md`, Requests
  - Check: judgment
- A Discord client keeps twilight's rate limiter, and the code holds no Discord rate limit
  - Check: judgment
- No request goes to Discord that Discord would refuse, and a refused request does not go again for each event
  - Check: judgment
- A time shown on Discord uses a Discord timestamp (`<t:…>`)
  - Check: judgment
- A post, answer, alert, or audit entry on Discord is a card, never an embed. The embed chat look is the one exception, and its embed lives only in `src/bridge/chat_posts.rs`
  - Check: judgment
- A comment states a constraint, not what the code does
  - Check: judgment
- Tests drive only the seams in `docs/standards/tests.md`. No test calls a private function or mocks Discord, Hypixel, Mojang, or Microsoft
  - Check: judgment
- The first migration after the starting schema comes with tests through `Store::open` on a real database at the old version: the copy exists, has mode 0600, and holds the old contents, and a failed copy stops the start. It also comes with a test with two pending entries where the second fails: the database keeps its old version and contents. Commit 3f7ee42 has such tests to adapt
  - Check: judgment
- An entry of the schema list never changes. Each schema change is a new entry that brings an existing database forward, with a test that opens a database made by the earlier entries. See `docs/standards/database.md`
  - Check: `mise run schema-entries`, the `hk` pre-commit hook, CI: it fails when an entry of the latest release is changed, moved, or gone. The schema snapshot in `src/store/schema_tests.rs` fails on any change to a fresh database's schema. Judgment for the test
- An in-game answer has no `: ` unless it takes the shape of a Pridge rule
  - Check: `game_answers_hold_no_colon_with_a_space`, `mise run test`
- An in-game answer follows the style of `docs/standards/answers.md`
  - Check: judgment
- Text that a player or an admin reads follows `docs/standards/words.md`
  - Check: judgment
