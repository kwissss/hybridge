# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server. It runs as one container image.

## Status

Hybridge is in early development. The current image resolves its configuration, logs JSON to stdout, and serves health endpoints and metrics. It does not relay chat yet. The relay of guild chat to Discord comes with [#4](https://github.com/kwissss/hybridge/issues/4). The [spec](https://github.com/kwissss/hybridge/issues/1) lists the planned features.

## Before you start

You need three things: a bridge account, a Discord bot, and, for lookups, a Hypixel API key.

### Bridge account

The bridge account is the Minecraft account that the bridge logs in with. It reads and writes guild chat for the bridge.

1. Use a separate Minecraft account for the bridge, not your own account.
2. Invite the bridge account to your guild.
3. For officer chat, give the bridge account a guild rank with access to officer chat.
4. For moderation commands, give it a guild rank that can mute, kick, invite, promote, and demote members.

> [!WARNING]
> If you use a bridge account, Hypixel can ban that account. Existing Hypixel bridges give the same warning.

The bridge logs in with the Microsoft device-code flow. The login prompt appears in the container log.

### Discord bot

1. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications/select/bot).
2. On the Bot page, copy the bot token.
3. On the Bot page, under "Privileged Gateway Intents", turn on the Message Content intent. The bridge needs it to relay Discord messages into the game.
4. Invite the bot to your Discord server.
5. Give the bot access to view and send messages in the relay channels.

### Hypixel API key

The key is optional. Without it, everything except SkyBlock lookups works.

1. Log in to the [Hypixel Developer Dashboard](https://developer.hypixel.net/).
2. Register a Personal application for your bridge.

The [Hypixel API policy](https://developer.hypixel.net/policies) allows Personal applications for non-monetized projects. Each project needs its own application, so each operator registers their own key. The setting for the key comes with the first lookup, [#16](https://github.com/kwissss/hybridge/issues/16).

## Run with Docker Compose

1. Copy [`deploy/compose.yaml`](deploy/compose.yaml) into an empty directory.
2. In that directory, write the bot token into a file named `discord-token`.
3. Run `docker compose up -d`.

On the first start, the bridge writes a commented default file to `/config/config.toml` in the `config` volume. To change a value, edit that file and restart the container.

The example runs the container under UID 65532 with a read-only root filesystem and no capabilities. The bridge keeps its state in the `data` volume, mounted at `/data`.

## Run on Kubernetes

1. Create the secret with the bot token: `kubectl create secret generic hybridge --from-file=discord-token=./discord-token`.
2. Apply the example: `kubectl apply -f deploy/kubernetes/hybridge.yaml`.

The example runs one replica with the `Recreate` strategy, because one guild must never have two bridges at once. It runs under UID 10001 with a read-only root filesystem. Any non-root UID works. The ConfigMap holds the optional `config.toml`, and a PersistentVolumeClaim holds `/data`.

## Configuration

Each setting comes from an environment variable, from `/config/config.toml`, or from its default, in that order. Each `[section]` key in the file maps to one variable: `port` in `[metrics]` is `HYBRIDGE__METRICS__PORT`.

| Setting | Variable | Default |
| --- | --- | --- |
| `discord.token` | `HYBRIDGE__DISCORD__TOKEN` | required |
| `metrics.enabled` | `HYBRIDGE__METRICS__ENABLED` | `true` |
| `metrics.port` | `HYBRIDGE__METRICS__PORT` | `9090` |

- Each variable also has a `_FILE` form, for example `HYBRIDGE__DISCORD__TOKEN_FILE=/run/secrets/discord-token`. The bridge then reads the value from that file. Set either the variable or its `_FILE` form, not both.
- The bridge never changes an existing configuration file.
- If a value is wrong or missing, the bridge does not start. It logs one list of all errors.
- To print the commented default file, run the image with the arguments `config init`.

## Operations

- Logs: JSON lines on stdout only.
- Health: port 8080 serves `/health`, `/healthz/liveness`, and `/healthz/readiness`. The bridge is ready only while both the Minecraft and the Discord connection are up.
- Metrics: port 9090 serves Prometheus metrics at `/metrics`. Set `HYBRIDGE__METRICS__ENABLED=false` to turn them off.
- Shutdown: SIGTERM stops the bridge.

## Releases

Each release publishes one amd64 image to `ghcr.io/kwissss/hybridge`, with the tags `<version>` and `<major>.<minor>`. The release workflow signs the image attestations with cosign keyless signing and attaches an SBOM.

## License

[MIT](LICENSE)
