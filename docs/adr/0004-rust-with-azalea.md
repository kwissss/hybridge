# Rust with azalea and twilight

The bridge is written in Rust. It uses azalea for the Minecraft connection and Microsoft login, and twilight for Discord. azalea is actively maintained, follows the current Minecraft version, and gives a small static binary. Both existing Hypixel bridges use Node with `minecraft-protocol` instead. That stack brings `minecraft-data`, a 519 MB package of which 412 MB is Bedrock data. The bridge sends unsigned chat, because Hypixel does not enforce signed chat. No separate prototype is built. Instead, the first milestone of the real code base must prove six things on Hypixel:

1. Device-code login works, and a restart reuses the cached token.
2. Hypixel accepts azalea's client version.
3. The bridge reads guild chat and guild notifications.
4. Hypixel accepts unsigned guild chat from the bridge.
5. Hypixel accepts a Pridge link token.
6. The bridge recovers from Limbo and from kicks.

## Considered Options

- Go with go-mc: if the first milestone fails one of these checks, this is the fallback. Unsigned chat removes the need for chat signing, which go-mc cannot do. go-mc still stopped at Minecraft 1.21.1, so Hypixel must accept that version, or the bridge must update the protocol code itself.
- Kotlin with MCProtocolLib and MinecraftAuth: rejected by preference, even though it is the best-maintained stack.
- Node with `minecraft-protocol`: rejected because of the image size.

## Consequences

azalea supports one Minecraft version per release and is pre-1.0. Each Minecraft update can therefore force an azalea upgrade with breaking changes. Renovate and the test suite must catch these upgrades early.

azalea uses unstable Rust features, so the bridge builds with a pinned nightly toolchain. A newer nightly can break the azalea build. Each toolchain update therefore goes together with an azalea update. Renovate puts both in one weekly PR, and CI must build azalea with the new toolchain before that PR merges.

The bridge takes azalea from crates.io, so Renovate updates it like any other crate. If a crates.io release ever lags behind the Minecraft version that the bridge needs, azalea can come from its Git repository at a pinned commit for a while. Renovate cannot update such a pin, because it reads azalea's branch names, such as `26.4.1`, as versions.

azalea depends on `socks5-impl`, which is licensed GPL-3.0-or-later. cargo-deny allows this license for that crate only. The source of the bridge stays MIT.
