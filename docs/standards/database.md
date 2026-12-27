# Database standards

- The schema is the list of entries in `MIGRATIONS` in `src/store.rs`. `migrate` in `src/store/migration.rs` applies the entries that a database does not have yet, in order, and SQLite's `user_version` holds the number of entries that the database has.
- `migrate` runs all the pending entries in one transaction. When an entry fails, the database stays at the version that it had before, so the previous release starts on it again. An entry must be able to run inside a transaction. It must not use a command that SQLite refuses or ignores in a transaction, such as `VACUUM` or a change to `PRAGMA foreign_keys`.
- An entry never changes, because a database that already ran it would stay on the old schema at the same version. Every schema change is a new entry at the end of the list, which brings an existing database forward, for example with a new table, a new column, or a copy of a table's rows into a new shape.
- Each new entry comes with a test that makes a database with the entries before it, opens it with `Store::open`, and checks that the stored values come through the change.
