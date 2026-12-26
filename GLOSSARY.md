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

**Keepalive**:
The packet that Hypixel sends each second to the bridge account's Minecraft client, which shows that the connection still works.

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
_Avoid_: Guild activity, guild event (events are SkyBlock events, such as the Spooky Festival), guild log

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
A Discord member with a role from the admin roles, or with Discord's Manage Server permission for the config. An admin can run every command and change the config.
_Avoid_: Operator (the person who runs the host), owner

**Staff**:
Officers and admins together.
_Avoid_: Team, mods

**Operator**:
A person who deploys and runs a bridge for their guild, with access to the host.
_Avoid_: Admin (an admin is a Discord member), owner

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
One choice in the config, such as a bridge channel, an officer role, or the command prefix. An environment variable can lock a setting, so it cannot change on Discord.
_Avoid_: Option

**Pick-one setting**:
A setting that takes one of a fixed list of choices, such as the chat look, the link format, and login notices. In the code, a choice is a `Choice`.
_Avoid_: Enum setting, option

**Switch**:
A setting that is on or off, such as Auto-accept, Welcome, or Nickname sync. Another setting can belong to a switch, such as the welcome message, and then it only matters while the switch is on.
_Avoid_: Feature flag

**Kept state**:
What the bridge keeps in its database across a restart, other than the config: for example links, bans, last seen times, and pending approvals.
_Avoid_: Restored state, persisted state, saved data

**Backup**:
A copy of the whole database that the bridge writes once a day into the `backups` folder beside it. The copy that a start makes before it changes the schema is no backup, because the bridge never deletes it.
_Avoid_: Snapshot, dump, export

**Page**:
One screen of the `/config` panel, such as Channels or MOTD. A topic page (Members, Chat, Staff, or Bridge) holds a section for each of its sub-pages, officers can use a guild page, and only admins a settings page.
_Avoid_: Tab, screen

**View state**:
What one open panel keeps about the page that it shows, such as the page of a long list, a search, a preview, or the start of a form. In the code, it is a `PageView`.
_Avoid_: Page state, session

**Overview**:
The first page of the `/config` panel, which shows the guild, the bridge's status or the setup checklist, the problems, and a section for each topic page.
_Avoid_: Home page, dashboard

**Setup checklist**:
The required steps of a first run at the top of the overview, each with a setup mark: the bridge account logged in, the bridge account in a guild, and a guild channel where the bot can view and post.
_Avoid_: Wizard, onboarding, setup guide

**Recommended list**:
The settings on an admin's overview that the bridge works without but that an admin usually wants, such as the log channel and the officer roles. An item is handled once it is set or its button is pressed.
_Avoid_: Optional steps

**Login code**:
The code from Microsoft that logs in the bridge account, with its link.
_Avoid_: Device code, OTC

**Setup mark**:
The mark before each step of the setup checklist and each item of the Recommended list: done, to do, or next, which only the first required step that is not done gets.
_Avoid_: Icon, checkbox

**Disabled feature**:
A feature that the bridge does not run because it lacks a permission or a channel on Discord, or a guild permission of the bridge account's rank in the game. Admins can set it up, and it starts once the bridge has what it needs.
_Avoid_: Warning, broken feature, missing permission alert

**Rank picker**:
The guild's ranks on a page, for an admin to choose from: the protected ranks, the rank roles, a rank ceiling, or the ranks of the rank rules.
_Avoid_: Rank selector, rank menu

**MOTD**:
The guild's message of the day: up to 9 lines that Hypixel shows to guild members when they log in.
_Avoid_: Welcome message (the line for a player who joins), guild description

**Scheduled MOTD**:
A MOTD that the bridge writes at a start time that an officer sets. At the optional end time, the bridge writes the MOTD from before again.
_Avoid_: Timed MOTD, MOTD event

**Member list**:
The guild's members and their ranks, which the bridge reads in the game with `/g members`. A listed name is pending until the player directory gives its UUID.
_Avoid_: Roster

**Membership**:
Whether a player is in the guild, as the member list shows it: in, outside, or not known yet. Each feature decides what not known yet means for it.
_Avoid_: Listed, in the list (for the answer about one player)

**Guild info**:
Hypixel's answer to `/g info`: the guild's name, when it was created, its members out of the limit, and its guild experience and level.
_Avoid_: Guild data (that is the Hypixel API's), guild stats

**Shown guild**:
What Hypixel last showed in the game about the bridge account's guild: its name, how many members it has, how many are online, its level, and the date when it was created.

**Last seen**:
The last time that a guild member was in the game, as the bridge saw it: in a login or logout, or with an online dot in the member list.
_Avoid_: Last online, last active, activity

**Downtime**:
A time when the bridge was not running, so it saw no login or logout.

**Unexpected stop**:
An end of the bridge that the bridge did not see, such as a crash, a kill, or a bridge that was stuck, so it posted no stopping alert. In the code, the downtime after it has `clean_stop` false.
_Avoid_: Crash (a kill or a stuck bridge is one too)

**Player directory**:
The one place in the bridge that turns a player's name into a UUID, and a UUID into a name. Everything else keeps, matches, and stores a player by UUID only.
_Avoid_: Name cache, UUID cache, resolver

**Shown name**:
The name that the player directory gives for a player's UUID, or the UUID itself until Mojang names it. It is for display only and never keys or matches a player. A shown name is one kind of outside text.
_Avoid_: Player label, name text

**Outside text**:
Text that the bridge did not write: a player's name, a guild's name, a guild rank, a reply from Hypixel, or what a member typed. In the code, outside text is an `OutsideText`, a `ShownName`, or a `Rank`.
_Avoid_: Untrusted text, user input

**Guild experience**:
The experience that a guild member earns for the guild by playing on Hypixel. In the code, a member's experience of one day is an `ExperienceDay`, and the date of a day is a `Day`.
_Avoid_: GEXP, GXP

**Guild data**:
The guild's data from the Hypixel API: its members by UUID, with each member's join date and guild experience, and its ranks. Without a Hypixel API key, the bridge has no guild data.
_Avoid_: Guild API data, guild info (that is the answer to `/g info`)

**Member facts**:
What the bridge knows about one guild member, so a fact means the same everywhere: the rank, the last seen time, the link, the inactivity notice, the guild experience, and the join date.
_Avoid_: Member info, member data, member profile

**Member card**:
What the Members page of the panel turns into when an officer picks one guild member: the member's facts, with buttons that run the commands for that member.
_Avoid_: Member panel, profile (a profile is a SkyBlock save)

**Inactivity notice**:
A linked member's note to the officers that they are away from the game until an end, with an optional reason.
_Avoid_: Absence, leave, away status

**Inactivity grace**:
The 3 days after an inactivity notice ran out, or the member ended it with `back`, in which the purge spares the member. A grace period is about a guild rank instead.
_Avoid_: Cooldown

**Anniversary**:
The day, in UTC, each full year after a guild member joined the guild.
_Avoid_: Birthday, milestone, jubilee

**Departure**:
A leave or a kick of a guild member, as the bridge saw it in the guild notification, with the time, and for a kick who kicked and the reason.
_Avoid_: Exit, leave record, kick log

**Hypixel news**:
A card in the guild channel and a line in guild chat about Hypixel itself: an update of an incident or a scheduled maintenance on its status page, a new SkyBlock version, or a SkyBlock event.
_Avoid_: Alert (an alert is for staff in the log channel), announcement, notice

**SkyBlock event**:
A new mayor, an election that opens for voting, or the start of a Fishing Festival, a Spooky Festival, or a Season of Jerry. The festivals come from the SkyBlock calendar, and the mayor, the minister, and their perks from Hypixel's election data. Of the Fishing Festivals, only the regular one of Marina's perk counts.
_Avoid_: Event alone (in the code, an `Event` is what enters the bridge core)

**Change history**:
The record of each change made on the `/config` panel: a setting, a role's command permissions or rank ceiling, or the rank rules. It holds who changed what, from what, to what, and when.
_Avoid_: Settings log

## Delivery and status

**Send queue**:
The Discord messages and other lines that wait, in order, to go into the game from the bridge account.
_Avoid_: Outbox (that finishes the actions of an event), buffer

**Answer post**:
What a bridge channel shows of one line of a command's answer.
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
A reply from Hypixel that it did not deliver a message or carry out a guild command from the bridge account. For example, the message repeats the last message, or the player outranks the bridge account.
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
A short hash of the image of an emoji that the bridge uploads, which tells new art from the art that the app has.

**Head emoji**:
A player's head as an emoji of the bot's Discord application, named by the player's UUID, which any server can show.
_Avoid_: Avatar, skin icon, face (the image that the emoji is made from)

**Face**:
The image of a player's head that the head service gives for the player's skin now. A face is no emoji: the head emoji is the face as an emoji of the bot's application.
_Avoid_: Head image, skin

**Mark**:
An emoji of the bot's Discord application before a line, which says what it is about, such as online, warning, or banned. A page mark stands for a page of the `/config` panel, and the transparent blank mark holds the place of a head emoji that is uploading.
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
What the bridge notes about one event for the event's trace, beside the event's actions. It holds fixed names and times, never a line's text or a player's name.
_Avoid_: Trace action, span action

## Commands

**Command**:
An action that a member invokes by name, either in guild chat or in the Discord server, with the same meaning on both sides. In the game, it is also called a chat command.
_Avoid_: Bot command

**Command answer**:
What a command shows whoever ran it, in two forms: one line in the game, and a card on Discord. Both show the same facts, except that the card of help shows more. In the code, the `Requester` sends it.
_Avoid_: Command result

**Alias**:
A short name of a command that works with the prefix, in the game and in a bridge channel, such as `!slayers` for `!slayer`. A slash command has only its name.
_Avoid_: Shortcut, nickname

**Command category**:
A group of commands for everyone in help: SkyBlock, Guild, or Fun.
_Avoid_: Command family

**Moderation command**:
A command that staff run on Discord, for which the bridge account then carries out a guild action, such as a mute, a kick, or an invite. A mute or a kick is also called a punishment.
_Avoid_: Staff command

**Admin command**:
A command that only admins can run, such as /reconnect, /logout, /join, and /leave. /forcelink is the one that a command permission can give to a role.
_Avoid_: Operator command

**Suggestion**:
A guild member's name or a guild rank that Discord offers under an option of a slash command while the member types. The option still takes any text.
_Avoid_: Completion, hint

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
The highest guild rank that the members of a Discord role may give, which admins set. It covers officers who have no guild rank in this guild, such as officers of a sister guild.
_Avoid_: Max rank, rank cap

**Officer action**:
One run of a moderation command or a ban, from any entry, such as a slash command, the member card, or the purge. It passes its gates, such as the daily limit and the approval request, in a fixed order.
_Avoid_: Moderation request, ban request

**Invite**:
A guild invite that an officer sends a player through the bridge. An invite that an officer sends in the game is not the bridge's.
_Avoid_: Invitation (Hypixel's invitation of the bridge account to a guild), offer (a waitlist offer holds a slot and includes an invite)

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
The bridge's own promotions of guild members by the rank rules, once a day, and demotions for a lost global place. The ranks of the rules form a ladder in the guild's order, and the lowest is the starting rank.
_Avoid_: Auto-promote, rank sync

**Rank rule**:
A guild rank on the ladder of automatic ranks, with the conditions to reach it: guild experience in 7 days, days in the guild, a SkyBlock level, or a global place.
_Avoid_: Rank requirement, promotion condition

**Rank hold**:
The mark of a member whom somebody demoted, which keeps automatic ranks from promoting them. An automatic demotion starts none.
_Avoid_: Rank lock, promotion ban, cooldown

**Grace period**:
The 7 days that a member keeps a guild rank after losing its global place, before automatic ranks demote them. An inactivity grace is about the purge instead.
_Avoid_: Probation, cooldown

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
The pairing of one Discord member with one Minecraft account, which the member proves in guild chat or through their Hypixel profile, or which an admin sets with /forcelink.
_Avoid_: Connection

**Auto-link**:
A link that the bridge makes without the member, because the player is in the guild and their Hypixel profile names the member's Discord username.
_Avoid_: Auto-verify

**Link members**:
The page under Members where admins, and roles with /forcelink, link unlinked guild members to their Discord accounts, so the members don't each run /link.
_Avoid_: Bulk link, mass link

**Link suggestion**:
A server member whom Link members offers for an unlinked guild member, because the player's Hypixel profile names them or their names match. A player with several candidates, or a candidate of several players, is a conflict.
_Avoid_: Match, guess

**Name change**:
A new Minecraft name of a guild member, which the bridge notices by UUID when Mojang gives the player directory a new name.
_Avoid_: Rename, name update

**Verification**:
The Discord roles and nickname that follow a link: the verified role, the guild member roles, the join roles, the rank roles, and the Minecraft name.
_Avoid_: Verify, for the link itself

**Sync run**:
The role sync or nickname sync of many linked members at once, one member at a time. A sync of one member, such as after a new link, is no run.
_Avoid_: Bulk sync, batch

**Full sync**:
The role sync of every linked member after each member list. It has no progress and no summary, unlike a sync run.
_Avoid_: Bulk sync, sync run

**Leaving role**:
A Discord role that the bridge must still take from a member, kept until Discord confirms that it is gone or a link gives it again. In the code, `WaitingRemovals` holds them.
_Avoid_: Pending removal

**Nickname preview**:
What the Nicknames page shows when an admin turns nickname sync on, before the setting changes: each member that the bridge would rename.
_Avoid_: Rename preview

**Join role**:
A Discord role that the bridge gives a linked member once: when the member joins the guild, links while in the guild, or rejoins the Discord server while in the guild. A guild member role, by contrast, is given back when removed.
_Avoid_: Welcome role, starter role, one-time role

**Boop**:
Hypixel's `/boop <player>`, which sends the player a private "Boop!". The boop command makes the bridge account send one for a member.
_Avoid_: Poke, ping

**Lookup**:
A command that answers with data from the Hypixel API, such as a player's SkyBlock profile.
_Avoid_: Stats command, API command

**Fun command**:
A command for a game of chance, such as `/coinflip` or `/dice`, with the dice stats that belong to it. It changes nothing in the guild or on Discord.
_Avoid_: Game command

**Dice profit**:
The pretend coins that a player's rolls would win or lose in SkyBlock: the prizes minus the costs of the rolls, which can be below zero. An Archfiend Dye counts as a trophy of its own, not as coins.
_Avoid_: Balance, score, winnings

**Dice board**:
The players with at least 10 dice rolls, also those outside the guild, in the order of their dice profit. Equal profits share a place.
_Avoid_: Leaderboard, ranking

**Dry streak**:
The number of rolls in a row without a 6 or a 7, on one of the dice.
_Avoid_: Losing streak, bad luck

**Soopy command**:
A SkyBlock command that soopy.dev, a service of someone else, answers. In the code, `Fetch::Soopy` carries it.
_Avoid_: External command, Soopy lookup

**Bazaar price**:
What the best order on the bazaar gives for one item: the insta-buy price that a buyer pays at once, and the insta-sell price that a seller gets at once.
_Avoid_: Average price, quick price

**Lowest BIN**:
The price of the cheapest "Buy It Now" auction of an item on the auction house.
_Avoid_: LBIN (only `ah` has the short name `lbin`), cheapest auction

**Profile**:
One SkyBlock save of a player. A player can have several profiles, and a co-op profile has several members. The selected profile is the one that the player plays now.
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

**Global place**:
A player's place on the coleweight leaderboard of ninjune.dev, where 1 is the best.
_Avoid_: Global rank, position

**Round**:
The daily read of every member's coleweight for the guild's leaderboards and competitions. Automatic ranks use its global places.
_Avoid_: Run (a run gives ranks), scan

**Gain**:
How far a round found a member's coleweight above the highest one that earlier rounds read on the same profile.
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

**Bestiary milestone**:
A player's progress over all families of mobs in the bestiary. Hypixel's profile shows only the last milestone whose reward the player claimed, so the one in the game can be higher.
_Avoid_: Bestiary level, bestiary tier
