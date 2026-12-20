# Coding standards

This file is an index. The rules live in `docs/standards/`, and checks enforce more rules.

- When you write or review Rust code, read `docs/standards/code.md`. It covers the core and the adapters, the database schema, names, comments, and file size.
- When you write or review a test, read `docs/standards/tests.md`.
- When you write or review an answer that goes into the game, read `docs/standards/answers.md`.
- When you write or review any text that a player or an admin reads, read `docs/standards/words.md`.

## Rules and their checks

Each repeated mistake gets a rule and, where it can, a check that fails on it. When a rule marked "judgment" breaks a second time, the same change adds a check for it. A row goes away once its mistake cannot happen.

| Rule | Check |
| --- | --- |
| rustfmt formats the code | `mise run fmt`, the `hk` pre-commit hook, CI |
| clippy has no warnings | `mise run clippy`, the `hk` pre-commit hook, CI |
| All tests pass | `mise run test`, CI |
| Dependencies pass the license and advisory rules | `mise run deny`, CI, and a weekly advisory scan |
| Workflows pass actionlint and zizmor | `mise run actionlint`, `mise run zizmor`, the `hk` pre-commit hook, CI |
| Shell scripts pass shellcheck | `mise run shellcheck`, the `hk` pre-commit hook, CI |
| The image starts as another user with a read-only root filesystem | `mise run image-test`, CI |
| A code file stays under the limit in `.file-size.json` | `mise run file-size`, the `hk` pre-commit hook, CI |
| A backticked code name or `/g` command in `GLOSSARY.md` and `docs/standards/` exists in `src/` | `mise run docs-names`, the `hk` pre-commit hook, CI |
| The core does no I/O and reads no clock | judgment |
| An adapter result keeps a failed call apart from an empty answer | judgment |
| Code uses the terms of `GLOSSARY.md` | judgment |
| A player is identified by UUID; a name is only shown or parsed. `PlayerUuid` refuses a name where a UUID belongs, but not state that keys or matches a player by name | judgment |
| A stored row holds a player's UUID and no name; the shown name comes from the player directory | judgment |
| A time shown on Discord uses a Discord timestamp (`<t:…>`) | judgment |
| A post, answer, alert, or audit entry on Discord is a card, never an embed. The embed chat look is the one exception, and its embed lives only in `src/bridge/chat_posts.rs` | judgment |
| A comment states a constraint, not what the code does | judgment |
| Tests drive only the seams in `docs/standards/tests.md`: `Core::handle` or `Core::handle_traced`, `config::resolve`, the public methods of `Store`, the liveness heartbeat, the trace and log export filters, and an adapter's public functions that turn plain data into plain data. No test calls a private function or mocks Discord, Hypixel, Mojang, or Microsoft | judgment |
| The first migration after the starting schema comes with tests through `Store::open` on a real database at the old version: the copy exists, has mode 0600, and holds the old contents, and a failed copy stops the start. Commit 3f7ee42 has such tests to adapt | judgment |
| After the first release, an entry of the schema list never changes. Each schema change is a new entry that brings an existing database forward, with a test that opens a database made by the earlier entries. Before the first release, an entry may still change in place. See `docs/standards/code.md`, Database | The schema snapshot in `src/store/schema_tests.rs` fails on any change to a fresh database's schema; judgment for the rest |
| An in-game answer has no `: ` unless it takes the shape of a Pridge rule | `game_answers_hold_no_colon_with_a_space`, `mise run test` |
| An in-game answer follows the style of `docs/standards/answers.md` | judgment |
| Text that a player or an admin reads follows `docs/standards/words.md` | judgment |
