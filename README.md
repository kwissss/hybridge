# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server. It runs as one container image.

## Status

Hybridge is in early development. It relays guild chat and officer chat in both directions, posts guild activity, and has commands for members and operators. SkyBlock lookups and moderation commands are planned. The [spec](https://github.com/kwissss/hybridge/issues/1) lists all planned features.

## Features

Relay:

- Guild chat and officer chat go both ways, each with its own relay channel on Discord. The officer relay needs a bridge account with a guild rank that can use officer chat.
- In-game lines appear on Discord as embeds with the player's rank, rank color, and skin head. A player's lines from about one second share one post. Discord loads the skin head from mc-heads.net.
- Discord messages appear in the game as `<author>: <message>`. Mentions, emoji, stickers, and replies become readable text, and long messages split into parts that the [Pridge](https://modrinth.com/mod/pridge) mod joins again.
- A Discord message that waits for the game gets ⏳. A message that Hypixel refuses gets ❌, and Hybridge does not send it again.
- Everything Hybridge posts on Discord is an embed with a timestamp.

Guild activity:

- Joins, leaves, kicks, promotions, demotions, mutes, and members who log in or out appear as compact embeds in the guild relay channel, or in `guild_activity.channel`. Set `guild_activity.enabled` to `false` to turn them off.

Commands:

- `online` lists the online guild members, and `status` shows the connections. They work as slash commands on Discord and with the prefix in guild chat and officer chat, for example `!online`. Each member can use each command once every 10 seconds.
- `/settings` shows each effective setting and its source, with secrets hidden. `/reconnect` starts a new Minecraft session. Only members with a role from `operator_roles` can use them, and only they see the replies. For operators, `/status` also shows the uptime and the length of the send queue.
- A member with several roles gets the highest level. Discord's Administrator permission grants nothing in Hybridge.

Notices:

- After each login, the bridge account writes "The bridge is online." in guild chat. Hypixel's answer shows at once whether the account can speak.

In the guild relay channel:

- A green "The bridge is online." when both connections are up.
- A red "The bridge is offline." when the Hypixel connection drops or Hybridge stops.
- A yellow "The bridge is reconnecting." after `/reconnect`. If Hypixel is not back after a minute, "The bridge is offline." follows.

## Before you start

You need three things: a bridge account, a Discord bot, and, for lookups, a Hypixel API key.

### Bridge account

The bridge account is the Minecraft account that Hybridge logs in with. It reads and writes guild chat.

1. Use a separate Minecraft account for the bridge account, not your own account.
2. Invite the bridge account to your guild.
3. For officer chat, give the bridge account a guild rank with access to officer chat.
4. For moderation commands, give the bridge account the highest guild rank below Guild Master.
5. Give that rank the guild permissions to mute, kick, invite, promote, and demote members.

Hypixel enforces its own rank limits on moderation commands. Hybridge keeps no copy of guild permissions. A command that Hypixel refuses gets Hypixel's reply.

> [!WARNING]
> If you use a bridge account, Hypixel can ban that account.

Hybridge logs in with the Microsoft device-code flow. In this flow, Hybridge shows a code and a web address in the container log. You open the address in a browser and enter the code to approve the login.

### Discord bot

1. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications/select/bot).
2. On the Bot page, copy the bot token.
3. On the Bot page, under "Privileged Gateway Intents", turn on the Message Content intent. Hybridge needs it to relay Discord messages into the game.
4. Invite the bot to your Discord server with the OAuth2 scope `bot`. This scope also includes slash commands.
5. In each relay channel, give the bot the permissions to view the channel, send messages, read the message history, and add reactions. In the admin channel, it needs to view the channel and send messages.

### Hypixel API key

The key is optional. Without it, everything except SkyBlock lookups works.

1. Log in to the [Hypixel Developer Dashboard](https://developer.hypixel.net/).
2. Register a Personal application for Hybridge.

A Personal application is the Hypixel API application type for projects that make no money. The [Hypixel API policy](https://developer.hypixel.net/policies) requires its own application for each project, so each operator registers their own key. Hybridge reads the Hypixel API key from the first lookup on, [#16](https://github.com/kwissss/hybridge/issues/16).

## Run with Docker Compose

1. Copy [`deploy/compose.yaml`](deploy/compose.yaml) into an empty directory.
2. In that directory, write the bot token into a file named `discord-token`.
3. In `compose.yaml`, set `HYBRIDGE__RELAY__GUILD_CHANNEL` to the ID of your guild relay channel.
4. Run `chmod 400 discord-token`, then `sudo chown 65532:65532 discord-token`.
5. Run `docker compose up -d`.

The container runs as user ID (UID) 65532, the default user of the image. Step 4 lets only that user read the token file. Run `chmod` first, because after `chown` you no longer own the file.

On the first start, Hybridge writes a commented default configuration file to `/config/config.toml` in the `config` volume. To change a configuration key, edit that configuration file and restart the container.

The example has a read-only root filesystem: the container can write only to its volumes. It also drops all Linux capabilities. Hybridge keeps its state in the `data` volume, mounted at `/data`. The health and metrics ports listen on `127.0.0.1` only.

## Run on Kubernetes

1. Write the bot token into a file named `discord-token`.
2. Create the secret: `kubectl create secret generic hybridge --from-file=discord-token=./discord-token`.
3. In the ConfigMap of `deploy/kubernetes/hybridge.yaml`, set `guild_channel` to the ID of your guild relay channel.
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
| `relay.guild_channel` | `HYBRIDGE__RELAY__GUILD_CHANNEL` | required |
| `relay.officer_channel` | `HYBRIDGE__RELAY__OFFICER_CHANNEL` | none, so officer chat is not relayed |
| `relay.link_encoder` | `HYBRIDGE__RELAY__LINK_ENCODER` | `pridge` |
| `relay.blocked_words` | `HYBRIDGE__RELAY__BLOCKED_WORDS` | none |
| `guild_activity.enabled` | `HYBRIDGE__GUILD_ACTIVITY__ENABLED` | `true` |
| `guild_activity.channel` | `HYBRIDGE__GUILD_ACTIVITY__CHANNEL` | the guild relay channel |
| `commands.prefix` | `HYBRIDGE__COMMANDS__PREFIX` | `!` |
| `metrics.enabled` | `HYBRIDGE__METRICS__ENABLED` | `true` |
| `metrics.port` | `HYBRIDGE__METRICS__PORT` | `9090` |

- Each variable also has a `_FILE` form, for example `HYBRIDGE__DISCORD__TOKEN_FILE=/run/secrets/discord-token`. Hybridge then reads the value from that file. Set either the variable or its `_FILE` form, not both.
- Hypixel treats a link in chat as advertising, so Hybridge never sends a link as it is. With `link_encoder` set to `pridge`, each link becomes a token that the [Pridge](https://modrinth.com/mod/pridge) mod turns back into a clickable link. With `none`, each link becomes `[link]` or `[image]`.
- `blocked_words` is a list in the configuration file, for example `["word", "two words"]`, and comma-separated in the variable. In a Discord message or a name, each one becomes `[censored]` before the message goes into the game. The match ignores case and finds whole words only.
- Hybridge never changes an existing configuration file.
- If a configuration key is wrong or missing, Hybridge does not start. It logs one list of all errors.
- To print the commented default configuration file, run the image with the arguments `config init`.

## Operations

- Logs: JSON lines on stdout only.
- Health: port 8080 serves `/health`, `/healthz/liveness`, and `/healthz/readiness`. Hybridge is ready only while both the Minecraft and the Discord connection are up.
- Metrics: port 9090 serves Prometheus metrics at `/metrics`. Set `HYBRIDGE__METRICS__ENABLED=false` to turn them off. `hybridge_bridge_account_muted` is 1 and `hybridge_bridge_account_in_guild` is 0 while Hypixel refuses messages for that reason. Both are NaN, which means unknown, until Hypixel answers the online line after a login. While Hypixel refuses messages for one of these reasons, the bridge writes the online line again every 5 minutes, so the gauges change soon after a mute ends.
- Shutdown: on SIGTERM, Hybridge posts the in-game lines that still wait for Discord and the offline notice. Discord messages that are still in the send queue get ❌.
- Admin channel: connects, disconnects, kick reasons, login errors, stops, and the Microsoft login prompt go to the log and to `discord.admin_channel`. The login prompt never goes to a relay channel.
- Reconnects: after a kick or a lost connection, Hybridge reconnects after 5 seconds. Each failure in a row doubles the wait, up to 5 minutes, and a session that lasts a minute resets it. A failed login is retried the same way.

## Releases

Each release publishes one amd64 image to `ghcr.io/kwissss/hybridge`, with the tags `<version>` and `<major>.<minor>`. Each image has two attestations, signed statements about the image. One is an SBOM, the list of all software in the image. The other is the build provenance, the record of how the image was built.

The release workflow signs the attestations with cosign keyless signing. This signing method uses the identity of the GitHub workflow instead of a stored key. The summary of each release run lists the `cosign verify` commands for that release.

## License

[MIT](LICENSE)
