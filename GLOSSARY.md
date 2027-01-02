# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server, so that members on either side can talk to each other.

An entry says what a term means and which words to avoid, in one to three sentences. How a feature behaves is in `docs/`, and in the comments and tests of its module.

## Sides and chats

**Guild**:
A guild on the Hypixel Minecraft server. In this project, "guild" always means the Hypixel side.
_Avoid_: Using "guild" for the Discord side, even where Discord itself calls a server a guild

**Discord server**:
The Discord community that the guild uses, with the channels that the bridge relays to.
_Avoid_: Guild, Discord guild

**Bridge channel**:
A Discord channel that is paired with one in-game chat: the guild channel with guild chat, or the officer channel with officer chat. A "chat" is always in the game, and a "channel" is always on Discord.
_Avoid_: Relay channel, public channel, staff channel, admin chat

**Log channel**:
A Discord channel for staff where the bridge posts its alerts and audit entries.
_Avoid_: Admin channel, logger channel, officer channel

## Bridge and people

**Bridge**:
One running instance that connects exactly one guild to exactly one Discord server.
_Avoid_: Bot (ambiguous between the Minecraft and Discord sides)

**Bridge account**:
The Minecraft account that the bridge logs in with to read and write guild chat and officer chat, in running text also "bot" where the Minecraft side is clear.
_Avoid_: Alt

**Game menu**:
A window of items that Hypixel opens for the bridge account, such as Social Settings, in code and in a text about it also "menu" where no select menu on Discord can be meant. A click on an item can change a setting of the account. In code, `container` is Hypixel's number for one opening of it.
_Avoid_: Container for the window itself, inventory (that is what the bridge account carries)

**Officer**:
A guild member whose guild rank gives access to officer chat. On Discord, a member with a role from the officer roles, who can run moderation commands and use the pages of `/config` that are not only for admins.
_Avoid_: Moderator

**Admin**:
A Discord member with a role from the admin roles, or whom the operator lists in the admin users, or with Discord's Manage Server permission for the config.
_Avoid_: Operator (the person who runs the host), owner

**Staff**:
Officers and admins together.
_Avoid_: Team, mods

**Operator**:
A person who deploys and runs a bridge for their guild, with access to the host.
_Avoid_: Admin (a Discord member), owner

**Setting**:
One choice in the config, such as a bridge channel or the command prefix. Most settings are on `/config`, the first use of `/config` sets the bridge's server, and only a variable sets the others. What else `/config` changes, such as bans, command permissions, and rank rules, is no setting in the code, though the panel's texts call all of it settings.
_Avoid_: Option, preference, configuration file

**API key**:
The Hypixel key of a Personal or Production application, which reads any player. In the code and the metrics, also "application key".
_Avoid_: Hypixel key alone, which can be either key

**Guild key**:
The Hypixel key that only the guild owner can make. It reads only the guild and its members.
_Avoid_: Guild API key

## Guild

**Guild info**:
Hypixel's answer to `/g info` in the game, such as the guild's name, creation date, and level.
_Avoid_: Guild data (that is the Hypixel API's), guild stats

**Guild data**:
The guild's data from the Hypixel API: its members by UUID, with each member's join date and guild experience, and its ranks. The member list is not part of it, because the bridge reads that in the game with `/g members`.
_Avoid_: Guild API data, guild info (that is the answer to `/g info`)

**Shown guild**:
What Hypixel last showed in the game about the bridge account's guild, whichever answer or line showed it.

**Kept guild**:
The guild whose members have the guild roles and records, with those members, from the last member list that counted.
_Avoid_: Home guild

**Last seen**:
The last time that a guild member was in the game, as the bridge itself saw it.
_Avoid_: Last online, last active, activity

**First listed**:
When a member list first had a member of whom the bridge has no last seen time.
_Avoid_: Join date (that is when the player joined the guild)

**Gap**:
A time in which the bridge can't see the guild, because it is not connected to Hypixel or the bridge account is outside the guild. The purge does not count a gap as time that a member was away. The code keeps a gap that ended as a `Downtime`, beside the times when the bridge was not running.
_Avoid_: Outage (that is only about the connection to Hypixel)

**Missed login**:
A login of a member whom the bridge has as offline, seen in guild chat or in a full member list without a guild notification before it.
_Avoid_: Silent login, unseen login

**Outage**:
The time without a connection to Hypixel, until the bridge connects or an admin uses `/logout`.
_Avoid_: Gap (that is about a time when the bridge can't see the guild)

**Online status**:
Whether any player is online on Hypixel, and in which game, as the Hypixel API says it.
_Avoid_: Last seen (that is the bridge's own record of a guild member), Hypixel status (that is about outages)

**Guild experience**:
The experience that a guild member earns for the guild by playing on Hypixel.
_Avoid_: GEXP, GXP, except for the command `!gexp`, which players type

**Guild rank**:
A rank in the guild, such as Member or Officer. The Guild Master is the top rank.
_Avoid_: Guild role

**Rank limit**:
The highest guild rank that one officer may give, and that a member whom they act on may hold.
_Avoid_: Rank cap, max rank

**Rank reach**:
The guild ranks below the bridge account's own. Hypixel lets it give only these ranks, and kick or move only the members who hold them.
_Avoid_: Account rank, kickable ranks

**Rank ceiling**:
The highest guild rank that the members of a Discord role may give, which admins set. It can raise an officer's rank limit.
_Avoid_: Max rank, rank cap

**Automatic ranks**:
The bridge's own promotions by the rank rules, and demotions for a lost Coleweight place. They change guild ranks, not Discord roles.
_Avoid_: Auto-promote, rank sync

**Grace period**:
The 7 days before automatic ranks demote a member who lost the Coleweight place of their guild rank. The inactivity grace is something else: the 3 days after an inactivity notice in which the purge still spares the member.
_Avoid_: Probation, cooldown

**Invite**:
A guild invite that an officer sends a player through the bridge. An invite that an officer sends in the game is not the bridge's.
_Avoid_: Invitation (of the bridge account to a guild), offer (of the waitlist)

**Invitation**:
Hypixel's invitation of the bridge account to a guild, which any player can send.
_Avoid_: Invite (an officer's invite of a player), join request (of a player to the guild)

**Offer**:
A free slot that the waitlist holds for the first player in the queue, who gets a guild invite and a DM.
_Avoid_: Invite (the guild invite is only one part of an offer), reservation

**Ban**:
The bridge's record that keeps a player out of the guild. Hypixel does not know about bans, so the bridge kicks a banned player who joins.
_Avoid_: Blacklist, blocklist, using "ban" for a ban from the Discord server

**Link**:
The pairing of one Discord member with one Minecraft account. In `src/bridge/links.rs`, a `Link` is a URL instead.
_Avoid_: Connection, verification (that is the roles and the nickname that follow a link)

## Delivery and posts

**Send queue**:
The Discord messages and other lines that wait, in order, to go into the game from the bridge account.
_Avoid_: Outbox (that finishes the actions of an event in the core), post queue (that holds what goes to Discord), buffer

**Echo**:
A line in guild chat or officer chat that the bridge account wrote itself, as Hypixel shows it back.
_Avoid_: Loopback, mirror line

**Answer post**:
What a bridge channel shows for one line of a command's answer, which the bridge posts itself.
_Avoid_: Echo (that is Hypixel's line)

**Head place**:
A spot in the text of a card where the head emoji of a player goes before the card leaves the core.
_Avoid_: Placeholder, head slot

**Guild notification**:
A change in the guild that Hypixel announces in chat, such as a member who joins, logs in, or is promoted, or a guild level-up. The post about a login or a logout is a login notice.
_Avoid_: Guild activity, guild event (events are of SkyBlock), guild log, join message for a login

**Notice**:
A post in a bridge channel about the bridge itself, such as that it is online, offline, or reconnecting.
_Avoid_: Announcement, status message

**Alert**:
A message in the log channel that tells staff about the state of the bridge, such as a connect, a kick, or a login prompt.
_Avoid_: Log message, guild notification

**Alert role**:
The Discord role that an alert pings when somebody must act.
_Avoid_: Admin role (it opens the config), staff role

**Audit entry**:
A record in the log channel of one moderation command, of one change on the `/config` panel, or of what the bridge did on its own, such as an auto-accept: what happened, to whom, and who or which feature did it.
_Avoid_: Mod log, action log, audit log reason (the text beside a change in Discord's own audit log)

**Log entry**:
The form of an audit entry or an alert in the log channel: a header, the facts, and a small line with the time.
_Avoid_: Log line (a line of the bridge's own logs on stdout)

**SkyBlock event**:
A new mayor, or an event of the SkyBlock calendar, such as a Spooky Festival, a Dark Auction, or the opening of the vote for the mayor.
_Avoid_: Event alone (in the code, an `Event` is what enters the bridge core), competition (the guild's own, for Coleweight)

**Bingo event**:
One round of Bingo in SkyBlock, which runs in the first 7 days of a month and gives a player Bingo points for the goals that they complete.
_Avoid_: SkyBlock event (a new mayor, or an event of the calendar), event alone (in the code, an `Event` is what enters the bridge core)

## Commands and lookups

**Command**:
An action that a member invokes by name, in guild chat or on the Discord server, with the same meaning on both sides. In the game, it is also called a chat command.
_Avoid_: Bot command, using "command" alone for a line that the bridge account sends into the game (a game line, or a guild command such as `/g kick`)

**Moderation command**:
A command that staff run on Discord and the bridge account carries out as a guild action, such as a mute, a kick, or an invite. One run of it, or of a ban, is an officer action.
_Avoid_: Staff command, admin command (one that only admins can run)

**Command permission**:
An admin's choice that turns one command on or off for a Discord role.
_Avoid_: Grant, override, whitelist, permission alone (Discord and the guild have their own)

**Profile**:
One of a player's SkyBlock saves, unless the text says "Hypixel profile", which is the player's page on Hypixel with their Discord name. A member profile is one player's own part of a SkyBlock profile, so a co-op profile has several.
_Avoid_: Save, island, player profile

**Player history**:
What the bridge keeps of Hypixel's answers about the players whom somebody looked up, in a file of its own beside the database.
_Avoid_: History alone (the guild history of `/history`, or the changed settings), cache (the answers that still count for an hour)

**Gain**:
How much a number of a stat command went up in the last 7 days, or since the oldest record of these days in the player history. The coins of `!purse` and `!networth` can also go down. A Coleweight gain has a name of its own, because it counts from the daily rounds.
_Avoid_: Progress, change (of a setting)

**Chips**:
The play money of the bridge, which everyone who can use a bridge channel can get and bet for fun. It is worth nothing outside the bridge.
_Avoid_: Coins (SkyBlock's own money), points, credits

**Coleweight place**:
A player's place on ninjune.dev's public leaderboard, not the guild's. Coleweight is the name of a score, so it has a capital C, except in names that a program reads or a person types, such as `!coleweight`.
_Avoid_: Global place, global rank, position

**Coleweight leaderboard**:
The guild members in order of their Coleweight, or of their gain in 7 or 30 days.
_Avoid_: Leaderboard alone, for the public one of ninjune.dev
