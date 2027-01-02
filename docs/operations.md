# Operations

## Storage

Hybridge keeps its state in the SQLite database `hybridge.db`, on the volume `/config`. Keep that volume on a local disk, because a network file system such as NFS can corrupt the database.

The database holds the Microsoft login of the bridge account. Protect each copy of it like the account itself.

If Hybridge cannot write to the database, for example because the disk is full, it posts an alert in the log channel. Until a write works again, changes stay in memory, and a restart loses them.

## Player history

When somebody asks for the data of a player, for example with a command or a join request, Hybridge stores what Hypixel said about that player. It does so in `player-history.db`, on the same volume. The file holds the UUIDs of players and no names, and it does not say who asked.

Hybridge deletes what is older than 7 days. To keep it longer, set `HYBRIDGE__PLAYER_HISTORY__KEEP` to a number of days such as `365d`, or to `forever`. A shorter time deletes the older data at the next start.

If the variable is not set and the file holds more than 30 days, Hybridge deletes nothing and posts an alert in the log channel. So a variable that gets lost does not delete a long history. Set the variable to `7d` to delete the old data, or to `forever` to keep it.

One lookup can add about 100 to 150 KB, so 30 lookups a day can take 1 to 2 GB in a year. Make the volume larger before you keep the player history for longer than `7d`.

While the volume has less than 64 MiB free, the player history leaves that space to `hybridge.db`, and Hybridge posts one alert in the log channel after each start. With a number of days, new data then replaces the oldest, so the player history can cover less time than you set. With `forever`, or with a long player history and no variable, Hybridge deletes nothing and stores no new data.

If Hybridge cannot use the file, for example because it is damaged, it works without the player history until the next start and posts an alert in the log channel. Until then, answers show no gains. An older version of Hybridge does not use a file that a newer one updated.

## Upgrades

A new version updates the database when it starts, and no version undoes an update. An older version refuses to start on a database that a newer one updated.

Before an update, Hybridge writes a copy of the database next to it, named after the old schema version, for example `hybridge.db.v3.bak`. If Hybridge cannot write the copy, it does not start and does not change the database. To go back to the older version, [restore](#backups) that copy.

Hybridge never deletes these copies, and each one holds the login of the bridge account. Delete a copy when you no longer need it.

The [releases](https://github.com/kwissss/hybridge/releases) list each version and its changes. Read them before an update.

When a new version is out, Hybridge posts the alert "New release" in the log channel once. Its button "See what's new" opens the release on GitHub. Hybridge looks for one at the start and then every 24 hours, and it never updates itself. To turn this off, set `HYBRIDGE__UPDATES__CHECK` to `false`.

With Docker Compose, change the version of `image` in `compose.yaml`, and then run:

```sh
docker compose pull
docker compose up -d
```

With Helm, this command installs the newest version and keeps your values:

```sh
helm upgrade hybridge oci://ghcr.io/kwissss/charts/hybridge --reset-then-reuse-values
```

## Backups

Hybridge backs up the database once a day, at midnight UTC. If the day has no backup yet, it makes one at the start. The backups are in `/config/backups`, with the date in the name, for example `hybridge-2026-12-24.db`.

Hybridge keeps the last 7 backups. To change the number, set `HYBRIDGE__BACKUPS__KEEP`. With `0`, Hybridge makes no backups and deletes none.

If a backup fails, Hybridge posts the alert "Database backup failed" in the log channel and tries again the next day or after a restart. Once a backup works again, another alert says when the first one failed.

These backups are on the same volume as the database, so they are lost with it. Copy the database to another host too. The image of Hybridge has no shell and no `sqlite3`, so the steps below use a helper container.

The daily backups and the steps below leave out the [player history](#player-history). If you keep a long one, back up the whole volume too, while Hybridge is stopped.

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

## Alerts

Hybridge posts its alerts in the log channel. With an [alert role](configuration.md#settings), these alerts ping it, because somebody must act:

- The bridge account needs a new Microsoft login. Only the first login link pings, until the account is logged in. After `/logout`, no link does.
- Hybridge stopped [reconnecting](#lost-connections).
- Hypixel refuses an API key.
- Hybridge can't write to the database, or a backup failed.
- The bridge account is muted, or it isn't in a guild.
- A banned player is in the guild, and Hybridge can't kick them.
- The bridge account became the Guild Master.

If the alert role is deleted, the alerts still come, and `/config` asks for a new role.

## Lost connections

After a lost connection, Hybridge reconnects by itself. It waits longer after each try, up to 5 minutes. `/reconnect` ends the wait and tries at once. A try that is not in the game after 60 seconds counts as failed, and the next one starts with the saved login.

After a lost connection to Discord, Hybridge also gets the messages that it missed. One that is 15 seconds old or older doesn't go into the game, and no command in it runs. The author gets a reaction and a reply that asks them to send it again.

While Hybridge is disconnected, the log channel gets the same error of a failed try only once. The alert at the end, "Connected to Hypixel", says from when to when Hybridge was offline, and how many tries failed. If Hypixel and Discord were not connected at the same time since the start, the alert is "Bridge is online" instead, without these details. The logs have every failed try.

Hybridge posts the alert "Reconnecting stopped" and stops reconnecting in three cases:

- Hypixel banned or blocked the bridge account. Use `/reconnect` after the ban or the block ends.
- The bridge account logged in from somewhere else. End the other login, then use `/reconnect`.
- Hypixel refuses the Minecraft version. Update Hybridge, then restart it.

If Hypixel sends no keepalive for 30 seconds, Hybridge posts an alert and starts a new session. If that does not work within 2 minutes, Hybridge exits with code 1, so that the container runtime restarts it.

## Health

Port 8080 serves `/health`, `/healthz/liveness`, and `/healthz/readiness`. Hybridge is ready while it is connected to both Discord and Hypixel.

If Hybridge handles nothing for a minute, `/healthz/liveness` answers 503, so that Kubernetes restarts it. Within 30 more seconds, Hybridge exits with code 1, so that Docker and systemd restart it too.

## Logs

Hybridge writes its logs to stdout as JSON lines. They repeat each alert of the log channel:

- `ERROR` is a problem that a person must fix, such as a refused API key.
- `WARN` is a problem that Hybridge recovers from or that touches one action, such as a disconnect.
- `INFO` is a normal event, such as "Bridge is online".

The variable `RUST_LOG` sets what Hybridge logs. Start its value with `info,opentelemetry_sdk=warn,azalea_registry::holder::tags=error`, and add one of these after a comma:

- `hybridge::minecraft=debug` adds the text of each line that Hybridge sends to the game. The text can hold guild chat and officer chat.
- `hybridge::discord::http=debug` adds each request to Discord, with its status and duration.
- `hybridge::unhandled=off` leaves out the game lines that Hybridge does not understand. To help Hybridge learn those lines, [open an issue](https://github.com/kwissss/hybridge/issues/new) with them.

## Metrics

Port 9090 serves Prometheus metrics at `/metrics`, with a description of each metric. Some have no value until Hybridge first learns it, such as whether the bridge account is muted.

On Kubernetes, `monitoring.prometheusRule.enabled` in the Helm chart adds alerts. They cover a connection that is lost for 10 minutes, 5 minutes without a keepalive, failed database writes, lost jobs, and a bridge account that is muted or outside a guild.

## OpenTelemetry

Hybridge can send traces, metrics, and logs to an OpenTelemetry collector. To turn this on, set `OTEL_EXPORTER_OTLP_ENDPOINT` to the HTTP port of the collector, for example `http://otel-collector:4318`. This changes neither the logs on stdout nor `/metrics`.

| Variable                                                              | Default                                                       |
| --------------------------------------------------------------------- | ------------------------------------------------------------- |
| `OTEL_EXPORTER_OTLP_ENDPOINT`                                         | none, so a signal is exported only if its own endpoint is set |
| `OTEL_SERVICE_NAME`                                                   | `hybridge`                                                    |
| `OTEL_TRACES_EXPORTER`, `OTEL_METRICS_EXPORTER`, `OTEL_LOGS_EXPORTER` | `otlp`, or `none` to keep that signal off                     |
| `OTEL_EXPORTER_OTLP_PROTOCOL`                                         | `http/protobuf`, the only value that Hybridge accepts         |

To send one signal somewhere else, give it an endpoint of its own, such as `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`, with the full URL that ends in `/v1/traces`, `/v1/metrics`, or `/v1/logs`. If one of these variables is wrong, Hybridge does not start and names it.

The other [standard variables](https://opentelemetry.io/docs/specs/otel/configuration/sdk-environment-variables/) work too, such as `OTEL_EXPORTER_OTLP_HEADERS` for a token. If one of them is wrong, Hybridge logs a warning and uses the default. The `OTEL_*` variables have no `_FILE` form.

If a log collector already reads stdout, set `OTEL_LOGS_EXPORTER=none`. Otherwise, each log line arrives twice.

Each event that makes Hybridge do something, such as a chat line or a slash command, gets a trace with its actions and requests. The exports leave out the login code, and they hold the full text of an error only in an alert. The logs on stdout have both.

The exports hold the names and UUIDs of players. A trace names the player whom its event is about, in `hybridge.player.name` and `hybridge.player.uuid`, and a command in `hybridge.command`. A log line names each player who joins or leaves the guild, is kicked, gets or loses a link, or has a new name, in fields such as `player_name` and `player_uuid`.

Each request that carries a Hypixel key logs the line `a request with a Hypixel key goes out`. Its fields are `request` for the kind of the request, `key` for the key (`application` or `guild`), and `cause` for what asked, such as `level` or `role sync`.

The person who asked is in `discord_user`, or in `player_name` and `player_uuid` for a command in the game, a join request, or a join. The role sync and the key check at the start name nobody, because no person asked. The line names a looked-up player only when that player is the one who asked. It belongs to no trace, because a trace can name the looked-up player.

## Verify a release

Each release publishes an amd64 image, `ghcr.io/kwissss/hybridge`, and a Helm chart, `oci://ghcr.io/kwissss/charts/hybridge`. The image has the tags `<version>` and `<major>.<minor>`. The chart has the same version and pins the digest of the image.

The image has an SBOM and a build provenance attestation. Cosign signs the chart and the attestation manifest of the image without a key. The summary of the Publish run of each release lists the `cosign verify` commands.
