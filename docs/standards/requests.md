# Request and queue standards

These are the rules for a change. How one feature asks or waits today, with its limits, its numbers, and its special cases, stands in the code and the comments of its module. A change to one feature changes this page only when it changes a rule for all of them.

## Requests

- A request to Discord goes through `discord::http::send`, or through `read_answer` or `read_list` when the bridge uses the answer. A request of the core to another service goes through `Api`. An adapter with a client of its own, such as `src/heads.rs`, records its requests with `telemetry::HttpRequest`, as `Api` does. So each request gets a span and a metric. The login requests to Microsoft and Minecraft, which azalea sends, are outside this rule.
- A log line that holds the login code, its link, or the login prompt has the `LOGIN_CODE` target, which the trace and log exports drop.
- The core asks a service other than Discord through the fetch queue in `src/bridge/fetch_queue.rs`, which holds the rate policy of each API. A `Source` without a rate policy needs a limit in the module that asks.
- In that queue, a slow or throttled service holds up no request to another one.
- After a 429 of Mojang or ninjune.dev, no request goes there until the wait that it names ends. A 429 of Hypixel pauses only the key that got it, because each key has a limit of its own, so a paused key does not hold up the other. While Hypixel throttles everybody, each key gets one 429 and then waits. The queue keeps each of these pauses itself. A source whose module asks at most once a minute needs no such pause.
- A read of ninjune.dev fails during its pause instead of waiting, so a feature asks with `fetch_unless_paused`, which gives None while the pause keeps the fetch back. A fetch that is on its way already is no new request, so its answer still counts for everyone who asks during the pause. `Core::fetch` is for the other sources without a key, and a debug assertion refuses a fetch for ninjune.dev there.
- After Hypixel rejects a key, `src/bridge/lookups.rs` pauses it: a question that would start a new fetch with it gets the kept answer or a failed one at once. So an answer can come during the ask, also a failed one, and a feature keeps its entry before it asks. No request moves to the other key because of the pause.
- A request that carries a Hypixel key has a `Cause` from `src/bridge/causes.rs`, which names what asked and the person who did. It stays with the request until the answer counts, and each try logs a line with it. That line names a looked-up player only when that player is the one who asked. It names nobody when no person asked, as for the role sync and the key check at the start. It is written outside every span, because its JSON would hold the fields of the span, which can name the looked-up player.
- A feature sends such a request through `ask_hypixel` or another function that takes the `Cause`, because the queue takes a fetch with a key only as a `KeyedFetch`, which only `src/bridge/lookups.rs` can make. `Core::fetch` is for a fetch without a key, except one for ninjune.dev. The compiler does not refuse a wrong one there, nor in an `Action::Fetch` that a feature makes itself, but its line then has the cause `missing`.
- While a service is off, no new command or read asks it, and an entry that already waits still gets its answer.
- A request that any member can cause has a limit that also holds after a failure. A failed answer is not in the cache, so without a pause each command during an outage sends another request.
- A 200 is not a good read by itself, because a service can send its errors with that status too. The module that reads an answer checks what is in it, and an answer without the expected data counts as a failed read.
- A list of several MB, such as the prices or the item names, becomes a small table in `src/api/price_tables.rs` before it goes to the core. The tables of a networth go whole to the engine in `src/networth.rs`, and the core learns only whether the read worked.
- An answer from the cache keeps the time when the API gave it, and it changes no state that the same read already changed. Otherwise old data looks new and overwrites what the bridge learned since, as a cached guild once gave a member who left and came back the old join date.
- Kept state that depends on a request changes when the answer comes. Work that must survive is saved before the request and cleared by its confirmation. The adapter reports each failure that the core has to act on.

## Requests to Discord

- The actions of an event leave the core through the outbox, `finish_actions` in `src/bridge/outbox.rs`. It runs the checks and the queues that every action passes, and no other code runs one of these steps.
- A feature that needs another channel permission adds it to `ChannelPermission` and to the check in `src/bridge/within_access.rs`.
- A new action says in `needs_server` whether it needs the bridge's server. A feature that waits for the answer to such an action checks `server_left` before it asks, because no answer comes from a server that the bot left.
- An answer about the members of a server names that server, also when the request failed or its job was lost. `answers_for_old_server` in `src/bridge/server_moves.rs` refuses one from a server that is not the bridge's, so the features check no server.
- A feature whose card waits for a head or a UUID names it in a `HeadWait` and holds back no post itself, because `src/bridge/held_posts.rs` keeps the order of the posts.
- The code holds no Discord rate limit, because Discord can change its limits at any time. Every Discord client keeps twilight's rate limiter, which reads them from the headers.
- After a 429 for the whole bot, or one without a scope, twilight sends the request again at once and does not tell the wait that Discord names. So `limited` in `src/discord/http.rs` keeps a pause between two tries of one request, which grows with each refused turn up to a limit. The request does not fail, and the queue that it is in waits behind it. A request of another queue still goes out and gets a 429 of its own.
- Each part of a request to Discord has a time limit, except the wait in twilight's rate limiter and the pause after a 429.
- A request that Discord would refuse does not go out. Discord counts the 401, 403, and 429 answers that an IP address gets, and after too many it bans that address for a while, and then no request of the bridge reaches Discord. Before the core sends a request, it checks `Access` for the channels and the permissions, and `BotReach` for the roles and the renames.
- After Discord refuses a request, the bridge does not send it again for each event. It tries the same target again only after a change that can end the refusal, such as a restart or a new access of the bot, or after a long wait.
- A request gets one try by default. One that goes again goes through `retried` in `src/discord/retries.rs`, whose `wait_after` says which failures pass. That fits a request that changes nothing when it comes twice, or a post, which is worse lost than doubled. A notice that must not show twice gets one try, because Discord may have taken one whose answer was lost.
- A post whose answer cannot be read is no failed post, because the message is up and only its ID is missing. Its owner sends no second post and no alert that it failed.

## Queues

Every queue between the parts, except the priority queue, has a size and a defined behavior when it is full. Nothing that must keep a deadline waits for a queue.

- The core loop never waits for Discord. The first answer to an interaction goes out at once on a task of its own, because Discord drops it after 3 seconds.
- Requests that change the same thing, such as two edits of one message or two sets of the slash commands, go through the same queue in order, because Discord applies overlapping requests in any order. Edits that follow an interaction have a queue of their own, and edits of the bridge's posts go through the queue of the posts. Nothing orders the two queues against each other, so when both can change one message, either order must leave it right. The answer to a press carries the new content itself only while the queue of the interaction edits is empty and runs nothing.
- A kind of request that Discord can hold back for minutes, such as a set of slash commands, gets a queue of its own, so that no post waits for it.
- A job that a full queue loses logs a warning, and its owner gets the same answer as for a failed request.
- The Discord shard loop never waits, because twilight's shard sends its heartbeats only while it is polled. When the core's queue is full, it loses the event with a warning. So an event of that loop whose loss would leave a wrong state goes through the priority queue, if Discord limits its number or it is the delete of a message.
- The Minecraft handler, the token refresh, and the stop wait for room in the core's queue. A system of azalea cannot wait, so it keeps only the newest value, and the handler gives that to the core on its next game tick.
- The priority queue has no bound, so only an event that belongs to something in flight, or whose number Discord limits, goes into it. The one exception is the delete of a message, which is small, and which Discord sends only once. The queue takes what must not get lost or come in the wrong order, such as the answers to the core's own actions.
- The core waits for room only in the store writes, because a lost write stays wrong. For another queue whose jobs must not get lost, such as the role sync, the core sends no more jobs than fit and keeps the rest itself.
- Each line for the game delays guild chat. So a line that nobody waits for, such as a reaction line, goes behind the others, and a line that goes ahead of them, such as `limbo`, has a limit on how often it goes again.
- A stop waits only a limited time for each queue, and `stop` in `src/main.rs` holds the limits. A new queue says what happens to its waiting jobs then: they go out, they are recorded as lost, or the next start makes them again.
