# Test standards

## Seams

- Tests drive three seams only: `Core::handle` for the bridge core, or `Core::handle_traced` for a test of the trace note, `config::resolve` for configuration, and the public methods of `Store` for the database. A test checks the actions, the configuration, or the stored values that come back, and never a private function or internal state.
- Two more seams are approved because no adapter test can reach them: the liveness heartbeat (`Heartbeat` in `src/liveness.rs`), and the trace export filter (`traces` in `src/telemetry.rs`), whose test checks that the login code and the tokens stay out of the exported spans.
- A database test uses SQL only for what no `Store` method shows or makes. The schema snapshot in `src/store/schema_tests.rs` reads the schema and the stored words with SQL, so that a change to the starting schema or to a stored word fails a test. Other database tests use SQL to read the marks of the file, such as its application ID, or to make a damaged, foreign, or reordered database for `Store::open`.
- A save of kept state is an action like any other. A test of what members see drops the saves with the one helper `without_saves`, and a test of kept state checks the `Action::Save` that comes back. No test filters saves in another way.
- Time is passed in. A test builds its times as an `Instant` plus a `Duration` and never sleeps.
- The other adapters and the HTTP server have no test seam. A live run against real Hypixel and Discord checks them.

## Expected values

- An expected value comes from a source that is independent of the code under test. Examples are a line captured from Hypixel, a literal worked out by hand, or a vector from Pridge's code. A test never computes its expected value with the code that it tests.
- A table row with a line captured from real Hypixel starts its label with `captured:`.
- A test for new behavior fails before the change and passes after it.
- A table that expects no output for some rows also has a row that produces output, so the table cannot pass for the wrong reason.

## Location

- The core tests live in `src/bridge/tests/`, one file for each topic, with the shared helpers in `src/bridge/tests/mod.rs`. A new test goes into the file of its topic.
- The configuration tests live in `src/config/tests.rs`.
- The database tests live in `src/store/tests.rs`, with one file for each topic beside it: the tests of the link tables in `src/store/link_tests.rs`, of the player tables in `src/store/player_tests.rs`, of the load order in `src/store/order_tests.rs`, of the database file in `src/store/database_tests.rs`, and the schema snapshot in `src/store/schema_tests.rs`. Each test opens its own database in a temporary folder.
- The tests of the two other seams sit at the end of their own files, `src/liveness.rs` and `src/telemetry.rs`.
