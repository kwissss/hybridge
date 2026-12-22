# Operations

## Storage

Hybridge keeps its state in the SQLite database `hybridge.db`, on the volume `/config`. Keep that volume on a local disk, because a network file system such as NFS can corrupt the database.

The database holds the Microsoft login of the bridge account. Protect each copy of it like the account itself.

If Hybridge cannot write to the database, for example because the disk is full, it posts an alert in the log channel. Until a write works again, changes stay in memory, and a restart loses them.

## Upgrades

A new version updates the database when it starts, and no version undoes an update. An older version refuses to start on a database that a newer one updated.

Before an update, Hybridge writes a copy of the database next to it, named after the old schema version, for example `hybridge.db.v3.bak`. If Hybridge cannot write the copy, it does not start and does not change the database. To go back to the older version, [restore](#backups) that copy.

## Backups

Hybridge backs up the database once a day, at midnight UTC. If the day has no backup yet, it makes one at the start. The backups are in `/config/backups`, with the date in the name, for example `hybridge-2026-12-24.db`.

Hybridge keeps the last 7 backups. To change the number, set `HYBRIDGE__BACKUPS__KEEP`. With `0`, Hybridge makes no backups and deletes none. If a backup fails, Hybridge posts an alert in the log channel and tries again the next day or after a restart.

These backups are on the same volume as the database, so they are lost with it. Copy the database to another host too. The image of Hybridge has no shell and no `sqlite3`, so the steps below use a helper container.

### Docker Compose

The volume is named after the directory of `compose.yaml`, for example `hybridge_config`. `docker volume ls` shows the name.

To back up while Hybridge runs:

```sh
docker run --rm -v hybridge_config:/config:ro -v "$PWD":/backup alpine \
  sh -c 'apk add --no-cache sqlite && sqlite3 /config/hybridge.db ".backup /backup/hybridge.db" && chmod 600 /backup/hybridge.db'
```

To restore, stop Hybridge, copy the backup into the volume, and start again. The first command in the container deletes a leftover journal, because SQLite would apply it to the restored database.

```sh
docker compose stop
docker run --rm -v hybridge_config:/config -v "$PWD":/backup alpine \
  sh -c 'rm -f /config/hybridge.db-journal && cp /backup/hybridge.db /config/hybridge.db && chown 65532:65532 /config/hybridge.db && chmod 600 /config/hybridge.db'
docker compose start
```

To restore a daily backup, use its path on the volume in the `cp` command, for example `/config/backups/hybridge-2026-12-24.db` in place of `/backup/hybridge.db`.

### Kubernetes

Usually only one node can mount the volume, so stop Hybridge first. In these steps, `<fullname>` is the name of the Deployment.

1. Stop Hybridge. With `controller.type: statefulset`, use `statefulset/<fullname>`.

   ```sh
   kubectl scale deployment/<fullname> --replicas=0
   ```

2. Start a helper pod on the volume. The PVC is `<fullname>`, `data-<fullname>-0` for a StatefulSet, or the value of `persistence.existingClaim`.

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

3. Do one of these:

   - To back up, let `sqlite3` make the copy. Do not copy `hybridge.db` alone, because the rest of an interrupted write can be in `hybridge.db-journal`.

     ```sh
     kubectl exec hybridge-backup -- sqlite3 /config/hybridge.db ".backup /tmp/hybridge.db"
     kubectl cp hybridge-backup:/tmp/hybridge.db hybridge.db
     chmod 600 hybridge.db
     ```

   - To restore, delete the leftover journal and copy the backup into the volume.

     ```sh
     kubectl exec hybridge-backup -- rm -f /config/hybridge.db-journal
     kubectl cp hybridge.db hybridge-backup:/config/hybridge.db
     kubectl exec hybridge-backup -- sh -c 'chown 65532:65532 /config/hybridge.db && chmod 600 /config/hybridge.db'
     ```

     To restore a daily backup, use this command in place of `kubectl cp`:

     ```sh
     kubectl exec hybridge-backup -- cp /config/backups/hybridge-2026-12-24.db /config/hybridge.db
     ```

4. Delete the helper pod, and start Hybridge again.

   ```sh
   kubectl delete pod hybridge-backup
   kubectl scale deployment/<fullname> --replicas=1
   ```

## Lost connections

After a lost connection, Hybridge reconnects by itself. It waits longer after each try, up to 5 minutes.

Hybridge stops reconnecting in three cases, and you must restart it after you fix the cause:

- Hypixel banned or blocked the bridge account.
- The bridge account logged in from somewhere else.
- Hypixel refuses the Minecraft version.

If Hypixel sends no keepalive for 30 seconds, Hybridge posts an alert and starts a new session. If that does not work within 2 minutes, Hybridge exits with code 1, so that the container runtime restarts it.

## Health

Port 8080 serves `/health`, `/healthz/liveness`, and `/healthz/readiness`. Hybridge is ready while it is connected to both Discord and Hypixel.

If Hybridge handles nothing for a minute, `/healthz/liveness` answers 503, so that Kubernetes restarts it. Within 30 more seconds, Hybridge exits with code 1, so that Docker and systemd restart it too.

## Logs

Hybridge writes its logs to stdout as JSON lines. They repeat each alert of the log channel:

- `ERROR` is a problem that a person must fix, such as a refused API key.
- `WARN` is a problem that Hybridge recovers from or that touches one action, such as a disconnect.
- `INFO` is a normal event, such as "Back online".

The variable `RUST_LOG` sets what Hybridge logs. Start its value with `info,opentelemetry_sdk=warn`, and add one of these after a comma:

- `hybridge::minecraft=debug` adds the text of each line that Hybridge sends to the game. The text can hold guild chat and officer chat.
- `hybridge::discord::http=debug` adds each request to Discord, with its status and duration.
- `hybridge::unhandled=off` leaves out the game lines that Hybridge does not understand. To help Hybridge learn those lines, [open an issue](https://github.com/kwissss/hybridge/issues/new) with them.

## Metrics

Port 9090 serves Prometheus metrics at `/metrics`, with a description of each metric. Some have no value until Hybridge first learns it, such as whether the bridge account is muted.

On Kubernetes, `monitoring.prometheusRule.enabled` in the Helm chart adds alerts. They cover a connection that is lost for 10 minutes, 5 minutes without a keepalive, failed database writes, lost jobs, and a bridge account that is muted or outside a guild.

## OpenTelemetry

Hybridge can send traces, metrics, and logs to an OpenTelemetry collector. To turn this on, set `OTEL_EXPORTER_OTLP_ENDPOINT` to the HTTP port of the collector, for example `http://otel-collector:4318`. The logs on stdout and `/metrics` stay on.

| Variable | Default |
| ------------------------------- | ------------------------------------------ | ------------------------------------------------------------------------------------- |
| `discord.token` | `HYBRIDGE__DISCORD__TOKEN` | required |
| `discord.server` | `HYBRIDGE__DISCORD__SERVER` | none, the server where `/config` first opens |
| `discord.guild_channel` | `HYBRIDGE__DISCORD__GUILD_CHANNEL` | none |
| `discord.officer_channel` | `HYBRIDGE__DISCORD__OFFICER_CHANNEL` | none |
| `discord.log_channel` | `HYBRIDGE__DISCORD__LOG_CHANNEL` | none |
| `discord.officer_roles` | `HYBRIDGE__DISCORD__OFFICER_ROLES` | none |
| `discord.admin_roles` | `HYBRIDGE__DISCORD__ADMIN_ROLES` | none |
| `discord.verified_role` | `HYBRIDGE__DISCORD__VERIFIED_ROLE` | none |
| `discord.guild_member_roles` | `HYBRIDGE__DISCORD__GUILD_MEMBER_ROLES` | none, as `123,456` |
| `discord.join_roles` | `HYBRIDGE__DISCORD__JOIN_ROLES` | none, as `123,456` |
| `discord.rank_roles` | `HYBRIDGE__DISCORD__RANK_ROLES` | none, as `Officer=123,Member=456` |
| `discord.sync_nicknames` | `HYBRIDGE__DISCORD__SYNC_NICKNAMES` | `false` |
| `discord.nickname_exempt_roles` | `HYBRIDGE__DISCORD__NICKNAME_EXEMPT_ROLES` | none, as `123,456` |
| `discord.auto_link` | `HYBRIDGE__DISCORD__AUTO_LINK` | `true` |
| `relay.chat_look` | `HYBRIDGE__RELAY__CHAT_LOOK` | `card`, `embed`, or `player` |
| `relay.card_head` | `HYBRIDGE__RELAY__CARD_HEAD` | `small`, `large`, or `off` |
| `relay.embed_head` | `HYBRIDGE__RELAY__EMBED_HEAD` | `true` |
| `relay.player_post` | `HYBRIDGE__RELAY__PLAYER_POST` | `text` or `card` |
| `relay.chat_time` | `HYBRIDGE__RELAY__CHAT_TIME` | `false` |
| `relay.hypixel_rank` | `HYBRIDGE__RELAY__HYPIXEL_RANK` | `false` |
| `relay.guild_rank` | `HYBRIDGE__RELAY__GUILD_RANK` | `true` |
| `relay.chat_color` | `HYBRIDGE__RELAY__CHAT_COLOR` | `rank`, `plus`, `guild_rank`, or `none` |
| `relay.link_encoder` | `HYBRIDGE__RELAY__LINK_ENCODER` | `pridge` or `none` |
| `relay.filtered_words` | `HYBRIDGE__RELAY__FILTERED_WORDS` | none, as `word,two words` |
| `guild_notifications.logins` | `HYBRIDGE__GUILD_NOTIFICATIONS__LOGINS` | `grouped`, `latest`, `on`, or `off` |
| `guild_notifications.channel` | `HYBRIDGE__GUILD_NOTIFICATIONS__CHANNEL` | the guild channel |
| `joining.auto_accept` | `HYBRIDGE__JOINING__AUTO_ACCEPT` | `false` |
| `joining.min_level` | `HYBRIDGE__JOINING__MIN_LEVEL` | `0` |
| `joining.waitlist_channel` | `HYBRIDGE__JOINING__WAITLIST_CHANNEL` | none |
| `inactivity.max_duration` | `HYBRIDGE__INACTIVITY__MAX_DURATION` | `30d`, as `2 weeks` or `14d` |
| `joining.welcome` | `HYBRIDGE__JOINING__WELCOME` | `false` |
| `joining.welcome_template` | `HYBRIDGE__JOINING__WELCOME_TEMPLATE` | `Welcome to the guild, {player}!` |
| `limits.kicks` | `HYBRIDGE__LIMITS__KICKS` | `10` a day, or `off` |
| `limits.mutes` | `HYBRIDGE__LIMITS__MUTES` | `20` a day, or `off` |
| `limits.bans` | `HYBRIDGE__LIMITS__BANS` | `5` a day, or `off` |
| `approval.kick` | `HYBRIDGE__APPROVAL__KICK` | `false` |
| `approval.ban` | `HYBRIDGE__APPROVAL__BAN` | `false` |
| `approval.demote` | `HYBRIDGE__APPROVAL__DEMOTE` | `false` |
| `purge.last_seen_days` | `HYBRIDGE__PURGE__LAST_SEEN_DAYS` | `off`, or a number of days |
| `purge.min_experience` | `HYBRIDGE__PURGE__MIN_EXPERIENCE` | `off`, or a number |
| `purge.new_member_days` | `HYBRIDGE__PURGE__NEW_MEMBER_DAYS` | `off`, or a number of days |
| `purge.protected_ranks` | `HYBRIDGE__PURGE__PROTECTED_RANKS` | none, as `Guild Master,Officer` |
| `auto_ranks.enabled` | `HYBRIDGE__AUTO_RANKS__ENABLED` | `false` |
| `hypixel_news.status` | `HYBRIDGE__HYPIXEL_NEWS__STATUS` | `true` |
| `hypixel_news.skyblock_updates` | `HYBRIDGE__HYPIXEL_NEWS__SKYBLOCK_UPDATES` | `true` |
| `hypixel_news.new_mayor` | `HYBRIDGE__HYPIXEL_NEWS__NEW_MAYOR` | `false` |
| `hypixel_news.election_opens` | `HYBRIDGE__HYPIXEL_NEWS__ELECTION_OPENS` | `false` |
| `hypixel_news.fishing_festival` | `HYBRIDGE__HYPIXEL_NEWS__FISHING_FESTIVAL` | `false` |
| `hypixel_news.spooky_festival` | `HYBRIDGE__HYPIXEL_NEWS__SPOOKY_FESTIVAL` | `false` |
| `hypixel_news.season_of_jerry` | `HYBRIDGE__HYPIXEL_NEWS__SEASON_OF_JERRY` | `false` |
| `hypixel.api_key` | `HYBRIDGE__HYPIXEL__API_KEY` | none |
| `commands.prefix` | `HYBRIDGE__COMMANDS__PREFIX` | `!`, 1 to 5 characters without spaces that don't end in a dot after a letter or digit |
| `commands.in_game` | `HYBRIDGE__COMMANDS__IN_GAME` | `true` |
| `metrics.enabled` | `HYBRIDGE__METRICS__ENABLED` | `true` |
| `metrics.port` | `HYBRIDGE__METRICS__PORT` | `9090` |
| `backups.keep` | `HYBRIDGE__BACKUPS__KEEP` | `7` daily backups, or `0` for none, only with the variable |

To send one signal somewhere else, give it an endpoint of its own, such as `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`, with the full URL that ends in `/v1/traces`, `/v1/metrics`, or `/v1/logs`. If one of these variables is wrong, Hybridge does not start and names it.

The other [standard variables](https://opentelemetry.io/docs/specs/otel/configuration/sdk-environment-variables/) work too, such as `OTEL_EXPORTER_OTLP_HEADERS` for a token. If one of them is wrong, Hybridge logs a warning and uses the default. The `OTEL_*` variables have no `_FILE` form.

If a log collector already reads stdout, set `OTEL_LOGS_EXPORTER=none`. Otherwise, each log line arrives twice.

Each event that makes Hybridge do something, such as a chat line or a slash command, gets a trace with its actions and requests. The exports leave out the login code, and they hold the full text of an error only in an alert. The logs on stdout have both.

## Verify a release

Each release publishes an amd64 image, `ghcr.io/kwissss/hybridge`, and a Helm chart, `oci://ghcr.io/kwissss/charts/hybridge`. The image has the tags `<version>` and `<major>.<minor>`. The chart has the same version and pins the digest of the image.

The image has an SBOM and a build provenance attestation. Cosign signs the chart and the attestation manifest of the image without a key. The summary of the Publish run of each release lists the `cosign verify` commands.
