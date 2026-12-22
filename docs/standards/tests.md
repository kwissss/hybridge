# Test standards

## Seams

- The bridge core, the configuration, and the database have one seam each: `Core::handle` for the bridge core, or `Core::handle_traced` for a test of the trace note, `config::resolve` for configuration, and the public methods of `Store` for the database. A test checks the actions, the configuration, or the stored values that come back, and never a private function or internal state.
- Four more seams are approved because no adapter test can reach them: the post queue (`spawn_queue` with `Ahead` in `src/effects/queue.rs`), whose test checks that a card's head is drawn while the posts ahead run, the liveness heartbeat (`Heartbeat` in `src/liveness.rs`), the trace and log export filters (`traces` and `logs` in `src/telemetry.rs`), whose tests check that the login code and the tokens stay out of the exported spans and logs, and the escape of outside text (`OutsideText` in `src/bridge/discord_text.rs`), whose property test checks it for any text.
- The test of the README's command table in `src/bridge/tests/readme.rs` drives no seam. It compares the table with `all_commands`.
- A database test uses SQL only for what no `Store` method shows or makes. The schema snapshot in `src/store/schema_tests.rs` reads the schema and the stored words with SQL, so that a change to the starting schema or to a stored word fails a test. Other database tests use SQL to read the marks of the file, such as its application ID, or to make a damaged, foreign, or reordered database, or a database at an earlier schema version, for `Store::open`.
- A save of kept state is an action like any other. A test of what members see drops the saves with the one helper `without_saves`, and a test of kept state checks the `Action::Save` that comes back. No test filters saves in another way.
- Time is passed in. A test builds its times as an `Instant` plus a `Duration` and never sleeps.
- An adapter has a test seam where a public function (`pub`, `pub(crate)`, or `pub(super)`) turns plain data into plain data with no I/O: a card or a panel page into Discord's components, an incoming interaction into an `Event`, the application's flags or the outcome of the member list into a `ServerMemberRead`, or azalea's login error into a `LoginError`. A test never calls a private function of an adapter, and never mocks Discord, Hypixel, Mojang, or Microsoft. A function that an adapter test needs can become public for it.
- The network, the gateway, and the HTTP server have no test seam. A live run against real Hypixel and Discord checks them. The rule of the retries has one: `wait_after` takes the failed tries of a request and gives the wait before the next try.
- A snapshot test with `insta` checks a large output, such as the components of a card or a page. The test builds its input through `Core::handle` where it can, so the snapshot shows what members see. A reviewer reads each new or changed `.snap` file before it is committed.
- A property test with `proptest` checks code that takes outside input, such as a game line or outside text, for any input. It keeps its case count low, so the tests stay fast. Its configuration takes `FileFailurePersistence::WithSource("proptest-regressions")`, so a failure is saved beside the test's source file, for example `src/bridge/discord_text.proptest-regressions`. Such a file is committed when it appears, so every run replays the saved case.

## Expected values

- An expected value comes from a source that is independent of the code under test. Examples are a line captured from Hypixel, a literal worked out by hand, or a vector from Pridge's code. A test never computes its expected value with the code that it tests.
- A table row with a line captured from real Hypixel starts its label with `captured:`.
- A test for new behavior fails before the change and passes after it.
- A table that expects no output for some rows also has a row that produces output, so the table cannot pass for the wrong reason.
- A test that checks every item of a kind, such as every page, holds all of them with their expected values in one table, and fails on an item that is not in the table.

## Location

- The core tests live in `src/bridge/tests/`, one file for each topic, with the shared helpers in `src/bridge/tests/mod.rs`. A new test goes into the file of its topic.
- The configuration tests live in `src/config/tests.rs`.
- The database tests live in `src/store/tests.rs`, with one file for each topic beside it: the tests of the link tables in `src/store/link_tests.rs`, of the player tables in `src/store/player_tests.rs`, of the load order in `src/store/order_tests.rs`, of the database file in `src/store/database_tests.rs`, of the migrations in `src/store/migration_tests.rs`, and the schema snapshot in `src/store/schema_tests.rs`. Each test opens its own database in a temporary folder.
- The tests of the four other seams sit at the end of their own files, `src/effects/queue.rs`, `src/liveness.rs`, `src/telemetry.rs`, and `src/bridge/discord_text.rs`.
- An adapter test sits beside its module, in a sibling `*_tests.rs` file, or at the end of a small file: the drawing of cards and pages in `src/discord/render_tests.rs`, the incoming interactions in `src/discord/interaction_tests.rs`, the incoming messages in `src/discord/message_tests.rs`, the answer to a read of the server members in `src/discord/members_tests.rs`, the login errors at the end of `src/microsoft_login.rs`, the cause of a fatal gateway close at the end of `src/discord/gateway_close.rs`, and the rule of the retries at the end of `src/discord/retries.rs`. The core tests make the cards and pages that the render tests draw in `src/bridge/tests/render_samples.rs`. The snapshots live in `src/discord/snapshots/`, beside the render tests, where `insta` puts them by default. It is the one folder under `src/` that holds no code, and the maintainer approved it as an exception because it holds generated test data.
