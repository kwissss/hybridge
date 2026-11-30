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

**Bridge channel**:
A Discord channel that is paired with exactly one in-game chat: one for guild chat, one for officer chat.
_Avoid_: Relay channel, mirror channel

**Guild activity**:
A change in the guild that Hypixel announces in chat, such as a member who joins, leaves, logs in, logs out, is kicked, promoted, demoted, muted, or gifted a rank, or a guild level-up or completed guild quest tier.
_Avoid_: Guild event (events are SkyBlock events, such as the Spooky Festival), guild log, notification

**Officer**:
A guild member whose guild rank gives access to officer chat. On Discord, a member with a role from the officer roles, who can run moderation commands.
_Avoid_: Staff, moderator

**Operator**:
A person who deploys and runs a bridge for their guild.
_Avoid_: Admin, owner, host

**Admin channel**:
A Discord channel, visible only to operators, where the bridge posts its alerts.
_Avoid_: Log channel, officer channel

**Link encoding**:
The way that a URL from Discord is written into in-game chat. Hypixel does not filter the result, and a client mod can restore the URL.
_Avoid_: Link obfuscation, URL shortening

**Setting**:
One choice that controls how the bridge behaves, such as a bridge channel, an officer role, or the command prefix. An environment variable can lock a setting, so it cannot change on Discord.
_Avoid_: Option, config value

**Change history**:
The record of each setting change made on Discord: who changed which setting, from what, to what, and when.
_Avoid_: Settings log, config log

## Delivery and status

**Send queue**:
The Discord messages that wait, in order, to go into the game from the bridge account.
_Avoid_: Outbox, buffer

**Echo**:
A line in guild chat or officer chat that the bridge account wrote itself, as Hypixel shows it back.
_Avoid_: Loopback, mirror line

**Rejection**:
A reply from Hypixel that it did not deliver a message or carry out a guild command from the bridge account, for example because it repeats the last message or the player outranks the bridge account.
_Avoid_: Error, bounce

**Blocked word**:
A word or phrase from the operator's list that the game never sees. The bridge censors it in messages and names.
_Avoid_: Bad word, filter word

**Notice**:
A post in a bridge channel about the bridge itself, such as that it is online, offline, or reconnecting.
_Avoid_: Announcement, status message

**Alert**:
A message in the admin channel that tells operators about the state of the bridge, such as a connect, a kick, or a login prompt.
_Avoid_: Log message, notification

## Commands

**Command**:
An action that a member invokes by name, either in guild chat or in the Discord server, with the same meaning on both sides.
_Avoid_: Bot command, chat command

**Moderation command**:
A command that an officer or operator runs on Discord. The bridge account then carries out a guild action, such as a mute, kick, invite, or leaving the guild.
_Avoid_: Admin command, staff command

**Audit entry**:
A record in Discord of one moderation command: who ran it, what it did, and how Hypixel replied.
_Avoid_: Mod log, action log

**Join request**:
A player's request to join the guild, which an officer accepts in the game or on Discord.
_Avoid_: Application, guild application

**Link**:
The pairing of one Discord member with one Minecraft account, which the member proves in guild chat or through their Hypixel profile.
_Avoid_: Verification, connection

**Lookup**:
A command that answers with data from the Hypixel API, such as a player's SkyBlock profile.
_Avoid_: Stats command, API command

**Profile**:
One SkyBlock save of a player. A player can have several profiles, and a co-op profile has several members. The selected profile is the one that the player plays now.
_Avoid_: Save, island

**SkyBlock level**:
A player's level on one profile. Each level takes 100 SkyBlock experience.
_Avoid_: SB level, Skyblock XP
