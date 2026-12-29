# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server, so that members on either side can talk to each other.

An entry says what a term means and which words to avoid, in one to three sentences. How a feature behaves is in `docs/`, and in the comments and tests of its module.

## Sides

**Guild**:
A guild on the Hypixel Minecraft server. In this project, "guild" always means the Hypixel side.
_Avoid_: Using "guild" for the Discord side, even where Discord itself calls a server a guild

**Discord server**:
The Discord community that the guild uses, with the channels that the bridge relays to. Of the bot's servers, the bridge's is the one that the variable `HYBRIDGE__DISCORD__SERVER` names, or else where `/config` first opened.
_Avoid_: Guild, Discord guild

**Left server**:
The bridge's Discord server after the bot was removed from it, until the bot is back or another server takes over. A server with an outage is not a left server.
_Avoid_: Forgotten server, removed server

**Bot access**:
What the bot may do on the bridge's Discord server: the channels where it can view and post, its permissions on the server and in each bridge channel, and the synced roles above its own role.
_Avoid_: Bot permissions

**Bot reach**:
What Discord lets the bot change on the bridge's server: the roles below the bot's highest role, and the nicknames of the members whom the bot can rename.
_Avoid_: Role hierarchy, above the bot, for the check itself

## Chats

**Guild chat**:
The in-game chat channel that all guild members can read and write.
_Avoid_: Public chat, global chat

**Officer chat**:
The in-game chat channel that only guild members with officer permissions can read and write.
_Avoid_: Admin chat

## Bridge

**Bridge**:
One running instance that connects exactly one guild to exactly one Discord server.
_Avoid_: Bot (ambiguous between the Minecraft and Discord sides)

**Bridge account**:
The Minecraft account that the bridge logs in with to read and write guild chat and officer chat, in running text also "bot" where the Minecraft side is clear. Its standing is where Hypixel last showed it: in a guild and able to speak, muted, or outside a guild. The online line is the "Bridge is online." that it writes in guild chat after each login.
_Avoid_: Alt

**Bridge channel**:
A Discord channel that is paired with exactly one in-game chat: the guild channel or the officer channel.
_Avoid_: Relay channel, mirror channel

**Guild channel**:
The bridge channel for guild chat.
_Avoid_: Guild bridge channel, public channel

**Officer channel**:
The bridge channel for officer chat.
_Avoid_: Officer bridge channel, staff channel

**Guild notification**:
A change in the guild that Hypixel announces in chat, such as a member who joins, leaves, logs in, logs out, or is kicked, promoted, demoted, or muted, or a gift, a guild level-up, or a completed guild quest tier.
_Avoid_: Guild activity, guild event (events are of SkyBlock), guild log

**Login notice**:
The guild notification of a member who logs in or out, as the bridge posts it on Discord in small text.
_Avoid_: Join message, leave message (a join or a leave is of the guild), online notice

**Login group**:
One card that holds several login notices, one line for each member, and that takes each new notice by an edit. In the code, the groups are the `GroupedNotices`, and a line is a `GroupLine`.
_Avoid_: Digest, summary

**Officer**:
A guild member whose guild rank gives access to officer chat. On Discord, a member with a role from the officer roles, who can run moderation commands and use the guild pages of `/config`.
_Avoid_: Moderator

**Admin**:
A Discord member with a role from the admin roles, or whom the operator lists in the admin users, or with Discord's Manage Server permission for the config. An admin can run every command and change the config.
_Avoid_: Operator (the person who runs the host), owner

**Staff**:
Officers and admins together.
_Avoid_: Team, mods

**Operator**:
A person who deploys and runs a bridge for their guild, with access to the host.
_Avoid_: Admin (a Discord member), owner

**Log channel**:
A Discord channel for staff where the bridge posts its alerts and audit entries.
_Avoid_: Admin channel, logger channel, officer channel

**Link encoding**:
The way that a URL from Discord is written into in-game chat. Hypixel does not filter the result, and a client mod can restore the URL.
_Avoid_: Link obfuscation, URL shortening

**Config**:
All settings of a bridge together, as `/config` shows and changes them.
_Avoid_: Configuration file, preferences

**Setting**:
One choice in the config, such as a bridge channel or the command prefix. An environment variable can lock a setting, so it cannot change on Discord.
_Avoid_: Option

**Pick-one setting**:
A setting that takes one of a fixed list of choices, such as the chat look or the link format. In the code, a choice is a `Choice`.
_Avoid_: Enum setting, option

**Switch**:
A setting that is on or off, such as Auto-accept or Welcome. Another setting can belong to a switch, such as the welcome message, and then it only matters while the switch is on. In the code, `Key::belongs` names the switch or the pick-one setting that a setting belongs to.
_Avoid_: Feature flag

**Kept state**:
What the bridge keeps in its database across a restart, other than the config, such as links, bans, and last seen times.
_Avoid_: Restored state, persisted state, saved data

**Backup**:
The bridge's daily copy of the whole database in the `backups` folder beside it. The copy that a start makes before it changes the schema is no backup, because the bridge never deletes it.
_Avoid_: Snapshot, dump, export

**Page**:
One screen of the `/config` panel, such as Channels or MOTD. A topic page (Members, Chat, Staff, or Bridge) holds a section for each of its sub-pages, officers can use a guild page, and only admins a settings page. In the code, a page is an `Area` with a `Page`.
_Avoid_: Tab, screen

**View state**:
What one open panel keeps about the page that it shows, such as the page of a long list, a search, a preview, or the start of a form. In the code, it is a `PageView`.
_Avoid_: Page state, session

**Overview**:
The first page of the `/config` panel, which shows the guild, the bridge's status or the setup checklist, the problems, and a section for each topic page.
_Avoid_: Home page, dashboard

**Setup checklist**:
The required steps of a first run at the top of the overview, each marked as done, to do, or next: the bridge account logged in, the bridge account in a guild, and a guild channel where the bot can view and post.
_Avoid_: Wizard, onboarding, setup guide

**Recommended list**:
The settings on an admin's overview that the bridge works without but an admin usually wants, such as the log channel and the officer roles. An item is handled once it is set or an admin pressed its button. In the code, an item is a `Recommended`.
_Avoid_: Optional steps

**Login code**:
The code from Microsoft that logs in the bridge account, with its link.
_Avoid_: Device code, OTC

**Disabled feature**:
A feature that the bridge does not run because it lacks a permission or a channel on Discord, a guild permission of the bridge account's rank in the game, or a Hypixel key. Admins can set it up, and it starts once the bridge has what it needs.
_Avoid_: Warning, broken feature, missing permission alert

**MOTD**:
The guild's message of the day: up to 9 lines that Hypixel shows to guild members when they log in.
_Avoid_: Welcome message (the line for a player who joins), guild description

**Scheduled MOTD**:
A MOTD that the bridge writes at a start time that an officer sets. At the optional end time, the bridge writes the MOTD from before again.
_Avoid_: Timed MOTD, MOTD event

**Member list**:
The guild's members and their ranks, which the bridge reads in the game with `/g members`. A listed name is pending until the player directory gives its UUID. A pending name that no player has is an old name, which a member had before a rename.
_Avoid_: Roster

**Membership**:
Whether a player is in the guild, as the member list shows it: in, outside, or not known yet. Each feature decides what not known yet means for it.
_Avoid_: Listed, in the list (for the answer about one player)

**Guild info**:
Hypixel's answer to `/g info`: the guild's name, creation date, members out of the limit, guild experience, and level.
_Avoid_: Guild data (that is the Hypixel API's), guild stats

**Shown guild**:
What Hypixel last showed in the game about the bridge account's guild: its name, members, members online, level, and creation date.

**Last seen**:
The last time that a guild member was in the game, as the bridge saw it: in a login or logout, or with an online dot in the member list.
_Avoid_: Last online, last active, activity

**Online status**:
Whether any player is online on Hypixel, and in which game, as the Hypixel API says it. A player can hide it.
_Avoid_: Last seen (that is the bridge's own record of a guild member), Hypixel status (that is about outages)

**Unexpected stop**:
An end of the bridge that the bridge did not see, such as a crash, so it posted no stopping alert. In the code, the downtime after it has `clean_stop` false.
_Avoid_: Crash (a kill or a stuck bridge is one too)

**Player directory**:
The one place in the bridge that turns a player's name into a UUID and back. Everything else keeps, matches, and stores a player by UUID only.
_Avoid_: Name cache, UUID cache, resolver

**Shown name**:
The name that the player directory gives for a player's UUID, or the UUID itself until Mojang names it. It is for display only and never keys or matches a player.
_Avoid_: Player label, name text

**Outside text**:
Text that the bridge did not write: a player's name, a guild's name, a guild rank, a reply from Hypixel, or what a member or an officer typed. In the code, outside text is an `OutsideText`, a `ShownName`, or a `Rank`.
_Avoid_: Untrusted text, user input

**Guild experience**:
The experience that a guild member earns for the guild by playing on Hypixel.
_Avoid_: GEXP, GXP

**Guild data**:
The guild's data from the Hypixel API: its members by UUID, with each member's join date and guild experience, and its ranks. Without a Hypixel key, the bridge has no guild data.
_Avoid_: Guild API data, guild info (that is the answer to `/g info`)

**API key**:
The Hypixel key of a Personal or Production application, which reads any player. In the code and the metrics, also "application key".
_Avoid_: Hypixel key alone, which can be either key

**Guild key**:
The Hypixel key that only the guild owner can make. It reads only the guild and its members.
_Avoid_: Guild API key

**Member facts**:
What the bridge knows about one guild member, so a fact means the same everywhere: the rank, the last seen time, the link, the inactivity notice, the guild experience, and the join date.
_Avoid_: Member info, member data, member profile

**Member card**:
The Members page of the panel once an officer picks a guild member: the member's facts, with buttons that run commands for that member.
_Avoid_: Member panel, profile (a profile is a SkyBlock save)

**Inactivity notice**:
A linked member's note to the officers that they are away from the game until an end, with an optional reason.
_Avoid_: Absence, leave, away status

**Inactivity grace**:
The 3 days after an inactivity notice ran out, or the member ended it with `back`, in which the purge spares the member. A grace period is about a guild rank.
_Avoid_: Cooldown

**Departure**:
A leave or a kick of a guild member, as the bridge saw it in the guild notification, with the time, and for a kick who kicked and the reason.
_Avoid_: Exit, leave record, kick log

**Hypixel news**:
A card in the guild channel and a line in guild chat about Hypixel itself: an update of an incident or a scheduled maintenance on its status page, a new SkyBlock version, or a SkyBlock event.
_Avoid_: Alert (an alert is for staff in the log channel), announcement, notice

**SkyBlock event**:
A new mayor, or an event of the SkyBlock calendar, such as a Spooky Festival, a Dark Auction, or the opening of the vote for the mayor. The mayor, the minister, and their perks come from Hypixel's election data.
_Avoid_: Event alone (in the code, an `Event` is what enters the bridge core)

**Change history**:
The record of each change made on the `/config` panel: a setting, a role's command permissions or rank ceiling, or the rank rules. It holds who changed what, from what, to what, and when.
_Avoid_: Settings log

## Delivery and status

**Send queue**:
The Discord messages and other lines that wait, in order, to go into the game from the bridge account.
_Avoid_: Outbox (that finishes the actions of an event), buffer

**Reaction line**:
The line in the game that tells a player how a member reacted on Discord to what the player said in chat.
_Avoid_: Reaction notice

**Answer post**:
What a bridge channel shows for one line of a command's answer: the line itself, or the same answer with live times, line breaks, and a line of small text.
_Avoid_: Echo (that is Hypixel's line)

**Raw line**:
A line that an admin, or the test webhook of a live test, sends into the game as typed, with `/raw`, while a debug setting allows it.
_Avoid_: Raw message

**Lost message**:
A Discord message that the send queue gave up on, because it did not reach the game or the game's answer did not come in time. The game can still show it later. A message that a mute or a ban of its author keeps out is no lost message.
_Avoid_: Dropped message

**Outbox**:
The last part of the core that the actions of an event pass before they leave it.
_Avoid_: Send queue (that holds the messages that go into the game), post queue (that is outside the core)

**Held post**:
A post or DM that the core keeps back because its card waits for a head emoji or a UUID, or because an earlier post to the same channel or DM waits. In the code, a `HeadWait` says what a card waits for.
_Avoid_: Queued post (that is in the post queue), pending post

**Echo**:
A line in guild chat or officer chat that the bridge account wrote itself, as Hypixel shows it back.
_Avoid_: Loopback, mirror line

**Rejection**:
A reply from Hypixel that it did not deliver a message or carry out a guild command from the bridge account, such as for a repeated message or a kick of a player who outranks the bridge account.
_Avoid_: Error, bounce

**Boundary**:
The place where an answer of Hypixel starts or ends, which Hypixel shows with a dashed divider line. It is not text, and it can have a title, such as "Guild: Message Of The Day".
_Avoid_: Frame line, separator

**Game line**:
A line that the bridge account sends into the game, such as `/gc hello` or `/g kick`.
_Avoid_: Command (that a member runs), in-game command

**Guild command in flight**:
A guild command that the bridge account sent, such as a kick or `/g online`, while the bridge waits for Hypixel's answer. It has one outcome: answered, failed, refused for a permission, or no answer. In the code, its kind is a `GuildCommand` or a `GuildRead`, and the `Runner` keeps all the commands in flight.
_Avoid_: Waiter, pending command

**Entry command**:
A guild command in flight for a command whose definition has a guild entry, such as a kick by an officer action. The entry gives its game line, how it reads Hypixel's reply, and the guild permission that it needs.

**Guild read**:
A guild command in flight that only reads what Hypixel shows, such as `/g members`, `/g info`, or a member's query like /top. Hypixel frames its answer with boundaries.

**Filter**:
The list of filtered words that the game never sees.
_Avoid_: Blocklist, word list

**Filtered word**:
A word or phrase on the filter. The bridge censors it in Discord messages and names before they reach the game.
_Avoid_: Blocked word, bad word

**Notice**:
A post in a bridge channel about the bridge itself, such as that it is online, offline, or reconnecting.
_Avoid_: Announcement, status message

**Card**:
A message of the bot in Discord's layout components: a box in a color, with sections, buttons, and at times a line under the buttons. Every post, answer, alert, and audit entry of the bridge is a card.
_Avoid_: Embed, panel (the `/config` screen)

**Press**:
A member's use of a control on a message of the bot: a press of a button, a pick in a menu, or a sent form, on a card or on the `/config` panel. `/config` itself is a slash command, not a press.
_Avoid_: Click, panel input, button press (a press can be a menu pick or a form)

**Art**:
A short hash of the image of an emoji that the bridge uploads, which tells new art from the art that the app has. In the code, a `HeadArt` holds a head's art with the time of its last check.

**Head emoji**:
A player's head as an emoji of the bot's Discord application, named by the player's UUID, which any server can show.
_Avoid_: Avatar, skin icon, face (the image that the emoji is made from)

**Face**:
The image of a player's head that the head service gives for the current skin. A face is no emoji: the head emoji is made from it.
_Avoid_: Head image, skin

**Mark**:
An emoji of the bot's Discord application before a line, which says what it is about, such as online, warning, or banned. A page mark stands for a page of the `/config` panel, and the transparent blank mark holds the place of a head emoji that is uploading. In the code, `BlankMarks` are the posts that show the blank mark until their edit.
_Avoid_: Icon, icon set, status emoji

**Chat look**:
How the bridge shows lines from the game in a bridge channel: as a card, or as a post as the player, which goes through a webhook with the player's name and head. In the code, the look of a post is a `Look`.
_Avoid_: Chat style, chat format, message style, option

**Name ping**:
`@` and the full name of a linked guild member in a line from the game, which Discord shows as a mention that pings the member.
_Avoid_: Mention, tag, highlight

**Author**:
The player who wrote a line in guild chat or officer chat. In the code, the author of relayed lines is a `LineAuthor`.
_Avoid_: Sender, speaker

**Post tag**:
A number that the bridge gives a post whose message ID it needs later, such as a join request. Discord's answer carries the tag back, so the ID reaches the feature that made the post.
_Avoid_: Post ID, nonce

**Status card**:
The alert with the overview's status lines and problems that the bridge posts in a new log channel, or in one that the bot can use again.
_Avoid_: Status message, welcome card

**Alert**:
A message in the log channel that tells staff about the state of the bridge, such as a connect, a kick, or a login prompt.
_Avoid_: Log message, guild notification

**Unhandled line**:
A chat line from the game that the bridge does not understand and that no waiting guild command takes, such as a lobby line or a message that Hypixel changed. A rejection that belongs to no guild command and no chat line in flight is one too.
_Avoid_: Unknown message, unparsed line

**Trace note**:
What the bridge notes about one event for the event's trace, beside the event's actions.
_Avoid_: Trace action, span action

## Commands

**Command**:
An action that a member invokes by name, in guild chat or on the Discord server, with the same meaning on both sides. In the game, it is also called a chat command.
_Avoid_: Bot command

**Command answer**:
What a command shows whoever ran it: one line in the game, and for a slash command a card on Discord. Both show the same facts, except that the card of help shows more. In the code, the `Requester` sends it.
_Avoid_: Command result

**Alias**:
A short name of a command that works with the prefix, in the game and in a bridge channel, such as `!slayers` for `!slayer`. A slash command, which not every command has, has only its name.
_Avoid_: Shortcut, nickname

**Moderation command**:
A command that staff run on Discord and the bridge account carries out as a guild action, such as a mute, a kick, or an invite. A mute or a kick is also called a punishment.
_Avoid_: Staff command

**Admin command**:
A command that only admins can run, such as /reconnect, /logout, /join, and /leave. /forcelink is the one that a command permission can give to a role.
_Avoid_: Operator command

**Audit entry**:
A record in Discord of one moderation command or one change on the panel: who did it, what it did, and how Hypixel replied.
_Avoid_: Mod log, action log

**Audit log reason**:
The short plain text that Discord's own audit log shows beside a change that the bot made on the Discord server, such as "Steve is Officer in the guild". It is not an audit entry, which the bridge posts itself.
_Avoid_: Audit entry, for this text

**Join request**:
A player's request to join the guild, which an officer accepts in the game or on Discord.
_Avoid_: Application, guild application

**Ban**:
The bridge's record that keeps a player out of the guild, with a reason, the officer who set it, and an optional end. Hypixel does not know about bans, so the bridge kicks a banned player who joins.
_Avoid_: Blacklist, blocklist, using "ban" for a ban from the Discord server

**Ban card**:
The card in the officer channel, or else in the log channel, about a banned player who is still in the guild, with a Kick button.
_Avoid_: Ban alert, kick reminder

**Daily limit**:
The most kicks, mutes, or bans that one officer can run through the bridge in the last 24 hours, each with its own limit.
_Avoid_: Quota, rate limit, cooldown

**Approval request**:
An officer's kick, ban, or demotion that waits in the officer channel until another officer or an admin approves or denies it.
_Avoid_: Vote, sign-off, second approval

**Command permission**:
An admin's choice that turns one command on or off for a Discord role. In the code, `grantable` marks an admin command that a role can get.
_Avoid_: Grant, override, whitelist

**Guild rank**:
A rank in the guild, such as Member or Officer, whose name is the same in any case. The Guild Master is the top rank. In the code, a guild rank is a `Rank`, and its place in the guild's order is a `Place`.
_Avoid_: Guild role

**Rank limit**:
The highest guild rank that an officer may give, and the highest that a member whom they act on may hold. It is the rank below the officer's own guild rank or the highest rank ceiling of their roles, whichever is higher.
_Avoid_: Rank cap, max rank

**Rank reach**:
The ranks that the bridge account can give, and the members that it can kick or move: those below its own rank, because Hypixel holds it to them.
_Avoid_: Account rank, kickable ranks

**Rank ceiling**:
The highest guild rank that the members of a Discord role may give, which admins set. It covers officers who have no guild rank in this guild.
_Avoid_: Max rank, rank cap

**Officer action**:
One run of a moderation command or a ban, from any entry, such as a slash command, the member card, or the purge. It passes its gates, such as the daily limit and the approval request, in a fixed order.
_Avoid_: Moderation request, ban request

**Invite**:
A guild invite that an officer sends a player through the bridge. An invite that an officer sends in the game is not the bridge's.
_Avoid_: Invitation (of the bridge account to a guild), offer (of the waitlist)

**Invitation**:
Hypixel's invitation of the bridge account to a guild, which any player can send.
_Avoid_: Invite (an officer's invite of a player), auto-accept (of a join request)

**Purge**:
The kicks of the guild members who fail a stay condition, which an admin starts after a check of the list.
_Avoid_: Cleanup, mass kick, prune

**Stay condition**:
A rule that a guild member must meet to stay off the purge list: at most a number of days since last seen, or at least an amount of guild experience in 7 days.
_Avoid_: Requirement, activity check

**Protected rank**:
A guild rank whose members are never on the purge list.
_Avoid_: Exempt rank, immune rank

**Spared member**:
A member on the purge list whom the admin leaves out of the kicks of this review.
_Avoid_: Excluded member, protected member

**Automatic ranks**:
The bridge's own promotions by the rank rules, and demotions for a lost place. The daily run gives ranks without a SkyBlock level or guild experience, and `!nextrank` gives all. The ranks of the rules form a ladder in the guild's order, and the lowest is the starting rank.
_Avoid_: Auto-promote, rank sync

**Rank rule**:
A guild rank on the ladder of automatic ranks, with the conditions to reach it: guild experience in 7 days, days in the guild, a SkyBlock level, or a coleweight place.
_Avoid_: Rank requirement, promotion condition

**Rank hold**:
The mark of a member whom somebody demoted, which keeps automatic ranks from promoting them. An automatic demotion starts none.
_Avoid_: Rank lock, promotion ban, cooldown

**Grace period**:
The 7 days before automatic ranks demote a member who lost the coleweight place of their guild rank.
_Avoid_: Probation, cooldown, inactivity grace (of the purge)

**Auto-accept**:
The bridge accepts a join request without an officer.
_Avoid_: Auto-join, auto-approve

**Welcome message**:
The line in guild chat that greets a player who joined the guild.
_Avoid_: Greeting, join message

**Waitlist**:
The queue of linked players who wait for a free slot in a full guild.
_Avoid_: Queue list, application list

**Sign-up message**:
The card with the Join and Leave buttons of the waitlist, which also shows how many players wait.
_Avoid_: Waitlist panel, queue message

**Offer**:
A free slot that the waitlist holds for 24 hours for the first player in the queue, who gets a guild invite and a DM.
_Avoid_: Invite (the guild invite is only one part of an offer), reservation

**Link**:
The pairing of one Discord member with one Minecraft account, which the member proves in guild chat or through their Hypixel profile, or which /forcelink or auto-link makes.
_Avoid_: Connection

**Auto-link**:
A link that the bridge makes because a new guild member's Hypixel profile names a server member.
_Avoid_: Auto-verify

**Link members**:
The page under Members where admins, and roles with /forcelink, link unlinked guild members to their Discord accounts.
_Avoid_: Bulk link, mass link

**Link suggestion**:
A server member whom Link members offers for an unlinked guild member, because the player's Hypixel profile names them or their names match. A player with several candidates, or a candidate of several players, is a conflict.
_Avoid_: Match, guess

**Verification**:
The Discord roles and nickname that follow a link: the verified role, the guild member roles, the join roles, the rank roles, and the Minecraft name.
_Avoid_: Verify, for the link itself

**Sync run**:
The role sync or nickname sync of many linked members at once, one member at a time. A sync of one member is no run.
_Avoid_: Bulk sync, batch

**Full sync**:
The role sync of every linked member after each member list. It has no progress and no summary, unlike a sync run.
_Avoid_: Bulk sync, sync run

**Leaving role**:
A Discord role that the bridge must still take from a member, kept until Discord confirms that it is gone or a link gives it again. In the code, `WaitingRemovals` holds them.
_Avoid_: Pending removal

**Join role**:
A Discord role that the bridge gives a linked member once: when the member joins the guild, links while in the guild, or rejoins the Discord server while in the guild. A guild member role, by contrast, is given back when removed.
_Avoid_: Welcome role, starter role, one-time role

**Boop**:
Hypixel's `/boop <player>`, which sends the player a private "Boop!". The boop command makes the bridge account send one for a member.
_Avoid_: Poke, ping

**Lookup**:
A command that answers with data from the Hypixel API, such as a player's SkyBlock profile.
_Avoid_: Stats command, API command

**Dice profit**:
The pretend coins that a player's rolls would win or lose in SkyBlock: the prizes minus the costs of the rolls, which can be below zero. An Archfiend Dye counts as a trophy of its own, not as coins.
_Avoid_: Balance, score, winnings

**Dice board**:
The players with at least 10 dice rolls, also those outside the guild, in the order of their dice profit. Equal profits share a place.
_Avoid_: Leaderboard, ranking

**Win streak**:
The wins in a row of a player on one of the dice, where a win is a 6 or a 7. A roll of 1 to 5 ends it, and a roll on the other dice does not.
_Avoid_: Hot streak, combo

**Soopy command**:
A SkyBlock command that soopy.dev, a service of someone else, answers. In the code, `Fetch::Soopy` carries it.
_Avoid_: External command, Soopy lookup

**Bazaar price**:
What the best order on the bazaar gives for one item: the insta-buy price that a buyer pays at once, and the insta-sell price that a seller gets at once.
_Avoid_: Average price, quick price

**Lowest BIN**:
The price of the cheapest "Buy It Now" auction of an item on the auction house.
_Avoid_: LBIN (only `ah` has the short name `lbin`), cheapest auction

**Networth**:
What everything that a player has on one profile is worth in coins, by the prices of SkyHelper. It includes soulbound items and cosmetics.
_Avoid_: Net worth, wealth, value

**Profile**:
One of a player's SkyBlock saves. A co-op profile has several members. The selected profile is the one that the player plays now.
_Avoid_: Save, island

**SkyBlock level**:
A player's level on one profile. Each level takes 100 SkyBlock experience.
_Avoid_: SB level, Skyblock XP

**Best level**:
The highest SkyBlock level among a player's profiles. A profile that the player left does not count.
_Avoid_: Highest level, top level

**Coleweight**:
The weight for mining that ninjune.dev gives a player.
_Avoid_: CW, mining weight

**Coleweight place**:
A player's place on ninjune.dev's public leaderboard, not the guild's. 1 is best.
_Avoid_: Global place, global rank, position

**Round**:
The daily read of every member's coleweight for the guild's leaderboards and competitions. Automatic ranks use its places.
_Avoid_: Run (a run gives ranks), scan

**Coleweight leaderboard**:
The guild members in order of highest coleweight since the cost table last changed, or of gain in 7 or 30 days.
_Avoid_: Leaderboard alone, for the public one of ninjune.dev

**Gain**:
How far a round found a member's coleweight above the highest one of earlier rounds on the same profile.
_Avoid_: Growth, progress

**Competition**:
Whole UTC days in which the guild members who signed up try to gain the most coleweight. The last standings are the result.
_Avoid_: Event, contest (SkyBlock's own, such as Jacob's contest)

**Member profile**:
A player's own part of one profile, such as their skills, Catacombs, and slayers. A co-op profile has one member profile for each member.
_Avoid_: Player profile, stats

**Skill average**:
The mean level of the ten skills that SkyBlock counts. The cosmetic skills, Runecrafting and Social, do not count.
_Avoid_: SA, average skill level

**Collection**:
How much of one item, such as Mithril, a player collected on a profile. Hypixel sets an amount for each tier, and the members of a co-op reach the tiers together, with the sum of their amounts.
_Avoid_: Resource, sack

**Bestiary milestone**:
A player's progress over all families of mobs in the bestiary. Hypixel's profile shows only the last milestone with a claimed reward, so the one in the game can be higher.
_Avoid_: Bestiary level, bestiary tier

**Bestiary family**:
The mobs that share one name and one tier in the bestiary, such as Wiki Tiki, whatever their level. Hypixel's profile counts kills and deaths by mob ID, so a family is a list of these IDs.
_Avoid_: Mob type

**Bestiary area**:
A category of the bestiary, such as Crimson Isle, or a subcategory, such as Backwater Bayou. A category includes the families of its subcategories.
_Avoid_: Island, location
