# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server, so that members on either side can talk to each other.

## Sides

**Guild**:
A guild on the Hypixel Minecraft server. In this project, "guild" always means the Hypixel side.
_Avoid_: Using "guild" for the Discord side, even where Discord itself calls a server a guild

**Discord server**:
The Discord community that the guild uses. It contains the channels that the bridge relays to.
_Avoid_: Guild, Discord guild

## Chats

**Guild chat**:
The in-game chat channel that all guild members can read and write.
_Avoid_: Public chat, global chat

**Officer chat**:
The in-game chat channel that only guild members with officer permissions can read and write.
_Avoid_: Staff chat, admin chat

## Bridge

**Bridge**:
One running instance that connects exactly one guild to exactly one Discord server.
_Avoid_: Bot (ambiguous between the Minecraft and Discord sides)

**Bridge account**:
The Minecraft account that the bridge logs in with to read and write guild chat and officer chat. It is a member of the guild.
_Avoid_: Bot account, alt

**Relay channel**:
A Discord channel that is paired with exactly one in-game chat: one for guild chat, one for officer chat.
_Avoid_: Bridge channel, mirror channel

**Guild event**:
A change in the guild that Hypixel announces in chat, such as a member who joins, leaves, is kicked, promoted, demoted, or muted.
_Avoid_: Guild log, notification

**Officer**:
A guild member whose guild rank gives access to officer chat.
_Avoid_: Staff, moderator

**Operator**:
A person who deploys and runs a bridge for their guild.
_Avoid_: Admin, owner, host

**Admin channel**:
A Discord channel, visible only to operators, where the bridge reports its own status and login prompts.
_Avoid_: Log channel, officer channel

**Link encoding**:
The way that a URL from Discord is written into in-game chat. Hypixel does not filter the result, and a client mod can restore the URL.
_Avoid_: Link obfuscation, URL shortening

## Commands

**Command**:
An action that a member invokes by name, either in guild chat or in the Discord server, with the same meaning on both sides.
_Avoid_: Bot command, chat command

**Moderation command**:
A command that an officer runs on Discord. The bridge account then carries out a guild action, such as a mute, kick, or invite.
_Avoid_: Admin command, staff command

**Audit entry**:
A record in Discord of one moderation command: who ran it, what it did, and how Hypixel replied.
_Avoid_: Mod log, action log

**Lookup**:
A command that answers with data from the Hypixel API, such as a player's SkyBlock profile.
_Avoid_: Stats command, API command
