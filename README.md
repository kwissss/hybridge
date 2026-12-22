# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server. It runs as one container image.

Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it.

## Status

Hybridge is in early development. The [spec](https://github.com/kwissss/hybridge/issues/1) lists the planned features.

## Features

- Guild chat and officer chat go both ways, each with its own bridge channel on Discord.
- Lines from the game show on Discord as a card, an embed, or a post as the player, with or without the head, the time, the Hypixel rank, and the guild rank.
- Long Discord messages split into parts that the [Pridge](https://modrinth.com/mod/pridge) mod joins again.
- Guild notifications, such as joins, promotions, and level-ups, show on Discord.
- Members link their Discord and Minecraft accounts, and with the Hypixel API key, Hybridge links them from their Hypixel profile.
- Discord roles and nicknames can follow the guild, and join roles go to linked members who join.
- Officers invite, kick, mute, ban, and change ranks from Discord, and each action posts an audit entry.
- Daily limits and approval requests protect the guild from a rogue or stolen officer account.
- Command permissions turn single officer commands on or off for a Discord role, and can give it /forcelink.
- A purge kicks the guild members who fail the conditions that an admin sets.
- Automatic ranks promote guild members once a day by guild experience, days in the guild, or SkyBlock level.
- Auto-accept, a waitlist for a full guild, and a welcome message handle new players.
- Hypixel status incidents and new SkyBlock versions show in guild chat and the guild channel, and so can new mayors, elections, and festivals. The Fishing Festival is the regular one of Marina's perk, not one that Jerry's Perkpocalypse or Foxy's Extra Event brings.
- Guild management configures everything on Discord with `/config`.

Commands work as slash commands, and with the prefix in the game and the bridge channels, for example `!online`. While `commands.in_game` is `false`, the bridge account answers no command in the game. A link code in guild chat still works then, and only Discord confirms the link. `/list` and the commands that show Hypixel's guild output work as slash commands only.

| Command                                                                             | What it does                                                                                                                            |
| ----------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `level [player]`                                                                    | shows a SkyBlock level                                                                                                                  |
| `skills <player> [skill]`, `catacombs <player> [class]`, `slayer <player> [slayer]` | shows skills, Catacombs, or slayer levels                                                                                               |
| `online [rank] [count]`                                                             | lists the online guild members on Discord, in the guild channel for the prefix in the game, and tells the game only how many are online |
| `/list`                                                                             | lists every guild member by rank                                                                                                        |
| `boop <player>`                                                                     | boops a player on Hypixel                                                                                                               |
| `status`                                                                            | shows the connections, the uptime, and the version                                                                                      |
| `help`                                                                              | lists the commands                                                                                                                      |
| `/config [area]`                                                                    | opens the settings panel                                                                                                                |
| `/reconnect`, `/logout`                                                             | starts a new Minecraft session, or logs the bridge account out, for admins                                                              |
| `/mute`, `/unmute`, `/invite`, `/kick`, `/promote`, `/demote`, `/setrank`           | runs the guild command, for officers                                                                                                    |
| `/accept <player>`                                                                  | accepts a join request, for officers                                                                                                    |
| `/ban <player> <reason> [duration]`, `/unban <player>`                              | bans or unbans a player, for officers                                                                                                   |
| `/join <guild>`, `/leave`                                                           | joins or leaves a guild, for admins                                                                                                     |
| `/guildinfo`, `/quest`, `/top [period]`, `/member <player>`                         | shows guild information                                                                                                                 |
| `/history`, `/log`, `/slow`                                                         | shows the guild history or the audit log, or turns slow chat on or off, for officers                                                    |
| `/link [player]`, `/unlink`                                                         | links or unlinks your Minecraft account                                                                                                 |
| `inactivity <duration> [reason]`, `back [player]`                                   | starts or ends an inactivity notice                                                                                                     |
| `/forcelink <member> <player>`                                                      | links a member without proof, for admins                                                                                                |

## Before you start

### Bridge account

The bridge account is the Minecraft account that Hybridge logs in with.

1. Use a separate Minecraft account, not your own.
2. Invite it to your guild. On the first setup, Hybridge accepts the invitation by itself. Once the bridge account has been in a guild, Hybridge posts each invitation in the log channel, and an admin presses Accept there.
3. Give it a guild rank as described in [Guild rank](#guild-rank).
4. Keep its game language on English, and its guild join and leave notifications on.

> [!WARNING]
> Hypixel can ban a bridge account.

On the first start, press Log in on the first page of `/config`. Hybridge answers with the Microsoft login link in a reply that only you can see, and the log also has the link. Open it and log in with the bridge account.

The Discord server where `/config` first opens becomes the bridge's server. Hybridge refuses `/config`, slash commands, and buttons from any other server. To change it later, see [Move to another Discord server](#move-to-another-discord-server).

Until setup is done, the first page of `/config` shows a checklist, and the log channel gets a status card.

To keep Hypixel from muting the bridge account, Hybridge cuts a Discord message to four lines in the game and breaks up numbers that look like an IP address.

#### Guild rank

Hypixel lets a rank kick, mute, promote, and demote members only up to its own rank. Give the bridge account the highest rank below Guild Master, and in the game, turn on these permissions for it with `/g permissions`:

| Permission        | Needed for                                             |
| ----------------- | ------------------------------------------------------ |
| Officer Chat      | the officer channel                                    |
| Invite members    | `/invite` and the waitlist offers                      |
| Kick Members      | `/kick`, the purge, and the kick of a banned player    |
| Mute Members      | `/mute` and `/unmute`                                  |
| Change ranks      | `/promote`, `/demote`, `/setrank`, and automatic ranks |
| Modify Guild MOTD | the MOTD page                                          |
| Audit Log         | `/log`                                                 |

Hybridge reads the permissions of its rank with `/g mypermissions` after each login and join. When a permission is missing, or Hypixel refuses a feature for it, `/config` shows the feature as disabled and names the permission.

On the first deployment, give the bridge account only Officer Chat. When the relay works, give it the other permissions for the features that you want. Until then, those features stay off.

On the Limits page of `/config`, admins can make a kick, a ban, or a demotion wait until another officer or an admin approves it. A guild can turn this on so that one officer account alone cannot kick, ban, or demote.

### Discord bot

1. In the [Discord Developer Portal](https://discord.com/developers/applications), click "New Application". In the dialog, type a name for the application, accept the terms, and click "Create".
2. On the Bot page, click "Reset Token". Copy the token into `HYBRIDGE__DISCORD__TOKEN`, because Discord shows the token only once.
3. Make the application private, so that only you can add the bot to a server. Until Hybridge knows the bridge's server, each server that the bot is in gets the commands, and the first server where `/config` opens becomes the bridge's server. After that, only the bridge's server has the commands, unless the bot is removed from it. Discord does not let an application with an install link become private, so start on the Installation page:
   1. Turn off "User Install".
   2. Set "Install Link" to "None".
   3. On the Bot page, turn off "Public Bot".
4. On the Bot page, under "Privileged Gateway Intents", turn on the Message Content intent. If you want the Link members page to also suggest server members with the same name as the player, turn on the Server Members intent too. Auto-links, role sync, and nickname sync work without it.
5. On the OAuth2 page, under "OAuth2 URL Generator", tick the scope `bot`. This scope also lets Hybridge create its slash commands. Under "Bot Permissions", tick View Channels, Send Messages, Read Message History, Add Reactions, Embed Links, Attach Files, Manage Webhooks, Manage Roles, and Manage Nicknames. The generated URL then ends in `permissions=939641920&integration_type=0&scope=bot`.
6. Open the generated URL. Add the bot to your server.
7. If a bridge channel is private, add the bot's role to that channel and allow View Channel. The other permissions come from the role.
8. For role sync, move the bot's role above the synced roles.

Manage Webhooks is for the chat look that posts as the player. Without it, Hybridge posts the chat lines as embeds and sends an alert. Without Embed Links, Hybridge posts cards instead of embeds. Without Attach Files, cards leave out the large head. When the bot lacks a permission or a channel that a feature needs, `/config` shows the feature as disabled until the bot has it.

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

## Move to another Discord server

To move the bridge to another server, an admin presses **Move to another server** on the Bridge page of `/config`, and then **Move**. Hybridge forgets the server at once. It also clears each channel and role setting that `/config` set, the role permissions, and the waitlist's sign-up message, because they belong to the old server. The old sign-up message shows that the waitlist is closed. The next `/config` in any server makes that server the bridge's server. If the variable `HYBRIDGE__DISCORD__GUILD_CHANNEL` sets the guild channel, the bridge stays on that channel's server, so the Bridge page has no **Move to another server**.

The variable `HYBRIDGE__DISCORD__SERVER` can name the bridge's server by its ID instead. Then the variable always wins: Hybridge ignores the server that it stored and stores none, the Bridge page has no **Move to another server**, and no other server can take over after a removal.

When the bot is removed from the bridge's server, Hybridge keeps that server and its settings. Until the bot is back, Hybridge relays nothing to or from Discord, posts nothing there, and changes no roles or nicknames. Once you invite the bot to the same server again, everything works as before, without `/config`. An outage of a Discord server doesn't count as a removal.

While the bot is not in the bridge's server, the first `/config` in another server moves the bridge there. Hybridge then clears the same settings as **Move to another server** does.

## Upgrades

When a new Hybridge starts, it updates the database `hybridge.db` to its schema. The schema only moves forward, and no version of Hybridge undoes an update. An older Hybridge refuses to start on a database that a newer one wrote, and logs that the database has a newer schema version.

So to go back to an older version, you also need the copy of the database from before the upgrade. To make and restore that copy, see [Backup and restore](#backup-and-restore).

## Configuration

Hybridge needs only `HYBRIDGE__DISCORD__TOKEN` to start. Everything else is set with `/config` on Discord, by admins and by members with Manage Server. A setting can also come from an environment variable, which then locks it in the panel.

| Setting                         | Variable                                   | Default                                                                               |
| ------------------------------- | ------------------------------------------ | ------------------------------------------------------------------------------------- |
| `discord.token`                 | `HYBRIDGE__DISCORD__TOKEN`                 | required                                                                              |
| `discord.server`                | `HYBRIDGE__DISCORD__SERVER`                | none, the server where `/config` first opens                                          |
| `discord.guild_channel`         | `HYBRIDGE__DISCORD__GUILD_CHANNEL`         | none                                                                                  |
| `discord.officer_channel`       | `HYBRIDGE__DISCORD__OFFICER_CHANNEL`       | none                                                                                  |
| `discord.log_channel`           | `HYBRIDGE__DISCORD__LOG_CHANNEL`           | none                                                                                  |
| `discord.officer_roles`         | `HYBRIDGE__DISCORD__OFFICER_ROLES`         | none                                                                                  |
| `discord.admin_roles`           | `HYBRIDGE__DISCORD__ADMIN_ROLES`           | none                                                                                  |
| `discord.verified_role`         | `HYBRIDGE__DISCORD__VERIFIED_ROLE`         | none                                                                                  |
| `discord.guild_member_roles`    | `HYBRIDGE__DISCORD__GUILD_MEMBER_ROLES`    | none, as `123,456`                                                                    |
| `discord.join_roles`            | `HYBRIDGE__DISCORD__JOIN_ROLES`            | none, as `123,456`                                                                    |
| `discord.rank_roles`            | `HYBRIDGE__DISCORD__RANK_ROLES`            | none, as `Officer=123,Member=456`                                                     |
| `discord.sync_nicknames`        | `HYBRIDGE__DISCORD__SYNC_NICKNAMES`        | `false`                                                                               |
| `discord.nickname_exempt_roles` | `HYBRIDGE__DISCORD__NICKNAME_EXEMPT_ROLES` | none, as `123,456`                                                                    |
| `discord.auto_link`             | `HYBRIDGE__DISCORD__AUTO_LINK`             | `true`                                                                                |
| `relay.chat_look`               | `HYBRIDGE__RELAY__CHAT_LOOK`               | `card`, `embed`, or `player`                                                          |
| `relay.card_head`               | `HYBRIDGE__RELAY__CARD_HEAD`               | `small`, `large`, or `off`                                                            |
| `relay.embed_head`              | `HYBRIDGE__RELAY__EMBED_HEAD`              | `true`                                                                                |
| `relay.player_post`             | `HYBRIDGE__RELAY__PLAYER_POST`             | `text` or `card`                                                                      |
| `relay.chat_time`               | `HYBRIDGE__RELAY__CHAT_TIME`               | `false`                                                                               |
| `relay.hypixel_rank`            | `HYBRIDGE__RELAY__HYPIXEL_RANK`            | `false`                                                                               |
| `relay.guild_rank`              | `HYBRIDGE__RELAY__GUILD_RANK`              | `true`                                                                                |
| `relay.chat_color`              | `HYBRIDGE__RELAY__CHAT_COLOR`              | `rank`, `plus`, `guild_rank`, or `none`                                               |
| `relay.link_encoder`            | `HYBRIDGE__RELAY__LINK_ENCODER`            | `pridge` or `none`                                                                    |
| `relay.filtered_words`          | `HYBRIDGE__RELAY__FILTERED_WORDS`          | none, as `word,two words`                                                             |
| `guild_notifications.logins`    | `HYBRIDGE__GUILD_NOTIFICATIONS__LOGINS`    | `grouped`, `latest`, `on`, or `off`                                                   |
| `guild_notifications.channel`   | `HYBRIDGE__GUILD_NOTIFICATIONS__CHANNEL`   | the guild channel                                                                     |
| `joining.auto_accept`           | `HYBRIDGE__JOINING__AUTO_ACCEPT`           | `false`                                                                               |
| `joining.min_level`             | `HYBRIDGE__JOINING__MIN_LEVEL`             | `0`                                                                                   |
| `joining.waitlist_channel`      | `HYBRIDGE__JOINING__WAITLIST_CHANNEL`      | none                                                                                  |
| `inactivity.max_duration`       | `HYBRIDGE__INACTIVITY__MAX_DURATION`       | `30d`, as `2 weeks` or `14d`                                                          |
| `joining.welcome`               | `HYBRIDGE__JOINING__WELCOME`               | `false`                                                                               |
| `joining.welcome_template`      | `HYBRIDGE__JOINING__WELCOME_TEMPLATE`      | `Welcome to the guild, {player}!`                                                     |
| `limits.kicks`                  | `HYBRIDGE__LIMITS__KICKS`                  | `10` a day, or `off`                                                                  |
| `limits.mutes`                  | `HYBRIDGE__LIMITS__MUTES`                  | `20` a day, or `off`                                                                  |
| `limits.bans`                   | `HYBRIDGE__LIMITS__BANS`                   | `5` a day, or `off`                                                                   |
| `approval.kick`                 | `HYBRIDGE__APPROVAL__KICK`                 | `false`                                                                               |
| `approval.ban`                  | `HYBRIDGE__APPROVAL__BAN`                  | `false`                                                                               |
| `approval.demote`               | `HYBRIDGE__APPROVAL__DEMOTE`               | `false`                                                                               |
| `purge.last_seen_days`          | `HYBRIDGE__PURGE__LAST_SEEN_DAYS`          | `off`, or a number of days                                                            |
| `purge.min_experience`          | `HYBRIDGE__PURGE__MIN_EXPERIENCE`          | `off`, or a number                                                                    |
| `purge.new_member_days`         | `HYBRIDGE__PURGE__NEW_MEMBER_DAYS`         | `off`, or a number of days                                                            |
| `purge.protected_ranks`         | `HYBRIDGE__PURGE__PROTECTED_RANKS`         | none, as `Guild Master,Officer`                                                       |
| `auto_ranks.enabled`            | `HYBRIDGE__AUTO_RANKS__ENABLED`            | `false`                                                                               |
| `hypixel_news.status`           | `HYBRIDGE__HYPIXEL_NEWS__STATUS`           | `true`                                                                                |
| `hypixel_news.skyblock_updates` | `HYBRIDGE__HYPIXEL_NEWS__SKYBLOCK_UPDATES` | `true`                                                                                |
| `hypixel_news.new_mayor`        | `HYBRIDGE__HYPIXEL_NEWS__NEW_MAYOR`        | `false`                                                                               |
| `hypixel_news.election_opens`   | `HYBRIDGE__HYPIXEL_NEWS__ELECTION_OPENS`   | `false`                                                                               |
| `hypixel_news.fishing_festival` | `HYBRIDGE__HYPIXEL_NEWS__FISHING_FESTIVAL` | `false`                                                                               |
| `hypixel_news.spooky_festival`  | `HYBRIDGE__HYPIXEL_NEWS__SPOOKY_FESTIVAL`  | `false`                                                                               |
| `hypixel_news.season_of_jerry`  | `HYBRIDGE__HYPIXEL_NEWS__SEASON_OF_JERRY`  | `false`                                                                               |
| `hypixel.api_key`               | `HYBRIDGE__HYPIXEL__API_KEY`               | none                                                                                  |
| `commands.prefix`               | `HYBRIDGE__COMMANDS__PREFIX`               | `!`, 1 to 5 characters without spaces that don't end in a dot after a letter or digit |
| `commands.in_game`              | `HYBRIDGE__COMMANDS__IN_GAME`              | `true`                                                                                |
| `metrics.enabled`               | `HYBRIDGE__METRICS__ENABLED`               | `true`                                                                                |
| `metrics.port`                  | `HYBRIDGE__METRICS__PORT`                  | `9090`                                                                                |
| `backups.keep`                  | `HYBRIDGE__BACKUPS__KEEP`                  | `7` daily backups, or `0` for none, only with the variable                            |

For login notices, `grouped` gathers the notices in one post, and `latest` posts each notice and deletes the member's previous one from the last hour. `on` posts and keeps all of them, and `off` posts none.

Each variable also has a `_FILE` form that reads the value from a file. If a variable is wrong, Hybridge does not start and logs all errors.

## Operations

- Logs are JSON lines on stdout. At the start, they name the version of Hybridge. A line written during a trace that is exported has the IDs of its trace and its span in the top-level fields `trace_id` and `span_id`.
- For each line that Hybridge sends to the game, the logs show its kind, such as `gc` or `g kick`. The text of the line is logged only at debug level (`RUST_LOG=info,opentelemetry_sdk=warn,hybridge::minecraft=debug`), because it can hold guild chat and officer chat.
- At debug level (`RUST_LOG=info,opentelemetry_sdk=warn,hybridge::discord::http=debug`), the logs show each request to Discord with its method, route, status, and duration, so a slow request shows.
- The logs repeat each alert of the log channel. An alert about a problem that a person must fix, such as a refused API key or reconnects that stopped, logs at `ERROR`. A problem that Hybridge recovers from or that touches one action, such as a disconnect, logs at `WARN`. Good news and normal events, such as "Back online", log at `INFO`. So a rule that pages on errors stays quiet for a disconnect that heals itself.
- Logs include each game line that Hybridge does not understand (`hybridge::unhandled`, which `RUST_LOG=info,opentelemetry_sdk=warn,hybridge::unhandled=off` turns off). To help Hybridge learn those lines, [open an issue](https://github.com/kwissss/hybridge/issues/new) with them.
- Port 8080 serves `/health`, `/healthz/liveness`, and `/healthz/readiness`. Hybridge is ready while both connections are up. It is live until its core handles no event for a minute. Then `/healthz/liveness` answers 503, so Kubernetes restarts it. Hybridge also exits with code 1 within 30 seconds after that, so Docker and systemd restart it too. During a stop, the endpoints keep answering and report not ready.
- Port 9090 serves Prometheus metrics at `/metrics`. The metrics are listed under [OpenTelemetry](#opentelemetry).
- The database `hybridge.db` holds the Microsoft refresh token, so protect its backups like the bridge account.
- If Hybridge cannot write to the database, for example because the disk is full, it posts an alert in the log channel, and another one when a write works again. Until then, changes stay in memory, and a restart loses them.
- Hypixel sends a keepalive each second. If none comes for 30 seconds, for example because a network change dropped the connection without closing it, Hybridge posts an alert in the log channel and starts a new session. If the Minecraft client neither disconnects nor connects within 2 minutes after that, Hybridge exits with code 1, so the container runtime restarts it. Hybridge starts this watch with the first keepalive after each connect. The chart's `HybridgeGameSilent` alert fires after 5 minutes without a keepalive, so it also catches a connection that never sent one.
- After a lost connection, Hybridge reconnects with a growing wait, up to 5 minutes. Some disconnects stop the reconnects until you restart Hybridge. These are a ban or a block, a login of the bridge account from somewhere else, and a Minecraft version that Hypixel refuses.
- If Hypixel cannot verify the username of the bridge account, for example after a name change, Hybridge logs in to Minecraft again with the same growing wait. The Microsoft login stays, so nobody needs to open a new login link.
- A Microsoft login link works for 15 minutes. When nobody uses it in time, Hybridge gets a new link at once and posts it in the log channel. A failed login waits longer after each try, up to 5 minutes.

### Backup and restore

Hybridge backs up its database once a day, at midnight UTC, or at the start when the day has no backup yet. The backups are in the folder `backups` beside the database, with the date in the name, for example `/config/backups/hybridge-2026-12-24.db`. Hybridge keeps the last 7 and deletes an older one only after a new backup is written. The variable `HYBRIDGE__BACKUPS__KEEP` changes how many it keeps, and `0` turns the backups off and deletes nothing. If a backup fails, Hybridge posts an alert in the log channel and tries again the next day or after a restart. Another alert says when a backup works again, unless Hybridge restarted in between.

These backups help when the database is damaged or a change went wrong. They are on the same volume as the database, so they are lost with the volume or the host. Copy the database or a backup to another host too, with the steps below.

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

To restore one of the daily backups, run the same steps with the backup's path on the volume, for example `cp /config/backups/hybridge-2026-12-24.db /config/hybridge.db` instead of `cp /backup/hybridge.db /config/hybridge.db`.

On Kubernetes, stop Hybridge for the copy, because the PVC can usually be mounted on one node only. Run `kubectl scale deployment/<fullname> --replicas=0`, or `statefulset/<fullname>` with `controller.type: statefulset`. Then start a helper pod on the PVC. The PVC is `<fullname>`, `data-<fullname>-0` for a StatefulSet, or `persistence.existingClaim`.

```yaml
apiVersion: v1
kind: Pod
metadata:
  name: hybridge-backup
spec:
  containers:
    - name: backup
      image: alpine
      command: [sh, -c, "apk add --no-cache sqlite && sleep 3600"]
      volumeMounts: [{ name: data, mountPath: /config }]
  volumes:
    - name: data
      persistentVolumeClaim: { claimName: <pvc> }
```

To back up, run `kubectl exec hybridge-backup -- sqlite3 /config/hybridge.db ".backup /tmp/hybridge.db"`, then `kubectl cp hybridge-backup:/tmp/hybridge.db hybridge.db`, then `chmod 600 hybridge.db`. Do not copy `hybridge.db` alone: if Hybridge stopped in the middle of a write, the rest of that write is in `hybridge.db-journal`, and `sqlite3` takes it into account. To restore, run `kubectl exec hybridge-backup -- rm -f /config/hybridge.db-journal`, then `kubectl cp hybridge.db hybridge-backup:/config/hybridge.db`, then `kubectl exec hybridge-backup -- sh -c 'chown 65532:65532 /config/hybridge.db && chmod 600 /config/hybridge.db'`. To restore one of the daily backups, run `kubectl exec hybridge-backup -- cp /config/backups/hybridge-2026-12-24.db /config/hybridge.db` instead of the `kubectl cp`. Then delete the pod and scale Hybridge back to 1.

### OpenTelemetry

Hybridge can also send traces, metrics, and logs to an OpenTelemetry collector over OTLP. The export is off until you set `OTEL_EXPORTER_OTLP_ENDPOINT`, for example to `http://otel-collector:4318`. Hybridge sends OTLP only over HTTP with protobuf, so use the HTTP port of the collector, which is usually 4318. The logs on stdout and `/metrics` stay on.

The exported logs and traces name only the kind of an error of a request to Discord, Hypixel, Mojang, or the player heads, with the HTTP status and Discord's error code where there is one. The error's full text can hold a message or a player's name, so it is only in the logs on stdout, in a second line with the target `hybridge::full_error`. Both lines have the same `trace_id` and `span_id`. A failed login, a failed token refresh, and a failed write or backup of the database follow the same rule, but an alert about a problem is exported with its whole text.

| Variable                                                              | Default                                                       |
| --------------------------------------------------------------------- | ------------------------------------------------------------- |
| `OTEL_EXPORTER_OTLP_ENDPOINT`                                         | none, so a signal is exported only if its own endpoint is set |
| `OTEL_SERVICE_NAME`                                                   | `hybridge`                                                    |
| `OTEL_TRACES_EXPORTER`, `OTEL_METRICS_EXPORTER`, `OTEL_LOGS_EXPORTER` | `otlp`, or `none` to keep that signal off                     |
| `OTEL_EXPORTER_OTLP_PROTOCOL`                                         | `http/protobuf`, the only value that Hybridge accepts         |

Each signal can also have its own endpoint, such as `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`, with the full URL that ends in `/v1/traces`, `/v1/metrics`, or `/v1/logs`. A signal with its own endpoint is exported even if `OTEL_EXPORTER_OTLP_ENDPOINT` is unset. If one of the variables above or an endpoint or protocol of a signal is wrong, Hybridge does not start and names the variable.

The OpenTelemetry SDK reads the other standard variables itself, such as `OTEL_EXPORTER_OTLP_HEADERS` for a token, `OTEL_EXPORTER_OTLP_COMPRESSION` with `gzip` or `zstd`, `OTEL_RESOURCE_ATTRIBUTES`, and `OTEL_TRACES_SAMPLER`. If the SDK cannot read one of these values, it logs a warning and uses its default. The start log shows the variables in the table, and each other `OTEL_*` variable that is set, with the headers hidden. These variables have no `_FILE` form. If a log collector already reads stdout, set `OTEL_LOGS_EXPORTER=none`, so that each log line arrives once.

An event that Hybridge handles, such as a chat line or a slash command, starts a trace when it does something. An event that changes nothing, such as most chat lines and ticks, gets no trace, but the event duration metric still counts it. The actions of the event, such as a Discord post, and the requests to Discord, Hypixel, Mojang, and the player heads at nmsr.nickac.dev are spans in that trace. The span of the event lasts until the last of them ends, while the event duration metric measures only the time in the core. The span of an action that waits in a queue starts when its work starts, so the wait is the gap before it, and the queue wait metric measures it. The request that lists the head emojis at the start has its own trace, `list_head_emojis`. Each Microsoft login and each refresh of the cached token has its own trace, `microsoft_login`, with a span for each step and the outcome in `hybridge.login.outcome`: `logged_in`, `refreshed`, `expired`, `failed`, or `stopped` when Hybridge stops during the login. A failure names the step that failed in `error.type`. The login code, its link, and the login tokens stay out of the traces and the exported logs, whatever `RUST_LOG` says. Each stop has its own trace, `stop`, with the reason in `hybridge.shutdown.reason`, also when the part that stopped is the core. The spans have attributes that start with `hybridge.`, such as the Discord channel, the interaction and its control, the kind of fetch, the player's UUID, the kind of a line from the game in `hybridge.minecraft.line.kind`, such as `guild_chat` or `logged_in`, the kind of a line that Hybridge sends to the game in `hybridge.minecraft.command`, such as `gc` or `g members`, the kind of an alert in `hybridge.alert`, such as `back_online` or `outside_guild`, and why Hybridge stops in `hybridge.shutdown.reason`: `sigterm`, `sigint`, or the part that stopped, such as `minecraft_thread` or `health_server`, or `minecraft_stuck` when the Minecraft client did not reconnect. They never hold a token, a message, or a command argument. An event that answers an earlier action, such as the message ID of a post, links to the trace of that action. A line that waits in the send queue, such as a Discord message for the game or the member list after a login, goes later with another event, such as a tick, and that event links to the trace of the event that queued the line. The event that ends a guild command, such as `/g members`, with Hypixel's answer or after 10 seconds without one, links to the span that sent the command's line. When an action fails for good, its span and the span of the event have the error status.

| Metric                                                | Type      | Meaning                                                                                                                                                                                                                                   |
| ----------------------------------------------------- | --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `hybridge_build_info`                                 | gauge     | 1, with the version as a label                                                                                                                                                                                                            |
| `hybridge_connected`                                  | gauge     | 1 while Hybridge is connected, for each `side`: `minecraft` or `discord`                                                                                                                                                                  |
| `hybridge_messages_relayed_total`                     | counter   | the messages that reached the other side, for each `to` side and `chat`: `guild` or `officer`. A message to the game counts when the game shows it, and a message to Discord counts when Discord takes the post.                          |
| `hybridge_messages_lost_total`                        | counter   | the Discord messages that Hybridge lost on the way to the game, for each `chat` and `reason`: `repeat`, `too_fast`, `refused`, `no_answer`, `too_old`, `disconnected`, or `stopping`. Messages of muted or banned authors do not count.   |
| `hybridge_bridge_account_muted`                       | gauge     | 1 while Hypixel reports the bridge account as muted                                                                                                                                                                                       |
| `hybridge_bridge_account_in_guild`                    | gauge     | 0 while Hypixel reports the bridge account outside a guild                                                                                                                                                                                |
| `hybridge_database_failed_writes_total`               | counter   | the writes to the database that failed, for each `what`, such as `bans` or `a setting`                                                                                                                                                    |
| `hybridge_database_failed_backups_total`              | counter   | the daily backups of the database that failed                                                                                                                                                                                             |
| `hybridge_queue_dropped_total`                        | counter   | the jobs that Hybridge lost because their queue was full, for each `queue`: `core_events` for the Discord events to the core, `posts` and `edits` for Discord, `role_sync` for the role sync, or `to_minecraft` for the lines to the game |
| `hybridge_queue_wait_seconds`                         | histogram | how long a job waited in its queue before its work started, for each `queue`: `posts`, `edits`, `role_sync`, `to_minecraft`, or `store` for the database                                                                                  |
| `hybridge_minecraft_last_line_timestamp_seconds`      | gauge     | the Unix time of the last line from the game                                                                                                                                                                                              |
| `hybridge_minecraft_last_keepalive_timestamp_seconds` | gauge     | the Unix time of the last keepalive from Hypixel, or of the last connect to Hypixel if no keepalive came since                                                                                                                            |
| `hybridge_event_duration_seconds`                     | histogram | the time to handle an event and apply its actions, without the Discord posts, for each `event`                                                                                                                                            |
| `http_client_request_duration_seconds`                | histogram | the requests to Discord, Hypixel, Mojang, and the player heads, for each host, method, path, and status or `error_type`                                                                                                                   |
| `hybridge_hypixel_rate_limit_remaining`               | gauge     | the requests left for the Hypixel API key until its limit resets                                                                                                                                                                          |

The two bridge account metrics have no value until Hypixel shows how the account stands, the last line metric has none until the first line from the game, and the rate limit metric has none until the first request to Hypixel. In a path, IDs, tokens, and emoji are replaced, for example `/channels/{id}/messages`, so each metric has few series. Over OTLP, the metric names use dots, such as `hybridge.connected`.

On Kubernetes, `monitoring.prometheusRule.enabled` in the Helm chart adds alerts for a connection that stays lost for 10 minutes, failed database writes, lost jobs in a full queue, a connection to Minecraft without a keepalive for 5 minutes, and a bridge account that is muted or outside a guild.

## Releases

Each release publishes one amd64 image to `ghcr.io/kwissss/hybridge`, with the tags `<version>` and `<major>.<minor>`. It also publishes the Helm chart to `oci://ghcr.io/kwissss/charts/hybridge` with the same version, pinned to the image digest. Each image has an SBOM and a build provenance attestation. Cosign keyless signing signs the chart and the attestation manifest of the image, which names the image digest. The summary of the Publish run of each release lists the `cosign verify` commands.

## License

[MIT](LICENSE)
