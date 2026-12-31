# Database standards

The bridge has two SQLite files, and each has a list of entries of its own, `MIGRATIONS`: the one in `src/store/schema.rs` is for `hybridge.db`, and the one in `src/player_history/schema.rs` is for `player-history.db`. The rules below are for both, unless they name one.

- The schema of a file is its list of entries. At the start, the bridge applies the entries that the file does not have yet, in order, and SQLite's `user_version` holds the number of entries that the file has. `run_pending` in `src/sqlite.rs` does this for both.
- Before the pending entries change `hybridge.db`, `migrate` in `src/store/migration.rs` copies it to a `.bak` file. The player history gets no `.bak`, because it can be large and the bridge works without it.
- The file of the player history has `PRAGMA auto_vacuum = INCREMENTAL`, which SQLite takes only as the first statement that writes to a new file. So `PlayerHistory::open` sets it ahead of the entries, and no entry can change it.
- All the pending entries run in one transaction. When an entry fails, the file stays at the version that it had before, so the previous release starts on it again. An entry must be able to run inside a transaction. It must not use a command that SQLite refuses or ignores in a transaction, such as `VACUUM` or a change to `PRAGMA foreign_keys`.
- An entry of `hybridge.db` that deletes stored rows, or drops a table that held some, starts with `PRAGMA secure_delete = ON` and creates the table `file_rewrite_due` with `IF NOT EXISTS`. After the transaction, `rewrite_if_due` writes the whole file again and drops that table, because earlier saves can have left copies of the rows in free pages.
- An entry never changes, because a database that already ran it would stay on the old schema at the same version. Every schema change is a new entry at the end of the list, which brings an existing database forward, for example with a new table, a new column, or a copy of a table's rows into a new shape.
- Each new entry comes with a test that makes a database with the entries before it, opens it with `Store::open` or `PlayerHistory::open`, and checks that the stored values come through the change.
