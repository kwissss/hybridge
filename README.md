# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server. It runs as one container image.

Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it.

## Status

Hybridge is in early development. More SkyBlock lookups and moderation commands are planned, and the [spec](https://github.com/kwissss/hybridge/issues/1) lists all planned features.

## Features

- Guild chat and officer chat go both ways, each with its own bridge channel on Discord.
- Long Discord messages split into parts that the [Pridge](https://modrinth.com/mod/pridge) mod joins again.
- Joins, leaves, promotions, guild level-ups, and other guild activity show in the guild bridge channel.

Commands work as slash commands on Discord, and with the prefix in the game and in the bridge channels, for example `!online`. Commands that show Hypixel's guild output, such as `/quest`, work as slash commands only. A slash command in a bridge channel also shows in the game.

| Command | What it does |
| --- | --- |
| `level [player]` | shows a player's SkyBlock level, or your own in the game |
| `online [rank] [count]` | lists the online guild members with the Discord names of linked members, only one rank, or only the number |
| `status` | shows the connections and the uptime |
| `/settings` | shows the configuration, for operators only |
| `/reconnect` | starts a new Minecraft session, for operators only |
| `/mute <player> <duration>`, `/unmute <player>` | mutes or unmutes a guild member, or the whole guild chat with `everyone`, for officers |
| `/invite`, `/kick`, `/promote`, `/demote` | runs the guild command for a player, for officers |
| `/setrank <player> <rank>` | gives a guild member a guild rank, for officers |
| `/accept <player>` | accepts a player's request to join the guild, for officers |
| `/join <guild>`, `/leave` | makes the bridge account ask to join a guild, or leave its guild after you type the guild name, for operators |
| `/guildinfo`, `/quest`, `/top`, `/member <player>` | shows the guild's info, the guild quest, today's top members, or a member's details |
| `/history`, `/log` | shows the guild events of the last 24 hours or the guild's audit log, for officers |
| `/motd preview`, `list`, `add`, `set`, `clear` | shows or changes the guild's MOTD, for officers |
| `/slow` | turns slow chat on or off, for officers |
| `/link [player]`, `/unlink` | links your Discord account to your Minecraft account, with a code that you type in guild chat or in a private message to the bridge account, or through the Discord name on your Hypixel profile, or removes the link |

Officers are the members with a role from `officer_roles`, and operators the members with a role from `operator_roles`. Discord's Administrator permission does not count.

A request to join the guild shows in the officer bridge channel, or in the admin channel if there is none, with an Accept button for officers.

Officer commands run through the bridge account, so Hypixel's rank limits apply. Only the officer sees Hypixel's reply. `/kick` needs a reason, and you confirm it by typing the player's name. Each of these commands posts an audit entry in the admin channel.

## Before you start

You need three things: a bridge account, a Discord bot, and, for lookups, a Hypixel API key.

### Bridge account

The bridge account is the Minecraft account that Hybridge logs in with. It reads and writes guild chat.

1. Use a separate Minecraft account for the bridge account, not your own account.
2. Invite the bridge account to your guild. While Hybridge runs and the bridge account is in no guild, it accepts the invitation at once. You can also run `/join <guild>` to send a join request from the bridge account.
3. For officer chat, give the bridge account a guild rank with access to officer chat.
4. For moderation commands, give the bridge account the highest guild rank below Guild Master.
5. Give that rank the guild permissions to mute, kick, invite, promote, and demote members.

Hypixel enforces its own rank limits on moderation commands. Hybridge keeps no copy of guild permissions. A command that Hypixel refuses gets Hypixel's reply.

> [!WARNING]
> If you use a bridge account, Hypixel can ban that account.

To log in, Hybridge shows a Microsoft code and a web address in the container log. If an admin channel is set, Hybridge also shows them there. Open the address and enter the code.

Hybridge keeps the Microsoft token in `microsoft-token.json` in the data volume. To log in with another account, or after a failed login, stop Hybridge, delete that file, and start Hybridge again.

Keep the bridge account's game language on English, and its guild join and leave notifications on (`/guild notifications`), because Hybridge reads the English chat lines. If guild chat is turned off for the bridge account, Hybridge turns it on again.

Hypixel refuses a message that repeats a recent one. It can mute an account for spam such as long pastes, for advertising, and for numbers that look like an IP address. Hybridge cuts a Discord message to four lines in the game, and it writes groups of digits with commas, so `192.168.0.1` becomes `192,168,0,1`.

### Discord bot

1. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications/select/bot).
2. On the Bot page, copy the bot token.
3. On the Bot page, under "Privileged Gateway Intents", turn on the Message Content intent. Hybridge needs it to relay Discord messages into the game.
4. Invite the bot to your Discord server with the OAuth2 scope `bot`. This scope also includes slash commands.
5. In each bridge channel, give the bot the permissions to view the channel, send messages, read the message history, and add reactions. In the admin channel, it needs to view the channel and send messages.
6. For the role sync, give the bot the permissions to manage roles and manage nicknames, and move its role above the roles that it syncs.

### Hypixel API key

The key is optional. Without it, everything except SkyBlock lookups works.

1. Log in to the [Hypixel Developer Dashboard](https://developer.hypixel.net/).
2. Register a Personal application for Hybridge.
3. Set its key in `HYBRIDGE__HYPIXEL__API_KEY`, or write it into a file that `HYBRIDGE__HYPIXEL__API_KEY_FILE` names.

The [Hypixel API policy](https://developer.hypixel.net/policies) requires its own application for each project, so each operator registers their own key.

## Run with Docker Compose

1. Copy [`deploy/compose.yaml`](deploy/compose.yaml) into an empty directory.
2. In that directory, write the bot token into a file named `discord-token`.
3. In `compose.yaml`, set `HYBRIDGE__DISCORD__GUILD_CHANNEL` to the ID of your guild bridge channel.
4. Run `chmod 400 discord-token`, then `sudo chown 65532:65532 discord-token`.
5. Run `docker compose up -d`.

Step 4 lets only the container user, UID 65532, read the token file. Run `chmod` first, because after `chown` you no longer own the file.

On the first start, Hybridge writes a commented default configuration file to `/config/config.toml` in the `config` volume. To change a configuration key, edit that configuration file and restart the container.

The example has a read-only root filesystem and drops all Linux capabilities. Hybridge keeps its state in the `data` volume. The health and metrics ports listen on `127.0.0.1` only.

## Run on Kubernetes

1. Write the bot token into a file named `discord-token`.
2. Create the secret: `kubectl create secret generic hybridge --from-file=discord-token=./discord-token`.
3. In the ConfigMap of `deploy/kubernetes/hybridge.yaml`, set `guild_channel` to the ID of your guild bridge channel.
4. Apply the example: `kubectl apply -f deploy/kubernetes/hybridge.yaml`.

The example runs one replica with the `Recreate` strategy, because two instances for one guild must never run at the same time. It runs under UID 10001 to show that any non-root UID works. It has a read-only root filesystem. The ConfigMap holds the configuration file, and a PersistentVolumeClaim holds `/data`.

## Configuration

Each configuration key comes from an environment variable, from the configuration file `/config/config.toml`, or from its default, in that order. Each `[section]` key in the configuration file maps to one variable: `port` in `[metrics]` is `HYBRIDGE__METRICS__PORT`.

| Key | Variable | Default |
| --- | --- | --- |
| `discord.token` | `HYBRIDGE__DISCORD__TOKEN` | required |
| `discord.admin_channel` | `HYBRIDGE__DISCORD__ADMIN_CHANNEL` | none, so alerts go to the log only |
| `discord.officer_roles` | `HYBRIDGE__DISCORD__OFFICER_ROLES` | none |
| `discord.operator_roles` | `HYBRIDGE__DISCORD__OPERATOR_ROLES` | none |
| `discord.guild_channel` | `HYBRIDGE__DISCORD__GUILD_CHANNEL` | required |
| `discord.officer_channel` | `HYBRIDGE__DISCORD__OFFICER_CHANNEL` | none, so officer chat is not relayed |
| `discord.linked_role` | `HYBRIDGE__DISCORD__LINKED_ROLE` | none, so no role for linked members |
| `discord.member_role` | `HYBRIDGE__DISCORD__MEMBER_ROLE` | none, so no role for guild members |
| `discord.rank_roles` | `HYBRIDGE__DISCORD__RANK_ROLES` | none, so no role for guild ranks |
| `discord.sync_nicknames` | `HYBRIDGE__DISCORD__SYNC_NICKNAMES` | `false` |
| `relay.link_encoder` | `HYBRIDGE__RELAY__LINK_ENCODER` | `pridge` |
| `relay.blocked_words` | `HYBRIDGE__RELAY__BLOCKED_WORDS` | none |
| `guild_activity.enabled` | `HYBRIDGE__GUILD_ACTIVITY__ENABLED` | `true` |
| `guild_activity.channel` | `HYBRIDGE__GUILD_ACTIVITY__CHANNEL` | the guild bridge channel |
| `hypixel.api_key` | `HYBRIDGE__HYPIXEL__API_KEY` | none, so lookups reply that they are not configured |
| `commands.prefix` | `HYBRIDGE__COMMANDS__PREFIX` | `!` |
| `metrics.enabled` | `HYBRIDGE__METRICS__ENABLED` | `true` |
| `metrics.port` | `HYBRIDGE__METRICS__PORT` | `9090` |

- Each variable also has a `_FILE` form, for example `HYBRIDGE__DISCORD__TOKEN_FILE=/run/secrets/discord-token`. Hybridge then reads the value from that file. Set either the variable or its `_FILE` form, not both.
- Hypixel treats a link in chat as advertising, so Hybridge never sends a link as it is. With `link_encoder` set to `pridge`, each link becomes a token that the [Pridge](https://modrinth.com/mod/pridge) mod turns back into a clickable link. With `none`, each link becomes `[link]` or `[image]`.
- A guild member who is muted in guild chat cannot write through a bridge channel with their linked Discord account until the mute ends. Their message gets ❌ and a note with the time left. Hybridge keeps the mutes in `mutes.json` in the data volume, so a restart keeps them.
- The role sync works for members who linked their accounts with `/link`. `linked_role` goes to every linked member, and `member_role` to linked members in the guild. `rank_roles` gives a role for each guild rank, as a table in the configuration file, for example `{ Officer = 123, Member = 456 }`, and as `Officer=123,Member=456` in the variable. `sync_nicknames` sets each linked member's nickname to their Minecraft name. Hybridge reads the guild's member list after each login and every 6 hours.
- `blocked_words` is a list in the configuration file, for example `["word", "two words"]`, and comma-separated in the variable. In a Discord message or a name, each one becomes `[censored]` before the message goes into the game. The match ignores case and finds whole words only.
- Hybridge never changes an existing configuration file.
- If a configuration key is wrong or missing, Hybridge does not start. It logs one list of all errors.
- To print the commented default configuration file, run the image with the arguments `config init`.

## Operations

- Logs: JSON lines on stdout only.
- Health: port 8080 serves `/health`, `/healthz/liveness`, and `/healthz/readiness`. Hybridge is ready only while both the Minecraft and the Discord connection are up.
- Metrics: port 9090 serves Prometheus metrics at `/metrics`. `hybridge_bridge_account_muted` is 1 and `hybridge_bridge_account_in_guild` is 0 while Hypixel refuses messages for that reason. Both are NaN until the first login.
- Shutdown: on SIGTERM, Hybridge posts the in-game lines that still wait for Discord and the offline notice. Discord messages that are still in the send queue get ❌.
- Admin channel: connects, disconnects, kick reasons, login errors, stops, and the Microsoft login prompt go to the log and to `discord.admin_channel`. The login prompt never goes to a bridge channel.
- Reconnects: after a kick, a lost connection, or a failed login, Hybridge waits 5 seconds. Each further failure doubles the wait, up to 5 minutes. After a ban, Hybridge stops reconnecting until you restart it.

## Releases

Each release publishes one amd64 image to `ghcr.io/kwissss/hybridge`, with the tags `<version>` and `<major>.<minor>`. Each image has an SBOM and a build provenance attestation, signed with cosign keyless signing. The summary of each release run lists the `cosign verify` commands.

## License

[MIT](LICENSE)
