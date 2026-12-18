# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server. It runs as one container image.

Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it.

## Status

Hybridge is in early development. The [spec](https://github.com/kwissss/hybridge/issues/1) lists the planned features.

## Features

- Guild chat and officer chat go both ways, each with its own bridge channel on Discord.
- The chat style decides how lines from the game look on Discord: an embed with the player's head and name, a card with the name, or a post as the player, either as a card or as plain text. The name never shows the Hypixel rank, and the rank color colors the post.
- Long Discord messages split into parts that the [Pridge](https://modrinth.com/mod/pridge) mod joins again.
- Guild notifications, such as joins, promotions, and level-ups, show on Discord.
- Members link their Discord and Minecraft accounts, and Discord roles and nicknames can follow the guild.
- Join roles go once to a linked member who joins the guild or links while in it, and a member who removes one keeps it off. A join role that an admin adds goes at once to every linked member in the guild.
- With the Hypixel API key, Hybridge links guild members whose Hypixel profile names their Discord account. The next time the member speaks in a bridge channel, the bot sends them a silent DM about the link, or replies in the channel if they take no DMs. Unlinked members are not linked again until their profile names another Discord account.
- Guild management configures everything on Discord with `/config`.

Commands work as slash commands, and with the prefix in the game and the bridge channels, for example `!online`. Commands that show Hypixel's guild output work as slash commands only.

| Command | What it does |
| --- | --- |
| `level [player]` | shows a player's SkyBlock level |
| `skills <player> [skill]`, `catacombs <player> [class]`, `slayer <player> [slayer]` | shows a player's skill average, Catacombs level, or slayer levels, or one of them |
| `online [rank] [count]` | lists the online guild members |
| `boop <player>` | makes the bridge account boop a player on Hypixel |
| `status` | shows the connections and the uptime |
| `help` | lists the commands |
| `/config [area]` | opens the panel, where officers edit the MOTD and the bans and see the members, and admins change the settings |
| `/reconnect`, `/logout` | starts a new Minecraft session, or logs the bridge account out, for admins |
| `/mute`, `/unmute`, `/invite`, `/kick`, `/promote`, `/demote`, `/setrank` | runs the guild command, for officers. `!invite <player>` also works in a bridge channel |
| `/accept <player>` | accepts a join request, for officers |
| `/ban <player> <reason> [duration]`, `/unban <player>` | bans a player from the guild or lifts the ban, for officers |
| `/join <guild>`, `/leave` | joins or leaves a guild with the bridge account, for admins |
| `/guildinfo`, `/quest`, `/top`, `/member <player>` | shows guild information |
| `/history`, `/log`, `/slow` | shows the guild history or the audit log, or turns slow chat on or off, for officers |
| `/link [player]`, `/unlink` | links or unlinks your Minecraft account |
| `inactivity <duration> [reason]`, `back [player]` | tells the officers that you are away, or ends the notice early. Officers can end a player's notice with `/back <player>` |
| `/forcelink <member> <player>` | links a member to a Minecraft account without proof, and replaces their old links, for admins |

Officer commands run through the bridge account, so Hypixel's rank limits apply. Each one posts an audit entry in the log channel. `/kick`, `/leave`, and `/logout` ask you to type the name first.

Each join request comes to the officers as one card with the player's details and an Accept button.

A ban keeps a player out of the guild, and Hybridge kicks a banned player who joins anyway.

Officers can also invite with the prefix in a bridge channel, for example `!invite Steve`. It works as `/invite` does, and the reply goes to the channel. The game does not see the message. In the game, officers use `/g invite`.

`/invite` sends no invite to a guild member or a banned player, and says why. When Mojang cannot answer, it sends the invite without these checks. When the invited player joins, the join notice names the officer who invited them.

An invite can give a rank, for example `/invite Steve Veteran` or `!invite Steve Veteran`. When the player joins, Hybridge runs `/g setrank` once, and the join notice and the audit entry name the rank. The option suggests the guild's ranks below the bridge account's rank, because Hypixel refuses the others. An officer can give the rank below their own guild rank, which Hybridge reads through their link, or the highest rank ceiling of their roles, whichever is higher. The same limit holds for `/setrank`, `/promote`, and `/demote`, also for the member's current rank. An officer with neither gives no rank, so they invite with the default rank only. Admins have no limit. When Hybridge has not read the member list yet, the command waits for it. An invite keeps its officer and rank across a restart of Hybridge.

Daily limits protect the guild from a rogue or stolen officer account: each officer can kick, mute, and ban only a set number of times in 24 hours. An admin changes or turns off each limit on the Limits page of `/config`, under Members and Staff.

Approval requests make an officer's kick, ban, or demotion wait until another officer or an admin approves it in the officer channel. An admin turns them on for each action on the Limits page.

Command permissions let trusted members use single officer commands without an officer role. On the Command permissions page, which the Staff and Access pages lead to, an admin gives a Discord role commands such as `/invite`, and its members then use them as officers do, also with the prefix. Each role can also have the highest guild rank that its members may give. Each change posts an audit entry.

A purge kicks the guild members who fail the stay conditions, such as the most days since a member was last seen. An admin sets the conditions and starts the purge on the Purge page of `/config`.

Automatic ranks promote guild members once a day along a ladder of ranks that an admin chooses. Each rank above the lowest asks for guild experience in 7 days, days in the guild, or a SkyBlock level. A member moves only up the ladder, and ranks off the ladder stay as they are. A change to the rules counts only after a preview of every promotion and an admin's Confirm. On the Automatic ranks page of `/config`, under Members, an admin sets the rules and turns automatic ranks on. Guild experience and SkyBlock levels need the Hypixel API key.

Auto-accept accepts a join request from a linked player who is not banned, and it can also check a minimum SkyBlock level. On the Joining page of `/config`, an admin turns it on.

The waitlist lets linked players queue for a full guild, and when a slot opens, the first player in the queue gets a guild invite and a DM. An admin opens the waitlist with a sign-up channel on the Joining page.

The welcome message greets each player who joins the guild with a line in guild chat. An admin turns it on and writes it on the Joining page, with `{player}` for the player's name.

## Before you start

### Bridge account

The bridge account is the Minecraft account that Hybridge logs in with.

1. Use a separate Minecraft account, not your own.
2. Invite it to your guild. Hybridge accepts the invitation by itself.
3. Give it a guild rank as described in [Guild rank](#guild-rank).
4. Keep its game language on English, and its guild join and leave notifications on.

> [!WARNING]
> Hypixel can ban a bridge account.

On the first start, Hybridge shows a Microsoft login link and its code to admins on the first page of `/config`, and posts the link in the log and the log channel. Open it and log in with the bridge account.

Until the bridge account is logged in and in a guild and the guild channel is set, the first page of `/config` shows a setup checklist. When an admin sets the log channel, Hybridge posts a status card there.

Hypixel can mute an account for spam, advertising, or numbers that look like an IP address. Hybridge cuts a Discord message to four lines in the game, and writes `192.168.0.1` as `192,168,0,1`.

#### Guild rank

Hypixel lets a rank kick, mute, promote, and demote members only up to its own rank. Give the bridge account the highest rank below Guild Master, and in the game, turn on these permissions for it with `/g permissions`:

| Permission | Needed for |
| --- | --- |
| Officer Chat | the officer channel |
| Invite members | `/invite` and the waitlist offers |
| Kick Members | `/kick`, the purge, and the kick of a banned player |
| Mute Members | `/mute` and `/unmute` |
| Change ranks | `/promote`, `/demote`, `/setrank`, and automatic ranks |
| Modify Guild MOTD | the MOTD page |
| Audit Log | `/log` |

When Hypixel refuses a feature that runs on its own, such as auto-accept or automatic ranks, for a missing permission, `/config` shows the feature as disabled and names the permission. Hybridge tries it again a day later, when the bridge account's rank changes, or when you press Check again on its page.

### Discord bot

1. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications/select/bot) and copy the bot token.
2. Under "Privileged Gateway Intents", turn on the Message Content intent. For auto-links, also turn on the Server Members intent.
3. Invite the bot to your server with the OAuth2 scope `bot`.
4. In the bridge channels, let it view the channel, send messages, read the message history, and add reactions. For the chat styles that post as the player, also give it Manage Webhooks there. Without it, Hybridge posts the lines as embeds and sends an alert.
5. For the role sync, give it Manage Roles and Manage Nicknames, and move its role above the synced roles.

When the bot lacks a permission that a feature needs, or cannot view and post in a channel that a setting names, `/config` shows the feature as disabled. The feature starts by itself once the bot has the permission.

### Hypixel API key

The key is optional. SkyBlock lookups, auto-links, and the guild data, such as guild experience and join dates, need it. Register a Personal application in the [Hypixel Developer Dashboard](https://developer.hypixel.net/) and set its key in `HYBRIDGE__HYPIXEL__API_KEY`. For guild data, the guild owner must register the personal key.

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

## Upgrades

When a new Hybridge starts, it updates the database `hybridge.db` to its schema. The schema only moves forward, and no version of Hybridge undoes an update. An older Hybridge refuses to start on a database that a newer one wrote, and logs that the database has a newer schema version.

So to go back to an older version, you also need the copy of the database from before the upgrade. To make and restore that copy, see [Backup and restore](#backup-and-restore).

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
| `discord.guild_member_roles` | `HYBRIDGE__DISCORD__GUILD_MEMBER_ROLES` | none, written as `123,456` |
| `discord.join_roles` | `HYBRIDGE__DISCORD__JOIN_ROLES` | none, written as `123,456` |
| `discord.rank_roles` | `HYBRIDGE__DISCORD__RANK_ROLES` | none, written as `Officer=123,Member=456` |
| `discord.sync_nicknames` | `HYBRIDGE__DISCORD__SYNC_NICKNAMES` | `false` |
| `discord.nickname_exempt_roles` | `HYBRIDGE__DISCORD__NICKNAME_EXEMPT_ROLES` | none, written as `123,456`. Nickname sync leaves the nickname of a member with one of these roles alone |
| `discord.auto_link` | `HYBRIDGE__DISCORD__AUTO_LINK` | `true`, and it needs the Hypixel API key |
| `relay.chat_style` | `HYBRIDGE__RELAY__CHAT_STYLE` | `embed`, or `card`, `player_card`, or `player`. The last two post through a webhook and need Manage Webhooks |
| `relay.link_encoder` | `HYBRIDGE__RELAY__LINK_ENCODER` | `pridge`, or `none` for `[link]` |
| `relay.filtered_words` | `HYBRIDGE__RELAY__FILTERED_WORDS` | none, written as `word,two words` |
| `guild_notifications.logins` | `HYBRIDGE__GUILD_NOTIFICATIONS__LOGINS` | `latest`, which deletes a player's login notice from the last hour when the next comes, or `on` or `off` |
| `guild_notifications.channel` | `HYBRIDGE__GUILD_NOTIFICATIONS__CHANNEL` | the guild channel |
| `joining.auto_accept` | `HYBRIDGE__JOINING__AUTO_ACCEPT` | `false` |
| `joining.min_level` | `HYBRIDGE__JOINING__MIN_LEVEL` | `0`, so auto-accept checks no SkyBlock level |
| `joining.waitlist_channel` | `HYBRIDGE__JOINING__WAITLIST_CHANNEL` | none, so the waitlist is closed |
| `inactivity.max_duration` | `HYBRIDGE__INACTIVITY__MAX_DURATION` | `30d`, the longest inactivity notice, written as `2 weeks` or `14d` |
| `joining.welcome` | `HYBRIDGE__JOINING__WELCOME` | `false` |
| `joining.welcome_template` | `HYBRIDGE__JOINING__WELCOME_TEMPLATE` | `Welcome to the guild, {player}!`, which must fit one line of guild chat |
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
| `auto_ranks.enabled` | `HYBRIDGE__AUTO_RANKS__ENABLED` | `false` |
| `hypixel_news.status` | `HYBRIDGE__HYPIXEL_NEWS__STATUS` | `true`, which posts each incident and update on Hypixel's status page in guild chat and the guild channel |
| `hypixel_news.skyblock_updates` | `HYBRIDGE__HYPIXEL_NEWS__SKYBLOCK_UPDATES` | `true`, which posts each new SkyBlock version in guild chat and the guild channel |
| `hypixel.api_key` | `HYBRIDGE__HYPIXEL__API_KEY` | none |
| `commands.prefix` | `HYBRIDGE__COMMANDS__PREFIX` | `!`, written as 1 to 5 characters without spaces |
| `metrics.enabled` | `HYBRIDGE__METRICS__ENABLED` | `true` |
| `metrics.port` | `HYBRIDGE__METRICS__PORT` | `9090` |

Each variable also has a `_FILE` form that reads the value from a file. If a variable is wrong, Hybridge does not start and logs all errors.

## Operations

- Logs are JSON lines on stdout.
- Port 8080 serves `/health`, `/healthz/liveness`, and `/healthz/readiness`. Hybridge is ready while both connections are up. During a stop, the endpoints keep answering and report not ready.
- Port 9090 serves Prometheus metrics at `/metrics`. The metrics are listed under [OpenTelemetry](#opentelemetry).
- The database `hybridge.db` holds the Microsoft refresh token, so protect its backups like the bridge account.
- If Hybridge cannot write to the database, for example because the disk is full, it posts an alert in the log channel, and another one when a write works again. Until then, changes stay in memory, and a restart loses them.
- After a lost connection, Hybridge reconnects with a growing wait, up to 5 minutes. Some disconnects stop the reconnects until you restart Hybridge. These are a ban or a block, a login of the bridge account from somewhere else, and a Minecraft version that Hypixel refuses.

### Backup and restore

Before a start changes the schema of an existing database, Hybridge writes a copy of it next to the database, named after the old schema version, for example `hybridge.db.v3.bak`. To go back to the older Hybridge, restore that copy. If Hybridge cannot write the copy, it does not start and does not change the database.

The image has no shell and no `sqlite3`, so a helper container does the work. Keep each copy private, because it holds the Microsoft refresh token.

With Docker Compose, `docker volume ls` shows the volume, which is named after the directory, for example `hybridge_config`. SQLite's `.backup` makes a consistent copy while Hybridge runs:

```sh
docker run --rm -v hybridge_config:/config:ro -v "$PWD":/backup alpine \
  sh -c 'apk add --no-cache sqlite && sqlite3 /config/hybridge.db ".backup /backup/hybridge.db" && chmod 600 /backup/hybridge.db'
```

To restore, run `docker compose stop`, then copy the backup into the volume and start again. Remove a leftover `hybridge.db-journal`, because SQLite would apply it to the restored database.

```sh
docker run --rm -v hybridge_config:/config -v "$PWD":/backup alpine \
  sh -c 'rm -f /config/hybridge.db-journal && cp /backup/hybridge.db /config/hybridge.db && chown 65532:65532 /config/hybridge.db && chmod 600 /config/hybridge.db'
docker compose start
```

On Kubernetes, stop Hybridge for the copy, because the PVC can usually be mounted on one node only. Run `kubectl scale deployment/<fullname> --replicas=0`, or `statefulset/<fullname>` with `controller.type: statefulset`. Then start a helper pod on the PVC. The PVC is `<fullname>`, `data-<fullname>-0` for a StatefulSet, or `persistence.existingClaim`.

```yaml
apiVersion: v1
kind: Pod
metadata:
  name: hybridge-backup
spec:
  securityContext: {runAsUser: 65532, runAsGroup: 65532}
  containers:
    - name: backup
      image: busybox
      command: [sleep, "3600"]
      volumeMounts: [{name: data, mountPath: /config}]
  volumes:
    - name: data
      persistentVolumeClaim: {claimName: <pvc>}
```

To back up, run `kubectl cp hybridge-backup:/config/hybridge.db hybridge.db`. To restore, run `kubectl exec hybridge-backup -- rm -f /config/hybridge.db-journal`, then `kubectl cp hybridge.db hybridge-backup:/config/hybridge.db`, then `kubectl exec hybridge-backup -- chmod 600 /config/hybridge.db`. Then delete the pod and scale Hybridge back to 1.

### Unhandled lines

Hybridge logs each chat line from the game that it does not understand, with the target `hybridge::unhandled`. To turn these entries off, set `RUST_LOG=info,opentelemetry_sdk=warn,hybridge::unhandled=off`. To help Hybridge learn these lines, [open an issue](https://github.com/kwissss/hybridge/issues/new) with them, without the player names and chat that you do not want to share.

Hybridge also logs each line that it sends to the game, as "sending a command" with the target `hybridge::minecraft`. These lines include chat from Discord.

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
| `hybridge_database_failed_writes_total` | counter | the writes to the database that failed, for each `what`, such as `bans` or `a setting` |
| `hybridge_event_duration_seconds` | histogram | the time to handle an event and apply its actions, without the Discord posts, for each `event` |
| `http_client_request_duration_seconds` | histogram | the requests to Discord, Hypixel, and Mojang, for each host, method, path, and status or `error_type` |
| `hybridge_hypixel_rate_limit_remaining` | gauge | the requests left for the Hypixel API key until its limit resets |

The two bridge account metrics have no value until Hypixel shows how the account stands, and the rate limit metric has none until the first request to Hypixel. In a path, IDs, tokens, and emoji are replaced, for example `/channels/{id}/messages`, so each metric has few series. Over OTLP, the metric names use dots, such as `hybridge.connected`.

## Releases

Each release publishes one amd64 image to `ghcr.io/kwissss/hybridge`, with the tags `<version>` and `<major>.<minor>`. It also publishes the Helm chart to `oci://ghcr.io/kwissss/charts/hybridge` with the same version, pinned to the image digest. Each image has an SBOM and a build provenance attestation. Cosign keyless signing signs the chart and the attestation manifest of the image, which names the image digest. The summary of each release run lists the `cosign verify` commands.

## License

[MIT](LICENSE)
