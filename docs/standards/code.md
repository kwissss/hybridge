# Code standards

## Core and adapters

- The bridge core in `src/bridge/` is pure. It takes an event and the current time, and it returns actions. It does no I/O, reads no clock, and uses no randomness. When it needs variety, it takes it from the event, as the censor reaction takes it from the message ID.
- The adapters in `src/discord/` and `src/minecraft.rs`, and the effects in `src/effects.rs`, only translate between the core and the outside. A decision about what members see, such as which messages relay, how a line looks, or which color an embed gets, belongs in the core.
- An adapter result that the core acts on keeps a failed call apart from an empty answer, as `MemberSearch::Failed` does. The core can then keep its state, such as a pending notice, for another try.
- Each module in `src/bridge/` has one responsibility, for example `chat_line.rs` parses lines and `embeds.rs` builds embeds. A new responsibility gets a new module.
- A change that contradicts an ADR in `docs/adr/` names the ADR and says why.
- A metric about a decision of the core comes from an action, as `Action::RelayedToGame` and `Action::SetAccountState` do. The effects record it.
- A request to Discord goes through `discord::http::send`, and a request to Hypixel or Mojang goes through `Api`, which records it with `telemetry::HttpRequest`. So each request gets a span and a metric. The login requests to Microsoft and Minecraft are outside this rule. azalea sends the Microsoft requests with the client that Hybridge gives it, and it sends the Minecraft login with a client of its own, which Hybridge limits to 30 seconds.
- The core asks Mojang and Hypixel through the fetch queue in `src/bridge/fetch_queue.rs`, which holds the rate policy of each API.

## Players

- The bridge identifies a player by UUID only. No state, store table, or comparison keys or matches a player by Minecraft name, and no code falls back to the name when the UUID is missing.
- A name is only shown, or parsed from input: a chat line, the member list, or a command argument. At that boundary, the player directory in `src/bridge/directory.rs` turns the name into a UUID. Code that needs the UUID of an unknown name waits for the directory, as `/ban` does: it keeps its entry in a `Waiting` in its own state, calls `find_uuid`, and takes the entry back from the announcement in `src/bridge/directory_answers.rs`. The directory names none of its callers.
- A row may keep a name next to the UUID for display, such as the name at the time of a ban. Nothing matches that name.

## Commands

- A command is one `Definition` in the file of its family in `src/bridge/commands/`, listed in that file's `COMMANDS`. Its `run` says how it runs: the core answers, a guild command, or a query. A guild command keeps its game line, how it reads Hypixel's reply, and what it asks the officer first in its entry in `guild.rs`.
- A new family is a new file in `src/bridge/commands/`, and its `COMMANDS` join the chain in `all()` in `mod.rs`.

## Panel pages

- A page of the `/config` panel is one `Page` in its own module, listed once in `pages!` in `src/bridge/panel_pages.rs`. The `Page` gives the page's name, level, section on the overview, blocks, control handler, and open and close hooks.
- A setting's entry in the table of `src/bridge/setting.rs` names its page and its field there. A page with settings only is a heading over its settings, which the table draws, so a new setting shows on its page without more code.
- Discord's component limits are constants in `src/bridge/components.rs`, with the paging layout and the layout of sections that keep a page within them.

## Command replies

- A command answers in two forms that show the same facts: one line in the game, and for a slash command an embed. Only the layout differs.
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
