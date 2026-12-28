# Request and queue standards

These are the rules for a change. How one feature asks or waits today, with its limits, its numbers, and its special cases, stands in the code and the comments of its module. A change to one feature changes this page only when it changes a rule for all of them.

## Requests

- A request to Discord goes through `discord::http::send`, or through `read_answer` or `read_list` when the bridge uses the answer. A request to any other service goes through `Api`. So each request gets a span and a metric. Only the login requests to Microsoft and Minecraft, which azalea sends, are outside this rule.
- A log line that holds the login code, its link, or the login prompt has the `LOGIN_CODE` target, which the trace and log exports drop.
- The core asks a service other than Discord through the fetch queue in `src/bridge/fetch_queue.rs`, which holds the rate policy of each API. A `Source` without a rate policy needs a limit in the module that asks.
- No service holds up the requests to another one, and a read that nobody waits for never holds up a read for a person.
- After a 429, no request goes to that service until the wait that it names ends.
- While a service is off, no new request goes to it, and an entry that already waits still gets its answer.
- A request that any member can cause has a limit that also holds after a failure. A failed answer is not in the cache, so without a pause each command during an outage sends another request.
- A 200 is not a good read by itself, because a service can send its errors with that status too. The module that reads an answer checks what is in it, and an answer without the expected data counts as a failed read.
- An answer of several MB, or one of which the core needs only a part, becomes a small table in `src/api/price_tables.rs` before it goes to the core.
- An answer from the cache keeps the time when the API gave it, and it changes no state that the same read already changed. Otherwise old data looks new and overwrites what the bridge learned since, as a cached guild once gave a member who left and came back the old join date.
- Kept state that depends on a request changes when the answer comes. Work that must survive is saved before the request and cleared by its confirmation. The adapter reports each failure that the core has to act on.

## Requests to Discord

- The actions of an event leave the core through the outbox, `finish_actions` in `src/bridge/outbox.rs`. It runs the checks and the queues that every action passes, and no other code runs one of these steps. The next four rules say what a feature does for them.
- A feature that needs another channel permission adds it to `ChannelPermission` and to the check in `src/bridge/within_access.rs`.
- A new action says in `needs_server` whether it needs the bridge's server. A feature that waits for the answer to such an action checks `server_left` before it asks, because no answer comes from a server that the bot left.
- An answer about the members of a server names that server, also when the request failed or its job was lost. `answers_for_old_server` in `src/bridge/server_moves.rs` refuses one from a server that is not the bridge's, so the features check no server.
- A feature whose card waits for a head or a UUID names it in a `HeadWait` and holds back no post itself, because `src/bridge/held_posts.rs` keeps the order of the posts.
- The code holds no Discord rate limit, because Discord can change its limits at any time. Every Discord client keeps twilight's rate limiter, which reads them from the headers.
- Each part of a request to Discord has a time limit, except the wait in twilight's rate limiter.
- A request that Discord would refuse does not go out. Discord counts the 401, 403, and 429 answers that an IP address gets, and after too many it bans that address for a while, and then no request of the bridge reaches Discord. Before the core sends a request, it checks `Access` for the channels and the permissions, and `BotReach` for the roles and the renames.
- After Discord refuses a request, the bridge does not send it again for each event. It tries the same target again only after a change that can end the refusal, such as a restart or a new access of the bot, or after a long wait.
- A request gets one try, unless a second one does no harm or a lost one is worse than a double one, as for a post. Then it goes through `retried` in `src/discord/retries.rs`, whose `wait_after` says which failures pass. A notice that must not show twice gets one try, because Discord may have taken one whose answer was lost.
- A post whose answer cannot be read is no failed post, because the message is up and only its ID is missing. Its owner sends no second post and no alert that it failed.

## Queues

Every queue between the parts has a size and a defined behavior when it is full. An event that carries state is never lost, and nothing that must keep a deadline waits for a queue.

- The core loop never waits for Discord. The first answer to an interaction goes out at once on a task of its own, because Discord drops it after 3 seconds.
- Changes to the same message, or to the same slash commands, go through one queue in order, because Discord applies overlapping requests in any order.
- A kind of request that Discord can hold back for minutes, such as a set of slash commands, gets a queue of its own, so that no post waits for it.
- A job that a full queue loses logs a warning, and its owner gets the same answer as for a failed request.
- The Discord shard loop never waits, because twilight's shard sends its heartbeats only while it is polled. When the core's queue is full, it loses the message or the interaction with a warning.
- The Minecraft handler, the token refresh, and the stop wait for room in the core's queue. A system of azalea cannot wait, so it keeps only the newest value, and the handler gives that to the core on its next game tick.
- The priority queue has no bound, so only an event that belongs to something in flight, or whose number Discord limits, goes into it. It takes what must not come too late or get lost, such as the bot's access and a join to the server.
- The core waits for room only in the store writes, because a lost write stays wrong. For another queue whose jobs must not get lost, such as the role sync, the core sends no more jobs than fit and keeps the rest itself.
- A line for the game that nobody waits for goes behind the lines that somebody waits for. A line that the bridge sends again on its own gets a growing pause, which one success does not end, because each line delays guild chat.
- A stop has 5 seconds for what still waits for Discord. A new queue says what happens to its waiting jobs then: they go out, they are recorded as lost, or the next start makes them again.
