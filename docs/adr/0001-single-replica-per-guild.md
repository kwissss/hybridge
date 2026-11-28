# One bridge per guild, exactly one replica

Hypixel allows one session per Minecraft account, and a second login disconnects the first. A bridge therefore serves exactly one guild with one bridge account, and runs as exactly one replica with a `Recreate` rollout. It has no horizontal scaling, no leader election, and no high availability beyond a restart. Multi-tenant hosting was rejected because it needs account pooling, per-tenant secrets, and a database. Self-hosting operators gain nothing from that.
