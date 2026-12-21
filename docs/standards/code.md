# Code standards

## Core and adapters

- The bridge core in `src/bridge/` is pure. It takes an event and the current time, and it returns actions. It does no I/O, reads no clock, and uses no randomness. When it needs variety, it takes it from the event, as the censor reaction takes it from the message ID.
- The adapters in `src/discord/`, `src/minecraft.rs` and `src/microsoft_login.rs`, and the effects in `src/effects.rs`, only translate between the core and the outside. A decision about what members see, such as which messages relay, how a line looks, or which color a card gets, belongs in the core.
- The core answers every press, menu pick, and form, because Discord shows "This interaction failed" under one that gets no answer within 3 seconds. When no feature answers one, `Core::handle` adds `Response::Unchanged`, which leaves the message as it is.
- A button's ID names what the button does, never a state that the next draw changes, such as a page number. Discord fails a press on a button that the message no longer has without sending it to the bridge, so a second quick press on Next would fail. Previous and Next read `prev` and `next`, and the core keeps each list's page.
- An adapter result that the core acts on keeps a failed call apart from an empty answer, as `MemberSearch::Failed` does. The core can then keep its state, such as a pending notice, for another try.
- Each module in `src/bridge/` has one responsibility, for example `chat_line.rs` parses lines and `chat_posts.rs` turns relayed lines into posts. A new responsibility gets a new module.
- Game text enters the core through `src/bridge/game_text.rs`, which drops empty lines and turns Hypixel's dashed dividers into a `Boundary`. A reader that needs the start or the end of an answer uses the boundaries. No other code compares text with dashes or checks for empty lines.
- A change that contradicts an ADR in `docs/adr/` names the ADR and says why.
- A metric about a decision of the core comes from an action, as `Action::RelayedToGame` and `Action::SetAccountState` do. The effects record it.
- A fact that only a trace needs, such as the kind of a line or the earlier event that a span links to, goes into the trace note of the event, a `TraceNote`, and never into an action. `Core::handle_traced` gives the note back beside the actions, and `src/spans.rs` turns it into the attributes and links of the spans. A fact about an action that the trace names, such as the kind of an alert, stays on the action. A test of what members see calls `Core::handle` and compares the actions as they come.
- A request to Discord goes through `discord::http::send`, and a request to Hypixel or Mojang goes through `Api`, which records it with `telemetry::HttpRequest`. So each request gets a span and a metric. The login requests to Microsoft and Minecraft are outside this rule. azalea sends the Microsoft requests with the client that Hybridge gives it, and it sends the Minecraft login with a client of its own, which Hybridge limits to 30 seconds. A login or a refresh of the cached token gets a `microsoft_login` span with a span for each call to azalea, so azalea's logs show in the trace. A log line that holds the login code, the link or the login prompt's alert, has the `LOGIN_CODE` target, which the trace and log exports drop, while the logs on stdout keep it for the admin. Both exports also drop every event of azalea's login crate, which logs the tokens at trace, whatever `RUST_LOG` says.
- The core asks Mojang and Hypixel through the fetch queue in `src/bridge/fetch_queue.rs`, which holds the rate policy of each API.

## Queues

Every queue between the parts has a size and a defined behavior when it is full. The rule is: an event that carries state is never lost, and nothing that must keep a deadline waits for a queue.

- The core loop never waits for Discord. The first answer to an interaction goes out at once on a task of its own, because Discord drops it after 3 seconds. An answer that replaces a message, such as a panel after a click, carries the new content when the queue of interaction edits (256) is empty and runs nothing, because Discord applies overlapping requests in any order. Otherwise it goes out as a deferred update, and the new content goes into the queue of interaction edits with the panel edits and the edits of deferred answers. That queue runs in order, and each edit waits for the first answer of its interaction, so the edits of one message keep their order. When it is full, the edit is lost with a warning. Posts, edits of posted cards, reactions, and DMs go into the post queue (256) and out from its task in order. When the post queue is full, the post is lost with a warning, a tagged post answers `Posted` with no message, and a link notice answers `DirectMessageFailed`, so the owner acts as on a failed post.
- The answers to the core's own actions (`Posted`, `DirectMessageFailed`, `Fetched`, `MemberFound`, `MemberRoles`, `NicknameRefused`, `MemberSynced`, `Nicknames`, `ServerMembers`, `Written`, `HeadEmojiUploaded`, `MarkUploaded`), the list of head emojis at the start, the Discord connection changes, the bot's access after a change on the Discord server, and the bot's removal from a server go into the priority queue, which the core drains before anything else. It has no bound, because each event on it belongs to something in flight, and that is bounded: the post queue, the fetch queue's rate policy with one answer for each fetch and at most one read of each kind of Hypixel news, one member search at a time, one read of the server members for each opening of Link members, at most one answer for each job of the role sync, at most one answer for each store write, one answer for each head emoji upload, one connection change for each gateway connect or close, one access for each gateway event that changes a channel, a role, the bot's member, or the server, and one removal for each server that removes the bot.
- The Discord shard loop never waits, because twilight's shard sends its heartbeats only while it is polled. When the core's queue (1024) is full, the gateway loses the message or interaction with a warning, and the member can send it again.
- The Minecraft handler, the token refresh, and the stop wait for room in the core's queue. The core waits for room in the store writes (64) and the role sync (256), because a lost write or role removal stays wrong.
- The lines to Minecraft (64) are lost with a warning when full, because only a long disconnect fills the queue. A second `/logout` while one waits adds nothing.
- A post or DM whose card names a player waits in the core, up to 5 seconds, for a new head emoji or the check of an old one, and the later posts to the same channel or DM wait behind it, so they keep their order. An interaction answer or an edit never waits, and takes only a head that exists. A stop sends the waiting posts at once without their heads.
- On a stop, the core posts the stopping alert and the offline notice itself, ahead of the post queue. The post queue gets what is left of the 5 seconds.

## Players

- The bridge identifies a player by UUID only. No state, store table, or comparison keys or matches a player by Minecraft name, and no code falls back to the name when the UUID is missing.
- A player's UUID is a `PlayerUuid` in `src/bridge/player_uuid.rs`, never a `String` or a `&str`, so the compiler refuses a name where a UUID belongs. A name stays a `String` or a `ShownName`, and a SkyBlock profile ID is no `PlayerUuid`.
- Only `PlayerUuid::parse` makes a `PlayerUuid`, and only from a checked source: the player directory's Mojang answers, the Hypixel API's answers, the adapters' events, such as the bridge account's UUID at login or the names of the head emojis, the store's rows, and the controls of the core's own pages, such as the Remove button of a ban. It takes 32 lowercase hex digits without dashes and fails on any other text, so a name never becomes a UUID.
- A name is only shown, or parsed from input: a chat line, the member list, or a command argument. At that boundary, the player directory in `src/bridge/directory.rs` turns the name into a UUID. Code that needs the UUID of an unknown name waits for the directory, as `/unban` does: it keeps its entry in a `Waiting` in its own state, calls `find_uuid`, and takes the entry back from the announcement in `src/bridge/directory_answers.rs`. The directory names none of its callers.
- Code that needs the Hypixel API's answer about a player asks by UUID with `ask_hypixel`. It keeps its entry in an `Asking` in its own state, and takes the entry back from the answer in `src/bridge/hypixel_answers.rs`. Features that ask the same question share one fetch. The lookups in `src/bridge/lookups.rs` keep the cache and the key state, and they name none of their callers. A rule of one feature, such as the Discord name check of a link, stays in that feature.
- Like a `Waiting`, the member list holds a listed name as pending only until the directory answers, or until the next list when the directory finds no UUID for the name.
- A stored row and the kept state hold the player's UUID and no name. Code shows the name that the player directory gives for the UUID, so a new name shows everywhere without a rewrite. The directory keeps the latest name of each UUID for display however old it is, and `shown_name` gives the UUID itself until a lookup names it.
- The name that the player directory gives for a UUID is a `ShownName`, which `shown_name`, `link_name`, and the members of `listed_members` give. Its `Display` escapes the name's Markdown, so a card, a page, or an audit entry takes it in `format!` as it is. Plain text takes `plain()`: a webhook's username, a menu option, a form's title, a nickname, a line in the game, a command to Hypixel, a sort, and a match. Its `to_string()` is the escaped text too, so text that escapes itself, such as `notification`, also takes `plain()`, or the name shows escaped twice. A shown name is one kind of outside text, which "Discord text" below covers.

## Database

- The schema is the list of entries in `MIGRATIONS` in `src/store.rs`. `migrate` in `src/store/migration.rs` applies the entries that a database does not have yet, in order, and SQLite's `user_version` holds the number of entries that the database has.
- Before Hybridge runs in a real guild, no guild has a database that must keep working, even after a release. A schema change then edits an entry in place, and no entry converts old data. As of 2026-12-21, no guild runs Hybridge. When the first guild runs it, the maintainer changes this line.
- Once Hybridge runs in a real guild, that guild's database exists, and the entries are frozen. An entry that a running guild has never changes, because a database that already ran it would stay on the old schema at the same version. Every schema change is a new entry at the end of the list, which brings an existing database forward, for example with a new table, a new column, or a copy of a table's rows into a new shape.
- Each new entry comes with a test that makes a database with the entries before it, opens it with `Store::open`, and checks that the stored values come through the change. The first new entry also comes with the tests of the copy that `Store::open` makes before a migration, from the rule in `CODING_STANDARDS.md`.

## Discord text

- Outside text is text that the bridge did not write: a name, a guild's name, a guild rank, a reply from Hypixel, a typed command, reason, or MOTD line, and a line for the game that Discord shows too. It is an `OutsideText` from `src/bridge/discord_text.rs`, or a `ShownName` or a `Rank`, which escape by the same rule. Their `Display` escapes Markdown, a mention, and a masked link, so a card, a page, an alert, or an audit entry takes them in `format!` as they are, and a forgotten escape is safe.
- Plain text takes `plain()`, or `as_str()` for a `Rank`: a webhook's username, a menu option, a button or control ID, a form's title, a nickname, a line in the game, a command to Hypixel, a sort, a match, and a code span or block, where Discord shows an escape as typed.
- Outside text that the core keeps or passes on keeps its type, such as the bridge account's name and guild, an invitation, the reply to a guild command, and an officer's command, so the compiler makes each use pick `Display` or `plain()`. Text that stays a `String`, such as a stored ban reason, becomes `OutsideText::from` where Discord text shows it.
- A `&str` that a card helper takes, such as the text of `failure_card`, is Discord text and escaped already. A helper that escapes its text itself, such as `notification`, says so and takes the text plain.

## Commands

- A command is one `Definition` in the file of its family in `src/bridge/commands/`, listed in that file's `COMMANDS`. Its `run` says how it runs: the core answers, the core answers without showing it in the game, the core answers on Discord only, an officer action that the core runs, such as a ban, a guild command, or a query. A command keeps its rules in its `Definition`: the daily limit that an officer's use counts against, the setting that makes it wait for an approval request, whether a use with the prefix in a bridge channel gets the link hint, and how the prefix splits its arguments, by each argument's kind. A guild command keeps its game line, how it reads Hypixel's reply, what it asks the officer first, the guild permission that its game line needs, and what its second argument is in its entry in `guild.rs`. Other code reads them from the definition and never decides them by the command's name.
- A new family is a new file in `src/bridge/commands/`, and its `COMMANDS` join the chain in `all()` in `mod.rs`.

## Panel pages

- A page of the `/config` panel is one `Page`, listed once in `pages!` in `src/bridge/panel_pages.rs` with the page above it, which shows its section and which its Back button leads to. The `Page` gives the page's name, level, section on the page above it, blocks, control handler, open and close hooks, where its Back button leads while it shows something inside it, such as the member card, its own buttons after Back in the bottom row, a command whose permission opens the page too, as /forcelink opens Link members, and `needs_member_list`, which greys out its section and refuses to open it while the bridge has no member list and can't read one. While the Back hook leads somewhere, the bottom row has no Reset to defaults.
- A page keeps what one panel shows, such as the page of a list, a search, a preview, or the start of a form, in its view state: a type listed in `views!` in `src/bridge/page_view.rs`, which the open panel holds. Opening the page starts it fresh, and closing the panel drops it, so no page keeps a map by panel or clears one in a hook. A close hook does only work that outlives the page, such as stopping the purge run of the closing panel.
- A guild page, which draws its own blocks and handles its own controls, has its own module, such as `members_page.rs`. The admin pages share `settings_pages.rs`, because each is a few lines: a heading over its settings. The pages of role sync, which also show the progress or the summary of a sync run, are in `role_sync_pages.rs`. The topic pages are in `topic_pages.rs`, and a page of sections only is `Blocks::Topic`. The overview is in `panel_view.rs`, which lays out the panel.
- A page fits one screen at 1080p. The tests hold each page to a budget of setting fields, which is lower for a page with a role or channel menu, because a scroll closes an open menu. A page over its budget moves settings to a sub-page.
- A setting's entry in the table of `src/bridge/setting.rs` names its page and its field there. A page with settings only is a heading over its settings, which the table draws, so a new setting shows on its page without more code.
- Discord's component limits are constants in `src/bridge/components.rs`, with the paging layout. A page hands the panel its `Parts`: its blocks, its setting rows with the features whose disabled lines they show, and at most one `List` of rows. `laid_out` adds the disabled lines that no row shows and the bottom row, and shows as many of the list's rows as fit in the limit of 40 while the bottom row keeps room for its largest form, the question of a pressed Reset to defaults. `component_count` counts a panel's components as the adapter draws them, and the tests hold every page, also with its Reset or Move question, to the limit. The adapter records the same count on the span of a panel's request, and has no counter of its own. A list over pages, such as the member list, ends a page at 20 rows, which reads well on a phone and fits in a menu, or at the share of Discord's 4,000 characters of text that `Paging` gives the rows, whichever comes first. So a page of full rows with uploaded marks fits beside the page's settings and questions.

## Command replies

- Every post, answer, alert, and audit entry on Discord is a card (`Card` in `src/bridge/cards.rs`), which the adapter sends with the `IS_COMPONENTS_V2` flag. Do not add an embed. The one exception is the embed chat look for relayed lines, whose embed is `ChatEmbed` in `src/bridge/chat_posts.rs`.
- A card holds at most 4,000 characters of text. A long answer shortens itself, as /online ends with "and N more.".
- A command answers in two forms that show the same facts: one line in the game, and for a slash command a card. Only the layout differs.
- A command gives its answer, the line and the card, to the `Requester`, which sends each form where it belongs and defers a slash command whose answer comes later. A command on Discord only does the same, and a button that does what a command does gives its answer to `Requester::press`. A command never matches on who asked.
- A command whose answer does not fit in one line, such as /list, runs on Discord only, as `Run::Discord`. It answers only the slash command, with no line in the game.
- The bridge channel shows the answer to an in-game command as the game shows it, as one line.
- The in-game line follows the style in `docs/standards/answers.md`.

## Names

- Code uses the terms of `GLOSSARY.md`. A term under _Avoid_ names no code. For example, "command" names only a command that members run, so an outgoing in-game line is not a command in the code.
- A new domain term goes into `GLOSSARY.md` in the same change.

## Comments

- A comment states a constraint that the code cannot show. Examples are a limit of Hypixel or Discord, a contract with a client mod, or the reason for an order.
- A comment that only repeats what the code does is removed. A comment about earlier behavior belongs in the commit message.

## File size

An agent reads a whole file into its context, so a large file leaves less room for the task. `.file-size.json` sets the limit, and `scripts/file-size.sh` checks it.

- `max_bytes` is the limit: 20,000 bytes, which is about 5,000 tokens. A CRLF line end counts as one byte.
- `extensions` lists the files that count as code: Rust and shell scripts. Test files count.
- `skip` lists generated files. An entry is a path, or a folder that ends in `/`.

The check fails every file over the limit, also a file that was already over it on the base branch. The message of the check gives the rules for the move.

Only the maintainer makes `.file-size.json` looser: a higher `max_bytes`, a new `skip` entry, or one extension less. The check fails on such a change, also when the maintainer makes it, and the maintainer merges it past the failed check.
