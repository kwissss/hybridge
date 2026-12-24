# Code standards

## Core and adapters

- The bridge core in `src/bridge/` is pure. It takes an event and the current time, and it returns actions. It does no I/O, reads no clock, and uses no randomness. When it needs variety, it takes it from the event, as the censor reaction takes it from the message ID. Only a command whose answer is chance, such as `/dice`, draws a number, from the `Random` source that `src/main.rs` passes to `Core::new`. A test passes its own source, so it chooses the numbers.
- The adapters in `src/discord/`, `src/minecraft.rs` and `src/microsoft_login.rs`, and the effects in `src/effects.rs`, only translate between the core and the outside. A decision about what members see, such as which messages relay, how a line looks, or which color a card gets, belongs in the core.
- The core answers every press, menu pick, and form, because Discord shows "This interaction failed" under one that gets no answer within 3 seconds. When no feature answers one, `Core::handle` adds `Response::Unchanged`, which leaves the message as it is.
- A button's ID names what the button does, never a state that the next draw changes, such as a page number. Discord fails a press on a button that the message no longer has without sending it to the bridge, so a second quick press on Next would fail. Previous and Next read `prev` and `next`, and the core keeps each list's page.
- An adapter result that the core acts on keeps a failed call apart from an empty answer, as `MemberSearch::Failed` does. The core can then keep its state, such as a pending notice, for another try.
- Each module in `src/bridge/` has one responsibility, for example `chat_line.rs` parses lines and `chat_posts.rs` turns relayed lines into posts. A new responsibility gets a new module.
- Game text enters the core through `src/bridge/game_text.rs`, which drops empty lines and turns Hypixel's dashed dividers into a `Boundary`. A reader that needs the start or the end of an answer uses the boundaries. No other code compares text with dashes or checks for empty lines. The one exception is `/raw`: it takes the text as the game sent it, before `game_text.rs`, and shows the dividers and the empty lines, because an admin copies its answer as a test fixture.
- A line that Hypixel sends to every player, such as the MOTD at login or the Watchdog broadcast, is dropped in `Core::apply` before `in_flight_line`. A command in flight takes the lines that come while it waits, so a broadcast that reaches it ends up in its answer.
- A change that contradicts an ADR in `docs/adr/` names the ADR and says why.
- A metric about a decision of the core comes from an action, as `Action::RelayedToGame` and `Action::SetAccountState` do. The effects record it.
- A fact that only a trace needs, such as the kind of a line or the earlier event that a span links to, goes into the trace note of the event, a `TraceNote`, and never into an action. `Core::handle_traced` gives the note back beside the actions, and `src/spans.rs` turns it into the attributes and links of the spans. A fact about an action that the trace names, such as the kind of an alert, stays on the action. A test of what members see calls `Core::handle` and compares the actions as they come.
- An alert logs at the level that `AlertKind::level` gives it. ERROR is for a problem that a person must fix, such as a refused API key or reconnects that stopped. WARN is for a problem that the bridge recovers from or that touches one action, such as a disconnect. INFO is for good news and normal events, such as "Back online". The login prompt logs at WARN on the `LOGIN_CODE` target, whatever its level.

## Players

- The bridge identifies a player by UUID only. No state, store table, or comparison keys or matches a player by Minecraft name, and no code falls back to the name when the UUID is missing.
- A player's UUID is a `PlayerUuid` in `src/bridge/player_uuid.rs`, never a `String` or a `&str`, so the compiler refuses a name where a UUID belongs. A name stays a `String` or a `ShownName`, and a SkyBlock profile ID is no `PlayerUuid`.
- Only `PlayerUuid::parse` makes a `PlayerUuid`, and only from a checked source: the player directory's Mojang answers, the Hypixel API's answers, the adapters' events, such as the bridge account's UUID at login or the names of the head emojis, the store's rows, and the controls of the core's own pages, such as the Remove button of a ban. It takes 32 lowercase hex digits without dashes and fails on any other text, so a name never becomes a UUID.
- A name is only shown, or parsed from input: a chat line, the member list, or a command argument. At that boundary, the player directory in `src/bridge/directory.rs` turns the name into a UUID. Code that needs the UUID of an unknown name waits for the directory, as `/unban` does: it keeps its entry in a `Waiting` in its own state, calls `find_uuid`, and takes the entry back from the announcement in `src/bridge/directory_answers.rs`. The directory names none of its callers.
- Code that needs the Hypixel API's answer about a player asks by UUID with `ask_hypixel`. An entry that waits for one answer goes into an `Asking` in the feature's own state, and the feature takes the entry back from the answer in `src/bridge/hypixel_answers.rs`. Features that ask the same question share one fetch. The lookups in `src/bridge/lookups.rs` keep the cache and the key state, and they name none of their callers. A rule of one feature, such as the Discord name check of a link, stays in that feature.
- A feature that works through many players in the background keeps its own state instead of an `Asking`. An `Asking` has no order and no pacing, it does not tell which reads still run, and it cannot take an answer that another feature asked for. Three features do this today:
  - Auto-link (`AutoLinks`) and Link members (`ProfileNames`) keep a queue and read one player at a time. Link members also takes the answers that auto-link and /link asked for. While the bot lacks the Server Members intent, it also searches for the accounts that the profiles name, one at a time (`MemberSearches`). It keeps each answer for an hour, also when the page opens again, and a failed search pauses all of them.
  - Automatic ranks keep the players whose profiles they read in `fetching`, and `rank_level_found` takes each one out. A run waits until none is left. They ask with `Asked::InBackground` instead of `ask_hypixel`, so the fetch queue paces these reads and sends a failed one again.
- Like a `Waiting`, the member list holds a listed name as pending only until the directory answers, or until the next list when the directory finds no UUID for the name.
- A stored row and the kept state hold the player's UUID and no name. Code shows the name that the player directory gives for the UUID, so a new name shows everywhere without a rewrite. The directory keeps the latest name of each UUID for display however old it is, and `shown_name` gives the UUID itself until a lookup names it.
- The name that the player directory gives for a UUID is a `ShownName`, which `shown_name`, `link_name`, and the members of `listed_members` give. Its `Display` escapes the name's Markdown, so a card, a page, or an audit entry takes it in `format!` as it is. Plain text takes `plain()`: a webhook's username, a menu option, a form's title, a nickname, a line in the game, a command to Hypixel, a sort, and a match. Its `to_string()` is the escaped text too, so text that escapes itself, such as `notification`, also takes `plain()`, or the name shows escaped twice. A shown name is one kind of outside text, which "Discord text" below covers.

## Discord text

- Outside text is text that the bridge did not write: a name, a guild's name, a guild rank, a reply from Hypixel, a typed command, reason, or MOTD line, and a line for the game that Discord shows too. It is an `OutsideText` from `src/bridge/discord_text.rs`, or a `ShownName` or a `Rank`, which escape by the same rule. Their `Display` escapes Markdown, a mention, and a masked link, so a card, a page, an alert, or an audit entry takes them in `format!` as they are, and a forgotten escape is safe.
- Plain text takes `plain()`, or `as_str()` for a `Rank`: a webhook's username, a menu option, a button or control ID, a form's title, a nickname, a line in the game, a command to Hypixel, a sort, a match, and a code span or block, where Discord shows an escape as typed.
- Outside text that the core keeps or passes on keeps its type, such as the bridge account's name and guild, an invitation, the reply to a guild command, and an officer's command, so the compiler makes each use pick `Display` or `plain()`. Text that stays a `String`, such as a stored ban reason, becomes `OutsideText::from` where Discord text shows it.
- A `&str` that a card helper takes, such as the text of `failure_card`, is Discord text and escaped already. A helper that escapes its text itself, such as `notification`, says so and takes the text plain.

## Commands

- A command is one `Definition` in the file of its family in `src/bridge/commands/`, listed in that file's `COMMANDS`. Its `run` says how it runs: the core answers, the core answers without showing it in the game, the core answers on Discord only, an officer action that the core runs, such as a ban, a guild command, or a query. A command keeps its rules in its `Definition`: the daily limit that an officer's use counts against, the setting that makes it wait for an approval request, whether a use with the prefix in a bridge channel gets the link hint, whether it runs in the game while game commands are off, the setting that turns it on and off (`switch`), and how the prefix splits its arguments, by each argument's kind. A guild command keeps its game line, how it reads Hypixel's reply, what it asks the officer first, the guild permission that its game line needs, and what its second argument is in its entry in `guild.rs`. Other code reads them from the definition and never decides them by the command's name.
- A Soopy command is no `Definition`, because soopy.dev answers it. The fixed list in `src/bridge/soopy.rs` says which ones run, and a command of Hybridge wins over a Soopy command. Its answer uses `CommandAnswer::outside`, so Discord shows the text with its markdown escaped.
- A new family is a new file in `src/bridge/commands/`, and its `COMMANDS` join the chain in `all()` in `mod.rs`. Only `/raw` stays out of `all()`, because it exists only while a debug setting is on.

## Panel pages

- A page of the `/config` panel is one `Page`, listed once in `pages!` in `src/bridge/panel_pages.rs` with the page above it, which shows its section and which its Back button leads to. The `Page` gives the page's name, level, page mark, section on the page above it, blocks, control handler, open and close hooks, where its Back button leads while it shows something inside it, such as the member card, its own buttons after Back in the bottom row, a command whose permission opens the page too, as /forcelink opens Link members, and `needs_member_list`, which greys out its section and refuses to open it while the bridge has no member list and can't read one. While the Back hook leads somewhere, the bottom row has no Reset to defaults.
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
- A new domain term goes into `GLOSSARY.md` in the same change. An entry says what the term means and which words to avoid, in one to three sentences, and names the code only where its name differs from the term. A rule on how a feature behaves goes to `docs/standards/` or to a comment of the module that owns it.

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
