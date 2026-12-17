# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server. It runs as one container image.

Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it.

## Status

Hybridge is in early development. The [spec](https://github.com/kwissss/hybridge/issues/1) lists the planned features.

## Features

- Guild chat and officer chat go both ways, each with its own bridge channel on Discord.
- Long Discord messages split into parts that the [Pridge](https://modrinth.com/mod/pridge) mod joins again.
- Guild notifications, such as joins, promotions, and level-ups, shows on Discord.
- Members link their Discord and Minecraft accounts, and Discord roles and nicknames can follow the guild.
- With the Hypixel API key, Hybridge links guild members whose Hypixel profile names their Discord account. The next time the member speaks in a bridge channel, the bot sends them a silent DM about the link, or replies in the channel if they take no DMs. Unlinked members are not linked again until their profile names another Discord account.
- Guild management configures everything on Discord with `/config`.

Commands work as slash commands, and with the prefix in the game and the bridge channels, for example `!online`. Commands that show Hypixel's guild output work as slash commands only.

| Command | What it does |
| --- | --- |
| `level [player]` | shows a player's SkyBlock level |
| `online [rank] [count]` | lists the online guild members |
| `status` | shows the connections and the uptime |
| `help` | lists the commands |
| `/config [area]` | opens the panel, where officers edit the MOTD and the bans and see the members, and admins change the settings |
| `/reconnect`, `/logout` | starts a new Minecraft session, or logs the bridge account out, for admins |
| `/mute`, `/unmute`, `/invite`, `/kick`, `/promote`, `/demote`, `/setrank` | runs the guild command, for officers |
| `/accept <player>` | accepts a join request, for officers |
| `/ban <player> <reason> [duration]`, `/unban <player>` | bans a player from the guild or lifts the ban, for officers |
| `/join <guild>`, `/leave` | joins or leaves a guild with the bridge account, for admins |
| `/guildinfo`, `/quest`, `/top`, `/member <player>` | shows guild information |
| `/history`, `/log`, `/slow` | shows the guild history or the audit log, or turns slow chat on or off, for officers |
| `/link [player]`, `/unlink` | links or unlinks your Minecraft account |
| `inactivity <duration> [reason]`, `back [player]` | tells the officers that you are away, or ends the notice early. Officers can end a player's notice with `/back <player>` |
| `/forcelink <member> <player>` | links a member to a Minecraft account without proof, and replaces their old links, for admins |

Officer commands run through the bridge account, so Hypixel's rank limits apply. Each one posts an audit entry in the log channel. `/kick`, `/leave`, and `/logout` ask you to type the name first.

Each join request comes to the officers as one card with an Accept button. The card shows the player's link, ban state, place on the waitlist, and SkyBlock level, which needs the Hypixel API key. When the player joins, or when the request expires after 5 minutes, the card says so and loses the button.

A ban keeps a player out of the guild. A banned player's join request comes without an Accept button, and Hybridge kicks a banned player who joins anyway. A ban of a guild member asks whether to kick them now.

Daily limits protect the guild from a rogue or stolen officer account. By default, each officer can kick 10, mute 20, and ban 5 times in 24 hours. After that, Hybridge refuses the command and posts an alert in the log channel. The kick that follows a ban counts only as the ban. Admins have no limit, and they change or turn off each limit with `/config` on the Access page.

Approval requests are off by default. On the Access page, an admin can turn them on for kicks, bans, and demotions. An officer's command then posts an approval request in the officer channel, and the action runs only after another officer or an admin presses Approve. The officer who asked cannot answer their own request. A request ends after 24 hours, and a DM tells the officer who asked when a request is denied or ends. An approved action counts against the daily limit of the officer who asked, and the audit entry names both officers. Admins need no approval. A restart ends each open request: Hybridge removes its buttons and tells the officer who asked.

A purge kicks the guild members who fail the stay conditions. An admin opens it with the Purge members button on the Members page of `/config` and sets the conditions there: the most days since a member was last seen and, with the Hypixel API key, the least guild experience in 7 days and the days that protect a new member. Hybridge lists the members who fail a condition and kicks them one at a time after the admin confirms. Protected ranks, members with an inactivity notice, and members whom Hybridge has not seen yet are never on the list. Stop ends the kicks, and each kick posts an audit entry. Only admins can purge, so the kicks do not count against a daily limit.

Auto-accept is off by default. An admin turns it on with `/config` on the Joining page. It then accepts a join request from a player who is not banned and has a linked Discord account. An admin can also set a minimum SkyBlock level, which needs the Hypixel API key. A request that fails a check goes to the officers with the reason. Each auto-accept posts an audit entry.

The waitlist lets linked players queue for a full guild. An admin picks a channel on the Joining page, and Hybridge posts a sign-up message with Join and Leave buttons there. The message shows how many players wait. Officers see the queue on the Joining page and can remove a player from it. While players wait, a join request from outside the queue goes to the officers, and auto-accept takes no one.

Hybridge reads `g info` to find a free slot: after a leave or a kick, a sign-up, the end of an offer, each login, when the waitlist opens, and every hour while players wait. The first player in the queue then gets an offer: `g invite` and a DM with the buttons Send the invite again, Later, and No thanks. The offer holds the slot for 24 hours, because an offline invite lasts only 5 minutes after the player comes online. Hybridge accepts a join request from the offer holder at once, also with auto-accept off. Later moves the player to the end of the queue. If the invite or the DM fails, the log channel gets an alert.

The welcome message greets each player who joins the guild with a line in guild chat. It is off by default. An admin turns it on and writes it on the Joining page, with `{player}` for the player's name. With a 16-character name and after the filtered words, the line must fit in 255 bytes. A banned player who joins gets no welcome.

## Before you start

### Bridge account

The bridge account is the Minecraft account that Hybridge logs in with.

1. Use a separate Minecraft account, not your own.
2. Invite it to your guild. Hybridge accepts the invitation by itself.
3. Give it a guild rank as described in [Guild rank](#guild-rank).
4. Keep its game language on English, and its guild join and leave notifications on.

> [!WARNING]
> Hypixel can ban a bridge account.

On the first start, Hybridge posts a Microsoft login link in the log and the log channel. Open it and log in with the bridge account.

Hypixel can mute an account for spam, advertising, or numbers that look like an IP address. Hybridge cuts a Discord message to four lines in the game, and writes `192.168.0.1` as `192,168,0,1`.

#### Guild rank

The moderation commands run as the bridge account, so the guild rank of the bridge account decides what they can do. Hypixel lets a rank kick, mute, promote, and demote members only up to its own rank. Give the bridge account the highest rank below Guild Master, usually the officer rank, so that the commands work on all other members.

In the game, the Guild Master turns on these permissions for the rank with `/g permissions`:

| Permission | Needed for |
| --- | --- |
| Officer Chat | the officer channel |
| Invite members | `/invite` and the waitlist offers |
| Kick Members | `/kick`, and the kick of a banned player |
| Mute Members | `/mute` and `/unmute` |
| Change ranks | `/promote`, `/demote`, and `/setrank` |
| Modify Guild MOTD | the MOTD page |
| Audit Log | `/log` |

If the rank lacks a permission, the command fails, and the officer sees Hypixel's reply.

### Discord bot

1. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications/select/bot) and copy the bot token.
2. Under "Privileged Gateway Intents", turn on the Message Content intent. For auto-links, also turn on the Server Members intent.
3. Invite the bot to your server with the OAuth2 scope `bot`.
4. In the bridge channels, let it view the channel, send messages, read the message history, and add reactions.
5. For the role sync, give it Manage Roles and Manage Nicknames, and move its role above the synced roles.

### Hypixel API key

The key is optional. SkyBlock lookups, auto-links, and the guild experience and join dates on the Members page need it. Without it, the Members page shows only the data from the game. Register a Personal application in the [Hypixel Developer Dashboard](https://developer.hypixel.net/) and set its key in `HYBRIDGE__HYPIXEL__API_KEY`.

The Members page reads the guild from the Hypixel API. The [API Policy](https://developer.hypixel.net/policies) allows this kind of guild activity tracking only with a personal application, which Hypixel grants only to the owner of a guild. So the guild owner registers the key for guild data. The policy also asks for no more than one request for the same player an hour. Hybridge reads the guild only when an officer opens the Members page, never on a timer, and keeps the answer for an hour. A member shows guild experience and a join date once the bridge has seen them in the game.

## Run with Docker Compose

1. Copy [`deploy/compose.yaml`](deploy/compose.yaml) into an empty directory.
2. Write the bot token into a file named `discord-token` there.
3. Run `chmod 400 discord-token`, then `sudo chown 65532:65532 discord-token`, so that only the container user can read it.
4. Run `docker compose up -d`, then run `/config` on Discord.

> [!WARNING]
> Keep the `config` volume on a local disk. It holds the SQLite database, which a network file system such as NFS can corrupt.

## Run on Kubernetes

Install the Helm chart in [`charts/hybridge`](charts/hybridge), which each release also publishes to `oci://ghcr.io/kwissss/charts/hybridge`. Its README lists the values.

```sh
kubectl create secret generic hybridge-discord --from-literal=HYBRIDGE__DISCORD__TOKEN=<your bot token>
helm install hybridge oci://ghcr.io/kwissss/charts/hybridge --set discord.existingSecret=hybridge-discord
```

Then run `/config` on Discord.

## Configuration

Hybridge needs only `HYBRIDGE__DISCORD__TOKEN` to start. Everything else is set with `/config` on Discord, by admins and by members with Manage Server. A setting can also come from an environment variable, which then locks it in the panel.

| Setting | Variable | Default |
| --- | --- | --- |
| `discord.token` | `HYBRIDGE__DISCORD__TOKEN` | required |
| `discord.guild_channel` | `HYBRIDGE__DISCORD__GUILD_CHANNEL` | none, so nothing is relayed |
| `discord.officer_channel` | `HYBRIDGE__DISCORD__OFFICER_CHANNEL` | none |
| `discord.log_channel` | `HYBRIDGE__DISCORD__LOG_CHANNEL` | none, so alerts go to the log only |
| `discord.officer_roles` | `HYBRIDGE__DISCORD__OFFICER_ROLES` | none |
| `discord.admin_roles` | `HYBRIDGE__DISCORD__ADMIN_ROLES` | none |
| `discord.verified_role` | `HYBRIDGE__DISCORD__VERIFIED_ROLE` | none |
| `discord.guild_member_role` | `HYBRIDGE__DISCORD__GUILD_MEMBER_ROLE` | none |
| `discord.rank_roles` | `HYBRIDGE__DISCORD__RANK_ROLES` | none, written as `Officer=123,Member=456` |
| `discord.sync_nicknames` | `HYBRIDGE__DISCORD__SYNC_NICKNAMES` | `false` |
| `discord.auto_link` | `HYBRIDGE__DISCORD__AUTO_LINK` | `true`, and it needs the Hypixel API key |
| `relay.link_encoder` | `HYBRIDGE__RELAY__LINK_ENCODER` | `pridge`, or `none` for `[link]` |
| `relay.filtered_words` | `HYBRIDGE__RELAY__FILTERED_WORDS` | none, written as `word,two words` |
| `guild_notifications.enabled` | `HYBRIDGE__GUILD_NOTIFICATIONS__ENABLED` | `true` |
| `guild_notifications.channel` | `HYBRIDGE__GUILD_NOTIFICATIONS__CHANNEL` | the guild channel |
| `joining.auto_accept` | `HYBRIDGE__JOINING__AUTO_ACCEPT` | `false` |
| `joining.min_level` | `HYBRIDGE__JOINING__MIN_LEVEL` | `0`, so auto-accept checks no SkyBlock level |
| `joining.waitlist_channel` | `HYBRIDGE__JOINING__WAITLIST_CHANNEL` | none, so the waitlist is closed |
| `inactivity.max_duration` | `HYBRIDGE__INACTIVITY__MAX_DURATION` | `30d`, the longest inactivity notice, written as `2 weeks` or `14d` |
| `joining.welcome` | `HYBRIDGE__JOINING__WELCOME` | `false` |
| `joining.welcome_template` | `HYBRIDGE__JOINING__WELCOME_TEMPLATE` | `Welcome to the guild, {player}!` |
| `limits.kicks` | `HYBRIDGE__LIMITS__KICKS` | `10` a day for each officer, or `off` |
| `limits.mutes` | `HYBRIDGE__LIMITS__MUTES` | `20` a day for each officer, or `off` |
| `limits.bans` | `HYBRIDGE__LIMITS__BANS` | `5` a day for each officer, or `off` |
| `approval.kick` | `HYBRIDGE__APPROVAL__KICK` | `false` |
| `approval.ban` | `HYBRIDGE__APPROVAL__BAN` | `false` |
| `approval.demote` | `HYBRIDGE__APPROVAL__DEMOTE` | `false` |
| `purge.last_seen_days` | `HYBRIDGE__PURGE__LAST_SEEN_DAYS` | `off`, or the most days since a member was last seen |
| `purge.min_experience` | `HYBRIDGE__PURGE__MIN_EXPERIENCE` | `off`, or the least guild experience in 7 days, with the Hypixel API key |
| `purge.new_member_days` | `HYBRIDGE__PURGE__NEW_MEMBER_DAYS` | `off`, or the days that keep a new member off the purge list, with the Hypixel API key |
| `purge.protected_ranks` | `HYBRIDGE__PURGE__PROTECTED_RANKS` | none, written as `Guild Master,Officer` |
| `hypixel.api_key` | `HYBRIDGE__HYPIXEL__API_KEY` | none |
| `commands.prefix` | `HYBRIDGE__COMMANDS__PREFIX` | `!` |
| `metrics.enabled` | `HYBRIDGE__METRICS__ENABLED` | `true` |
| `metrics.port` | `HYBRIDGE__METRICS__PORT` | `9090` |

Each variable also has a `_FILE` form that reads the value from a file. If a variable is wrong, Hybridge does not start and logs all errors.

## Operations

- Logs are JSON lines on stdout.
- Port 8080 serves `/health`, `/healthz/liveness`, and `/healthz/readiness`. Hybridge is ready while both connections are up.
- Port 9090 serves Prometheus metrics at `/metrics`. The metrics are listed under [OpenTelemetry](#opentelemetry).
- The database `hybridge.db` holds the Microsoft refresh token, so protect its backups like the bridge account.
- After a lost connection, Hybridge reconnects with a growing wait, up to 5 minutes. Some disconnects stop the reconnects until you restart Hybridge. These are a ban or a block, a login of the bridge account from somewhere else, and a Minecraft version that Hypixel refuses.

### Unhandled lines

Hybridge logs each chat line from the game that it does not understand, such as a lobby line, a message that Hypixel changed, or a message that no feature reads yet. These lines show what Hybridge should learn next, so please send them in.

- Each entry is at info level with the target `hybridge::unhandled`. The field `line` holds the full text of the line. Nothing is hidden, so a line can contain player names and chat.
- Each distinct line is logged once a day. The first entry comes when the line first comes. After 24 hours, if the line came again, a new entry has the number of times in `count`. A line that does not come again for 24 hours is forgotten.
- The entries go to the OpenTelemetry collector with the other logs.
- To find them, filter the logs on the target, for example with `jq 'select(.target == "hybridge::unhandled") | .fields'`. To turn them off, set `RUST_LOG=info,opentelemetry_sdk=warn,hybridge::unhandled=off`.

To send them in, [open an issue](https://github.com/kwissss/hybridge/issues/new) with the lines. Remove the player names and chat that you do not want to share.

### OpenTelemetry

Hybridge can also send traces, metrics, and logs to an OpenTelemetry collector over OTLP. The export is off until you set `OTEL_EXPORTER_OTLP_ENDPOINT`, for example to `http://otel-collector:4318`. Hybridge sends OTLP only over HTTP with protobuf, so use the HTTP port of the collector, which is usually 4318. The logs on stdout and `/metrics` stay on.

| Variable | Default |
| --- | --- |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | none, so a signal is exported only if its own endpoint is set |
| `OTEL_SERVICE_NAME` | `hybridge` |
| `OTEL_TRACES_EXPORTER`, `OTEL_METRICS_EXPORTER`, `OTEL_LOGS_EXPORTER` | `otlp`, or `none` to keep that signal off |
| `OTEL_EXPORTER_OTLP_PROTOCOL` | `http/protobuf`, the only value that Hybridge accepts |

Each signal can also have its own endpoint, such as `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`, with the full URL that ends in `/v1/traces`, `/v1/metrics`, or `/v1/logs`. A signal with its own endpoint is exported even if `OTEL_EXPORTER_OTLP_ENDPOINT` is unset. If one of the variables above or an endpoint or protocol of a signal is wrong, Hybridge does not start and names the variable.

The OpenTelemetry SDK reads the other standard variables itself, such as `OTEL_EXPORTER_OTLP_HEADERS` for a token, `OTEL_EXPORTER_OTLP_COMPRESSION` with `gzip` or `zstd`, `OTEL_RESOURCE_ATTRIBUTES`, and `OTEL_TRACES_SAMPLER`. If the SDK cannot read one of these values, it logs a warning and uses its default. The start log shows the variables in the table, and each other `OTEL_*` variable that is set, with the headers hidden. These variables have no `_FILE` form. If a log collector already reads stdout, set `OTEL_LOGS_EXPORTER=none`, so that each log line arrives once.

Each event that Hybridge handles, such as a chat line or a slash command, starts a trace. Its actions, such as a Discord post, and the requests to Discord, Hypixel, and Mojang are spans in that trace. A log line written during a trace carries its trace ID. A tick, which comes ten times a second, gets a trace only when it does something.

| Metric | Type | Meaning |
| --- | --- | --- |
| `hybridge_build_info` | gauge | 1, with the version as a label |
| `hybridge_connected` | gauge | 1 while Hybridge is connected, for each `side`: `minecraft` or `discord` |
| `hybridge_messages_relayed_total` | counter | the messages that reached the other side, for each `to` side and `chat`: `guild` or `officer`. A message to the game counts when the game shows it, and a message to Discord counts when Discord takes the post. |
| `hybridge_bridge_account_muted` | gauge | 1 while Hypixel reports the bridge account as muted |
| `hybridge_bridge_account_in_guild` | gauge | 0 while Hypixel reports the bridge account outside a guild |
| `hybridge_event_duration_seconds` | histogram | the time to handle an event and apply its actions, for each `event` |
| `http_client_request_duration_seconds` | histogram | the requests to Discord, Hypixel, and Mojang, for each host, method, path, and status or `error_type` |
| `hybridge_hypixel_rate_limit_remaining` | gauge | the requests left for the Hypixel API key until its limit resets |

The two bridge account metrics have no value until Hypixel shows how the account stands, and the rate limit metric has none until the first request to Hypixel. In a path, IDs, tokens, and emoji are replaced, for example `/channels/{id}/messages`, so each metric has few series. Over OTLP, the metric names use dots, such as `hybridge.connected`.

## Releases

Each release publishes one amd64 image to `ghcr.io/kwissss/hybridge`, with the tags `<version>` and `<major>.<minor>`. It also publishes the Helm chart to `oci://ghcr.io/kwissss/charts/hybridge` with the same version, pinned to the image digest. Each image has an SBOM and a build provenance attestation. Cosign keyless signing signs the chart and the attestation manifest of the image, which names the image digest. The summary of each release run lists the `cosign verify` commands.

## License

[MIT](LICENSE)
