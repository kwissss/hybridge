# hybridge

Relays chat between one Hypixel guild and one Discord server

Create a Secret with the bot token, then install the OCI chart:

```sh
kubectl create secret generic hybridge-discord \
  --from-literal=HYBRIDGE__DISCORD__TOKEN=<your bot token>
helm install hybridge oci://ghcr.io/kwissss/charts/hybridge \
  --set discord.existingSecret=hybridge-discord
```

Then run `/config` on Discord, and press Log in to connect the bridge account.
The Microsoft login link is also in the pod log. The first page of `/config`
shows the other steps.

The chart runs one pod, because Hypixel allows one session per account.
`replicaCount` accepts only `0` or `1`, and upgrades use `Recreate`.

Set `controller.type: statefulset` to run a StatefulSet instead. Its pod,
`<fullname>-0`, starts again only after the old pod is gone, also when a node
stops answering. Unless `persistence.existingClaim` is set, the StatefulSet
creates the PVC `data-<fullname>-0` from a volumeClaimTemplate when the pod
first starts. This PVC stays after `helm uninstall`. To start with an empty
database, delete it yourself.

Kubernetes cannot change a volumeClaimTemplate, so the `persistence` values are
fixed at install. To change them, run
`kubectl delete statefulset <fullname> --cascade=orphan` before the upgrade.

> [!WARNING]
> A switch of an existing install between `deployment` and `statefulset` does
> not move the database. With a PVC that the chart made, the upgrade deletes the
> old PVC and the database in it. Back up the database first, or restore it into
> the new PVC with `persistence.dataSourceRef`.

The database in `/config` holds the Microsoft login, the links, and the config
set on Discord. It uses a PVC by default. Keep it on local storage, because
SQLite can corrupt a database on NFS. `persistence.dataSourceRef` fills a new
PVC from a backup, for example through a volume populator.

## Requirements

Kubernetes: `>=1.25.0-0`

## Values

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| affinity | object | `{}` | Scheduling affinity. |
| controller.type | string | `"deployment"` | Workload kind, `deployment` or `statefulset`. Read the chart README before you switch an existing install. |
| discord.existingSecret | required | `""` | Existing Secret with the key `HYBRIDGE__DISCORD__TOKEN`. |
| env | object | `{}` | Settings as environment variables, such as `HYBRIDGE__DISCORD__GUILD_CHANNEL: "123"`. Most settings can also be set with `/config` on Discord; a variable here locks its setting there. |
| envFrom | list | `[]` | Additional environment sources, such as Secrets with `HYBRIDGE__*` keys. |
| extraEnv | list | `[]` | Additional environment variables, including Secret key references such as `HYBRIDGE__HYPIXEL__API_KEY`. |
| extraVolumeMounts | list | `[]` | Additional container volume mounts. |
| extraVolumes | list | `[]` | Additional volumes, for example a private CA bundle. |
| fullnameOverride | string | `""` | Override resource names. |
| image.digest | string | `""` | Image digest; overrides tag. OCI packages pin the released image digest. |
| image.pullPolicy | string | `"IfNotPresent"` | Container image pull policy. |
| image.repository | string | `"ghcr.io/kwissss/hybridge"` | Container image repository. |
| image.tag | string | `""` | Image tag; empty uses the chart appVersion. |
| imagePullSecrets | list | `[]` | Registry credentials for private mirrors. |
| livenessProbe | object | `{"httpGet":{"path":"/healthz/liveness","port":"health"},"periodSeconds":10,"timeoutSeconds":5}` | Liveness probe. |
| metrics.enabled | bool | `true` | Serve Prometheus metrics. |
| metrics.port | int | `9090` | Metrics port. The health endpoints use port 8080. |
| monitoring.prometheusRule.enabled | bool | `false` | Create a Prometheus Operator PrometheusRule with alerts for a lost connection, failed database writes, lost jobs in a full queue, a connection to Minecraft without keepalives from Hypixel, and a muted bridge account or one outside a guild. Its rules match the metrics that the ServiceMonitor scrapes. |
| monitoring.prometheusRule.labels | object | `{}` | Additional PrometheusRule labels, such as the label that the Prometheus rule selector matches. |
| monitoring.serviceMonitor.enabled | bool | `false` | Create a Prometheus Operator ServiceMonitor; requires its CRD and `metrics.enabled`. |
| monitoring.serviceMonitor.interval | string | `"30s"` | Scrape interval. |
| monitoring.serviceMonitor.labels | object | `{}` | Additional ServiceMonitor labels. |
| monitoring.serviceMonitor.scrapeTimeout | string | `"10s"` | Scrape timeout. |
| nameOverride | string | `""` | Override the application name. |
| networkPolicy.enabled | bool | `false` | Create a NetworkPolicy for incoming traffic. The pod's own node, and so the kubelet probes, can always reach it. Outgoing traffic stays open, because Hypixel, Discord, the player heads at nmsr.nickac.dev, and the Microsoft login change their IP addresses and a NetworkPolicy matches no host names. |
| networkPolicy.from | list | `[]` | Sources that may reach the health and metrics ports, as NetworkPolicy `from` peers, such as a `namespaceSelector` for Prometheus. Empty admits no one. |
| nodeSelector | object | `{}` | Node selector. |
| persistence.accessModes | list | `["ReadWriteOnce"]` | Access modes for a new PVC. |
| persistence.annotations | object | `{}` | Annotations for a new PVC. |
| persistence.dataSourceRef | object | `{}` | Data source for a PVC that the chart creates, such as a volume populator that restores a backup. Requires `kind` and `name`. |
| persistence.enabled | bool | `true` | Keep the database on a PVC. Disabling uses an emptyDir and loses the login, links, and config when the pod is replaced. |
| persistence.existingClaim | string | `""` | Reuse an existing PVC instead of creating one. |
| persistence.size | string | `"256Mi"` | Requested size of a new PVC. |
| persistence.storageClass | string | `nil` | StorageClass for a new PVC; null uses the cluster default, an empty string disables dynamic provisioning. Use local storage, not NFS. |
| podAnnotations | object | `{}` | Additional pod annotations. |
| podSecurityContext | object | `{"fsGroup":65532,"fsGroupChangePolicy":"OnRootMismatch","runAsGroup":65532,"runAsNonRoot":true,"runAsUser":65532,"seccompProfile":{"type":"RuntimeDefault"}}` | Pod security context. Match an existing volume's ownership when reusing data. |
| readinessProbe | object | `{"httpGet":{"path":"/healthz/readiness","port":"health"},"periodSeconds":10,"timeoutSeconds":5}` | Readiness probe; ready while both the Hypixel and the Discord connection are up. |
| replicaCount | int | `1` | One bridge per guild. Set to 0 to pause it. Two would log the bridge account in twice. |
| resources | object | `{"limits":{"memory":"128Mi"},"requests":{"cpu":"10m","memory":"32Mi"}}` | Pod resources. SQLite's temporary files use a disk-backed emptyDir, not tmpfs. |
| securityContext | object | `{"allowPrivilegeEscalation":false,"capabilities":{"drop":["ALL"]},"readOnlyRootFilesystem":true}` | Container security context. Writable data and temporary storage are mounted separately. |
| service.type | string | `"ClusterIP"` | Kubernetes Service type. |
| serviceAccount.annotations | object | `{}` | ServiceAccount annotations. |
| serviceAccount.create | bool | `true` | Create a ServiceAccount without API credentials mounted into the pod. |
| serviceAccount.name | string | `""` | Existing ServiceAccount name; defaults to the release name when creating one. |
| startupProbe | object | `{"failureThreshold":60,"httpGet":{"path":"/healthz/liveness","port":"health"},"periodSeconds":5}` | Startup probe, which allows time for database migrations before liveness checks begin. |
| terminationGracePeriodSeconds | int | `40` | Grace period for the offline notice and the last database writes. |
| tolerations | list | `[]` | Scheduling tolerations. |
