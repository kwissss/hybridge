# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server.

It logs in to Hypixel with a Minecraft account of its own, runs as one container image, and is set up on Discord with `/config`. Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it.

Hybridge is in early development. The [spec](https://github.com/kwissss/hybridge/issues/1) lists the planned features.

## Features

- Guild chat and officer chat go both ways, each with a channel of its own on Discord.
- Discord shows joins, promotions, level-ups, Hypixel incidents and maintenance, and SkyBlock news.
- Officers invite, kick, mute, ban, and promote from Discord. Daily limits and approvals protect the guild from a stolen officer account.
- Members link their Minecraft account, and their Discord roles and nickname can then follow the guild. With the optional Server Members intent, a member who rejoins the server gets them back at once.
- New players can be accepted automatically, wait on a waitlist while the guild is full, and get a welcome message.
- Automatic ranks promote active members and can demote those who lose their coleweight place, and a purge kicks the members who fail the conditions that you set.
- Guild competitions rank who gains the most coleweight in the days that an admin picks.
- Players look up SkyBlock levels, skills, Catacombs, and slayers from the game or from Discord.
- `!bz` and `!ah` answer with the bazaar price or the lowest BIN of an item. The lowest BINs come from [lowestbins](https://github.com/Tricked-dev/lowestbins), which is not part of Hybridge.
- `!cw` shows a player's coleweight and its place on the leaderboard of [ninjune.dev](https://ninjune.dev), which is not part of Hybridge, and new members and automatic ranks can need a place. The players' UUIDs then go to ninjune.dev.
- An admin can turn on more SkyBlock commands from [Soopy](https://soopy.dev), which is not part of Hybridge. The player's name and the command then go to soopy.dev.

## Quick start

You need a Discord bot, a separate Minecraft account, and a host that runs containers. [Setup](docs/setup.md) explains how to prepare the bot and the account.

> [!WARNING]
> Hypixel can ban the account that Hybridge uses, so do not use your own.

### Docker Compose

1. Copy [`deploy/compose.yaml`](deploy/compose.yaml) into an empty directory.
2. Write the bot token into a file named `discord-token` in that directory.
3. Start Hybridge. The first two commands let only the container user read the token.

   ```sh
   chmod 400 discord-token
   sudo chown 65532:65532 discord-token
   docker compose up -d
   ```

4. Run `/config` on your Discord server, press Log in to connect the Minecraft account, and then invite the account to your guild.

### Kubernetes

```sh
kubectl create secret generic hybridge-discord --from-literal=HYBRIDGE__DISCORD__TOKEN=<your bot token>
helm install hybridge oci://ghcr.io/kwissss/charts/hybridge --set discord.existingSecret=hybridge-discord
```

Then run `/config` on your Discord server, press Log in, and invite the account to your guild. The [README of the chart](charts/hybridge/README.md) lists its values.

## Documentation

- [Setup](docs/setup.md): the Minecraft account, the Discord bot, and the Hypixel API key
- [Commands](docs/commands.md): each command and who can use it
- [Configuration](docs/configuration.md): each setting and its environment variable
- [Operations](docs/operations.md): upgrades, backups, logs, health, and metrics

## Help and contributing

Ask questions in the [discussions](https://github.com/kwissss/hybridge/discussions), and report bugs as [issues](https://github.com/kwissss/hybridge/issues). To report a vulnerability, follow the [security policy](SECURITY.md). Before you change code, read the [coding standards](CODING_STANDARDS.md).

## License

Hybridge has the [MIT license](LICENSE).
